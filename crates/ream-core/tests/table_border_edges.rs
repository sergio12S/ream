mod common;
use ream_core::doc::parse_document;
use ream_core::layout::{layout, Layout};
use ream_core::model::Doc;
use ream_core::styles::{parse_styles, StyleTable};
use ream_core::theme::Theme;
use std::collections::HashMap;

const STYLES: &str = r#"<w:styles xmlns:w="urn:w">
<w:style w:type="table" w:styleId="Plain" w:default="1"><w:tblPr><w:tblInd w:w="0" w:type="dxa"/></w:tblPr></w:style>
<w:style w:type="table" w:styleId="Base"><w:tblPr><w:tblCellMar><w:left w:w="200"/><w:right w:w="100"/></w:tblCellMar>
<w:tblBorders><w:top w:val="single" w:sz="8"/><w:left w:val="single" w:sz="8"/><w:bottom w:val="single" w:sz="8"/><w:right w:val="single" w:sz="8"/><w:insideH w:val="single" w:sz="8"/><w:insideV w:val="single" w:sz="8"/></w:tblBorders></w:tblPr></w:style>
<w:style w:type="table" w:styleId="Child"><w:basedOn w:val="Base"/><w:tblPr><w:tblBorders><w:bottom w:val="single" w:sz="16"/></w:tblBorders></w:tblPr></w:style>
<w:style w:type="table" w:styleId="EmptyChild"><w:basedOn w:val="Base"/><w:tblPr><w:tblBorders/></w:tblPr></w:style>
<w:style w:type="table" w:styleId="Top"><w:tblPr><w:tblBorders><w:top w:val="single" w:sz="16"/><w:insideH w:val="single" w:sz="4"/></w:tblBorders></w:tblPr></w:style>
</w:styles>"#;

