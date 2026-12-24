use std::collections::HashMap;

use ream_core::doc::parse_document;
use ream_core::model::{Block, LineRule, Paragraph};
use ream_core::styles::{parse_styles, StyleTable};
use ream_core::theme::Theme;

fn styles_xml(inner: &str) -> String {
    format!(
        r#"<w:styles xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main">{inner}</w:styles>"#
    )
}

fn parse_paras(inner: &str, styles: &StyleTable) -> Vec<Paragraph> {
    let xml = format!(
        r#"<?xml version="1.0"?><w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body>{inner}</w:body></w:document>"#
    );
    let doc = parse_document(
        &xml,
        styles,
        &Theme::default(),
        &HashMap::<String, usize>::new(),
    );
    doc.blocks
        .into_iter()
        .filter_map(|b| match b {
            Block::Para(p) => Some(p),
            _ => None,
        })
        .collect()
}

#[test]
fn undefined_or_non_paragraph_pstyle_uses_default_paragraph_style() {
    let sx = styles_xml(
        r#"<w:docDefaults><w:rPrDefault><w:rPr><w:sz w:val="20"/></w:rPr></w:rPrDefault><w:pPrDefault><w:pPr><w:spacing w:after="20" w:line="240" w:lineRule="auto"/></w:pPr></w:pPrDefault></w:docDefaults>
           <w:style w:type="paragraph" w:styleId="Normal" w:default="1"><w:pPr><w:spacing w:before="40" w:after="80" w:line="300" w:lineRule="auto"/></w:pPr><w:rPr><w:sz w:val="28"/></w:rPr></w:style>
           <w:style w:type="character" w:styleId="CharEm"><w:rPr><w:sz w:val="18"/></w:rPr></w:style>"#,
    );
    let styles = parse_styles(&sx, &Theme::default());
    let paras = parse_paras(
        r#"<w:p><w:r><w:t>plain</w:t></w:r></w:p>
           <w:p><w:pPr><w:pStyle w:val="Missing"/></w:pPr><w:r><w:t>undef</w:t></w:r></w:p>
           <w:p><w:pPr><w:pStyle w:val="CharEm"/></w:pPr><w:r><w:t>charp</w:t></w:r></w:p>"#,
        &styles,
    );
    assert_eq!(paras.len(), 3);
    assert_eq!(paras[1].style_id.as_deref(), Some("Missing"));
    assert_eq!(paras[2].style_id.as_deref(), Some("CharEm"));
    for p in &paras {
        assert_eq!(
            p.mark.size_hp,
            Some(28),
            "size_hp must fall back to Normal sz"
        );
        assert_eq!(
            p.runs.first().and_then(|r| r.format.size_hp),
            Some(28),
            "run size_hp must fall back to Normal sz"
        );
        assert!((p.before - 2.0).abs() < 1e-4);
        assert!((p.after - 4.0).abs() < 1e-4);
        assert_eq!(p.line_rule, LineRule::Multiple(1.25));
    }
}

#[test]
fn defined_style_without_based_on_uses_doc_defaults_and_builtin_spacing() {
    let sx = styles_xml(
        r#"<w:docDefaults><w:rPrDefault><w:rPr><w:sz w:val="20"/></w:rPr></w:rPrDefault></w:docDefaults>
           <w:style w:type="paragraph" w:styleId="Normal" w:default="1"><w:pPr><w:spacing w:after="120"/></w:pPr><w:rPr><w:sz w:val="28"/></w:rPr></w:style>
           <w:style w:type="paragraph" w:styleId="Custom"><w:pPr><w:spacing w:after="40"/></w:pPr><w:rPr><w:sz w:val="18"/></w:rPr></w:style>
           <w:style w:type="paragraph" w:styleId="Bare"><w:pPr><w:jc w:val="left"/></w:pPr></w:style>"#,
    );
    let styles = parse_styles(&sx, &Theme::default());
    let paras = parse_paras(
        r#"<w:p><w:pPr><w:pStyle w:val="Custom"/></w:pPr><w:r><w:t>a</w:t></w:r></w:p>
           <w:p><w:pPr><w:pStyle w:val="Bare"/></w:pPr><w:r><w:t>b</w:t></w:r></w:p>
           <w:p><w:pPr><w:pStyle w:val="Normal"/></w:pPr><w:r><w:t>c</w:t></w:r></w:p>"#,
        &styles,
    );
    // No pPrDefault in docDefaults: builtin line=278 and after=8pt apply when omitted.
    assert_eq!(paras[0].mark.size_hp, Some(18));
    assert!((paras[0].after - 2.0).abs() < 1e-4);
    assert_eq!(paras[0].line_rule, LineRule::Multiple(278.0 / 240.0));
    assert_eq!(
        paras[1].mark.size_hp,
        Some(20),
        "docDefaults sz wins over 11pt builtin"
    );
    assert!((paras[1].after - 8.0).abs() < 1e-4);
    assert!(
        (paras[2].after - 6.0).abs() < 1e-4,
        "Normal explicit after overrides builtin 8pt"
    );
    assert_eq!(paras[2].line_rule, LineRule::Multiple(278.0 / 240.0));
}

