//! Word single-bottom paragraph borders inside ordinary table cells.
mod common;
use ream_core::{
    doc::parse_document, font::FontSet, layout::layout, styles::StyleTable, theme::Theme,
};
use std::collections::HashMap;

const FRAME: &str =
    r#"<w:pBdr><w:bottom w:val="single" w:sz="8" w:space="4" w:color="FF0000"/></w:pBdr>"#;
fn p(text: &str, frame: &str) -> String {
    format!(
        r#"<w:p><w:pPr>{frame}<w:spacing w:before="0" w:after="0" w:line="360" w:lineRule="exact"/></w:pPr><w:r><w:t>{text}</w:t></w:r></w:p>"#
    )
}
fn table(content: &str) -> String {
    format!(
        r#"<w:tbl><w:tblPr><w:tblW w:w="3000" w:type="dxa"/><w:tblLayout w:type="fixed"/></w:tblPr><w:tblGrid><w:gridCol w:w="3000"/></w:tblGrid><w:tr><w:tc><w:tcPr><w:tcW w:w="3000" w:type="dxa"/><w:tcMar><w:left w:w="0" w:type="dxa"/><w:right w:w="0" w:type="dxa"/></w:tcMar></w:tcPr>{content}</w:tc></w:tr></w:tbl>"#
    )
}
fn render(content: &str) -> Option<ream_core::layout::Layout> {
    let x = format!(
        r#"<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body>{content}<w:sectPr><w:pgSz w:w="6000" w:h="8000"/><w:pgMar w:top="720" w:bottom="720" w:left="720" w:right="720"/></w:sectPr></w:body></w:document>"#
    );
    let d = parse_document(
        &x,
        &StyleTable::default(),
        &Theme::default(),
        &HashMap::new(),
    );
    let font = common::font_path()?;
    let set = FontSet::new(&font)?;
    let (l, _) = layout(&d, &set, &HashMap::new(), 12., &HashMap::new());
    Some(l)
}
#[test]
fn adjacent_cell_frames_share_one_bottom_rule_and_reserve() {
    let body = table(&(p("First", FRAME) + &p("Second", FRAME) + &p("Plain", "")));
    let Some(l) = render(&body) else { return };
    let page = &l.pages[0];
    let y: Vec<_> = page.lines.iter().map(|l| l.baseline).collect();
    assert_eq!(y.len(), 3);
    assert!((y[0] - y[1] - 18.).abs() < 0.05);
    assert!((y[1] - y[2] - 23.).abs() < 0.05);
    let red: Vec<_> = page
        .rects
        .iter()
        .filter(|r| r.fill == Some(0xff0000))
        .collect();
    assert_eq!(red.len(), 1);
    assert!((red[0].h - 1.).abs() < 0.05);
    assert!((red[0].w - 153.).abs() < 0.05);
    assert!((red[0].x + 1.5).abs() < 0.05);
    let [top, bottom] = page.lines[1].box_offsets.unwrap();
    assert!(
        (top - bottom - 18.).abs() < 0.05,
        "highlight line box must not contain frame reserve"
    );
}
#[test]
fn explicit_breaks_get_only_final_bottom_rule() {
    let pp = format!(
        r#"<w:p><w:pPr>{FRAME}<w:spacing w:before="0" w:after="0" w:line="360" w:lineRule="exact"/></w:pPr><w:r><w:t>First</w:t><w:br/><w:t>Second</w:t><w:br/><w:t>Third</w:t></w:r></w:p>"#
    );
    let Some(l) = render(&table(&(pp + &p("Next", "")))) else {
        return;
    };
    let page = &l.pages[0];
    assert_eq!(
        page.rects
            .iter()
            .filter(|r| r.fill == Some(0xff0000))
            .count(),
        1
    );
    let y: Vec<_> = page.lines.iter().map(|l| l.baseline).collect();
    assert_eq!(y.len(), 4);
    assert!((y[2] - y[3] - 23.).abs() < 0.05);
}

#[test]
fn exact_row_and_prescribed_center_slack_remain_unpainted() {
    let a = table(&p("Exact", FRAME)).replace(
        "<w:tr>",
        r#"<w:tr><w:trPr><w:trHeight w:val="400" w:hRule="exact"/></w:trPr>"#,
    );
    let b = table(&p("Centered", FRAME))
        .replace(
            "<w:tr>",
            r#"<w:tr><w:trPr><w:trHeight w:val="1000" w:hRule="atLeast"/></w:trPr>"#,
        )
        .replace("</w:tcPr>", "<w:vAlign w:val=\"center\"/></w:tcPr>");
    for body in [a, b] {
        let Some(l) = render(&body) else { return };
        assert!(l
            .pages
            .iter()
            .flat_map(|p| p.rects.iter())
            .all(|r| r.fill != Some(0xff0000)));
    }
}
