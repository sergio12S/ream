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

#[test]
fn table_cell_trailing_after_sets_row_pitch_by_cascade() {
    let dir = std::env::temp_dir().join("ream-cell-trailing-after");
    std::fs::create_dir_all(&dir).expect("temp dir");
    let styles = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<w:styles xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main">
<w:docDefaults><w:pPrDefault><w:pPr><w:spacing w:after="200" w:line="276" w:lineRule="auto"/></w:pPr></w:pPrDefault></w:docDefaults>
<w:style w:type="table" w:default="1" w:styleId="TableNormal"><w:name w:val="Normal Table"/></w:style>
<w:style w:type="table" w:styleId="TableGrid"><w:name w:val="Table Grid"/><w:basedOn w:val="TableNormal"/><w:pPr><w:spacing w:after="0"/></w:pPr></w:style>
<w:style w:type="paragraph" w:styleId="CellSp"><w:name w:val="Cell Sp"/><w:pPr><w:spacing w:after="120"/></w:pPr></w:style>
</w:styles>"#;
    // Row 0 relies on tblStyle after=0; row 1 pStyle after=6pt; row 2 direct after=8pt; row 3 direct after=0.
    let mk_row = |ppr: &str, text: &str| {
        format!(
            r#"<w:tr><w:tc><w:tcPr><w:tcW w:w="4000" w:type="dxa"/></w:tcPr><w:p><w:pPr>{ppr}</w:pPr><w:r><w:t>{text}</w:t></w:r></w:p></w:tc></w:tr>"#
        )
    };
    let rows = mk_row(r#"<w:spacing w:line="400" w:lineRule="exact"/>"#, "r0")
        + &mk_row(
            r#"<w:pStyle w:val="CellSp"/><w:spacing w:line="400" w:lineRule="exact" w:after="120"/>"#,
            "r1",
        )
        + &mk_row(
            r#"<w:spacing w:line="400" w:lineRule="exact" w:after="160"/>"#,
            "r2",
        )
        + &mk_row(
            r#"<w:spacing w:line="400" w:lineRule="exact" w:after="0"/>"#,
            "r3",
        )
        + &mk_row(
            r#"<w:spacing w:line="400" w:lineRule="exact" w:after="0"/>"#,
            "r4",
        );
    let document = format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body>
<w:tbl><w:tblPr><w:tblStyle w:val="TableGrid"/></w:tblPr><w:tblGrid><w:gridCol w:w="4000"/></w:tblGrid>{rows}</w:tbl>
<w:sectPr><w:pgSz w:w="11906" w:h="16838"/><w:pgMar w:top="1440" w:right="1440" w:bottom="1440" w:left="1440"/></w:sectPr>
</w:body></w:document>"#
    );
    let docx = dir.join("cell-after.docx");
    write_docx_with_styles(&docx, &document, styles).expect("fixture");
    let parsed = ream_core::parse_file(&docx).expect("parse");
    let _ = std::fs::remove_file(&docx);

    let tbl = parsed.doc.tables().next().expect("table");
    let afters: Vec<f32> = (0..5)
        .map(|r| tbl.row_items[r].cells[0].paras[0].after)
        .collect();
    assert_eq!(
        afters,
        vec![0.0, 6.0, 8.0, 0.0, 0.0],
        "effective cell after cascade"
    );

    let Some(font) = common::font_path() else {
        return;
    };
    let set = ream_core::font::FontSet::new(&font).expect("font");
    let (lo, _) =
        ream_core::layout::layout(&parsed.doc, &set, &HashMap::new(), 10.5, &HashMap::new());
    assert_eq!(lo.pages.len(), 1);
    let b: Vec<f32> = lo.pages[0].lines.iter().map(|l| l.baseline).collect();
    assert_eq!(b.len(), 5, "one line per row");
    let g01 = b[0] - b[1];
    let g12 = b[1] - b[2];
    let g23 = b[2] - b[3];
    let g34 = b[3] - b[4];
    assert!(
        (g34 - g01).abs() < 0.05,
        "equal after gives equal pitch: {g01} vs {g34}"
    );
    assert!(
        (g12 - g01 - 6.0).abs() < 0.05,
        "after=6pt adds 6pt to pitch: {g12} vs {g01}"
    );
    assert!(
        (g23 - g01 - 8.0).abs() < 0.05,
        "after=8pt adds 8pt to pitch: {g23} vs {g01}"
    );
}

