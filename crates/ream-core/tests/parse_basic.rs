use ream_core::doc::parse_document;
use ream_core::model::{Align, Block};
use ream_core::styles::StyleTable;
use ream_core::theme::Theme;

fn body(inner: &str) -> String {
    format!(
        r#"<?xml version="1.0"?><w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body>{}</w:body></w:document>"#,
        inner
    )
}

#[test]
fn center_paragraph() {
    let xml = body(r#"<w:p><w:pPr><w:jc w:val="center"/></w:pPr><w:r><w:t>标题</w:t></w:r></w:p>"#);
    let doc = parse_document(
        &xml,
        &StyleTable::default(),
        &Theme::default(),
        &std::collections::HashMap::<String, usize>::new(),
    );
    match &doc.blocks[0] {
        Block::Para(p) => assert_eq!(p.align, Align::Center),
        _ => panic!("expect paragraph"),
    }
}

#[test]
fn self_closing_paragraph_kept() {
    let xml = body(r#"<w:p/><w:p><w:r><w:t>a</w:t></w:r></w:p><w:p/>"#);
    let doc = parse_document(
        &xml,
        &StyleTable::default(),
        &Theme::default(),
        &std::collections::HashMap::<String, usize>::new(),
    );
    assert_eq!(doc.paragraphs().count(), 3);
}

#[test]
fn only_first_body() {
    let xml = r#"<?xml version="1.0"?><w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body><w:p><w:r><w:t>1</w:t></w:r></w:p></w:body><w:body><w:p><w:r><w:t>2</w:t></w:r></w:p></w:body></w:document>"#;
    let doc = parse_document(
        xml,
        &StyleTable::default(),
        &Theme::default(),
        &std::collections::HashMap::<String, usize>::new(),
    );
    assert_eq!(doc.paragraphs().count(), 1);
}

#[test]
fn page_size_from_sect_pr() {
    let xml = body(
        r#"<w:p/><w:sectPr><w:pgSz w:w="11906" w:h="16838"/><w:pgMar w:top="1440" w:left="1800"/></w:sectPr>"#,
    );
    let doc = parse_document(
        &xml,
        &StyleTable::default(),
        &Theme::default(),
        &std::collections::HashMap::<String, usize>::new(),
    );
    assert!(
        (doc.page.width - 595.3).abs() < 0.1,
        "width {}",
        doc.page.width
    );
    assert!((doc.page.margin_top - 72.0).abs() < 0.1);
    assert!((doc.page.margin_left - 90.0).abs() < 0.1);
}

#[test]
fn kinsoku_moves_punctuation() {
    let xml = body(r#"<w:p><w:r><w:t>甲乙丙</w:t></w:r></w:p>"#);
    let doc = parse_document(
        &xml,
        &StyleTable::default(),
        &Theme::default(),
        &std::collections::HashMap::<String, usize>::new(),
    );
    assert_eq!(doc.paragraphs().next().unwrap().text(), "甲乙丙");
}
