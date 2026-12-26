//! End-to-end native placeable WMF and strict unknown record reporting.
mod common;
use std::{io::Write, path::Path};

fn record(typ: u16, p: &[u16]) -> Vec<u8> {
    let mut out = (3 + p.len() as u32).to_le_bytes().to_vec();
    out.extend_from_slice(&typ.to_le_bytes());
    for n in p {
        out.extend_from_slice(&n.to_le_bytes());
    }
    out
}
fn fixture(extra: bool) -> Vec<u8> {
    let mut records = vec![
        record(0x0103, &[8]),
        record(0x020b, &[10, 20]),
        record(0x020c, &[100, 200]),
        record(0x02fa, &[0, 3, 0, 0xff, 0]),
        record(0x02fc, &[0, 0xff00, 0, 0]),
        record(0x012d, &[0]),
        record(0x012d, &[1]),
        record(0x041b, &[50, 100, 20, 30]),
        record(0x0418, &[90, 150, 30, 60]),
    ];
    if extra {
        records.push(record(0x0626, &[]));
    } // unknown escape, never executed
    let mut out = 0x9ac6cdd7u32.to_le_bytes().to_vec();
    for n in [0u16, 20, 10, 220, 110, 100, 0, 0] {
        out.extend_from_slice(&n.to_le_bytes());
    }
    let check = out
        .as_chunks::<2>()
        .0
        .iter()
        .fold(0, |a, b| a ^ u16::from_le_bytes(*b));
    out.extend_from_slice(&check.to_le_bytes());
    assert_eq!(out.len(), 22);
    let end = record(0, &[]);
    let n = 18 + end.len() + records.iter().map(Vec::len).sum::<usize>();
    let max = records.iter().map(|r| r.len() / 2).max().unwrap_or(3);
    for v in [1u16, 9, 0x300] {
        out.extend_from_slice(&v.to_le_bytes());
    }
    out.extend_from_slice(&(n as u32 / 2).to_le_bytes());
    out.extend_from_slice(&4u16.to_le_bytes());
    out.extend_from_slice(&(max as u32).to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    for r in records {
        out.extend_from_slice(&r);
    }
    out.extend_from_slice(&end);
    out
}
fn docx(path: &Path, wmf: &[u8]) {
    let doc=br#"<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main" xmlns:wp="http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><w:body><w:p><w:r><w:drawing><wp:inline><wp:extent cx="1270000" cy="635000"/><a:graphic><a:graphicData><a:blip r:embed="rIdWmf"/></a:graphicData></a:graphic></wp:inline></w:drawing></w:r><w:r><w:drawing><wp:inline><wp:extent cx="1270000" cy="635000"/><a:graphic><a:graphicData><a:blip r:embed="rIdWmf"/></a:graphicData></a:graphic></wp:inline></w:drawing></w:r></w:p><w:sectPr><w:pgSz w:w="12240" w:h="15840"/></w:sectPr></w:body></w:document>"#;
    let rel=br#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rIdWmf" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/image" Target="media/vector.wmf"/></Relationships>"#;
    let mut z = zip::ZipWriter::new(std::fs::File::create(path).unwrap());
    for (name, b) in [
        ("word/document.xml", doc.as_slice()),
        ("word/_rels/document.xml.rels", rel.as_slice()),
        ("word/media/vector.wmf", wmf),
    ] {
        z.start_file(name, zip::write::SimpleFileOptions::default())
            .unwrap();
        z.write_all(b).unwrap();
    }
    z.finish().unwrap();
}
fn count(b: &[u8], s: &[u8]) -> usize {
    b.windows(s.len()).filter(|p| *p == s).count()
}
#[test]
fn embedded_placeable_wmf_native_reuse_and_strict_escape_rejection() {
    let Some(font) = common::font_path() else {
        return;
    };
    let base = std::env::temp_dir().join(format!("ream-wmf-{}", std::process::id()));
    let src = base.with_extension("docx");
    let out = base.with_extension("pdf");
    for extra in [false, true] {
        docx(&src, &fixture(extra));
        let st = ream_core::convert(&src, &out, &font, 10.5, true).unwrap();
        let b = std::fs::read(&out).unwrap();
        assert_eq!(count(&b, b"/Subtype /Form"), usize::from(!extra));
        assert_eq!(count(&b, b"/Subtype /Image"), 0);
        assert_eq!(st.skipped_images, if extra { 2 } else { 0 });
        assert_eq!(st.images, if extra { 0 } else { 2 });
        assert_eq!(st.has_known_omissions(), extra);
    }
    std::fs::remove_file(src).unwrap();
    std::fs::remove_file(out).unwrap();
}
