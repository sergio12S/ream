mod common;
use ream_core::doc::parse_document;
use ream_core::font::FontSet;
use ream_core::layout::{layout, Layout, Stats};
use ream_core::styles::StyleTable;
use ream_core::theme::Theme;
use std::collections::HashMap;

fn p(s: &str) -> String {
    format!(
        r#"<w:p><w:pPr><w:spacing w:before="0" w:after="0"/></w:pPr><w:r><w:rPr><w:sz w:val="24"/></w:rPr><w:t>{s}</w:t></w:r></w:p>"#
    )
}
fn c(s: &str, w: u32, shade: &str) -> String {
    format!(r#"<w:tc><w:tcPr><w:tcW w:type="dxa" w:w="{w}"/>{shade}</w:tcPr>{s}</w:tc>"#)
}
fn tbl(rows: &[String], widths: &[u32]) -> String {
    let grid = widths
        .iter()
        .map(|w| format!(r#"<w:gridCol w:w="{w}"/>"#))
        .collect::<String>();
    let rows = rows
        .iter()
        .map(|s| format!("<w:tr>{s}</w:tr>"))
        .collect::<String>();
    let w: u32 = widths.iter().sum();
    format!(
        r#"<w:tbl><w:tblPr><w:tblW w:type="dxa" w:w="{w}"/><w:tblLayout w:type="fixed"/><w:tblBorders><w:top w:val="single" w:sz="4"/><w:left w:val="single" w:sz="4"/><w:bottom w:val="single" w:sz="4"/><w:right w:val="single" w:sz="4"/><w:insideH w:val="single" w:sz="4"/><w:insideV w:val="single" w:sz="4"/></w:tblBorders><w:tblCellMar><w:top w:type="dxa" w:w="60"/><w:bottom w:type="dxa" w:w="60"/><w:left w:type="dxa" w:w="80"/><w:right w:type="dxa" w:w="80"/></w:tblCellMar></w:tblPr><w:tblGrid>{grid}</w:tblGrid>{rows}</w:tbl>"#
    )
}
fn run(body: &str) -> Option<(Layout, Stats)> {
    let font = common::font_path()?;
    let xml = format!(
        r#"<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body>{body}<w:sectPr><w:pgSz w:w="12240" w:h="15840"/><w:pgMar w:top="1800" w:right="1800" w:bottom="1800" w:left="1800"/></w:sectPr></w:body></w:document>"#
    );
    let doc = parse_document(
        &xml,
        &StyleTable::default(),
        &Theme::default(),
        &HashMap::new(),
    );
    let fs = FontSet::new(&font).expect("font");
    Some(layout(&doc, &fs, &HashMap::new(), 12.0, &HashMap::new()))
}
fn find(l: &Layout, s: &str) -> (usize, f32, f32) {
    for (pi, page) in l.pages.iter().enumerate() {
        for line in &page.lines {
            let text: String = line.glyphs.iter().map(|g| g.ch).collect();
            if text == s {
                return (pi, line.glyphs[0].x, line.baseline);
            }
        }
    }
    panic!("not found {s}")
}
fn page_summary(lay: &Layout, prefix: &str) -> Vec<(usize, usize, f32, f32)> {
    lay.pages
        .iter()
        .enumerate()
        .map(|(i, page)| {
            let ys: Vec<f32> = page
                .lines
                .iter()
                .filter(|l| {
                    l.glyphs
                        .iter()
                        .map(|g| g.ch)
                        .collect::<String>()
                        .starts_with(prefix)
                })
                .map(|l| l.baseline)
                .collect();
            (
                i,
                ys.len(),
                ys.first().copied().unwrap_or(0.),
                ys.last().copied().unwrap_or(0.),
            )
        })
        .collect()
}
#[test]
fn nested_table_preserves_order_columns_and_shading() {
    let deep = tbl(
        &[c(&p("D-A"), 1000, r#"<w:shd w:fill="DDEBFA"/>"#) + &c(&p("D-B"), 1000, "")],
        &[1000, 1000],
    );
    let nested = tbl(
        &[
            c(
                &(p("Inner A") + &deep + &p("After deep")),
                2400,
                r#"<w:shd w:fill="FCE4D6"/>"#,
            ) + &c(&p("Inner B"), 1800, ""),
            c(&p("Inner C"), 2400, "") + &c(&p("Inner D"), 1800, ""),
        ],
        &[2400, 1800],
    );
    let body = tbl(
        &[c(
            &(p("Before nested") + &nested + &p("After nested")),
            5000,
            "",
        ) + &c(&p("Outer neighbor"), 3640, "")],
        &[5000, 3640],
    );
    let Some((l, s)) = run(&body) else { return };
    assert_eq!(s.tables, 3);
    assert_eq!(s.skipped_tables, 0);
    let (_, ix, iy) = find(&l, "Inner A");
    let (_, dx, dy) = find(&l, "D-A");
    let (_, bx, by) = find(&l, "D-B");
    assert!(iy > dy, "nested rows must follow preceding cell paragraph");
    assert!((dy - by).abs() < 0.1 && bx > dx + 40.0 && dx > ix);
    let (_, ix2, iy2) = find(&l, "Inner B");
    assert!((iy2 - iy).abs() < 0.1 && ix2 > ix + 100.0);
    let (_, _, ay) = find(&l, "After nested");
    let (_, _, cy) = find(&l, "Inner C");
    assert!(ay < cy);
    assert!(l.pages[0].rects.iter().any(|r| r.fill == Some(0xDDEBFA)));
}
#[test]
fn nested_rows_paginate_as_ordered_bands_with_no_text_loss() {
    let rows = (0..45)
        .map(|i| {
            c(&p(&format!("Left{i:02}")), 1800, "") + &c(&p(&format!("Right{i:02}")), 1800, "")
        })
        .collect::<Vec<_>>();
    let nested = tbl(&rows, &[1800, 1800]);
    let body = tbl(
        &[c(&(p("Before") + &nested + &p("After")), 4800, "") + &c(&p("Neighbor"), 3840, "")],
        &[4800, 3840],
    );
    let Some((l, s)) = run(&body) else { return };
    assert_eq!(s.tables, 2);
    assert_eq!(s.skipped_tables, 0);
    assert!(l.pages.len() >= 2);
    let mut prior = (0, f32::INFINITY);
    for i in 0..45 {
        let (p1, x1, y1) = find(&l, &format!("Left{i:02}"));
        let (p2, x2, y2) = find(&l, &format!("Right{i:02}"));
        assert_eq!(p1, p2);
        assert!((y1 - y2).abs() < 0.1 && x2 > x1 + 80.0);
        assert!((89.0..703.0).contains(&y1), "page bounds {y1}");
        assert!(p1 > prior.0 || p1 == prior.0 && y1 < prior.1);
        prior = (p1, y1);
    }
    let (a, _, ay) = find(&l, "After");
    assert!(a > prior.0 || a == prior.0 && ay < prior.1);
}

#[test]
fn nested_header_does_not_repeat_on_parent_continuation_as_in_word() {
    let rows = (0..45)
        .map(|i| {
            c(&p(&format!("Left{i:02}")), 1800, "") + &c(&p(&format!("Right{i:02}")), 1800, "")
        })
        .collect::<Vec<_>>();
    let nested =
        tbl(&rows, &[1800, 1800]).replacen("<w:tr>", "<w:tr><w:trPr><w:tblHeader/></w:trPr>", 1);
    let body = tbl(
        &[c(&(p("Before") + &nested + &p("After")), 4800, "") + &c(&p("Neighbor"), 3840, "")],
        &[4800, 3840],
    );
    let Some((l, s)) = run(&body) else { return };
    assert_eq!(s.skipped_tables, 0);
    assert!(l.pages.len() >= 2);
    assert_eq!(
        l.pages
            .iter()
            .flat_map(|p| &p.lines)
            .filter(|l| l.glyphs.iter().map(|g| g.ch).collect::<String>() == "Left00")
            .count(),
        1
    );
}

#[test]
fn tall_nested_single_row_fills_first_page_and_splits_at_its_own_text_lines() {
    let long = (0..65)
        .map(|i| p(&format!("Long {i:02}")))
        .collect::<String>();
    let other = (0..45)
        .map(|i| p(&format!("Other {i:02}")))
        .collect::<String>();
    let nested = tbl(&[c(&long, 2100, "") + &c(&other, 2100, "")], &[2100, 2100]);
    let body = tbl(
        &[c(&(p("Before") + &nested + &p("After")), 5000, "") + &c(&p("Neighbor"), 3640, "")],
        &[5000, 3640],
    );
    let Some((l, s)) = run(&body) else { return };
    assert_eq!(s.skipped_tables, 0);
    let dist = page_summary(&l, "Long ");
    let (_, count, first, last) = dist[0];
    assert!(count > 1);
    let pitch = (first - last) / (count - 1) as f32;
    // Different allowed base faces have different natural line pitches:
    // Noto's 22.55pt needs three pages for 65 lines, while DengXian's
    // 16pt needs two. A fixed two-page assertion tests the font, not layout.
    let capacity_per_page = (612.0 / pitch).floor() as usize;
    let min_pages = 1 + (65 - count).div_ceil(capacity_per_page);
    assert_eq!(
        l.pages.len(),
        min_pages,
        "natural pitch {pitch}, distribution {dist:?}"
    );
    let capacity = ((first - 90.0) / pitch).floor() as usize + 1;
    assert!(
        count + 2 >= capacity,
        "first page prematurely broken: {dist:?}"
    );
    assert_eq!(find(&l, "Long 00").0, 0);
    assert_eq!(find(&l, "Long 64").0, l.pages.len() - 1);
    for i in 0..45 {
        let (pa, xa, ya) = find(&l, &format!("Long {i:02}"));
        let (pb, xb, yb) = find(&l, &format!("Other {i:02}"));
        assert_eq!(pa, pb);
        assert!((ya - yb).abs() < 0.1 && xb > xa + 100.0);
        assert!((89.0..703.0).contains(&ya));
    }
}

#[test]
fn header_footer_nested_tables_keep_rectangles_and_footer_image_anchor() {
    let Some(font) = common::font_path() else {
        return;
    };
    let parse = |inner: &str| {
        let xml = format!(
            r#"<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" xmlns:wp="http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><w:body>{inner}<w:sectPr><w:pgSz w:w="12240" w:h="15840"/><w:pgMar w:top="3000" w:right="1800" w:bottom="3000" w:left="1800" w:header="720" w:footer="720"/></w:sectPr></w:body></w:document>"#
        );
        parse_document(
            &xml,
            &StyleTable::default(),
            &Theme::default(),
            &HashMap::from([("pic".to_string(), 0)]),
        )
    };
    let pic = r#"<w:p><w:r><w:drawing><wp:inline><wp:extent cx="508000" cy="254000"/><a:graphic><a:graphicData><a:blip r:embed="pic"/></a:graphicData></a:graphic></wp:inline></w:drawing></w:r></w:p>"#;
    let header = tbl(
        &[c(
            &(tbl(
                &[c(&p("Header inner"), 3000, r#"<w:shd w:fill="AADDEE"/>"#)],
                &[3000],
            ) + &p("Header after")),
            4000,
            "",
        )],
        &[4000],
    );
    let footer = tbl(
        &[c(
            &(tbl(&[c(pic, 3000, r#"<w:shd w:fill="FFDD88"/>"#)], &[3000]) + &p("Footer after")),
            4000,
            "",
        )],
        &[4000],
    );
    let mut doc = parse(&p("Body"));
    doc.headers.push(Box::new(parse(&header)));
    doc.footers.push(Box::new(parse(&footer)));
    for sec in &mut doc.sections {
        sec.header_slot[0] = Some(0);
        sec.footer_slot[0] = Some(0);
    }
    let fs = FontSet::new(&font).expect("font");
    let (lay, st) = layout(&doc, &fs, &HashMap::new(), 12.0, &HashMap::new());
    assert_eq!(lay.pages.len(), 1);
    assert_eq!(st.tables, 4);
    let page = &lay.pages[0];
    let h = page
        .rects
        .iter()
        .find(|r| r.fill == Some(0xAADDEE))
        .expect("header table fill");
    let f = page
        .rects
        .iter()
        .find(|r| r.fill == Some(0xFFDD88))
        .expect("footer table fill");
    assert!(h.y > 600.0 && f.y > 0.0 && f.y < 150.0);
    assert_eq!(page.images.len(), 1);
    let im = &page.images[0];
    assert!(im.y >= f.y - 0.1 && im.y + im.h <= f.y + f.h + 0.1);
}

#[test]
fn nested_vertical_merge_carries_text_onto_next_physical_page() {
    let rows = (0..45)
        .map(|i| {
            let merge = if i == 0 {
                r#"<w:vMerge w:val="restart"/>"#
            } else {
                r#"<w:vMerge/>"#
            };
            let text = if i == 0 {
                (0..56)
                    .map(|j| p(&format!("Merged {j:02}")))
                    .collect::<String>()
            } else {
                p("")
            };
            let left = format!(
                r#"<w:tc><w:tcPr><w:tcW w:type="dxa" w:w="2100"/>{merge}</w:tcPr>{text}</w:tc>"#
            );
            left + &c(&p(&format!("Right {i:02}")), 2100, "")
        })
        .collect::<Vec<_>>();
    let nested = tbl(&rows, &[2100, 2100]);
    let body = tbl(
        &[c(&(p("Before") + &nested + &p("After")), 5000, "") + &c(&p("Neighbor"), 3640, "")],
        &[5000, 3640],
    );
    let Some((l, s)) = run(&body) else { return };
    assert_eq!(s.skipped_tables, 0);
    let dist = page_summary(&l, "Right ");
    let (_, count, first, last) = dist[0];
    assert!(count > 1);
    let pitch = (first - last) / (count - 1) as f32;
    let capacity_per_page = (612.0 / pitch).floor() as usize;
    let min_pages = 1 + (45 - count).div_ceil(capacity_per_page);
    assert_eq!(
        l.pages.len(),
        min_pages,
        "right-row pitch {pitch}, distribution {dist:?}"
    );
    let first_capacity = ((first - 90.0) / pitch).floor() as usize + 1;
    assert!(
        count + 2 >= first_capacity,
        "first page prematurely broken {dist:?}"
    );
    assert_eq!(find(&l, "Right 44").0, l.pages.len() - 1);
    let mut previous = (0, f32::INFINITY);
    for i in 0..56 {
        let (pg, _, y) = find(&l, &format!("Merged {i:02}"));
        assert!((89.0..703.0).contains(&y), "merged text {i} on {pg} at {y}");
        assert!(pg > previous.0 || pg == previous.0 && y < previous.1);
        previous = (pg, y);
    }
    assert_eq!(find(&l, "Merged 00").0, 0);
    assert!(find(&l, "Merged 55").0 > 0);
}

#[test]
fn nested_fixed_pitch_cross_page_control_is_two_pages_for_every_font() {
    let exact = |s: &str| {
        p(s).replace(
            r#"w:before="0" w:after="0""#,
            r#"w:before="0" w:after="0" w:line="320" w:lineRule="exact""#,
        )
    };
    let left = (0..65)
        .map(|i| exact(&format!("Fixed {i:02}")))
        .collect::<String>();
    let right = (0..45)
        .map(|i| exact(&format!("Peer {i:02}")))
        .collect::<String>();
    let inner = tbl(&[c(&left, 2100, "") + &c(&right, 2100, "")], &[2100, 2100]);
    let body = tbl(
        &[c(&(exact("Before") + &inner + &exact("After")), 5000, "")
            + &c(&exact("Neighbor"), 3640, "")],
        &[5000, 3640],
    );
    let Some((lay, st)) = run(&body) else { return };
    assert_eq!(st.skipped_tables, 0);
    assert_eq!(lay.pages.len(), 2);
    assert_eq!(find(&lay, "Fixed 00").0, 0);
    assert_eq!(find(&lay, "Fixed 30").0, 0);
    assert_eq!(find(&lay, "Fixed 64").0, 1);
    for i in 0..45 {
        let (pa, xa, ya) = find(&lay, &format!("Fixed {i:02}"));
        let (pb, xb, yb) = find(&lay, &format!("Peer {i:02}"));
        assert_eq!(pa, pb);
        assert!((ya - yb).abs() < 0.1 && xb > xa + 100.0);
    }
}

#[test]
fn nested_narrow_cell_wrap_preserves_full_text_and_does_not_cross_neighbor() {
    let text = "Alpha beta gamma delta epsilon";
    let inner = tbl(
        &[c(&p(text), 1000, "") + &c(&p("Peer"), 1000, "")],
        &[1000, 1000],
    );
    let body = tbl(
        &[c(&(inner + &p("After")), 4000, "") + &c(&p("Neighbor"), 4640, "")],
        &[4000, 4640],
    );
    let Some((lay, st)) = run(&body) else { return };
    assert_eq!(st.skipped_tables, 0);
    assert_eq!(lay.pages.len(), 1);
    let (_, peer_x, _) = find(&lay, "Peer");
    let mut captured = String::new();
    let mut wrapped = 0;
    for line in &lay.pages[0].lines {
        if line.glyphs.is_empty() {
            continue;
        }
        let x = line.glyphs[0].x;
        let s: String = line.glyphs.iter().map(|g| g.ch).collect();
        if x < peer_x && s != "After" {
            wrapped += 1;
            captured.extend(s.chars().filter(|c| !c.is_whitespace()));
            assert!(line.glyphs.iter().all(|g| g.x + g.adv < peer_x + 0.5));
        }
    }
    let expected: String = text.chars().filter(|c| !c.is_whitespace()).collect();
    assert_eq!(captured, expected);
    assert!(wrapped >= 2);
}
