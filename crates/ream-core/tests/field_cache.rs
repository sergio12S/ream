//! Source/parsed-text field regression: preserves authored cached text and never
//! claims a missing dynamic result or unsupported positional tab is complete.
use std::io::Write;
use std::sync::atomic::{AtomicUsize, Ordering};

const NS: &str = "xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\"";
static NEXT: AtomicUsize = AtomicUsize::new(0);

fn parsed(body: &str) -> ream_core::Parsed {
    let id = NEXT.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("ream-field-cache-{}-{id}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("temp dir");
    let path = dir.join("field.docx");
    let doc = format!(
        r#"<w:document {NS}><w:body>{body}<w:sectPr><w:pgSz w:w="12240" w:h="15840"/></w:sectPr></w:body></w:document>"#
    );
    let mut z = zip::ZipWriter::new(std::fs::File::create(&path).unwrap());
    for (name, xml) in [
        (
            "[Content_Types].xml",
            r#"<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/></Types>"#,
        ),
        (
            "_rels/.rels",
            r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="word/document.xml"/></Relationships>"#,
        ),
        ("word/document.xml", doc.as_str()),
    ] {
        z.start_file(name, zip::write::SimpleFileOptions::default())
            .unwrap();
        z.write_all(xml.as_bytes()).unwrap();
    }
    z.finish().unwrap();
    let p = ream_core::parse_file(&path).expect("fixture parse");
    std::fs::remove_file(&path).unwrap();
    std::fs::remove_dir(&dir).unwrap();
    p
}

fn t(s: &str) -> String {
    format!("<w:r><w:t>{s}</w:t></w:r>")
}
fn fc(s: &str) -> String {
    format!("<w:r><w:fldChar w:fldCharType=\"{s}\"/></w:r>")
}
fn ins(s: &str) -> String {
    format!("<w:r><w:instrText xml:space=\"preserve\">{s}</w:instrText></w:r>")
}
fn simple(i: &str, result: &str) -> String {
    format!("<w:fldSimple w:instr=\"{i}\">{}</w:fldSimple>", t(result))
}
fn complex(i: &str, result: &str) -> String {
    [fc("begin"), ins(i), fc("separate"), t(result), fc("end")].concat()
}
fn p(s: &str) -> String {
    format!("<w:p>{s}</w:p>")
}
fn text(d: &ream_core::Parsed) -> String {
    d.doc
        .paragraphs()
        .flat_map(|p| &p.runs)
        .map(|r| r.text.as_str())
        .collect()
}

#[test]
fn command_is_first_token_not_argument_substring() {
    let body = p(&[
        t("LEFT"),
        simple("DOCPROPERTY PageTitle", "PROPERTYMARK"),
        t("RIGHT"),
    ]
    .concat());
    let d = parsed(&body);
    assert_eq!(text(&d), "LEFTPROPERTYMARKRIGHT");
    assert_eq!(d.unsupported_objects, 0, "ordinary cached result survives");
}

#[test]
fn body_page_and_split_instructions_keep_cache_and_identity() {
    let body = p(&[
        t("LEFT"),
        simple("PAGE", "999"),
        t("MID"),
        fc("begin"),
        ins("PA"),
        ins("GE"),
        fc("separate"),
        t("998"),
        fc("end"),
        t("RIGHT"),
    ]
    .concat());
    let d = parsed(&body);
    assert_eq!(text(&d), "LEFT999MID998RIGHT");
    assert_eq!(d.unsupported_objects, 0);
    let fields: Vec<_> = d
        .doc
        .paragraphs()
        .flat_map(|p| &p.runs)
        .filter_map(|r| r.body_page_field)
        .collect();
    assert_eq!(fields.len(), 2);
    assert_ne!(fields[0].id, fields[1].id);
}

#[test]
fn missing_target_and_instruction_keep_cache_with_partial() {
    let body = p(&[
        t("LEFT"),
        complex("REF PageBookmark", "REFERENCE"),
        simple("PAGEREF Missing", "997"),
        format!("<w:fldSimple>{}</w:fldSimple>", t("CACHE")),
        t("RIGHT"),
    ]
    .concat());
    let d = parsed(&body);
    assert_eq!(text(&d), "LEFTREFERENCE997CACHERIGHT");
    assert!(d.unsupported_objects >= 3);
}

#[test]
fn valid_pageref_resolves_structural_bookmark() {
    let body = p(&[
        simple("PAGEREF target", "997"),
        r#"<w:bookmarkStart w:id="1" w:name="target"/>"#.into(),
        t("TARGET"),
        r#"<w:bookmarkEnd w:id="1"/>"#.into(),
    ]
    .concat());
    let d = parsed(&body);
    assert_eq!(text(&d), "\u{2}TARGET");
    assert_eq!(
        d.doc
            .paragraphs()
            .flat_map(|p| &p.runs)
            .find_map(|r| r.page_ref.as_deref()),
        Some("target")
    );
    assert_eq!(d.unsupported_objects, 0);
}

#[test]
fn nested_instruction_operand_never_leaks_into_outer_output() {
    let body = p(&[
        t("LEFT"),
        fc("begin"),
        ins(" IF "),
        complex("PAGE", "999"),
        ins(" = 1 &quot;OUTERRESULT&quot; &quot;NO&quot; "),
        fc("separate"),
        t("OUTERRESULT"),
        fc("end"),
        t("RIGHT"),
    ]
    .concat());
    let d = parsed(&body);
    assert_eq!(text(&d), "LEFTOUTERRESULTRIGHT");
    assert!(d.unsupported_objects > 0);
}

#[test]
fn nested_result_preserves_both_outer_and_inner_cache() {
    let body = p(&[
        t("LEFT"),
        fc("begin"),
        ins("REF Missing"),
        fc("separate"),
        t("START"),
        complex("PAGE", "999"),
        t("END"),
        fc("end"),
        t("RIGHT"),
    ]
    .concat());
    let d = parsed(&body);
    assert_eq!(text(&d), "LEFTSTART999ENDRIGHT");
    assert!(d.unsupported_objects > 0);
}

#[test]
fn carriage_return_and_positional_tab_do_not_join_words() {
    let body = p(&[
        t("LEFT"),
        "<w:r><w:cr/></w:r>".into(),
        t("MID"),
        r#"<w:r><w:ptab w:alignment="right" w:relativeTo="margin" w:leader="none"/></w:r>"#.into(),
        t("RIGHT"),
    ]
    .concat());
    let d = parsed(&body);
    assert_eq!(text(&d), "LEFT\nMID\tRIGHT");
    let pt = d
        .doc
        .paragraphs()
        .flat_map(|p| &p.runs)
        .find_map(|r| r.position_tab)
        .expect("typed native positional tab");
    assert_eq!(pt.align, ream_core::model::TabAlign::Right);
    assert!(pt.relative_margin);
    assert_eq!(
        d.unsupported_objects, 0,
        "valid control retained for native layout"
    );
}

#[test]
fn nesting_limit_is_partial_and_does_not_consume_normal_text_after_end() {
    let body = p(&[
        t("LEFT"),
        fc("begin").repeat(65),
        fc("end").repeat(65),
        t("RIGHT"),
    ]
    .concat());
    let d = parsed(&body);
    assert_eq!(text(&d), "LEFTRIGHT");
    assert!(d.unsupported_objects > 0);
}

#[test]
fn header_page_remains_dynamic() {
    use std::collections::HashMap;
    let styles = ream_core::styles::StyleTable::default();
    let theme = ream_core::theme::Theme::default();
    let header = format!(
        "<w:hdr {NS}>{}</w:hdr>",
        p(&[t("LEFT"), simple("PAGE", "999"), t("RIGHT")].concat())
    );
    let d = ream_core::doc::parse_hf_part_with_links(
        &header,
        &styles,
        &theme,
        &HashMap::new(),
        &HashMap::new(),
    );
    let txt: String = d
        .paragraphs()
        .flat_map(|p| &p.runs)
        .map(|r| r.text.as_str())
        .collect();
    assert_eq!(txt, "LEFT\u{2}RIGHT");
}

#[test]
fn positional_tab_splits_one_run_without_losing_text_or_format() {
    let d = parsed(
        r#"<w:p><w:r><w:rPr><w:b/></w:rPr><w:t>LEFT</w:t><w:ptab w:alignment="center" w:relativeTo="indent" w:leader="dot"/><w:t>RIGHT</w:t></w:r></w:p>"#,
    );
    let runs: Vec<_> = d.doc.paragraphs().flat_map(|p| &p.runs).collect();
    assert_eq!(
        runs.iter().map(|r| r.text.as_str()).collect::<Vec<_>>(),
        ["LEFT", "\t", "RIGHT"]
    );
    assert!(runs.iter().all(|r| r.format.bold == Some(true)));
    assert!(runs[0].position_tab.is_none() && runs[2].position_tab.is_none());
    let pt = runs[1].position_tab.expect("middle run is native marker");
    assert_eq!(pt.align, ream_core::model::TabAlign::Center);
    assert_eq!(pt.leader, ream_core::model::Leader::Dot);
    assert!(!pt.relative_margin);
}

#[test]
fn invalid_positional_tab_is_cache_spacing_with_partial() {
    let d = parsed(
        r#"<w:p><w:r><w:t>LEFT</w:t><w:ptab w:alignment="decimal" w:relativeTo="margin" w:leader="none"/><w:t>RIGHT</w:t></w:r></w:p>"#,
    );
    assert_eq!(text(&d), "LEFT\tRIGHT");
    assert!(d
        .doc
        .paragraphs()
        .flat_map(|p| &p.runs)
        .all(|r| r.position_tab.is_none()));
    assert!(d.unsupported_objects > 0);
}

#[test]
fn dynamic_body_page_formats_have_unique_structural_identity() {
    use ream_core::model::{BodyPageFieldKind as K, PageNumFmt};
    let d = parsed(&p(&[
        simple("PAGE \\* ROMAN", "999"),
        simple("NUMPAGES", "999"),
        simple("SECTIONPAGES", "999"),
    ]
    .concat()));
    let fields: Vec<_> = d
        .doc
        .paragraphs()
        .flat_map(|p| &p.runs)
        .filter_map(|r| r.body_page_field)
        .collect();
    assert_eq!(fields.len(), 3);
    assert_eq!(fields[0].kind, K::Page);
    assert_eq!(fields[0].fmt, Some(PageNumFmt::UpperRoman));
    assert_eq!(fields[1].kind, K::NumPages);
    assert_eq!(fields[2].kind, K::SectionPages);
    assert_eq!(d.unsupported_objects, 0);
    assert_eq!(text(&d), "999999999");
}

#[test]
fn multi_run_and_unsupported_formatted_page_fields_retain_cache_partial() {
    let d = parsed(&p(&[
        t("LEFT"),
        fc("begin"),
        ins("PAGE"),
        fc("separate"),
        t("9"),
        t("99"),
        fc("end"),
        t("MID"),
        simple("PAGE \\# &quot;000&quot;", "999"),
        t("RIGHT"),
    ]
    .concat()));
    assert_eq!(text(&d), "LEFT999MID999RIGHT");
    assert!(d.unsupported_objects >= 2);
    assert!(d
        .doc
        .paragraphs()
        .flat_map(|p| &p.runs)
        .all(|r| r.body_page_field.is_none()));
}

#[test]
fn page_number_switches_are_retained_in_header_result_runs() {
    use ream_core::model::PageNumFmt;
    use std::collections::HashMap;
    let styles = ream_core::styles::StyleTable::default();
    let theme = ream_core::theme::Theme::default();
    let h = format!(
        "<w:hdr {NS}>{}</w:hdr>",
        p(&[
            simple("PAGE \\* ROMAN", "999"),
            simple("NUMPAGES \\* Arabic", "999"),
            simple("SECTIONPAGES", "999"),
            simple("PAGE \\# &quot;000&quot;", "999")
        ]
        .concat())
    );
    let d = ream_core::doc::parse_hf_part_with_links(
        &h,
        &styles,
        &theme,
        &HashMap::new(),
        &HashMap::new(),
    );
    let runs: Vec<_> = d.paragraphs().flat_map(|p| &p.runs).collect();
    assert_eq!(
        runs.iter().map(|r| r.text.as_str()).collect::<Vec<_>>(),
        ["\u{2}", "\u{3}", "\u{4}", "999"]
    );
    assert_eq!(runs[0].page_ref_fmt, Some(PageNumFmt::UpperRoman));
    assert_eq!(runs[1].page_ref_fmt, Some(PageNumFmt::Decimal));
    assert_eq!(runs[2].page_ref_fmt, None);
    assert_eq!(runs[3].page_ref_fmt, None);
}

#[test]
fn header_multiple_dynamic_fields_in_same_run_keep_second_cache() {
    use ream_core::model::PageNumFmt;
    use std::collections::HashMap;
    let styles = ream_core::styles::StyleTable::default();
    let theme = ream_core::theme::Theme::default();
    let h = format!(
        r#"<w:hdr {NS}><w:p><w:r><w:fldChar w:fldCharType="begin"/><w:instrText>PAGE \* ROMAN</w:instrText><w:fldChar w:fldCharType="separate"/><w:t>999</w:t><w:fldChar w:fldCharType="end"/><w:fldChar w:fldCharType="begin"/><w:instrText>NUMPAGES</w:instrText><w:fldChar w:fldCharType="separate"/><w:t>888</w:t><w:fldChar w:fldCharType="end"/></w:r></w:p></w:hdr>"#
    );
    let d = ream_core::doc::parse_hf_part_with_links(
        &h,
        &styles,
        &theme,
        &HashMap::new(),
        &HashMap::new(),
    );
    let r = d.paragraphs().flat_map(|p| &p.runs).next().unwrap();
    assert_eq!(r.text, "\u{2}888");
    assert_eq!(r.page_ref_fmt, Some(PageNumFmt::UpperRoman));
}
