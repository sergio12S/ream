//! Concurrent `convert` calls share process font buffers; outputs must match serial bytes.

mod common;

use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

fn test_font() -> Option<PathBuf> {
    if let Some(p) = common::font_path() {
        return Some(p);
    }
    [
        r"C:\Windows\Fonts\arial.ttf",
        "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
        "/usr/share/fonts/truetype/liberation/LiberationSans-Regular.ttf",
        "/System/Library/Fonts/Supplemental/Arial.ttf",
    ]
    .iter()
    .map(PathBuf::from)
    .find(|p| p.is_file())
}

fn write_docx(path: &Path, body: &str) {
    let mut zip = zip::ZipWriter::new(std::fs::File::create(path).unwrap());
    let opts = zip::write::SimpleFileOptions::default();
    let doc = format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body>{body}<w:sectPr><w:pgSz w:w="11906" w:h="16838"/></w:sectPr></w:body></w:document>"#
    );
    for (name, data) in [
        (
            "[Content_Types].xml",
            r#"<?xml version="1.0" encoding="UTF-8"?><Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/></Types>"#,
        ),
        (
            "_rels/.rels",
            r#"<?xml version="1.0" encoding="UTF-8"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="word/document.xml"/></Relationships>"#,
        ),
        ("word/document.xml", &doc),
    ] {
        zip.start_file(name, opts).unwrap();
        zip.write_all(data.as_bytes()).unwrap();
    }
    zip.finish().unwrap();
}

fn convert_one(src: &Path, dst: &Path, font: &Path) {
    ream_core::convert(src, dst, font, 10.5, false).expect("convert");
}

#[test]
fn parallel_convert_matches_serial_byte_for_byte() {
    let Some(font) = test_font() else {
        return;
    };
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let root = std::env::temp_dir().join(format!("ream-par-{}-{stamp}", std::process::id()));
    std::fs::create_dir_all(&root).unwrap();

    let inputs: Vec<PathBuf> = (0..6)
        .map(|i| {
            let body = format!(
                "<w:p><w:pPr><w:spacing w:before=\"{b}\" w:after=\"60\"/></w:pPr><w:r><w:rPr><w:rFonts w:ascii=\"Times New Roman\" w:eastAsia=\"宋体\"/><w:b/><w:sz w:val=\"{sz}\"/></w:rPr><w:t>Run {i} bold mixed 文本与拉丁混排 αβγ</w:t></w:r></w:p><w:p><w:r><w:rPr><w:rFonts w:ascii=\"Arial\"/><w:i/><w:color w:val=\"204080\"/></w:rPr><w:t>Italic line {i} 日本語テキスト</w:t></w:r></w:p>",
                b = 120 + i * 30,
                sz = 20 + i as u32 * 4,
            );
            let p = root.join(format!("doc{i}.docx"));
            write_docx(&p, &body);
            p
        })
        .collect();

    // Cold serial pass populates the process font caches for the first time.
    let cold: Vec<Vec<u8>> = inputs
        .iter()
        .enumerate()
        .map(|(i, src)| {
            let out = root.join(format!("cold{i}.pdf"));
            convert_one(src, &out, &font);
            std::fs::read(out).unwrap()
        })
        .collect();

    // Warm serial pass must match cold bytes exactly (no cache-induced slot drift).
    let warm: Vec<Vec<u8>> = inputs
        .iter()
        .enumerate()
        .map(|(i, src)| {
            let out = root.join(format!("warm{i}.pdf"));
            convert_one(src, &out, &font);
            std::fs::read(out).unwrap()
        })
        .collect();
    assert_eq!(cold, warm, "warm font cache changed output bytes");

    let next = AtomicUsize::new(0);
    let par: Vec<Vec<u8>> = std::thread::scope(|s| {
        let handles: Vec<_> = (0..4)
            .map(|_| {
                let inputs = &inputs;
                let font = &font;
                let root = &root;
                let next = &next;
                s.spawn(move || {
                    let mut found = Vec::new();
                    loop {
                        let i = next.fetch_add(1, Ordering::Relaxed);
                        if i >= inputs.len() {
                            break;
                        }
                        let out = root.join(format!("par{i}.pdf"));
                        convert_one(&inputs[i], &out, font);
                        found.push((i, std::fs::read(out).unwrap()));
                    }
                    found
                })
            })
            .collect();
        let mut all = Vec::new();
        for h in handles {
            all.extend(h.join().unwrap());
        }
        all.sort_by_key(|(i, _)| *i);
        all.into_iter().map(|(_, b)| b).collect()
    });
    assert_eq!(par.len(), cold.len());
    assert_eq!(par, cold, "parallel outputs differ from serial outputs");

    let _ = std::fs::remove_dir_all(&root);
}
