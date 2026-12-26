mod common;

use ream_core::doc::parse_document;
use ream_core::layout::{layout, Layout};
use ream_core::model::{BorderKind, BorderStroke, Doc};
use ream_core::styles::parse_styles;
use ream_core::theme::Theme;
use std::collections::HashMap;
use std::io::Write;
use std::path::Path;

fn table(pr: &str, cell_pr: &str) -> String {
    format!(
        r#"<w:tbl><w:tblPr><w:tblW w:w="4000" w:type="dxa"/><w:tblLayout w:type="fixed"/>{pr}</w:tblPr><w:tblGrid><w:gridCol w:w="4000"/></w:tblGrid><w:tr><w:tc><w:tcPr>{cell_pr}</w:tcPr><w:p><w:pPr><w:spacing w:before="0" w:after="0" w:line="320" w:lineRule="exact"/></w:pPr><w:r><w:t>Cell</w:t></w:r></w:p></w:tc></w:tr></w:tbl>"#
    )
}
fn body(s: &str) -> String {
    format!(
        r#"<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body>{s}</w:body></w:document>"#
    )
}
fn parse(s: &str, styles: &str) -> Doc {
    let t = Theme::default();
    parse_document(&body(s), &parse_styles(styles, &t), &t, &HashMap::new())
}
fn lay(doc: &Doc) -> Option<Layout> {
    let font = common::font_path()?;
    let set = ream_core::font::FontSet::new(&font)?;
    Some(layout(doc, &set, &HashMap::new(), 12., &HashMap::new()).0)
}

#[test]
fn compound_border_layout_bands_are_not_nominal_width() {
    use BorderKind::*;
    let size = 2.;
    for (kind, expected) in [
        (Solid, 2.),
        (Dashed, 2.),
        (Double, 6.),
        (Triple, 10.),
        (ThinThickSmall, 3.5),
        (ThickThinSmall, 3.5),
        (ThinThickThinSmall, 5.),
        (ThinThickMedium, 4.),
        (ThinThickThinMedium, 6.),
        (ThinThickLarge, 4.25),
        (ThinThickThinLarge, 7.),
        (Wave, 3.),
        (DoubleWave, 5.25),
        (DashDotStroked, 3.),
    ] {
        let s = BorderStroke {
            kind,
            width: size,
            color: 0xC00000,
        };
        assert!((s.effective_width() - expected).abs() < 0.01, "{kind:?}");
    }
    let s = BorderStroke {
        kind: ThinThickSmall,
        width: 2.,
        color: 0,
    };
    assert_eq!(s.bands(), ([2., 0.75, 0.75, 0., 0.], 3));
    let s = BorderStroke {
        kind: ThickThinSmall,
        ..s
    };
    assert_eq!(s.bands(), ([0.75, 0.75, 2., 0., 0.], 3));
}

#[test]
fn stroke_color_and_pattern_cascade_and_cell_override() {
    let styles = r#"<w:styles xmlns:w="urn:w">
    <w:style w:type="table" w:styleId="Base"><w:tblPr><w:tblBorders>
    <w:top w:val="dashed" w:sz="8" w:color="CC1111"/><w:bottom w:val="double" w:sz="6" w:color="1122CC"/>
    </w:tblBorders></w:tblPr></w:style>
    <w:style w:type="table" w:styleId="Child"><w:basedOn w:val="Base"/><w:tblPr><w:tblCellMar><w:left w:w="120"/></w:tblCellMar></w:tblPr></w:style></w:styles>"#;
    let d = parse(
        &table(
            r#"<w:tblStyle w:val="Child"/><w:tblBorders><w:right w:val="dotted" w:sz="16" w:color="008040"/></w:tblBorders>"#,
            r#"<w:tcBorders><w:top w:val="single" w:sz="4" w:color="000000"/></w:tcBorders>"#,
        ),
        styles,
    );
    let t = d.tables().next().unwrap();
    assert_eq!(t.edge_width(2), 2.25);
    assert_eq!(t.border_strokes[0].unwrap().kind, BorderKind::Dashed);
    assert_eq!(t.border_strokes[3].unwrap().color, 0x008040);
    assert_eq!(t.row_items[0].cells[0].borders[0], Some(0.5));
    let Some(l) = lay(&d) else { return };
    assert!(!l.pages[0]
        .rects
        .iter()
        .any(|r| r.border_paint.is_some_and(|(s, _)| s.color == 0xCC1111)));
    assert!(l.pages[0].rects.iter().any(|r| r
        .border_paint
        .is_some_and(|(s, _)| s.kind == BorderKind::Double && s.color == 0x1122CC)));
}

