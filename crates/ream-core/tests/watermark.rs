//! VML text watermarks anchored in header/footer parts.

mod common;

use std::collections::HashMap;

use ream_core::doc::{parse_document_with_links, parse_text_watermarks};
use ream_core::font::FontSet;
use ream_core::layout::{layout, Layout};
use ream_core::model::Doc;
use ream_core::styles::StyleTable;
use ream_core::theme::Theme;

const BODY: &str = r#"<?xml version="1.0"?><w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body><w:p><w:r><w:t>Body</w:t></w:r></w:p><w:sectPr><w:pgSz w:w="11906" w:h="16838"/><w:pgMar w:top="1440" w:right="1440" w:bottom="1440" w:left="1440" w:header="720" w:footer="720" w:gutter="0"/></w:sectPr></w:body></w:document>"#;

fn header_xml(shape: &str) -> String {
    format!(
        r#"<?xml version="1.0"?><w:hdr xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main" xmlns:v="urn:schemas-microsoft-com:vml" xmlns:w10="urn:schemas-microsoft-com:office:word"><w:p><w:pPr><w:spacing w:after="0"/></w:pPr><w:r><w:pict>{shape}</w:pict></w:r></w:p></w:hdr>"#
    )
}

fn modern_shape() -> &'static str {
    r##"<v:shape type="#_x0000_t136" style="position:absolute;left:0;margin-left:0;margin-top:0;width:415.3pt;height:103.8pt;rotation:315;z-index:-251654144;mso-position-horizontal:center;mso-position-horizontal-relative:margin;mso-position-vertical:center;mso-position-vertical-relative:margin" fillcolor="silver" stroked="f"><v:fill opacity=".5"/><v:textpath style="font-family:&quot;Calibri&quot;;font-size:1pt" trim="t" fitpath="t" string="DRAFT"/></v:shape>"##
}

fn classic_shape() -> &'static str {
    r##"<v:shape type="#_x0000_t136" style="position:absolute;margin-left:0;margin-top:0;width:415.3pt;height:103.8pt;rotation:315;z-index:-251654144;mso-position-horizontal:center;mso-position-horizontal-relative:margin;mso-position-vertical:center;mso-position-vertical-relative:margin" fillcolor="silver" stroked="f"><v:fill opacity=".5"/><v:textpath style="font-family:&quot;Calibri&quot;;font-size:1pt" string="DRAFT"/></v:shape>"##
}

fn run_with(shape: &str) -> Layout {
    let Some(font) = common::font_path() else {
        panic!("no system font");
    };
    let styles = StyleTable::default();
    let theme = Theme::default();
    let hx = header_xml(shape);
    let mut doc: Doc =
        parse_document_with_links(BODY, &styles, &theme, &HashMap::new(), &HashMap::new());
    let mut h = Box::new(parse_document_with_links(
        &hx,
        &styles,
        &theme,
        &HashMap::new(),
        &HashMap::new(),
    ));
    h.watermarks = parse_text_watermarks(&hx);
    doc.headers.push(h);
    doc.sections[0].header_slot[0] = Some(0);
    let set = FontSet::new(&font).expect("font set");
    layout(&doc, &set, &HashMap::new(), 10.5, &HashMap::new()).0
}

#[test]
fn parses_vml_textpath_geometry_and_fill() {
    let shapes = parse_text_watermarks(&header_xml(modern_shape()));
    assert_eq!(shapes.len(), 1);
    let w = &shapes[0];
    assert_eq!(w.text, "DRAFT");
    assert_eq!(w.font.as_deref(), Some("Calibri"));
    assert!((w.width - 415.3).abs() < 1e-3);
    assert!((w.height - 103.8).abs() < 1e-3);
    assert!((w.rotation - 315.0).abs() < 1e-3);
    assert_eq!(w.color, 0xC0C0C0);
    assert!((w.alpha - 0.5).abs() < 1e-3);
    assert!(w.fit_path);
    assert!(!w.page_x && !w.page_y);

    let classic = parse_text_watermarks(&header_xml(classic_shape()));
    assert_eq!(classic.len(), 1);
    assert!(!classic[0].fit_path);
    assert_eq!(classic[0].text, "DRAFT");
}

#[test]
fn modern_fitpath_stretches_glyphs_to_fill_shape_box() {
    let lay = run_with(modern_shape());
    assert_eq!(lay.pages.len(), 1);
    let marks = &lay.pages[0].marks;
    assert_eq!(marks.len(), 1);
    let m = &marks[0];
    let text: String = m.glyphs.iter().map(|g| g.ch).collect();
    assert_eq!(text, "DRAFT");
    // 315 degrees clockwise becomes 45 degrees counter-clockwise in PDF page space.
    assert!((m.rotation - 45.0).abs() < 1e-3);
    assert_eq!(m.color, 0xC0C0C0);
    assert!((m.alpha - 0.5).abs() < 1e-3);
    // Fitting cap-height ink into the box makes the em larger than the box height.
    assert!(m.size > 103.8, "em size {}", m.size);
    assert!(
        m.hscale > 0.0 && m.hscale.is_finite(),
        "hscale {}",
        m.hscale
    );
    // Centered on the margin box: baseline origin stays near the page center even after rotation.
    let cx = 72.0 + (595.32 - 144.0) / 2.0;
    let cy = 72.0 + (841.92 - 144.0) / 2.0;
    assert!((m.x - cx).abs() < 80.0, "x {} vs {}", m.x, cx);
    assert!((m.y - cy).abs() < 80.0, "y {} vs {}", m.y, cy);
}

#[test]
fn classic_textpath_uses_shape_height_as_font_size_and_fills_advance_width() {
    let lay = run_with(classic_shape());
    let m = &lay.pages[0].marks[0];
    assert!((m.size - 103.8).abs() < 0.02, "em size {}", m.size);
    // The advance width fits the 415.3 pt box: line span times horizontal scale equals shape width.
    let first = &m.glyphs[0];
    let last = m.glyphs.last().unwrap();
    let span = last.x + last.adv - first.x;
    assert!(
        (span * m.hscale - 415.3).abs() < 0.05,
        "span {} hscale {} => {}",
        span,
        m.hscale,
        span * m.hscale
    );
    let text: String = m.glyphs.iter().map(|g| g.ch).collect();
    assert_eq!(text, "DRAFT");
}
