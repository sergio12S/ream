//! Footnote paragraph shading retains true Word line boxes through note flow.
mod common;
use ream_core::{
    doc::{parse_document, parse_footnotes},
    font::FontSet,
    layout::{layout, Layout},
    styles::StyleTable,
    theme::Theme,
};
use std::collections::HashMap;
fn p(text: &str, fill: Option<&str>, before: i32, after: i32, left: i32, right: i32) -> String {
    let shade = fill.map_or(String::new(), |s| {
        format!(r#"<w:shd w:val="clear" w:fill="{s}"/>"#)
    });
    format!(
        r#"<w:p><w:pPr>{shade}<w:spacing w:before="{before}" w:after="{after}" w:line="280" w:lineRule="exact"/><w:ind w:left="{left}" w:right="{right}" w:firstLine="240"/></w:pPr><w:r><w:t>{text}</w:t></w:r></w:p>"#
    )
}
fn run(notes: &str) -> Option<Layout> {
    let sx = StyleTable::default();
    let theme = Theme::default();
    let doc_str = r#"<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body><w:p><w:r><w:t>Body</w:t><w:footnoteReference w:id="1"/></w:r></w:p><w:sectPr><w:pgSz w:w="9000" w:h="7200"/><w:pgMar w:top="720" w:bottom="720" w:left="720" w:right="720"/></w:sectPr></w:body></w:document>"#;
    let mut doc = parse_document(doc_str, &sx, &theme, &HashMap::new());
    let fx = format!(
        r#"<w:footnotes xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:footnote w:type="separator" w:id="-1"><w:p><w:r><w:separator/></w:r></w:p></w:footnote><w:footnote w:id="1">{notes}</w:footnote></w:footnotes>"#
    );
    doc.footnotes = parse_footnotes(
        &fx,
        &sx,
        &theme,
        &HashMap::new(),
        &HashMap::new(),
        &[(1, 1)].into_iter().collect(),
    );
    let path = common::font_path()?;
    let fonts = FontSet::new(&path)?;
    Some(layout(&doc, &fonts, &HashMap::new(), 10., &HashMap::new()).0)
}
#[test]
fn adjacent_note_shades_split_max_gap_by_after_and_before() {
    let input = p("Red", Some("FF0000"), 0, 60, 0, 0) + &p("Yellow", Some("FFFF00"), 80, 0, 0, 0);
    let Some(l) = run(&input) else { return };
    let page = &l.pages[0];
    let bands: Vec<_> = page.rects.iter().filter(|r| r.paragraph_band).collect();
    assert_eq!(bands.len(), 2);
    assert_eq!(bands[0].fill, Some(0xff0000));
    assert_eq!(bands[1].fill, Some(0xffff00));
    assert!((bands[0].h - 17.).abs() < 0.05);
    assert!((bands[1].h - 15.).abs() < 0.05);
    assert!((bands[0].y - (bands[1].y + bands[1].h)).abs() < 0.05);
}
#[test]
fn white_note_is_painted_and_first_indent_does_not_shrink_band() {
    let Some(l) = run(&p("White", Some("FFFFFF"), 0, 0, 360, 720)) else {
        return;
    };
    let page = &l.pages[0];
    let r = page.rects.iter().find(|r| r.paragraph_band).unwrap();
    assert_eq!(r.fill, Some(0xffffff));
    assert!((r.x - 16.5).abs() < 0.05);
    assert!((r.w - 327.).abs() < 0.05);
    assert!((r.h - 14.).abs() < 0.05);
}
#[test]
fn shade_does_not_change_note_reservation_or_text_positions() {
    let one = p("First", Some("CCEEFF"), 0, 60, 0, 0) + &p("Second", Some("FFFFFF"), 80, 0, 0, 0);
    let two = p("First", None, 0, 60, 0, 0) + &p("Second", None, 80, 0, 0, 0);
    let (Some(a), Some(b)) = (run(&one), run(&two)) else {
        return;
    };
    assert_eq!(a.pages.len(), b.pages.len());
    for (p, q) in a.pages.iter().zip(&b.pages) {
        assert_eq!(p.lines.len(), q.lines.len());
        for (x, y) in p.lines.iter().zip(&q.lines) {
            assert_eq!(x.baseline, y.baseline);
            assert_eq!(
                x.glyphs.iter().map(|g| (g.ch, g.x)).collect::<Vec<_>>(),
                y.glyphs.iter().map(|g| (g.ch, g.x)).collect::<Vec<_>>()
            );
        }
    }
}

#[test]
fn at_least_first_note_band_excludes_extra_leading() {
    let input = (p("First", Some("CCEEFF"), 0, 0, 0, 0) + &p("Second", Some("FFDD99"), 0, 0, 0, 0))
        .replace(
            "w:line=\"280\" w:lineRule=\"exact\"",
            "w:line=\"400\" w:lineRule=\"atLeast\"",
        );
    let Some(l) = run(&input) else { return };
    let bands: Vec<_> = l.pages[0]
        .rects
        .iter()
        .filter(|r| r.paragraph_band)
        .collect();
    assert_eq!(bands.len(), 2);
    assert!(bands[0].h > 0. && bands[0].h < 20.);
    assert!((bands[1].h - 20.).abs() < 0.05);
}
