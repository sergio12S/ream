mod common;

use ream_core::doc::parse_document;
use ream_core::layout::layout;
use ream_core::model::{Block, VAlign};
use ream_core::styles::StyleTable;
use ream_core::theme::Theme;

fn body(inner: &str) -> String {
    format!(
        r#"<?xml version="1.0"?><w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body>{}</w:body></w:document>"#,
        inner
    )
}

fn cell(text: &str) -> String {
    format!(r#"<w:tc><w:p><w:r><w:t>{}</w:t></w:r></w:p></w:tc>"#, text)
}

fn lay(
    doc: &ream_core::model::Doc,
) -> Option<(ream_core::layout::Layout, ream_core::layout::Stats)> {
    let path = common::font_path()?;
    let set = ream_core::font::FontSet::new(&path)?;
    Some(layout(
        doc,
        &set,
        &std::collections::HashMap::new(),
        10.5,
        &std::collections::HashMap::new(),
    ))
}

#[test]
fn table_keeps_rows_cells_and_grid() {
    let xml = body(
        r#"<w:tbl>
            <w:tblGrid><w:gridCol w:w="2000"/><w:gridCol w:w="3000"/></w:tblGrid>
            <w:tr><w:tc><w:p><w:r><w:t>甲</w:t></w:r></w:p></w:tc><w:tc><w:p><w:r><w:t>乙</w:t></w:r></w:p></w:tc></w:tr>
            <w:tr><w:tc><w:p><w:r><w:t>丙</w:t></w:r></w:p></w:tc><w:tc><w:p><w:r><w:t>丁</w:t></w:r></w:p></w:tc></w:tr>
        </w:tbl>"#,
    );
    let doc = parse_document(
        &xml,
        &StyleTable::default(),
        &Theme::default(),
        &std::collections::HashMap::<String, usize>::new(),
    );
    let t = doc.tables().next().expect("table");
    assert_eq!(t.rows, 2);
    assert_eq!(t.cells, 4);
    assert_eq!(t.row_items.len(), 2);
    assert_eq!(t.row_items[0].cells.len(), 2);
    assert!((t.cols[0] - 100.0).abs() < 0.1, "cols {:?}", t.cols);
    assert!((t.cols[1] - 150.0).abs() < 0.1);
    assert_eq!(t.row_items[0].cells[0].paras[0].text(), "甲");
}

#[test]
fn table_cell_text_not_pushed_to_body() {
    let xml = body(
        r#"<w:p><w:r><w:t>正文</w:t></w:r></w:p><w:tbl><w:tr><w:tc><w:p><w:r><w:t>格内</w:t></w:r></w:p></w:tc></w:tr></w:tbl>"#,
    );
    let doc = parse_document(
        &xml,
        &StyleTable::default(),
        &Theme::default(),
        &std::collections::HashMap::<String, usize>::new(),
    );
    assert_eq!(doc.paragraphs().count(), 1);
    assert_eq!(doc.tables().count(), 1);
    assert_eq!(
        doc.tables().next().unwrap().row_items[0].cells[0].paras[0].text(),
        "格内"
    );
}

#[test]
fn grid_span_and_v_align() {
    let xml = body(&format!(
        r#"<w:tbl><w:tblGrid><w:gridCol w:w="2000"/><w:gridCol w:w="2000"/></w:tblGrid>
        <w:tr><w:tc><w:tcPr><w:gridSpan w:val="2"/><w:vAlign w:val="center"/></w:tcPr>{}</w:tc></w:tr></w:tbl>"#,
        "<w:p><w:r><w:t>合并</w:t></w:r></w:p>"
    ));
    let doc = parse_document(
        &xml,
        &StyleTable::default(),
        &Theme::default(),
        &std::collections::HashMap::<String, usize>::new(),
    );
    let c = &doc.tables().next().unwrap().row_items[0].cells[0];
    assert_eq!(c.span, 2);
    assert_eq!(c.valign, VAlign::Center);
}

#[test]
fn borders_default_and_none() {
    let plain = body(&format!(
        r#"<w:tbl><w:tr><w:tc>{}</w:tc></w:tr></w:tbl>"#,
        cell("x")
    ));
    let doc = parse_document(
        &plain,
        &StyleTable::default(),
        &Theme::default(),
        &std::collections::HashMap::<String, usize>::new(),
    );
    let b = doc.tables().next().unwrap().border;
    assert!((b.outer - 0.5).abs() < 0.01 && (b.inner - 0.5).abs() < 0.01);

    let no = body(&format!(
        r#"<w:tbl><w:tblPr><w:tblBorders><w:top w:val="none"/><w:insideH w:val="none"/></w:tblBorders></w:tblPr><w:tr><w:tc>{}</w:tc></w:tr></w:tbl>"#,
        cell("x")
    ));
    let doc = parse_document(
        &no,
        &StyleTable::default(),
        &Theme::default(),
        &std::collections::HashMap::<String, usize>::new(),
    );
    let b = doc.tables().next().unwrap().border;
    assert!((b.outer - 0.0).abs() < 0.01 && (b.inner - 0.0).abs() < 0.01);
}

#[test]
fn row_height_and_exact_rule() {
    let xml = body(&format!(
        r#"<w:tbl><w:tr><w:trPr><w:trHeight w:val="600" w:hRule="exact"/></w:trPr><w:tc>{}</w:tc></w:tr></w:tbl>"#,
        cell("高")
    ));
    let doc = parse_document(
        &xml,
        &StyleTable::default(),
        &Theme::default(),
        &std::collections::HashMap::<String, usize>::new(),
    );
    let r = &doc.tables().next().unwrap().row_items[0];
    assert!((r.height.unwrap() - 30.0).abs() < 0.1);
    assert!(!r.at_least);
}

#[test]
fn layout_places_table_rows_and_borders() {
    let xml = body(
        r#"<w:tbl><w:tblGrid><w:gridCol w:w="4000"/><w:gridCol w:w="4000"/></w:tblGrid>
        <w:tr><w:tc><w:p><w:r><w:t>甲乙</w:t></w:r></w:p></w:tc><w:tc><w:p><w:r><w:t>丙丁</w:t></w:r></w:p></w:tc></w:tr>
        <w:tr><w:tc><w:p><w:r><w:t>戊</w:t></w:r></w:p></w:tc><w:tc><w:p><w:r><w:t>己</w:t></w:r></w:p></w:tc></w:tr>
        </w:tbl>"#,
    );
    let doc = parse_document(
        &xml,
        &StyleTable::default(),
        &Theme::default(),
        &std::collections::HashMap::<String, usize>::new(),
    );
    let Some((lo, st)) = lay(&doc) else {
        return;
    };
    assert_eq!(st.tables, 1);
    assert_eq!(st.skipped_tables, 0);
    let page = &lo.pages[0];
    assert_eq!(
        page.rects.len(),
        4,
        "two rows and two columns give four cell frames"
    );
    assert_eq!(page.lines.len(), 4, "one text line per cell");
    let g: Vec<char> = page.lines[0].glyphs.iter().map(|x| x.ch).collect();
    assert_eq!(g, vec!['甲', '乙']);
    let g2: Vec<char> = page.lines[1].glyphs.iter().map(|x| x.ch).collect();
    assert_eq!(g2, vec!['丙', '丁']);
    // The second column starts at its grid offset: cell padding hangs outside the border.
    let third = page.lines[1].glyphs.first().unwrap();
    assert!((third.x - 200.0).abs() < 1.0, "x {}", third.x);
}

#[test]
fn table_rows_paginate_by_row() {
    let mut rows = String::new();
    for i in 0..70 {
        rows.push_str(&format!(
            r#"<w:tr><w:tc><w:p><w:r><w:t>第{}行</w:t></w:r></w:p></w:tc></w:tr>"#,
            i + 1
        ));
    }
    let xml = body(&format!(
        r#"<w:tbl><w:tblGrid><w:gridCol w:w="3000"/></w:tblGrid>{}</w:tbl>"#,
        rows
    ));
    let doc = parse_document(
        &xml,
        &StyleTable::default(),
        &Theme::default(),
        &std::collections::HashMap::<String, usize>::new(),
    );
    let Some((lo, st)) = lay(&doc) else {
        return;
    };
    assert!(
        st.pages >= 2,
        "70 rows must paginate; got {} pages",
        st.pages
    );
    for p in &lo.pages {
        for r in &p.rects {
            assert!(
                r.y >= 60.0 && r.y + r.h <= 800.0,
                "frame outside the page {:?}",
                (r.y, r.h)
            );
        }
    }
}

#[test]
fn tall_cell_splits_across_pages() {
    let mut paras = String::new();
    for i in 0..400 {
        paras.push_str(&format!("<w:p><w:r><w:t>第{}段</w:t></w:r></w:p>", i + 1));
    }
    let xml = body(&format!(
        r#"<w:tbl><w:tblGrid><w:gridCol w:w="5000"/></w:tblGrid><w:tr><w:tc>{}</w:tc></w:tr></w:tbl>"#,
        paras
    ));
    let doc = parse_document(
        &xml,
        &StyleTable::default(),
        &Theme::default(),
        &std::collections::HashMap::<String, usize>::new(),
    );
    let Some((lo, st)) = lay(&doc) else {
        return;
    };
    assert!(
        st.pages >= 2,
        "a single tall row must slice across pages; got {} pages",
        st.pages
    );
    for p in &lo.pages {
        for r in &p.rects {
            assert!(
                r.y >= -0.5 && r.y + r.h <= lo.page.height + 0.5,
                "frame out of bounds {:?}",
                (r.y, r.h)
            );
        }
    }
}

#[test]
fn cant_split_row_moves_whole() {
    let mut leading = String::new();
    // Fixed 24 pt line box per paragraph: fills the A4 text area to 648 pt of 697.89 pt,
    // leaving ~50 pt, far less than the row below. Fonts cannot move these numbers.
    for i in 0..27 {
        leading.push_str(&format!(
            r#"<w:p><w:pPr><w:spacing w:line="480" w:lineRule="exact"/></w:pPr><w:r><w:t>第{}段</w:t></w:r></w:p>"#,
            i + 1
        ));
    }
    let mut cell = String::new();
    for i in 0..20 {
        cell.push_str(&format!("<w:p><w:r><w:t>行内{}</w:t></w:r></w:p>", i + 1));
    }
    // Auto row height, taller than the ~50 pt strip left by the leading text and shorter than a page.
    let row = |tr_pr: &str| {
        format!(
            r#"<w:tbl><w:tblGrid><w:gridCol w:w="5000"/></w:tblGrid><w:tr>{}<w:tc>{}</w:tc></w:tr></w:tbl>"#,
            tr_pr, cell
        )
    };
    let styles = StyleTable::default();
    let theme = Theme::default();
    let names = std::collections::HashMap::<String, usize>::new();
    let plain = parse_document(&body(&row("")), &styles, &theme, &names);
    let split = parse_document(
        &body(&format!("{}{}", leading, row(""))),
        &styles,
        &theme,
        &names,
    );
    let whole = parse_document(
        &body(&format!(
            "{}{}",
            leading,
            row("<w:trPr><w:cantSplit/></w:trPr>")
        )),
        &styles,
        &theme,
        &names,
    );
    let flag = |doc: &ream_core::model::Doc| match doc.blocks.last() {
        Some(Block::Table(t)) => t.row_items[0].no_split,
        _ => panic!("the table is the last block"),
    };
    assert!(
        !flag(&plain),
        "an absent cantSplit leaves the row splittable"
    );
    assert!(flag(&whole), "cantSplit marks the row no-split");

    let (Some((plo, _)), Some((slo, sst)), Some((wlo, wst))) =
        (lay(&plain), lay(&split), lay(&whole))
    else {
        return;
    };
    // Height measured from the row alone on its own page keeps every assertion free of font
    // metrics: absolute line height differs per platform font, the ratios do not.
    let full = plo.pages[0]
        .rects
        .iter()
        .map(|r| r.h)
        .fold(0.0_f32, f32::max);
    assert!(full > 0.0, "the reference row must paint a frame");
    assert!(
        sst.pages >= 2,
        "splittable row paginates; got {}",
        sst.pages
    );
    assert!(wst.pages >= 2, "cantSplit row paginates; got {}", wst.pages);
    // Without cantSplit the row is cut at the page bottom, so one fragment is shorter.
    assert!(
        slo.pages
            .iter()
            .flat_map(|p| &p.rects)
            .any(|r| r.h < full - 2.0),
        "splittable row must be cut; full {}",
        full
    );
    // cantSplit keeps the row intact: every frame matches the reference height.
    for p in &wlo.pages {
        for r in &p.rects {
            assert!(
                r.h >= full - 2.0,
                "cantSplit row must stay whole; {} vs {}",
                r.h,
                full
            );
        }
    }
}

#[test]
fn table_indent_shifts_cells_without_moving_border() {
    let xml = body(
        r#"<w:tbl><w:tblPr><w:tblInd w:w="2000" w:type="dxa"/></w:tblPr>
        <w:tblGrid><w:gridCol w:w="4000"/></w:tblGrid>
        <w:tr><w:tc><w:p><w:r><w:t>甲</w:t></w:r></w:p></w:tc></w:tr></w:tbl>"#,
    );
    let doc = parse_document(
        &xml,
        &StyleTable::default(),
        &Theme::default(),
        &std::collections::HashMap::<String, usize>::new(),
    );
    let table = doc.tables().next().unwrap();
    assert!((table.indent.unwrap() - 100.0).abs() < 0.1);
    let Some((lo, _)) = lay(&doc) else {
        return;
    };
    let page = &lo.pages[0];
    let glyph = page.lines[0].glyphs.first().unwrap();
    let frame = &page.rects[0];
    // Text sits `tblInd` right of the margin; the border hangs one cell margin left of it.
    assert!((glyph.x - 100.0).abs() < 1.0, "x {}", glyph.x);
    assert!((frame.x + 5.4 - glyph.x).abs() < 1.0, "frame {}", frame.x);
}

#[test]
fn block_enum_still_holds_paragraphs() {
    let xml = body(r#"<w:p><w:r><w:t>x</w:t></w:r></w:p>"#);
    let doc = parse_document(
        &xml,
        &StyleTable::default(),
        &Theme::default(),
        &std::collections::HashMap::<String, usize>::new(),
    );
    assert!(matches!(doc.blocks[0], Block::Para(_)));
}

#[test]
fn tc_borders_rule_heights_and_nil_edges() {
    let xml = body(
        r#"<w:tbl><w:tblGrid><w:gridCol w:w="2000"/></w:tblGrid>
        <w:tr><w:trPr><w:trHeight w:val="266"/></w:trPr><w:tc><w:tcPr><w:tcBorders><w:bottom w:val="single" w:sz="6"/></w:tcBorders></w:tcPr><w:p><w:r><w:t>A</w:t></w:r></w:p></w:tc></w:tr>
        <w:tr><w:trPr><w:trHeight w:val="266"/></w:trPr><w:tc><w:tcPr><w:tcBorders><w:bottom w:val="nil"/></w:tcBorders></w:tcPr><w:p><w:r><w:t>B</w:t></w:r></w:p></w:tc></w:tr>
        <w:tr><w:trPr><w:trHeight w:val="266"/></w:trPr><w:tc><w:tcPr><w:tcBorders><w:bottom w:val="single" w:sz="6"/></w:tcBorders></w:tcPr><w:p><w:r><w:t>C</w:t></w:r></w:p></w:tc></w:tr>
        </w:tbl>"#,
    );
    let doc = parse_document(
        &xml,
        &StyleTable::default(),
        &Theme::default(),
        &std::collections::HashMap::<String, usize>::new(),
    );
    let t = doc.tables().next().unwrap();
    assert_eq!(t.row_items[0].cells[0].borders[2], Some(0.75));
    assert_eq!(t.row_items[1].cells[0].borders[2], Some(0.0));
    let Some((lo, _)) = lay(&doc) else { return };
    let ys: Vec<f32> = lo
        .pages
        .iter()
        .flat_map(|p| p.lines.iter().map(|l| l.baseline))
        .collect();
    assert_eq!(ys.len(), 3);
    // Row A draws a 0.75 pt bottom border; row B draws none, so the extra pitch is 0.75 pt.
    let diff = (ys[0] - ys[1]) - (ys[1] - ys[2]);
    assert!((diff - 0.75).abs() < 0.05, "border pitch delta {}", diff);
}

#[test]
fn vmerge_suppresses_inner_rule_and_duplicates() {
    let xml = body(
        r#"<w:tbl><w:tblGrid><w:gridCol w:w="2000"/><w:gridCol w:w="2000"/></w:tblGrid>
        <w:tr>
            <w:tc><w:tcPr><w:tcW w:w="2000" w:type="dxa"/><w:vMerge w:val="restart"/><w:tcBorders><w:top w:val="single" w:sz="4"/><w:left w:val="single" w:sz="4"/><w:bottom w:val="single" w:sz="4"/><w:right w:val="single" w:sz="4"/></w:tcBorders></w:tcPr><w:p><w:r><w:t>MergedHeader</w:t></w:r></w:p></w:tc>
            <w:tc><w:tcPr><w:tcW w:w="2000" w:type="dxa"/><w:tcBorders><w:top w:val="single" w:sz="4"/><w:left w:val="single" w:sz="4"/><w:bottom w:val="single" w:sz="4"/><w:right w:val="single" w:sz="4"/></w:tcBorders></w:tcPr><w:p><w:r><w:t>A</w:t></w:r></w:p></w:tc>
        </w:tr>
        <w:tr>
            <w:tc><w:tcPr><w:tcW w:w="2000" w:type="dxa"/><w:vMerge/><w:tcBorders><w:top w:val="single" w:sz="4"/><w:left w:val="single" w:sz="4"/><w:bottom w:val="single" w:sz="4"/><w:right w:val="single" w:sz="4"/></w:tcBorders></w:tcPr><w:p/></w:tc>
            <w:tc><w:tcPr><w:tcW w:w="2000" w:type="dxa"/><w:tcBorders><w:top w:val="single" w:sz="4"/><w:left w:val="single" w:sz="4"/><w:bottom w:val="single" w:sz="4"/><w:right w:val="single" w:sz="4"/></w:tcBorders></w:tcPr><w:p><w:r><w:t>B</w:t></w:r></w:p></w:tc>
        </w:tr>
        <w:tr>
            <w:tc><w:tcPr><w:tcW w:w="2000" w:type="dxa"/></w:tcPr><w:p><w:r><w:t>C</w:t></w:r></w:p></w:tc>
            <w:tc><w:tcPr><w:tcW w:w="2000" w:type="dxa"/></w:tcPr><w:p><w:r><w:t>D</w:t></w:r></w:p></w:tc>
        </w:tr>
        </w:tbl>"#,
    );
    let doc = parse_document(
        &xml,
        &StyleTable::default(),
        &Theme::default(),
        &std::collections::HashMap::<String, usize>::new(),
    );
    let t = doc.tables().next().unwrap();
    assert_eq!(t.row_items[0].cells[0].vmerge, Some(true));
    assert_eq!(t.row_items[1].cells[0].vmerge, Some(false));
    assert_eq!(t.row_items[2].cells[0].vmerge, None);
    let Some((lo, _)) = lay(&doc) else { return };
    let page = &lo.pages[0];
    let mut col0_hys: Vec<i32> = Vec::new();
    let mut col1_hys: Vec<i32> = Vec::new();
    for r in &page.rects {
        if r.h.abs() < 0.01 && r.w > 40.0 {
            if r.w > 90.0 && r.x < 20.0 {
                col0_hys.push((r.y * 100.0).round() as i32);
            } else if r.x > 70.0 {
                col1_hys.push((r.y * 100.0).round() as i32);
            }
        }
    }
    col0_hys.sort_unstable();
    col0_hys.dedup();
    col1_hys.sort_unstable();
    col1_hys.dedup();
    assert!(
        col0_hys.len() < col1_hys.len(),
        "col0 inner rule suppressed: {col0_hys:?} vs {col1_hys:?}"
    );
    let text: String = page
        .lines
        .iter()
        .flat_map(|l| l.glyphs.iter().map(|g| g.ch))
        .collect();
    assert_eq!(text.matches("MergedHeader").count(), 1);
}