fn p(t: &str) -> String {
    format!(
        r#"<w:p><w:pPr><w:spacing w:before="0" w:after="0" w:line="320" w:lineRule="exact"/></w:pPr><w:r><w:t>{t}</w:t></w:r></w:p>"#
    )
}
fn table(pr: &str, cell1: &str, cell2: &str) -> String {
    format!(
        r#"<w:tbl><w:tblPr>{pr}<w:tblW w:w="4000" w:type="dxa"/><w:tblLayout w:type="fixed"/></w:tblPr><w:tblGrid><w:gridCol w:w="2000"/><w:gridCol w:w="2000"/></w:tblGrid><w:tr><w:tc>{cell1}{}</w:tc><w:tc>{}</w:tc></w:tr><w:tr><w:tc>{cell2}{}</w:tc><w:tc>{}</w:tc></w:tr></w:tbl>"#,
        p("A0"),
        p("B0"),
        p("A1"),
        p("B1")
    )
}
fn doc(body: &str, styles: &StyleTable) -> Doc {
    parse_document(
        &format!(r#"<w:document xmlns:w="urn:w"><w:body>{body}</w:body></w:document>"#),
        styles,
        &Theme::default(),
        &HashMap::new(),
    )
}
fn styles() -> StyleTable {
    parse_styles(STYLES, &Theme::default())
}
fn lay(d: &Doc) -> Option<Layout> {
    let path = common::font_path()?;
    let fonts = ream_core::font::FontSet::new(&path)?;
    Some(layout(d, &fonts, &HashMap::new(), 12.0, &HashMap::new()).0)
}
fn edges(d: &Doc) -> [f32; 6] {
    d.tables().next().unwrap().border_edges.unwrap()
}

#[test]
fn no_style_is_borderless_and_unknown_style_uses_default() {
    let d = doc(&table("", "", ""), &StyleTable::default());
    assert_eq!(edges(&d), [0.0; 6]);
    assert_eq!(d.tables().next().unwrap().cell_pad_l, 0.5);
    let d = doc(
        &table(r#"<w:tblStyle w:val="Missing"/>"#, "", ""),
        &styles(),
    );
    assert_eq!(edges(&d), [0.0; 6]);
    assert_eq!(d.tables().next().unwrap().indent, Some(0.0));
    assert_eq!(d.tables().next().unwrap().cell_pad_l, 0.0);
    if let Some(l) = lay(&d) {
        assert!(l.pages[0].rects.is_empty());
        assert_eq!(l.pages[0].lines.len(), 4);
    }
}

#[test]
fn style_group_replaces_and_direct_group_merges() {
    let s = styles();
    let base = doc(&table(r#"<w:tblStyle w:val="Base"/>"#, "", ""), &s);
    assert_eq!(edges(&base), [1.0; 6]);
    let child = doc(&table(r#"<w:tblStyle w:val="Child"/>"#, "", ""), &s);
    assert_eq!(edges(&child), [0.0, 0.0, 2.0, 0.0, 0.0, 0.0]);
    assert_eq!(child.tables().next().unwrap().cell_pad_l, 10.0);
    let direct = doc(
        &table(
            r#"<w:tblStyle w:val="Base"/><w:tblBorders><w:top w:val="nil"/><w:right w:val="single" w:sz="4"/></w:tblBorders>"#,
            "",
            "",
        ),
        &s,
    );
    assert_eq!(edges(&direct), [0.0, 1.0, 1.0, 0.5, 1.0, 1.0]);
    let empty = doc(
        &table(r#"<w:tblStyle w:val="Base"/><w:tblBorders/>"#, "", ""),
        &s,
    );
    assert_eq!(edges(&empty), [1.0; 6]);
    let empty_child = doc(&table(r#"<w:tblStyle w:val="EmptyChild"/>"#, "", ""), &s);
    assert_eq!(edges(&empty_child), [1.0; 6]);
}

#[test]
fn top_and_inside_horizontal_are_drawn_without_vertical_or_bottom() {
    let d = doc(
        &(p("Before") + &table(r#"<w:tblStyle w:val="Top"/>"#, "", "") + &p("After")),
        &styles(),
    );
    let Some(l) = lay(&d) else { return };
    let rs = &l.pages[0].rects;
    assert!(!rs.is_empty());
    assert!(rs.iter().all(|r| r.h.abs() < 0.01 && r.w > 0.0));
    let mut ys: Vec<_> = rs.iter().map(|r| r.y).collect();
    ys.sort_by(f32::total_cmp);
    ys.dedup_by(|a, b| (*a - *b).abs() < 0.01);
    assert_eq!(ys.len(), 2, "top and one interior horizontal line");
    assert!(rs.iter().any(|r| r.lw == 2.0));
    assert!(rs.iter().any(|r| r.lw == 0.5));
}

#[test]
fn bottom_only_style_and_direct_right_are_independent() {
    let d = doc(
        &table(
            r#"<w:tblStyle w:val="Child"/><w:tblBorders><w:right w:val="single" w:sz="4"/></w:tblBorders>"#,
            "",
            "",
        ),
        &styles(),
    );
    assert_eq!(edges(&d), [0.0, 0.0, 2.0, 0.5, 0.0, 0.0]);
    let Some(l) = lay(&d) else { return };
    let rs = &l.pages[0].rects;
    assert_eq!(rs.iter().filter(|r| r.h > 0.01).count(), 2);
    assert_eq!(rs.iter().filter(|r| r.w > 0.01).count(), 2);
    assert!(rs
        .iter()
        .filter(|r| r.h > 0.01)
        .all(|r| r.w.abs() < 0.01 && r.lw == 0.5));
    assert!(rs
        .iter()
        .filter(|r| r.w > 0.01)
        .all(|r| r.h.abs() < 0.01 && r.lw == 2.0));
}

#[test]
fn uniform_grid_vertical_merge_has_no_internal_horizontal_edge() {
    let d = doc(
        &table(
            r#"<w:tblStyle w:val="Base"/>"#,
            r#"<w:tcPr><w:vMerge w:val="restart"/></w:tcPr>"#,
            r#"<w:tcPr><w:vMerge/></w:tcPr>"#,
        ),
        &styles(),
    );
    let Some(l) = lay(&d) else { return };
    let rs = &l.pages[0].rects;
    let mut left_h: Vec<_> = rs
        .iter()
        .filter(|r| r.h.abs() < 0.01 && r.w > 0.01 && r.x < 1.0)
        .map(|r| r.y)
        .collect();
    left_h.sort_by(f32::total_cmp);
    assert_eq!(left_h.len(), 2, "merged cell only top and bottom");
}

#[test]
fn next_row_cell_top_border_reserves_shared_boundary() {
    let one = |extra: &str| table("", "", extra);
    let before = doc(&one(""), &styles());
    let after = doc(
        &one(r#"<w:tcPr><w:tcBorders><w:top w:val="single" w:sz="16"/></w:tcBorders></w:tcPr>"#),
        &styles(),
    );
    let (Some(a), Some(b)) = (lay(&before), lay(&after)) else {
        return;
    };
    let y = |l: &Layout, t: &str| {
        l.pages[0]
            .lines
            .iter()
            .find(|line| line.glyphs.iter().map(|g| g.ch).collect::<String>() == t)
            .unwrap()
            .baseline
    };
    assert!((y(&a, "A1") - y(&b, "A1") - 2.0).abs() < 0.01);
}

/// Word's measured two-row grid: exact 16pt line boxes, three rules, and
/// both zero and 5.4pt horizontal padding. Paint color cannot change layout.
#[test]
fn uniform_border_row_height_and_margin_metrics() {
    let Some(path) = common::font_path() else {
        return;
    };
    let fonts = ream_core::font::FontSet::new(&path).unwrap();
    for cm in [14, 15] {
        for sz in [4, 8, 16] {
            let width = sz as f32 / 8.0;
            for pad in [0, 108] {
                for (rule, height) in [("", 16.0), ("exact", 24.0), ("atLeast", 24.0)] {
                    for color in ["000000", "A00000"] {
                        let edges = ["top", "left", "bottom", "right", "insideH", "insideV"]
                            .map(|side| {
                                format!(
                                    r#"<w:{side} w:val="single" w:sz="{sz}" w:color="{color}"/>"#
                                )
                            })
                            .join("");
                        let pr = format!(
                            r#"<w:tblInd w:w="0" w:type="dxa"/><w:tblCellMar><w:left w:w="{pad}"/><w:right w:w="{pad}"/><w:top w:w="0"/><w:bottom w:w="0"/></w:tblCellMar><w:tblBorders>{edges}</w:tblBorders>"#
                        );
                        let tr = if rule.is_empty() {
                            String::new()
                        } else {
                            format!(
                                r#"<w:trPr><w:trHeight w:val="480" w:hRule="{rule}"/></w:trPr>"#
                            )
                        };
                        let t = table(&pr, "", "").replace("<w:tr>", &format!("<w:tr>{tr}"));
                        let mut d = doc(&(p("Before") + &t + &p("After")), &StyleTable::default());
                        d.compat_mode = cm;
                        let l = layout(&d, &fonts, &HashMap::new(), 12.0, &HashMap::new()).0;
                        let at = |name: &str| {
                            let ln = l.pages[0]
                                .lines
                                .iter()
                                .find(|l| l.glyphs.iter().map(|g| g.ch).collect::<String>() == name)
                                .unwrap();
                            (ln.glyphs[0].x, ln.baseline)
                        };
                        let pitch = if rule == "exact" {
                            height
                        } else {
                            height + width
                        };
                        let (x, y0) = at("A0");
                        let (_, y1) = at("A1");
                        let (body_x, before) = at("Before");
                        let (_, after) = at("After");
                        assert!((before - y0 - 16.0 - width).abs() < 0.01);
                        assert!((y0 - y1 - pitch).abs() < 0.01);
                        assert!((y1 - after - pitch).abs() < 0.01);
                        let wanted_x = if cm == 14 {
                            body_x
                        } else {
                            body_x + width * 0.5 + (pad as f32 / 20.0).max(width * 0.5)
                        };
                        assert!(
                            (x - wanted_x).abs() < 0.01,
                            "{cm} {sz} {pad} {rule} {color} {x} != {wanted_x}"
                        );
                    }
                }
            }
        }
    }
}
