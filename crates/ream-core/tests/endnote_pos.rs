//! Endnote marks, numbering format, document-end flow order, separator rule and page breaks.

mod common;

use std::collections::HashMap;

use ream_core::doc::{parse_document, parse_document_with_endnotes, parse_endnotes, EndnoteNum};
use ream_core::font::FontSet;
use ream_core::layout::{layout, Layout, NO_NOTE};
use ream_core::model::{Block, Doc};
use ream_core::styles::{parse_styles, StyleTable};
use ream_core::theme::Theme;

const SECT: &str = r#"<w:sectPr><w:pgSz w:w="11906" w:h="16838"/><w:pgMar w:top="1440" w:right="1440" w:bottom="1440" w:left="1440" w:header="720" w:footer="720" w:gutter="0"/></w:sectPr>"#;

fn doc_xml(inner: &str) -> String {
    format!(
        r#"<?xml version="1.0"?><w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body>{inner}{SECT}</w:body></w:document>"#
    )
}

fn er_style_xml() -> StyleTable {
    let xml = r#"<w:styles xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:style w:type="character" w:styleId="ER"><w:rPr><w:vertAlign w:val="superscript"/></w:rPr></w:style></w:styles>"#;
    parse_styles(xml, &Theme::default())
}

fn endnote_doc(inner: &str, fmt: &str, start: u32, styles: &StyleTable) -> Doc {
    parse_document_with_endnotes(
        &doc_xml(inner),
        styles,
        &Theme::default(),
        &HashMap::new(),
        &HashMap::new(),
        None,
        &EndnoteNum::new(fmt, start),
    )
}

fn attach_endnotes(doc: &mut Doc, xml: &str, styles: &StyleTable, fmt: &str, start: u32) {
    let (sep, notes) = parse_endnotes(
        xml,
        styles,
        &Theme::default(),
        &HashMap::new(),
        &HashMap::new(),
        &doc.endnote_order,
        &EndnoteNum::new(fmt, start),
    );
    doc.endnote_sep = sep;
    doc.endnotes = notes;
}

fn run(doc: &Doc) -> Layout {
    let font = common::font_path().expect("system font");
    let set = FontSet::new(&font).expect("font set");
    layout(doc, &set, &HashMap::new(), 10.5, &HashMap::new()).0
}

fn line_text(l: &ream_core::layout::Line) -> String {
    l.glyphs.iter().map(|g| g.ch).collect()
}

fn find_line_baseline(lay: &Layout, page: usize, needle: &str) -> f32 {
    lay.pages[page]
        .lines
        .iter()
        .find(|l| line_text(l).contains(needle))
        .unwrap_or_else(|| panic!("missing text {needle:?} on page {page}"))
        .baseline
}

#[test]
fn inline_endnote_marks_are_superscript_without_page_notes() {
    let styles = er_style_xml();
    let body = r#"<w:p><w:pPr><w:spacing w:before="0" w:after="0"/></w:pPr><w:r><w:rPr><w:sz w:val="22"/></w:rPr><w:t>Alpha</w:t></w:r><w:r><w:rPr><w:sz w:val="22"/></w:rPr><w:endnoteReference w:id="7"/></w:r><w:r><w:rPr><w:sz w:val="22"/></w:rPr><w:t>Beta</w:t></w:r><w:r><w:rPr><w:rStyle w:val="ER"/><w:sz w:val="22"/></w:rPr><w:endnoteReference w:id="7"/></w:r><w:r><w:rPr><w:rStyle w:val="ER"/><w:sz w:val="22"/></w:rPr><w:endnoteReference w:id="3"/></w:r></w:p>"#;
    let doc = endnote_doc(body, "lowerRoman", 1, &styles);
    assert!(doc.note_order.is_empty());
    assert_eq!(doc.endnote_order, vec![7, 3]);

    let lay = run(&doc);
    assert_eq!(lay.pages.len(), 1);
    // No page-bottom footnote lines may appear: the only line is the body line itself.
    assert_eq!(lay.pages[0].lines.len(), 1);
    let l = &lay.pages[0].lines[0];
    let base_g = l
        .glyphs
        .iter()
        .find(|g| g.ch == 'A' && g.rise == 0.0)
        .expect("body glyph");
    // Marks: id 7 -> "i", repeated id 7 -> "i", id 3 -> "ii": four superscript glyphs in order.
    let raised: Vec<_> = l.glyphs.iter().filter(|g| g.rise > 0.0).collect();
    assert_eq!(raised.iter().map(|g| g.ch).collect::<String>(), "iiii");
    for g in &raised {
        assert_eq!(g.note, NO_NOTE);
        assert!(g.size < base_g.size && g.size > 0.0);
        assert!(g.rise > 1.0);
    }
}

