//! Package-level revision and dynamic content-control fidelity regressions.
use ream_core::model::Align;
use ream_core::{parse_file, Parsed};
use std::io::Write;
use std::sync::atomic::{AtomicUsize, Ordering};

const W: &str = "http://schemas.openxmlformats.org/wordprocessingml/2006/main";
const R: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
const REV: &str = r#"w:author="Fixture" w:date="2026-01-01T00:00:00Z""#;

fn package(body: &str, extra: &[(&str, &str)]) -> Parsed {
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let path = std::env::temp_dir().join(format!(
        "ream-revision-{}-{}.docx",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    let xml =
        format!(r#"<w:document xmlns:w="{W}" xmlns:r="{R}"><w:body>{body}</w:body></w:document>"#);
    let mut zip = zip::ZipWriter::new(std::fs::File::create(&path).unwrap());
    for (name, text) in
        std::iter::once(("word/document.xml", xml.as_str())).chain(extra.iter().copied())
    {
        zip.start_file(name, zip::write::SimpleFileOptions::default())
            .unwrap();
        zip.write_all(text.as_bytes()).unwrap();
    }
    zip.finish().unwrap();
    let original = std::fs::read(&path).unwrap();
    let result = parse_file(&path);
    assert_eq!(
        std::fs::read(&path).unwrap(),
        original,
        "projection must never change source DOCX bytes"
    );
    std::fs::remove_file(path).unwrap();
    result.unwrap()
}

#[test]
fn revision_move_source_text_not_duplicated() {
    // ISO 29500 MoveFromRun example explicitly permits ordinary w:t in source.
    let body = format!(
        r#"<w:p><w:moveToRangeStart w:id="0" w:name="move1" {REV}/><w:moveTo w:id="1" {REV}><w:r><w:t>Moved </w:t></w:r></w:moveTo><w:moveToRangeEnd w:id="0"/><w:r><w:t>middle</w:t></w:r><w:moveFromRangeStart w:id="2" w:name="move1" {REV}/><w:moveFrom w:id="3" {REV}><w:r><w:t>Moved </w:t></w:r></w:moveFrom><w:moveFromRangeEnd w:id="2"/></w:p>"#
    );
    let p = package(&body, &[]);
    assert_eq!(p.doc.paragraphs().next().unwrap().text(), "Moved middle");
    assert_eq!(
        p.revision_parts, 1,
        "revision annotation rendering must not be silently reported complete"
    );
}

#[test]
fn revision_deleted_run_non_text_contents_are_not_rendered() {
    let body = format!(
        r#"<w:p><w:r><w:t>begin</w:t></w:r><w:del w:id="1" {REV}><w:r><w:tab/><w:br/><w:delText>obsolete</w:delText></w:r></w:del><w:ins w:id="2" {REV}><w:r><w:t>end</w:t></w:r></w:ins></w:p>"#
    );
    let p = package(&body, &[]);
    assert_eq!(p.doc.paragraphs().next().unwrap().text(), "beginend");
    assert_eq!(p.revision_parts, 1);
}

#[test]
fn revision_previous_property_snapshots_do_not_override_current() {
    let body = format!(
        r#"<w:p><w:pPr><w:jc w:val="right"/><w:pPrChange w:id="1" {REV}><w:pPr><w:jc w:val="left"/></w:pPr></w:pPrChange></w:pPr><w:r><w:rPr><w:b w:val="0"/><w:sz w:val="24"/><w:rPrChange w:id="2" {REV}><w:rPr><w:b/><w:sz w:val="40"/></w:rPr></w:rPrChange></w:rPr><w:t>current</w:t></w:r></w:p>"#
    );
    let p = package(&body, &[]);
    let para = p.doc.paragraphs().next().unwrap();
    assert_eq!(para.align, Align::Right);
    assert_eq!(para.runs[0].format.size_hp, Some(24));
    assert_ne!(para.runs[0].format.bold, Some(true));
    assert_eq!(p.revision_parts, 1);
}

#[test]
fn revision_structural_rows_and_marks_remain_explicitly_partial() {
    let body = format!(
        r#"<w:p><w:pPr><w:rPr><w:del w:id="1" {REV}/></w:rPr></w:pPr><w:r><w:t>paragraph A</w:t></w:r></w:p><w:p><w:r><w:t>paragraph B</w:t></w:r></w:p><w:tbl><w:tr><w:trPr><w:del w:id="2" {REV}/></w:trPr><w:tc><w:p><w:r><w:t>row deleted</w:t></w:r></w:p></w:tc></w:tr><w:tr><w:tc><w:p><w:r><w:t>row current</w:t></w:r></w:p></w:tc></w:tr></w:tbl>"#
    );
    let p = package(&body, &[]);
    assert_eq!(
        p.revision_parts, 1,
        "row/paragraph structural revision is not supported completely"
    );
}

#[test]
fn content_control_bound_cache_is_not_claimed_refreshed() {
    let body = r#"<w:p><w:sdt><w:sdtPr><w:text/><w:dataBinding w:storeItemID="{11111111-1111-1111-1111-111111111111}" w:xpath="/root[1]/value[1]"/></w:sdtPr><w:sdtContent><w:r><w:t>STALE-CACHE</w:t></w:r></w:sdtContent></w:sdt></w:p>"#;
    let p = package(
        body,
        &[
            (
                "customXml/item1.xml",
                "<root><value>FRESH-DATA</value></root>",
            ),
            (
                "customXml/itemProps1.xml",
                r#"<ds:datastoreItem xmlns:ds="http://schemas.openxmlformats.org/officeDocument/2006/customXml" ds:itemID="{11111111-1111-1111-1111-111111111111}"/>"#,
            ),
            (
                "customXml/_rels/item1.xml.rels",
                r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="itemProps" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/customXmlProps" Target="itemProps1.xml"/></Relationships>"#,
            ),
            (
                "word/_rels/document.xml.rels",
                r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="custom" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/customXml" Target="../customXml/item1.xml"/></Relationships>"#,
            ),
        ],
    );
    assert_eq!(p.doc.paragraphs().next().unwrap().text(), "STALE-CACHE");
    assert_eq!(
        p.dynamic_control_parts, 1,
        "cache is usable but the live binding is not refreshed"
    );
    assert_eq!(p.revision_parts, 0);
}

#[test]
fn ordinary_static_controls_and_track_setting_are_not_partial() {
    let body = r#"<w:p><w:sdt><w:sdtPr><w:text/></w:sdtPr><w:sdtContent><w:r><w:t>static</w:t></w:r></w:sdtContent></w:sdt></w:p>"#;
    let settings = format!(
        r#"<w:settings xmlns:w="{W}"><w:trackRevisions/><w:revisionView w:markup="1" w:insDel="1"/></w:settings>"#
    );
    let p = package(body, &[("word/settings.xml", &settings)]);
    assert_eq!(p.doc.paragraphs().next().unwrap().text(), "static");
    assert_eq!(p.unsupported_objects, 0);
    assert_eq!(p.revision_parts, 0);
    assert_eq!(p.dynamic_control_parts, 0);
}

#[test]
fn revision_projection_applies_to_referenced_headers() {
    let body = r#"<w:p><w:r><w:t>body</w:t></w:r></w:p><w:sectPr><w:headerReference w:type="default" r:id="head"/></w:sectPr>"#;
    let header = format!(
        r#"<w:hdr xmlns:w="{W}"><w:p><w:moveToRangeStart w:id="0" w:name="move1" {REV}/><w:moveTo w:id="1" {REV}><w:r><w:t>Header</w:t></w:r></w:moveTo><w:moveToRangeEnd w:id="0"/><w:moveFromRangeStart w:id="2" w:name="move1" {REV}/><w:moveFrom w:id="3" {REV}><w:r><w:t>Header</w:t></w:r></w:moveFrom><w:moveFromRangeEnd w:id="2"/></w:p></w:hdr>"#
    );
    let rels = r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="head" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/header" Target="header1.xml"/></Relationships>"#;
    let p = package(
        body,
        &[
            ("word/header1.xml", &header),
            ("word/_rels/document.xml.rels", rels),
        ],
    );
    assert_eq!(
        p.doc.headers[0].paragraphs().next().unwrap().text(),
        "Header"
    );
    assert_eq!(p.revision_parts, 1);
}

#[test]
fn lookalike_nonword_namespace_is_not_deleted_or_flagged() {
    let body = r#"<w:p xmlns:x="urn:unrelated"><x:del><w:r><w:t>foreign</w:t></w:r></x:del><w:r><w:t>keep</w:t></w:r></w:p>"#;
    let p = package(body, &[]);
    assert_eq!(p.doc.paragraphs().next().unwrap().text(), "foreignkeep");
    assert_eq!(p.unsupported_objects, 0);
    assert_eq!(p.revision_parts, 0);
    assert_eq!(p.dynamic_control_parts, 0);
}

#[test]
fn separate_reason_fields_drive_strict_omission_status() {
    let mut st = ream_core::ConvStats::default();
    assert!(!st.has_known_omissions());
    st.revision_parts = 1;
    assert!(st.has_known_omissions());
    st.revision_parts = 0;
    st.dynamic_control_parts = 1;
    assert!(st.has_known_omissions());
    assert_eq!(st.unsupported_objects, 0);
}

#[test]
fn repeated_section_containers_are_cached_not_refreshed() {
    let body = r#"<w:sdt xmlns:w15="http://schemas.microsoft.com/office/word/2012/wordml"><w:sdtPr><w15:repeatingSection/></w:sdtPr><w:sdtContent><w:sdt><w:sdtPr><w15:repeatingSectionItem/></w:sdtPr><w:sdtContent><w:p><w:r><w:t>cached item</w:t></w:r></w:p></w:sdtContent></w:sdt></w:sdtContent></w:sdt>"#;
    let p = package(body, &[]);
    assert_eq!(p.doc.paragraphs().next().unwrap().text(), "cached item");
    assert_eq!(p.dynamic_control_parts, 1);
    assert_eq!(p.revision_parts, 0);
}

#[test]
fn one_part_with_both_reasons_reports_independent_counts() {
    let body = format!(
        r#"<w:p><w:ins w:id="1" {REV}><w:r><w:t>current </w:t></w:r></w:ins><w:sdt><w:sdtPr><w:text/><w:dataBinding w:xpath="/root" w:storeItemID="x"/></w:sdtPr><w:sdtContent><w:r><w:t>cached</w:t></w:r></w:sdtContent></w:sdt></w:p>"#
    );
    let p = package(&body, &[]);
    assert_eq!(p.doc.paragraphs().next().unwrap().text(), "current cached");
    assert_eq!(p.revision_parts, 1);
    assert_eq!(p.dynamic_control_parts, 1);
    assert_eq!(p.unsupported_objects, 0);
}
