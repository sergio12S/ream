//! Actual Word section boundary probes: media changes must close the old page;
//! margins may change within one physical page without moving preceding glyphs.
mod common;
use ream_core::doc::parse_document;
use ream_core::layout::{layout, Layout, Page};
use ream_core::styles::parse_styles;
use ream_core::theme::Theme;
use std::collections::HashMap;

fn sect(kind: &str, w: u32, h: u32, left: u32, bottom: u32, landscape: bool) -> String {
    format!(
        r#"<w:sectPr><w:type w:val="{kind}"/><w:pgSz w:w="{w}" w:h="{h}" {}/><w:pgMar w:top="900" w:bottom="{bottom}" w:left="{left}" w:right="1800" w:header="360" w:footer="360"/></w:sectPr>"#,
        if landscape {
            r#"w:orient="landscape""#
        } else {
            ""
        }
    )
}
fn base(kind: &str) -> String {
    sect(kind, 12240, 15840, 1800, 900, false)
}
fn para(t: &str, before: u32, after: u32, extra: &str) -> String {
    format!(
        r#"<w:p><w:pPr><w:spacing w:before="{before}" w:after="{after}" w:line="320" w:lineRule="exact"/>{extra}</w:pPr><w:r><w:t>{t}</w:t></w:r></w:p>"#
    )
}
fn carrier(s: &str, after: u32) -> String {
    format!(r#"<w:p><w:pPr><w:spacing w:after="{after}"/>{s}</w:pPr></w:p>"#)
}
fn render(s: &str) -> Option<Layout> {
    let font = common::font_path()?;
    let set = ream_core::font::FontSet::new(&font)?;
    let styles = parse_styles(r#"<w:styles xmlns:w="urn:w"/>"#, &Theme::default());
    let xml = format!(r#"<w:document xmlns:w="urn:w"><w:body>{s}</w:body></w:document>"#);
    let doc = parse_document(&xml, &styles, &Theme::default(), &HashMap::new());
    Some(layout(&doc, &set, &HashMap::new(), 11., &HashMap::new()).0)
}
fn line_text(l: &ream_core::layout::Line) -> String {
    l.glyphs.iter().map(|g| g.ch).collect()
}
fn find(p: &Page, t: &str) -> (f32, f32) {
    let l = p
        .lines
        .iter()
        .find(|l| line_text(l) == t)
        .unwrap_or_else(|| panic!("missing {t}"));
    (
        p.setup.margin_left + l.glyphs[0].x,
        p.setup.height - l.baseline,
    )
}
fn close(a: f32, b: f32) {
    assert!((a - b).abs() < 0.025, "{a} vs {b}")
}
#[test]
fn continuous_paper_changes_close_old_physical_page_without_losing_glyphs() {
    for (w, h, land) in [
        (15840, 12240, true),
        (14400, 15840, false),
        (12240, 14000, false),
    ] {
        let body = para("First", 0, 0, "")
            + &carrier(&base("nextPage"), 0)
            + &para("Second", 0, 0, "")
            + &sect("continuous", w, h, 1800, 900, land);
        let Some(l) = render(&body) else { return };
        assert_eq!(l.pages.len(), 2);
        close(l.pages[0].setup.width, 612.);
        close(l.pages[0].setup.height, 792.);
        close(l.pages[1].setup.width, w as f32 / 20.);
        close(l.pages[1].setup.height, h as f32 / 20.);
        for (i, t) in ["First", "Second"].iter().enumerate() {
            let (x, y) = find(&l.pages[i], t);
            close(x, 90.);
            close(y, 57.8);
            assert!(y < l.pages[i].setup.height);
        }
    }
}
#[test]
fn shared_page_rebases_preceding_text_and_table_edges_then_uses_new_margins() {
    let table = r#"<w:tbl><w:tblPr><w:tblW w:w="2000" w:type="dxa"/><w:tblLayout w:type="fixed"/><w:tblBorders><w:top w:val="single" w:sz="8"/><w:bottom w:val="single" w:sz="8"/><w:left w:val="single" w:sz="8"/><w:right w:val="single" w:sz="8"/></w:tblBorders></w:tblPr><w:tblGrid><w:gridCol w:w="2000"/></w:tblGrid><w:tr><w:tc><w:p><w:r><w:t>Cell</w:t></w:r></w:p></w:tc></w:tr></w:tbl>"#;
    let body = para("First", 0, 0, "")
        + table
        + &carrier(&base("nextPage"), 160)
        + &para("Second", 0, 0, "")
        + &sect("continuous", 12240, 15840, 2400, 900, false);
    let Some(l) = render(&body) else { return };
    assert_eq!(l.pages.len(), 1);
    let p = &l.pages[0];
    close(p.setup.margin_left, 90.);
    close(find(p, "First").0, 90.);
    close(find(p, "Second").0, 120.);
    assert!(!p.rects.is_empty());
    assert!(p.rects.iter().all(|r| r.x.abs() < 120.));
    let normal = render(&(para("First", 0, 0, "") + table + &base("nextPage"))).unwrap();
    assert_eq!(p.rects.len(), normal.pages[0].rects.len());
    for (a, b) in p.rects.iter().zip(&normal.pages[0].rects) {
        close(a.x, b.x);
        close(a.y, b.y);
        close(a.w, b.w);
    }
}
#[test]
fn shared_page_retains_original_bottom_until_actual_new_page() {
    let mut body = (0..35)
        .map(|i| para(&format!("Alpha{i}"), 0, 0, ""))
        .collect::<String>();
    body += &carrier(&base("nextPage"), 160);
    for i in 0..25 {
        body += &para(&format!("Beta{i}"), if i == 0 { 200 } else { 0 }, 0, "");
    }
    body += &sect("continuous", 12240, 15840, 1800, 1500, false);
    let Some(l) = render(&body) else { return };
    assert_eq!(l.pages.len(), 2);
    assert_eq!(
        l.pages[0]
            .lines
            .iter()
            .filter(|l| !l.glyphs.is_empty())
            .count(),
        43
    );
    assert_eq!(
        l.pages[1]
            .lines
            .iter()
            .filter(|l| !l.glyphs.is_empty())
            .count(),
        17
    );
    close(l.pages[0].setup.margin_bottom, 45.);
    close(l.pages[1].setup.margin_bottom, 75.);
    close(find(&l.pages[0], "Beta0").1, 619.8);
    close(find(&l.pages[1], "Beta8").1, 57.8);
}
#[test]
fn section_first_paragraph_gap_follows_carrier_after_not_a_fixed_zero() {
    for after in [0, 80, 160, 240, 400] {
        for carry in [false, true] {
            let first = base("nextPage");
            let mut body = para(
                "First",
                0,
                if carry { after } else { 160 },
                if carry { &first } else { "" },
            );
            if !carry {
                body += &carrier(&first, after);
            }
            body += &para("Second", 200, 0, "");
            body += &base("nextPage");
            let Some(l) = render(&body) else { return };
            assert_eq!(l.pages.len(), 2);
            close(
                find(&l.pages[1], "Second").1,
                57.8 + (200f32 - after as f32).max(0.) / 20.,
            );
            let mut b = para(
                "First",
                0,
                if carry { after } else { 160 },
                if carry { &first } else { "" },
            );
            if !carry {
                b += &carrier(&first, after);
            }
            b += &para("Second", 200, 0, "");
            b += &base("continuous");
            let l = render(&b).unwrap();
            assert_eq!(l.pages.len(), 1);
            let gap = if carry {
                (200.max(after)) as f32 / 20.
            } else {
                8. + (200f32 - after as f32).max(0.) / 20.
            };
            close(
                find(&l.pages[0], "Second").1 - find(&l.pages[0], "First").1,
                16. + gap,
            );
        }
    }
}
