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

#[test]
fn bookmark_follows_paragraph_moved_to_next_page() {
    use ream_core::doc::parse_document;
    use ream_core::layout::layout;
    use ream_core::styles::StyleTable;
    use ream_core::theme::Theme;

    let Some(font_path) = common::font_path() else {
        return;
    };
    let filler = |n: usize| -> String {
        (0..n)
            .map(|i| {
                format!(
                    r#"<w:p><w:pPr><w:spacing w:before="0" w:after="0" w:line="480" w:lineRule="exact"/></w:pPr><w:r><w:rPr><w:sz w:val="24"/></w:rPr><w:t>Filler line {i}</w:t></w:r></w:p>"#
                )
            })
            .collect()
    };
    let page_index_of = |l: &ream_core::layout::Layout, needle: &str| -> usize {
        l.pages
            .iter()
            .position(|pg| {
                let txt: String = pg
                    .lines
                    .iter()
                    .flat_map(|ln| ln.glyphs.iter().map(|g| g.ch))
                    .collect();
                txt.contains(needle)
            })
            .unwrap_or_else(|| panic!("text {needle} not found on any page"))
    };
    let run_xml = |body: String| -> ream_core::layout::Layout {
        let xml = format!(
            r#"<?xml version="1.0"?><w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body>{body}<w:sectPr><w:pgSz w:w="6000" w:h="3000"/><w:pgMar w:top="360" w:right="360" w:bottom="360" w:left="360"/></w:sectPr></w:body></w:document>"#
        );
        let doc = parse_document(
            &xml,
            &StyleTable::default(),
            &Theme::default(),
            &std::collections::HashMap::new(),
        );
        let set = ream_core::font::FontSet::new(&font_path).expect("font set");
        layout(
            &doc,
            &set,
            &std::collections::HashMap::new(),
            12.0,
            &std::collections::HashMap::new(),
        )
        .0
    };

    // Case A: keepNext + keepLines chain break moves the heading as a whole to a later page.
    let heading_a = r#"<w:p><w:pPr><w:keepNext/><w:keepLines/><w:spacing w:before="0" w:after="0" w:line="480" w:lineRule="exact"/></w:pPr><w:bookmarkStart w:id="1" w:name="targetA"/><w:r><w:rPr><w:sz w:val="24"/></w:rPr><w:t>ChainHead</w:t></w:r><w:bookmarkEnd w:id="1"/></w:p>"#;
    let next_a = r#"<w:p><w:pPr><w:spacing w:before="0" w:after="0" w:line="480" w:lineRule="exact"/></w:pPr><w:r><w:rPr><w:sz w:val="24"/></w:rPr><w:t>ChainTail</w:t></w:r></w:p>"#;
    let la = run_xml(format!("{}{}{}", filler(4), heading_a, next_a));
    let pa = page_index_of(&la, "ChainHead");
    assert!(pa > 0, "chain head must leave page 1");
    let anchor_a = la
        .anchors
        .iter()
        .find(|(n, _)| &**n == "targetA")
        .map(|(_, p)| *p as usize)
        .expect("targetA anchor recorded");
    assert_eq!(
        anchor_a, pa,
        "bookmark anchor for chain-broken paragraph must point to its text page"
    );

    // Case B: keepLines with take=0 moves a multi-line paragraph to a fresh page.
    let multi_b = r#"<w:p><w:pPr><w:keepLines/><w:spacing w:before="0" w:after="0" w:line="480" w:lineRule="exact"/></w:pPr><w:bookmarkStart w:id="2" w:name="targetB"/><w:r><w:rPr><w:sz w:val="24"/></w:rPr><w:t>KeepHead</w:t><w:br/><w:t>KeepMid</w:t><w:br/><w:t>KeepTail</w:t></w:r><w:bookmarkEnd w:id="2"/></w:p>"#;
    // Three filler lines of 24 pt in a 114 pt body leave room for exactly one more 24 pt line,
    // so keepLines pushes the three-line paragraph as a unit.
    let lb = run_xml(format!("{}{}", filler(3), multi_b));
    let pb = page_index_of(&lb, "KeepHead");
    assert!(pb > 0, "keepLines paragraph must move off page 1");
    let anchor_b = lb
        .anchors
        .iter()
        .find(|(n, _)| &**n == "targetB")
        .map(|(_, p)| *p as usize)
        .expect("targetB anchor recorded");
    assert_eq!(
        anchor_b, pb,
        "bookmark anchor for keepLines-moved paragraph must point to its text page"
    );
}
