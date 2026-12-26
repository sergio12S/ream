//! Bold/italic decoration rules, PDF font metadata, and subset resource pruning.

mod common;

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::io::Write;
use std::path::Path;

use ream_core::font::FontSet;
use ream_core::layout::{layout, DEC_BOLD, DEC_ITALIC};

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

fn write_docx(path: &Path, body: &str) -> zip::result::ZipResult<()> {
    let document = format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body>{body}</w:body></w:document>"#
    );
    let mut zip = zip::ZipWriter::new(std::fs::File::create(path)?);
    let opts = zip::write::SimpleFileOptions::default();
    for (name, data) in [
        ("[Content_Types].xml", CONTENT_TYPES),
        ("_rels/.rels", ROOT_RELS),
        ("word/document.xml", &document),
    ] {
        zip.start_file(name, opts)?;
        zip.write_all(data.as_bytes())?;
    }
    zip.finish()?;
    Ok(())
}

/// Concatenated decompressed page content streams of a Ream PDF.
fn page_streams(pdf: &[u8]) -> String {
    let mut out = String::new();
    let marker = b"/Filter /FlateDecode >>\nstream\n";
    let mut pos = 0;
    while let Some(rel) = find_subslice(&pdf[pos..], marker) {
        let start = pos + rel + marker.len();
        let end_rel = find_subslice(&pdf[start..], b"\nendstream").expect("endstream");
        let end = start + end_rel;
        if let Ok(raw) = miniz_oxide::inflate::decompress_to_vec_zlib(&pdf[start..end]) {
            let s = String::from_utf8_lossy(&raw);
            if s.contains(" Tf") {
                out.push_str(&s);
                out.push('\n');
            }
        }
        pos = end + b"\nendstream".len();
    }
    out
}

fn find_subslice(hay: &[u8], needle: &[u8]) -> Option<usize> {
    hay.windows(needle.len()).position(|w| w == needle)
}

fn subsets_for(layout: &ream_core::layout::Layout, set: &FontSet) -> Vec<ream_core::pdf::Subset> {
    let mut used: Vec<BTreeSet<u16>> = vec![BTreeSet::new(); set.len()];
    for page in &layout.pages {
        for line in &page.lines {
            for g in &line.glyphs {
                if let Some(u) = used.get_mut(g.slot as usize) {
                    u.insert(g.gid);
                }
            }
        }
    }
    used.iter()
        .enumerate()
        .map(|(k, gids)| match set.face(k) {
            Some(face) => ream_core::subset::subset(&face, face.units_per_em(), gids)
                .expect("test face permits subset outline embedding"),
            None => (Vec::new(), BTreeMap::new()),
        })
        .collect()
}

#[test]
fn synthetic_bold_uses_size_over_35_stroke_and_italic_uses_shear() {
    let Some(font) = common::font_path() else {
        return;
    };
    let dir = std::env::temp_dir().join("ream-synth-style");
    std::fs::create_dir_all(&dir).expect("temp dir");
    let docx = dir.join("synth.docx");
    let pdf_path = dir.join("synth.pdf");
    write_docx(
        &docx,
        r#"<w:p><w:r><w:rPr><w:b/><w:sz w:val="22"/></w:rPr><w:t>bold text</w:t></w:r><w:r><w:rPr><w:i/><w:sz w:val="22"/></w:rPr><w:t>italic text</w:t></w:r></w:p>"#,
    )
    .expect("docx");

    // No `prefetch_variants`: every run uses slot 0 outlines and synthetic decoration flags.
    let parsed = ream_core::parse_file(&docx).expect("parse");
    let set = FontSet::new(&font).expect("font set");
    let (lay, _) = layout(&parsed.doc, &set, &HashMap::new(), 10.5, &HashMap::new());
    let subsets = subsets_for(&lay, &set);
    ream_core::pdf::write_pdf(&lay, &set, &subsets, &parsed.media, &pdf_path).expect("pdf");

    let bytes = std::fs::read(&pdf_path).expect("read pdf");
    let streams = page_streams(&bytes);
    assert!(
        streams.contains("2 Tr"),
        "synthetic bold sets fill+stroke mode"
    );
    assert!(
        streams.contains("0.3143 w"),
        "11 pt bold uses 11/35 = 0.3143 pt stroke width, streams: {}",
        &streams[..streams.len().min(600)]
    );
    assert!(
        streams.contains("1 0 0.210 1"),
        "synthetic italic applies 0.21 shear"
    );
    // PostScript name carries a deterministic six-letter subset prefix and no space.
    let has_tag = bytes
        .windows(8)
        .any(|w| w[0] == b'/' && w[1..7].iter().all(|b| b.is_ascii_uppercase()) && w[7] == b'+');
    assert!(has_tag, "BaseFont uses six-letter subset tag");

    let _ = std::fs::remove_file(&docx);
    let _ = std::fs::remove_file(&pdf_path);
}

