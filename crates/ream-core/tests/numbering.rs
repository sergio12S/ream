mod common;

use std::collections::HashMap;

use ream_core::doc::parse_document_full;
use ream_core::numbering::{parse_numbering, Numbering};
use ream_core::styles::{parse_styles, StyleTable};
use ream_core::theme::Theme;

const W_NS: &str = "http://schemas.openxmlformats.org/wordprocessingml/2006/main";

fn body(inner: &str) -> String {
    format!(
        r#"<?xml version="1.0"?><w:document xmlns:w="{W_NS}"><w:body>{inner}</w:body></w:document>"#
    )
}

fn numbering(xml_body: &str) -> Numbering {
    let xml =
        format!(r#"<?xml version="1.0"?><w:numbering xmlns:w="{W_NS}">{xml_body}</w:numbering>"#);
    parse_numbering(&xml, &Theme::default())
}

fn parse_with(doc_inner: &str, styles_xml: Option<&str>, num: Numbering) -> ream_core::model::Doc {
    let styles = match styles_xml {
        Some(s) => {
            let full = format!(r#"<?xml version="1.0"?><w:styles xmlns:w="{W_NS}">{s}</w:styles>"#);
            parse_styles(&full, &Theme::default())
        }
        None => StyleTable::default(),
    };
    parse_document_full(
        &body(doc_inner),
        &styles,
        &Theme::default(),
        &HashMap::new(),
        &HashMap::new(),
        Some(num),
    )
}

fn para_texts(doc: &ream_core::model::Doc) -> Vec<String> {
    doc.paragraphs().map(|p| p.text()).collect()
}

#[test]
fn decimal_counters_skip_unnumbered_paragraphs() {
    let num = numbering(
        r#"<w:abstractNum w:abstractNumId="0"><w:lvl w:ilvl="0"><w:start w:val="1"/><w:numFmt w:val="decimal"/><w:lvlText w:val="%1."/></w:lvl></w:abstractNum><w:num w:numId="1"><w:abstractNumId w:val="0"/></w:num>"#,
    );
    let doc = parse_with(
        r#"<w:p><w:pPr><w:numPr><w:numId w:val="1"/></w:numPr></w:pPr><w:r><w:t>one</w:t></w:r></w:p>
           <w:p><w:r><w:t>plain</w:t></w:r></w:p>
           <w:p><w:pPr><w:numPr><w:ilvl w:val="0"/><w:numId w:val="1"/></w:numPr></w:pPr><w:r><w:t>two</w:t></w:r></w:p>"#,
        None,
        num,
    );
    assert_eq!(para_texts(&doc), vec!["1.\tone", "plain", "2.\ttwo"]);
}

#[test]
fn multilevel_missing_ancestors_use_start_and_deeper_levels_reset() {
    let num = numbering(
        r#"<w:abstractNum w:abstractNumId="0">
             <w:lvl w:ilvl="0"><w:start w:val="1"/><w:numFmt w:val="decimal"/><w:lvlText w:val="%1"/></w:lvl>
             <w:lvl w:ilvl="1"><w:start w:val="1"/><w:numFmt w:val="decimal"/><w:lvlText w:val="%1.%2"/></w:lvl>
             <w:lvl w:ilvl="2"><w:start w:val="1"/><w:numFmt w:val="decimal"/><w:lvlText w:val="%1.%2.%3"/></w:lvl>
           </w:abstractNum><w:num w:numId="1"><w:abstractNumId w:val="0"/></w:num>"#,
    );
    let item = |ilvl: u8, t: &str| {
        format!(
            r#"<w:p><w:pPr><w:numPr><w:ilvl w:val="{ilvl}"/><w:numId w:val="1"/></w:numPr></w:pPr><w:r><w:t>{t}</w:t></w:r></w:p>"#
        )
    };
    let inner = format!(
        "{}{}{}{}{}",
        item(2, "a"),
        item(2, "b"),
        item(0, "c"),
        item(1, "d"),
        item(2, "e")
    );
    let doc = parse_with(&inner, None, num);
    assert_eq!(
        para_texts(&doc),
        vec!["1.1.1\ta", "1.1.2\tb", "1\tc", "1.1\td", "1.1.1\te"]
    );
}

#[test]
fn num_id_zero_cancels_style_numbering() {
    let num = numbering(
        r#"<w:abstractNum w:abstractNumId="0"><w:lvl w:ilvl="0"><w:numFmt w:val="decimal"/><w:lvlText w:val="%1."/></w:lvl></w:abstractNum><w:num w:numId="7"><w:abstractNumId w:val="0"/></w:num>"#,
    );
    let styles = r#"<w:style w:type="paragraph" w:styleId="Listish"><w:pPr><w:numPr><w:numId w:val="7"/></w:numPr></w:pPr></w:style>"#;
    let doc = parse_with(
        r#"<w:p><w:pPr><w:pStyle w:val="Listish"/></w:pPr><w:r><w:t>a</w:t></w:r></w:p>
           <w:p><w:pPr><w:pStyle w:val="Listish"/><w:numPr><w:numId w:val="0"/></w:numPr></w:pPr><w:r><w:t>b</w:t></w:r></w:p>"#,
        Some(styles),
        num,
    );
    assert_eq!(para_texts(&doc), vec!["1.\ta", "b"]);
}

#[test]
fn style_ilvl_and_lvl_pstyle_fallback() {
    let num = numbering(
        r#"<w:abstractNum w:abstractNumId="0">
             <w:lvl w:ilvl="0"><w:pStyle w:val="H1"/><w:lvlText w:val="%1."/></w:lvl>
             <w:lvl w:ilvl="1"><w:pStyle w:val="H2"/><w:lvlText w:val="%1.%2"/></w:lvl>
           </w:abstractNum><w:num w:numId="3"><w:abstractNumId w:val="0"/></w:num>"#,
    );
    // H2 declares numId without ilvl, so ilvl comes from the matching lvl/pStyle.
    let styles = r#"<w:style w:type="paragraph" w:styleId="H2"><w:pPr><w:numPr><w:numId w:val="3"/></w:numPr></w:pPr></w:style>"#;
    let doc = parse_with(
        r#"<w:p><w:pPr><w:pStyle w:val="H2"/></w:pPr><w:r><w:t>x</w:t></w:r></w:p>
           <w:p><w:pPr><w:pStyle w:val="H1"/></w:pPr><w:r><w:t>y</w:t></w:r></w:p>"#,
        Some(styles),
        num,
    );
    // H1 has no numPr in styles, so the second paragraph uses the lvl/pStyle index.
    assert_eq!(para_texts(&doc), vec!["1.1\tx", "1.\ty"]);
}

#[test]
fn overrides_start_and_level_text() {
    let num = numbering(
        r#"<w:abstractNum w:abstractNumId="0">
             <w:lvl w:ilvl="0"><w:start w:val="1"/><w:numFmt w:val="decimal"/><w:lvlText w:val="%1."/></w:lvl>
           </w:abstractNum>
           <w:num w:numId="1"><w:abstractNumId w:val="0"/>
             <w:lvlOverride w:ilvl="0"><w:startOverride w:val="5"/></w:lvlOverride>
           </w:num>
           <w:num w:numId="2"><w:abstractNumId w:val="0"/>
             <w:lvlOverride w:ilvl="0"><w:lvl w:ilvl="0"><w:start w:val="3"/><w:numFmt w:val="lowerRoman"/><w:lvlText w:val="[%1]"/></w:lvl></w:lvlOverride>
           </w:num>"#,
    );
    let doc = parse_with(
        r#"<w:p><w:pPr><w:numPr><w:numId w:val="1"/></w:numPr></w:pPr><w:r><w:t>a</w:t></w:r></w:p>
           <w:p><w:pPr><w:numPr><w:numId w:val="1"/></w:numPr></w:pPr><w:r><w:t>b</w:t></w:r></w:p>
           <w:p><w:pPr><w:numPr><w:numId w:val="2"/></w:numPr></w:pPr><w:r><w:t>c</w:t></w:r></w:p>"#,
        None,
        num,
    );
    assert_eq!(para_texts(&doc), vec!["5.\ta", "6.\tb", "[iii]\tc"]);
}

#[test]
fn num_formats_letters_roman_zero_and_suff() {
    let num = numbering(
        r#"<w:abstractNum w:abstractNumId="0">
             <w:lvl w:ilvl="0"><w:start w:val="4"/><w:numFmt w:val="lowerRoman"/><w:lvlText w:val="%1)"/></w:lvl>
             <w:lvl w:ilvl="1"><w:start w:val="1"/><w:numFmt w:val="upperLetter"/><w:lvlText w:val="%2."/><w:suff w:val="space"/></w:lvl>
           </w:abstractNum>
           <w:abstractNum w:abstractNumId="1">
             <w:lvl w:ilvl="0"><w:start w:val="8"/><w:numFmt w:val="decimalZero"/><w:lvlText w:val="%1"/><w:suff w:val="nothing"/></w:lvl>
           </w:abstractNum>
           <w:num w:numId="1"><w:abstractNumId w:val="0"/></w:num>
           <w:num w:numId="2"><w:abstractNumId w:val="1"/></w:num>"#,
    );
    let item = |num_id: u32, ilvl: u8, t: &str| {
        format!(
            r#"<w:p><w:pPr><w:numPr><w:ilvl w:val="{ilvl}"/><w:numId w:val="{num_id}"/></w:numPr></w:pPr><w:r><w:t>{t}</w:t></w:r></w:p>"#
        )
    };
    let inner = format!(
        "{}{}{}{}{}",
        item(1, 0, "a"),
        item(1, 0, "b"),
        item(1, 1, "c"),
        item(2, 0, "d"),
        item(2, 0, "e")
    );
    let doc = parse_with(&inner, None, num);
    assert_eq!(
        para_texts(&doc),
        vec!["iv)\ta", "v)\tb", "A. c", "08d", "09e"]
    );
}

#[test]
fn bullet_private_use_codes_map_to_unicode_symbols() {
    let num = numbering(&format!(
        r#"<w:abstractNum w:abstractNumId="0">
             <w:lvl w:ilvl="0"><w:numFmt w:val="bullet"/><w:lvlText w:val="{}"/><w:rPr><w:rFonts w:ascii="Symbol"/></w:rPr></w:lvl>
             <w:lvl w:ilvl="1"><w:numFmt w:val="bullet"/><w:lvlText w:val="{}"/><w:rPr><w:rFonts w:ascii="Wingdings"/></w:rPr></w:lvl>
           </w:abstractNum><w:num w:numId="1"><w:abstractNumId w:val="0"/></w:num>"#,
        '\u{f0b7}', '\u{f0a7}'
    ));
    let doc = parse_with(
        r#"<w:p><w:pPr><w:numPr><w:numId w:val="1"/></w:numPr></w:pPr><w:r><w:t>a</w:t></w:r></w:p>
           <w:p><w:pPr><w:numPr><w:ilvl w:val="1"/><w:numId w:val="1"/></w:numPr></w:pPr><w:r><w:t>b</w:t></w:r></w:p>"#,
        None,
        num,
    );
    assert_eq!(para_texts(&doc), vec!["\u{2022}\ta", "\u{25aa}\tb"]);
}

#[test]
fn level_indents_and_hanging_mapping() {
    let num = numbering(
        r#"<w:abstractNum w:abstractNumId="0">
             <w:lvl w:ilvl="0"><w:lvlText w:val="%1."/><w:pPr><w:ind w:left="720" w:hanging="360"/></w:pPr></w:lvl>
           </w:abstractNum><w:num w:numId="1"><w:abstractNumId w:val="0"/></w:num>"#,
    );
    let doc = parse_with(
        r#"<w:p><w:pPr><w:numPr><w:numId w:val="1"/></w:numPr></w:pPr><w:r><w:t>a</w:t></w:r></w:p>
           <w:p><w:pPr><w:numPr><w:numId w:val="1"/></w:numPr><w:ind w:left="1440"/></w:pPr><w:r><w:t>b</w:t></w:r></w:p>"#,
        None,
        num,
    );
    let paras: Vec<_> = doc.paragraphs().collect();
    assert!((paras[0].left_indent - 36.0).abs() < 0.01);
    assert!((paras[0].first_indent + 18.0).abs() < 0.01);
    assert!(paras[0].tabs.iter().any(|t| (t.pos - 36.0).abs() < 0.01));
    // Explicit paragraph w:ind left wins over level left; hanging still applies.
    assert!((paras[1].left_indent - 72.0).abs() < 0.01);
    assert!((paras[1].first_indent + 18.0).abs() < 0.01);
}

#[test]
fn plain_paragraph_hanging_indent_parsed() {
    let doc = parse_with(
        r#"<w:p><w:pPr><w:ind w:left="720" w:hanging="240"/></w:pPr><w:r><w:t>h</w:t></w:r></w:p>"#,
        None,
        numbering(""),
    );
    let p = doc.paragraphs().next().unwrap();
    assert!((p.left_indent - 36.0).abs() < 0.01);
    assert!((p.first_indent + 12.0).abs() < 0.01);
}

#[test]
fn table_cells_number_in_row_major_order() {
    let num = numbering(
        r#"<w:abstractNum w:abstractNumId="0"><w:lvl w:ilvl="0"><w:lvlText w:val="%1."/></w:lvl></w:abstractNum><w:num w:numId="1"><w:abstractNumId w:val="0"/></w:num>"#,
    );
    let doc = parse_with(
        r#"<w:p><w:pPr><w:numPr><w:numId w:val="1"/></w:numPr></w:pPr><w:r><w:t>p0</w:t></w:r></w:p>
           <w:tbl><w:tr><w:tc><w:p><w:pPr><w:numPr><w:numId w:val="1"/></w:numPr></w:pPr><w:r><w:t>c00</w:t></w:r></w:p></w:tc><w:tc><w:p><w:pPr><w:numPr><w:numId w:val="1"/></w:numPr></w:pPr><w:r><w:t>c01</w:t></w:r></w:p></w:tc></w:tr></w:tbl>
           <w:p><w:pPr><w:numPr><w:numId w:val="1"/></w:numPr></w:pPr><w:r><w:t>p1</w:t></w:r></w:p>"#,
        None,
        num,
    );
    assert_eq!(para_texts(&doc), vec!["1.\tp0", "4.\tp1"]);
    let t = doc.tables().next().unwrap();
    assert_eq!(t.row_items[0].cells[0].paras[0].text(), "2.\tc00");
    assert_eq!(t.row_items[0].cells[1].paras[0].text(), "3.\tc01");
}

#[test]
fn layout_places_label_at_margin_and_text_at_list_indent() {
    let Some(font) = common::font_path() else {
        return;
    };
    let set = ream_core::font::FontSet::new(&font).expect("font set");
    let num = numbering(
        r#"<w:abstractNum w:abstractNumId="0">
             <w:lvl w:ilvl="0"><w:numFmt w:val="decimal"/><w:lvlText w:val="%1."/><w:pPr><w:ind w:left="720" w:hanging="720"/></w:pPr></w:lvl>
           </w:abstractNum><w:num w:numId="1"><w:abstractNumId w:val="0"/></w:num>"#,
    );
    let doc = parse_with(
        r#"<w:p><w:pPr><w:numPr><w:numId w:val="1"/></w:numPr></w:pPr><w:r><w:rPr><w:sz w:val="24"/></w:rPr><w:t>Item</w:t></w:r></w:p>"#,
        None,
        num,
    );
    let (lay, _) = ream_core::layout::layout(&doc, &set, &HashMap::new(), 12.0, &HashMap::new());
    let line = &lay.pages[0].lines[0];
    let chars: String = line.glyphs.iter().map(|g| g.ch).collect();
    assert_eq!(chars, "1.Item");
    assert!(
        line.glyphs[0].x.abs() < 0.5,
        "label x = {}",
        line.glyphs[0].x
    );
    let body_x = line.glyphs[2].x;
    assert!((body_x - 36.0).abs() < 1.0, "body x = {body_x}");
}

#[test]
fn legacy_symbol_labels_keep_exact_code_and_independent_semantic_text() {
    let num = numbering(&format!(
        r#"<w:abstractNum w:abstractNumId="0"><w:lvl w:ilvl="0"><w:numFmt w:val="bullet"/><w:lvlText w:val="{}{}"/><w:rPr><w:rFonts w:ascii="Wingdings"/></w:rPr></w:lvl></w:abstractNum><w:num w:numId="1"><w:abstractNumId w:val="0"/></w:num>"#,
        '\u{f0a7}', '\u{f0a8}'
    ));
    let d = parse_with(
        r#"<w:p><w:pPr><w:numPr><w:numId w:val="1"/></w:numPr></w:pPr><w:r><w:t>Item</w:t></w:r></w:p>"#,
        None,
        num,
    );
    let p = d.paragraphs().next().unwrap();
    assert_eq!(p.text(), "\u{25aa}\u{f0a8}\tItem");
    assert_eq!(p.runs[0].format.font_ascii.as_deref(), Some("Wingdings"));
    assert_eq!(
        p.runs[0].format.legacy_symbol,
        Some(('\u{25aa}', '\u{f0a7}'))
    );
    assert_eq!(
        p.runs[1].format.legacy_symbol,
        Some(('\u{f0a8}', '\u{f0a8}'))
    );
    assert!(p.runs[2].format.legacy_symbol.is_none());
}

#[test]
fn native_symbol_cmap_draws_original_bullet_with_unicode_text() {
    let symbol = std::path::Path::new(r"C:\Windows\Fonts\symbol.ttf");
    let cambria = std::path::Path::new(r"C:\Windows\Fonts\cambria.ttc");
    if !symbol.is_file() || !cambria.is_file() {
        return;
    }
    let Some(base) = common::font_path() else {
        return;
    };
    let mut set = ream_core::font::FontSet::new(&base).unwrap();
    let names = vec!["Symbol".to_string(), "Cambria".to_string()];
    set.prefetch(&names);
    let map: HashMap<String, usize> = names.iter().map(|n| (n.clone(), set.resolve(n))).collect();
    let slot = map["Symbol"];
    let face = set.face(slot).unwrap();
    let native = face
        .tables()
        .cmap
        .unwrap()
        .subtables
        .into_iter()
        .find_map(|t| {
            if t.platform_id == ttf_parser::PlatformId::Windows && t.encoding_id == 0 {
                t.glyph_index(0xf0b7)
            } else {
                None
            }
        })
        .unwrap();
    let num = numbering(&format!(
        r#"<w:abstractNum w:abstractNumId="0"><w:lvl w:ilvl="0"><w:numFmt w:val="bullet"/><w:lvlText w:val="{}"/><w:rPr><w:rFonts w:ascii="Symbol"/><w:sz w:val="22"/></w:rPr><w:pPr><w:ind w:left="360" w:hanging="360"/></w:pPr></w:lvl></w:abstractNum><w:num w:numId="1"><w:abstractNumId w:val="0"/></w:num>"#,
        '\u{f0b7}'
    ));
    let para = r#"<w:p><w:pPr><w:numPr><w:numId w:val="1"/></w:numPr><w:spacing w:before="0" w:after="0" w:line="276" w:lineRule="auto"/></w:pPr><w:r><w:rPr><w:rFonts w:ascii="Cambria"/><w:sz w:val="22"/></w:rPr><w:t>Item</w:t></w:r></w:p>"#;
    let d = parse_with(&para.repeat(2), None, num);
    let (lay, _) = ream_core::layout::layout(&d, &set, &map, 11.0, &HashMap::new());
    let lines = &lay.pages[0].lines;
    assert_eq!(lines[0].glyphs[0].ch, '\u{2022}');
    assert_eq!(lines[0].glyphs[0].gid, native.0);
    assert_eq!(lines[0].glyphs[0].slot as usize, slot);
    let pitch = (lines[0].baseline - lines[1].baseline).abs();
    assert!((pitch - 15.45).abs() < 0.2, "{pitch}");
}

#[test]
fn unmapped_private_symbol_does_not_fabricate_a_glyph_in_another_font() {
    let Some(base) = common::font_path() else {
        return;
    };
    let set = ream_core::font::FontSet::new(&base).unwrap();
    let num = numbering(&format!(
        r#"<w:abstractNum w:abstractNumId="0"><w:lvl w:ilvl="0"><w:numFmt w:val="bullet"/><w:lvlText w:val="{}"/><w:rPr><w:rFonts w:ascii="Symbol"/></w:rPr></w:lvl></w:abstractNum><w:num w:numId="1"><w:abstractNumId w:val="0"/></w:num>"#,
        '\u{f094}'
    ));
    let d = parse_with(
        r#"<w:p><w:pPr><w:numPr><w:numId w:val="1"/></w:numPr></w:pPr><w:r><w:t>Item</w:t></w:r></w:p>"#,
        None,
        num,
    );
    assert_eq!(
        d.paragraphs().next().unwrap().runs[0].format.legacy_symbol,
        Some(('\u{f094}', '\u{f094}'))
    );
    let (lay, _) = ream_core::layout::layout(&d, &set, &HashMap::new(), 11.0, &HashMap::new());
    let actual: String = lay.pages[0]
        .lines
        .iter()
        .flat_map(|l| l.glyphs.iter().map(|g| g.ch))
        .collect();
    assert_eq!(actual, "Item");
}
