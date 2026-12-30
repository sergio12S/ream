use ream_core::{
    doc::parse_document,
    model::*,
    styles::{parse_styles, StyleTable},
    theme::Theme,
};
use std::collections::HashMap;

const RUN_YELLOW: &str =
    r#"<w:r><w:rPr><w:shd w:val="clear" w:fill="FFFF00"/></w:rPr><w:t>A</w:t></w:r>"#;

fn styles(xml: &str) -> StyleTable {
    parse_styles(
        &format!(
            r#"<w:styles xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main">{xml}</w:styles>"#
        ),
        &Theme::default(),
    )
}

fn parse(body: &str, style_xml: &str) -> Doc {
    parse_document(
        &format!(
            r#"<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body>{body}<w:sectPr/></w:body></w:document>"#
        ),
        &styles(style_xml),
        &Theme::default(),
        &HashMap::new(),
    )
}

fn cell(tc_pr: &str, runs: &str) -> String {
    format!(r#"<w:tbl><w:tr><w:tc><w:tcPr>{tc_pr}</w:tcPr><w:p>{runs}</w:p></w:tc></w:tr></w:tbl>"#)
}

#[test]
fn run_shading_leaves_the_table_cell_alone() {
    let shade = |tc_pr| {
        let d = parse(&cell(tc_pr, RUN_YELLOW), "");
        let t = d.tables().next().unwrap();
        t.row_items[0].cells[0].shade
    };
    assert_eq!(shade(""), None);
    assert_eq!(
        shade(r#"<w:shd w:val="clear" w:fill="FF0000"/>"#),
        Some(0xff0000)
    );
}
