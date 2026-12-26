mod common;

use ream_core::{parse_file, Block};
use std::io::Write;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};

const W: &str = "http://schemas.openxmlformats.org/wordprocessingml/2006/main";
const R: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
const RELS: &str = "http://schemas.openxmlformats.org/package/2006/relationships";
const TYPES: &str = "http://schemas.openxmlformats.org/package/2006/content-types";
const MAIN_TYPE: &str =
    "application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml";
const GIF: &[u8] = &[
    71, 73, 70, 56, 57, 97, 2, 0, 1, 0, 0x80, 0, 0, 0, 0, 0, 255, 0, 0, 0x21, 0xf9, 4, 1, 0, 0, 0,
    0, 0x2c, 0, 0, 0, 0, 2, 0, 1, 0, 0, 2, 2, 0x0c, 0x51, 0, 0x3b,
];

struct Temp(PathBuf);
impl Drop for Temp {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}
fn package(parts: &[(&str, &[u8])]) -> Temp {
    static N: AtomicUsize = AtomicUsize::new(0);
    let path = std::env::temp_dir().join(format!(
        "ream-opc-{}-{}.docx",
        std::process::id(),
        N.fetch_add(1, Ordering::Relaxed)
    ));
    let mut zip = zip::ZipWriter::new(std::fs::File::create(&path).unwrap());
    for (p, b) in parts {
        zip.start_file(*p, zip::write::SimpleFileOptions::default())
            .unwrap();
        zip.write_all(b).unwrap();
    }
    zip.finish().unwrap();
    Temp(path)
}
fn rel(id: &str, kind: &str, target: &str, external: bool) -> String {
    format!(
        r#"<Relationship Id="{id}" Type="{R}/{kind}" Target="{target}"{}/>"#,
        if external {
            r#" TargetMode="External""#
        } else {
            ""
        }
    )
}
fn relationship_set(child: &str) -> String {
    format!(r#"<Relationships xmlns="{RELS}">{child}</Relationships>"#)
}
fn document(body: &str) -> String {
    format!(
        r#"<w:document xmlns:w="{W}" xmlns:r="{R}" xmlns:wp="http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><w:body>{body}</w:body></w:document>"#
    )
}
fn types(main: &str, ty: &str) -> String {
    format!(
        r#"<Types xmlns="{TYPES}"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Default Extension="gif" ContentType="image/gif"/><Override PartName="/{main}" ContentType="{ty}"/></Types>"#
    )
}
fn text(blocks: &[Block]) -> String {
    blocks
        .iter()
        .filter_map(|b| {
            if let Block::Para(p) = b {
                Some(p)
            } else {
                None
            }
        })
        .flat_map(|p| p.runs.iter())
        .map(|r| r.text.as_str())
        .collect()
}
fn hyperlink(blocks: &[Block]) -> Option<&str> {
    blocks
        .iter()
        .filter_map(|b| {
            if let Block::Para(p) = b {
                Some(p)
            } else {
                None
            }
        })
        .flat_map(|p| p.runs.iter())
        .find_map(|r| r.link.as_deref())
}

#[test]
fn root_relationship_selects_actual_main_and_related_settings() {
    let main = document(r#"<w:p><w:r><w:t>Primary</w:t></w:r></w:p>"#);
    let decoy = document(r#"<w:p><w:r><w:t>Wrong document</w:t></w:r></w:p>"#);
    let settings =
        format!(r#"<w:settings xmlns:w="{W}"><w:defaultTabStop w:val="1080"/></w:settings>"#);
    let root = relationship_set(&rel(
        "rId1",
        "officeDocument",
        "custom/main/body.xml",
        false,
    ));
    let rels = relationship_set(&rel("rId1", "settings", "../shared/s.xml", false));
    let ct = types("custom/main/body.xml", MAIN_TYPE);
    let p = package(&[
        ("_rels/.rels", root.as_bytes()),
        ("[Content_Types].xml", ct.as_bytes()),
        ("custom/main/body.xml", main.as_bytes()),
        ("custom/main/_rels/body.xml.rels", rels.as_bytes()),
        ("custom/shared/s.xml", settings.as_bytes()),
        ("word/document.xml", decoy.as_bytes()),
    ]);
    let parsed = parse_file(&p.0).unwrap();
    assert_eq!(text(&parsed.doc.blocks), "Primary");
    assert_eq!(parsed.doc.default_tab, 54.0);
}

#[test]
fn header_relationships_are_local_and_share_normalized_media() {
    let pic = r#"<w:r><w:drawing><wp:inline><wp:extent cx="914400" cy="914400"/><a:graphic><a:graphicData><a:blip r:embed="rImg"/></a:graphicData></a:graphic></wp:inline></w:drawing></w:r>"#;
    let body = document(&format!(
        r#"<w:p><w:hyperlink r:id="rLink"><w:r><w:t>Body link</w:t></w:r></w:hyperlink>{pic}</w:p><w:sectPr><w:headerReference w:type="default" r:id="rHead"/></w:sectPr>"#
    ));
    let header = format!(
        r#"<w:hdr xmlns:w="{W}" xmlns:r="{R}" xmlns:wp="http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><w:p><w:hyperlink r:id="rLink"><w:r><w:t>Header link</w:t></w:r></w:hyperlink>{pic}</w:p></w:hdr>"#
    );
    let root = relationship_set(&rel("doc", "officeDocument", "word/document.xml", false));
    let main_rels = relationship_set(
        &[
            rel("rImg", "image", "../assets/p.gif", false),
            rel("rHead", "header", "../hf/header.xml", false),
            rel("rLink", "hyperlink", "https://example.com/body", true),
        ]
        .concat(),
    );
    let hdr_rels = relationship_set(
        &[
            rel("rImg", "image", "/assets/p.gif", false),
            rel("rLink", "hyperlink", "https://example.com/header", true),
        ]
        .concat(),
    );
    let p = package(&[
        ("_rels/.rels", root.as_bytes()),
        ("word/document.xml", body.as_bytes()),
        ("word/_rels/document.xml.rels", main_rels.as_bytes()),
        ("hf/header.xml", header.as_bytes()),
        ("hf/_rels/header.xml.rels", hdr_rels.as_bytes()),
        ("assets/p.gif", GIF),
    ]);
    let parsed = parse_file(&p.0).unwrap();
    assert_eq!(parsed.media.len(), 1);
    assert_eq!(
        hyperlink(&parsed.doc.blocks),
        Some("https://example.com/body")
    );
    assert_eq!(parsed.doc.headers.len(), 1);
    assert_eq!(
        hyperlink(&parsed.doc.headers[0].blocks),
        Some("https://example.com/header")
    );
    for d in [&parsed.doc, &parsed.doc.headers[0]] {
        assert!(d
            .blocks
            .iter()
            .any(|b| matches!(b,Block::Para(p) if p.runs.iter().any(|r|r.image.is_some()))));
    }
}

#[test]
fn external_image_is_never_resolved_to_a_zip_member() {
    let main = document(
        r#"<w:p><w:r><w:drawing><wp:inline><wp:extent cx="914400" cy="914400"/><a:graphic><a:graphicData><a:blip r:embed="rImg"/></a:graphicData></a:graphic></wp:inline></w:drawing></w:r></w:p>"#,
    );
    let rels = relationship_set(&rel("rImg", "image", "media/p.gif", true));
    let p = package(&[
        ("word/document.xml", main.as_bytes()),
        ("word/_rels/document.xml.rels", rels.as_bytes()),
        ("word/media/p.gif", GIF),
    ]);
    let parsed = parse_file(&p.0).unwrap();
    assert!(parsed.media.is_empty());
    assert!(parsed.doc.dropped_images > 0);
}

#[test]
fn rejects_root_escape_external_main_and_wrong_main_content_type() {
    let main = document(r#"<w:p><w:r><w:t>Decoy</w:t></w:r></w:p>"#);
    for (target, external, ty) in [
        ("../../word/document.xml", false, MAIN_TYPE),
        ("word/document.xml", true, MAIN_TYPE),
        ("word/document.xml", false, "application/xml"),
    ] {
        let root = relationship_set(&rel("rId1", "officeDocument", target, external));
        let ct = types("word/document.xml", ty);
        let p = package(&[
            ("_rels/.rels", root.as_bytes()),
            ("[Content_Types].xml", ct.as_bytes()),
            ("word/document.xml", main.as_bytes()),
        ]);
        assert!(
            parse_file(&p.0).is_err(),
            "{target} external={external} type={ty}"
        );
    }
}

#[test]
fn footnote_and_body_relationship_ids_are_independent() {
    let main = document(
        r#"<w:p><w:hyperlink r:id="rLink"><w:r><w:t>Main</w:t></w:r></w:hyperlink><w:r><w:footnoteReference w:id="7"/></w:r></w:p>"#,
    );
    let notes = format!(
        r#"<w:footnotes xmlns:w="{W}" xmlns:r="{R}"><w:footnote w:id="7"><w:p><w:hyperlink r:id="rLink"><w:r><w:t>Note</w:t></w:r></w:hyperlink></w:p></w:footnote></w:footnotes>"#
    );
    let root = relationship_set(&rel("doc", "officeDocument", "word/document.xml", false));
    let rels = relationship_set(
        &[
            rel("note", "footnotes", "../notes/fn.xml", false),
            rel("rLink", "hyperlink", "https://example.com/main", true),
        ]
        .concat(),
    );
    let note_rels = relationship_set(&rel("rLink", "hyperlink", "https://example.com/note", true));
    let p = package(&[
        ("_rels/.rels", root.as_bytes()),
        ("word/document.xml", main.as_bytes()),
        ("word/_rels/document.xml.rels", rels.as_bytes()),
        ("notes/fn.xml", notes.as_bytes()),
        ("notes/_rels/fn.xml.rels", note_rels.as_bytes()),
    ]);
    let parsed = parse_file(&p.0).unwrap();
    assert_eq!(
        hyperlink(&parsed.doc.blocks),
        Some("https://example.com/main")
    );
    assert_eq!(
        hyperlink(parsed.doc.footnotes.get(&1).expect("note")),
        Some("https://example.com/note")
    );
}

#[test]
fn duplicate_relationship_ids_are_rejected() {
    let main = document(r#"<w:p><w:r><w:t>Main</w:t></w:r></w:p>"#);
    let rels = relationship_set(
        &[
            rel("duplicate", "hyperlink", "https://example.com/a", true),
            rel("duplicate", "image", "media/p.gif", false),
        ]
        .concat(),
    );
    let p = package(&[
        ("word/document.xml", main.as_bytes()),
        ("word/_rels/document.xml.rels", rels.as_bytes()),
        ("word/media/p.gif", GIF),
    ]);
    assert!(parse_file(&p.0).is_err());
}

#[test]
fn strict_ooxml_relationship_type_and_absolute_target() {
    let main = document(r#"<w:p><w:r><w:t>Strict path</w:t></w:r></w:p>"#);
    let root = relationship_set(
        r#"<Relationship Id="rId1" Type="http://purl.oclc.org/ooxml/officeDocument/relationships/officeDocument" Target="/custom/body.xml"/>"#,
    );
    let ct = types("custom/body.xml", MAIN_TYPE);
    let p = package(&[
        ("_rels/.rels", root.as_bytes()),
        ("[Content_Types].xml", ct.as_bytes()),
        ("custom/body.xml", main.as_bytes()),
    ]);
    assert_eq!(text(&parse_file(&p.0).unwrap().doc.blocks), "Strict path");
}

#[test]
fn external_settings_do_not_trigger_legacy_filename_fallback() {
    let main = document(r#"<w:p><w:r><w:t>Main</w:t></w:r></w:p>"#);
    let settings =
        format!(r#"<w:settings xmlns:w="{W}"><w:defaultTabStop w:val="1080"/></w:settings>"#);
    let rels = relationship_set(&rel("external", "settings", "settings.xml", true));
    let p = package(&[
        ("word/document.xml", main.as_bytes()),
        ("word/settings.xml", settings.as_bytes()),
        ("word/_rels/document.xml.rels", rels.as_bytes()),
    ]);
    assert_eq!(parse_file(&p.0).unwrap().doc.default_tab, 36.0);
}

#[test]
fn wrong_relationship_role_cannot_supply_a_header() {
    let main = document(
        r#"<w:p><w:r><w:t>Body</w:t></w:r></w:p><w:sectPr><w:headerReference w:type="default" r:id="rWrong"/></w:sectPr>"#,
    );
    let header =
        format!(r#"<w:hdr xmlns:w="{W}"><w:p><w:r><w:t>Wrong role</w:t></w:r></w:p></w:hdr>"#);
    let rels = relationship_set(&rel("rWrong", "footer", "header.xml", false));
    let p = package(&[
        ("word/document.xml", main.as_bytes()),
        ("word/header.xml", header.as_bytes()),
        ("word/_rels/document.xml.rels", rels.as_bytes()),
    ]);
    let parsed = parse_file(&p.0).unwrap();
    assert!(parsed.doc.headers.is_empty());
    assert!(parsed.unsupported_objects > 0);
}

#[test]
fn native_chart_relationship_resolves_and_never_falls_back_to_fake_data() {
    let Some(font) = common::font_path() else {
        return;
    };
    let body = document(
        r#"<w:p><w:r><w:t>Before</w:t></w:r></w:p><w:p><w:r><w:drawing><wp:inline><wp:extent cx="3810000" cy="2540000"/><a:graphic><a:graphicData uri="http://schemas.openxmlformats.org/drawingml/2006/chart"><c:chart xmlns:c="http://schemas.openxmlformats.org/drawingml/2006/chart" r:id="rChart"/></a:graphicData></a:graphic></wp:inline></w:drawing></w:r></w:p><w:p><w:r><w:t>After</w:t></w:r></w:p>"#,
    );
    let root = relationship_set(&rel(
        "rId1",
        "officeDocument",
        "custom/main/body.xml",
        false,
    ));
    let rels = relationship_set(&rel("rChart", "chart", "../data/chart.xml", false));
    let ct = types("custom/main/body.xml", MAIN_TYPE);
    let chart = r#"<c:chartSpace xmlns:c="http://schemas.openxmlformats.org/drawingml/2006/chart"><c:chart><c:plotArea><c:barChart><c:barDir val="col"/><c:ser><c:tx><c:v>North</c:v></c:tx><c:cat><c:strLit><c:ptCount val="2"/><c:pt idx="0"><c:v>A</c:v></c:pt><c:pt idx="1"><c:v>B</c:v></c:pt></c:strLit></c:cat><c:val><c:numLit><c:ptCount val="2"/><c:pt idx="0"><c:v>2</c:v></c:pt><c:pt idx="1"><c:v>4</c:v></c:pt></c:numLit></c:val></c:ser></c:barChart><c:catAx><c:scaling/><c:delete val="0"/></c:catAx><c:valAx><c:scaling/><c:delete val="0"/></c:valAx></c:plotArea><c:legend><c:legendPos val="b"/></c:legend></c:chart></c:chartSpace>"#;
    for (xml, valid) in [
        (chart.to_string(), true),
        (chart.replace("c:numLit", "c:numRef"), false),
    ] {
        let p = package(&[
            ("_rels/.rels", root.as_bytes()),
            ("[Content_Types].xml", ct.as_bytes()),
            ("custom/main/body.xml", body.as_bytes()),
            ("custom/main/_rels/body.xml.rels", rels.as_bytes()),
            ("custom/data/chart.xml", xml.as_bytes()),
        ]);
        let output = Temp(p.0.with_extension("pdf"));
        let stats = ream_core::convert(&p.0, &output.0, &font, 10.5, false).unwrap();
        assert_eq!(stats.charts, usize::from(valid));
        assert_eq!(stats.images, 0);
        assert_eq!(stats.skipped_images, usize::from(!valid));
        assert_eq!(stats.has_known_omissions(), !valid);
        assert!(stats.glyphs >= 11);
        if valid {
            assert!(stats.glyphs >= 20);
        }
        let bytes = std::fs::read(&output.0).unwrap();
        assert!(bytes.starts_with(b"%PDF"));
        assert!(!bytes
            .windows(b"/Subtype /Image".len())
            .any(|s| s == b"/Subtype /Image"));
    }
}
