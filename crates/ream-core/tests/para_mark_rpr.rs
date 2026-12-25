use std::collections::HashMap;

use ream_core::doc::parse_document;
use ream_core::model::{Paragraph, Vert};
use ream_core::styles::{parse_styles, StyleTable};
use ream_core::theme::Theme;

fn body(inner: &str) -> String {
    format!(
        r#"<?xml version="1.0"?><w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body>{inner}</w:body></w:document>"#
    )
}

fn styled() -> StyleTable {
    parse_styles(
        r#"<?xml version="1.0"?><w:styles xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main">
<w:docDefaults><w:rPrDefault><w:rPr><w:rFonts w:ascii="Georgia" w:hAnsi="Georgia"/><w:sz w:val="22"/></w:rPr></w:rPrDefault></w:docDefaults>
<w:style w:type="paragraph" w:default="1" w:styleId="Normal"><w:rPr><w:rFonts w:ascii="Calibri" w:hAnsi="Calibri"/><w:sz w:val="24"/></w:rPr></w:style>
<w:style w:type="paragraph" w:styleId="P1"><w:rPr><w:rFonts w:ascii="Times New Roman" w:hAnsi="Times New Roman"/><w:color w:val="111111"/><w:sz w:val="20"/></w:rPr></w:style>
</w:styles>"#,
        &Theme::default(),
    )
}

const MARK_RPR: &str = r#"<w:rPr><w:rFonts w:ascii="Arial" w:hAnsi="Arial"/><w:b/><w:color w:val="FF0000"/><w:sz w:val="36"/><w:position w:val="12"/><w:vertAlign w:val="superscript"/></w:rPr>"#;

fn assert_run_inherits_pstyle(run_fmt: &ream_core::model::Format, size_hp: u16) {
    assert_eq!(run_fmt.font_ascii.as_deref(), Some("Times New Roman"));
    assert_eq!(run_fmt.size_hp, Some(size_hp));
    assert_eq!(run_fmt.color, Some(0x111111));
    assert!(!run_fmt.bold.unwrap_or(false));
    assert_eq!(run_fmt.vert, None);
    assert_eq!(run_fmt.position, None);
}

#[test]
fn pmark_rpr_does_not_style_text_runs_but_sizes_mark() {
    let xml = body(&format!(
        r#"<w:p><w:pPr><w:pStyle w:val="P1"/>{MARK_RPR}</w:pPr><w:r><w:t>plain</w:t></w:r><w:r><w:rPr><w:sz w:val="20"/></w:rPr><w:t>sized</w:t></w:r></w:p>"#
    ));
    let doc = parse_document(&xml, &styled(), &Theme::default(), &HashMap::new());
    let p: &Paragraph = doc.paragraphs().next().expect("paragraph");
    assert_eq!(p.runs.len(), 2);
    assert_run_inherits_pstyle(&p.runs[0].format, 20);
    assert_run_inherits_pstyle(&p.runs[1].format, 20);
    assert_eq!(p.mark.font_ascii.as_deref(), Some("Arial"));
    assert_eq!(p.mark.size_hp, Some(36));
    assert_eq!(p.mark.bold, Some(true));
}

#[test]
fn pmark_rpr_does_not_override_default_style_on_unstyled_para() {
    let xml = body(
        r#"<w:p><w:pPr><w:rPr><w:rFonts w:ascii="Arial" w:hAnsi="Arial"/><w:sz w:val="18"/></w:rPr></w:pPr><w:r><w:t>body</w:t></w:r></w:p>"#,
    );
    let doc = parse_document(&xml, &styled(), &Theme::default(), &HashMap::new());
    let p = doc.paragraphs().next().expect("paragraph");
    assert_eq!(p.runs[0].format.font_ascii.as_deref(), Some("Calibri"));
    assert_eq!(p.runs[0].format.size_hp, Some(24));
    assert_eq!(p.mark.font_ascii.as_deref(), Some("Arial"));
    assert_eq!(p.mark.size_hp, Some(18));
}

#[test]
fn pmark_vert_and_position_stay_off_scripts_in_text_runs() {
    let xml = body(
        r#"<w:p><w:pPr><w:pStyle w:val="P1"/><w:rPr><w:vertAlign w:val="subscript"/><w:position w:val="-8"/></w:rPr></w:pPr><w:r><w:t>x</w:t></w:r></w:p>"#,
    );
    let doc = parse_document(&xml, &styled(), &Theme::default(), &HashMap::new());
    let p = doc.paragraphs().next().expect("paragraph");
    assert_eq!(p.runs[0].format.vert, None::<Vert>);
    assert_eq!(p.runs[0].format.position, None);
    assert_eq!(p.mark.vert, Some(Vert::Subscript));
    assert_eq!(p.mark.position, Some(-8));
}

#[test]
fn pmark_rfonts_does_not_leak_into_table_cell_runs() {
    let xml = body(
        r#"<w:tbl><w:tblGrid><w:gridCol w:w="4000"/></w:tblGrid><w:tr><w:tc><w:p><w:pPr><w:pStyle w:val="P1"/><w:rPr><w:rFonts w:ascii="Arial" w:hAnsi="Arial"/><w:sz w:val="21"/></w:rPr></w:pPr><w:r><w:rPr><w:sz w:val="20"/></w:rPr><w:t>cell</w:t></w:r></w:p></w:tc></w:tr></w:tbl>"#,
    );
    let doc = parse_document(&xml, &styled(), &Theme::default(), &HashMap::new());
    let t = doc.tables().next().expect("table");
    let p = &t.row_items[0].cells[0].paras[0];
    assert_eq!(p.runs.len(), 1);
    assert_eq!(
        p.runs[0].format.font_ascii.as_deref(),
        Some("Times New Roman")
    );
    assert_eq!(p.runs[0].format.size_hp, Some(20));
    assert_eq!(p.runs[0].format.color, Some(0x111111));
}