#[test]
fn endnote_section_orders_notes_draws_rule_and_skips_orphans() {
    let styles = er_style_xml();
    let body = r#"<w:p><w:pPr><w:spacing w:before="0" w:after="200"/></w:pPr><w:r><w:rPr><w:sz w:val="22"/></w:rPr><w:t>BODYALPHA</w:t></w:r><w:r><w:rPr><w:rStyle w:val="ER"/><w:sz w:val="22"/></w:rPr><w:endnoteReference w:id="20"/></w:r></w:p><w:p><w:pPr><w:spacing w:before="0" w:after="0"/></w:pPr><w:r><w:rPr><w:sz w:val="22"/></w:rPr><w:t>BODYOMEGA</w:t></w:r><w:r><w:rPr><w:rStyle w:val="ER"/><w:sz w:val="22"/></w:rPr><w:endnoteReference w:id="10"/></w:r></w:p>"#;
    let mut doc = endnote_doc(body, "lowerRoman", 1, &styles);
    assert_eq!(doc.endnote_order, vec![20, 10]);

    // XML order (10 before 20) is deliberately not reference order.
    let en_xml = r#"<w:endnotes xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:endnote w:type="separator" w:id="0"><w:p><w:pPr><w:spacing w:after="0" w:line="240" w:lineRule="auto"/></w:pPr><w:r><w:separator/></w:r></w:p></w:endnote><w:endnote w:type="continuationSeparator" w:id="1"><w:p><w:pPr><w:spacing w:after="0"/></w:pPr></w:p></w:endnote><w:endnote w:id="10"><w:p><w:pPr><w:spacing w:before="0" w:after="0"/></w:pPr><w:r><w:rPr><w:sz w:val="20"/></w:rPr><w:endnoteRef/></w:r><w:r><w:rPr><w:sz w:val="20"/></w:rPr><w:t xml:space="preserve"> SECONDNOTE</w:t></w:r></w:p></w:endnote><w:endnote w:id="20"><w:p><w:pPr><w:spacing w:before="0" w:after="0"/></w:pPr><w:r><w:rPr><w:sz w:val="20"/></w:rPr><w:endnoteRef/></w:r><w:r><w:rPr><w:sz w:val="20"/></w:rPr><w:t xml:space="preserve"> FIRSTNOTE</w:t></w:r></w:p></w:endnote><w:endnote w:id="99"><w:p><w:r><w:t>ORPHANNOTE</w:t></w:r></w:p></w:endnote></w:endnotes>"#;
    attach_endnotes(&mut doc, en_xml, &styles, "lowerRoman", 1);
    assert!(!doc.endnote_sep.is_empty() && !doc.endnotes.is_empty());

    let lay = run(&doc);
    assert_eq!(lay.pages.len(), 1);
    let all: String = lay.pages[0]
        .lines
        .iter()
        .map(line_text)
        .collect::<Vec<_>>()
        .join("\n");
    assert!(!all.contains("ORPHANNOTE"));

    let b_body = find_line_baseline(&lay, 0, "BODYOMEGA");
    let b_one = find_line_baseline(&lay, 0, "FIRSTNOTE");
    let b_two = find_line_baseline(&lay, 0, "SECONDNOTE");
    assert!(
        b_body > b_one && b_one > b_two,
        "endnotes must flow below body in reference order: {b_body}, {b_one}, {b_two}"
    );

    // First endnote line begins with its own roman mark "i" raised above the line baseline.
    let l_one = lay.pages[0]
        .lines
        .iter()
        .find(|l| line_text(l).contains("FIRSTNOTE"))
        .expect("first endnote line");
    let mark = l_one
        .glyphs
        .iter()
        .find(|g| g.ch == 'i' && g.rise > 0.5)
        .expect("endnoteRef mark glyph");
    assert_eq!(mark.note, NO_NOTE);
    assert_eq!(line_text(l_one).chars().next(), Some('i'));

    // Separator rule sits between last body text and the first endnote line.
    let rules: Vec<_> = lay.pages[0]
        .rects
        .iter()
        .filter(|r| r.fill == Some(0) && (r.h - 0.72).abs() < 1e-3)
        .collect();
    assert_eq!(rules.len(), 1);
    let rule = rules[0];
    assert!((rule.w - 144.0).abs() < 1e-3 && rule.x.abs() < 1e-3);
    assert!(
        b_body > rule.y + rule.h && rule.y > b_one,
        "rule y {} must lie between body baseline {b_body} and endnote baseline {b_one}",
        rule.y
    );
}

