mod common;
use ream_core::{
    doc::parse_document, font::FontSet, layout::layout, model::*, styles::parse_styles,
    theme::Theme,
};
use std::collections::HashMap;
fn parse(body: &str, styles: &str) -> Doc {
    let x = format!(
        r#"<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body>{body}<w:sectPr><w:pgSz w:w="6000" w:h="10000"/><w:pgMar w:top="720" w:bottom="720" w:left="720" w:right="720"/></w:sectPr></w:body></w:document>"#
    );
    let styles = format!(
        r#"<w:styles xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main">{styles}</w:styles>"#
    );
    parse_document(
        &x,
        &parse_styles(&styles, &Theme::default()),
        &Theme::default(),
        &HashMap::new(),
    )
}

#[test]
fn borders_cascade_per_edge_and_clear() {
    let styles = r#"<w:style w:type="paragraph" w:styleId="B"><w:pPr><w:pBdr><w:top w:val="single" w:sz="8" w:space="4" w:color="FF0000"/><w:bottom w:val="single" w:sz="16" w:space="3" w:color="00FF00"/></w:pBdr></w:pPr></w:style>"#;
    let body = r#"<w:p><w:pPr><w:pStyle w:val="B"/><w:pBdr><w:top w:val="nil"/></w:pBdr></w:pPr><w:r><w:t>A</w:t></w:r></w:p>"#;
    let d = parse(body, styles);
    let p = d.paragraphs().next().unwrap();
    assert_eq!(p.borders.edges[0].unwrap().stroke.width, 0.);
    let e = p.borders.edges[2].unwrap();
    assert_eq!(e.stroke.width, 2.);
    assert_eq!(e.stroke.color, 0x00ff00);
    assert_eq!(e.space, 3.);
}
#[test]
fn adjacent_frames_merge_and_between_takes_nine_points() {
    let b = r#"<w:pBdr><w:top w:val="single" w:sz="8" w:space="4"/><w:bottom w:val="single" w:sz="8" w:space="4"/><w:between w:val="single" w:sz="8" w:space="4"/></w:pBdr>"#;
    let p = |t| {
        format!(
            r#"<w:p><w:pPr>{b}<w:spacing w:before="0" w:after="0" w:line="360" w:lineRule="exact"/></w:pPr><w:r><w:t>{t}</w:t></w:r></w:p>"#
        )
    };
    let body = format!("{}{}", p("A"), p("B"));
    let d = parse(&body, "");
    let Some(path) = common::font_path() else {
        return;
    };
    let set = FontSet::new(&path).unwrap();
    let (l, _) = layout(&d, &set, &HashMap::new(), 10.5, &HashMap::new());
    let page = &l.pages[0];
    assert_eq!(page.lines.len(), 2);
    assert!((page.lines[0].baseline - page.lines[1].baseline - 27.).abs() < 0.05);
    let bands: Vec<_> = page.rects.iter().filter(|r| r.fill == Some(0)).collect();
    assert_eq!(bands.len(), 3);
}

#[test]
fn double_horizontal_reserves_gap_and_paints_two_distinct_bands() {
    let body = r#"<w:p><w:pPr><w:pBdr><w:top w:val="double" w:sz="6" w:space="4" w:color="FF0000"/><w:bottom w:val="double" w:sz="6" w:space="4" w:color="FF0000"/></w:pBdr><w:spacing w:before="0" w:after="0" w:line="360" w:lineRule="exact"/></w:pPr><w:r><w:t>A</w:t></w:r></w:p><w:p><w:pPr><w:spacing w:before="0" w:after="0" w:line="360" w:lineRule="exact"/></w:pPr><w:r><w:t>B</w:t></w:r></w:p>"#;
    let d = parse(body, "");
    let Some(path) = common::font_path() else {
        return;
    };
    let set = FontSet::new(&path).unwrap();
    let (l, _) = layout(&d, &set, &HashMap::new(), 10.5, &HashMap::new());
    let page = &l.pages[0];
    let mut bands: Vec<_> = page
        .rects
        .iter()
        .filter(|r| r.fill == Some(0xff0000))
        .collect();
    assert_eq!(bands.len(), 4);
    bands.sort_by(|a, b| a.y.total_cmp(&b.y));
    for pair in bands.chunks(2) {
        assert!((pair[0].h - 0.75).abs() < 0.01);
        assert!((pair[1].h - 0.75).abs() < 0.01);
        assert!((pair[1].y - pair[0].y - 1.5).abs() < 0.01);
    }
    assert!((page.lines[0].baseline - page.lines[1].baseline - 24.25).abs() < 0.05);
}

#[test]
fn double_frame_corners_leave_inner_and_outer_gaps_open() {
    let b = ["top", "left", "bottom", "right"]
        .map(|edge| format!(r#"<w:{edge} w:val="double" w:sz="12" w:space="4" w:color="FF0000"/>"#))
        .join("");
    let body = format!(
        r#"<w:p><w:pPr><w:pBdr>{b}</w:pBdr><w:spacing w:before="0" w:after="0" w:line="360" w:lineRule="exact"/></w:pPr><w:r><w:t>A</w:t></w:r></w:p>"#
    );
    let d = parse(&body, "");
    let Some(path) = common::font_path() else {
        return;
    };
    let set = FontSet::new(&path).unwrap();
    let (l, _) = layout(&d, &set, &HashMap::new(), 10.5, &HashMap::new());
    let bands: Vec<_> = l.pages[0]
        .rects
        .iter()
        .filter(|r| r.fill == Some(0xff0000))
        .collect();
    assert_eq!(bands.len(), 8);
    let x = bands.iter().map(|r| r.x).fold(f32::INFINITY, f32::min);
    let y = bands.iter().map(|r| r.y).fold(f32::INFINITY, f32::min);
    let painted = |x, y| {
        bands
            .iter()
            .any(|r| x > r.x && x < r.x + r.w && y > r.y && y < r.y + r.h)
    };
    assert!(painted(x + 0.75, y + 0.75));
    assert!(painted(x + 3.75, y + 3.75));
    assert!(!painted(x + 2.25, y + 2.25));
}

#[test]
fn double_between_rule_allocates_collapsed_gap_after_then_before() {
    let b = r#"<w:pBdr><w:between w:val="double" w:sz="6" w:space="4" w:color="FF0000"/></w:pBdr>"#;
    let p = |t, before, after| {
        format!(
            r#"<w:p><w:pPr>{b}<w:spacing w:before="{before}" w:after="{after}" w:line="360" w:lineRule="exact"/></w:pPr><w:r><w:t>{t}</w:t></w:r></w:p>"#
        )
    };
    // The extra 1pt of collapsed before belongs below the between-rule.
    let d = parse(&format!("{}{}", p("A", 0, 60), p("B", 80, 0)), "");
    let Some(path) = common::font_path() else {
        return;
    };
    let set = FontSet::new(&path).unwrap();
    let (l, _) = layout(&d, &set, &HashMap::new(), 10.5, &HashMap::new());
    let page = &l.pages[0];
    let mut bands: Vec<_> = page
        .rects
        .iter()
        .filter(|r| r.fill == Some(0xff0000))
        .collect();
    bands.sort_by(|a, b| a.y.total_cmp(&b.y));
    assert_eq!(bands.len(), 2);
    let next = &page.lines[1];
    let top = next.baseline + next.box_offsets.unwrap()[0];
    assert!((bands[0].y - top - 5.).abs() < 0.01);
}
