//! Body top clearance below low headers: `pgMar.top` vs header line-box bottom.

mod common;

use std::collections::HashMap;

use ream_core::doc::parse_document;
use ream_core::layout::{layout, Layout};
use ream_core::styles::StyleTable;
use ream_core::theme::Theme;

const SECT_LOW: &str = r#"<w:sectPr><w:pgSz w:w="11906" w:h="16838"/><w:pgMar w:top="800" w:right="1440" w:bottom="800" w:left="1440" w:header="720" w:footer="720" w:gutter="0"/></w:sectPr>"#;
const SECT_NORMAL: &str = r#"<w:sectPr><w:pgSz w:w="11906" w:h="16838"/><w:pgMar w:top="1440" w:right="1440" w:bottom="1440" w:left="1440" w:header="720" w:footer="720" w:gutter="0"/></w:sectPr>"#;

fn exact_p(ppr_extra: &str, inner_runs: &str, line_twips: u32) -> String {
    format!(
        r#"<w:p><w:pPr><w:widowControl w:val="0"/><w:spacing w:before="0" w:after="0" w:line="{line_twips}" w:lineRule="exact"/>{ppr_extra}</w:pPr><w:r>{inner_runs}</w:r></w:p>"#
    )
}

fn parse_body(inner: &str, sect: &str) -> ream_core::model::Doc {
    let xml = format!(
        r#"<?xml version="1.0"?><w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body>{inner}{sect}</w:body></w:document>"#
    );
    parse_document(
        &xml,
        &StyleTable::default(),
        &Theme::default(),
        &HashMap::new(),
    )
}

fn attach_header(doc: &mut ream_core::model::Doc, runs_xml: &str) {
    let hp = exact_p("", runs_xml, 360);
    let mut hdr = parse_body(&hp, SECT_NORMAL);
    for s in &mut hdr.sections {
        s.page.grid = None;
    }
    let idx = doc.headers.len();
    doc.headers.push(Box::new(hdr));
    for s in &mut doc.sections {
        s.header_slot[0] = Some(idx);
        s.page.grid = None;
    }
}

fn run(doc: &ream_core::model::Doc) -> Layout {
    let font = common::font_path().expect("system font");
    let set = ream_core::font::FontSet::new(&font).expect("font set");
    layout(doc, &set, &HashMap::new(), 10.5, &HashMap::new()).0
}

fn find_baseline(lay: &Layout, page: usize, needle: &str) -> f32 {
    lay.pages[page]
        .lines
        .iter()
        .find(|l| {
            l.glyphs
                .iter()
                .map(|g| g.ch)
                .collect::<String>()
                .contains(needle)
        })
        .unwrap_or_else(|| panic!("missing text {needle} on page {page}"))
        .baseline
}

#[test]
fn low_header_pushes_body_below_header_line_box() {
    let mut doc = parse_body(&exact_p("", "<w:t>body0</w:t>", 400), SECT_LOW);
    attach_header(&mut doc, "<w:t>hdr</w:t>");
    let lay = run(&doc);
    assert_eq!(lay.pages.len(), 1);
    // Header baseline at 36 + 0.8*18 = 50.4 from page top; body top pushed to 36 + 18 = 54,
    // body baseline at 54 + 0.8*20 = 70 from page top (Word exports 50.40 and 70.08).
    let delta = find_baseline(&lay, 0, "hdr") - find_baseline(&lay, 0, "body0");
    assert!(
        (delta - 19.6).abs() < 0.01,
        "baseline delta {delta} != 19.6"
    );
}

#[test]
fn normal_top_margin_is_not_pushed_by_higher_header() {
    let mut doc = parse_body(&exact_p("", "<w:t>body0</w:t>", 400), SECT_NORMAL);
    attach_header(&mut doc, "<w:t>hdr</w:t>");
    let lay = run(&doc);
    // Header baseline at 50.4 from page top; body at margin top 72 + 0.8*20 = 88 (Word exports 50.40 and 88.10).
    let delta = find_baseline(&lay, 0, "hdr") - find_baseline(&lay, 0, "body0");
    assert!(
        (delta - 37.6).abs() < 0.01,
        "baseline delta {delta} != 37.6"
    );
}

#[test]
fn section_without_header_keeps_margin_top() {
    let mut plain = parse_body(&exact_p("", "<w:t>body0</w:t>", 400), SECT_LOW);
    for s in &mut plain.sections {
        s.page.grid = None;
    }
    let with_hdr = {
        let mut d = parse_body(&exact_p("", "<w:t>body0</w:t>", 400), SECT_LOW);
        attach_header(&mut d, "<w:t>hdr</w:t>");
        d
    };
    let plain_b = find_baseline(&run(&plain), 0, "body0");
    let pushed_b = find_baseline(&run(&with_hdr), 0, "body0");
    let mut no_ref = with_hdr.clone();
    for s in &mut no_ref.sections {
        s.header_slot = [None, None, None];
    }
    let no_ref_b = find_baseline(&run(&no_ref), 0, "body0");
    assert!((plain_b - no_ref_b).abs() < 1e-4);
    assert!(pushed_b < plain_b - 1.0, "low header must push body down");
}

#[test]
fn two_line_header_pushes_body_below_second_header_line() {
    let mut doc = parse_body(&exact_p("", "<w:t>body0</w:t>", 400), SECT_LOW);
    attach_header(&mut doc, "<w:t>ha</w:t><w:br/><w:t>hb</w:t>");
    let lay = run(&doc);
    // Header baselines at 36 + 0.8*18 = 50.4 and 54 + 0.8*18 = 68.4 from page top;
    // body starts at 36 + 36 = 72 with baseline at 72 + 0.8*20 = 88.
    let delta = find_baseline(&lay, 0, "ha") - find_baseline(&lay, 0, "body0");
    assert!(
        (delta - 37.6).abs() < 0.01,
        "baseline delta {delta} != 37.6"
    );
    let hb_delta = find_baseline(&lay, 0, "hb") - find_baseline(&lay, 0, "body0");
    assert!(
        (hb_delta - 19.6).abs() < 0.01,
        "second header baseline delta {hb_delta} != 19.6"
    );
}

#[test]
fn continuation_page_also_clears_low_header() {
    let mut paras = String::new();
    for i in 0..50 {
        paras.push_str(&exact_p("", &format!("<w:t>b{i:02}</w:t>"), 400));
    }
    let mut doc = parse_body(&paras, SECT_LOW);
    attach_header(&mut doc, "<w:t>hdr</w:t>");
    let lay = run(&doc);
    assert!(
        lay.pages.len() >= 2,
        "50 exact 20 pt lines must wrap onto page 2"
    );
    for page in 0..2 {
        let hdr_b = find_baseline(&lay, page, "hdr");
        let first_body = lay.pages[page]
            .lines
            .iter()
            .filter(|l| {
                l.glyphs
                    .iter()
                    .map(|g| g.ch)
                    .collect::<String>()
                    .starts_with('b')
            })
            .map(|l| l.baseline)
            .fold(f32::MIN, f32::max);
        assert!(
            (hdr_b - first_body - 19.6).abs() < 0.01,
            "page {page} first body baseline clearance {}",
            hdr_b - first_body
        );
    }
}
