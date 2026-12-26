//! Omitted header/footer story references inherit the corresponding previous
//! section's story, but invalid explicit references never masquerade as omission.
use std::io::Write;
use std::sync::atomic::{AtomicUsize, Ordering};
static NEXT: AtomicUsize = AtomicUsize::new(0);
const W: &str = "http://schemas.openxmlformats.org/wordprocessingml/2006/main";
const R: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";

fn package(sections: &str) -> ream_core::Parsed {
    let id = NEXT.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("ream-hf-inherit-{}-{id}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("test.docx");
    let doc = format!(
        r#"<w:document xmlns:w="{W}" xmlns:r="{R}"><w:body>{sections}</w:body></w:document>"#
    );
    let mut types = String::from(
        r#"<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="xml" ContentType="application/xml"/><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/>"#,
    );
    let mut rels = String::from(
        r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">"#,
    );
    let mut parts = vec![
        ("word/document.xml".to_string(), doc),
        (
            "_rels/.rels".to_string(),
            format!(
                r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rIdMain" Type="{R}/officeDocument" Target="word/document.xml"/></Relationships>"#
            ),
        ),
    ];
    for (id, kind, tag, text) in [
        ("hd", "header", "hdr", "HD"),
        ("hf", "header", "hdr", "HF"),
        ("he", "header", "hdr", "HE"),
        ("fd", "footer", "ftr", "FD"),
        ("ff", "footer", "ftr", "FF"),
        ("fe", "footer", "ftr", "FE"),
        ("empty", "header", "hdr", ""),
    ] {
        let xml =
            format!(r#"<w:{tag} xmlns:w="{W}"><w:p><w:r><w:t>{text}</w:t></w:r></w:p></w:{tag}>"#);
        types += &format!(
            r#"<Override PartName="/word/{id}.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.{kind}+xml"/>"#
        );
        rels += &format!(r#"<Relationship Id="{id}" Type="{R}/{kind}" Target="{id}.xml"/>"#);
        parts.push((format!("word/{id}.xml"), xml));
    }
    types += "</Types>";
    rels += "</Relationships>";
    parts.push(("[Content_Types].xml".into(), types));
    parts.push(("word/_rels/document.xml.rels".into(), rels));
    let mut z = zip::ZipWriter::new(std::fs::File::create(&path).unwrap());
    for (name, text) in parts {
        z.start_file(name, zip::write::SimpleFileOptions::default())
            .unwrap();
        z.write_all(text.as_bytes()).unwrap();
    }
    z.finish().unwrap();
    let d = ream_core::parse_file(&path).expect("parse");
    std::fs::remove_file(&path).unwrap();
    std::fs::remove_dir(&dir).unwrap();
    d
}
const ALL: &str = r#"<w:headerReference w:type="default" r:id="hd"/><w:headerReference w:type="first" r:id="hf"/><w:headerReference w:type="even" r:id="he"/><w:footerReference w:type="default" r:id="fd"/><w:footerReference w:type="first" r:id="ff"/><w:footerReference w:type="even" r:id="fe"/>"#;
fn section_end(refs: &str, kind: &str) -> String {
    format!(
        r#"<w:p><w:pPr><w:sectPr>{refs}<w:type w:val="{kind}"/><w:titlePg/></w:sectPr></w:pPr><w:r><w:t>END</w:t></w:r></w:p>"#
    )
}

#[test]
fn omitted_story_types_inherit_across_next_page_and_continuous() {
    let d = package(&format!(
        r#"{}{}<w:p><w:r><w:t>THIRD</w:t></w:r></w:p><w:sectPr><w:titlePg/></w:sectPr>"#,
        section_end(ALL, "nextPage"),
        section_end("", "continuous")
    ));
    let secs = &d.doc.sections;
    assert_eq!(secs.len(), 3);
    assert!(secs[0].header_slot.iter().all(Option::is_some));
    assert!(secs[0].footer_slot.iter().all(Option::is_some));
    for s in &secs[1..] {
        assert_eq!(s.header_slot, secs[0].header_slot);
        assert_eq!(s.footer_slot, secs[0].footer_slot);
    }
    assert_eq!(d.unsupported_objects, 0);
}

#[test]
fn explicit_missing_reference_never_inherits_other_story() {
    let d = package(&format!(
        r#"{}<w:p><w:r><w:t>SECOND</w:t></w:r></w:p><w:sectPr><w:headerReference w:type="default" r:id="missing"/><w:titlePg/></w:sectPr>"#,
        section_end(ALL, "nextPage")
    ));
    let secs = &d.doc.sections;
    assert_eq!(secs.len(), 2);
    assert!(secs[0].header_slot[0].is_some());
    assert_eq!(secs[1].header_slot[0], None);
    assert_eq!(secs[1].header_slot[1..], secs[0].header_slot[1..]);
    assert_eq!(secs[1].footer_slot, secs[0].footer_slot);
    assert!(d.unsupported_objects > 0);
}

#[test]
fn explicit_empty_story_replaces_inherited_nonempty_story() {
    let d = package(&format!(
        r#"{}<w:p><w:r><w:t>SECOND</w:t></w:r></w:p><w:sectPr><w:headerReference w:type="default" r:id="empty"/></w:sectPr>"#,
        section_end(ALL, "nextPage")
    ));
    let secs = &d.doc.sections;
    assert_ne!(secs[1].header_slot[0], secs[0].header_slot[0]);
    let idx = secs[1].header_slot[0].expect("explicit empty part exists");
    assert!(d.doc.headers[idx]
        .paragraphs()
        .all(|p| p.runs.iter().all(|r| r.text.is_empty())));
    assert_eq!(secs[1].footer_slot, secs[0].footer_slot);
}