#[test]
fn endnote_number_formats_and_starts_apply() {
    let styles = StyleTable::default();
    let refs = |id: u32| {
        format!(
            r#"<w:r><w:rPr><w:rStyle w:val="ER"/></w:rPr><w:endnoteReference w:id="{id}"/></w:r>"#
        )
    };
    let sep_run = r#"<w:r><w:t>|</w:t></w:r>"#;
    let inner = format!(
        "<w:p>{sep_run}{}{sep_run}{}{sep_run}{}{sep_run}</w:p>",
        refs(8),
        refs(9),
        refs(8)
    );

    let doc = parse_document(
        &doc_xml(&inner),
        &styles,
        &Theme::default(),
        &HashMap::new(),
    );
    let Block::Para(p) = &doc.blocks[0] else {
        panic!("expected paragraph");
    };
    let text: String = p.runs.iter().map(|r| r.text.as_str()).collect();
    assert_eq!(text, "|i|ii|i|");

    let roman_upper = endnote_doc(&inner, "upperRoman", 4, &styles);
    let Block::Para(p) = &roman_upper.blocks[0] else {
        panic!("expected paragraph");
    };
    let text: String = p.runs.iter().map(|r| r.text.as_str()).collect();
    assert_eq!(text, "|IV|V|IV|");

    let letters = endnote_doc(&inner, "lowerLetter", 3, &styles);
    let Block::Para(p) = &letters.blocks[0] else {
        panic!("expected paragraph");
    };
    let text: String = p.runs.iter().map(|r| r.text.as_str()).collect();
    assert_eq!(text, "|c|d|c|");

    // endnoteRef inside endnote bodies follows the same format and start.
    let en_xml = r#"<w:endnotes xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:endnote w:id="8"><w:p><w:r><w:rPr><w:vertAlign w:val="superscript"/></w:rPr><w:endnoteRef/></w:r><w:r><w:t xml:space="preserve"> NoteA</w:t></w:r></w:p></w:endnote><w:endnote w:id="9"><w:p><w:r><w:endnoteRef/></w:r><w:r><w:t xml:space="preserve"> NoteB</w:t></w:r></w:p></w:endnote></w:endnotes>"#;
    let (sep_fallback, notes) = parse_endnotes(
        en_xml,
        &styles,
        &Theme::default(),
        &HashMap::new(),
        &HashMap::new(),
        &roman_upper.endnote_order,
        &EndnoteNum::new("upperRoman", 4),
    );
    assert!(
        !sep_fallback.is_empty(),
        "fallback separator paragraph expected"
    );
    let joined: String = notes
        .iter()
        .filter_map(|b| match b {
            Block::Para(p) => Some(p.runs.iter().map(|r| r.text.as_str()).collect::<String>()),
            _ => None,
        })
        .collect::<Vec<_>>()
        .join("|");
    assert_eq!(joined, "IV NoteA|V NoteB");
}

#[test]
fn endnotes_move_to_next_page_when_rule_cannot_fit() {
    let styles = StyleTable::default();
    let probe = endnote_doc("", "lowerRoman", 1, &styles);
    let body_h = probe.page.height - probe.page.margin_top - probe.page.margin_bottom;
    // 18 pt fixed lines pack page 1 to within (0, 18) pt of remaining space; the 24 pt exact
    // separator line box cannot fit there, so the separator and endnote must both move to page 2.
    let n_fill = ((body_h / 18.0).floor() as usize).max(2) - 1;
    let mut inner: String = (0..n_fill)
        .map(|i| {
            format!(
                r#"<w:p><w:pPr><w:widowControl w:val="0"/><w:spacing w:before="0" w:after="0" w:line="360" w:lineRule="exact"/></w:pPr><w:r><w:rPr><w:sz w:val="20"/></w:rPr><w:t>Alphaf{i}</w:t></w:r></w:p>"#
            )
        })
        .collect();
    inner.push_str(r#"<w:p><w:pPr><w:spacing w:before="0" w:after="0" w:line="360" w:lineRule="exact"/></w:pPr><w:r><w:rPr><w:sz w:val="20"/></w:rPr><w:t>AlphaTAIL</w:t></w:r><w:r><w:rPr><w:sz w:val="20"/></w:rPr><w:endnoteReference w:id="5"/></w:r></w:p>"#);
    let mut doc = endnote_doc(&inner, "lowerRoman", 1, &styles);
    assert_eq!(doc.endnote_order, vec![5]);
    let en_xml = r#"<w:endnotes xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:endnote w:type="separator" w:id="0"><w:p><w:pPr><w:spacing w:before="0" w:after="0" w:line="480" w:lineRule="exact"/></w:pPr><w:r><w:separator/></w:r></w:p></w:endnote><w:endnote w:id="5"><w:p><w:pPr><w:spacing w:before="0" w:after="0"/></w:pPr><w:r><w:rPr><w:sz w:val="20"/></w:rPr><w:endnoteRef/></w:r><w:r><w:rPr><w:sz w:val="20"/></w:rPr><w:t xml:space="preserve"> FlowEndNote</w:t></w:r></w:p></w:endnote></w:endnotes>"#;
    attach_endnotes(&mut doc, en_xml, &styles, "lowerRoman", 1);

    let lay = run(&doc);
    assert_eq!(lay.pages.len(), 2, "expected exactly two pages");
    assert!(
        !lay.pages[0]
            .lines
            .iter()
            .any(|l| line_text(l).contains("FlowEndNote")),
        "endnote must not be placed on the full first page"
    );
    let p1 = &lay.pages[1];
    let b_end = p1
        .lines
        .iter()
        .find(|l| line_text(l).contains("FlowEndNote"))
        .map(|l| l.baseline)
        .expect("endnote on page 2");
    let top_y = p1.setup.height - p1.setup.margin_top;
    assert!(b_end < top_y);
    let rule_on_p1 = p1
        .rects
        .iter()
        .any(|r| (r.h - 0.72).abs() < 1e-3 && r.y > b_end && r.y + r.h < top_y);
    assert!(
        rule_on_p1,
        "separator rule must sit on page 2 above endnote text"
    );
}