#[test]
fn non_grid_multiple_spacing_hangs_extra_leading_below_baseline() {
    let Some(font) = common::font_path() else {
        return;
    };
    let dir = std::env::temp_dir().join("ream-non-grid-half-leading");
    std::fs::create_dir_all(&dir).expect("temp dir");
    let set = ream_core::font::FontSet::new(&font).expect("font");

    let layout_for = |line: &str| {
        let document = format!(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body>
<w:p><w:pPr><w:spacing w:before="0" w:after="0" w:line="{line}" w:lineRule="auto"/></w:pPr><w:r><w:rPr><w:sz w:val="24"/></w:rPr><w:t>First line of text</w:t></w:r></w:p>
<w:p><w:pPr><w:spacing w:before="0" w:after="0" w:line="{line}" w:lineRule="auto"/></w:pPr><w:r><w:rPr><w:sz w:val="24"/></w:rPr><w:t>Second line of text</w:t></w:r></w:p>
<w:sectPr><w:pgSz w:w="11906" w:h="16838"/><w:pgMar w:top="1440" w:right="1440" w:bottom="1440" w:left="1440" w:header="720" w:footer="720"/></w:sectPr>
</w:body></w:document>"#
        );
        let docx = dir.join(format!("line-{line}.docx"));
        let styles = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<w:styles xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"/>"#;
        write_docx_with_styles(&docx, &document, styles).expect("fixture");
        let parsed = ream_core::parse_file(&docx).expect("parse");
        let _ = std::fs::remove_file(&docx);
        let (lo, _) =
            ream_core::layout::layout(&parsed.doc, &set, &HashMap::new(), 10.5, &HashMap::new());
        let b: Vec<f32> = lo.pages[0].lines.iter().map(|l| l.baseline).collect();
        assert_eq!(b.len(), 2, "expected two paragraphs of one line each");
        (b[0], b[0] - b[1])
    };

    let (b1_single, pitch_single) = layout_for("240");
    let (b1_double, pitch_double) = layout_for("480");
    assert!(
        (b1_single - b1_double).abs() < 0.05,
        "multiple leading must not push the first baseline down: {b1_single} vs {b1_double}"
    );
    assert!(
        pitch_double > pitch_single * 1.8,
        "line pitch must still scale with multiple spacing: {pitch_single} vs {pitch_double}"
    );
}

#[test]
fn snap_to_grid_off_uses_natural_line_height_on_grid_page() {
    let dir = std::env::temp_dir().join("ream-snap-to-grid-test");
    std::fs::create_dir_all(&dir).unwrap();
    let document = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body>
<w:p><w:pPr><w:spacing w:before="0" w:after="0" w:line="240" w:lineRule="auto"/></w:pPr><w:r><w:rPr><w:sz w:val="24"/></w:rPr><w:t>Gridded text line alpha beta gamma delta</w:t></w:r></w:p>
<w:p><w:pPr><w:spacing w:before="0" w:after="0" w:line="240" w:lineRule="auto"/></w:pPr><w:r><w:rPr><w:sz w:val="24"/></w:rPr><w:t>Gridded text line alpha beta gamma delta</w:t></w:r></w:p>
<w:p><w:pPr><w:pStyle w:val="Free"/><w:spacing w:before="0" w:after="0" w:line="240" w:lineRule="auto"/></w:pPr><w:r><w:rPr><w:sz w:val="24"/></w:rPr><w:t>Ungridded text line alpha beta gamma delta</w:t></w:r></w:p>
<w:p><w:pPr><w:pStyle w:val="Free"/><w:spacing w:before="0" w:after="0" w:line="240" w:lineRule="auto"/></w:pPr><w:r><w:rPr><w:sz w:val="24"/></w:rPr><w:t>Ungridded text line alpha beta gamma delta</w:t></w:r></w:p>
<w:sectPr><w:pgSz w:w="11906" w:h="16838"/><w:pgMar w:top="1440" w:right="1440" w:bottom="1440" w:left="1440" w:header="720" w:footer="720"/><w:docGrid w:type="lines" w:linePitch="560"/></w:sectPr>
</w:body></w:document>"#;
    let styles = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<w:styles xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main">
<w:style w:type="paragraph" w:styleId="Free"><w:pPr><w:snapToGrid w:val="0"/></w:pPr></w:style>
</w:styles>"#;
    let docx = dir.join("snap.docx");
    write_docx_with_styles(&docx, document, styles).expect("fixture");
    let parsed = ream_core::parse_file(&docx).expect("parse");
    let _ = std::fs::remove_file(&docx);
    let font = common::font_path().expect("system font");
    let set = ream_core::font::FontSet::new(&font).expect("font");
    let (lay, _) =
        ream_core::layout::layout(&parsed.doc, &set, &HashMap::new(), 10.5, &HashMap::new());
    assert_eq!(lay.pages.len(), 1);
    let b: Vec<f32> = lay.pages[0].lines.iter().map(|l| l.baseline).collect();
    assert_eq!(b.len(), 4);
    let pitch_snap = b[0] - b[1];
    let pitch_free = b[2] - b[3];
    let grid_units = pitch_snap / 28.0;
    assert!(
        (grid_units - grid_units.round()).abs() < 1e-3,
        "snapped pitch {pitch_snap} must be a whole number of 28 pt grid pitches"
    );
    assert!(
        pitch_snap > pitch_free + 1.0,
        "ungridded pitch {pitch_free} must stay below grid pitch {pitch_snap}"
    );
}

