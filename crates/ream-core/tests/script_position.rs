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

const DEFAULT_SECT: &str = r#"<w:sectPr><w:pgSz w:w="11906" w:h="16838"/><w:pgMar w:top="1440" w:right="1440" w:bottom="1440" w:left="1440"/></w:sectPr>"#;

fn write_fixture(path: &Path, body: &str, styles: &str) -> zip::result::ZipResult<()> {
    write_fixture_sect(path, body, styles, DEFAULT_SECT)
}

fn write_fixture_sect(
    path: &Path,
    body: &str,
    styles: &str,
    sect: &str,
) -> zip::result::ZipResult<()> {
    let document = format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body>{body}{sect}</w:body></w:document>"#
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
    // Compare against plain 10 pt paragraphs on the same resolved face so hosts without DengXian
    // (where DengXian resolves to a fallback CJK face) still test the ungrown line box directly.
    let plain_rpr = r#"<w:rPr><w:rFonts w:ascii="DengXian" w:hAnsi="DengXian" w:eastAsia="DengXian"/><w:sz w:val="20"/></w:rPr>"#;
    let plain_body = format!(
        "{}{}",
        p(
            &format!(r#"<w:r>{plain_rpr}<w:t>正文甲</w:t></w:r>"#),
            UNGRIDDED_AUTO
        ),
        p(
            &format!(r#"<w:r>{plain_rpr}<w:t>正文乙</w:t></w:r>"#),
            UNGRIDDED_AUTO
        ),
    );
    let plain_docx = dir.join("cjk10_plain.docx");
    write_fixture(
        &plain_docx,
        &plain_body,
        "<w:styles xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\"/>",
    )
    .expect("plain fixture");
    let plain_lay = run_fonts(&plain_docx, &map, &set);
    assert_eq!(plain_lay.pages[0].lines.len(), 2);
    let plain_pitch = plain_lay.pages[0].lines[0].baseline - plain_lay.pages[0].lines[1].baseline;
    assert!(
        (pitch - plain_pitch).abs() < 0.01,
        "script must not grow line box: {pitch} vs plain {plain_pitch}"
    );
    // Natural ungridded DengXian 10 pt line height is 13.525 pt when DengXian is installed.
    if Path::new(r"C:\Windows\Fonts\Deng.ttf").is_file() {
        assert!(
            (plain_pitch - 13.525).abs() < 0.05,
            "DengXian 10 pt line height: {plain_pitch}"
        );
    }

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

fn line_with(lay: &Layout, ch: char) -> &ream_core::layout::Line {
    lay.pages[0]
        .lines
        .iter()
        .find(|l| l.glyphs.iter().any(|g| g.ch == ch))
        .unwrap_or_else(|| panic!("line containing {ch} not found"))
}

fn glyph_on(lay: &Layout, line_ch: char, ch: char) -> &ream_core::layout::Glyph {
    line_with(lay, line_ch)
        .glyphs
        .iter()
        .find(|g| g.ch == ch)
        .unwrap_or_else(|| panic!("glyph {ch} on line {line_ch} not found"))
}

#[test]
fn position_table_cells_expand_envelope_and_keep_exact_pitch() {
    let Some((set, map)) = setup_fonts(&["DengXian"]) else {
        return;
    };
    if set
        .face(map["DengXian"])
        .and_then(|f| f.glyph_index('中'))
        .is_none()
    {
        return;
    }
    let rpr = r#"<w:rFonts w:ascii="DengXian" w:hAnsi="DengXian" w:eastAsia="DengXian"/><w:sz w:val="22"/>"#;
    // One row per table; each cell holds two single-line paragraphs with unique plain chars.
    let tbl = |spacing: &str, chs: [char; 6]| -> String {
        let cell = |pos: Option<i32>, pos_ch: char, plain1: char, plain2: char| -> String {
            let mk_p = |plain: char| -> String {
                let xrun = match pos {
                    Some(p) => format!(
                        r#"<w:r><w:rPr>{rpr}<w:position w:val="{p}"/></w:rPr><w:t>{pos_ch}</w:t></w:r>"#
                    ),
                    None => String::new(),
                };
                format!(
                    r#"<w:p><w:pPr>{spacing}</w:pPr>{xrun}<w:r><w:rPr>{rpr}</w:rPr><w:t>{plain}</w:t></w:r></w:p>"#
                )
            };
            format!(
                r#"<w:tc><w:tcPr><w:tcW w:w="2200" w:type="dxa"/></w:tcPr>{}{}</w:tc>"#,
                mk_p(plain1),
                mk_p(plain2)
            )
        };
        format!(
            r#"<w:tbl><w:tblPr><w:tblW w:w="6600" w:type="dxa"/></w:tblPr><w:tblGrid><w:gridCol w:w="2200"/><w:gridCol w:w="2200"/><w:gridCol w:w="2200"/></w:tblGrid><w:tr>{}{}{}</w:tr></w:tbl>"#,
            cell(None, ' ', chs[0], chs[1]),
            cell(Some(16), 'X', chs[2], chs[3]),
            cell(Some(-16), 'Z', chs[4], chs[5]),
        )
    };
    let spacer = p("", UNGRIDDED_AUTO);
    let auto_sp = r#"<w:spacing w:before="0" w:after="0" w:line="240" w:lineRule="auto"/><w:snapToGrid w:val="0"/>"#;
    let al_sp = r#"<w:spacing w:before="0" w:after="0" w:line="400" w:lineRule="atLeast"/><w:snapToGrid w:val="0"/>"#;
    let ex_sp = r#"<w:spacing w:before="0" w:after="0" w:line="400" w:lineRule="exact"/><w:snapToGrid w:val="0"/>"#;
    let body = format!(
        "{}{spacer}{}{spacer}{}{spacer}",
        tbl(auto_sp, ['a', 'b', 'c', 'd', 'e', 'f']),
        tbl(al_sp, ['g', 'h', 'i', 'j', 'k', 'l']),
        tbl(ex_sp, ['m', 'n', 'o', 'p', 'q', 'r']),
    );
    let dir = std::env::temp_dir().join("ream-pos-table");
    std::fs::create_dir_all(&dir).expect("temp dir");
    let docx = dir.join("tbl.docx");
    write_fixture(
        &docx,
        &body,
        "<w:styles xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\"/>",
    )
    .expect("fixture");
    let lay = run_fonts(&docx, &map, &set);
    assert_eq!(lay.pages.len(), 1, "three small tables fit one page");
    let pitch = |a: char, b: char| line_with(&lay, a).baseline - line_with(&lay, b).baseline;

    // Auto: envelope grows single spacing by the 4 pt per half-point-8 shift (8 pt for pos=16),
    // and the shifted run's rise stays a pure glyph offset on line.baseline.
    let flh = pitch('a', 'b');
    let up_auto = pitch('c', 'd');
    let dn_auto = pitch('e', 'f');
    assert!(
        (up_auto - (flh + 8.0)).abs() < 0.25,
        "auto up position cell pitch {up_auto} vs flh {flh}"
    );
    assert!(
        (dn_auto - (flh + 8.0)).abs() < 0.25,
        "auto down position cell pitch {dn_auto} vs flh {flh}"
    );
    let xg = glyph_on(&lay, 'c', 'X');
    assert!((xg.rise - 8.0).abs() < 0.01 && (xg.pos_rise - 8.0).abs() < 0.01);
    assert!((xg.size - 11.0).abs() < 0.01, "w:position keeps size");
    assert!(glyph_on(&lay, 'c', 'c').rise.abs() < 0.01);
    let zg = glyph_on(&lay, 'e', 'Z');
    assert!((zg.rise + 8.0).abs() < 0.01 && (zg.pos_rise + 8.0).abs() < 0.01);

    // AtLeast(20): line height is max(spaced(fl), min height, envelope) -> max(20, flh + 8),
    // not min height plus 8 (which would double-count the minimum).
    let al_plain = pitch('g', 'h');
    assert!(
        (al_plain - flh.max(20.0)).abs() < 0.05,
        "atLeast floor pitch {al_plain}"
    );
    let exp_al = al_plain.max(flh + 8.0);
    assert!((pitch('i', 'j') - exp_al).abs() < 0.25, "atLeast up pitch");
    assert!(
        (pitch('k', 'l') - exp_al).abs() < 0.25,
        "atLeast down pitch"
    );

    // Exact(20): all pitches stay fixed at 20 pt; position shifts only the glyphs.
    assert!((pitch('m', 'n') - 20.0).abs() < 0.05);
    assert!((pitch('o', 'p') - 20.0).abs() < 0.05);
    assert!((pitch('q', 'r') - 20.0).abs() < 0.05);
    assert!((glyph_on(&lay, 'o', 'X').rise - 8.0).abs() < 0.01);
    assert!((glyph_on(&lay, 'q', 'Z').rise + 8.0).abs() < 0.01);
}

#[test]
fn position_envelope_multiple_grid_and_vert_align_combination() {
    let Some((set, map)) = setup_fonts(&["DengXian", "Times New Roman"]) else {
        return;
    };
    if !set
        .face(map["DengXian"])
        .and_then(|f| f.glyph_index('中'))
        .is_some()
        || set
            .face(map["Times New Roman"])
            .and_then(|f| f.glyph_index('中'))
            .is_some()
    {
        return;
    }
    let dir = std::env::temp_dir().join("ream-pos-mix");
    std::fs::create_dir_all(&dir).expect("temp dir");
    let styles =
        "<w:styles xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\"/>";
    let dr = r#"<w:rFonts w:ascii="DengXian" w:hAnsi="DengXian" w:eastAsia="DengXian"/><w:sz w:val="22"/>"#;
    let mult_sp = r#"<w:spacing w:before="0" w:after="0" w:line="360" w:lineRule="auto"/><w:snapToGrid w:val="0"/>"#;
    let mk_p1 = |inner: &str| -> String { p(inner, mult_sp) };
    let pos_para = |pos: i32, ch: char| -> String {
        mk_p1(&format!(
            r#"<w:r><w:rPr>{dr}<w:position w:val="{pos}"/></w:rPr><w:t>M</w:t></w:r><w:r><w:rPr>{dr}</w:rPr><w:t>{ch}</w:t></w:r>"#
        ))
    };
    // Multiple(1.5): measure baseline deltas within identical-structure paragraph pairs so
    // each delta equals the line height lh of the first paragraph in the pair.
    let mb = format!(
        "{}{}{}{}{}{}",
        mk_p1(&format!(r#"<w:r><w:rPr>{dr}</w:rPr><w:t>s</w:t></w:r>"#)),
        mk_p1(&format!(r#"<w:r><w:rPr>{dr}</w:rPr><w:t>t</w:t></w:r>"#)),
        pos_para(16, 'u'),
        pos_para(16, 'x'),
        pos_para(-16, 'v'),
        pos_para(-16, 'w'),
    );
    let f1 = dir.join("mult.docx");
    write_fixture(&f1, &mb, styles).expect("fixture");
    let l1 = run_fonts(&f1, &map, &set);
    let plain_lh = line_with(&l1, 's').baseline - line_with(&l1, 't').baseline;
    let up_lh = line_with(&l1, 'u').baseline - line_with(&l1, 'x').baseline;
    let dn_lh = line_with(&l1, 'v').baseline - line_with(&l1, 'w').baseline;
    assert!(
        (up_lh - (plain_lh + 8.0)).abs() < 0.25,
        "multiple up line lh {up_lh} vs plain {plain_lh} + 8"
    );
    assert!(
        (dn_lh - (plain_lh + 8.0)).abs() < 0.25,
        "multiple down line lh {dn_lh} vs plain {plain_lh} + 8"
    );

    // Grid snap: 18 pt docGrid with snapToGrid=1 snaps the 22.88 pt envelope to 2 pitches = 36 pt.
    let gsp = r#"<w:spacing w:before="0" w:after="0" w:line="240" w:lineRule="auto"/><w:snapToGrid w:val="1"/>"#;
    let grow = |c: char| -> String {
        p(
            &format!(
                r#"<w:r><w:rPr>{dr}</w:rPr><w:t>{c}</w:t></w:r><w:r><w:rPr>{dr}<w:position w:val="16"/></w:rPr><w:t>N</w:t></w:r>"#
            ),
            gsp,
        )
    };
    let sect_grid = r#"<w:sectPr><w:pgSz w:w="11906" w:h="16838"/><w:pgMar w:top="1440" w:right="1440" w:bottom="1440" w:left="1440"/><w:docGrid w:type="lines" w:linePitch="360"/></w:sectPr>"#;
    let f2 = dir.join("grid.docx");
    write_fixture_sect(&f2, &(grow('y') + &grow('z')), styles, sect_grid).expect("fixture");
    let l2 = run_fonts(&f2, &map, &set);
    let gp = line_with(&l2, 'y').baseline - line_with(&l2, 'z').baseline;
    assert!(
        (gp - 36.0).abs() < 0.05,
        "grid snaps envelope to 36 pt: {gp}"
    );

    // Latin vertAlign + position compose rises; explicit baseline disables script scaling only.
    let tr = r#"<w:rFonts w:ascii="Times New Roman" w:hAnsi="Times New Roman"/><w:sz w:val="22"/>"#;
    let vb = p(
        &format!(
            r#"<w:r><w:rPr>{tr}</w:rPr><w:t>Q</w:t></w:r><w:r><w:rPr>{tr}<w:vertAlign w:val="superscript"/><w:position w:val="16"/></w:rPr><w:t>S</w:t></w:r><w:r><w:rPr>{tr}<w:vertAlign w:val="baseline"/><w:position w:val="-8"/></w:rPr><w:t>T</w:t></w:r>"#
        ),
        UNGRIDDED_AUTO,
    );
    let f3 = dir.join("va_pos.docx");
    write_fixture(&f3, &vb, styles).expect("fixture");
    let l3 = run_fonts(&f3, &map, &set);
    let sg = glyph_on(&l3, 'Q', 'S');
    assert!(
        (sg.size - 7.0).abs() < 0.01,
        "Latin sup size 7 at 11pt: {}",
        sg.size
    );
    assert!((sg.pos_rise - 8.0).abs() < 0.01);
    assert!(
        (sg.rise - 12.0).abs() < 0.01,
        "rise combines vertAlign (+4) and position (+8): {}",
        sg.rise
    );
    let tg = glyph_on(&l3, 'Q', 'T');
    assert!(
        (tg.size - 11.0).abs() < 0.01,
        "baseline override keeps size"
    );
    assert!((tg.pos_rise + 4.0).abs() < 0.01 && (tg.rise + 4.0).abs() < 0.01);
}

#[test]
fn exact_body_baseline_uses_eighty_percent_height_on_and_off_grid() {
    let Some((set, map)) = setup_fonts(&["DengXian", "Times New Roman"]) else {
        return;
    };
    let styles = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><w:styles xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"/>"#;
    let dir = std::env::temp_dir().join("ream-exact-body-baseline");
    std::fs::create_dir_all(&dir).expect("temp dir");

    for (idx, fam) in ["DengXian", "Times New Roman"].iter().enumerate() {
        let rpr = |sz: u32| {
            format!(
                r#"<w:rFonts w:ascii="{fam}" w:hAnsi="{fam}" w:eastAsia="{fam}"/><w:sz w:val="{sz}"/><w:szCs w:val="{sz}"/>"#
            )
        };
        for snap in [0, 1] {
            let para = |ch: char, sz: u32, line: u32, extra: &str| {
                let sp = format!(
                    r#"<w:snapToGrid w:val="{snap}"/><w:spacing w:before="0" w:after="0" w:line="{line}" w:lineRule="exact"/>"#
                );
                p(
                    &format!(
                        r#"<w:r><w:rPr>{}</w:rPr><w:t>{ch}</w:t></w:r>{extra}"#,
                        rpr(sz)
                    ),
                    &sp,
                )
            };
            let raised = format!(
                r#"<w:r><w:rPr>{}<w:position w:val="12"/></w:rPr><w:t>e</w:t></w:r>"#,
                rpr(20)
            );
            let body = format!(
                "{}{}{}{}",
                para('a', 20, 240, &raised),
                para('b', 32, 400, ""),
                para('c', 22, 560, ""),
                para('d', 20, 240, ""),
            );
            let sect = r#"<w:sectPr><w:pgSz w:w="11906" w:h="16838"/><w:pgMar w:top="1440" w:right="1440" w:bottom="1440" w:left="1440"/><w:docGrid w:type="lines" w:linePitch="360"/></w:sectPr>"#;
            let f = dir.join(format!("body_{idx}_{snap}.docx"));
            write_fixture_sect(&f, &body, styles, sect).expect("fixture");
            let lay = run_fonts(&f, &map, &set);
            let (ba, bb, bc, bd) = (
                line_with(&lay, 'a').baseline,
                line_with(&lay, 'b').baseline,
                line_with(&lay, 'c').baseline,
                line_with(&lay, 'd').baseline,
            );
            // Two adjacent exact boxes of heights H1, H2 put baselines at 0.8*H1 and H1 + 0.8*H2
            // below box top, i.e. baseline_a - baseline_b = 0.2*H1 + 0.8*H2.
            assert!(
                (ba - bb - 18.4).abs() < 0.01,
                "{fam} snap={snap} a-b={}",
                ba - bb
            );
            assert!(
                (bb - bc - 26.4).abs() < 0.01,
                "{fam} snap={snap} b-c={}",
                bb - bc
            );
            assert!(
                (bc - bd - 15.2).abs() < 0.01,
                "{fam} snap={snap} c-d={}",
                bc - bd
            );
            let eg = glyph_on(&lay, 'a', 'e');
            assert!(
                (eg.rise - glyph(&lay, 'a').rise - 6.0).abs() < 0.01,
                "position shift still applies relative to exact baseline: {}",
                eg.rise
            );
        }
    }
}

#[test]
fn exact_table_cell_baseline_uses_eighty_percent_height_with_valign() {
    let Some((set, map)) = setup_fonts(&["Times New Roman"]) else {
        return;
    };
    let styles = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><w:styles xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"/>"#;
    let dir = std::env::temp_dir().join("ream-exact-cell-baseline");
    std::fs::create_dir_all(&dir).expect("temp dir");

    let rpr =
        r#"<w:rFonts w:ascii="Times New Roman" w:hAnsi="Times New Roman"/><w:sz w:val="32"/>"#;
    let mp = format!(
        r#"<w:p><w:pPr><w:spacing w:before="0" w:after="0" w:line="240" w:lineRule="exact"/></w:pPr><w:r><w:rPr>{rpr}</w:rPr><w:t>m</w:t></w:r><w:r><w:rPr>{rpr}<w:position w:val="10"/></w:rPr><w:t>n</w:t></w:r></w:p>"#
    );
    let qp = r#"<w:p><w:pPr><w:spacing w:before="0" w:after="0" w:line="560" w:lineRule="exact"/></w:pPr><w:r><w:rPr><w:sz w:val="20"/></w:rPr><w:t>q</w:t></w:r></w:p>"#;
    let xp = r#"<w:p><w:pPr><w:spacing w:before="0" w:after="0" w:line="1800" w:lineRule="exact"/></w:pPr><w:r><w:rPr><w:sz w:val="20"/></w:rPr><w:t>x</w:t></w:r></w:p>"#;
    let tbl = format!(
        r#"<w:tbl><w:tblPr><w:tblW w:w="6000" w:type="dxa"/><w:tblBorders><w:top w:val="single" w:sz="4" w:space="0" w:color="000000"/><w:left w:val="single" w:sz="4" w:space="0" w:color="000000"/><w:bottom w:val="single" w:sz="4" w:space="0" w:color="000000"/><w:right w:val="single" w:sz="4" w:space="0" w:color="000000"/></w:tblBorders><w:tblLayout w:type="fixed"/><w:tblCellMar><w:top w:w="0" w:type="dxa"/><w:left w:w="108" w:type="dxa"/><w:bottom w:w="0" w:type="dxa"/><w:right w:w="108" w:type="dxa"/></w:tblCellMar></w:tblPr><w:tblGrid><w:gridCol w:w="3000"/><w:gridCol w:w="3000"/></w:tblGrid><w:tr><w:tc><w:tcPr><w:tcW w:w="3000" w:type="dxa"/></w:tcPr>{xp}</w:tc><w:tc><w:tcPr><w:tcW w:w="3000" w:type="dxa"/><w:vAlign w:val="center"/></w:tcPr>{mp}{qp}</w:tc></w:tr></w:tbl>"#
    );
    let f = dir.join("cell.docx");
    write_fixture(&f, &tbl, styles).expect("fixture");
    let lay = run_fonts(&f, &map, &set);
    // Cell 2 holds 12 pt + 28 pt exact lines inside a 90 pt exact sibling row with vAlign=center;
    // vertical alignment shifts both baselines together and preserves 0.2*12 + 0.8*28 = 24.8 pt.
    let bm = line_with(&lay, 'm').baseline;
    let bq = line_with(&lay, 'q').baseline;
    assert!(
        (bm - bq - 24.8).abs() < 0.01,
        "cell exact baseline delta {} != 24.8",
        bm - bq
    );
    assert!(
        (glyph_on(&lay, 'm', 'n').pos_rise - 5.0).abs() < 0.01,
        "cell position shift unaffected by exact spacing"
    );
}