#[test]
fn real_variant_slots_never_keep_synthetic_flags() {
    let Some(font) = common::font_path() else {
        return;
    };
    let xml = r#"<?xml version="1.0"?><w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body>
      <w:p><w:r><w:rPr><w:b/></w:rPr><w:t>BoldLatin 123</w:t></w:r><w:r><w:rPr><w:i/></w:rPr><w:t>ItalicLatin 456</w:t></w:r><w:r><w:rPr><w:b/><w:i/></w:rPr><w:t>BothLatin 789</w:t></w:r></w:p>
    </w:body></w:document>"#;
    let styles = ream_core::styles::StyleTable::default();
    let doc = ream_core::doc::parse_document(
        xml,
        &styles,
        &ream_core::theme::Theme::default(),
        &HashMap::new(),
    );
    let mut set = FontSet::new(&font).expect("font set");
    let names = vec![
        "Times New Roman".to_string(),
        "Arial".to_string(),
        "Noto Serif".to_string(),
    ];
    for n in &names {
        set.resolve(n);
    }
    set.prefetch_variants(&names);
    let mut map = HashMap::new();
    for n in &names {
        let slot = set.resolve(n);
        map.insert(n.clone(), slot);
    }
    let (lay, _) = layout(&doc, &set, &map, 10.5, &HashMap::new());

    let mut saw_bold_flag = false;
    for page in &lay.pages {
        for line in &page.lines {
            for g in &line.glyphs {
                let face = set.face(g.slot as usize).expect("glyph face");
                if g.dec & DEC_BOLD != 0 {
                    saw_bold_flag = true;
                    assert!(!face.is_bold(), "stroke applied on an already bold face");
                }
                if g.dec & DEC_ITALIC != 0 {
                    assert!(!face.is_italic(), "shear applied on an already italic face");
                }
            }
        }
    }
    // Without guarantees about which OS font face is slot 0, either real variants or flags fire.
    let used_bold_face = lay
        .pages
        .iter()
        .flat_map(|p| &p.lines)
        .flat_map(|l| &l.glyphs)
        .any(|g| set.face(g.slot as usize).is_some_and(|f| f.is_bold()));
    assert!(
        saw_bold_flag || used_bold_face,
        "bold text must be rendered bold"
    );
}

#[cfg(target_os = "windows")]
#[test]
fn mincho_substitution_uses_serif_and_yahei_not_gothic_outlines() {
    if !Path::new(r"C:\Windows\Fonts\simsun.ttc").is_file()
        || !Path::new(r"C:\Windows\Fonts\msyh.ttc").is_file()
    {
        return;
    }
    let Some(font) = common::font_path() else {
        return;
    };
    let dir = std::env::temp_dir().join("ream-mincho-sub");
    std::fs::create_dir_all(&dir).expect("temp dir");
    let docx = dir.join("mincho.docx");
    let pdf_path = dir.join("mincho.pdf");
    write_docx(
        &docx,
        r#"<w:p><w:r><w:rPr><w:rFonts w:ascii="MS Mincho" w:hAnsi="MS Mincho" w:eastAsia="MS Mincho"/></w:rPr><w:t>第页共规</w:t></w:r></w:p>"#,
    )
    .expect("docx");
    ream_core::convert(&docx, &pdf_path, &font, 10.5, false).expect("convert");
    let bytes = std::fs::read(&pdf_path).expect("read pdf");
    let raw = String::from_utf8_lossy(&bytes);
    assert!(
        raw.contains("SimSun"),
        "JIS kanji use SimSun serif outlines"
    );
    assert!(
        raw.contains("MicrosoftYaHei"),
        "non-JIS Han characters use Microsoft YaHei fallback"
    );
    assert!(
        !raw.contains("MSGothic") && !raw.contains("MS-Gothic"),
        "coverage oracle font must not be embedded or referenced in the PDF"
    );

    let _ = std::fs::remove_file(&docx);
    let _ = std::fs::remove_file(&pdf_path);
}
