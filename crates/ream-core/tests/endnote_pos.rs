//! Endnote marks, section numbering, `docEnd`/`sectEnd` placement, rules and continuation pages.

mod common;

use std::collections::HashMap;

use ream_core::doc::{parse_document, parse_document_full, parse_endnotes};
use ream_core::font::FontSet;
use ream_core::layout::{layout, Layout, NO_NOTE};
use ream_core::model::{Block, Doc, Vert};
use ream_core::styles::{parse_styles, StyleTable};
use ream_core::theme::Theme;

const SECT: &str = r#"<w:sectPr><w:pgSz w:w="11906" w:h="16838"/><w:pgMar w:top="1440" w:right="1440" w:bottom="1440" w:left="1440" w:header="720" w:footer="720" w:gutter="0"/></w:sectPr>"#;
const EN_SPACING: &str = r#"<w:spacing w:before="0" w:after="0" w:line="240" w:lineRule="auto"/>"#;

fn sect_xml(fmt: &str, start: u32, extra_pr: &str, sect_type: &str) -> String {
    let t = if sect_type.is_empty() {
        String::new()
    } else {
        format!(r#"<w:type w:val="{sect_type}"/>"#)
    };
    format!(
        r#"<w:sectPr><w:endnotePr><w:numFmt w:val="{fmt}"/><w:numStart w:val="{start}"/>{extra_pr}</w:endnotePr>{t}<w:pgSz w:w="11906" w:h="16838"/><w:pgMar w:top="1440" w:right="1440" w:bottom="1440" w:left="1440" w:header="720" w:footer="720" w:gutter="0"/></w:sectPr>"#
    )
}

fn doc_xml(inner: &str) -> String {
    format!(
        r#"<?xml version="1.0"?><w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body>{inner}{SECT}</w:body></w:document>"#
    )
}

fn er_style_xml() -> StyleTable {
    let xml = r#"<w:styles xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:style w:type="character" w:styleId="ER"><w:rPr><w:vertAlign w:val="superscript"/></w:rPr></w:style></w:styles>"#;
    parse_styles(xml, &Theme::default())
}

fn full_doc(inner: &str, end_sect: &str, styles: &StyleTable) -> Doc {
    let xml = format!(
        r#"<?xml version="1.0"?><w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body>{inner}{end_sect}</w:body></w:document>"#
    );
    parse_document_full(
        &xml,
        styles,
        &Theme::default(),
        &HashMap::new(),
        &HashMap::new(),
        None,
    )
}

fn endnote_doc(inner: &str, fmt: &str, start: u32, styles: &StyleTable) -> Doc {
    full_doc(inner, &sect_xml(fmt, start, "", ""), styles)
}

fn attach_endnotes(doc: &mut Doc, xml: &str, styles: &StyleTable) {
    let (sep, cont, notes) = parse_endnotes(
        xml,
        styles,
        &Theme::default(),
        &HashMap::new(),
        &HashMap::new(),
        &doc.endnote_marks,
    );
    doc.endnote_sep = sep;
    doc.endnote_cont_sep = cont;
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

fn page_text(page: &ream_core::layout::Page) -> String {
    page.lines
        .iter()
        .map(line_text)
        .collect::<Vec<_>>()
        .join("\n")
}

fn find_line_baseline(lay: &Layout, page: usize, needle: &str) -> f32 {
    lay.pages[page]
        .lines
        .iter()
        .find(|l| line_text(l).contains(needle))
        .unwrap_or_else(|| panic!("missing text {needle:?} on page {page}"))
        .baseline
}

fn ref_run(id: u32) -> String {
    format!(r#"<w:r><w:rPr><w:rStyle w:val="ER"/></w:rPr><w:endnoteReference w:id="{id}"/></w:r>"#)
}

fn note_xml(id: u32, text: &str, spacing: &str) -> String {
    format!(
        r#"<w:endnote w:id="{id}"><w:p><w:pPr>{spacing}</w:pPr><w:r><w:rPr><w:vertAlign w:val="superscript"/><w:sz w:val="20"/></w:rPr><w:endnoteRef/></w:r><w:r><w:rPr><w:sz w:val="20"/></w:rPr><w:t xml:space="preserve"> {text}</w:t></w:r></w:p></w:endnote>"#
    )
}

fn en_wrap(inner: &str) -> String {
    format!(
        r#"<w:endnotes xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main">{inner}</w:endnotes>"#
    )
}

#[test]
fn inline_endnote_marks_are_superscript_without_page_notes() {
    let styles = er_style_xml();
    let body = format!(
        "<w:p><w:pPr><w:spacing w:before=\"0\" w:after=\"0\"/></w:pPr><w:r><w:rPr><w:sz w:val=\"22\"/></w:rPr><w:t>Alpha</w:t></w:r>{}<w:r><w:rPr><w:sz w:val=\"22\"/></w:rPr><w:t>Beta</w:t></w:r>{}{}</w:p>",
        ref_run(7),
        ref_run(7),
        ref_run(3)
    );
    let doc = endnote_doc(&body, "lowerRoman", 1, &styles);
    assert!(doc.note_order.is_empty());
    assert_eq!(doc.endnote_order, vec![7, 3]);

    let lay = run(&doc);
    assert_eq!(lay.pages.len(), 1);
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
    let body = format!(
        r#"<w:p><w:pPr><w:spacing w:before="0" w:after="200"/></w:pPr><w:r><w:rPr><w:sz w:val="22"/></w:rPr><w:t>BODYALPHA</w:t></w:r>{}</w:p><w:p><w:pPr><w:spacing w:before="0" w:after="0"/></w:pPr><w:r><w:rPr><w:sz w:val="22"/></w:rPr><w:t>BODYOMEGA</w:t></w:r>{}</w:p>"#,
        ref_run(20),
        ref_run(10)
    );
    let mut doc = endnote_doc(&body, "lowerRoman", 1, &styles);
    assert_eq!(doc.endnote_order, vec![20, 10]);

    let en_xml = en_wrap(&format!(
        "<w:endnote w:type=\"separator\" w:id=\"0\"><w:p><w:pPr>{EN_SPACING}</w:pPr><w:r><w:separator/></w:r></w:p></w:endnote><w:endnote w:type=\"continuationSeparator\" w:id=\"1\"><w:p><w:pPr>{EN_SPACING}</w:pPr><w:r><w:continuationSeparator/></w:r></w:p></w:endnote>{}{}<w:endnote w:id=\"99\"><w:p><w:r><w:t>ORPHANNOTE</w:t></w:r></w:p></w:endnote>",
        note_xml(10, "SECONDNOTE", EN_SPACING),
        note_xml(20, "FIRSTNOTE", EN_SPACING)
    ));
    attach_endnotes(&mut doc, &en_xml, &styles);
    assert!(!doc.endnote_sep.is_empty() && !doc.endnotes.is_empty());

    let lay = run(&doc);
    assert_eq!(lay.pages.len(), 1);
    assert!(!page_text(&lay.pages[0]).contains("ORPHANNOTE"));

    let b_body = find_line_baseline(&lay, 0, "BODYOMEGA");
    let b_one = find_line_baseline(&lay, 0, "FIRSTNOTE");
    let b_two = find_line_baseline(&lay, 0, "SECONDNOTE");
    assert!(b_body > b_one && b_one > b_two);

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

    let rules: Vec<_> = lay.pages[0]
        .rects
        .iter()
        .filter(|r| r.fill == Some(0) && (r.h - 0.72).abs() < 1e-3)
        .collect();
    assert_eq!(rules.len(), 1);
    let rule = rules[0];
    assert!((rule.w - 144.0).abs() < 1e-3 && rule.x.abs() < 1e-3);
    assert!(b_body > rule.y + rule.h && rule.y > b_one);
}

#[test]
fn endnote_number_formats_and_starts_apply() {
    let styles = StyleTable::default();
    let inner = format!(
        "<w:p><w:r><w:t>|</w:t></w:r>{}<w:r><w:t>|</w:t></w:r>{}<w:r><w:t>|</w:t></w:r>{}<w:r><w:t>|</w:t></w:r></w:p>",
        ref_run(8),
        ref_run(9),
        ref_run(8)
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

    let en_xml = en_wrap(&format!(
        "{}{}",
        note_xml(8, "NoteA", ""),
        note_xml(9, "NoteB", "")
    ));
    let (sep_fallback, _, notes) = parse_endnotes(
        &en_xml,
        &styles,
        &Theme::default(),
        &HashMap::new(),
        &HashMap::new(),
        &roman_upper.endnote_marks,
    );
    assert!(!sep_fallback.is_empty());
    let joined: String = roman_upper
        .endnote_order
        .iter()
        .filter_map(|id| notes.get(id))
        .flatten()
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
    let n_fill = ((body_h / 18.0).floor() as usize).max(2) - 1;
    let mut inner: String = (0..n_fill)
        .map(|i| {
            format!(
                r#"<w:p><w:pPr><w:widowControl w:val="0"/><w:spacing w:before="0" w:after="0" w:line="360" w:lineRule="exact"/></w:pPr><w:r><w:rPr><w:sz w:val="20"/></w:rPr><w:t>Alphaf{i}</w:t></w:r></w:p>"#
            )
        })
        .collect();
    inner.push_str(&format!(
        r#"<w:p><w:pPr><w:spacing w:before="0" w:after="0" w:line="360" w:lineRule="exact"/></w:pPr><w:r><w:rPr><w:sz w:val="20"/></w:rPr><w:t>AlphaTAIL</w:t></w:r>{}</w:p>"#,
        ref_run(5)
    ));
    let mut doc = endnote_doc(&inner, "lowerRoman", 1, &styles);
    assert_eq!(doc.endnote_order, vec![5]);
    let en_xml = en_wrap(&format!(
        r#"<w:endnote w:type="separator" w:id="0"><w:p><w:pPr><w:spacing w:before="0" w:after="0" w:line="480" w:lineRule="exact"/></w:pPr><w:r><w:separator/></w:r></w:p></w:endnote>{}"#,
        note_xml(5, "FlowEndNote", EN_SPACING)
    ));
    attach_endnotes(&mut doc, &en_xml, &styles);

    let lay = run(&doc);
    assert_eq!(lay.pages.len(), 2);
    assert!(!lay.pages[0]
        .lines
        .iter()
        .any(|l| line_text(l).contains("FlowEndNote")));
    let b_end = find_line_baseline(&lay, 1, "FlowEndNote");
    let top_y = lay.pages[1].setup.height - lay.pages[1].setup.margin_top;
    assert!(b_end < top_y);
    let rule_on_p1 = lay.pages[1]
        .rects
        .iter()
        .any(|r| (r.h - 0.72).abs() < 1e-3 && r.y > b_end && r.y + r.h < top_y);
    assert!(rule_on_p1);
}

#[test]
fn sect_end_places_section_notes_and_breaks_page_even_when_continuous() {
    let styles = StyleTable::default();
    let s1_sect = sect_xml("decimal", 1, r#"<w:numRestart w:val="eachSect"/>"#, "");
    let s2_sect = sect_xml(
        "decimal",
        1,
        r#"<w:numRestart w:val="eachSect"/>"#,
        "continuous",
    );
    let inner = format!(
        r#"<w:p><w:pPr><w:spacing w:before="0" w:after="0"/></w:pPr><w:r><w:rPr><w:sz w:val="20"/></w:rPr><w:t>S1BODY</w:t></w:r>{}</w:p><w:p><w:pPr><w:spacing w:before="0" w:after="0"/>{s1_sect}</w:pPr><w:r><w:rPr><w:sz w:val="20"/></w:rPr><w:t>S1LAST</w:t></w:r>{}</w:p><w:p><w:pPr><w:spacing w:before="0" w:after="0"/></w:pPr><w:r><w:rPr><w:sz w:val="20"/></w:rPr><w:t>S2BODY</w:t></w:r>{}</w:p>"#,
        ref_run(10),
        ref_run(20),
        ref_run(30)
    );
    let mut doc = full_doc(&inner, &s2_sect, &styles);
    doc.endnote_pos_sect = true;
    assert_eq!(doc.endnote_sec_ids, vec![vec![10, 20], vec![30]]);

    let en_xml = en_wrap(&format!(
        "<w:endnote w:type=\"separator\" w:id=\"-1\"><w:p><w:pPr>{EN_SPACING}</w:pPr><w:r><w:separator/></w:r></w:p></w:endnote><w:endnote w:type=\"continuationSeparator\" w:id=\"0\"><w:p><w:pPr>{EN_SPACING}</w:pPr><w:r><w:continuationSeparator/></w:r></w:p></w:endnote>{}{}{}",
        note_xml(10, "ONEALPHA", EN_SPACING),
        note_xml(20, "ONEBETA", EN_SPACING),
        note_xml(30, "TWOGAMMA", EN_SPACING)
    ));
    attach_endnotes(&mut doc, &en_xml, &styles);

    let lay = run(&doc);
    assert_eq!(lay.pages.len(), 2);
    let p0 = page_text(&lay.pages[0]);
    let p1 = page_text(&lay.pages[1]);
    assert!(p0.contains("S1BODY") && p0.contains("S1LAST"));
    assert!(p0.contains("ONEALPHA") && p0.contains("ONEBETA"));
    assert!(!p0.contains("S2BODY") && !p0.contains("TWOGAMMA"));
    assert!(p1.contains("S2BODY") && p1.contains("TWOGAMMA"));
    assert!(!p1.contains("ONEALPHA"));

    assert!(
        find_line_baseline(&lay, 0, "S1LAST") > find_line_baseline(&lay, 0, "ONEALPHA")
            && find_line_baseline(&lay, 0, "ONEALPHA") > find_line_baseline(&lay, 0, "ONEBETA")
    );
    let l_two = lay.pages[1]
        .lines
        .iter()
        .find(|l| line_text(l).contains("TWOGAMMA"))
        .expect("sec 2 note");
    assert_eq!(line_text(l_two).chars().next(), Some('1'));
    assert!(l_two.glyphs.iter().any(|g| g.ch == '1' && g.rise > 0.5));
}

#[test]
fn sect_end_continuous_break_without_notes_keeps_flow_on_same_page() {
    let styles = StyleTable::default();
    let s1_sect = sect_xml("lowerRoman", 1, "", "");
    let s2_sect = sect_xml("lowerRoman", 1, "", "continuous");
    let inner = format!(
        r#"<w:p><w:pPr><w:spacing w:before="0" w:after="0"/></w:pPr><w:r><w:rPr><w:sz w:val="20"/></w:rPr><w:t>S1PLAIN</w:t></w:r></w:p><w:p><w:pPr><w:spacing w:before="0" w:after="0"/>{s1_sect}</w:pPr></w:p><w:p><w:pPr><w:spacing w:before="0" w:after="0"/></w:pPr><w:r><w:rPr><w:sz w:val="20"/></w:rPr><w:t>S2BODY</w:t></w:r>{}</w:p>"#,
        ref_run(5)
    );
    let mut doc = full_doc(&inner, &s2_sect, &styles);
    doc.endnote_pos_sect = true;
    assert!(doc.endnote_sec_ids[0].is_empty() && doc.endnote_sec_ids[1] == vec![5]);

    let en_xml = en_wrap(&note_xml(5, "NOTE5", EN_SPACING));
    attach_endnotes(&mut doc, &en_xml, &styles);
    let lay = run(&doc);
    assert_eq!(lay.pages.len(), 1);
    let txt = page_text(&lay.pages[0]);
    assert!(txt.contains("S1PLAIN") && txt.contains("S2BODY") && txt.contains("NOTE5"));
}

#[test]
fn section_numbering_uses_sect_pr_format_start_and_restart_only() {
    // Mirrors Word probe D3: `settings.xml` numbering is ignored; section counter continues unless
    // `numRestart=eachSect` resets it, and omitted `numStart` defaults to 1.
    let s1 = sect_xml("decimal", 10, r#"<w:numRestart w:val="eachSect"/>"#, "");
    let s2 = sect_xml("upperRoman", 1, "", "").replace(r#"<w:numStart w:val="1"/>"#, "");
    // Ids 11 and 12 both sit before the paragraph `sectPr` closes section 1; id 13 is in section 2.
    let body = format!(
        "<w:p>{}{}</w:p><w:p><w:pPr>{s1}</w:pPr><w:r><w:t>x</w:t></w:r></w:p><w:p>{}</w:p>",
        ref_run(11),
        ref_run(12),
        ref_run(13)
    );
    let doc = full_doc(&body, &s2, &StyleTable::default());
    assert_eq!(doc.endnote_order, vec![11, 12, 13]);
    assert_eq!(doc.endnote_marks.get(&11).map(String::as_str), Some("10"));
    assert_eq!(doc.endnote_marks.get(&12).map(String::as_str), Some("11"));
    assert_eq!(doc.endnote_marks.get(&13).map(String::as_str), Some("III"));

    // Mirrors Word probe E2: continuous section with `numStart=5` after two notes displays `3 - 1 + 5 = 7`.
    let s1b = sect_xml("lowerRoman", 1, "", "");
    let s2b = sect_xml("decimal", 5, "", "");
    let body2 = format!(
        "<w:p>{}{}</w:p><w:p><w:pPr>{s1b}</w:pPr><w:r><w:t>x</w:t></w:r></w:p><w:p>{}</w:p>",
        ref_run(21),
        ref_run(22),
        ref_run(23)
    );
    let doc2 = full_doc(&body2, &s2b, &StyleTable::default());
    assert_eq!(doc2.endnote_marks.get(&21).map(String::as_str), Some("i"));
    assert_eq!(doc2.endnote_marks.get(&22).map(String::as_str), Some("ii"));
    assert_eq!(doc2.endnote_marks.get(&23).map(String::as_str), Some("7"));
}

#[test]
fn continuation_pages_draw_continuation_rule_above_notes() {
    let styles = StyleTable::default();
    let mut body = String::new();
    let mut body_refs = String::new();
    let mut notes_xml = String::from(
        r#"<w:endnote w:type="separator" w:id="-1"><w:p><w:pPr><w:spacing w:before="0" w:after="0" w:line="240" w:lineRule="auto"/></w:pPr><w:r><w:separator/></w:r></w:p></w:endnote>"#,
    );
    for i in 1..=60u32 {
        body_refs.push_str(&ref_run(i));
        if i % 5 == 0 {
            body.push_str(&format!(
                r#"<w:p><w:pPr><w:spacing w:before="0" w:after="0" w:line="240" w:lineRule="auto"/></w:pPr>{body_refs}</w:p>"#
            ));
            body_refs.clear();
        }
        notes_xml.push_str(&note_xml(
            i,
            &format!(
                "Note{i} continuation rule check sentence with enough words to wrap across several lines. Note{i} continuation rule check sentence repeats here for width. Note{i} final wrap segment."
            ),
            EN_SPACING,
        ));
    }
    let en_std = en_wrap(&format!(
        "{notes_xml}<w:endnote w:type=\"continuationSeparator\" w:id=\"0\"><w:p><w:pPr>{EN_SPACING}</w:pPr><w:r><w:continuationSeparator/></w:r></w:p></w:endnote>"
    ));
    let mut doc = endnote_doc(&body, "decimal", 1, &styles);
    attach_endnotes(&mut doc, &en_std, &styles);
    let lay = run(&doc);
    assert!(lay.pages.len() >= 3, "notes must span multiple pages");
    assert!(
        page_text(&lay.pages[0]).contains("Note1"),
        "notes start on page 1"
    );
    for p in lay.pages.iter().skip(1).filter(|p| !p.lines.is_empty()) {
        let pw = p.setup.body_width();
        let top_y = p.setup.height - p.setup.margin_top;
        let bar = p
            .rects
            .iter()
            .find(|r| (r.h - 0.72).abs() < 1e-3 && r.w > pw - 1.0 && r.x.abs() < 1.0)
            .expect("full-width continuation rule on continuation page");
        let depth = top_y - (bar.y + bar.h);
        assert!(
            (5.0..15.0).contains(&depth),
            "continuation bar depth {depth}"
        );
        assert!(
            p.lines.iter().all(|l| l.baseline < bar.y),
            "continuation rule must sit above every note line on its page"
        );
    }

    let en_custom = en_wrap(&format!(
        "{notes_xml}<w:endnote w:type=\"continuationSeparator\" w:id=\"0\"><w:p><w:pPr><w:spacing w:before=\"0\" w:after=\"120\" w:line=\"240\" w:lineRule=\"auto\"/></w:pPr><w:r><w:rPr><w:sz w:val=\"20\"/></w:rPr><w:t xml:space=\"preserve\">CONT-MARK </w:t></w:r><w:r><w:continuationSeparator/></w:r></w:p></w:endnote>"
    ));
    attach_endnotes(&mut doc, &en_custom, &styles);
    let lay2 = run(&doc);
    let p2 = &lay2.pages[1];
    let pw = p2.setup.body_width();
    let bar = p2
        .rects
        .iter()
        .find(|r| (r.h - 0.72).abs() < 1e-3 && r.x > 20.0)
        .expect("custom continuation rule offset by CONT-MARK text");
    assert!(
        ((bar.x + bar.w) - pw).abs() < 1.0,
        "bar right edge {} + width {} must reach margin {}",
        bar.x,
        bar.w,
        pw
    );
    assert!(page_text(p2).contains("CONT-MARK"));
    let cont = p2
        .lines
        .iter()
        .find(|l| line_text(l).contains("CONT-MARK"))
        .expect("continuation marker line");
    let text_end = cont
        .glyphs
        .iter()
        .filter(|g| g.ch != ' ')
        .map(|g| g.x + g.adv)
        .fold(0.0f32, f32::max);
    let space_size = cont
        .glyphs
        .iter()
        .rev()
        .find(|g| g.ch == ' ')
        .map(|g| g.size)
        .expect("trailing space glyph");
    let want = text_end + 0.5 * space_size;
    assert!(
        (bar.x - want).abs() < 0.05,
        "continuation rule starts at {:.2}; Word advances the trailing space by half an em to {:.2}",
        bar.x,
        want
    );
}

#[test]
fn grid_snapped_endnote_separators_and_ungridded_notes_keep_natural_line_height() {
    let styles = StyleTable::default();
    let build = |grid: bool| -> Layout {
        let mut body = String::new();
        let mut body_refs = String::new();
        let mut notes_xml = String::from(
            r#"<w:endnote w:type="separator" w:id="-1"><w:p><w:pPr><w:spacing w:before="0" w:after="0" w:line="240" w:lineRule="auto"/></w:pPr><w:r><w:separator/></w:r></w:p></w:endnote>"#,
        );
        for i in 1..=60u32 {
            body_refs.push_str(&ref_run(i));
            if i % 5 == 0 {
                body.push_str(&format!(
                    r#"<w:p><w:pPr><w:spacing w:before="0" w:after="0" w:line="240" w:lineRule="auto"/></w:pPr>{body_refs}</w:p>"#
                ));
                body_refs.clear();
            }
            notes_xml.push_str(&note_xml(
                i,
                &format!(
                    "Note{i} grid snapped separator baseline probe with enough words to wrap across several lines. Note{i} grid probe repeats here for width. Note{i} tail."
                ),
                r#"<w:snapToGrid w:val="0"/><w:spacing w:before="0" w:after="0" w:line="240" w:lineRule="auto"/>"#,
            ));
        }
        let en = en_wrap(&format!(
            "{notes_xml}<w:endnote w:type=\"continuationSeparator\" w:id=\"0\"><w:p><w:pPr>{EN_SPACING}</w:pPr><w:r><w:continuationSeparator/></w:r></w:p></w:endnote>"
        ));
        let mut sect = sect_xml("decimal", 1, "", "");
        if grid {
            sect = sect.replace(
                "</w:sectPr>",
                r#"<w:docGrid w:type="lines" w:linePitch="360"/></w:sectPr>"#,
            );
        }
        let mut doc = full_doc(&body, &sect, &styles);
        attach_endnotes(&mut doc, &en, &styles);
        run(&doc)
    };
    let flat = build(false);
    let grid = build(true);
    assert_eq!(grid.pages.len(), flat.pages.len());
    assert!(grid.pages.len() >= 3, "probe must reach continuation pages");
    assert!(page_text(&grid.pages[0]).contains("Note1"));
    let bar_y = |lay: &Layout, pi: usize| -> f32 {
        lay.pages[pi]
            .rects
            .iter()
            .find(|r| (r.h - 0.72).abs() < 1e-3)
            .expect("endnote separator rule")
            .y
    };
    let first_note_y_any = |lay: &Layout, pi: usize| -> f32 {
        lay.pages[pi]
            .lines
            .iter()
            .find(|l| line_text(l).contains("Note"))
            .expect("first note line on page")
            .baseline
    };
    let flat_gap = bar_y(&flat, 0) - first_note_y_any(&flat, 0);
    for pi in 0..grid.pages.len() {
        let g_gap = bar_y(&grid, pi) - first_note_y_any(&grid, pi);
        assert!(
            (g_gap - flat_gap).abs() < 0.05,
            "page {pi}: docGrid must not change the separator-to-note baseline gap ({g_gap:.2} vs {flat_gap:.2})"
        );
    }
}

#[test]
fn sect_end_section_break_keeps_body_space_after_before_separator() {
    let styles = StyleTable::default();
    let s1 = sect_xml("lowerRoman", 1, r#"<w:pos w:val="sectEnd"/>"#, "");
    let body = format!(
        r#"<w:p><w:pPr><w:spacing w:before="0" w:after="120" w:line="240" w:lineRule="auto"/>{s1}</w:pPr><w:r><w:rPr><w:sz w:val="20"/></w:rPr><w:t>S1BODY</w:t></w:r>{}</w:p><w:p><w:pPr><w:spacing w:before="0" w:after="120" w:line="240" w:lineRule="auto"/></w:pPr><w:r><w:rPr><w:sz w:val="20"/></w:rPr><w:t>S2BODY</w:t></w:r>{}</w:p>"#,
        ref_run(1),
        ref_run(2)
    );
    let end_s = sect_xml("lowerRoman", 1, r#"<w:pos w:val="sectEnd"/>"#, "");
    let mut doc = full_doc(&body, &end_s, &styles);
    doc.endnote_pos_sect = true;
    let en = en_wrap(&format!(
        "{}{}",
        note_xml(1, "FIRSTNOTE", EN_SPACING),
        note_xml(2, "SECONDN", EN_SPACING)
    ));
    attach_endnotes(&mut doc, &en, &styles);
    let lay = run(&doc);
    assert_eq!(lay.pages.len(), 2);
    let rule_y = |pi: usize| -> f32 {
        lay.pages[pi]
            .rects
            .iter()
            .find(|r| (r.h - 0.72).abs() < 1e-3 && r.w > 100.0)
            .map(|r| r.y)
            .unwrap_or_else(|| panic!("separator rule missing on page {pi}"))
    };
    assert!((rule_y(0) - rule_y(1)).abs() < 0.05);
}

#[test]
fn endnote_widow_uses_style_chain_default_unless_explicitly_disabled() {
    let styles = parse_styles(
        r#"<w:styles xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:style w:type="paragraph" w:styleId="N" w:default="1"><w:pPr><w:widowControl w:val="0"/><w:spacing w:before="0" w:after="0" w:line="240" w:lineRule="auto"/></w:pPr></w:style><w:style w:type="paragraph" w:styleId="ET"><w:pPr><w:spacing w:before="0" w:after="0" w:line="260" w:lineRule="exact"/></w:pPr></w:style></w:styles>"#,
        &Theme::default(),
    );
    // 300 pt page with 36 pt top/bottom margins gives 228 pt of body height. A 196 pt exact body
    // line plus a 13 pt exact separator leaves 19 pt: enough for one 13 pt note line, not two.
    let small_sect = r#"<w:sectPr><w:pgSz w:w="11906" w:h="6000"/><w:pgMar w:top="720" w:right="1440" w:bottom="720" w:left="1440" w:header="720" w:footer="720" w:gutter="0"/></w:sectPr>"#;
    let body = format!(
        r#"<w:p><w:pPr><w:spacing w:before="0" w:after="0" w:line="3920" w:lineRule="exact"/></w:pPr><w:r><w:rPr><w:sz w:val="20"/></w:rPr><w:t>BODY</w:t></w:r>{}</w:p>"#,
        ref_run(4)
    );
    let sep = r#"<w:endnote w:type="separator" w:id="-1"><w:p><w:pPr><w:spacing w:before="0" w:after="0" w:line="260" w:lineRule="exact"/></w:pPr><w:r><w:separator/></w:r></w:p></w:endnote>"#;
    let filler =
        "widow control probe sentence repeated to span several lines across the note column. ";
    let build_note = |extra_ppr: &str| -> String {
        format!(
            r#"<w:endnote w:id="4"><w:p><w:pPr><w:pStyle w:val="ET"/>{extra_ppr}</w:pPr><w:r><w:rPr><w:sz w:val="20"/></w:rPr><w:endnoteRef/></w:r><w:r><w:rPr><w:sz w:val="20"/></w:rPr><w:t xml:space="preserve"> FIRSTTOK {filler}{filler}</w:t></w:r></w:p></w:endnote>"#
        )
    };

    let mut doc = full_doc(&body, small_sect, &styles);
    attach_endnotes(
        &mut doc,
        &en_wrap(&(sep.to_string() + &build_note(""))),
        &styles,
    );
    let lay = run(&doc);
    assert!(page_text(&lay.pages[0]).contains("BODY"));
    assert!(
        !page_text(&lay.pages[0]).contains("FIRSTTOK"),
        "unbased endnote style defaults to widow control and moves lone line to next page"
    );
    assert!(page_text(&lay.pages[1]).contains("FIRSTTOK"));

    attach_endnotes(
        &mut doc,
        &en_wrap(&(sep.to_string() + &build_note(r#"<w:widowControl w:val="0"/>"#))),
        &styles,
    );
    let lay2 = run(&doc);
    assert!(
        page_text(&lay2.pages[0]).contains("FIRSTTOK"),
        "explicit widowControl=0 on note paragraph allows one line at page bottom"
    );
}

#[test]
fn endnote_marks_follow_style_cascade_instead_of_forcing_superscript() {
    let styles = er_style_xml();
    let sp = r#"<w:spacing w:before="0" w:after="0"/>"#;
    // ids 5, 6, 7 appear in this order with lowerLetter format -> marks "a", "b", "c".
    let body = format!(
        r#"<w:p><w:pPr>{sp}</w:pPr><w:r><w:rPr><w:sz w:val="22"/></w:rPr><w:t>MARKONE</w:t></w:r><w:r><w:rPr><w:sz w:val="22"/></w:rPr><w:endnoteReference w:id="5"/></w:r></w:p><w:p><w:pPr>{sp}</w:pPr><w:r><w:rPr><w:sz w:val="22"/></w:rPr><w:t>MARKTWO</w:t></w:r><w:r><w:rPr><w:rStyle w:val="ER"/><w:sz w:val="22"/></w:rPr><w:endnoteReference w:id="6"/></w:r></w:p><w:p><w:pPr>{sp}</w:pPr><w:r><w:rPr><w:sz w:val="22"/></w:rPr><w:t>MARKTHREE</w:t></w:r><w:r><w:rPr><w:rStyle w:val="ER"/><w:sz w:val="22"/><w:vertAlign w:val="baseline"/></w:rPr><w:endnoteReference w:id="7"/></w:r></w:p>"#
    );
    let mut doc = endnote_doc(&body, "lowerLetter", 1, &styles);

    // Model-level cascade checks on body endnoteReference runs.
    let mut found_body = Vec::new();
    for b in &doc.blocks {
        if let Block::Para(pb) = b {
            for r in &pb.runs {
                if matches!(r.text.as_str(), "a" | "b" | "c") {
                    found_body.push((r.text.clone(), r.format.vert));
                }
            }
        }
    }
    assert!(
        found_body.contains(&("a".to_string(), None)),
        "no rStyle keeps vert unset: {found_body:?}"
    );
    assert!(
        found_body.contains(&("b".to_string(), Some(Vert::Superscript))),
        "rStyle EndnoteReference supplies superscript: {found_body:?}"
    );
    assert!(
        found_body.contains(&("c".to_string(), Some(Vert::Baseline))),
        "direct baseline overrides rStyle superscript: {found_body:?}"
    );

    let note_p = |id: u32, mark_rpr: &str, label: &str| -> String {
        format!(
            r#"<w:endnote w:id="{id}"><w:p><w:pPr>{sp}</w:pPr><w:r><w:rPr>{mark_rpr}</w:rPr><w:endnoteRef/></w:r><w:r><w:rPr><w:sz w:val="22"/></w:rPr><w:t xml:space="preserve"> {label}</w:t></w:r></w:p></w:endnote>"#
        )
    };
    let en_xml = en_wrap(&format!(
        "{}{}{}{}",
        note_p(5, r#"<w:sz w:val="22"/>"#, "NOTEFIVE"),
        note_p(6, r#"<w:rStyle w:val="ER"/><w:sz w:val="22"/>"#, "NOTETWO"),
        note_p(
            7,
            r#"<w:rStyle w:val="ER"/><w:sz w:val="22"/><w:vertAlign w:val="baseline"/>"#,
            "NOTETHREE",
        ),
        r#"<w:endnote w:id="8"><w:p><w:r><w:t>UNREFERENCED</w:t></w:r></w:p></w:endnote>"#
    ));
    attach_endnotes(&mut doc, &en_xml, &styles);

    let lay = run(&doc);
    fn find_l<'a>(lay: &'a Layout, needle: &str) -> &'a ream_core::layout::Line {
        lay.pages
            .iter()
            .flat_map(|p| p.lines.iter())
            .find(|l| line_text(l).contains(needle))
            .unwrap_or_else(|| panic!("line {needle} not found"))
    }
    fn find_g<'a>(lay: &'a Layout, needle: &str, ch: char) -> &'a ream_core::layout::Glyph {
        let l = find_l(lay, needle);
        l.glyphs
            .iter()
            .find(|g| g.ch == ch)
            .unwrap_or_else(|| panic!("glyph {ch} on line {needle} ({}) not found", line_text(l)))
    }

    // Body marks render on their plain line at 11 pt unless superscript comes from style.
    let a_body = find_g(&lay, "MARKONE", 'a');
    assert!((a_body.size - 11.0).abs() < 0.05 && a_body.rise.abs() < 0.05);
    let b_body = find_g(&lay, "MARKTWO", 'b');
    assert!(b_body.size < 11.0 && b_body.rise > 1.0);
    let c_body = find_g(&lay, "MARKTHREE", 'c');
    assert!((c_body.size - 11.0).abs() < 0.05 && c_body.rise.abs() < 0.05);

    // Inside endnote text, endnoteRef without rStyle shares the note text baseline and size
    // (regression: previously hardcoded superscript split mark and note onto separate lines).
    let l_n5 = find_l(&lay, "NOTEFIVE");
    assert!(
        line_text(l_n5).contains('a'),
        "mark a shares note line: {}",
        line_text(l_n5)
    );
    let a_note = find_g(&lay, "NOTEFIVE", 'a');
    assert!(
        (a_note.size - 11.0).abs() < 0.05 && a_note.rise.abs() < 0.05,
        "plain endnoteRef size {} rise {}",
        a_note.size,
        a_note.rise
    );
    let b_note = find_g(&lay, "NOTETWO", 'b');
    assert!(b_note.size < 11.0 && b_note.rise > 1.0);
    let c_note = find_g(&lay, "NOTETHREE", 'c');
    assert!((c_note.size - 11.0).abs() < 0.05 && c_note.rise.abs() < 0.05);
}

#[test]
fn synthesized_endnote_separator_uses_default_size_seed() {
    let marks: HashMap<u32, String> = [(1u32, "i".to_string())].into_iter().collect();
    let en_xml = r#"<w:endnotes xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:endnote w:id="1"><w:p><w:r><w:t>NOTEONE</w:t></w:r></w:p></w:endnote></w:endnotes>"#;

    // Normal is 14 pt (sz=28) while rPrDefault seeds 10 pt (sz=20): synthesized separator mark takes 20 half-points.
    let sx1 = r#"<w:styles xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:docDefaults><w:rPrDefault><w:rPr><w:sz w:val="20"/></w:rPr></w:rPrDefault></w:docDefaults><w:style w:type="paragraph" w:styleId="Normal" w:default="1"><w:rPr><w:sz w:val="28"/></w:rPr></w:style></w:styles>"#;
    let st1 = parse_styles(sx1, &Theme::default());
    let (sep1, _, _) = parse_endnotes(
        en_xml,
        &st1,
        &Theme::default(),
        &HashMap::new(),
        &HashMap::new(),
        &marks,
    );
    match &sep1[0] {
        Block::Para(p) => assert_eq!(p.mark.size_hp, Some(20)),
        _ => panic!("expected paragraph in synthesized separator"),
    }

    // Without rPrDefault, default size seed is 22 half-points (11 pt) rather than Normal's 14 pt.
    let sx2 = r#"<w:styles xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:style w:type="paragraph" w:styleId="Normal" w:default="1"><w:rPr><w:sz w:val="28"/></w:rPr></w:style></w:styles>"#;
    let st2 = parse_styles(sx2, &Theme::default());
    let (sep2, _, _) = parse_endnotes(
        en_xml,
        &st2,
        &Theme::default(),
        &HashMap::new(),
        &HashMap::new(),
        &marks,
    );
    match &sep2[0] {
        Block::Para(p) => assert_eq!(p.mark.size_hp, Some(22)),
        _ => panic!("expected paragraph in synthesized separator"),
    }
}

#[test]
fn continuation_before_depends_on_compat_mode() {
    let styles = er_style_xml();
    let mut body = String::new();
    let mut body_refs = String::new();
    let mut notes_xml = String::new();
    for i in 1..=40u32 {
        body_refs.push_str(&ref_run(i));
        if i % 5 == 0 {
            body.push_str(&format!(
                r#"<w:p><w:pPr><w:spacing w:before="0" w:after="0" w:line="240" w:lineRule="auto"/></w:pPr>{body_refs}</w:p>"#
            ));
            body_refs.clear();
        }
        notes_xml.push_str(&note_xml(
            i,
            &format!(
                "Note{i} continuation compat-mode probe sentence with enough words to wrap across several lines. Note{i} final wrap segment."
            ),
            EN_SPACING,
        ));
    }
    let en = en_wrap(&format!(
        "{notes_xml}<w:endnote w:type=\"continuationSeparator\" w:id=\"0\"><w:p><w:pPr><w:spacing w:before=\"120\" w:after=\"120\" w:line=\"240\" w:lineRule=\"auto\"/></w:pPr><w:r><w:rPr><w:sz w:val=\"20\"/></w:rPr><w:t xml:space=\"preserve\">CONT-MARK </w:t></w:r><w:r><w:continuationSeparator/></w:r></w:p></w:endnote>"
    ));
    let mut doc = endnote_doc(&body, "decimal", 1, &styles);
    attach_endnotes(&mut doc, &en, &styles);
    doc.endnote_cont_has_mark = true;

    let cont_depths = |lay: &ream_core::layout::Layout| -> Vec<(usize, f32)> {
        lay.pages
            .iter()
            .enumerate()
            .filter_map(|(idx, page)| {
                let l = page
                    .lines
                    .iter()
                    .find(|l| line_text(l).contains("CONT-MARK"))?;
                let top_y = page.setup.height - page.setup.margin_top;
                Some((idx, top_y - l.baseline))
            })
            .collect()
    };

    doc.compat_mode = 15;
    let depths15 = cont_depths(&run(&doc));
    doc.compat_mode = 12;
    let depths12 = cont_depths(&run(&doc));
    assert!(!depths15.is_empty(), "continuation pages must exist");
    let d12 = depths12
        .iter()
        .find(|(i, _)| *i == depths15[0].0)
        .map(|x| x.1);
    let d15 = depths15[0].1;
    let d12 = d12.expect("first continuation page matches across modes");
    assert!(
        ((d12 - d15) - 6.0).abs() < 0.05,
        "before=120 (6pt) must be kept for mode<15 and suppressed for mode>=15: depth12={d12} depth15={d15}"
    );
}

#[test]
fn endnote_fast_path_preserves_empty_sections_and_prefixed_references() {
    let styles = StyleTable::default();
    let section = sect_xml("upperRoman", 7, "", "nextPage");
    let plain = format!("<w:p><w:pPr>{section}</w:pPr><w:r><w:t>alpha</w:t></w:r></w:p><w:p><w:r><w:t>beta</w:t></w:r></w:p>");
    let d = full_doc(&plain, &section, &styles);
    let lookalike = full_doc(
        &plain.replace("alpha", "endnoteReference"),
        &section,
        &styles,
    );
    assert_eq!(d.sections.len(), 2);
    assert_eq!(d.endnote_sec_ids, vec![Vec::<u32>::new(); 2]);
    assert!(d.endnote_order.is_empty() && d.endnote_marks.is_empty());
    assert_eq!(d.endnote_sec_ids, lookalike.endnote_sec_ids);
    assert_eq!(d.endnote_order, lookalike.endnote_order);
    assert_eq!(d.endnote_marks, lookalike.endnote_marks);

    let actual = r#"<w:p xmlns:x="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:r><x:endnoteReference x:id="9"/></w:r></w:p>"#;
    let d = full_doc(actual, &section, &styles);
    assert_eq!(d.endnote_order, vec![9]);
    assert_eq!(d.endnote_sec_ids, vec![vec![9]]);
    assert_eq!(d.endnote_marks.get(&9).map(String::as_str), Some("VII"));
}
