//! Native newspaper column flow. Geometry reflects controlled Word exports
//! of exact 18pt lines on a 450 x 360pt page with 36pt margins.
mod common;

use ream_core::doc::parse_document;
use ream_core::layout::{layout, Layout, Stats};
use ream_core::model::Block;
use ream_core::styles::parse_styles;
use ream_core::theme::Theme;
use std::collections::HashMap;

const TWO: &str = r#"<w:cols w:num="2" w:space="720"/>"#;
const UNEQUAL: &str = r#"<w:cols w:equalWidth="0" w:num="2"><w:col w:w="2160" w:space="720"/><w:col w:w="4680"/></w:cols>"#;

fn sect(kind: &str, cols: &str) -> String {
    format!(
        r#"<w:sectPr><w:type w:val="{kind}"/><w:pgSz w:w="9000" w:h="7200"/><w:pgMar w:top="720" w:right="720" w:bottom="720" w:left="720" w:header="360" w:footer="360"/>{cols}</w:sectPr>"#
    )
}
fn para(run: &str) -> String {
    format!(
        r#"<w:p><w:pPr><w:spacing w:before="0" w:after="0" w:line="360" w:lineRule="exact"/><w:widowControl w:val="0"/></w:pPr><w:r>{run}</w:r></w:p>"#
    )
}
fn line(i: usize) -> String {
    para(&format!("<w:t>Line{i:02}</w:t>"))
}
fn lines(n: usize) -> String {
    (1..=n).map(line).collect()
}
fn carrier(s: &str) -> String {
    format!(r#"<w:p><w:pPr><w:spacing w:after="0"/>{s}</w:pPr></w:p>"#)
}
fn parse(body: &str) -> ream_core::model::Doc {
    let theme = Theme::default();
    let styles = parse_styles(r#"<w:styles xmlns:w="urn:w"/>"#, &theme);
    let xml = format!(r#"<w:document xmlns:w="urn:w"><w:body>{body}</w:body></w:document>"#);
    parse_document(&xml, &styles, &theme, &HashMap::new())
}
fn render(body: &str) -> Option<(Layout, Stats)> {
    let font = common::font_path()?;
    let set = ream_core::font::FontSet::new(&font)?;
    Some(layout(
        &parse(body),
        &set,
        &HashMap::new(),
        12.,
        &HashMap::new(),
    ))
}
fn locate(l: &Layout, text: &str) -> (usize, f32, f32) {
    l.pages
        .iter()
        .enumerate()
        .find_map(|(i, p)| {
            p.lines
                .iter()
                .find(|a| a.glyphs.iter().map(|g| g.ch).collect::<String>() == text)
                .map(|a| (i, p.setup.margin_left + a.glyphs[0].x, a.baseline))
        })
        .unwrap_or_else(|| panic!("missing {text}"))
}
fn close(a: f32, b: f32) {
    assert!((a - b).abs() < 0.05, "{a} vs {b}");
}

#[test]
fn parses_equal_and_explicit_columns_and_distinguishes_breaks() {
    let b = para(
        r#"<w:t>First</w:t><w:br w:type="column"/><w:t>Second</w:t><w:br w:type="page"/><w:t>Third</w:t>"#,
    ) + &sect("nextPage", UNEQUAL);
    let d = parse(&b);
    assert!(!d.sections[0].columns.equal);
    assert_eq!(
        d.sections[0].columns.explicit,
        vec![(108., 36.), (234., 0.)]
    );
    assert!(matches!(d.blocks[1], Block::ColumnBreak));
    assert!(matches!(d.blocks[3], Block::PageBreak));
    assert_eq!(d.blocks.len(), 5);
}

#[test]
fn automatic_flow_uses_all_columns_then_new_physical_page() {
    let Some((l, s)) = render(&(lines(50) + &sect("nextPage", TWO))) else {
        return;
    };
    assert_eq!(l.pages.len(), 2);
    assert_eq!(s.partial_columns, 0);
    assert_eq!(l.pages[0].lines.len(), 32);
    let first = locate(&l, "Line01");
    for (name, page, x, y) in [
        ("Line01", 0, 36., 0.),
        ("Line16", 0, 36., 270.),
        ("Line17", 0, 243., 0.),
        ("Line32", 0, 243., 270.),
        ("Line33", 1, 36., 0.),
        ("Line49", 1, 243., 0.),
    ] {
        let a = locate(&l, name);
        assert_eq!(a.0, page);
        close(a.1, x);
        close(first.2 - a.2, y);
    }
    assert_eq!(l.pages[0].setup.margin_left, 36.);
}

#[test]
fn explicit_column_and_page_breaks_rebase_x_without_moving_earlier_lines() {
    let b = para(
        r#"<w:t>First</w:t><w:br w:type="column"/><w:t>Second</w:t><w:br w:type="page"/><w:t>Third</w:t>"#,
    ) + &sect("nextPage", UNEQUAL);
    let Some((l, s)) = render(&b) else { return };
    assert_eq!(s.partial_columns, 0);
    let a = locate(&l, "First");
    let b = locate(&l, "Second");
    let c = locate(&l, "Third");
    assert_eq!((a.0, b.0, c.0), (0, 0, 1));
    close(a.1, 36.);
    close(b.1, 180.);
    close(c.1, 36.);
    close(a.2, b.2);
    close(b.2, c.2);
}

#[test]
fn continuous_transition_in_and_out_of_equal_columns_matches_word() {
    let before = para("<w:t>First</w:t>")
        + &carrier(&sect("nextPage", r#"<w:cols w:num="1"/>"#))
        + &lines(20)
        + &sect("continuous", TWO);
    let Some((l, s)) = render(&before) else {
        return;
    };
    assert_eq!((l.pages.len(), s.partial_columns), (1, 0));
    let a = locate(&l, "First");
    let b = locate(&l, "Line01");
    let c = locate(&l, "Line16");
    close(a.2 - b.2, 18.);
    close(b.2, c.2);
    close(c.1, 243.);
    let after = lines(10)
        + &carrier(&sect("nextPage", TWO))
        + &para("<w:t>After</w:t>")
        + &sect("continuous", r#"<w:cols w:num="1"/>"#);
    let (l, s) = render(&after).unwrap();
    assert_eq!((l.pages.len(), s.partial_columns), (1, 0));
    let a = locate(&l, "Line01");
    let b = locate(&l, "Line06");
    let c = locate(&l, "After");
    close(a.2, b.2);
    close(b.1, 243.);
    close(c.1, 36.);
    close(a.2 - c.2, 90.);
}

#[test]
fn next_column_section_starts_next_column_without_physical_page_break() {
    let b = para("<w:t>First</w:t>")
        + &carrier(&sect("nextPage", TWO))
        + &para("<w:t>Second</w:t>")
        + &sect("nextColumn", TWO);
    let Some((l, s)) = render(&b) else { return };
    assert_eq!((l.pages.len(), s.partial_columns), (1, 0));
    let a = locate(&l, "First");
    let b = locate(&l, "Second");
    close(a.2, b.2);
    close(b.1, 243.);
}

#[test]
fn separator_is_centered_and_invalid_geometry_diagnosed() {
    let b = lines(20) + &sect("nextPage", r#"<w:cols w:num="2" w:space="720" w:sep="1"/>"#);
    let Some((l, s)) = render(&b) else { return };
    assert_eq!(s.partial_columns, 0);
    let p = &l.pages[0];
    let r = p.rects.iter().find(|r| r.h > 100.).unwrap();
    close(p.setup.margin_left + r.x, 225.);
    close(r.y, 36.);
    close(r.h, 288.);
    let (_, s) =
        render(&(line(1) + &sect("nextPage", r#"<w:cols w:num="99999" w:space="720"/>"#))).unwrap();
    assert_eq!(s.partial_columns, 1);
}

#[test]
fn unbalanced_complex_transition_is_not_silent_success() {
    let b = para("<w:t>First</w:t><w:br w:type=\"column\"/><w:t>Second</w:t>")
        + &carrier(&sect("nextPage", TWO))
        + &para("<w:t>After</w:t>")
        + &sect("continuous", r#"<w:cols w:num="1"/>"#);
    let Some((_, s)) = render(&b) else { return };
    assert!(s.partial_columns > 0);
}

#[test]
fn profiled_unequal_columns_preserve_characters_and_use_each_measure() {
    let words = (1..=140)
        .map(|i| format!("word{i:03}"))
        .collect::<Vec<_>>()
        .join(" ");
    let raw = para(&format!("<w:t>{words}</w:t>"));
    let b = lines(12) + &raw + &sect("nextPage", UNEQUAL);
    let Some((l, s)) = render(&b) else {
        return;
    };
    assert_eq!(s.partial_columns, 0);
    assert!(l.pages.len() > 1);
    let mut chars = String::new();
    let mut narrow = Vec::new();
    let mut wide = Vec::new();
    for p in &l.pages {
        for line in &p.lines {
            let t: String = line.glyphs.iter().map(|g| g.ch).collect();
            if t.starts_with("Line") {
                continue;
            }
            chars.extend(t.chars().filter(|ch| !ch.is_whitespace()));
            let first = &line.glyphs[0];
            let x = p.setup.margin_left + first.x;
            let right = p.setup.margin_left
                + line.glyphs.last().unwrap().x
                + line.glyphs.last().unwrap().adv;
            if x < 144.0 {
                close(x, 36.0);
                assert!(right <= 144.25, "narrow overflow: {right}");
                narrow.push(t);
            } else {
                close(x, 180.0);
                assert!(right <= 414.25, "wide overflow: {right}");
                wide.push(t);
            }
        }
    }
    assert_eq!(chars, words.replace(' ', ""));
    assert!(wide
        .iter()
        .any(|t| t.len() > narrow.iter().map(String::len).max().unwrap()));
}

#[test]
fn profiled_unequal_right_alignment_uses_current_column_right_edge() {
    let words = (1..=80)
        .map(|i| format!("word{i:03}"))
        .collect::<Vec<_>>()
        .join(" ");
    let raw = format!(
        r#"<w:p><w:pPr><w:jc w:val="right"/><w:spacing w:before="0" w:after="0" w:line="360" w:lineRule="exact"/><w:widowControl w:val="0"/></w:pPr><w:r><w:t>{words}</w:t></w:r></w:p>"#
    );
    let b = lines(12) + &raw + &sect("nextPage", UNEQUAL);
    let Some((l, s)) = render(&b) else {
        return;
    };
    assert_eq!(s.partial_columns, 0);
    let mut narrow = false;
    let mut wide = false;
    for p in &l.pages {
        for line in &p.lines {
            let t: String = line.glyphs.iter().map(|g| g.ch).collect();
            if t.starts_with("Line") {
                continue;
            }
            let g = line.glyphs.last().unwrap();
            let right = p.setup.margin_left + g.x + g.adv;
            if right < 150.0 {
                close(right, 144.0);
                narrow = true;
            } else {
                close(right, 414.0);
                wide = true;
            }
        }
    }
    assert!(narrow && wide);
}

#[test]
fn profiled_unequal_unsupported_tabs_are_diagnosed() {
    let words = (1..=80)
        .map(|i| format!("word{i:03}"))
        .collect::<Vec<_>>()
        .join(" ");
    let raw = para(&format!("<w:tab/><w:t>{words}</w:t>"));
    let b = lines(12) + &raw + &sect("nextPage", UNEQUAL);
    let Some((_, s)) = render(&b) else {
        return;
    };
    assert!(s.partial_columns > 0);
}

fn spaced_para(run: &str, before: usize, after: usize, constraints: &str) -> String {
    format!(
        r#"<w:p><w:pPr><w:spacing w:before="{before}" w:after="{after}" w:line="360" w:lineRule="exact"/>{constraints}</w:pPr><w:r>{run}</w:r></w:p>"#
    )
}

#[test]
fn continuous_equal_columns_balance_spacing_after_prior_full_page() {
    let mut b = lines(33);
    for i in 1..=12 {
        b += &spaced_para(
            &format!("<w:t>Final{i:02}</w:t>"),
            if i % 3 == 0 { 80 } else { 0 },
            if i % 2 == 0 { 120 } else { 0 },
            "",
        );
    }
    b += &carrier(&sect("nextPage", TWO));
    b += &para("<w:t>After</w:t>");
    b += &para("<w:t>Next</w:t>");
    b += &sect("continuous", r#"<w:cols w:num="1"/>"#);
    let Some((l, s)) = render(&b) else { return };
    assert_eq!((l.pages.len(), s.partial_columns), (2, 0));
    let first = locate(&l, "Line33");
    let left_last = locate(&l, "Final06");
    let right_first = locate(&l, "Final07");
    let after = locate(&l, "After");
    assert_eq!((first.0, left_last.0, right_first.0, after.0), (1, 1, 1, 1));
    close(left_last.1, 36.);
    close(first.2 - left_last.2, 124.);
    close(right_first.1, 243.);
    close(first.2, right_first.2);
    close(after.1, 36.);
    // Word preserves the final paragraph's 6pt after-gap once, outside
    // the tallest balanced column.
    close(first.2 - after.2, 148.);
}

#[test]
fn continuous_equal_columns_preserve_keep_chains_and_widows() {
    let mut b = lines(33);
    b += &spaced_para("<w:t>HeadA</w:t>", 160, 120, "<w:keepNext/>");
    let a = (1..=6)
        .map(|i| format!("<w:t>Alpha{i}</w:t>"))
        .collect::<Vec<_>>()
        .join("<w:br/>");
    b += &spaced_para(&a, 0, 0, "<w:widowControl/>");
    b += &spaced_para("<w:t>HeadB</w:t>", 160, 120, "<w:keepNext/>");
    let beta = (1..=4)
        .map(|i| format!("<w:t>Beta{i}</w:t>"))
        .collect::<Vec<_>>()
        .join("<w:br/>");
    b += &spaced_para(&beta, 0, 0, "<w:keepLines/>");
    b += &carrier(&sect("nextPage", TWO));
    b += &para("<w:t>After full width</w:t>");
    b += &sect("continuous", r#"<w:cols w:num="1"/>"#);
    let Some((l, s)) = render(&b) else { return };
    assert_eq!((l.pages.len(), s.partial_columns), (2, 0));
    let first = locate(&l, "Line33");
    for (name, x, depth) in [
        ("HeadA", 36., 26.),
        ("Alpha1", 36., 50.),
        ("Alpha4", 36., 104.),
        ("Alpha5", 243., 0.),
        ("Alpha6", 243., 18.),
        ("HeadB", 243., 44.),
        ("Beta1", 243., 68.),
        ("Beta4", 243., 122.),
        ("After full width", 36., 140.),
    ] {
        let a = locate(&l, name);
        assert_eq!(a.0, 1);
        close(a.1, x);
        close(first.2 - a.2, depth);
    }
}

#[test]
fn continuous_borderless_table_after_page_break_matches_word() {
    let mut b = lines(28);
    b += r#"<w:tbl><w:tblPr><w:tblW w:w="3000" w:type="dxa"/><w:tblLayout w:type="fixed"/></w:tblPr><w:tblGrid><w:gridCol w:w="3000"/></w:tblGrid>"#;
    for i in 1..=12 {
        b += &format!(
            r#"<w:tr><w:tc><w:tcPr><w:tcW w:w="3000" w:type="dxa"/></w:tcPr>{}</w:tc></w:tr>"#,
            para(&format!("<w:t>Cell{i:02}</w:t>"))
        );
    }
    b += "</w:tbl>";
    b += &para("<w:t>After table</w:t>");
    b += &carrier(&sect("nextPage", TWO));
    b += &para("<w:t>After full width</w:t>");
    b += &sect("continuous", r#"<w:cols w:num="1"/>"#);
    let Some((l, s)) = render(&b) else { return };
    // Independently exported exact same body in Word: cells 1–4 on page 1,
    // cells 5–9 left and 10–12 right on page 2, then a full-width tail.
    assert_eq!((l.pages.len(), s.partial_columns), (2, 0));
    for i in 1..=12 {
        let pos = locate(&l, &format!("Cell{i:02}"));
        assert_eq!(pos.0, usize::from(i > 4));
        assert_eq!(pos.1 > 200., i <= 4 || i >= 10);
    }
    let tail = locate(&l, "After full width");
    assert_eq!(tail.0, 1);
    close(tail.1, 36.);
    close(locate(&l, "Cell05").2 - tail.2, 90.);
}

fn note_body_line(i: usize, reference: Option<usize>, column_break: bool) -> String {
    format!(
        r#"<w:p><w:pPr><w:spacing w:before="0" w:after="0" w:line="360" w:lineRule="exact"/></w:pPr><w:r>{}<w:t>Body{i:02}</w:t></w:r>{}</w:p>"#,
        if column_break {
            r#"<w:br w:type="column"/>"#
        } else {
            ""
        },
        reference
            .map(|n| format!(
                r#"<w:r><w:rPr><w:sz w:val="18"/></w:rPr><w:footnoteReference w:id="{n}"/></w:r>"#
            ))
            .unwrap_or_default()
    )
}

fn render_notes(body: &str, notes: &[usize]) -> Option<(Layout, Stats)> {
    use ream_core::doc::parse_footnotes;
    let theme = Theme::default();
    let styles = parse_styles(r#"<w:styles xmlns:w="urn:w"/>"#, &theme);
    let mut doc = parse(body);
    let mut src = String::from(r#"<w:footnotes xmlns:w="urn:w">"#);
    let mut ids = HashMap::new();
    for (n, count) in notes.iter().enumerate() {
        let i = n + 1;
        ids.insert(i as u32, i as u32);
        src += &format!(r#"<w:footnote w:id="{i}">"#);
        for line in 1..=*count {
            src += &format!(
                r#"<w:p><w:pPr><w:spacing w:before="0" w:after="0" w:line="280" w:lineRule="exact"/></w:pPr><w:r><w:rPr><w:sz w:val="20"/></w:rPr>{}<w:t>Note{i}Line{line}</w:t></w:r></w:p>"#,
                if line == 1 { "<w:footnoteRef/>" } else { "" }
            );
        }
        src += "</w:footnote>";
    }
    src += "</w:footnotes>";
    doc.footnotes = parse_footnotes(
        &src,
        &styles,
        &theme,
        &HashMap::new(),
        &HashMap::new(),
        &ids,
    );
    doc.note_sep_size = styles
        .base_format()
        .size_hp
        .map(|v| v as f32 / 2.)
        .unwrap_or(10.);
    let sep = styles.base_para();
    doc.note_sep_after = sep.after.unwrap_or(0.);
    doc.note_sep_rule = sep.line_rule.unwrap_or(ream_core::model::LineRule::Auto);
    doc.note_sep_font = styles.base_format().font_ascii;
    let font = common::font_path()?;
    let set = ream_core::font::FontSet::new(&font)?;
    Some(layout(&doc, &set, &HashMap::new(), 12., &HashMap::new()))
}

#[test]
fn equal_columns_have_independent_footnote_blocks_and_separator_rules() {
    let mut b = String::new();
    for i in 1..=16 {
        b += &note_body_line(
            i,
            if i == 4 {
                Some(1)
            } else if i == 11 {
                Some(2)
            } else {
                None
            },
            i == 9,
        );
    }
    b += &sect("nextPage", TWO);
    let Some((l, s)) = render_notes(&b, &[4, 5]) else {
        return;
    };
    assert_eq!((l.pages.len(), s.partial_columns), (1, 0));
    close(locate(&l, "Body01").1, 36.);
    close(locate(&l, "Body09").1, 243.);
    close(locate(&l, "1Note1Line1").1, 36.);
    close(locate(&l, "2Note2Line1").1, 243.);
    close(locate(&l, "Note1Line4").2, locate(&l, "Note2Line5").2);
    assert_eq!(
        l.pages[0]
            .rects
            .iter()
            .filter(|r| r.h < 1.0 && r.w > 100.0)
            .count(),
        2
    );
}

#[test]
fn footnote_continuation_uses_next_column_on_same_physical_page() {
    let mut b = String::new();
    for i in 1..=34 {
        b += &note_body_line(
            i,
            if i == 14 {
                Some(1)
            } else if i == 26 {
                Some(2)
            } else {
                None
            },
            false,
        );
    }
    b += &sect("nextPage", TWO);
    let Some((l, s)) = render_notes(&b, &[6, 4]) else {
        return;
    };
    assert_eq!((l.pages.len(), s.partial_columns), (2, 0));
    let first = locate(&l, "1Note1Line1");
    let continued = locate(&l, "Note1Line2");
    let last = locate(&l, "Note1Line6");
    assert_eq!((first.0, continued.0, last.0), (0, 0, 0));
    close(first.1, 36.);
    close(continued.1, 243.);
    close(first.2, last.2);
    let second = locate(&l, "2Note2Line1");
    assert_eq!(second.0, 1);
    close(second.1, 36.);
}

#[test]
fn trailing_footnote_carry_does_not_open_extra_page_when_column_available() {
    let mut b = String::new();
    for i in 1..=14 {
        b += &note_body_line(i, (i == 14).then_some(1), false);
    }
    b += &sect("nextPage", TWO);
    let Some((l, s)) = render_notes(&b, &[6]) else {
        return;
    };
    assert_eq!((l.pages.len(), s.partial_columns), (1, 0));
    close(locate(&l, "1Note1Line1").1, 36.);
    close(locate(&l, "Note1Line6").1, 243.);
}

#[test]
fn unsupported_note_column_configuration_still_reports_partial() {
    let body = note_body_line(1, Some(1), false);
    let b = body.clone() + &sect("nextPage", UNEQUAL);
    let Some((_, s)) = render_notes(&b, &[1]) else {
        return;
    };
    assert!(s.partial_columns > 0);
    let b = body
        + &sect("nextPage", TWO).replace(
            "<w:sectPr>",
            r#"<w:sectPr><w:footnotePr><w:pos w:val="beneathText"/></w:footnotePr>"#,
        );
    assert!(parse(&b).footnote_layout_unmodelled);
    let (_, s) = render_notes(&b, &[1]).unwrap();
    assert!(s.partial_columns > 0);
}

#[test]
fn simultaneous_new_note_and_continuation_use_full_column_rule() {
    let mut b = String::new();
    for i in 1..=34 {
        b += &note_body_line(
            i,
            if i == 14 {
                Some(1)
            } else if i == 17 {
                Some(2)
            } else {
                None
            },
            false,
        );
    }
    b += &sect("nextPage", TWO);
    let Some((l, s)) = render_notes(&b, &[6, 4]) else {
        return;
    };
    assert_eq!((l.pages.len(), s.partial_columns), (2, 0));
    let a = locate(&l, "Note1Line2");
    let b = locate(&l, "2Note2Line1");
    assert_eq!((a.0, b.0), (0, 0));
    close(a.1, 243.);
    close(b.1, 243.);
    let continued_rule = l.pages[0]
        .rects
        .iter()
        .find(|r| r.h < 1.0 && r.w > 160.)
        .unwrap();
    close(l.pages[0].setup.margin_left + continued_rule.x, 243.);
    close(continued_rule.w, 171.);
}

#[test]
fn inline_page_break_after_split_note_uses_continuation_column() {
    let mut b = String::new();
    for i in 1..=14 {
        b += &note_body_line(i, (i == 14).then_some(1), false);
    }
    b += &para(r#"<w:br w:type="page"/><w:t>Following</w:t>"#);
    b += &sect("nextPage", TWO);
    let Some((l, s)) = render_notes(&b, &[6]) else {
        return;
    };
    assert_eq!((l.pages.len(), s.partial_columns), (1, 0));
    close(locate(&l, "Following").1, 243.);
    close(locate(&l, "Note1Line6").1, 243.);
}

fn uniform_flow_table(n: usize, header: bool) -> String {
    let mut t = String::from(
        r#"<w:tbl><w:tblPr><w:tblW w:w="3000" w:type="dxa"/><w:tblLayout w:type="fixed"/><w:tblBorders><w:top w:val="single" w:sz="4"/><w:bottom w:val="single" w:sz="4"/><w:left w:val="single" w:sz="4"/><w:right w:val="single" w:sz="4"/><w:insideH w:val="single" w:sz="4"/><w:insideV w:val="single" w:sz="4"/></w:tblBorders></w:tblPr><w:tblGrid><w:gridCol w:w="1500"/><w:gridCol w:w="1500"/></w:tblGrid>"#,
    );
    for i in 1..=n {
        t += "<w:tr>";
        if header && i == 1 {
            t += "<w:trPr><w:tblHeader/></w:trPr>";
        }
        for k in ['A', 'B'] {
            t += &format!(
                r#"<w:tc><w:tcPr><w:tcW w:w="1500" w:type="dxa"/></w:tcPr>{}</w:tc>"#,
                para(&format!("<w:t>Cell{k}{i:02}</w:t>"))
            );
        }
        t += "</w:tr>";
    }
    t += "</w:tbl>";
    t
}

#[test]
fn continuous_equal_columns_balance_whole_table_rows() {
    let b = lines(34)
        + &uniform_flow_table(10, false)
        + &para("<w:t>After table</w:t>")
        + &carrier(&sect("nextPage", TWO))
        + &para("<w:t>After full width</w:t>")
        + &sect("continuous", r#"<w:cols w:num="1"/>"#);
    let Some((l, s)) = render(&b) else { return };
    assert_eq!((l.pages.len(), s.partial_columns), (2, 0));
    for i in 1..=10 {
        let a = locate(&l, &format!("CellA{i:02}"));
        let b = locate(&l, &format!("CellB{i:02}"));
        assert_eq!(a.0, b.0);
        assert_eq!(a.0, 1);
        close(a.2, b.2);
        assert_eq!(a.1 > 200., i > 5);
        assert_eq!(b.1 > 200., i > 5);
    }
    let tail = locate(&l, "After full width");
    assert_eq!(tail.0, 1);
    close(tail.1, 36.);
    assert!(tail.2 < locate(&l, "CellA05").2);
    assert!(tail.2 < locate(&l, "After table").2);
}

#[test]
fn continuous_column_tables_with_header_replay_still_partial() {
    let b = lines(2)
        + &uniform_flow_table(10, true)
        + &carrier(&sect("nextPage", TWO))
        + &para("<w:t>After full width</w:t>")
        + &sect("continuous", r#"<w:cols w:num="1"/>"#);
    let Some((_, s)) = render(&b) else { return };
    assert!(s.partial_columns > 0);
}

#[test]
fn three_column_row_balance_retains_partial_for_unverified_cuts() {
    let b = lines(1)
        + &uniform_flow_table(8, false)
        + &carrier(&sect("nextPage", r#"<w:cols w:num="3" w:space="720"/>"#))
        + &para("<w:t>After full width</w:t>")
        + &sect("continuous", r#"<w:cols w:num="1"/>"#);
    let Some((_, s)) = render(&b) else { return };
    assert!(s.partial_columns > 0);
}
