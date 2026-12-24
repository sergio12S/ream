//! Adjacent footnotes separate by `max(prev_after, next_before)` just like body paragraphs.

mod common;

use std::collections::HashMap;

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
fn carried_footnote_reserves_area_on_next_page_without_new_references() {
    let Some(font) = common::font_path() else {
        return;
    };
    let sx = r#"<w:styles xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:style w:type="paragraph" w:styleId="Normal" w:default="1"/></w:styles>"#;
    let styles = parse_styles(sx, &Theme::default());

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
    let mut doc = parse_document(&body_xml, &styles, &Theme::default(), &HashMap::new());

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
    let numbers: HashMap<u32, u32> = [(1, 1)].into_iter().collect();
    doc.footnotes = parse_footnotes(
        &fn_xml,
        &styles,
        &Theme::default(),
        &HashMap::new(),
        &HashMap::new(),
        &numbers,
    );
    let set = ream_core::font::FontSet::new(&font).expect("font set");
    let lay = layout(&doc, &set, &HashMap::new(), 10.0, &HashMap::new()).0;

    assert!(
        lay.pages.len() <= 4,
        "carried footnote must not dribble one line per page: pages={}",
        lay.pages.len()
    );
    assert!(lay.pages.len() >= 2);
    let p2 = &lay.pages[1];
    let fn_lines: Vec<f32> = p2
        .lines
        .iter()
        .filter(|l| {
            l.glyphs
                .iter()
                .map(|g| g.ch)
                .collect::<String>()
                .contains("FN")
        })
        .map(|l| l.baseline)
        .collect();
    let body_lines: Vec<f32> = p2
        .lines
        .iter()
        .filter(|l| {
            l.glyphs
                .iter()
                .map(|g| g.ch)
                .collect::<String>()
                .contains("BODY")
        })
        .map(|l| l.baseline)
        .collect();
    assert!(
        fn_lines.len() >= 8,
        "carried footnote lines should finish together on page 2, got {} lines",
        fn_lines.len()
    );
    assert!(!body_lines.is_empty(), "page 2 also holds body lines");
    let min_body = body_lines.iter().cloned().fold(f32::INFINITY, f32::min);
    let max_fn = fn_lines.iter().cloned().fold(f32::NEG_INFINITY, f32::max);
    assert!(
        min_body > max_fn + 2.0,
        "page 2 body lines must sit above carried footnote block (min body {min_body}, max footnote {max_fn})"
    );
}
