//! Footer bottom anchoring: last line-box bottom sits at `pgMar.footer` above the page edge.

mod common;

use std::collections::HashMap;

use ream_core::doc::parse_document;
use ream_core::layout::{layout, Layout};
use ream_core::styles::StyleTable;
use ream_core::theme::Theme;

const SECT: &str = r#"<w:sectPr><w:pgSz w:w="11906" w:h="16838"/><w:pgMar w:top="1440" w:right="1440" w:bottom="1440" w:left="1440" w:header="720" w:footer="720" w:gutter="0"/></w:sectPr>"#;

fn p_with(ppr: &str, runs: &str) -> String {
    format!(r#"<w:p><w:pPr><w:widowControl w:val="0"/>{ppr}</w:pPr>{runs}</w:p>"#)
}

fn run_xml(text: &str, sz_half_pt: u32) -> String {
    format!(
        r#"<w:r><w:rPr><w:sz w:val="{sz_half_pt}"/><w:szCs w:val="{sz_half_pt}"/></w:rPr><w:t>{text}</w:t></w:r>"#
    )
}

fn parse_body(inner: &str) -> ream_core::model::Doc {
    let xml = format!(
        r#"<?xml version="1.0"?><w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body>{inner}{SECT}</w:body></w:document>"#
    );
    parse_document(
        &xml,
        &StyleTable::default(),
        &Theme::default(),
        &HashMap::new(),
    )
}

fn attach_hf(doc: &mut ream_core::model::Doc, hdr_inner: &str, ftr_inner: &str) {
    let mut hdr = parse_body(hdr_inner);
    let mut ftr = parse_body(ftr_inner);
    for s in hdr.sections.iter_mut().chain(ftr.sections.iter_mut()) {
        s.page.grid = None;
    }
    let hi = doc.headers.len();
    let fi = doc.footers.len();
    doc.headers.push(Box::new(hdr));
    doc.footers.push(Box::new(ftr));
    for s in &mut doc.sections {
        s.header_slot[0] = Some(hi);
        s.footer_slot[0] = Some(fi);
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
fn exact_footer_line_box_bottom_sits_at_footer_dist() {
    let ppr = r#"<w:spacing w:before="0" w:after="0" w:line="360" w:lineRule="exact"/>"#;
    let mut doc = parse_body(&p_with(
        r#"<w:spacing w:before="0" w:after="0" w:line="400" w:lineRule="exact"/>"#,
        &run_xml("body0", 21),
    ));
    // Same paragraph spacing and font size in header and footer: header box top is at height - header_dist.
    attach_hf(
        &mut doc,
        &p_with(ppr, &run_xml("hdr0", 21)),
        &p_with(ppr, &run_xml("ftr0", 21)),
    );
    let lay = run(&doc);
    let setup = lay.pages[0].setup;
    let hdr_b = find_baseline(&lay, 0, "hdr0");
    let ftr_b = find_baseline(&lay, 0, "ftr0");
    let baseline_off = (setup.height - setup.header_dist) - hdr_b;
    // Exact 18 pt line box: baseline to box bottom is (18 - baseline_off).
    let expected = setup.footer_dist + (18.0 - baseline_off);
    assert!(
        (ftr_b - expected).abs() < 1e-3,
        "footer baseline {ftr_b} != expected {expected} (footer_dist {}, baseline_off {baseline_off})",
        setup.footer_dist
    );
}

#[test]
fn multi_line_footer_anchors_last_line_box_and_keeps_pitch() {
    let ppr = r#"<w:spacing w:before="0" w:after="0" w:line="480" w:lineRule="exact"/>"#;
    let mut doc = parse_body(&p_with(
        r#"<w:spacing w:before="0" w:after="0" w:line="400" w:lineRule="exact"/>"#,
        &run_xml("body0", 21),
    ));
    // Identical three-paragraph stack with distinct font sizes in header and footer.
    let hdr_inner = format!(
        "{}{}{}",
        p_with(ppr, &run_xml("hdrA", 20)),
        p_with(ppr, &run_xml("hdrB", 22)),
        p_with(ppr, &run_xml("hdrLast", 28))
    );
    let ftr_inner = format!(
        "{}{}{}",
        p_with(ppr, &run_xml("ftrA", 20)),
        p_with(ppr, &run_xml("ftrB", 22)),
        p_with(ppr, &run_xml("ftrLast", 28))
    );
    attach_hf(&mut doc, &hdr_inner, &ftr_inner);
    let lay = run(&doc);
    let setup = lay.pages[0].setup;
    let (h_a, h_b, h_last) = (
        find_baseline(&lay, 0, "hdrA"),
        find_baseline(&lay, 0, "hdrB"),
        find_baseline(&lay, 0, "hdrLast"),
    );
    let (f_a, f_b, f_last) = (
        find_baseline(&lay, 0, "ftrA"),
        find_baseline(&lay, 0, "ftrB"),
        find_baseline(&lay, 0, "ftrLast"),
    );
    // Relative offsets from the last line must match an uninterrupted flow (no page-break reset).
    for (off_f, off_h) in [(f_a - f_last, h_a - h_last), (f_b - f_last, h_b - h_last)] {
        assert!(
            (off_f - off_h).abs() < 1e-3 && off_f > 20.0,
            "footer offset {off_f} != header offset {off_h}"
        );
    }
    // Third header line box top sits 2 * 24 pt below header top; last footer box top sits at footer_dist + 24.
    let baseline_off_last = (setup.height - setup.header_dist - 48.0) - h_last;
    let expected_last = (setup.footer_dist + 24.0) - baseline_off_last;
    assert!(
        (f_last - expected_last).abs() < 1e-3,
        "last footer baseline {f_last} != expected {expected_last}"
    );
}
