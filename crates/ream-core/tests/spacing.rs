//! Adjacent paragraph `after` and `before` spacing coalesces with `max`, not addition.

mod common;

use std::collections::HashMap;
use std::io::Write;
use std::path::Path;

fn fixture_xml(first_after: u32, second_before: u32) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body>
<w:p><w:pPr><w:spacing w:before="0" w:after="{first_after}" w:line="400" w:lineRule="exact"/></w:pPr><w:r><w:t>alpha</w:t></w:r></w:p>
<w:p><w:pPr><w:spacing w:before="{second_before}" w:after="0" w:line="400" w:lineRule="exact"/></w:pPr><w:r><w:t>beta</w:t></w:r></w:p>
<w:sectPr><w:pgSz w:w="11906" w:h="16838"/><w:pgMar w:top="1440" w:right="1440" w:bottom="1440" w:left="1440" w:header="851" w:footer="992" w:gutter="0"/></w:sectPr>
</w:body></w:document>"#
    )
}

const CONTENT_TYPES: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">
<Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/>
<Default Extension="xml" ContentType="application/xml"/>
<Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/>
</Types>"#;

const ROOT_RELS: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
<Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="word/document.xml"/>
</Relationships>"#;

fn write_fixture(path: &Path, document: &str) -> zip::result::ZipResult<()> {
    let mut zip = zip::ZipWriter::new(std::fs::File::create(path)?);
    let opts = zip::write::SimpleFileOptions::default();
    for (name, body) in [
        ("[Content_Types].xml", CONTENT_TYPES),
        ("_rels/.rels", ROOT_RELS),
        ("word/document.xml", document),
    ] {
        zip.start_file(name, opts)?;
        zip.write_all(body.as_bytes())?;
    }
    zip.finish()?;
    Ok(())
}

fn baseline_gap(dir: &Path, name: &str, font: &Path, after: u32, before: u32) -> f32 {
    let docx = dir.join(format!("{name}.docx"));
    write_fixture(&docx, &fixture_xml(after, before)).expect("fixture");
    let parsed = ream_core::parse_file(&docx).expect("parse");
    let set = ream_core::font::FontSet::new(font).expect("font");
    let (layout, _) =
        ream_core::layout::layout(&parsed.doc, &set, &HashMap::new(), 10.5, &HashMap::new());
    assert_eq!(layout.pages.len(), 1, "{name} should stay on one page");
    let lines = &layout.pages[0].lines;
    assert_eq!(lines.len(), 2, "{name} should produce two lines");
    let _ = std::fs::remove_file(&docx);
    lines[0].baseline - lines[1].baseline
}

#[test]
fn paragraph_spacing_takes_max_of_after_and_before() {
    let Some(font) = common::font_path() else {
        return;
    };
    let dir = std::env::temp_dir().join("ream-spacing-max");
    std::fs::create_dir_all(&dir).expect("temp dir");

    // 20 pt exact line height plus max(8 pt after, 24 pt before) = 44 pt, not 20 + 8 + 24.
    let g1 = baseline_gap(&dir, "after8-before24", &font, 160, 480);
    assert!((g1 - 44.0).abs() < 0.05, "expected 44 pt gap, got {g1}");

    // 20 pt exact line height plus max(8 pt after, 4 pt before) = 28 pt.
    let g2 = baseline_gap(&dir, "after8-before4", &font, 160, 80);
    assert!((g2 - 28.0).abs() < 0.05, "expected 28 pt gap, got {g2}");
}

fn write_docx_with_styles(path: &Path, document: &str, styles: &str) -> zip::result::ZipResult<()> {
    let rels = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
<Relationship Id="rIdStyles" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles" Target="styles.xml"/>
</Relationships>"#;
    let mut zip = zip::ZipWriter::new(std::fs::File::create(path)?);
    let opts = zip::write::SimpleFileOptions::default();
    for (name, body) in [
        ("[Content_Types].xml", CONTENT_TYPES),
        ("_rels/.rels", ROOT_RELS),
        ("word/_rels/document.xml.rels", rels),
        ("word/document.xml", document),
        ("word/styles.xml", styles),
    ] {
        zip.start_file(name, opts)?;
        zip.write_all(body.as_bytes())?;
    }
    zip.finish()?;
    Ok(())
}

#[test]
fn table_style_line_rule_applies_unless_paragraph_overrides() {
    let Some(font) = common::font_path() else {
        return;
    };
    let dir = std::env::temp_dir().join("ream-table-style-line");
    std::fs::create_dir_all(&dir).expect("temp dir");

    let styles = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<w:styles xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main">
<w:docDefaults><w:pPrDefault><w:pPr><w:spacing w:after="200" w:line="276" w:lineRule="auto"/></w:pPr></w:pPrDefault></w:docDefaults>
<w:style w:type="table" w:default="1" w:styleId="TableNormal"><w:name w:val="Normal Table"/></w:style>
<w:style w:type="table" w:styleId="TableGrid"><w:name w:val="Table Grid"/><w:basedOn w:val="TableNormal"/><w:pPr><w:spacing w:after="0" w:line="240" w:lineRule="auto"/></w:pPr></w:style>
</w:styles>"#;

    // Row pairs: (0,1) inherit tblStyle line=240, (2,3) set explicit line=480 on each paragraph.
    let mut rows = String::new();
    for r in 0..4 {
        let spacing = if r >= 2 {
            r#"<w:pPr><w:spacing w:line="480" w:lineRule="auto"/></w:pPr>"#
        } else {
            ""
        };
        rows.push_str(&format!(
            r#"<w:tr><w:tc><w:p>{spacing}<w:r><w:t>row {r}</w:t></w:r></w:p></w:tc></w:tr>"#
        ));
    }
    let document = format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body>
<w:tbl><w:tblPr><w:tblStyle w:val="TableGrid"/></w:tblPr>
<w:tblGrid><w:gridCol w:w="4000"/></w:tblGrid>
{rows}
</w:tbl>
<w:sectPr><w:pgSz w:w="11906" w:h="16838"/><w:pgMar w:top="1440" w:right="1440" w:bottom="1440" w:left="1440"/></w:sectPr>
</w:body></w:document>"#
    );
    let docx = dir.join("tbl-style-line.docx");
    write_docx_with_styles(&docx, &document, styles).expect("fixture");
    let parsed = ream_core::parse_file(&docx).expect("parse");
    let set = ream_core::font::FontSet::new(&font).expect("font");
    let (layout, _) =
        ream_core::layout::layout(&parsed.doc, &set, &HashMap::new(), 10.5, &HashMap::new());
    assert_eq!(layout.pages.len(), 1, "table should stay on one page");
    let baselines: Vec<f32> = layout.pages[0].lines.iter().map(|l| l.baseline).collect();
    assert_eq!(baselines.len(), 4, "expected four row baselines");
    let _ = std::fs::remove_file(&docx);

    let single = baselines[0] - baselines[1];
    let single_2 = baselines[1] - baselines[2];
    let double = baselines[2] - baselines[3];
    // All adjacent row pairs 0-1, 1-2 use the table style's line=240 (20% tighter than docDefaults 276).
    assert!(
        (single - single_2).abs() < 0.05,
        "table style spacing mismatch: {single} vs {single_2}"
    );
    assert!(
        double > single * 1.8,
        "direct paragraph spacing must override table style: double={double}, single={single}"
    );
}