#[test]
fn contextual_spacing_between_default_style_paragraphs_clears_after_and_before() {
    let Some(font) = common::font_path() else {
        return;
    };
    let set = ream_core::font::FontSet::new(&font).expect("font");
    let styles = ream_core::styles::parse_styles(
        r#"<w:styles xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:style w:type="paragraph" w:styleId="Normal" w:default="1"/></w:styles>"#,
        &ream_core::theme::Theme::default(),
    );
    let pitch_for = |ctx1: bool, ctx2: bool| {
        let c1 = if ctx1 { "<w:contextualSpacing/>" } else { "" };
        let c2 = if ctx2 { "<w:contextualSpacing/>" } else { "" };
        let xml = format!(
            r#"<?xml version="1.0"?><w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body>
<w:p><w:pPr><w:spacing w:before="0" w:after="240" w:line="400" w:lineRule="exact"/>{c1}</w:pPr><w:r><w:rPr><w:sz w:val="24"/></w:rPr><w:t>alpha</w:t></w:r></w:p>
<w:p><w:pPr><w:spacing w:before="120" w:after="0" w:line="400" w:lineRule="exact"/>{c2}</w:pPr><w:r><w:rPr><w:sz w:val="24"/></w:rPr><w:t>beta</w:t></w:r></w:p>
<w:sectPr><w:pgSz w:w="11906" w:h="16838"/><w:pgMar w:top="1440" w:right="1440" w:bottom="1440" w:left="1440" w:header="720" w:footer="720"/></w:sectPr>
</w:body></w:document>"#
        );
        let doc = ream_core::doc::parse_document(
            &xml,
            &styles,
            &ream_core::theme::Theme::default(),
            &HashMap::new(),
        );
        let lo = ream_core::layout::layout(&doc, &set, &HashMap::new(), 12.0, &HashMap::new()).0;
        assert_eq!(lo.pages[0].lines.len(), 2);
        lo.pages[0].lines[0].baseline - lo.pages[0].lines[1].baseline
    };
    let contextual = pitch_for(true, true);
    let plain = pitch_for(false, false);
    assert!(
        (contextual - 20.0).abs() < 0.05,
        "contextualSpacing between default-style paragraphs drops both before (6pt) and after (12pt): pitch {contextual}"
    );
    assert!(
        (plain - 32.0).abs() < 0.05,
        "without contextualSpacing max(12pt after, 6pt before) = 12pt on top of 20pt line: pitch {plain}"
    );
}