#[test]
fn theme_border_color_wins_over_cached_rgb_and_tint_is_applied() {
    let d = parse(
        &table(
            r#"<w:tblBorders><w:top w:val="single" w:sz="8" w:themeColor="accent1" w:color="FF0000"/>
    <w:bottom w:val="single" w:sz="8" w:themeColor="accent1" w:themeTint="80" w:color="FF0000"/>
    <w:left w:val="single" w:sz="8" w:themeColor="accent1" w:themeShade="80" w:color="FF0000"/>
    </w:tblBorders>"#,
            "",
        ),
        "",
    );
    let t = d.tables().next().unwrap();
    assert_eq!(t.border_strokes[0].unwrap().color, 0x4472C4);
    let tint = t.border_strokes[2].unwrap().color;
    let shade = t.border_strokes[1].unwrap().color;
    for (a, b) in [(tint, 0x4472C4), (0x4472C4, shade)] {
        assert!((0..3).all(|i| ((a >> (i * 8)) & 255) > ((b >> (i * 8)) & 255)));
    }
}

#[test]
fn style_compound_total_thickness_budgets_row_space() {
    let make = |kind: &str| {
        let pr = format!(
            r#"<w:tblBorders><w:top w:val="{kind}" w:sz="8" w:color="CC0000"/><w:bottom w:val="{kind}" w:sz="8" w:color="CC0000"/></w:tblBorders>"#
        );
        parse(&(r#"<w:p><w:pPr><w:spacing w:line="320" w:lineRule="exact" w:before="0" w:after="0"/></w:pPr><w:r><w:t>Start</w:t></w:r></w:p>"#.to_string()+&table(&pr,"")+r#"<w:p><w:pPr><w:spacing w:line="320" w:lineRule="exact" w:before="0" w:after="0"/></w:pPr><w:r><w:t>After</w:t></w:r></w:p>"#),"")
    };
    let (Some(a), Some(b)) = (lay(&make("single")), lay(&make("double"))) else {
        return;
    };
    let y = |l: &Layout, t: &str| {
        l.pages[0]
            .lines
            .iter()
            .find(|line| line.glyphs.iter().map(|g| g.ch).collect::<String>() == t)
            .unwrap()
            .baseline
    };
    assert!((y(&a, "Cell") - y(&b, "Cell") - 2.0).abs() < 0.01);
    assert!((y(&a, "After") - y(&b, "After") - 4.0).abs() < 0.01);
}

#[test]
fn styled_header_and_footer_table_edges_are_preserved() {
    let h = table(
        r#"<w:tblBorders><w:bottom w:val="dashed" w:sz="8" w:color="FF0000"/></w:tblBorders>"#,
        "",
    );
    let f = table(
        r#"<w:tblBorders><w:top w:val="double" w:sz="8" w:color="008040"/></w:tblBorders>"#,
        "",
    );
    let mut d = parse("<w:p><w:r><w:t>Body</w:t></w:r></w:p>", "");
    d.headers.push(Box::new(parse(&h, "")));
    d.footers.push(Box::new(parse(&f, "")));
    d.sections[0].header_slot[0] = Some(0);
    d.sections[0].footer_slot[0] = Some(0);
    let Some(l) = lay(&d) else { return };
    let rs = &l.pages[0].rects;
    assert!(rs.iter().any(|r| r
        .border_paint
        .is_some_and(|(s, _)| s.kind == BorderKind::Dashed && s.color == 0xFF0000)));
    assert!(rs.iter().any(|r| r
        .border_paint
        .is_some_and(|(s, _)| s.kind == BorderKind::Double && s.color == 0x008040)));
}

fn package(path: &Path, xml: &str) {
    let mut zip = zip::ZipWriter::new(std::fs::File::create(path).unwrap());
    zip.start_file(
        "word/document.xml",
        zip::write::SimpleFileOptions::default(),
    )
    .unwrap();
    zip.write_all(xml.as_bytes()).unwrap();
    zip.finish().unwrap();
}
fn streams(pdf: &[u8]) -> String {
    let mut out = String::new();
    let marker = b"/Filter /FlateDecode >>\nstream\n";
    let mut pos = 0;
    while let Some(rel) = pdf[pos..].windows(marker.len()).position(|w| w == marker) {
        let start = pos + rel + marker.len();
        let Some(end_rel) = pdf[start..]
            .windows(b"\nendstream".len())
            .position(|w| w == b"\nendstream")
        else {
            break;
        };
        let end = start + end_rel;
        if let Ok(raw) = miniz_oxide::inflate::decompress_to_vec_zlib(&pdf[start..end]) {
            let s = String::from_utf8_lossy(&raw);
            if s.contains(" Tf") {
                out.push_str(&s)
            }
        }
        pos = end + b"\nendstream".len();
    }
    out
}

#[test]
fn pdf_uses_native_dashes_color_and_separate_compound_lines() {
    let Some(font) = common::font_path() else {
        return;
    };
    let dir = std::env::temp_dir();
    let src = dir.join(format!("ream-border-paint-{}.docx", std::process::id()));
    let out = src.with_extension("pdf");
    package(
        &src,
        &body(&table(
            r#"<w:tblBorders><w:top w:val="dotDash" w:sz="8" w:color="FF0000"/><w:bottom w:val="double" w:sz="8" w:color="008040"/><w:left w:val="single" w:sz="8"/></w:tblBorders>"#,
            "",
        )),
    );
    let st = ream_core::convert(&src, &out, &font, 12.0, true).unwrap();
    assert_eq!(st.unsupported_objects, 0);
    let s = streams(&std::fs::read(&out).unwrap());
    assert!(
        s.contains("q 1.000 0.000 0.000 RG\n[3.00 1.00 1.00 1.00 ] 0 d"),
        "{s}"
    );
    assert!(s.contains("q 0.000 0.502 0.251 RG"));
    let double = s
        .split("q 0.000 0.502 0.251 RG")
        .nth(1)
        .unwrap()
        .split("Q\n")
        .next()
        .unwrap();
    assert_eq!(double.matches(" l S").count(), 2);
    assert!(
        s.contains("Q\n1.00 w"),
        "legacy black stroke must follow scoped state"
    );
    assert!(!s.contains("/Im"), "the borders are vector strokes");
    let _ = std::fs::remove_file(src);
    let _ = std::fs::remove_file(out);
}

#[test]
fn unsupported_special_pattern_cannot_be_reported_as_complete() {
    let Some(font) = common::font_path() else {
        return;
    };
    let dir = std::env::temp_dir();
    let src = dir.join(format!(
        "ream-border-incomplete-{}.docx",
        std::process::id()
    ));
    let out = src.with_extension("pdf");
    package(
        &src,
        &body(&table(
            r#"<w:tblBorders><w:top w:val="threeDEmboss" w:sz="8"/></w:tblBorders>"#,
            "",
        )),
    );
    let st = ream_core::convert(&src, &out, &font, 12.0, true).unwrap();
    assert!(st.has_known_omissions());
    assert_eq!(st.unsupported_objects, 1);
    assert!(out.is_file());
    let _ = std::fs::remove_file(src);
    let _ = std::fs::remove_file(out);
}

#[test]
fn special_border_vectors_cover_all_four_sides_and_keep_state_local() {
    let Some(font) = common::font_path() else {
        return;
    };
    let src = std::env::temp_dir().join(format!("ream-special-border-{}.docx", std::process::id()));
    let out = src.with_extension("pdf");
    let mut tables = String::new();
    for kind in ["wave", "doubleWave", "dashDotStroked"] {
        let mut props = String::from("<w:tblBorders>");
        for side in ["top", "bottom", "left", "right"] {
            props.push_str(&format!(
                r#"<w:{side} w:val="{kind}" w:sz="8" w:color="00AA22"/>"#
            ));
        }
        props.push_str("</w:tblBorders>");
        tables.push_str(&table(&props, ""));
    }
    tables.push_str(&table(
        r#"<w:tblBorders><w:top w:val="single" w:sz="8"/></w:tblBorders>"#,
        "",
    ));
    package(&src, &body(&tables));
    let st = ream_core::convert(&src, &out, &font, 12.0, true).unwrap();
    assert_eq!(st.unsupported_objects, 0);
    assert!(!st.has_known_omissions());
    let text = streams(&std::fs::read(&out).unwrap());
    assert_eq!(text.matches("q 0.000 0.667 0.133 RG").count(), 12);
    assert_eq!(
        text.matches(" re W n").count(),
        12,
        "one local clip per native pattern"
    );
    assert!(text.contains("0.375 w 1 J 1 j"));
    assert!(text.contains("0.360 w 0 J 0 j"));
    // Both opposing horizontal and vertical local frames must occur.
    for cm in [
        "q 1.00000 0.00000 0.00000 1.00000",
        "q 1.00000 0.00000 0.00000 -1.00000",
        "q 0.00000 1.00000 1.00000 0.00000",
        "q 0.00000 1.00000 -1.00000 0.00000",
    ] {
        assert!(text.contains(cm), "missing frame {cm}");
    }
    assert!(text.matches(" c\n").count() > 100);
    assert!(!text.contains("/Im"));
    assert!(
        text.contains("Q\nQ\n1.00 w"),
        "following black border starts after restored color and CTM"
    );
    let _ = std::fs::remove_file(src);
    let _ = std::fs::remove_file(out);
}

#[test]
fn special_pattern_bounds_independent_of_nominal_size_and_bounded() {
    for (kind, period, height) in [
        (BorderKind::Wave, 6.0, 3.0),
        (BorderKind::DoubleWave, 5.25, 5.25),
        (BorderKind::DashDotStroked, 5.76, 3.0),
    ] {
        let a = BorderStroke {
            kind,
            width: 0.75,
            color: 0,
        };
        let b = BorderStroke { width: 2.0, ..a };
        assert_eq!(a.special_period(), Some(period));
        assert_eq!(a.effective_width(), height);
        assert_eq!(b.effective_width(), height);
        assert!(!a.is_unsupported_for_length(14_400.0));
        assert!(a.is_unsupported_for_length(30_000.0));
        assert!(b.is_unsupported_for_length(f32::INFINITY));
    }
}

#[test]
fn special_border_in_header_textbox_remains_native_graphic() {
    use ream_core::layout::PageGraphic;
    use ream_core::model::{AnchorFrom, HeaderShape, HeaderShapeKind};
    let mut d = parse("<w:p><w:r><w:t>Body</w:t></w:r></w:p>", "");
    let mut h = parse("<w:p><w:r><w:t>Header</w:t></w:r></w:p>", "");
    let inside = parse(
        &table(
            r#"<w:tblBorders><w:top w:val="wave" w:sz="8" w:color="C00000"/><w:bottom w:val="doubleWave" w:sz="8" w:color="008040"/></w:tblBorders>"#,
            "",
        ),
        "",
    );
    h.shapes.push(HeaderShape {
        kind: HeaderShapeKind::TextBox,
        from_h: AnchorFrom::Page,
        from_v: AnchorFrom::Page,
        off_h: 100.0,
        off_v: 20.0,
        w: 240.0,
        h: 100.0,
        text: inside.blocks,
        ..HeaderShape::default()
    });
    d.headers.push(Box::new(h));
    d.sections[0].header_slot[0] = Some(0);
    let Some(l) = lay(&d) else { return };
    let g = &l.pages[0].graphics;
    assert!(g.iter().any(|g|matches!(g,PageGraphic::TableEdge{stroke,..} if stroke.kind==BorderKind::Wave && stroke.color==0xC00000)));
    assert!(g.iter().any(|g|matches!(g,PageGraphic::TableEdge{stroke,..} if stroke.kind==BorderKind::DoubleWave && stroke.color==0x008040)));
}

#[test]
fn shared_border_nominal_weight_and_color_tie_breaks() {
    use BorderKind::*;
    let stroke = |kind, width, color| BorderStroke { kind, width, color };
    for (ak, aw, bk, bw, winner) in [
        (Dashed, 3., Solid, 0.25, false),
        (Dotted, 3., Solid, 0.25, false),
        (Dashed, 0.5, Dotted, 3., true),
        (Solid, 1., Thick, 0.5, false),
        (Solid, 2., Double, 0.75, false),
        (Solid, 3., Double, 0.5, true),
        (Triple, 2., Wave, 2., false),
        (Triple, 2., Wave, 0.75, true),
        (Wave, 2., DoubleWave, 2., false),
        (Solid, 2., DashSmallGap, 0.5, false),
        (Solid, 0., Solid, 1., false),
    ] {
        let a = stroke(ak, aw, 0xC00000);
        let b = stroke(bk, bw, 0x0000CC);
        assert_eq!(a.wins_over(b), winner, "{a:?} vs {b:?}");
        assert_ne!(b.wins_over(a), winner);
    }
    for (a, b) in [
        (0xFF0000, 0x0000FF),
        (0xC00000, 0x007000),
        (0x000064, 0x003200),
        (0x640064, 0x643200),
    ] {
        assert!(stroke(Solid, 1., a).wins_over(stroke(Solid, 1., b)));
        assert!(!stroke(Solid, 1., b).wins_over(stroke(Solid, 1., a)));
    }
}

fn edge_para(t: &str) -> String {
    format!(
        r#"<w:p><w:pPr><w:spacing w:before="0" w:after="0" w:line="320" w:lineRule="exact"/></w:pPr><w:r><w:t>{t}</w:t></w:r></w:p>"#
    )
}
fn edge_cell(t: &str, span: usize, vm: &str, edges: &str) -> String {
    format!(
        r#"<w:tc><w:tcPr><w:gridSpan w:val="{span}"/>{vm}<w:tcBorders>{edges}</w:tcBorders></w:tcPr>{}</w:tc>"#,
        edge_para(t)
    )
}
fn edge_table(rows: &str, cols: usize, top: u32, bottom: u32) -> String {
    format!(
        r#"<w:tbl><w:tblPr><w:tblW w:w="{}" w:type="dxa"/><w:tblLayout w:type="fixed"/><w:tblCellMar><w:top w:w="{top}" w:type="dxa"/><w:bottom w:w="{bottom}" w:type="dxa"/></w:tblCellMar></w:tblPr><w:tblGrid>{}</w:tblGrid>{rows}</w:tbl>"#,
        cols * 2000,
        r#"<w:gridCol w:w="2000"/>"#.repeat(cols)
    )
}
fn ecol(side: &str, kind: &str, sz: u32, color: u32) -> String {
    format!(r#"<w:{side} w:val="{kind}" w:sz="{sz}" w:color="{color:06X}"/>"#)
}

#[test]
fn shared_edge_winners_are_drawn_once_per_physical_interval() {
    let row = |a: &str, b: &str| format!("<w:tr>{a}{b}</w:tr>");
    let left = edge_cell(
        "A",
        1,
        "",
        &(ecol("right", "single", 16, 0xC00000) + &ecol("bottom", "single", 8, 0xC00000)),
    );
    let right = edge_cell(
        "B",
        1,
        "",
        &(ecol("left", "single", 4, 0x0000CC) + &ecol("bottom", "single", 8, 0xC00000)),
    );
    let c = edge_cell(
        "C",
        1,
        "",
        &(ecol("right", "single", 16, 0xC00000) + &ecol("top", "single", 16, 0x0000CC)),
    );
    let d = edge_cell(
        "D",
        1,
        "",
        &(ecol("left", "single", 4, 0x0000CC) + &ecol("top", "single", 16, 0x0000CC)),
    );
    let doc = parse(
        &edge_table(&(row(&left, &right) + &row(&c, &d)), 2, 0, 0),
        "",
    );
    let Some(lo) = lay(&doc) else { return };
    let rs = &lo.pages[0].rects;
    assert_eq!(
        rs.len(),
        4,
        "only two vertical and two horizontal intervals"
    );
    assert_eq!(
        rs.iter()
            .filter(|r| r.w == 0.0
                && r.border_paint
                    .is_some_and(|(s, _)| s.color == 0xC00000 && s.width == 2.))
            .count(),
        2
    );
    assert_eq!(
        rs.iter()
            .filter(|r| r.h == 0.0
                && r.border_paint
                    .is_some_and(|(s, _)| s.color == 0x0000CC && s.width == 2.))
            .count(),
        2
    );
}

#[test]
fn shared_horizontal_span_and_vmerge_suppress_internal_intervals() {
    let wide = edge_cell("Span", 2, "", &ecol("bottom", "single", 16, 0xC00000));
    let left = edge_cell("L", 1, "", &ecol("top", "single", 8, 0x0000CC));
    let right = edge_cell("R", 1, "", &ecol("top", "single", 24, 0x00AA00));
    let rows = format!("<w:tr>{wide}</w:tr><w:tr>{left}{right}</w:tr>");
    let Some(lo) = lay(&parse(&edge_table(&rows, 2, 0, 0), "")) else {
        return;
    };
    let mut rs = lo.pages[0].rects.clone();
    rs.sort_by(|a, b| a.x.total_cmp(&b.x));
    assert_eq!(rs.len(), 2);
    assert_eq!(rs[0].w, 100.);
    assert_eq!(rs[1].w, 100.);
    assert_eq!(rs[0].border_paint.unwrap().0.color, 0xC00000);
    assert_eq!(rs[1].border_paint.unwrap().0.color, 0x00AA00);
    assert!(((rs[0].y + rs[0].lw * 0.5) - (rs[1].y + rs[1].lw * 0.5)).abs() < 0.01);
    let a = edge_cell(
        "M",
        1,
        r#"<w:vMerge w:val="restart"/>"#,
        &ecol("bottom", "single", 16, 0xC00000),
    );
    let b = edge_cell("B", 1, "", &ecol("bottom", "single", 24, 0x00AA00));
    let c = edge_cell("", 1, r#"<w:vMerge/>"#, &ecol("top", "single", 8, 0x0000CC));
    let d = edge_cell("D", 1, "", &ecol("top", "single", 16, 0xC00000));
    let rows = format!("<w:tr>{a}{b}</w:tr><w:tr>{c}{d}</w:tr>");
    let Some(lo) = lay(&parse(&edge_table(&rows, 2, 0, 0), "")) else {
        return;
    };
    assert_eq!(lo.pages[0].rects.len(), 1);
    assert_eq!(lo.pages[0].rects[0].border_paint.unwrap().0.color, 0x00AA00);
}

#[test]
fn shared_paint_and_reserved_width_are_independent_in_word() {
    // Word's lower top margin overlaps the upper declaration even if that
    // declaration paints wider than its neighbor; the bottom margin does not.
    for (a, asz, b, bsz, top, bot, pitch) in [
        ("triple", 16, "wave", 16, 0, 0, 26.),
        ("triple", 16, "wave", 16, 80, 0, 26.),
        ("triple", 16, "wave", 16, 0, 80, 30.),
        ("triple", 16, "wave", 6, 80, 80, 30.),
        ("wave", 16, "triple", 16, 80, 80, 34.),
        ("doubleWave", 16, "dashDotStroked", 16, 80, 80, 27.),
        ("dashDotStroked", 16, "dashSmallGap", 16, 80, 80, 26.),
        ("dotDotDash", 16, "double", 16, 0, 0, 22.),
    ] {
        let u = edge_cell("A", 1, "", &ecol("bottom", a, asz, 0xC00000));
        let l = edge_cell("B", 1, "", &ecol("top", b, bsz, 0x0000CC));
        let rows = format!("<w:tr>{u}</w:tr><w:tr>{l}</w:tr>");
        let Some(lo) = lay(&parse(&edge_table(&rows, 1, top, bot), "")) else {
            return;
        };
        let y = |t: &str| {
            lo.pages[0]
                .lines
                .iter()
                .find(|l| l.glyphs.iter().map(|g| g.ch).collect::<String>() == t)
                .unwrap()
                .baseline
        };
        assert!(
            (y("A") - y("B") - pitch).abs() < 0.01,
            "{a} {b} {top} {bot} actual {}",
            y("A") - y("B")
        );
        assert_eq!(lo.pages[0].rects.len(), 1);
    }
}

#[test]
fn conflicting_rows_on_separate_pages_restore_declared_edges() {
    let u = edge_cell("PageA", 1, "", &ecol("bottom", "single", 16, 0xC00000));
    let l = edge_cell("PageB", 1, "", &ecol("top", "single", 8, 0x0000CC));
    let row = |c: &str| {
        format!(
            r#"<w:tr><w:trPr><w:cantSplit/><w:trHeight w:val="8000" w:hRule="exact"/></w:trPr>{c}</w:tr>"#
        )
    };
    let sect = r#"<w:sectPr><w:pgSz w:w="12240" w:h="15840"/><w:pgMar w:top="900" w:bottom="900" w:left="1800" w:right="1800" w:header="360" w:footer="360"/></w:sectPr>"#;
    let xml = edge_para("Start")
        + &edge_table(&(row(&u) + &row(&l)), 1, 0, 0)
        + &edge_para("After")
        + sect;
    let Some(lo) = lay(&parse(&xml, "")) else {
        return;
    };
    assert_eq!(lo.pages.len(), 2);
    let colors = lo
        .pages
        .iter()
        .map(|p| {
            p.rects
                .iter()
                .filter_map(|r| r.border_paint.map(|(s, _)| s.color))
                .collect::<Vec<_>>()
        })
        .collect::<Vec<_>>();
    assert_eq!(colors, vec![vec![0xC00000], vec![0x0000CC]]);
}
