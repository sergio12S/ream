use std::collections::HashMap;

use ream_core::doc::parse_document;
use ream_core::styles::{parse_styles, StyleTable};
use ream_core::theme::Theme;

fn body(inner: &str) -> String {
    format!(
        r#"<?xml version="1.0"?><w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body>{inner}</w:body></w:document>"#
    )
}

fn texts(xml: &str, styles: &StyleTable) -> Vec<String> {
    let doc = parse_document(xml, styles, &Theme::default(), &HashMap::new());
    doc.paragraphs().map(|p| p.text()).collect()
}

#[test]
fn direct_caps_uppercases_letters_only() {
    let xml = body(
        r#"<w:p><w:r><w:rPr><w:caps/></w:rPr><w:t>Chapter 1: Infectious &amp; parasitic (2026)</w:t></w:r></w:p>"#,
    );
    assert_eq!(
        texts(&xml, &StyleTable::default()),
        vec!["CHAPTER 1: INFECTIOUS & PARASITIC (2026)"]
    );
}

#[test]
fn caps_supports_non_latin_letters() {
    let xml =
        body(r#"<w:p><w:r><w:rPr><w:caps/></w:rPr><w:t>Техническое задание</w:t></w:r></w:p>"#);
    assert_eq!(
        texts(&xml, &StyleTable::default()),
        vec!["ТЕХНИЧЕСКОЕ ЗАДАНИЕ"]
    );
}

#[test]
fn caps_inherited_through_based_on_style_chain() {
    let styles = parse_styles(
        r#"<?xml version="1.0"?><w:styles xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main">
          <w:style w:type="paragraph" w:styleId="ChapterName"><w:rPr><w:caps/></w:rPr></w:style>
          <w:style w:type="paragraph" w:styleId="ChapterNumber"><w:basedOn w:val="ChapterName"/><w:rPr><w:b/></w:rPr></w:style>
        </w:styles>"#,
        &Theme::default(),
    );
    let xml = body(
        r#"<w:p><w:pPr><w:pStyle w:val="ChapterNumber"/></w:pPr><w:r><w:t>Certain infectious diseases</w:t></w:r></w:p>"#,
    );
    assert_eq!(texts(&xml, &styles), vec!["CERTAIN INFECTIOUS DISEASES"]);
}

#[test]
fn caps_zero_disables_style_caps() {
    let styles = parse_styles(
        r#"<?xml version="1.0"?><w:styles xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main">
          <w:style w:type="paragraph" w:styleId="AllCaps"><w:rPr><w:caps/></w:rPr></w:style>
        </w:styles>"#,
        &Theme::default(),
    );
    let xml = body(
        r#"<w:p><w:pPr><w:pStyle w:val="AllCaps"/></w:pPr><w:r><w:t>mixed</w:t></w:r><w:r><w:rPr><w:caps w:val="0"/></w:rPr><w:t> Mixed</w:t></w:r></w:p>"#,
    );
    assert_eq!(texts(&xml, &styles), vec!["MIXED Mixed"]);
}

#[test]
fn character_style_caps_and_direct_override() {
    let styles = parse_styles(
        r#"<?xml version="1.0"?><w:styles xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main">
          <w:style w:type="character" w:styleId="CapsChar"><w:rPr><w:caps/></w:rPr></w:style>
        </w:styles>"#,
        &Theme::default(),
    );
    let xml = body(
        r#"<w:p><w:r><w:rPr><w:rStyle w:val="CapsChar"/></w:rPr><w:t>via rStyle</w:t></w:r><w:r><w:rPr><w:rStyle w:val="CapsChar"/><w:caps w:val="0"/></w:rPr><w:t> plain</w:t></w:r></w:p>"#,
    );
    assert_eq!(texts(&xml, &styles), vec!["VIA RSTYLE plain"]);
}

#[test]
fn field_instruction_not_affected_by_caps() {
    let xml = body(
        r#"<w:p><w:r><w:rPr><w:caps/></w:rPr><w:fldChar w:fldCharType="begin"/></w:r><w:r><w:rPr><w:caps/></w:rPr><w:instrText xml:space="preserve"> pageref bm1 </w:instrText></w:r><w:r><w:fldChar w:fldCharType="separate"/></w:r><w:r><w:rPr><w:caps/></w:rPr><w:t>3</w:t></w:r><w:r><w:fldChar w:fldCharType="end"/></w:r></w:p><w:p><w:bookmarkStart w:id="1" w:name="bm1"/><w:r><w:t>target</w:t></w:r><w:bookmarkEnd w:id="1"/></w:p>"#,
    );
    let doc = parse_document(
        &xml,
        &StyleTable::default(),
        &Theme::default(),
        &HashMap::new(),
    );
    let p = doc.paragraphs().next().unwrap();
    assert!(p.runs.iter().any(|r| r.page_ref.as_deref() == Some("bm1")));
}
