//! Minimal EMF fixture generated from known record types (no OS metafile replay).
mod common;
use std::{io::Write, path::Path};

fn record(typ: u32, p: &[i32]) -> Vec<u8> {
    let mut out = typ.to_le_bytes().to_vec();
    out.extend_from_slice(&(8 + 4 * p.len() as u32).to_le_bytes());
    for n in p {
        out.extend_from_slice(&n.to_le_bytes());
    }
    out
}
fn metafile(extra: bool) -> Vec<u8> {
    let mut records = vec![
        record(38, &[1, 0, 3, 0, 0xff]),
        record(39, &[2, 0, 0xff00, 0]),
        record(37, &[1]),
        record(37, &[2]),
        record(43, &[10, 10, 90, 40]),
        record(42, &[20, 5, 80, 45]),
    ];
    if extra {
        records.push(record(70, &[0]));
    } // unsupported comment/EMF+ must reject atomically
    records_to_emf(records)
}
fn records_to_emf(records: Vec<Vec<u8>>) -> Vec<u8> {
    let end = record(14, &[0, 16, 20]);
    let n = records.len() + 2;
    let len = 88 + end.len() + records.iter().map(Vec::len).sum::<usize>();
    let mut h = record(
        1,
        &[
            0, 0, 100, 50, 0, 0, 1000, 500, 0x464d4520, 0x10000, len as i32, n as i32, 4, 0, 0, 0,
            1000, 1000, 100, 100,
        ],
    );
    assert_eq!(h.len(), 88);
    for r in records {
        h.extend_from_slice(&r);
    }
    h.extend_from_slice(&end);
    h
}
fn docx(path: &Path, emf: &[u8]) {
    let doc=br#"<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main" xmlns:wp="http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><w:body><w:p><w:r><w:drawing><wp:inline><wp:extent cx="1270000" cy="635000"/><a:graphic><a:graphicData><a:blip r:embed="rIdEmf"/></a:graphicData></a:graphic></wp:inline></w:drawing></w:r><w:r><w:drawing><wp:inline><wp:extent cx="1270000" cy="635000"/><a:graphic><a:graphicData><a:blip r:embed="rIdEmf"/></a:graphicData></a:graphic></wp:inline></w:drawing></w:r></w:p><w:sectPr><w:pgSz w:w="12240" w:h="15840"/></w:sectPr></w:body></w:document>"#;
    let rel=br#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rIdEmf" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/image" Target="media/vector.emf"/></Relationships>"#;
    let mut z = zip::ZipWriter::new(std::fs::File::create(path).unwrap());
    for (name, b) in [
        ("word/document.xml", doc.as_slice()),
        ("word/_rels/document.xml.rels", rel.as_slice()),
        ("word/media/vector.emf", emf),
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
fn embedded_emf_reuses_native_form_and_unknown_record_reports_omission() {
    let Some(font) = common::font_path() else {
        return;
    };
    let base = std::env::temp_dir().join(format!("ream-emf-{}", std::process::id()));
    let src = base.with_extension("docx");
    let out = base.with_extension("pdf");
    for extra in [false, true] {
        docx(&src, &metafile(extra));
        let st = ream_core::convert(&src, &out, &font, 10.5, true).unwrap();
        let data = std::fs::read(&out).unwrap();
        assert_eq!(count(&data, b"/Subtype /Form"), usize::from(!extra));
        assert_eq!(count(&data, b"/Subtype /Image"), 0);
        assert_eq!(st.skipped_images, if extra { 2 } else { 0 });
        assert_eq!(st.images, if extra { 0 } else { 2 });
        assert_eq!(st.has_known_omissions(), extra);
    }
    std::fs::remove_file(src).unwrap();
    std::fs::remove_file(out).unwrap();
}

#[test]
fn embedded_emf_path_clip_and_dash_native_strict() {
    let Some(font) = common::font_path() else {
        return;
    };
    let base = std::env::temp_dir().join(format!("ream-emf-gdi-{}", std::process::id()));
    let src = base.with_extension("docx");
    let out = base.with_extension("pdf");
    for unsupported in [false, true] {
        let mut r = vec![
            record(33, &[]),
            record(59, &[]),
            record(42, &[1, 1, 99, 49]),
            record(60, &[]),
            record(67, &[5]),
            record(38, &[1, 3, 1, 0, 0xff]),
            record(37, &[1]),
            record(59, &[]),
            record(27, &[10, 10]),
            record(54, &[80, 10]),
            record(54, &[30, 40]),
            record(61, &[]),
            record(60, &[]),
            record(63, &[10, 10, 80, 40]),
            record(34, &[-1]),
            record(43, &[1, 1, 4, 4]),
        ];
        if unsupported {
            r.push(record(66, &[]));
        } // WidenPath not yet implemented.
        docx(&src, &records_to_emf(r));
        let st = ream_core::convert(&src, &out, &font, 10.5, true).unwrap();
        let b = std::fs::read(&out).unwrap();
        assert_eq!(count(&b, b"/Subtype /Form"), usize::from(!unsupported));
        assert_eq!(count(&b, b"/Subtype /Image"), 0);
        assert_eq!(st.skipped_images, if unsupported { 2 } else { 0 });
        assert_eq!(st.has_known_omissions(), unsupported);
    }
    std::fs::remove_file(src).unwrap();
    std::fs::remove_file(out).unwrap();
}

#[test]
fn embedded_emf_legacy_alternate_and_terminal_cleanup_native_only() {
    let Some(font) = common::font_path() else {
        return;
    };
    let base = std::env::temp_dir().join(format!("ream-emf-interop-{}", std::process::id()));
    let src = base.with_extension("docx");
    let pdf = base.with_extension("pdf");
    let mut r = vec![
        record(
            70,
            &[
                44,
                0x43494447,
                0x80000001u32 as i32,
                0x300,
                0,
                0,
                20,
                1,
                2,
                3,
                4,
                5,
            ],
        ),
        record(22, &[0x18]),
        record(48, &[0x8000000fu32 as i32]),
        record(39, &[1, 0, 0xff00, 0]),
        record(37, &[1]),
        record(43, &[10, 10, 90, 40]),
        record(40, &[1]),
    ];
    for rejected in [false, true] {
        if rejected {
            r.push(record(43, &[10, 10, 90, 40]));
        }
        let mut v = records_to_emf(r.clone());
        let sum = v
            .as_chunks::<4>()
            .0
            .iter()
            .fold(0u32, |s, w| s.wrapping_add(u32::from_le_bytes(*w)));
        v[112..116].copy_from_slice(&0u32.wrapping_sub(sum).to_le_bytes());
        docx(&src, &v);
        let st = ream_core::convert(&src, &pdf, &font, 10.5, true).unwrap();
        let data = std::fs::read(&pdf).unwrap();
        assert_eq!(count(&data, b"/Subtype /Form"), usize::from(!rejected));
        assert_eq!(count(&data, b"/Subtype /Image"), 0);
        assert_eq!(st.skipped_images, if rejected { 2 } else { 0 });
        assert_eq!(st.has_known_omissions(), rejected);
    }
    std::fs::remove_file(&src).unwrap();
    std::fs::remove_file(&pdf).unwrap();
}
