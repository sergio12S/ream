//! `PAGEREF` fields: the printed number must follow the bookmark's page, not the cached result.

mod common;

use std::io::Write;
use std::path::Path;

const DOCUMENT: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body>
<w:p><w:r><w:t>See page </w:t></w:r><w:r><w:fldChar w:fldCharType="begin"/></w:r><w:r><w:instrText xml:space="preserve"> PAGEREF target \h </w:instrText></w:r><w:r><w:fldChar w:fldCharType="separate"/></w:r><w:r><w:t>1</w:t></w:r><w:r><w:fldChar w:fldCharType="end"/></w:r></w:p>
<w:p><w:r><w:br w:type="page"/></w:r></w:p>
<w:p><w:bookmarkStart w:id="1" w:name="target"/><w:r><w:t>Target paragraph</w:t></w:r><w:bookmarkEnd w:id="1"/></w:p>
<w:sectPr><w:pgSz w:w="11906" w:h="16838"/><w:pgMar w:top="1440" w:right="1440" w:bottom="1440" w:left="1440" w:header="851" w:footer="992" w:gutter="0"/></w:sectPr>
</w:body></w:document>"#;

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
    let path = dir.join("page-ref.docx");
    let mut zip = zip::ZipWriter::new(std::fs::File::create(&path)?);
    let opts = zip::write::SimpleFileOptions::default();
    for (name, body) in [
        ("[Content_Types].xml", CONTENT_TYPES),
        ("_rels/.rels", ROOT_RELS),
        ("word/document.xml", DOCUMENT),
    ] {
        zip.start_file(name, opts)?;
        zip.write_all(body.as_bytes())?;
    }
    zip.finish()?;
    Ok(path)
}

#[test]
fn page_ref_keeps_its_target() {
    let Some(font) = common::font_path() else {
        return;
    };
    let dir = std::env::temp_dir().join("ream-page-ref");
    std::fs::create_dir_all(&dir).expect("temp dir");
    let docx = write_fixture(&dir).expect("fixture");

    let parsed = ream_core::parse_file(&docx).expect("parse");
    let mut refs = Vec::new();
    for block in &parsed.doc.blocks {
        if let ream_core::model::Block::Para(p) = block {
            for run in &p.runs {
                if let Some(name) = &run.page_ref {
                    refs.push((name.to_string(), run.text.clone()));
                }
            }
        }
    }
    assert_eq!(
        refs,
        vec![("target".to_string(), "\u{2}".to_string())],
        "a PAGEREF result must keep its bookmark and drop the cached number"
    );

    let pdf = dir.join("page-ref.pdf");
    ream_core::convert(&docx, &pdf, &font, 10.5, false).expect("convert");
    let bytes = std::fs::read(&pdf).expect("read pdf");
    let text = String::from_utf8_lossy(&bytes);
    assert!(
        text.contains("/Count 2"),
        "the bookmark page is not the first page"
    );

    let _ = std::fs::remove_file(&docx);
    let _ = std::fs::remove_file(&pdf);
}
