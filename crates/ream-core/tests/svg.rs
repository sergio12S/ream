//! End-to-end native SVG and embedded raster fallback coverage.
mod common;
use std::io::Write;
use std::path::Path;

const SVG: &[u8]=br##"<svg xmlns="http://www.w3.org/2000/svg" width="100" height="50" viewBox="0 0 100 50"><rect width="100" height="50" fill="#ff0000"/><path d="M10 10 L90 10 L90 40 Z" fill="#00ff00"/><circle cx="50" cy="25" r="10" fill="blue"/></svg>"##;
const UNSUPPORTED: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg"><script/></svg>"#;
const PNG: &[u8] = &[
    137, 80, 78, 71, 13, 10, 26, 10, 0, 0, 0, 13, 73, 72, 68, 82, 0, 0, 0, 2, 0, 0, 0, 1, 8, 2, 0,
    0, 0, 123, 64, 232, 221, 0, 0, 0, 15, 73, 68, 65, 84, 120, 156, 99, 248, 207, 192, 192, 240,
    159, 1, 0, 7, 255, 1, 255, 1, 127, 137, 167, 0, 0, 0, 0, 73, 69, 78, 68, 174, 66, 96, 130,
];

fn package(out: &Path, svg: &[u8], fallback: bool) {
    let blip = if fallback {
        r#"<a:blip r:embed="rIdPng"><a:extLst><a:ext uri="{96DAC541-7B7A-43D3-8B79-0288C46B8834}"><asvg:svgBlip r:embed="rIdSvg"/></a:ext></a:extLst></a:blip>"#
    } else {
        r#"<a:blip r:embed="rIdSvg"/>"#
    };
    let drawing = format!(
        r#"<w:r><w:drawing><wp:inline><wp:extent cx="1270000" cy="635000"/><a:graphic><a:graphicData>{blip}</a:graphicData></a:graphic></wp:inline></w:drawing></w:r>"#
    );
    let doc = format!(
        r#"<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main" xmlns:wp="http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" xmlns:asvg="http://schemas.microsoft.com/office/drawing/2016/SVG/main"><w:body><w:p>{drawing}{drawing}</w:p><w:sectPr><w:pgSz w:w="12240" w:h="15840"/></w:sectPr></w:body></w:document>"#
    );
    let rels=br#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rIdSvg" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/image" Target="media/vector.svg"/><Relationship Id="rIdPng" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/image" Target="media/fallback.png"/></Relationships>"#;
    let mut z = zip::ZipWriter::new(std::fs::File::create(out).unwrap());
    for (name, bytes) in [
        ("word/document.xml", doc.as_bytes()),
        ("word/_rels/document.xml.rels", rels),
        ("word/media/vector.svg", svg),
        ("word/media/fallback.png", PNG),
    ] {
        z.start_file(name, zip::write::SimpleFileOptions::default())
            .unwrap();
        z.write_all(bytes).unwrap();
    }
    z.finish().unwrap();
}
fn count(bytes: &[u8], needle: &[u8]) -> usize {
    bytes.windows(needle.len()).filter(|s| *s == needle).count()
}
#[test]
fn svg_forms_deduplicate_and_office_preview_fallback_is_atomic() {
    let Some(font) = common::font_path() else {
        return;
    };
    let base = std::env::temp_dir().join(format!("ream-svg-{}", std::process::id()));
    let doc = base.with_extension("docx");
    let pdf = base.with_extension("pdf");
    for (svg, fallback, forms, images, skipped) in [
        (SVG, false, 1, 0, 0),
        (SVG, true, 1, 0, 0),
        (UNSUPPORTED, true, 0, 1, 0),
        (UNSUPPORTED, false, 0, 0, 2),
    ] {
        package(&doc, svg, fallback);
        let st = ream_core::convert(&doc, &pdf, &font, 10.5, true).unwrap();
        let data = std::fs::read(&pdf).unwrap();
        assert_eq!(count(&data, b"/Subtype /Form"), forms);
        assert_eq!(
            count(&data, b"/Subtype /Image"),
            images,
            "fallback={fallback}, svg={:?}",
            String::from_utf8_lossy(svg)
        );
        assert_eq!(st.skipped_images, skipped);
        assert_eq!(st.has_known_omissions(), skipped > 0);
        if forms == 1 {
            assert_eq!(count(&data, b"/BBox [0 0 1 1]"), 1);
            assert_eq!(st.images, 2);
        }
    }
    std::fs::remove_file(&doc).unwrap();
    std::fs::remove_file(&pdf).unwrap();
}

#[test]
fn embedded_svg_linear_gradient_shading_and_atomic_fallback() {
    let Some(font) = common::font_path() else {
        return;
    };
    let supported=br##"<svg width="100" height="50"><rect width="100" height="50" fill="url(#g)"/><defs><linearGradient id="g"><stop offset="0" stop-color="red"/><stop offset=".4" stop-color="green"/><stop offset="1" stop-color="blue"/></linearGradient></defs></svg>"##.as_slice();
    let rejected=br##"<svg><defs><linearGradient id="g" href="#g"><stop offset="0"/></linearGradient></defs><rect width="10" height="10" fill="url(#g)"/></svg>"##.as_slice();
    let base = std::env::temp_dir().join(format!("ream-svg-grad-{}", std::process::id()));
    let doc = base.with_extension("docx");
    let pdf = base.with_extension("pdf");
    for (svg, fallback, forms, images, skipped) in [
        (supported, true, 1, 0, 0),
        (rejected, true, 0, 1, 0),
        (rejected, false, 0, 0, 2),
    ] {
        package(&doc, svg, fallback);
        let st = ream_core::convert(&doc, &pdf, &font, 10.5, true).unwrap();
        let data = std::fs::read(&pdf).unwrap();
        assert_eq!(count(&data, b"/Subtype /Form"), forms);
        assert_eq!(count(&data, b"/Subtype /Image"), images);
        assert_eq!(count(&data, b"/ShadingType 2"), forms);
        assert_eq!(count(&data, b"/FunctionType 3"), forms);
        assert_eq!(st.skipped_images, skipped);
        assert_eq!(st.has_known_omissions(), skipped > 0);
    }
    std::fs::remove_file(doc).unwrap();
    std::fs::remove_file(pdf).unwrap();
}

