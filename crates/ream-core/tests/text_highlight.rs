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
fn inherited_and_direct_highlighting() {
    let d = parse(
        r#"<w:p><w:pPr><w:pStyle w:val="P"/></w:pPr><w:r><w:t>A</w:t></w:r><w:r><w:rPr><w:highlight w:val="none"/></w:rPr><w:t>B</w:t></w:r><w:r><w:rPr><w:rStyle w:val="C"/></w:rPr><w:t>C</w:t></w:r><w:r><w:rPr><w:highlight w:val="red"/></w:rPr><w:t>D</w:t></w:r><w:r><w:rPr><w:highlight w:val="bogus"/></w:rPr><w:t>E</w:t></w:r></w:p>"#,
        r#"<w:style w:type="paragraph" w:styleId="P"><w:rPr><w:highlight w:val="yellow"/></w:rPr></w:style><w:style w:type="character" w:styleId="C"><w:rPr><w:highlight w:val="cyan"/></w:rPr></w:style>"#,
    );
    let p = d.paragraphs().next().unwrap();
    let got: Vec<_> = p.runs.iter().map(|r| r.format.highlight).collect();
    assert_eq!(
        got,
        vec![
            Some(Highlight::Rgb(0xffff00)),
            Some(Highlight::Clear),
            Some(Highlight::Rgb(0xffff00)),
            Some(Highlight::Rgb(0xff0000)),
            Some(Highlight::Unsupported)
        ]
    );
}

#[test]
fn exact_highlight_uses_whole_linebox() {
    let d = parse(
        r#"<w:p><w:pPr><w:spacing w:line="400" w:lineRule="exact"/></w:pPr><w:r><w:rPr><w:sz w:val="24"/><w:highlight w:val="yellow"/></w:rPr><w:t>A</w:t></w:r><w:r><w:rPr><w:sz w:val="30"/><w:highlight w:val="red"/></w:rPr><w:t>B</w:t></w:r></w:p>"#,
        "",
    );
    let Some(path) = common::font_path() else {
        return;
    };
    let set = FontSet::new(&path).unwrap();
    let (l, _) = layout(&d, &set, &HashMap::new(), 10.5, &HashMap::new());
    let line = &l.pages[0].lines[0];
    let [t, b] = line.box_offsets.unwrap();
    assert!((t - b - 20.0).abs() < 0.02);
    assert_eq!(
        line.glyphs.iter().map(|g| g.highlight).collect::<Vec<_>>(),
        vec![Some(0xffff00), Some(0xff0000)]
    );
}