#[test]
fn missing_size_defaults_to_11pt_and_explicit_pprdefault_seeds_single_spacing() {
    let sx = styles_xml(
        r#"<w:docDefaults><w:pPrDefault><w:pPr><w:jc w:val="left"/></w:pPr></w:pPrDefault></w:docDefaults>
           <w:style w:type="paragraph" w:styleId="Normal" w:default="1"/>"#,
    );
    let styles = parse_styles(&sx, &Theme::default());
    assert_eq!(styles.defaults.size_hp, Some(22));
    let base = styles.base_para();
    assert_eq!(base.before, Some(0.0));
    assert_eq!(base.after, Some(0.0));
    assert_eq!(base.line_rule, Some(LineRule::Multiple(1.0)));
    let paras = parse_paras(
        r#"<w:p><w:pPr><w:spacing w:after="60"/></w:pPr><w:r><w:t>x</w:t></w:r></w:p>"#,
        &styles,
    );
    assert_eq!(paras[0].mark.size_hp, Some(22));
    assert!((paras[0].after - 3.0).abs() < 1e-4);
    assert_eq!(
        paras[0].line_rule,
        LineRule::Multiple(1.0),
        "omitted paragraph line keeps cascade line"
    );
}

#[test]
fn explicit_doc_defaults_values_override_builtin_seeds() {
    let sx = styles_xml(
        r#"<w:docDefaults><w:rPrDefault><w:rPr><w:sz w:val="24"/></w:rPr></w:rPrDefault><w:pPrDefault><w:pPr><w:spacing w:before="30" w:after="50" w:line="360" w:lineRule="auto"/></w:pPr></w:pPrDefault></w:docDefaults>
           <w:style w:type="paragraph" w:styleId="Normal" w:default="1"/>"#,
    );
    let styles = parse_styles(&sx, &Theme::default());
    assert_eq!(styles.defaults.size_hp, Some(24));
    let base = styles.base_para();
    assert_eq!(base.before, Some(1.5));
    assert_eq!(base.after, Some(2.5));
    assert_eq!(base.line_rule, Some(LineRule::Multiple(1.5)));
}

#[test]
fn style_table_default_container_remains_unseeded() {
    let st = StyleTable::default();
    assert!(!st.has_ppr_default);
    assert!(!st.has_rpr_default);
    assert_eq!(st.para_defaults.after, None);
    assert_eq!(st.para_defaults.line_rule, None);
    assert_eq!(st.defaults.size_hp, None);
}

#[test]
fn empty_rpr_default_seeds_tnr_10pt_and_dengxian_ea() {
    let sx = styles_xml(r#"<w:docDefaults><w:rPrDefault/></w:docDefaults>"#);
    let styles = parse_styles(&sx, &Theme::default());
    assert!(styles.has_rpr_default);
    assert_eq!(styles.defaults.size_hp, Some(20));
    assert_eq!(
        styles.defaults.font_ascii.as_deref(),
        Some("Times New Roman")
    );
    assert_eq!(styles.defaults.font_ea.as_deref(), Some("等线"));
}

#[test]
fn missing_rpr_default_uses_11pt_theme_latin_or_dengxian() {
    let sx = styles_xml(r#"<w:docDefaults><w:pPrDefault/></w:docDefaults>"#);
    let plain = parse_styles(&sx, &Theme::default());
    assert!(!plain.has_rpr_default);
    assert_eq!(plain.defaults.size_hp, Some(22));
    assert_eq!(plain.defaults.font_ascii.as_deref(), Some("等线"));
    assert_eq!(plain.defaults.font_ea.as_deref(), Some("等线"));

    let mut theme = Theme::default();
    theme.minor.latin = "Calibri".into();
    theme.minor.hans = "SimSun".into();
    let themed = parse_styles(&sx, &theme);
    assert_eq!(themed.defaults.font_ascii.as_deref(), Some("Calibri"));
    assert_eq!(themed.defaults.font_ea.as_deref(), Some("SimSun"));
}

#[test]
fn theme_still_overrides_when_rpr_default_is_present_without_fonts() {
    let sx = styles_xml(
        r#"<w:docDefaults><w:rPrDefault><w:rPr><w:lang w:val="en-US"/></w:rPr></w:rPrDefault></w:docDefaults>"#,
    );
    let mut theme = Theme::default();
    theme.minor.latin = "Calibri".into();
    theme.minor.hans = "SimSun".into();
    let styles = parse_styles(&sx, &theme);
    assert_eq!(styles.defaults.size_hp, Some(20));
    assert_eq!(
        styles.defaults.font_ascii.as_deref(),
        Some("Times New Roman")
    );
    assert_eq!(styles.defaults.font_ea.as_deref(), Some("SimSun"));
}

#[test]
fn partial_rpr_default_rfonts_and_style_values_keep_explicit_fields() {
    let sx = styles_xml(
        r#"<w:docDefaults><w:rPrDefault><w:rPr><w:rFonts w:ascii="Arial"/><w:sz w:val="26"/></w:rPr></w:rPrDefault></w:docDefaults>
           <w:style w:type="paragraph" w:styleId="Normal" w:default="1"><w:rPr><w:rFonts w:eastAsia="SimHei"/></w:rPr></w:style>"#,
    );
    let styles = parse_styles(&sx, &Theme::default());
    assert_eq!(styles.defaults.size_hp, Some(26));
    assert_eq!(styles.defaults.font_ascii.as_deref(), Some("Arial"));
    assert_eq!(styles.defaults.font_ea.as_deref(), Some("等线"));
    let resolved = styles.resolve("Normal");
    assert_eq!(resolved.font_ascii.as_deref(), Some("Arial"));
    assert_eq!(resolved.font_ea.as_deref(), Some("SimHei"));
}
