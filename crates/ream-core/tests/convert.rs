//! End-to-end smoke test: convert a repository sample and check the result is a complete PDF 1.7 file.

mod common;

use std::path::Path;

#[test]
fn converts_sample_to_pdf() {
    let Some(font) = common::font_path() else {
        return;
    };
    let sample = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../samples/manual/zh-10p.docx");
    let out = std::env::temp_dir().join("ream-smoke.pdf");

    let st = ream_core::convert(&sample, &out, &font, 10.5, true).expect("convert");
    assert!(st.pages > 0, "pages {}", st.pages);
    assert!(st.glyphs > 0, "glyphs {}", st.glyphs);

    let bytes = std::fs::read(&out).expect("read pdf");
    assert!(bytes.starts_with(b"%PDF-1.7"), "header {:?}", &bytes[..8]);
    assert!(
        bytes.ends_with(b"%%EOF\n"),
        "trailer {:?}",
        &bytes[bytes.len() - 8..]
    );
    let _ = std::fs::remove_file(&out);
}

#[test]
fn converts_reused_transparent_gif_once() {
    use std::io::Write;
    let Some(font) = common::font_path() else {
        return;
    };
    let dir = std::env::temp_dir();
    let src = dir.join(format!("ream-gif-{}.docx", std::process::id()));
    let out = dir.join(format!("ream-gif-{}.pdf", std::process::id()));
    let doc = br#"<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main" xmlns:wp="http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><w:body><w:p><w:r><w:drawing><wp:inline><wp:extent cx="914400" cy="914400"/><a:graphic><a:graphicData><a:blip r:embed="rId1"/></a:graphicData></a:graphic></wp:inline></w:drawing></w:r></w:p><w:sectPr><w:headerReference w:type="default" r:id="rId2"/></w:sectPr></w:body></w:document>"#;
    let rels = br#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/image" Target="media/test.gif"/><Relationship Id="rId2" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/header" Target="header1.xml"/></Relationships>"#;
    let header = br#"<w:hdr xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main" xmlns:wp="http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><w:p><w:r><w:drawing><wp:inline><wp:extent cx="914400" cy="914400"/><a:graphic><a:graphicData><a:blip r:embed="rId7"/></a:graphicData></a:graphic></wp:inline></w:drawing></w:r></w:p></w:hdr>"#;
    let header_rels = br#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId7" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/image" Target="media/test.gif"/></Relationships>"#;
    // GIF89a, 2x1, red and transparent black pixels, clear/literal/clear/literal/end codes.
    let gif: &[u8] = &[
        71, 73, 70, 56, 57, 97, 2, 0, 1, 0, 0x80, 0, 0, 0, 0, 0, 255, 0, 0, 0x21, 0xf9, 4, 1, 0, 0,
        0, 0, 0x2c, 0, 0, 0, 0, 2, 0, 1, 0, 0, 2, 2, 0x0c, 0x51, 0, 0x3b,
    ];
    let write_package = |path: &Path, image: &[u8]| {
        let mut z = zip::ZipWriter::new(std::fs::File::create(path).unwrap());
        for (name, bytes) in [
            ("word/document.xml", doc.as_slice()),
            ("word/_rels/document.xml.rels", rels.as_slice()),
            ("word/header1.xml", header.as_slice()),
            ("word/_rels/header1.xml.rels", header_rels.as_slice()),
            ("word/media/test.gif", image),
        ] {
            z.start_file(name, zip::write::SimpleFileOptions::default())
                .unwrap();
            z.write_all(bytes).unwrap();
        }
        z.finish().unwrap();
    };
    write_package(&src, gif);
    let parsed = ream_core::parse_file(&src).expect("parse reused media");
    assert_eq!(parsed.media.len(), 1);
    let result = ream_core::convert(&src, &out, &font, 10.5, true);
    let pdf = std::fs::read(&out);
    std::fs::remove_file(&src).unwrap();
    let _ = std::fs::remove_file(&out);
    let stats = result.expect("convert GIF");
    let pdf = pdf.expect("image PDF");
    assert_eq!(stats.images, 2);
    assert_eq!(stats.skipped_images, 0);
    assert_eq!(
        pdf.windows(b"/Subtype /Image".len())
            .filter(|x| *x == b"/Subtype /Image")
            .count(),
        2,
        "one RGB object and one alpha mask"
    );
    assert!(pdf.windows(b"/SMask".len()).any(|x| x == b"/SMask"));
    // A valid GIF signature and logical screen with missing image data is
    // recognized at parse but cannot decode. Both placements must be reported.
    write_package(&src, &gif[..13]);
    let bad = ream_core::convert(&src, &out, &font, 10.5, true);
    std::fs::remove_file(&src).unwrap();
    let _ = std::fs::remove_file(&out);
    let bad = bad.expect("partial PDF with diagnostics");
    assert_eq!(bad.images, 0);
    assert_eq!(bad.skipped_images, 2);
    assert!(bad.has_known_omissions());
}
