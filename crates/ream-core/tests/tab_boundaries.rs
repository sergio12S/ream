mod common;

use ream_core::doc::parse_document;
use ream_core::font::FontSet;
use ream_core::layout::{layout, Layout};
use ream_core::styles::StyleTable;
use ream_core::theme::Theme;
use std::collections::HashMap;

const PAGE: &str = r#"<w:sectPr><w:pgSz w:w="12240" w:h="15840"/><w:pgMar w:top="1800" w:right="1800" w:bottom="1800" w:left="1800" w:header="720" w:footer="720"/></w:sectPr>"#;

fn render(inner: &str) -> Option<Layout> {
    let font = common::font_path()?;
    let xml = format!(
        r#"<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body>{inner}{PAGE}</w:body></w:document>"#
    );
    let doc = parse_document(
        &xml,
        &StyleTable::default(),
        &Theme::default(),
        &HashMap::new(),
    );
    let set = FontSet::new(&font).expect("font");
    Some(layout(&doc, &set, &HashMap::new(), 12.0, &HashMap::new()).0)
}

fn para(stop: u32, align: &str, extra: &str, content: &str) -> String {
    format!(
        r#"<w:p><w:pPr><w:tabs><w:tab w:val="{align}" w:pos="{stop}" w:leader="dot"/></w:tabs>{extra}</w:pPr><w:r><w:t>Chapter one</w:t><w:tab/><w:t>{content}</w:t></w:r></w:p>"#
    )
}

fn text(line: &ream_core::layout::Line) -> String {
    line.glyphs.iter().map(|g| g.ch).collect()
}

#[test]
fn explicit_right_stop_can_enter_page_margin() {
    let Some(lay) = render(&para(9360, "right", "", "123")) else {
        return;
    };
    let lines = &lay.pages[0].lines;
    assert_eq!(lines.len(), 1);
    let l = &lines[0];
    assert!(text(l).starts_with("Chapter one"));
    assert!(text(l).ends_with("123"));
    let last = l.glyphs.last().unwrap();
    assert!((last.x + last.adv - 468.0).abs() < 0.5);
}

