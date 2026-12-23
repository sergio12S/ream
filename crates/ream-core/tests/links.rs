//! Link annotations: a `w:hyperlink` run must become a clickable PDF annotation.

mod common;

use std::io::Write;
use std::path::Path;

const DOCUMENT: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main">
<w:body><w:p><w:r><w:t>Before </w:t></w:r><w:hyperlink r:id="rId9" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><w:r><w:t>link</w:t></w:r></w:hyperlink></w:p>
<w:sectPr><w:pgSz w:w="11906" w:h="16838"/><w:pgMar w:top="1440" w:right="1440" w:bottom="1440" w:left="1440" w:header="851" w:footer="992" w:gutter="0"/></w:sectPr>
</w:body></w:document>"#;

const RELS: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
<Relationship Id="rId9" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/hyperlink" Target="https://example.com/a(b)c" TargetMode="External"/>
</Relationships>"#;

const CONTENT_TYPES: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">
<Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/>
<Default Extension="xml" ContentType="application/xml"/>
<Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/>
</Types>"#;

const ROOT_RELS: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
<Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="word/document.xml"/>
</Relationships>"#;

fn write_fixture(dir: &Path) -> std::io::Result<std::path::PathBuf> {
    let path = dir.join("links.docx");
    let mut zip = zip::ZipWriter::new(std::fs::File::create(&path)?);
    let opts = zip::write::SimpleFileOptions::default();
    for (name, body) in [
        ("[Content_Types].xml", CONTENT_TYPES),
        ("_rels/.rels", ROOT_RELS),
        ("word/document.xml", DOCUMENT),
        ("word/_rels/document.xml.rels", RELS),
    ] {
        zip.start_file(name, opts)?;
        zip.write_all(body.as_bytes())?;
    }
    zip.finish()?;
    Ok(path)
}

#[test]
fn hyperlink_becomes_pdf_annotation() {
    let Some(font) = common::font_path() else {
        return;
    };
    let dir = std::env::temp_dir().join("ream-links");
    std::fs::create_dir_all(&dir).expect("temp dir");
    let docx = write_fixture(&dir).expect("fixture");
    let pdf = dir.join("links.pdf");

    ream_core::convert(&docx, &pdf, &font, 10.5, false).expect("convert");
    let bytes = std::fs::read(&pdf).expect("read pdf");
    let text = String::from_utf8_lossy(&bytes);

    assert!(text.contains("/Subtype /Link"), "no link annotation");
    assert!(text.contains("/Annots ["), "page carries no annots array");
    // Parentheses inside the URI must be escaped in the PDF string.
    assert!(
        text.contains("/URI (https://example.com/a\\(b\\)c)"),
        "uri not escaped: {}",
        text.matches("/URI (").count()
    );

    let _ = std::fs::remove_file(&docx);
    let _ = std::fs::remove_file(&pdf);
}