#[test]
fn embedded_svg_radial_gradient_shading_and_atomic_fallback() {
    let Some(font) = common::font_path() else {
        return;
    };
    let supported=br##"<svg width="100" height="50"><rect width="100" height="50" fill="url(#g)"/><defs><radialGradient id="g" fx=".4" fy=".4"><stop offset="0" stop-color="red"/><stop offset=".4" stop-color="green"/><stop offset="1" stop-color="blue"/></radialGradient></defs></svg>"##.as_slice();
    let rejected=br##"<svg><defs><radialGradient id="g" href="#g"><stop offset="0"/></radialGradient></defs><rect width="10" height="10" fill="url(#g)"/></svg>"##.as_slice();
    let base = std::env::temp_dir().join(format!("ream-svg-radial-{}", std::process::id()));
    let doc = base.with_extension("docx");
    let pdf = base.with_extension("pdf");
    for (svg, fallback, forms, images, skipped) in [
        (supported, true, 1, 0, 0),
        (rejected, true, 0, 1, 0),
        (rejected, false, 0, 0, 2),
    ] {
        package(&doc, svg, fallback);
        let st = ream_core::convert(&doc, &pdf, &font, 10.5, true).unwrap();
        let data = std::fs::read(&pdf).unwrap();
        assert_eq!(count(&data, b"/Subtype /Form"), forms);
        assert_eq!(count(&data, b"/Subtype /Image"), images);
        assert_eq!(count(&data, b"/ShadingType 3"), forms);
        assert_eq!(st.skipped_images, skipped);
        assert_eq!(st.has_known_omissions(), skipped > 0);
    }
    std::fs::remove_file(&doc).unwrap();
    std::fs::remove_file(&pdf).unwrap();
}

#[test]
fn embedded_svg_native_clip_and_strict_atomic_rejection() {
    let Some(font) = common::font_path() else {
        return;
    };
    let supported=br##"<svg width="100" height="50"><g clip-path="url(#c)"><rect width="100" height="50" fill="blue"/></g><defs><clipPath id="c"><circle cx="50" cy="25" r="20"/></clipPath></defs></svg>"##.as_slice();
    let rejected=br##"<svg><defs><clipPath id="c"><rect width="1" height="1"/><circle r="1"/></clipPath></defs><rect width="10" height="10" clip-path="url(#c)"/></svg>"##.as_slice();
    let base = std::env::temp_dir().join(format!("ream-svg-clip-{}", std::process::id()));
    let doc = base.with_extension("docx");
    let pdf = base.with_extension("pdf");
    for (svg, fallback, forms, images, skipped) in [
        (supported, true, 1, 0, 0),
        (rejected, true, 0, 1, 0),
        (rejected, false, 0, 0, 2),
    ] {
        package(&doc, svg, fallback);
        let st = ream_core::convert(&doc, &pdf, &font, 10.5, true).unwrap();
        let data = std::fs::read(&pdf).unwrap();
        assert_eq!(count(&data, b"/Subtype /Form"), forms);
        assert_eq!(count(&data, b"/Subtype /Image"), images);
        assert_eq!(st.skipped_images, skipped);
        assert_eq!(st.has_known_omissions(), skipped > 0);
    }
    std::fs::remove_file(&doc).unwrap();
    std::fs::remove_file(&pdf).unwrap();
}

#[test]
fn embedded_svg_local_use_native_and_rejected_external_reference() {
    let Some(font) = common::font_path() else {
        return;
    };
    let supported=br##"<svg width="100" height="50" xmlns:xlink="http://www.w3.org/1999/xlink"><use xlink:href="#p" x="10" y="10" width="100%" height="100%" fill="red"/><use href="#p" x="50" y="10" fill="blue"/><defs><rect id="p" width="30" height="30"/></defs></svg>"##.as_slice();
    let rejected = br##"<svg><use href="https://example.invalid/a.svg#p"/></svg>"##.as_slice();
    let base = std::env::temp_dir().join(format!("ream-svg-use-{}", std::process::id()));
    let doc = base.with_extension("docx");
    let pdf = base.with_extension("pdf");
    for (svg, fallback, forms, images, skipped) in [
        (supported, true, 1, 0, 0),
        (rejected, true, 0, 1, 0),
        (rejected, false, 0, 0, 2),
    ] {
        package(&doc, svg, fallback);
        let st = ream_core::convert(&doc, &pdf, &font, 10.5, true).unwrap();
        let data = std::fs::read(&pdf).unwrap();
        assert_eq!(count(&data, b"/Subtype /Form"), forms);
        assert_eq!(count(&data, b"/Subtype /Image"), images);
        assert_eq!(st.skipped_images, skipped);
        assert_eq!(st.has_known_omissions(), skipped > 0);
    }
    std::fs::remove_file(&doc).unwrap();
    std::fs::remove_file(&pdf).unwrap();
}
