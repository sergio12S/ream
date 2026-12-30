mod common;
use ream_core::{
    doc::parse_document,
    model::*,
    styles::{parse_styles, StyleTable},
    theme::Theme,
};
use std::{collections::HashMap, io::Write};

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

#[test]
fn run_shading_follows_the_style_cascade() {
    let styles = r#"
        <w:style w:type="paragraph" w:styleId="P"><w:rPr><w:shd w:val="clear" w:fill="FF0000"/></w:rPr></w:style>
        <w:style w:type="character" w:styleId="C"><w:rPr><w:shd w:val="clear" w:fill="00FF00"/></w:rPr></w:style>"#;
    let d = parse(
        &format!(
            r#"<w:p><w:pPr><w:pStyle w:val="P"/></w:pPr><w:r><w:t>A</w:t></w:r>{RUN_YELLOW}<w:r><w:rPr><w:rStyle w:val="C"/></w:rPr><w:t>B</w:t></w:r><w:r><w:rPr><w:shd w:val="clear" w:fill="auto"/></w:rPr><w:t>C</w:t></w:r><w:r><w:rPr><w:shd w:val="pct20" w:fill="auto"/></w:rPr><w:t>D</w:t></w:r></w:p>"#
        ),
        styles,
    );
    let p = d.paragraphs().next().unwrap();
    let got: Vec<_> = p.runs.iter().map(|r| r.format.shade).collect();
    assert_eq!(
        got,
        vec![
            Some(ParagraphShade::Solid(0xff0000)),
            Some(ParagraphShade::Solid(0xffff00)),
            Some(ParagraphShade::Solid(0x00ff00)),
            Some(ParagraphShade::Clear),
            Some(ParagraphShade::Unsupported),
        ]
    );
}

#[test]
fn cell_paragraph_and_mark_shading_are_not_run_shading() {
    let styles = r#"
        <w:style w:type="table" w:styleId="T"><w:tblPr/><w:tcPr><w:shd w:val="clear" w:fill="FF0000"/></w:tcPr><w:tblStylePr w:type="firstRow"><w:tcPr><w:shd w:val="clear" w:fill="00FF00"/></w:tcPr></w:tblStylePr></w:style>"#;
    let d = parse(
        r#"<w:tbl><w:tblPr><w:tblStyle w:val="T"/><w:shd w:val="clear" w:fill="0000FF"/></w:tblPr><w:tr><w:tc><w:tcPr><w:shd w:val="clear" w:fill="FFFF00"/></w:tcPr><w:p><w:pPr><w:shd w:val="clear" w:fill="FFFF00"/><w:rPr><w:shd w:val="clear" w:fill="FFFF00"/></w:rPr></w:pPr><w:r><w:t>A</w:t></w:r></w:p></w:tc></w:tr></w:tbl>"#,
        styles,
    );
    let c = &d.tables().next().unwrap().row_items[0].cells[0];
    assert_eq!(c.shade, Some(0xffff00));
    assert_eq!(c.paras[0].shade, Some(ParagraphShade::Solid(0xffff00)));
    assert_eq!(c.paras[0].runs[0].format.shade, None);
}

#[test]
fn visible_run_shading_is_counted_until_it_is_painted() {
    let Some(font) = common::font_path() else {
        return;
    };
    let count = |name: &str, body: &str| {
        let base = std::env::temp_dir().join(format!("ream-run-shd-{name}-{}", std::process::id()));
        let (src, out) = (base.with_extension("docx"), base.with_extension("pdf"));
        let mut zip = zip::ZipWriter::new(std::fs::File::create(&src).unwrap());
        zip.start_file(
            "word/document.xml",
            zip::write::SimpleFileOptions::default(),
        )
        .unwrap();
        write!(zip, r#"<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body>{body}</w:body></w:document>"#).unwrap();
        zip.finish().unwrap();
        let st = ream_core::convert(&src, &out, &font, 10.5, true).unwrap();
        let _ = std::fs::remove_file(src);
        let _ = std::fs::remove_file(out);
        st.unsupported_objects
    };
    let run = |pr: &str| format!("<w:p><w:r><w:rPr>{pr}</w:rPr><w:t>A</w:t></w:r></w:p>");
    assert_eq!(count("plain", &run("")), 0);
    assert_eq!(
        count("auto", &run(r#"<w:shd w:val="clear" w:fill="auto"/>"#)),
        0
    );
    assert_eq!(
        count("solid", &run(r#"<w:shd w:val="clear" w:fill="FFFF00"/>"#)),
        1
    );
    assert_eq!(count("cell", &cell("", RUN_YELLOW)), 1);
    assert_eq!(
        count(
            "covered",
            &run(r#"<w:highlight w:val="red"/><w:shd w:val="clear" w:fill="FFFF00"/>"#)
        ),
        0
    );
}