#[test]
fn explicit_margin_stop_obeys_indent_and_alignment() {
    for (align, indent) in [
        ("right", ""),
        ("right", r#"<w:ind w:left="720" w:right="360"/>"#),
        ("left", ""),
        ("center", ""),
    ] {
        let Some(lay) = render(&para(9360, align, indent, "123")) else {
            return;
        };
        let lines = &lay.pages[0].lines;
        assert_eq!(lines.len(), 1, "{align}: {indent}");
        let g: Vec<_> = lines[0]
            .glyphs
            .iter()
            .filter(|g| g.ch.is_ascii_digit())
            .collect();
        assert_eq!(g.len(), 3);
        let start = g[0].x;
        let end = g[2].x + g[2].adv;
        let actual = match align {
            "left" => start,
            "center" => (start + end) / 2.0,
            _ => end,
        };
        assert!((actual - 468.0).abs() < 0.5, "{align}: {actual}");
    }
}

#[test]
fn margin_permission_does_not_extend_ordinary_lines() {
    let words = "ordinary text ".repeat(20);
    let p = para(9360, "right", "", &format!("123</w:t><w:br/><w:t>{words}"));
    let Some(lay) = render(&p) else { return };
    let lines = &lay.pages[0].lines;
    assert!(text(&lines[0]).ends_with("123"));
    assert!(lines.len() > 2);
    for l in &lines[1..] {
        assert!(l.glyphs.iter().all(|g| g.x + g.adv <= 432.5));
    }
}

#[test]
fn out_of_page_stop_never_paints_leaders_or_words_outside_page() {
    let Some(lay) = render(&para(10600, "right", "", "123")) else {
        return;
    };
    let lines = &lay.pages[0].lines;
    let s: String = lines.iter().map(text).collect();
    assert!(s.contains("123"));
    assert!(lines
        .iter()
        .flat_map(|l| &l.glyphs)
        .all(|g| g.x + g.adv <= 522.5));
}

#[test]
fn table_tab_never_overflows_neighbor_cell() {
    let p = para(9360, "right", "", "123");
    let table = format!(
        r#"<w:tbl><w:tblPr><w:tblW w:w="8640" w:type="dxa"/><w:tblLayout w:type="fixed"/></w:tblPr><w:tblGrid><w:gridCol w:w="4320"/><w:gridCol w:w="4320"/></w:tblGrid><w:tr><w:tc><w:tcPr><w:tcW w:w="4320" w:type="dxa"/></w:tcPr>{p}</w:tc><w:tc><w:tcPr><w:tcW w:w="4320" w:type="dxa"/></w:tcPr><w:p><w:r><w:t>Neighbor</w:t></w:r></w:p></w:tc></w:tr></w:tbl>"#
    );
    let Some(lay) = render(&table) else { return };
    let lines = &lay.pages[0].lines;
    let s: String = lines.iter().map(text).collect();
    assert!(s.contains("123"));
    assert!(lines
        .iter()
        .filter(|l| !text(l).contains("Neighbor"))
        .flat_map(|l| &l.glyphs)
        .all(|g| g.x + g.adv <= 216.5));
}

#[test]
fn ordinary_tab_field_still_wraps_at_body_margin() {
    let long = "ordinary text ".repeat(25);
    let Some(lay) = render(&para(3600, "left", "", &long)) else {
        return;
    };
    let lines = &lay.pages[0].lines;
    assert!(lines.len() > 2);
    assert!(lines[0].glyphs.iter().any(|g| g.ch == '.'));
    assert!(lines
        .iter()
        .flat_map(|l| &l.glyphs)
        .all(|g| g.x + g.adv <= 432.5));
}

#[test]
fn second_explicit_tab_has_its_own_bound() {
    let p = r#"<w:p><w:pPr><w:tabs><w:tab w:val="right" w:pos="9000"/><w:tab w:val="right" w:pos="10000"/></w:tabs></w:pPr><w:r><w:t>Chapter one</w:t><w:tab/><w:t>12</w:t><w:tab/><w:t>34</w:t><w:tab/><w:t>Ordinary next field</w:t></w:r></w:p>"#;
    let Some(lay) = render(p) else { return };
    let lines = &lay.pages[0].lines;
    assert_eq!(lines.len(), 2);
    let g: Vec<_> = lines[0]
        .glyphs
        .iter()
        .filter(|g| g.ch.is_ascii_digit())
        .collect();
    assert_eq!(g.len(), 4);
    assert!((g[1].x + g[1].adv - 450.0).abs() < 0.5);
    assert!((g[3].x + g[3].adv - 500.0).abs() < 0.5);
    assert!(text(&lines[1]).contains("Ordinary next field"));
    assert!(lines[1].glyphs.iter().all(|g| g.x + g.adv <= 432.5));
}

#[test]
fn keep_next_measurement_matches_body_tab_layout() {
    // Body is 612 pt high; 29 lines at 20pt leave 32pt. A two-line
    // keepNext chain must therefore move as a group, never split from a
    // disagreement between the preflight and real field layout.
    let sp = r#"<w:spacing w:after="0" w:line="400" w:lineRule="exact"/>"#;
    let filler =
        format!(r#"<w:p><w:pPr>{sp}</w:pPr><w:r><w:t>filler</w:t></w:r></w:p>"#).repeat(29);
    let chain = para(9360, "right", &format!("{sp}<w:keepNext/>"), "123");
    let next =
        format!(r#"<w:p><w:pPr>{sp}</w:pPr><w:r><w:t>Following paragraph</w:t></w:r></w:p>"#);
    let Some(lay) = render(&(filler + &chain + &next)) else {
        return;
    };
    assert_eq!(lay.pages.len(), 2);
    assert!(lay.pages[1].lines.iter().any(|l| text(l).ends_with("123")));
    assert!(lay.pages[1]
        .lines
        .iter()
        .any(|l| text(l).contains("Following paragraph")));
}

#[test]
fn keep_next_chain_stays_when_one_margin_tab_line_fits() {
    // 28 * 20pt leaves 52pt. Two ordinary lines fit, three do not.
    let sp = r#"<w:spacing w:after="0" w:line="400" w:lineRule="exact"/>"#;
    let filler =
        format!(r#"<w:p><w:pPr>{sp}</w:pPr><w:r><w:t>filler</w:t></w:r></w:p>"#).repeat(28);
    let chain = para(9360, "right", &format!("{sp}<w:keepNext/>"), "123");
    let next =
        format!(r#"<w:p><w:pPr>{sp}</w:pPr><w:r><w:t>Following paragraph</w:t></w:r></w:p>"#);
    let Some(lay) = render(&(filler + &chain + &next)) else {
        return;
    };
    assert_eq!(lay.pages.len(), 1);
    assert!(lay.pages[0].lines.iter().any(|l| text(l).ends_with("123")));
    assert!(lay.pages[0]
        .lines
        .iter()
        .any(|l| text(l).contains("Following paragraph")));
}

#[test]
fn decimal_margin_tab_aligns_decimal_point() {
    let Some(lay) = render(&para(9360, "decimal", "", "12.34")) else {
        return;
    };
    let lines = &lay.pages[0].lines;
    assert_eq!(lines.len(), 1);
    let glyphs = &lines[0].glyphs;
    let dot = &glyphs[glyphs.len() - 3];
    assert_eq!(dot.ch, '.');
    assert!((dot.x - 468.0).abs() < 0.5);
}

#[test]
fn default_tab_does_not_inherit_margin_permission() {
    let Some(lay) =
        render(r#"<w:p><w:r><w:t>X</w:t><w:tab/><w:t>Y</w:t><w:tab/><w:t>Z</w:t></w:r></w:p>"#)
    else {
        return;
    };
    let g = &lay.pages[0].lines[0].glyphs;
    assert_eq!(g.len(), 3);
    assert!((g[1].x - 36.0).abs() < 0.5);
    assert!((g[2].x - 72.0).abs() < 0.5);
}

#[test]
fn header_footer_tabs_are_bounded_by_their_region() {
    let Some(font) = common::font_path() else {
        return;
    };
    let parse = |p: &str| {
        let xml = format!(
            r#"<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body>{p}{PAGE}</w:body></w:document>"#
        );
        parse_document(
            &xml,
            &StyleTable::default(),
            &Theme::default(),
            &HashMap::new(),
        )
    };
    let mut doc = parse(r#"<w:p><w:r><w:t>Body</w:t></w:r></w:p>"#);
    doc.headers
        .push(Box::new(parse(&para(8000, "right", "", "123"))));
    doc.footers
        .push(Box::new(parse(&para(9360, "right", "", "456"))));
    for s in &mut doc.sections {
        s.header_slot[0] = Some(0);
        s.footer_slot[0] = Some(0);
    }
    let set = FontSet::new(&font).expect("font");
    let lay = layout(&doc, &set, &HashMap::new(), 12.0, &HashMap::new()).0;
    let lines = &lay.pages[0].lines;
    let header = lines.iter().find(|l| text(l).ends_with("123")).unwrap();
    let footer = lines.iter().find(|l| text(l).ends_with("456")).unwrap();
    let last = header.glyphs.last().unwrap();
    assert!((last.x + last.adv - 400.0).abs() < 0.5);
    assert!(footer.glyphs.iter().all(|g| g.x + g.adv <= 432.5));
}
