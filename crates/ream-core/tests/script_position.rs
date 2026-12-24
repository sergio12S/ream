//! Per-slot CJK/Latin `w:vertAlign` metrics and `w:position` baseline shift.

mod common;

use std::collections::HashMap;
use std::io::Write;
use std::path::Path;

use ream_core::font::FontSet;
use ream_core::layout::{layout, Layout};

const CONTENT_TYPES: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">
<Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/>
<Default Extension="xml" ContentType="application/xml"/>
<Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/>
<Override PartName="/word/styles.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.styles+xml"/>
</Types>"#;

const ROOT_RELS: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
<Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="word/document.xml"/>
</Relationships>"#;

const DOC_RELS: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
<Relationship Id="rIdStyles" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles" Target="styles.xml"/>
</Relationships>"#;

fn write_fixture(path: &Path, body: &str, styles: &str) -> zip::result::ZipResult<()> {
    let document = format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body>{body}<w:sectPr><w:pgSz w:w="11906" w:h="16838"/><w:pgMar w:top="1440" w:right="1440" w:bottom="1440" w:left="1440"/></w:sectPr></w:body></w:document>"#
    );
    let mut zip = zip::ZipWriter::new(std::fs::File::create(path)?);
    let opts = zip::write::SimpleFileOptions::default();
    for (name, data) in [
        ("[Content_Types].xml", CONTENT_TYPES),
        ("_rels/.rels", ROOT_RELS),
        ("word/_rels/document.xml.rels", DOC_RELS),
        ("word/document.xml", &document),
        ("word/styles.xml", styles),
    ] {
        zip.start_file(name, opts)?;
        zip.write_all(data.as_bytes())?;
    }
    zip.finish()?;
    Ok(())
}

fn run_fonts(docx: &Path, map: &HashMap<String, usize>, set: &FontSet) -> Layout {
    let parsed = ream_core::parse_file(docx).expect("parse fixture");
    layout(&parsed.doc, set, map, 10.0, &HashMap::new()).0
}

fn glyph(lay: &Layout, ch: char) -> &ream_core::layout::Glyph {
    lay.pages[0]
        .lines
        .iter()
        .flat_map(|l| l.glyphs.iter())
        .find(|g| g.ch == ch)
        .unwrap_or_else(|| panic!("glyph {ch} not found"))
}

fn setup_fonts(names: &[&str]) -> Option<(FontSet, HashMap<String, usize>)> {
    let base = common::font_path()?;
    let mut set = FontSet::new(&base)?;
    let mut map = HashMap::new();
    for n in names {
        let slot = set.resolve(n);
        map.insert((*n).to_string(), slot);
    }
    Some((set, map))
}

