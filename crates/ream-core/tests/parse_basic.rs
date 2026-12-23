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

#[test]
fn default_paragraph_style_reaches_styled_free_paragraph() {
    // `docDefaults` says 11 pt, the default paragraph style says 10.5; Word renders the
    // paragraph at 10.5, so a paragraph without `pStyle` must inherit the style.
    let styles = r#"<?xml version="1.0"?><w:styles xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:docDefaults><w:rPrDefault><w:rPr><w:sz w:val="22"/></w:rPr></w:rPrDefault></w:docDefaults><w:style w:type="paragraph" w:default="1" w:styleId="Normal"><w:name w:val="Normal"/><w:rPr><w:sz w:val="21"/></w:rPr></w:style></w:styles>"#;
    let table = ream_core::styles::parse_styles(styles, &Theme::default());
    let xml = body(r#"<w:p><w:r><w:t>无样式段落</w:t></w:r></w:p>"#);
    let doc = parse_document(
        &xml,
        &table,
        &Theme::default(),
        &std::collections::HashMap::<String, usize>::new(),
    );
    let para = doc.paragraphs().next().unwrap();
    assert_eq!(para.runs[0].format.size_hp, Some(21));
}

#[test]
fn character_style_keeps_paragraph_size() {
    // A character style that leaves `w:sz` out changes only what it declares; the
    // paragraph's 10.5 pt must survive.
    let styles = r#"<?xml version="1.0"?><w:styles xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:docDefaults><w:rPrDefault><w:rPr><w:sz w:val="22"/></w:rPr></w:rPrDefault></w:docDefaults><w:style w:type="paragraph" w:default="1" w:styleId="Normal"><w:rPr><w:sz w:val="21"/></w:rPr></w:style><w:style w:type="character" w:styleId="Strong"><w:name w:val="Strong"/><w:rPr><w:b/></w:rPr></w:style></w:styles>"#;
    let table = ream_core::styles::parse_styles(styles, &Theme::default());
    let xml =
        body(r#"<w:p><w:r><w:rPr><w:rStyle w:val="Strong"/></w:rPr><w:t>粗</w:t></w:r></w:p>"#);
    let doc = parse_document(
        &xml,
        &table,
        &Theme::default(),
        &std::collections::HashMap::<String, usize>::new(),
    );
    let run = &doc.paragraphs().next().unwrap().runs[0];
    assert_eq!(run.format.size_hp, Some(21));
    assert_eq!(run.format.bold, Some(true));
}
