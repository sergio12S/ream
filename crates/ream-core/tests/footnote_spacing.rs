//! Adjacent footnotes separate by `max(prev_after, next_before)` just like body paragraphs.

mod common;

use std::collections::HashMap;
use std::io::Write;
use std::path::Path;

use ream_core::doc::{parse_document, parse_footnotes};
use ream_core::layout::{layout, Layout};
use ream_core::styles::parse_styles;
use ream_core::theme::Theme;

const SECT: &str = r#"<w:sectPr><w:pgSz w:w="11906" w:h="16838"/><w:pgMar w:top="1440" w:right="1440" w:bottom="1440" w:left="1440" w:header="720" w:footer="720" w:gutter="0"/></w:sectPr>"#;

/// Distance from page bottom; in y-up coordinates an upper line has a larger baseline.
fn y_bottom_up(lay: &Layout, needle: &str) -> f32 {
    lay.pages[0]
        .lines
        .iter()
        .find(|l| {
            l.glyphs
                .iter()
                .map(|g| g.ch)
                .collect::<String>()
                .contains(needle)
        })
        .unwrap_or_else(|| panic!("missing note line {needle}"))
        .baseline
}

fn footnote_ppr(before: Option<i32>, after: Option<i32>) -> String {
    let b = before
        .map(|v| format!(r#" w:before="{v}""#))
        .unwrap_or_default();
    let a = after
        .map(|v| format!(r#" w:after="{v}""#))
        .unwrap_or_default();
    format!(r#"<w:pPr><w:spacing{b}{a} w:line="240" w:lineRule="auto"/></w:pPr>"#)
}

fn note_para(text_a: &str, text_b: &str, ppr: &str) -> String {
    format!(r#"<w:p>{ppr}<w:r><w:t>{text_a}</w:t><w:br/><w:t>{text_b}</w:t></w:r></w:p>"#)
}

fn run_case(n1: &str, n2: &str, n3: &str) -> Layout {
    let sx = r#"<w:styles xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:style w:type="paragraph" w:styleId="Normal" w:default="1"/></w:styles>"#;
    let styles = parse_styles(sx, &Theme::default());
    let body_xml = format!(
        r#"<?xml version="1.0"?><w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body><w:p><w:r><w:t>REF1</w:t><w:footnoteReference w:id="1"/></w:r></w:p><w:p><w:r><w:t>REF2</w:t><w:footnoteReference w:id="2"/></w:r></w:p><w:p><w:r><w:t>REF3</w:t><w:footnoteReference w:id="3"/></w:r></w:p>{SECT}</w:body></w:document>"#
    );
    let mut doc = parse_document(&body_xml, &styles, &Theme::default(), &HashMap::new());
    let fn_xml = format!(
        r#"<w:footnotes xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main">
           <w:footnote w:type="separator" w:id="-1"><w:p><w:r><w:separator/></w:r></w:p></w:footnote>
           <w:footnote w:type="continuationSeparator" w:id="0"><w:p><w:r><w:continuationSeparator/></w:r></w:p></w:footnote>
           <w:footnote w:id="1">{n1}</w:footnote>
           <w:footnote w:id="2">{n2}</w:footnote>
           <w:footnote w:id="3">{n3}</w:footnote>
           </w:footnotes>"#
    );
    let numbers: HashMap<u32, u32> = [(1, 1), (2, 2), (3, 3)].into_iter().collect();
    doc.footnotes = parse_footnotes(
        &fn_xml,
        &styles,
        &Theme::default(),
        &HashMap::new(),
        &HashMap::new(),
        &numbers,
    );
    let font = common::font_path().expect("system font");
    let set = ream_core::font::FontSet::new(&font).expect("font set");
    layout(&doc, &set, &HashMap::new(), 10.0, &HashMap::new()).0
}

#[test]
fn adjacent_footnotes_take_max_of_after_and_next_before() {
    // 6 pt after vs 3 pt before -> 6 pt gap; mirror (3 pt after vs 6 pt before) -> same 6 pt gap.
    let lay_a = run_case(
        &note_para("A1", "A2", &footnote_ppr(Some(0), Some(120))),
        &note_para("B1", "B2", &footnote_ppr(Some(60), Some(120))),
        &note_para("C1", "C2", &footnote_ppr(Some(0), Some(0))),
    );
    let lay_b = run_case(
        &note_para("A1", "A2", &footnote_ppr(Some(0), Some(60))),
        &note_para("B1", "B2", &footnote_ppr(Some(120), Some(120))),
        &note_para("C1", "C2", &footnote_ppr(Some(0), Some(0))),
    );
    let pitch_a = y_bottom_up(&lay_a, "A1") - y_bottom_up(&lay_a, "A2");
    let cross_a = y_bottom_up(&lay_a, "A2") - y_bottom_up(&lay_a, "B1");
    let cross_b = y_bottom_up(&lay_b, "A2") - y_bottom_up(&lay_b, "B1");
    assert!((cross_a - cross_b).abs() < 1e-3, "{cross_a} vs {cross_b}");
    assert!(
        ((cross_a - pitch_a) - 6.0).abs() < 1e-3,
        "expected 6 pt cross gap, got {}",
        cross_a - pitch_a
    );
}

#[test]
fn cross_note_gap_uses_last_paragraph_after_of_previous_note() {
    // Note 1 has two paragraphs: first after=12 pt, last after=2 pt; note 2 before=3 pt -> max(2, 3) = 3 pt.
    let n1 = format!(
        "{}{}",
        note_para("P1a", "P1b", &footnote_ppr(Some(0), Some(240))),
        note_para("P2a", "P2b", &footnote_ppr(Some(0), Some(40))),
    );
    let lay = run_case(
        &n1,
        &note_para("Q1a", "Q1b", &footnote_ppr(Some(60), Some(0))),
        &note_para("R1a", "R1b", &footnote_ppr(Some(0), Some(0))),
    );
    let inner = y_bottom_up(&lay, "P1a") - y_bottom_up(&lay, "P1b");
    let between_p = y_bottom_up(&lay, "P1b") - y_bottom_up(&lay, "P2a");
    let cross = y_bottom_up(&lay, "P2b") - y_bottom_up(&lay, "Q1a");
    assert!(
        ((between_p - inner) - 12.0).abs() < 1e-3,
        "intra-note paragraph gap {}",
        between_p - inner
    );
    assert!(
        ((cross - inner) - 3.0).abs() < 1e-3,
        "cross-note gap from last after {}",
        cross - inner
    );
}

#[test]
fn omitted_note_after_seeds_builtin_8pt_in_cross_note_gap() {
    let lay = run_case(
        &note_para("A1", "A2", &footnote_ppr(Some(0), None)),
        &note_para("B1", "B2", &footnote_ppr(Some(0), None)),
        &note_para("C1", "C2", &footnote_ppr(Some(0), Some(0))),
    );
    let inner = y_bottom_up(&lay, "A1") - y_bottom_up(&lay, "A2");
    let cross = y_bottom_up(&lay, "A2") - y_bottom_up(&lay, "B1");
    assert!(
        ((cross - inner) - 8.0).abs() < 1e-3,
        "expected seeded 8 pt after, got {}",
        cross - inner
    );
}

#[test]
fn last_note_after_is_included_in_bottom_alignment() {
    let lay_0 = run_case(
        &note_para("A1", "A2", &footnote_ppr(Some(0), Some(0))),
        &note_para("B1", "B2", &footnote_ppr(Some(0), Some(0))),
        &note_para("C1", "C2", &footnote_ppr(Some(0), Some(0))),
    );
    let lay_10 = run_case(
        &note_para("A1", "A2", &footnote_ppr(Some(0), Some(0))),
        &note_para("B1", "B2", &footnote_ppr(Some(0), Some(0))),
        &note_para("C1", "C2", &footnote_ppr(Some(0), Some(200))),
    );
    let shift = y_bottom_up(&lay_10, "C2") - y_bottom_up(&lay_0, "C2");
    assert!(
        (shift - 10.0).abs() < 1e-3,
        "expected 10 pt upward shift of last note baseline, got {shift}"
    );
}

#[test]
fn tall_footnote_fits_whole_on_first_page_with_opening_body_lines() {
    let Some(font) = common::font_path() else {
        return;
    };
    let sx = r#"<w:styles xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:style w:type="paragraph" w:styleId="Normal" w:default="1"/></w:styles>"#;

    let mut body_p1 = String::new();
    for i in 0..18 {
        body_p1.push_str(&format!("<w:r><w:t>BODYA{i:02}</w:t>"));
        if i == 0 {
            body_p1.push_str(r#"<w:footnoteReference w:id="1"/>"#);
        }
        body_p1.push_str(if i + 1 < 18 {
            "</w:r><w:r><w:br/></w:r>"
        } else {
            "</w:r>"
        });
    }
    let mut body_rest = String::new();
    for i in 0..45 {
        body_rest.push_str(&format!("<w:r><w:t>BODYB{i:02}</w:t>"));
        body_rest.push_str(if i + 1 < 45 {
            "</w:r><w:r><w:br/></w:r>"
        } else {
            "</w:r>"
        });
    }
    let bppr = r#"<w:pPr><w:spacing w:before="0" w:after="0" w:line="400" w:lineRule="exact"/><w:rPr><w:sz w:val="24"/></w:rPr></w:pPr>"#;
    let body_xml = format!(
        r#"<?xml version="1.0"?><w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body><w:p>{bppr}{body_p1}</w:p><w:p>{bppr}{body_rest}</w:p>{SECT}</w:body></w:document>"#
    );

    let mut note_runs = String::new();
    for i in 0..44 {
        note_runs.push_str(&format!(
            "<w:r><w:rPr><w:sz w:val=\"20\"/></w:rPr><w:t>FN{i:02}</w:t>"
        ));
        note_runs.push_str(if i + 1 < 44 {
            "</w:r><w:r><w:br/></w:r>"
        } else {
            "</w:r>"
        });
    }
    let fn_xml = format!(
        r#"<w:footnotes xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main">
           <w:footnote w:type="separator" w:id="-1"><w:p><w:r><w:separator/></w:r></w:p></w:footnote>
           <w:footnote w:type="continuationSeparator" w:id="0"><w:p><w:r><w:continuationSeparator/></w:r></w:p></w:footnote>
           <w:footnote w:id="1"><w:p><w:pPr><w:spacing w:before="0" w:after="0" w:line="240" w:lineRule="exact"/></w:pPr>{note_runs}</w:p></w:footnote>
           </w:footnotes>"#
    );

    let dir = std::env::temp_dir().join("ream-footnote-tall-whole");
    std::fs::create_dir_all(&dir).expect("temp dir");
    let docx = dir.join("tall-footnote.docx");
    write_footnote_fixture(&docx, &body_xml, sx, &fn_xml).expect("fixture");

    let parsed = ream_core::parse_file(&docx).expect("parse");
    let set = ream_core::font::FontSet::new(&font).expect("font set");
    let lay = layout(&parsed.doc, &set, &HashMap::new(), 10.5, &HashMap::new()).0;
    let _ = std::fs::remove_file(&docx);

    // Word reference on this exact fixture: 3 pages; p1 has BODYA00..06 plus all 44 footnote
    // lines FN00..FN43 below the body; p2 has BODYA07..17 and BODYB00..22 with no footnotes;
    // p3 holds BODYB23..44.
    assert_eq!(
        lay.pages.len(),
        3,
        "expected 3 pages as in Word, got {}",
        lay.pages.len()
    );
    let page_counts = |page: usize| -> (usize, usize, usize, f32, f32) {
        let mut a = 0;
        let mut b = 0;
        let mut fn_n = 0;
        let mut min_body = f32::INFINITY;
        let mut max_fn = f32::NEG_INFINITY;
        for l in &lay.pages[page].lines {
            let t: String = l.glyphs.iter().map(|g| g.ch).collect();
            if t.starts_with("BODYA") {
                a += 1;
                min_body = min_body.min(l.baseline);
            } else if t.starts_with("BODYB") {
                b += 1;
                min_body = min_body.min(l.baseline);
            } else if t.contains("FN") {
                fn_n += 1;
                max_fn = max_fn.max(l.baseline);
            }
        }
        (a, b, fn_n, min_body, max_fn)
    };

    let (a1, b1, f1, min_body1, max_fn1) = page_counts(0);
    assert_eq!((a1, b1, f1), (7, 0, 44), "page 1 line counts");
    assert!(
        min_body1 > max_fn1 + 2.0,
        "page 1 body baselines must sit above footnote block ({min_body1} vs {max_fn1})"
    );
    let (a2, b2, f2, ..) = page_counts(1);
    assert_eq!((a2, b2, f2), (11, 23, 0), "page 2 line counts");
    let (a3, b3, f3, ..) = page_counts(2);
    assert_eq!((a3, b3, f3), (0, 22, 0), "page 3 line counts");
}

fn write_footnote_fixture(
    path: &Path,
    document: &str,
    styles: &str,
    footnotes: &str,
) -> zip::result::ZipResult<()> {
    let content_types = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">
<Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/>
<Default Extension="xml" ContentType="application/xml"/>
<Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/>
<Override PartName="/word/styles.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.styles+xml"/>
<Override PartName="/word/footnotes.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.footnotes+xml"/>
</Types>"#;
    let root_rels = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
<Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="word/document.xml"/>
</Relationships>"#;
    let doc_rels = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
<Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles" Target="styles.xml"/>
<Relationship Id="rId2" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/footnotes" Target="footnotes.xml"/>
</Relationships>"#;
    let mut zip = zip::ZipWriter::new(std::fs::File::create(path)?);
    let opts = zip::write::SimpleFileOptions::default();
    for (name, body) in [
        ("[Content_Types].xml", content_types),
        ("_rels/.rels", root_rels),
        ("word/_rels/document.xml.rels", doc_rels),
        ("word/styles.xml", styles),
        ("word/footnotes.xml", footnotes),
        ("word/document.xml", document),
    ] {
        zip.start_file(name, opts)?;
        zip.write_all(body.as_bytes())?;
    }
    zip.finish()?;
    Ok(())
}
