//! Word script fallback: symbol/dingbat code points use the symbol face and Thai uses
//! Leelawadee UI even when another named CJK face covers the same character.

mod common;

use std::io::Write;
use std::path::Path;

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

#[cfg(target_os = "windows")]
#[test]
fn symbol_glyph_uses_segoe_ui_symbol_when_a_named_cjk_face_also_covers_it() {
    if !Path::new(r"C:\Windows\Fonts\seguisym.ttf").is_file()
        || !Path::new(r"C:\Windows\Fonts\msgothic.ttc").is_file()
    {
        return;
    }
    let Some(font) = common::font_path() else {
        return;
    };
    let dir = std::env::temp_dir().join("ream-script-fb-symbol");
    std::fs::create_dir_all(&dir).expect("temp dir");
    let docx = dir.join("symbol.docx");
    let pdf_path = dir.join("symbol.pdf");
    // MS Gothic is named first and covers U+2610 itself; the Calibri run still has to draw the
    // checkbox through Segoe UI Symbol, the way Word does.
    write_docx(
        &docx,
        r#"<w:p><w:r><w:rPr><w:rFonts w:ascii="MS Gothic" w:hAnsi="MS Gothic" w:eastAsia="MS Gothic"/></w:rPr><w:t>&#x2612;</w:t></w:r></w:p><w:p><w:r><w:rPr><w:rFonts w:ascii="Calibri" w:hAnsi="Calibri" w:eastAsia="Calibri"/></w:rPr><w:t>&#x2610;</w:t></w:r></w:p>"#,
    )
    .expect("docx");
    ream_core::convert(&docx, &pdf_path, &font, 10.5, false).expect("convert");
    let bytes = std::fs::read(&pdf_path).expect("read pdf");
    let raw = String::from_utf8_lossy(&bytes);
    assert!(
        raw.contains("SegoeUISymbol"),
        "Calibri checkbox falls back to Segoe UI Symbol"
    );
    assert!(
        raw.contains("MS-Gothic") || raw.contains("MSGothic"),
        "explicit MS Gothic run keeps its own face"
    );

    let _ = std::fs::remove_file(&docx);
    let _ = std::fs::remove_file(&pdf_path);
}

#[cfg(target_os = "windows")]
#[test]
fn thai_glyph_uses_leelawadee_ui_when_tahoma_also_covers_it() {
    if !Path::new(r"C:\Windows\Fonts\leelawui.ttf").is_file()
        || !Path::new(r"C:\Windows\Fonts\tahoma.ttf").is_file()
    {
        return;
    }
    let Some(font) = common::font_path() else {
        return;
    };
    let dir = std::env::temp_dir().join("ream-script-fb-thai");
    std::fs::create_dir_all(&dir).expect("temp dir");
    let docx = dir.join("thai.docx");
    let pdf_path = dir.join("thai.pdf");
    // Tahoma is named first and covers Thai; the Calibri run still has to draw Thai through
    // Leelawadee UI, the way Word does.
    write_docx(
        &docx,
        r#"<w:p><w:r><w:rPr><w:rFonts w:ascii="Tahoma" w:hAnsi="Tahoma" w:eastAsia="Tahoma"/></w:rPr><w:t>&#x0E02;</w:t></w:r></w:p><w:p><w:r><w:rPr><w:rFonts w:ascii="Calibri" w:hAnsi="Calibri" w:eastAsia="Calibri"/></w:rPr><w:t>&#x0E01;</w:t></w:r></w:p>"#,
    )
    .expect("docx");
    ream_core::convert(&docx, &pdf_path, &font, 10.5, false).expect("convert");
    let bytes = std::fs::read(&pdf_path).expect("read pdf");
    let raw = String::from_utf8_lossy(&bytes);
    assert!(
        raw.contains("LeelawadeeUI"),
        "Calibri Thai text falls back to Leelawadee UI"
    );
    assert!(raw.contains("Tahoma"), "explicit Tahoma run keeps its face");

    let _ = std::fs::remove_file(&docx);
    let _ = std::fs::remove_file(&pdf_path);
}
