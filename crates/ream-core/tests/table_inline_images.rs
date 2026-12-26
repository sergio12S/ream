mod common;

use ream_core::doc::parse_document;
use ream_core::font::FontSet;
use ream_core::layout::{layout, Layout, Stats};
use ream_core::styles::StyleTable;
use ream_core::theme::Theme;
use std::collections::HashMap;

fn image(w: f32, h: f32) -> String {
    let cx = (w * 12700.) as u32;
    let cy = (h * 12700.) as u32;
    format!(
        r#"<w:r><w:rPr><w:sz w:val="24"/></w:rPr><w:drawing><wp:inline><wp:extent cx="{cx}" cy="{cy}"/><a:graphic><a:graphicData><a:blip r:embed="pic"/></a:graphicData></a:graphic></wp:inline></w:drawing></w:r>"#
    )
}
fn word(text: &str) -> String {
    format!(r#"<w:r><w:rPr><w:sz w:val="24"/></w:rPr><w:t xml:space="preserve">{text}</w:t></w:r>"#)
}
fn p(runs: &str, align: &str, extra: &str) -> String {
    format!(
        r#"<w:p><w:pPr><w:jc w:val="{align}"/><w:spacing w:before="0" w:after="0" {extra}/></w:pPr>{runs}</w:p>"#
    )
}
fn table(left: &str, right: &str) -> String {
    format!(
        r#"<w:tbl><w:tblPr><w:tblW w:w="8640" w:type="dxa"/><w:tblLayout w:type="fixed"/><w:tblCellMar><w:left w:w="100" w:type="dxa"/><w:right w:w="100" w:type="dxa"/><w:top w:w="80" w:type="dxa"/><w:bottom w:w="80" w:type="dxa"/></w:tblCellMar></w:tblPr><w:tblGrid><w:gridCol w:w="4320"/><w:gridCol w:w="4320"/></w:tblGrid><w:tr><w:tc><w:tcPr><w:tcW w:w="4320" w:type="dxa"/></w:tcPr>{left}</w:tc><w:tc><w:tcPr><w:tcW w:w="4320" w:type="dxa"/></w:tcPr>{right}</w:tc></w:tr></w:tbl>"#
    )
}
fn render(body: &str) -> Option<(Layout, Stats)> {
    let font = common::font_path()?;
    let xml = format!(
        r#"<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" xmlns:wp="http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><w:body>{body}<w:sectPr><w:pgSz w:w="12240" w:h="15840"/><w:pgMar w:top="1800" w:right="1800" w:bottom="1800" w:left="1800"/></w:sectPr></w:body></w:document>"#
    );
    let media = HashMap::from([("pic".to_string(), 0)]);
    let doc = parse_document(&xml, &StyleTable::default(), &Theme::default(), &media);
    assert_eq!(
        doc.dropped_images, 0,
        "known inline media must not be dropped"
    );
    let set = FontSet::new(&font).expect("font");
    Some(layout(&doc, &set, &HashMap::new(), 12.0, &HashMap::new()))
}
#[test]
fn mixed_cell_image_shares_text_baseline_and_expands_row() {
    let left = p(
        &[word("Before "), image(72., 36.), word(" after")].concat(),
        "left",
        "",
    );
    let right = p(&word("Neighbor"), "left", "");
    let tail = p(&word("After table"), "left", "");
    let Some((lay, st)) = render(&(table(&left, &right) + &tail)) else {
        return;
    };
    assert_eq!(st.images, 1);
    assert_eq!(st.skipped_images, 0);
    let page = &lay.pages[0];
    let im = &page.images[0];
    let line = page
        .lines
        .iter()
        .find(|l| l.glyphs.iter().any(|g| g.ch == 'B'))
        .unwrap();
    let glyph_before = line.glyphs.iter().find(|g| g.ch == 'B').unwrap();
    let glyph_after = line.glyphs.iter().find(|g| g.ch == 'a').unwrap();
    assert!(im.x > glyph_before.x && glyph_after.x > im.x + im.w);
    assert!((im.y - line.baseline).abs() < 0.1);
    assert!((im.w - 72.).abs() < 0.1 && (im.h - 36.).abs() < 0.1);
    let following = page
        .lines
        .iter()
        .find(|l| {
            l.glyphs
                .iter()
                .map(|g| g.ch)
                .collect::<String>()
                .contains("After table")
        })
        .unwrap();
    assert!(following.baseline < im.y - 4.);
}
#[test]
fn image_only_cells_center_and_right_align_the_image() {
    for (align, expected) in [("center", 72.), ("right", 139.)] {
        let left = p(&image(72., 36.), align, "");
        let right = p(&word("Neighbor"), "left", "");
        let Some((lay, st)) = render(&table(&left, &right)) else {
            return;
        };
        assert_eq!(st.images, 1);
        let im = &lay.pages[0].images[0];
        assert!((im.x - expected).abs() < 1.0, "{align}: {}", im.x);
    }
}
#[test]
fn consecutive_images_wrap_within_cell_and_keep_all_placements() {
    let left = p(&image(72., 36.).repeat(3), "left", "");
    let right = p(&word("Neighbor"), "left", "");
    let Some((lay, st)) = render(&table(&left, &right)) else {
        return;
    };
    assert_eq!(st.images, 3);
    let im = &lay.pages[0].images;
    assert!((im[0].y - im[1].y).abs() < 0.1);
    assert!(im[2].y < im[1].y - 30.0);
    assert!(im.iter().all(|i| i.x + i.w <= 216.0));
}
#[test]
fn exact_line_height_crops_top_instead_of_spilling_into_row_above() {
    let left = p(
        &image(72., 36.),
        "left",
        r#"w:line="240" w:lineRule="exact""#,
    );
    let right = p(&word("Neighbor"), "left", "");
    let Some((lay, st)) = render(&table(&left, &right)) else {
        return;
    };
    assert_eq!(st.images, 1);
    let im = &lay.pages[0].images[0];
    assert!((im.h - 9.6).abs() < 0.1);
    assert!((im.crop[1] - (1. - 9.6 / 36.)).abs() < 0.01);
}

#[test]
fn exact_table_image_clip_is_intentional_but_floating_is_reported() {
    let anchored = image(72., 36.).replace("wp:inline", "wp:anchor");
    let left = p(&anchored, "left", "");
    let body = table(&left, &p(&word("Neighbor"), "left", ""));
    let xml = format!(
        r#"<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" xmlns:wp="http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><w:body>{body}</w:body></w:document>"#
    );
    let doc = parse_document(
        &xml,
        &StyleTable::default(),
        &Theme::default(),
        &HashMap::from([("pic".to_string(), 0)]),
    );
    assert_eq!(doc.dropped_images, 1);
}

#[test]
fn forced_break_after_image_does_not_inherit_tall_line_box() {
    let left = p(
        &[
            image(72., 36.),
            "<w:r><w:br/></w:r>".to_string(),
            word("First text"),
            "<w:r><w:br/></w:r>".to_string(),
            word("Second text"),
        ]
        .concat(),
        "left",
        "",
    );
    let Some((lay, st)) = render(&table(&left, &p(&word("Neighbor"), "left", ""))) else {
        return;
    };
    assert_eq!(st.images, 1);
    let lines = &lay.pages[0].lines;
    let find = |text: &str| {
        lines
            .iter()
            .find(|l| {
                l.glyphs
                    .iter()
                    .map(|g| g.ch)
                    .collect::<String>()
                    .contains(text)
            })
            .unwrap()
            .baseline
    };
    let d = find("First text") - find("Second text");
    assert!(d > 8.0 && d < 25.0, "ordinary text line spacing {d}");
}

#[test]
fn multiple_spacing_applies_to_font_pitch_not_image_rectangle() {
    let right = p(&word("Neighbor"), "left", "");
    let tail = p(&word("After table"), "left", "");
    let get = |rule: &str| {
        let left = p(&image(72., 36.).repeat(3), "left", rule);
        render(&(table(&left, &right) + &tail))
    };
    let Some((single, _)) = get(r#"w:line="240" w:lineRule="auto""#) else {
        return;
    };
    let Some((double, _)) = get(r#"w:line="480" w:lineRule="auto""#) else {
        return;
    };
    for lay in [&single, &double] {
        let im = &lay.pages[0].images;
        assert_eq!(im.len(), 3);
        assert!((im[0].y - im[2].y - 36.).abs() < 0.1);
    }
    let tail = |lay: &Layout| {
        lay.pages[0]
            .lines
            .iter()
            .find(|l| {
                l.glyphs
                    .iter()
                    .map(|g| g.ch)
                    .collect::<String>()
                    .contains("After table")
            })
            .unwrap()
            .baseline
    };
    let diff = tail(&single) - tail(&double);
    assert!(
        diff > 8.0 && diff < 25.0,
        "font line pitch rather than 72pt image multiplication: {diff}"
    );
}

#[test]
fn at_least_spacing_moves_image_baseline_to_bottom_of_line() {
    let left = p(
        &image(72., 36.),
        "left",
        r#"w:line="1200" w:lineRule="atLeast""#,
    );
    let right = p(&word("Neighbor"), "left", "");
    let Some((lay, _)) = render(&table(&left, &right)) else {
        return;
    };
    let im = &lay.pages[0].images[0];
    // Top margin is 90pt; cell has 4pt top padding.
    let depth = lay.pages[0].setup.height - im.y - 90.0;
    assert!((depth - 64.).abs() < 2.0, "image baseline depth {depth}");
}