fn p(runs: &str, spacing: &str) -> String {
    format!(r#"<w:p><w:pPr>{spacing}</w:pPr>{runs}</w:p>"#,)
}

const UNGRIDDED_AUTO: &str = r#"<w:spacing w:before="0" w:after="0" w:line="240" w:lineRule="auto"/><w:snapToGrid w:val="0"/>"#;
const EXACT_20: &str = r#"<w:spacing w:before="0" w:after="0" w:line="400" w:lineRule="exact"/><w:snapToGrid w:val="0"/>"#;

#[test]
fn cjk_face_scripts_scale_half_and_shift_without_growing_line_box() {
    let Some((set, map)) = setup_fonts(&["DengXian"]) else {
        return;
    };
    let slot = map["DengXian"];
    if !set.face(slot).and_then(|f| f.glyph_index('中')).is_some() {
        return;
    }
    let dir = std::env::temp_dir().join("ream-cjk-script");
    std::fs::create_dir_all(&dir).expect("temp dir");

    // 10 pt DengXian: sup size 5.0 and rise +5.0; sub size 5.0 and drop -0.5. Latin 'xv' on the
    // DengXian slot follows the drawing face's CJK rule as well.
    let rpr = r#"<w:rFonts w:ascii="DengXian" w:hAnsi="DengXian" w:eastAsia="DengXian"/><w:sz w:val="20"/>"#;
    let body = format!(
        "{}{}",
        p(
            &format!(
                r#"<w:r><w:rPr>{rpr}</w:rPr><w:t>正文甲</w:t></w:r><w:r><w:rPr>{rpr}<w:vertAlign w:val="superscript"/></w:rPr><w:t>xv</w:t></w:r><w:r><w:rPr>{rpr}<w:vertAlign w:val="subscript"/></w:rPr><w:t>下</w:t></w:r>"#
            ),
            UNGRIDDED_AUTO,
        ),
        p(
            &format!(r#"<w:r><w:rPr>{rpr}</w:rPr><w:t>正文乙</w:t></w:r>"#),
            UNGRIDDED_AUTO,
        ),
    );
    let docx = dir.join("cjk10.docx");
    write_fixture(
        &docx,
        &body,
        "<w:styles xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\"/>",
    )
    .expect("fixture");
    let lay = run_fonts(&docx, &map, &set);

    let x = glyph(&lay, 'x');
    assert!(
        (x.size - 5.0).abs() < 0.01,
        "CJK 10 pt sup size: {}",
        x.size
    );
    assert!(
        (x.rise - 5.0).abs() < 0.01,
        "CJK sup rise equals size: {}",
        x.rise
    );
    let sub = glyph(&lay, '下');
    assert!(
        (sub.size - 5.0).abs() < 0.01,
        "CJK 10 pt sub size: {}",
        sub.size
    );
    assert!(
        (sub.rise + 0.5).abs() < 0.01,
        "CJK 10 pt sub drop 0.5: {}",
        sub.rise
    );
    assert_eq!(lay.pages[0].lines.len(), 2);
    let pitch = lay.pages[0].lines[0].baseline - lay.pages[0].lines[1].baseline;
    // Natural ungridded DengXian 10 pt line height is 13.525 pt, ungrown by the script rise.
    assert!(
        (pitch - 13.525).abs() < 0.05,
        "script must not grow line box: {pitch}"
    );

    // 12 pt sub drop is 1.0 pt and 24 pt sub drop is 1.5 pt.
    for (hp, drop) in [(24, 1.0f32), (48, 1.5f32)] {
        let rpr2 = format!(
            r#"<w:rFonts w:ascii="DengXian" w:hAnsi="DengXian" w:eastAsia="DengXian"/><w:sz w:val="{hp}"/>"#
        );
        let b2 = p(
            &format!(
                r#"<w:r><w:rPr>{rpr2}<w:vertAlign w:val="subscript"/></w:rPr><w:t>下</w:t></w:r>"#
            ),
            UNGRIDDED_AUTO,
        );
        let f = dir.join(format!("sub{hp}.docx"));
        write_fixture(
            &f,
            &b2,
            "<w:styles xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\"/>",
        )
        .expect("fixture");
        let l2 = run_fonts(&f, &map, &set);
        assert!(
            (glyph(&l2, '下').rise + drop).abs() < 0.01,
            "drop for hp={hp}"
        );
    }
}

#[test]
fn latin_face_scripts_keep_65_percent_rule() {
    let Some((set, map)) = setup_fonts(&["Times New Roman"]) else {
        return;
    };
    let slot = map["Times New Roman"];
    if set.face(slot).and_then(|f| f.glyph_index('中')).is_some() {
        return;
    }
    let rpr =
        r#"<w:rFonts w:ascii="Times New Roman" w:hAnsi="Times New Roman"/><w:sz w:val="20"/>"#;
    let body = p(
        &format!(
            r#"<w:r><w:rPr>{rpr}</w:rPr><w:t>G</w:t></w:r><w:r><w:rPr>{rpr}<w:vertAlign w:val="superscript"/></w:rPr><w:t>S</w:t></w:r><w:r><w:rPr>{rpr}<w:vertAlign w:val="subscript"/></w:rPr><w:t>B</w:t></w:r>"#
        ),
        UNGRIDDED_AUTO,
    );
    let dir = std::env::temp_dir().join("ream-latin-script");
    std::fs::create_dir_all(&dir).expect("temp dir");
    let docx = dir.join("lat.docx");
    write_fixture(
        &docx,
        &body,
        "<w:styles xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\"/>",
    )
    .expect("fixture");
    let lay = run_fonts(&docx, &map, &set);
    assert!((glyph(&lay, 'S').size - 6.5).abs() < 0.01);
    assert!((glyph(&lay, 'S').rise - 3.5).abs() < 0.01);
    assert!((glyph(&lay, 'B').size - 6.5).abs() < 0.01);
    assert!((glyph(&lay, 'B').rise + 1.0).abs() < 0.01);
}

#[test]
fn position_parses_direct_character_style_and_zero_override() {
    let styles = r#"<w:styles xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main">
<w:style w:type="character" w:styleId="Raise"><w:rPr><w:position w:val="8"/></w:rPr></w:style>
<w:style w:type="character" w:styleId="Reset"><w:basedOn w:val="Raise"/><w:rPr><w:position w:val="0"/></w:rPr></w:style>
</w:styles>"#;
    let runs = r#"<w:r><w:rPr><w:position w:val="-4"/></w:rPr><w:t>a</w:t></w:r>
<w:r><w:rPr><w:rStyle w:val="Raise"/></w:rPr><w:t>b</w:t></w:r>
<w:r><w:rPr><w:rStyle w:val="Reset"/></w:rPr><w:t>c</w:t></w:r>
<w:r><w:t>d</w:t></w:r>"#;
    let dir = std::env::temp_dir().join("ream-pos-parse");
    std::fs::create_dir_all(&dir).expect("temp dir");
    let docx = dir.join("parse.docx");
    write_fixture(&docx, &p(runs, UNGRIDDED_AUTO), styles).expect("fixture");
    let parsed = ream_core::parse_file(&docx).expect("parse");
    let ream_core::model::Block::Para(pb) = &parsed.doc.blocks[0] else {
        panic!("expected paragraph");
    };
    assert_eq!(pb.runs[0].format.position, Some(-4));
    assert_eq!(pb.runs[1].format.position, Some(8));
    assert_eq!(pb.runs[2].format.position, Some(0));
    assert_eq!(pb.runs[3].format.position, None);
}

#[test]
fn position_shifts_baseline_expands_auto_line_and_keeps_exact_spacing() {
    let Some((set, map)) = setup_fonts(&["DengXian"]) else {
        return;
    };
    if !set
        .face(map["DengXian"])
        .and_then(|f| f.glyph_index('中'))
        .is_some()
    {
        return;
    }
    let rpr = r#"<w:rFonts w:ascii="DengXian" w:hAnsi="DengXian" w:eastAsia="DengXian"/><w:sz w:val="20"/>"#;
    let para = |pos: &str, spacing: &str| -> String {
        let extra = if pos.is_empty() {
            String::new()
        } else {
            format!(r#"<w:position w:val="{pos}"/>"#)
        };
        p(
            &format!(
                r#"<w:r><w:rPr>{rpr}</w:rPr><w:t>a</w:t></w:r><w:r><w:rPr>{rpr}{extra}</w:rPr><w:t>X</w:t></w:r><w:r><w:rPr>{rpr}</w:rPr><w:t>b</w:t></w:r>"#
            ),
            spacing,
        )
    };
    let dir = std::env::temp_dir().join("ream-pos-layout");
    std::fs::create_dir_all(&dir).expect("temp dir");

    let body = format!(
        "{}{}{}{}{}",
        para("", UNGRIDDED_AUTO),
        para("", UNGRIDDED_AUTO),
        para("8", UNGRIDDED_AUTO),
        para("-8", UNGRIDDED_AUTO),
        para("", UNGRIDDED_AUTO),
    );
    let docx = dir.join("auto.docx");
    write_fixture(
        &docx,
        &body,
        "<w:styles xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\"/>",
    )
    .expect("fixture");
    let lay = run_fonts(&docx, &map, &set);
    assert_eq!(lay.pages.len(), 1);
    assert_eq!(lay.pages[0].lines.len(), 5);
    let bl: Vec<f32> = lay.pages[0].lines.iter().map(|l| l.baseline).collect();
    let plain_pitch = bl[0] - bl[1];
    let up_pitch = bl[1] - bl[2];
    let dn_pitch = bl[3] - bl[4];
    assert!(
        up_pitch > plain_pitch + 2.0,
        "raised position grows line box: plain={plain_pitch}, up={up_pitch}"
    );
    assert!(
        dn_pitch > plain_pitch + 2.0,
        "lowered position grows descent line box: plain={plain_pitch}, dn={dn_pitch}"
    );
    let l2 = &lay.pages[0].lines[2];
    let xg = l2.glyphs.iter().find(|g| g.ch == 'X').expect("X on line 2");
    let ag = l2.glyphs.iter().find(|g| g.ch == 'a').expect("a on line 2");
    assert!((xg.size - 10.0).abs() < 0.01, "w:position keeps font size");
    assert!((xg.rise - 4.0).abs() < 0.01, "position=8 raises by 4 pt");
    assert!(ag.rise.abs() < 0.01, "plain run on same line has zero rise");
    let l3 = &lay.pages[0].lines[3];
    let yg = l3.glyphs.iter().find(|g| g.ch == 'X').expect("X on line 3");
    assert!((yg.rise + 4.0).abs() < 0.01, "position=-8 lowers by 4 pt");

    // Exact 20 pt spacing keeps pitch at 20 pt and plain baselines unmoved.
    let body_ex = format!(
        "{}{}{}",
        para("", EXACT_20),
        para("16", EXACT_20),
        para("", EXACT_20),
    );
    let ex_docx = dir.join("exact.docx");
    write_fixture(
        &ex_docx,
        &body_ex,
        "<w:styles xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\"/>",
    )
    .expect("fixture");
    let ex_lay = run_fonts(&ex_docx, &map, &set);
    let ex_bl: Vec<f32> = ex_lay.pages[0].lines.iter().map(|l| l.baseline).collect();
    assert_eq!(ex_bl.len(), 3);
    assert!((ex_bl[0] - ex_bl[1] - 20.0).abs() < 0.01);
    assert!((ex_bl[1] - ex_bl[2] - 20.0).abs() < 0.01);
    let ex_x = ex_lay.pages[0].lines[1]
        .glyphs
        .iter()
        .find(|g| g.ch == 'X')
        .expect("X on exact line");
    assert!((ex_x.rise - 8.0).abs() < 0.01);
}
