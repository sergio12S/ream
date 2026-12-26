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
fn inherited_nil_clear_and_pattern_shading() {
    let styles = r#"<w:style w:type="paragraph" w:styleId="P"><w:pPr><w:shd w:val="clear" w:fill="FF0000"/></w:pPr></w:style>"#;
    let d = parse(
        r#"<w:p><w:pPr><w:pStyle w:val="P"/></w:pPr><w:r><w:t>A</w:t></w:r></w:p><w:p><w:pPr><w:pStyle w:val="P"/><w:shd w:val="nil"/></w:pPr><w:r><w:t>B</w:t></w:r></w:p><w:p><w:pPr><w:pStyle w:val="P"/><w:shd w:val="clear" w:fill="auto"/></w:pPr><w:r><w:t>C</w:t></w:r></w:p><w:p><w:pPr><w:shd w:val="pct20" w:fill="00FF00"/></w:pPr><w:r><w:t>D</w:t></w:r></w:p>"#,
        styles,
    );
    let got: Vec<_> = d.paragraphs().map(|p| p.shade).collect();
    assert_eq!(
        got,
        vec![
            Some(ParagraphShade::Solid(0xff0000)),
            Some(ParagraphShade::Solid(0xff0000)),
            Some(ParagraphShade::Clear),
            Some(ParagraphShade::Unsupported)
        ]
    );
}
#[test]
fn shade_band_honors_indents_and_actual_line_height() {
    let d = parse(
        r#"<w:p><w:pPr><w:shd w:val="clear" w:fill="FF0000"/><w:spacing w:line="360" w:lineRule="exact" w:after="120"/><w:ind w:left="360" w:right="720" w:firstLine="240"/></w:pPr><w:r><w:t>A</w:t></w:r></w:p><w:p><w:pPr><w:shd w:val="clear" w:fill="0000FF"/><w:spacing w:line="360" w:lineRule="exact"/><w:ind w:left="360" w:right="720"/></w:pPr><w:r><w:t>B</w:t></w:r></w:p>"#,
        "",
    );
    let Some(path) = common::font_path() else {
        return;
    };
    let set = FontSet::new(&path).unwrap();
    let (l, _) = layout(&d, &set, &HashMap::new(), 10.5, &HashMap::new());
    let bands: Vec<_> = l.pages[0]
        .rects
        .iter()
        .filter(|r| r.fill.is_some())
        .collect();
    assert_eq!(bands.len(), 2);
    assert!((bands[0].x - 16.5).abs() < 0.05);
    assert!((bands[0].w - 177.0).abs() < 0.05);
    assert!((bands[0].h - 24.0).abs() < 0.05);
    assert!((bands[1].h - 18.0).abs() < 0.05);
}