#[test]
fn larger_whitespace_runs_do_not_stretch_line_boxes() {
    let Some(font) = common::font_path() else {
        return;
    };
    let dir = std::env::temp_dir().join("ream-spacing-ws-linebox");
    std::fs::create_dir_all(&dir).expect("temp dir");
    let r10 = |t: &str| {
        format!(
            r#"<w:r><w:rPr><w:sz w:val="20"/></w:rPr><w:t xml:space="preserve">{t}</w:t></w:r>"#
        )
    };
    let sp18 = r#"<w:r><w:rPr><w:sz w:val="36"/></w:rPr><w:t xml:space="preserve"> </w:t></w:r>"#;
    let p = |inner: String| {
        format!(
            r#"<w:p><w:pPr><w:spacing w:before="0" w:after="0" w:line="240" w:lineRule="auto"/></w:pPr>{inner}</w:p>"#
        )
    };
    let body = format!(
        "{}{}{}{}{}{}{}{}",
        p(r10("alpha")),
        p(r10("beta")),
        p(r10("A") + sp18 + &r10("B")),
        p(r10("gamma")),
        p(r10("tail") + sp18),
        p(r10("end")),
        p(sp18.to_string()),
        p(r10("last")),
    );
    let xml = format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body>{body}<w:sectPr><w:pgSz w:w="11906" w:h="16838"/><w:pgMar w:top="1440" w:right="1440" w:bottom="1440" w:left="1440" w:header="720" w:footer="720" w:gutter="0"/></w:sectPr></w:body></w:document>"#
    );
    let docx = dir.join("ws_linebox.docx");
    write_fixture(&docx, &xml).expect("fixture");
    let parsed = ream_core::parse_file(&docx).expect("parse");
    let set = ream_core::font::FontSet::new(&font).expect("font");
    let (lay, _) =
        ream_core::layout::layout(&parsed.doc, &set, &HashMap::new(), 10.5, &HashMap::new());
    let _ = std::fs::remove_file(&docx);
    assert_eq!(lay.pages.len(), 1);
    let b: Vec<f32> = lay.pages[0].lines.iter().map(|l| l.baseline).collect();
    assert_eq!(b.len(), 8, "each paragraph fits on one line");

    let base_pitch = b[0] - b[1];
    for (label, pitch) in [
        ("before inner space", b[1] - b[2]),
        ("after inner 18pt space", b[2] - b[3]),
        ("after trailing 18pt space", b[4] - b[5]),
    ] {
        assert!(
            (pitch - base_pitch).abs() < 0.03,
            "{label}: pitch {pitch} differs from plain 10pt pitch {base_pitch}"
        );
    }
    // A line holding only an 18pt space falls back to paragraph size rather than 18pt metrics.
    let two_spans = b[5] - b[7];
    assert!(
        (two_spans - 2.0 * base_pitch).abs() < 3.0,
        "space-only line inflated across two baselines: {two_spans} vs base {base_pitch}"
    );
}

#[test]
fn gridded_multiple_spacing_applies_single_grid_pitch_and_font_minimum() {
    let Some(font) = common::font_path() else {
        return;
    };
    let set = ream_core::font::FontSet::new(&font).unwrap();
    let map = HashMap::new();
    let pitch = |size: u32, line: u32, snap: bool| {
        let xml = format!(
            r#"<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body><w:p><w:pPr><w:snapToGrid w:val="{}"/><w:spacing w:before="0" w:after="0" w:line="{line}" w:lineRule="auto"/></w:pPr><w:r><w:rPr><w:sz w:val="{size}"/></w:rPr><w:t>Alpha</w:t><w:br/><w:t>Beta</w:t><w:br/><w:t>Gamma</w:t></w:r></w:p><w:sectPr><w:pgSz w:w="12240" w:h="15840"/><w:pgMar w:top="1440" w:bottom="1440" w:left="1440" w:right="1440"/><w:docGrid w:type="lines" w:linePitch="312"/></w:sectPr></w:body></w:document>"#,
            usize::from(snap)
        );
        let path = std::env::temp_dir().join(format!(
            "ream-grid-multiple-{}-{size}-{line}-{snap}.docx",
            std::process::id()
        ));
        write_fixture(&path, &xml).unwrap();
        let parsed = ream_core::parse_file(&path).unwrap();
        let _ = std::fs::remove_file(path);
        let (layout, _) = ream_core::layout::layout(&parsed.doc, &set, &map, 10.5, &HashMap::new());
        let ls = &layout.pages[0].lines;
        ls[0].baseline - ls[1].baseline
    };
    for size in [22, 38, 52] {
        let base = pitch(size, 240, true);
        for line in [192, 216, 264, 278, 360, 480, 600, 720] {
            let expected = base.max(15.6 * line as f32 / 240.);
            assert!(
                (pitch(size, line, true) - expected).abs() < 0.05,
                "size={size},line={line},expected={expected}"
            );
        }
    }
    let natural = pitch(22, 240, false);
    assert!((pitch(22, 278, false) - natural * 278. / 240.).abs() < 0.05);
}
