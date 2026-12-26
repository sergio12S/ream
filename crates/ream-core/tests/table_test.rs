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
    assert_eq!((b.outer, b.inner), (0.0, 0.0));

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
        r#"<w:tbl><w:tblPr><w:tblW w:w="8000" w:type="dxa"/></w:tblPr><w:tblGrid><w:gridCol w:w="4000"/><w:gridCol w:w="4000"/></w:tblGrid>
        <w:tr><w:tc><w:tcPr><w:tcW w:w="4000" w:type="dxa"/></w:tcPr><w:p><w:r><w:t>甲乙</w:t></w:r></w:p></w:tc><w:tc><w:tcPr><w:tcW w:w="4000" w:type="dxa"/></w:tcPr><w:p><w:r><w:t>丙丁</w:t></w:r></w:p></w:tc></w:tr>
        <w:tr><w:tc><w:tcPr><w:tcW w:w="4000" w:type="dxa"/></w:tcPr><w:p><w:r><w:t>戊</w:t></w:r></w:p></w:tc><w:tc><w:tcPr><w:tcW w:w="4000" w:type="dxa"/></w:tcPr><w:p><w:r><w:t>己</w:t></w:r></w:p></w:tc></w:tr>
        </w:tbl>"#,
    );
    let doc = parse_document(
        &xml,
        &common::grid_styles(),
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
    // Column 0 is 4000 twips (200 pt) wide; text in column 1 starts one left cell margin inside its border.
    let third = page.lines[1].glyphs.first().unwrap();
    let col_pitch = page.rects[1].x - page.rects[0].x;
    assert!((col_pitch - 200.0).abs() < 0.5, "col pitch {col_pitch}");
    assert!(
        (third.x - page.rects[1].x - 5.4).abs() < 0.6,
        "x {} relative to border {}",
        third.x,
        page.rects[1].x
    );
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
    let styles = common::grid_styles();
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
        &common::grid_styles(),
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

#[test]
fn splittable_row_with_zero_line_budget_in_wide_cell_moves_whole() {
    // Page height 160 pt with 30 pt top/bottom margins gives a 100 pt text body.
    // Seven 12 pt exact rows consume 84 pt, leaving 16 pt. Row 7 has 10 pt lines in cell A and
    // a 22 pt first line in cell B: budget fits cell A but zero lines of cell B.
    let filler = (0..7)
        .map(|i| {
            format!(
                r#"<w:tr><w:tc><w:p><w:pPr><w:spacing w:line="240" w:lineRule="exact" w:after="0"/></w:pPr><w:r><w:t>F{i}</w:t></w:r></w:p></w:tc><w:tc><w:p><w:pPr><w:spacing w:line="240" w:lineRule="exact" w:after="0"/></w:pPr><w:r><w:t>G{i}</w:t></w:r></w:p></w:tc></w:tr>"#
            )
        })
        .collect::<String>();
    let last = r#"<w:tr>
      <w:tc><w:p><w:pPr><w:spacing w:line="200" w:lineRule="exact" w:after="0"/></w:pPr><w:r><w:t>A60</w:t></w:r></w:p>
            <w:p><w:pPr><w:spacing w:line="200" w:lineRule="exact" w:after="0"/></w:pPr><w:r><w:t>A61</w:t></w:r></w:p>
            <w:p><w:pPr><w:spacing w:line="200" w:lineRule="exact" w:after="0"/></w:pPr><w:r><w:t>A62</w:t></w:r></w:p></w:tc>
      <w:tc><w:p><w:pPr><w:spacing w:line="440" w:lineRule="exact" w:after="0"/></w:pPr><w:r><w:t>B6</w:t></w:r></w:p></w:tc>
    </w:tr>"#;
    let tbl = format!(
        r#"<w:tbl><w:tblPr><w:tblBorders><w:top w:val="nil"/><w:left w:val="nil"/><w:bottom w:val="nil"/><w:right w:val="nil"/><w:insideH w:val="nil"/><w:insideV w:val="nil"/></w:tblBorders></w:tblPr><w:tblGrid><w:gridCol w:w="2000"/><w:gridCol w:w="2000"/></w:tblGrid>{filler}{last}</w:tbl><w:sectPr><w:pgSz w:w="11906" w:h="3200"/><w:pgMar w:top="600" w:right="600" w:bottom="600" w:left="600"/></w:sectPr>"#
    );
    let doc = parse_document(
        &body(&tbl),
        &StyleTable::default(),
        &Theme::default(),
        &std::collections::HashMap::<String, usize>::new(),
    );
    let Some((lo, _)) = lay(&doc) else {
        return;
    };
    assert_eq!(
        lo.pages.len(),
        2,
        "expected two pages, got {}",
        lo.pages.len()
    );
    let p0_text: String = lo.pages[0]
        .lines
        .iter()
        .flat_map(|l| l.glyphs.iter().map(|g| g.ch))
        .collect();
    let p1_text: String = lo.pages[1]
        .lines
        .iter()
        .flat_map(|l| l.glyphs.iter().map(|g| g.ch))
        .collect();
    assert!(
        !p0_text.contains("A6") && !p0_text.contains("B6"),
        "row 6 stays whole on page 2: {p0_text}"
    );
    for i in 0..7 {
        assert!(p0_text.contains(&format!("F{i}")) && p0_text.contains(&format!("G{i}")));
    }
    for s in ["A60", "A61", "A62", "B6"] {
        assert!(p1_text.contains(s), "page 2 missing {s}: {p1_text}");
    }
    for r in &lo.pages[0].rects {
        assert!(
            r.y >= 30.0 - 0.05,
            "page 1 rect bottom {} crosses bottom margin 30 pt",
            r.y
        );
    }
}

#[test]
fn split_at_least_row_final_slice_keeps_remaining_trheight() {
    let doc_for = |tr_h_twips: u32| {
        let xml = body(&format!(
            r#"<w:p><w:pPr><w:spacing w:before="0" w:after="0" w:line="4760" w:lineRule="exact"/></w:pPr><w:r><w:t>F</w:t></w:r></w:p>
            <w:tbl>
              <w:tblPr>
                <w:tblCellMar><w:top w:w="0" w:type="dxa"/><w:left w:w="0" w:type="dxa"/><w:bottom w:w="0" w:type="dxa"/><w:right w:w="0" w:type="dxa"/></w:tblCellMar>
                <w:tblBorders><w:top w:val="nil"/><w:left w:val="nil"/><w:bottom w:val="nil"/><w:right w:val="nil"/><w:insideH w:val="nil"/><w:insideV w:val="nil"/></w:tblBorders>
              </w:tblPr>
              <w:tblGrid><w:gridCol w:w="6000"/></w:tblGrid>
              <w:tr><w:trPr><w:trHeight w:val="{tr_h_twips}"/></w:trPr><w:tc>
                <w:p><w:pPr><w:spacing w:before="0" w:after="0" w:line="200" w:lineRule="exact"/></w:pPr><w:r><w:t>A1</w:t></w:r></w:p>
                <w:p><w:pPr><w:spacing w:before="0" w:after="0" w:line="200" w:lineRule="exact"/></w:pPr><w:r><w:t>A2</w:t></w:r></w:p>
                <w:p><w:pPr><w:spacing w:before="0" w:after="0" w:line="200" w:lineRule="exact"/></w:pPr><w:r><w:t>A3</w:t></w:r></w:p>
              </w:tc></w:tr>
            </w:tbl>
            <w:p><w:pPr><w:spacing w:before="0" w:after="0" w:line="200" w:lineRule="exact"/></w:pPr><w:r><w:t>AFTER</w:t></w:r></w:p>
            <w:sectPr><w:pgSz w:w="8000" w:h="6400"/><w:pgMar w:top="600" w:right="600" w:bottom="600" w:left="600"/></w:sectPr>"#
        ));
        parse_document(
            &xml,
            &StyleTable::default(),
            &Theme::default(),
            &std::collections::HashMap::<String, usize>::new(),
        )
    };

    let find_after_baseline = |lo: &ream_core::layout::Layout| -> f32 {
        for p in &lo.pages {
            for l in &p.lines {
                let s: String = l.glyphs.iter().map(|g| g.ch).collect();
                if s == "AFTER" {
                    return l.baseline;
                }
            }
        }
        panic!("AFTER line missing");
    };

    let run = |h: u32| -> (String, String, f32) {
        let doc = doc_for(h);
        let Some((lo, _)) = lay(&doc) else {
            return (String::new(), String::new(), 0.0);
        };
        assert_eq!(lo.pages.len(), 2, "row splits across two pages");
        let p0: String = lo.pages[0]
            .lines
            .iter()
            .flat_map(|l| l.glyphs.iter().map(|g| g.ch))
            .collect();
        let p1: String = lo.pages[1]
            .lines
            .iter()
            .flat_map(|l| l.glyphs.iter().map(|g| g.ch))
            .collect();
        let after_y = find_after_baseline(&lo);
        (p0, p1, after_y)
    };

    let (p0_a, p1_a, y_a) = run(660);
    let (p0_b, p1_b, y_b) = run(700);
    if p0_a.is_empty() && p1_a.is_empty() {
        return;
    }
    for p0 in [&p0_a, &p0_b] {
        assert!(
            p0.contains("A1") && p0.contains("A2"),
            "first two lines on page 1: {p0}"
        );
        assert!(!p0.contains("A3"), "third line moves to page 2: {p0}");
    }
    for p1 in [&p1_a, &p1_b] {
        assert!(
            p1.contains("A3") && p1.contains("AFTER"),
            "page 2 has A3 and AFTER: {p1}"
        );
    }
    // A 40-twip (2 pt) larger minimum row height must reach page 2 through the final slice.
    assert!(
        (y_a - y_b - 2.0).abs() < 0.05,
        "final slice must absorb the 2 pt trHeight increase: y660={y_a}, y700={y_b}"
    );
}

#[test]
fn table_indent_compat15_places_border_at_indent() {
    let xml = body(
        r#"<w:tbl><w:tblPr><w:tblInd w:w="2000" w:type="dxa"/></w:tblPr>
        <w:tblGrid><w:gridCol w:w="4000"/></w:tblGrid>
        <w:tr><w:tc><w:p><w:r><w:t>甲</w:t></w:r></w:p></w:tc></w:tr></w:tbl>"#,
    );
    let mut doc = parse_document(
        &xml,
        &common::grid_styles(),
        &Theme::default(),
        &std::collections::HashMap::<String, usize>::new(),
    );
    doc.compat_mode = 15;
    let Some((lo, _)) = lay(&doc) else {
        return;
    };
    let page = &lo.pages[0];
    let glyph = page.lines[0].glyphs.first().unwrap();
    let frame = &page.rects[0];
    // Border sits at tblInd; first-cell text starts one left cell margin further in.
    assert!((frame.x - 100.0).abs() < 0.5, "frame {}", frame.x);
    assert!((glyph.x - 105.4).abs() < 1.0, "glyph.x {}", glyph.x);
}

#[test]
fn table_jc_center_and_right_align_in_body_width() {
    for jc in ["center", "right"] {
        let xml = body(&format!(
            r#"<w:tbl><w:tblPr><w:jc w:val="{jc}"/><w:tblW w:w="4000" w:type="dxa"/></w:tblPr>
            <w:tblGrid><w:gridCol w:w="4000"/></w:tblGrid>
            <w:tr><w:tc><w:tcPr><w:tcW w:w="4000" w:type="dxa"/></w:tcPr><w:p><w:r><w:t>甲</w:t></w:r></w:p></w:tc></w:tr></w:tbl>"#
        ));
        let mut doc = parse_document(
            &xml,
            &common::grid_styles(),
            &Theme::default(),
            &std::collections::HashMap::<String, usize>::new(),
        );
        let body_w = doc.page.body_width();
        for mode in [14, 15] {
            doc.compat_mode = mode;
            // Actual Word aligns legacy right tables by the last cell margin;
            // modern mode aligns the outside of the right rule.
            let expected_dx = if jc == "center" {
                (body_w - 200.0) * 0.5
            } else if mode == 14 {
                body_w - 200.0 + 5.4
            } else {
                body_w - 200.0 - 0.25
            };
            assert_eq!(doc.tables().next().unwrap().jc.as_deref(), Some(jc));
            let Some((lo, _)) = lay(&doc) else {
                continue;
            };
            let page = &lo.pages[0];
            let frame = &page.rects[0];
            let glyph = page.lines[0].glyphs.first().unwrap();
            assert!(
                (frame.x - expected_dx).abs() < 0.05,
                "jc={jc}: frame.x {} expected {expected_dx} (body_w {body_w})",
                frame.x
            );
            assert!(
                (glyph.x - (expected_dx + 5.4)).abs() < 1.0,
                "jc={jc}: glyph.x {}",
                glyph.x
            );
        }
    }
}

#[test]
fn settings_compatibility_mode_parsed_from_settings_xml() {
    use std::io::Write;
    let dir = std::env::temp_dir().join("ream-compat-mode-test");
    std::fs::create_dir_all(&dir).unwrap();
    for (mode, expected) in [(Some("15"), 15u32), (Some("14"), 14), (None, 14)] {
        let tag = mode.unwrap_or("default");
        let path = dir.join(format!("compat_{tag}.docx"));
        let mut zip = zip::ZipWriter::new(std::fs::File::create(&path).unwrap());
        let opts = zip::write::SimpleFileOptions::default();
        zip.start_file("[Content_Types].xml", opts).unwrap();
        zip.write_all(br#"<?xml version="1.0"?><Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/></Types>"#).unwrap();
        zip.start_file("_rels/.rels", opts).unwrap();
        zip.write_all(br#"<?xml version="1.0"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="word/document.xml"/></Relationships>"#).unwrap();
        zip.start_file("word/document.xml", opts).unwrap();
        zip.write_all(&body("<w:p><w:r><w:t>x</w:t></w:r></w:p>").into_bytes())
            .unwrap();
        if let Some(m) = mode {
            zip.start_file("word/settings.xml", opts).unwrap();
            zip.write_all(format!(r#"<?xml version="1.0"?><w:settings xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:compat><w:compatSetting w:name="compatibilityMode" w:uri="http://schemas.microsoft.com/office/word" w:val="{m}"/></w:compat></w:settings>"#).as_bytes()).unwrap();
        }
        zip.finish().unwrap();
        let parsed = ream_core::parse_file(&path).unwrap();
        assert_eq!(parsed.doc.compat_mode, expected, "mode {mode:?}");
    }
}

fn at_least_split_doc(tr_h_twips: u32, filler_line_twips: u32) -> ream_core::model::Doc {
    let lines = (0..5)
        .map(|i| {
            format!(
                r#"<w:p><w:pPr><w:spacing w:before="0" w:after="0" w:line="252" w:lineRule="exact"/></w:pPr><w:r><w:t>line {i}</w:t></w:r></w:p>"#
            )
        })
        .collect::<String>();
    let xml = body(&format!(
        r#"<w:p><w:pPr><w:spacing w:before="0" w:after="0" w:line="{filler_line_twips}" w:lineRule="exact"/></w:pPr><w:r><w:t>filler</w:t></w:r></w:p>
        <w:tbl><w:tblPr><w:tblW w:w="5000" w:type="dxa"/><w:tblCellMar><w:top w:w="0" w:type="dxa"/><w:bottom w:w="0" w:type="dxa"/></w:tblCellMar></w:tblPr>
        <w:tblGrid><w:gridCol w:w="5000"/></w:tblGrid>
        <w:tr><w:trPr><w:trHeight w:val="{tr_h_twips}"/></w:trPr>
        <w:tc><w:tcPr><w:tcW w:w="5000" w:type="dxa"/><w:tcBorders><w:top w:val="single" w:sz="6" w:space="0" w:color="000000"/><w:bottom w:val="single" w:sz="6" w:space="0" w:color="000000"/></w:tcBorders></w:tcPr>{lines}</w:tc>
        </w:tr></w:tbl>
        <w:sectPr><w:pgSz w:w="11906" w:h="16838"/><w:pgMar w:top="1440" w:bottom="1440" w:left="1440" w:right="1440" w:header="720" w:footer="720" w:gutter="0"/></w:sectPr>"#
    ));
    parse_document(
        &xml,
        &common::grid_styles(),
        &Theme::default(),
        &std::collections::HashMap::<String, usize>::new(),
    )
}

#[test]
fn at_least_row_skips_short_first_slice() {
    // Text area is 697.9 pt; filler 660.9 pt leaves avail = 37.0 pt, where two 12.6 pt lines fit
    // (25.95 pt slice with the 0.75 pt bottom rule) but the 36 pt trHeight minimum is not met.
    let doc = at_least_split_doc(720, 13218);
    let Some((lo, st)) = lay(&doc) else {
        return;
    };
    assert_eq!(st.pages, 2, "expected two pages, got {}", st.pages);
    assert!(
        lo.pages[0].rects.is_empty(),
        "first page must not hold a sub-trHeight sliver; rects={:?}",
        lo.pages[0].rects.iter().map(|r| r.h).collect::<Vec<_>>()
    );
    assert!(
        lo.pages[1].rects.iter().any(|r| r.h >= 60.0),
        "whole row belongs on the next page; page2 rect heights={:?}",
        lo.pages[1].rects.iter().map(|r| r.h).collect::<Vec<_>>()
    );
}

/// Actual Word's minimum slice rule also applies if the row is framed only
/// on its top/sides: a nil bottom border is common in vertically merged bands.
#[test]
fn at_least_row_with_nil_bottom_respects_minimum_slice() {
    for (filler, first_lines) in [(13238, 0), (13038, 3)] {
        let mut doc = at_least_split_doc(720, filler);
        for block in &mut doc.blocks {
            if let Block::Table(t) = block {
                let c = &mut t.row_items[0].cells[0];
                c.borders[2] = Some(0.0);
                c.border_strokes[2] = None;
            }
        }
        let Some((lo, st)) = lay(&doc) else { return };
        assert_eq!(st.pages, 2);
        let n = lo.pages[0]
            .lines
            .iter()
            .filter(|l| {
                l.glyphs
                    .iter()
                    .map(|g| g.ch)
                    .collect::<String>()
                    .starts_with("line ")
            })
            .count();
        assert_eq!(
            n, first_lines,
            "Word's first-page line count, filler={filler}"
        );
    }
}

#[test]
fn at_least_row_splits_when_first_slice_meets_trheight() {
    // Filler 651.9 pt leaves avail = 46.0 pt: three lines (38.55 pt slice) exceed the 36 pt trHeight
    // and fit on the current page, while the fourth line wraps to the next page.
    let doc = at_least_split_doc(720, 13038);
    let Some((lo, st)) = lay(&doc) else {
        return;
    };
    assert_eq!(st.pages, 2, "expected two pages, got {}", st.pages);
    assert!(
        lo.pages[0].rects.iter().any(|r| r.h >= 36.0 && r.h < 50.0),
        "first slice on page 1 must reach trHeight; heights={:?}",
        lo.pages[0].rects.iter().map(|r| r.h).collect::<Vec<_>>()
    );
    assert!(
        !lo.pages[1].rects.is_empty(),
        "remaining lines must continue on page 2"
    );
}

#[test]
fn row_split_budget_reserves_bottom_rule() {
    // Filler 659.6 pt leaves avail = 38.3 pt with a 10 pt trHeight. Three 12.6 pt lines take 37.8 pt
    // of ink plus the 0.75 pt bottom rule (38.55 pt > 38.3 pt), so only two lines fit the slice.
    let doc = at_least_split_doc(200, 13192);
    let Some((lo, st)) = lay(&doc) else {
        return;
    };
    assert_eq!(st.pages, 2, "expected two pages, got {}", st.pages);
    assert!(
        lo.pages[0].rects.iter().all(|r| r.h < 28.0) && !lo.pages[0].rects.is_empty(),
        "page 1 slice must be the 2-line slice (<28 pt); heights={:?}",
        lo.pages[0].rects.iter().map(|r| r.h).collect::<Vec<_>>()
    );
    assert!(!lo.pages[1].rects.is_empty(), "page 2 must hold the rest");
}

fn attach_footnotes(doc: &mut ream_core::model::Doc, footnotes_xml: &str) {
    let numbers: std::collections::HashMap<u32, u32> = doc
        .note_order
        .iter()
        .enumerate()
        .map(|(i, id)| (*id, i as u32 + 1))
        .collect();
    doc.footnotes = ream_core::doc::parse_footnotes(
        footnotes_xml,
        &StyleTable::default(),
        &Theme::default(),
        &std::collections::HashMap::new(),
        &std::collections::HashMap::new(),
        &numbers,
    );
}

fn page_line_texts(p: &ream_core::layout::Page) -> Vec<(f32, String)> {
    p.lines
        .iter()
        .map(|l| {
            (
                l.baseline,
                l.glyphs.iter().map(|g| g.ch).collect::<String>(),
            )
        })
        .collect()
}

#[test]
fn table_cell_footnote_renders_in_page_bottom_area() {
    let xml = body(
        r#"<w:tbl><w:tblGrid><w:gridCol w:w="5000"/></w:tblGrid>
        <w:tr><w:tc><w:p><w:r><w:t>ITEM_REF_ALPHA</w:t></w:r><w:r><w:footnoteReference w:id="2"/></w:r></w:p></w:tc></w:tr>
        </w:tbl>"#,
    );
    let mut doc = parse_document(
        &xml,
        &StyleTable::default(),
        &Theme::default(),
        &std::collections::HashMap::<String, usize>::new(),
    );
    attach_footnotes(
        &mut doc,
        r#"<?xml version="1.0"?><w:footnotes xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main">
        <w:footnote w:id="2"><w:p><w:r><w:footnoteRef/></w:r><w:r><w:t>NOTE_TEXT_ALPHA</w:t></w:r></w:p></w:footnote>
        </w:footnotes>"#,
    );
    let Some((lo, st)) = lay(&doc) else {
        return;
    };
    assert_eq!(st.pages, 1, "short table and one note fit on one page");
    let lines = page_line_texts(&lo.pages[0]);
    let item_y = lines
        .iter()
        .find(|(_, t)| t.contains("ITEM_REF_ALPHA"))
        .map(|(y, _)| *y)
        .expect("cell text on page 1");
    let note_y = lines
        .iter()
        .find(|(_, t)| t.contains("NOTE_TEXT_ALPHA"))
        .map(|(y, _)| *y)
        .expect("table footnote text must render on page 1");
    assert!(
        note_y < item_y - 100.0,
        "footnote baseline {note_y} must sit below cell baseline {item_y} in bottom area"
    );
}

#[test]
fn table_cell_footnote_moves_with_row_when_page_bottom_is_tight() {
    let mut leading = String::new();
    for i in 0..28 {
        leading.push_str(&format!(
            r#"<w:p><w:pPr><w:spacing w:line="480" w:lineRule="exact"/></w:pPr><w:r><w:t>Row {i}</w:t></w:r></w:p>"#
        ));
    }
    let make_xml = |with_note: bool| {
        let ref_xml = if with_note {
            r#"<w:r><w:footnoteReference w:id="5"/></w:r>"#
        } else {
            ""
        };
        body(&format!(
            "{leading}<w:tbl><w:tblGrid><w:gridCol w:w=\"5000\"/></w:tblGrid>\
            <w:tr><w:trPr><w:cantSplit/></w:trPr><w:tc><w:p><w:r><w:t>ITEM_REF_TIGHT</w:t></w:r>\
            {ref_xml}</w:p></w:tc></w:tr></w:tbl>"
        ))
    };
    let long_note = "ABCDEFGHIJ ".repeat(55);
    let fxml = format!(
        r#"<?xml version="1.0"?><w:footnotes xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main">
        <w:footnote w:id="5"><w:p><w:r><w:footnoteRef/></w:r><w:r><w:t>{long_note}</w:t></w:r></w:p></w:footnote>
        </w:footnotes>"#
    );
    let styles = StyleTable::default();
    let theme = Theme::default();
    let media = std::collections::HashMap::<String, usize>::new();

    let plain = parse_document(&make_xml(false), &styles, &theme, &media);
    if let Some((lo, _)) = lay(&plain) {
        let p1: String = page_line_texts(&lo.pages[0])
            .into_iter()
            .map(|(_, t)| t)
            .collect();
        assert!(
            p1.contains("ITEM_REF_TIGHT"),
            "control row without a note fits in the remaining space on page 1"
        );
    } else {
        return;
    }

    let mut noted = parse_document(&make_xml(true), &styles, &theme, &media);
    attach_footnotes(&mut noted, &fxml);
    if let Some((lo, _)) = lay(&noted) {
        assert!(lo.pages.len() >= 2, "row plus note must push to next page");
        let p1: String = page_line_texts(&lo.pages[0])
            .into_iter()
            .map(|(_, t)| t)
            .collect();
        assert!(
            !p1.contains("ITEM_REF_TIGHT") && !p1.contains("ABCDEFGHIJ"),
            "neither the row nor its note may stay on page 1 once the note reservation pushes it"
        );
        let p2: String = page_line_texts(&lo.pages[1])
            .into_iter()
            .map(|(_, t)| t)
            .collect();
        assert!(
            p2.contains("ITEM_REF_TIGHT") && p2.contains("ABCDEFGHIJ"),
            "row and its footnote must land together on page 2"
        );
    }
}

#[test]
fn table_width_parsing_handles_auto_pct_and_default_type() {
    let xml = body(
        r#"<w:tbl>
            <w:tblPr><w:tblW w:w="0" w:type="auto"/><w:tblLayout w:type="fixed"/></w:tblPr>
            <w:tblGrid><w:gridCol w:w="2000"/><w:gridCol w:w="2000"/><w:gridCol w:w="2000"/></w:tblGrid>
            <w:tr>
                <w:tc><w:tcPr><w:tcW w:w="0" w:type="auto"/></w:tcPr><w:p><w:r><w:t>a</w:t></w:r></w:p></w:tc>
                <w:tc><w:tcPr><w:tcW w:w="1234"/></w:tcPr><w:p><w:r><w:t>b</w:t></w:r></w:p></w:tc>
                <w:tc><w:tcPr><w:tcW w:w="1500" w:type="pct"/></w:tcPr><w:p><w:r><w:t>c</w:t></w:r></w:p></w:tc>
            </w:tr>
        </w:tbl>
        <w:tbl>
            <w:tblPr><w:tblW w:w="5000" w:type="pct"/><w:tblLayout w:type="autofit"/></w:tblPr>
            <w:tblGrid><w:gridCol w:w="2000"/></w:tblGrid>
            <w:tr><w:tc><w:p><w:r><w:t>d</w:t></w:r></w:p></w:tc></w:tr>
        </w:tbl>"#,
    );
    let doc = parse_document(
        &xml,
        &StyleTable::default(),
        &Theme::default(),
        &std::collections::HashMap::<String, usize>::new(),
    );
    let mut tables = doc.tables();
    let t0 = tables.next().expect("first table");
    assert_eq!(t0.width, None);
    assert_eq!(t0.pct, None);
    assert!(t0.fixed_layout);
    let cs = &t0.row_items[0].cells;
    assert_eq!((cs[0].width, cs[0].width_pct), (None, None));
    assert!((cs[1].width.unwrap() - 61.7).abs() < 1e-4);
    assert_eq!(cs[1].width_pct, None);
    assert_eq!(cs[2].width, None);
    assert!((cs[2].width_pct.unwrap() - 0.3).abs() < 1e-6);

    let t1 = tables.next().expect("second table");
    assert!((t1.pct.unwrap() - 1.0).abs() < 1e-6);
    assert_eq!(t1.width, None);
    assert!(!t1.fixed_layout);
    assert_eq!(t1.row_items[0].cells[0].width, None);
}

#[test]
fn table_auto_layout_distributes_dxa_target_by_content() {
    // Three columns of equal gridCol but different content, all tcW auto, tblW dxa 9000 (450pt).
    let xml = body(
        r#"<w:tbl>
            <w:tblPr><w:tblW w:w="9000" w:type="dxa"/></w:tblPr>
            <w:tblGrid><w:gridCol w:w="3000"/><w:gridCol w:w="3000"/><w:gridCol w:w="3000"/></w:tblGrid>
            <w:tr>
                <w:tc><w:tcPr><w:tcW w:w="0" w:type="auto"/></w:tcPr><w:p><w:r><w:t>中文字符中文字符中文字符中文字符</w:t></w:r></w:p></w:tc>
                <w:tc><w:tcPr><w:tcW w:w="0" w:type="auto"/></w:tcPr><w:p><w:r><w:t>短</w:t></w:r></w:p></w:tc>
                <w:tc><w:tcPr><w:tcW w:w="0" w:type="auto"/></w:tcPr><w:p><w:r><w:t>中等长度</w:t></w:r></w:p></w:tc>
            </w:tr>
        </w:tbl>"#,
    );
    let doc = parse_document(
        &xml,
        &common::grid_styles(),
        &Theme::default(),
        &std::collections::HashMap::<String, usize>::new(),
    );
    let Some((lo, _)) = lay(&doc) else { return };
    let page = &lo.pages[0];
    // Three row-0 cell frames come first among rects.
    let r0: Vec<f32> = page.rects.iter().take(3).map(|r| r.w).collect();
    assert_eq!(r0.len(), 3);
    assert!(
        r0[0] > r0[2] && r0[2] > r0[1],
        "auto widths should follow content: {r0:?}"
    );
    let total: f32 = r0.iter().sum();
    assert!(
        (total - 450.0).abs() < 0.5,
        "auto table must fill tblW dxa 9000 (450pt): {total} ({r0:?})"
    );
}

#[test]
fn table_auto_layout_respects_dxa_tcw_columns() {
    // d13 probe shape: tcW dxa 1500 + auto + tcW dxa 2000 with tblW dxa 9000 -> dxa columns stay at tcW.
    let xml = body(
        r#"<w:tbl>
            <w:tblPr><w:tblW w:w="9000" w:type="dxa"/></w:tblPr>
            <w:tblGrid><w:gridCol w:w="3000"/><w:gridCol w:w="3000"/><w:gridCol w:w="3000"/></w:tblGrid>
            <w:tr>
                <w:tc><w:tcPr><w:tcW w:w="1500" w:type="dxa"/></w:tcPr><w:p><w:r><w:t>短</w:t></w:r></w:p></w:tc>
                <w:tc><w:tcPr><w:tcW w:w="0" w:type="auto"/></w:tcPr><w:p><w:r><w:t>alpha beta gamma delta epsilon zeta eta theta</w:t></w:r></w:p></w:tc>
                <w:tc><w:tcPr><w:tcW w:w="2000" w:type="dxa"/></w:tcPr><w:p><w:r><w:t>中等内容文本</w:t></w:r></w:p></w:tc>
            </w:tr>
        </w:tbl>"#,
    );
    let doc = parse_document(
        &xml,
        &common::grid_styles(),
        &Theme::default(),
        &std::collections::HashMap::<String, usize>::new(),
    );
    let Some((lo, _)) = lay(&doc) else { return };
    let r0: Vec<f32> = lo.pages[0].rects.iter().take(3).map(|r| r.w).collect();
    assert!(
        (r0[0] - 75.0).abs() < 0.2,
        "tcW dxa 1500 column should stay 75pt: {r0:?}"
    );
    assert!(
        (r0[2] - 100.0).abs() < 0.2,
        "tcW dxa 2000 column should stay 100pt: {r0:?}"
    );
    assert!(
        (r0[0] + r0[1] + r0[2] - 450.0).abs() < 0.5,
        "total width must remain 450pt: {r0:?}"
    );
}

#[test]
fn table_auto_tblw_shrinks_to_content_and_honors_jc() {
    // tblW omitted / auto with tcW auto: table shrinks to preferred content width, jc shifts x.
    let make = |jc: &str| {
        let jc_xml = if jc.is_empty() {
            String::new()
        } else {
            format!(r#"<w:jc w:val="{jc}"/>"#)
        };
        let xml = body(&format!(
            r#"<w:tbl><w:tblPr><w:tblW w:w="0" w:type="auto"/>{jc_xml}</w:tblPr>
            <w:tblGrid><w:gridCol w:w="4000"/></w:tblGrid>
            <w:tr><w:tc><w:tcPr><w:tcW w:w="0" w:type="auto"/></w:tcPr><w:p><w:r><w:t>短</w:t></w:r></w:p></w:tc></w:tr></w:tbl>"#
        ));
        parse_document(
            &xml,
            &common::grid_styles(),
            &Theme::default(),
            &std::collections::HashMap::<String, usize>::new(),
        )
    };
    let body_w = make("").page.body_width();
    let mut xs = Vec::new();
    for jc in ["", "center", "right"] {
        let doc = make(jc);
        let Some((lo, _)) = lay(&doc) else { return };
        let r = &lo.pages[0].rects[0];
        assert!(
            r.w < 80.0,
            "auto tblW single short cell should shrink well below grid 200pt: {}",
            r.w
        );
        xs.push((jc, r.x, r.w));
    }
    let w = xs[0].2;
    let (center_x, right_x) = (xs[1].1, xs[2].1);
    assert!(
        (center_x - (body_w - w) * 0.5).abs() < 0.2,
        "center offset: {center_x}, w={w}, body_w={body_w}"
    );
    assert!(
        (right_x - (body_w - w + 5.4)).abs() < 0.2,
        "legacy right offset includes last-cell margin: {right_x}"
    );
}

#[test]
fn table_fixed_layout_uses_tcw_over_unequal_grid() {
    // Fixed layout where explicit dxa tcW overrides unequal tblGrid: tcW [1500,4500] -> [75pt, 225pt].
    let xml = body(
        r#"<w:tbl>
            <w:tblPr><w:tblLayout w:type="fixed"/><w:tblW w:w="0" w:type="auto"/></w:tblPr>
            <w:tblGrid><w:gridCol w:w="3000"/><w:gridCol w:w="2000"/></w:tblGrid>
            <w:tr>
                <w:tc><w:tcPr><w:tcW w:w="1500" w:type="dxa"/></w:tcPr><w:p><w:r><w:t>a</w:t></w:r></w:p></w:tc>
                <w:tc><w:tcPr><w:tcW w:w="4500" w:type="dxa"/></w:tcPr><w:p><w:r><w:t>b</w:t></w:r></w:p></w:tc>
            </w:tr>
        </w:tbl>"#,
    );
    let doc = parse_document(
        &xml,
        &common::grid_styles(),
        &Theme::default(),
        &std::collections::HashMap::<String, usize>::new(),
    );
    let Some((lo, _)) = lay(&doc) else { return };
    let r0: Vec<f32> = lo.pages[0].rects.iter().take(2).map(|r| r.w).collect();
    assert!(
        (r0[0] - 75.0).abs() < 0.1 && (r0[1] - 225.0).abs() < 0.1,
        "fixed tcW dxa overrides tblGrid: {r0:?}"
    );
}

#[test]
fn table_auto_span_cell_expands_group_width() {
    // h04-like shape: tblW auto, row 0 has gridSpan=2 long text cell, row 1 has narrow cells.
    let long = "跨列合并单元格内容撑开列宽测试文本段落";
    let xml = body(&format!(
        r#"<w:tbl>
            <w:tblPr><w:tblW w:w="0" w:type="auto"/></w:tblPr>
            <w:tblGrid><w:gridCol w:w="500"/><w:gridCol w:w="500"/><w:gridCol w:w="500"/></w:tblGrid>
            <w:tr>
                <w:tc><w:tcPr><w:tcW w:w="0" w:type="auto"/><w:gridSpan w:val="2"/></w:tcPr><w:p><w:r><w:t>{long}</w:t></w:r></w:p></w:tc>
                <w:tc><w:tcPr><w:tcW w:w="0" w:type="auto"/></w:tcPr><w:p><w:r><w:t>尾</w:t></w:r></w:p></w:tc>
            </w:tr>
            <w:tr>
                <w:tc><w:tcPr><w:tcW w:w="0" w:type="auto"/></w:tcPr><w:p><w:r><w:t>甲</w:t></w:r></w:p></w:tc>
                <w:tc><w:tcPr><w:tcW w:w="0" w:type="auto"/></w:tcPr><w:p><w:r><w:t>乙</w:t></w:r></w:p></w:tc>
                <w:tc><w:tcPr><w:tcW w:w="0" w:type="auto"/></w:tcPr><w:p><w:r><w:t>丙</w:t></w:r></w:p></w:tc>
            </w:tr>
        </w:tbl>"#
    ));
    let doc = parse_document(
        &xml,
        &common::grid_styles(),
        &Theme::default(),
        &std::collections::HashMap::<String, usize>::new(),
    );
    let Some((lo, _)) = lay(&doc) else { return };
    let r_row1: Vec<f32> = lo.pages[0]
        .rects
        .iter()
        .skip(2)
        .take(3)
        .map(|r| r.w)
        .collect();
    assert_eq!(r_row1.len(), 3);
    let pair_sum = r_row1[0] + r_row1[1];
    // Group width must cover the merged cell's preferred single-line text width plus padding.
    assert!(
        pair_sum > 180.0,
        "span group width should fit long merged text on one line: {pair_sum} ({r_row1:?})"
    );
    assert_eq!(
        lo.pages[0].lines.len(),
        5,
        "all cells should stay single-line without forced wrapping: {} lines",
        lo.pages[0].lines.len()
    );
}

#[test]
fn table_fixed_complex_span_preserves_grid_columns() {
    // Fixed table with narrow spacer columns in tblGrid and full-width gridSpan banner rows:
    // column widths must stay on tblGrid rather than averaging banner tcW or content words.
    let xml = body(
        r#"<w:tbl>
            <w:tblPr><w:tblLayout w:type="fixed"/><w:tblW w:w="4000" w:type="dxa"/><w:tblCellMar><w:left w:w="108" w:type="dxa"/><w:right w:w="108" w:type="dxa"/></w:tblCellMar></w:tblPr>
            <w:tblGrid><w:gridCol w:w="600"/><w:gridCol w:w="100"/><w:gridCol w:w="2500"/><w:gridCol w:w="800"/></w:tblGrid>
            <w:tr><w:tc><w:tcPr><w:tcW w:w="4000" w:type="dxa"/><w:gridSpan w:val="4"/></w:tcPr><w:p><w:r><w:t>BANNER</w:t></w:r></w:p></w:tc></w:tr>
            <w:tr><w:tc><w:tcPr><w:tcW w:w="700" w:type="dxa"/><w:gridSpan w:val="2"/></w:tcPr><w:p><w:r><w:t>long merged label text here</w:t></w:r></w:p></w:tc><w:tc><w:tcPr><w:tcW w:w="2500" w:type="dxa"/></w:tcPr><w:p><w:r><w:t>unbreakablelongwordcontent</w:t></w:r></w:p></w:tc><w:tc><w:tcPr><w:tcW w:w="800" w:type="dxa"/></w:tcPr><w:p><w:r><w:t>C</w:t></w:r></w:p></w:tc></w:tr>
            <w:tr><w:tc><w:tcPr><w:tcW w:w="600" w:type="dxa"/></w:tcPr><w:p><w:r><w:t>a</w:t></w:r></w:p></w:tc><w:tc><w:tcPr><w:tcW w:w="100" w:type="dxa"/></w:tcPr><w:p><w:r><w:t>b</w:t></w:r></w:p></w:tc><w:tc><w:tcPr><w:tcW w:w="2500" w:type="dxa"/></w:tcPr><w:p><w:r><w:t>c</w:t></w:r></w:p></w:tc><w:tc><w:tcPr><w:tcW w:w="800" w:type="dxa"/></w:tcPr><w:p><w:r><w:t>d</w:t></w:r></w:p></w:tc></w:tr>
        </w:tbl>"#,
    );
    let doc = parse_document(
        &xml,
        &common::grid_styles(),
        &Theme::default(),
        &std::collections::HashMap::<String, usize>::new(),
    );
    let Some((lo, _)) = lay(&doc) else {
        panic!("layout failed")
    };
    let mut rows_y: Vec<f32> = lo.pages[0].rects.iter().map(|r| r.y).collect();
    rows_y.sort_by(|a, b| a.partial_cmp(b).unwrap());
    rows_y.dedup_by(|a, b| (*a - *b).abs() < 0.5);
    let mut found: Vec<Vec<f32>> = Vec::new();
    for y in &rows_y {
        let mut row_r: Vec<_> = lo.pages[0]
            .rects
            .iter()
            .filter(|r| (r.y - *y).abs() < 0.5)
            .collect();
        row_r.sort_by(|a, b| a.x.partial_cmp(&b.x).unwrap());
        if row_r.len() == 4 {
            found.push(row_r.iter().map(|r| r.w).collect());
        }
    }
    assert!(!found.is_empty(), "expected a 4-column grid row in rects");
    let widths = &found[0];
    let want = [30.0f32, 5.0, 125.0, 40.0];
    for (w, e) in widths.iter().zip(want.iter()) {
        assert!(
            (w - e).abs() < 0.2,
            "fixed grid column drifted: got {widths:?}, want {want:?}"
        );
    }
}

#[test]
fn table_auto_pct_cells_respect_nonuniform_tblgrid_proportions() {
    // Autofit table with non-uniform tblGrid proportions and disagreeing cell tcW pct values:
    // Word keeps tblGrid column proportions scaled to the percentage tblW.
    let xml = body(
        r#"<w:tbl>
            <w:tblPr><w:tblW w:w="4000" w:type="pct"/></w:tblPr>
            <w:tblGrid><w:gridCol w:w="1200"/><w:gridCol w:w="3000"/><w:gridCol w:w="1800"/></w:tblGrid>
            <w:tr>
                <w:tc><w:tcPr><w:tcW w:w="250" w:type="pct"/></w:tcPr><w:p><w:r><w:t>a</w:t></w:r></w:p></w:tc>
                <w:tc><w:tcPr><w:tcW w:w="4500" w:type="pct"/></w:tcPr><w:p><w:r><w:t>b</w:t></w:r></w:p></w:tc>
                <w:tc><w:tcPr><w:tcW w:w="250" w:type="pct"/></w:tcPr><w:p><w:r><w:t>c</w:t></w:r></w:p></w:tc>
            </w:tr>
        </w:tbl>"#,
    );
    let doc = parse_document(
        &xml,
        &common::grid_styles(),
        &Theme::default(),
        &std::collections::HashMap::<String, usize>::new(),
    );
    let body_w = doc.page.body_width();
    let Some((lo, _)) = lay(&doc) else {
        panic!("layout failed")
    };
    let mut rs: Vec<_> = lo.pages[0].rects.iter().collect();
    rs.sort_by(|a, b| a.x.partial_cmp(&b.x).unwrap());
    assert_eq!(rs.len(), 3);
    let widths: Vec<f32> = rs.iter().map(|r| r.w).collect();
    let total = widths.iter().sum::<f32>();
    assert!(
        (widths[0] / total - 0.2).abs() < 0.01,
        "col0 ratio wrong: {widths:?}"
    );
    assert!(
        (widths[1] / total - 0.5).abs() < 0.01,
        "col1 ratio wrong: {widths:?}"
    );
    assert!(
        (widths[2] / total - 0.3).abs() < 0.01,
        "col2 ratio wrong: {widths:?}"
    );
    let want_total = body_w * 0.8;
    assert!(
        (total - want_total).abs() < 1.5,
        "table total width {total} vs expected {want_total}"
    );
}

fn calibrate_line_pitch() -> Option<f32> {
    let xml = body(
        r#"<w:tbl><w:tblGrid><w:gridCol w:w="8000"/></w:tblGrid>
        <w:tr><w:tc><w:tcPr><w:tcW w:w="8000" w:type="dxa"/></w:tcPr>
        <w:p><w:pPr><w:spacing w:before="0" w:after="0"/><w:widowControl w:val="0"/><w:rPr><w:sz w:val="22"/></w:rPr></w:pPr>
        <w:r><w:rPr><w:sz w:val="22"/></w:rPr><w:t>CALA</w:t><w:br/><w:t>CALB</w:t></w:r></w:p></w:tc></w:tr></w:tbl>"#,
    );
    let doc = parse_document(
        &xml,
        &common::grid_styles(),
        &Theme::default(),
        &std::collections::HashMap::<String, usize>::new(),
    );
    let (lo, _) = lay(&doc)?;
    let mut b_a = None;
    let mut b_b = None;
    for pg in &lo.pages {
        for l in &pg.lines {
            let t: String = l.glyphs.iter().map(|g| g.ch).collect();
            if t.contains("CALA") {
                b_a = Some(l.baseline);
            }
            if t.contains("CALB") {
                b_b = Some(l.baseline);
            }
        }
    }
    Some((b_a? - b_b?).abs())
}

fn find_baseline(lo: &ream_core::layout::Layout, needle: &str) -> Option<(usize, f32)> {
    for (pi, pg) in lo.pages.iter().enumerate() {
        for l in &pg.lines {
            let t: String = l.glyphs.iter().map(|g| g.ch).collect();
            if t.contains(needle) {
                return Some((pi, l.baseline));
            }
        }
    }
    None
}

#[test]
fn vmerge_split_loop_keeps_single_row_band_for_next_row() {
    let Some(lh) = calibrate_line_pitch() else {
        return;
    };
    // Page 500pt x 300pt, margins 20pt all round: text band height = 260pt.
    // Place the table so only 0.6*lh of page 1 remains before its bottom margin:
    // the 1-line non-vm row cannot fit and enters the row-split loop's new_page retry.
    let avail_page1 = 0.6 * lh;
    let f_twips = ((260.0 - avail_page1) * 20.0).round() as i32;
    let trh_twips = (lh * 20.0).round() as i32;
    let xml = body(&format!(
        r#"<w:p><w:pPr><w:spacing w:before="0" w:after="0" w:line="{f_twips}" w:lineRule="exact"/></w:pPr></w:p>
        <w:tbl>
          <w:tblPr><w:tblW w:w="8000" w:type="dxa"/><w:tblLayout w:type="fixed"/>
            <w:tblCellMar><w:top w:w="0" w:type="dxa"/><w:bottom w:w="0" w:type="dxa"/><w:left w:w="0" w:type="dxa"/><w:right w:w="0" w:type="dxa"/></w:tblCellMar>
          </w:tblPr>
          <w:tblGrid><w:gridCol w:w="4000"/><w:gridCol w:w="4000"/></w:tblGrid>
          <w:tr><w:trPr><w:trHeight w:val="{trh_twips}"/></w:trPr>
            <w:tc><w:tcPr><w:tcW w:w="4000" w:type="dxa"/><w:vMerge w:val="restart"/></w:tcPr>
              <w:p><w:pPr><w:spacing w:before="0" w:after="0"/><w:widowControl w:val="0"/></w:pPr><w:r><w:rPr><w:sz w:val="22"/></w:rPr><w:t>MV1</w:t><w:br/><w:t>MV2</w:t></w:r></w:p></w:tc>
            <w:tc><w:tcPr><w:tcW w:w="4000" w:type="dxa"/></w:tcPr>
              <w:p><w:pPr><w:spacing w:before="0" w:after="0"/><w:widowControl w:val="0"/></w:pPr><w:r><w:rPr><w:sz w:val="22"/></w:rPr><w:t>R21</w:t></w:r></w:p></w:tc>
          </w:tr>
          <w:tr><w:trPr><w:trHeight w:val="{trh_twips}"/></w:trPr>
            <w:tc><w:tcPr><w:tcW w:w="4000" w:type="dxa"/><w:vMerge/></w:tcPr><w:p/></w:tc>
            <w:tc><w:tcPr><w:tcW w:w="4000" w:type="dxa"/></w:tcPr>
              <w:p><w:pPr><w:spacing w:before="0" w:after="0"/><w:widowControl w:val="0"/></w:pPr><w:r><w:rPr><w:sz w:val="22"/></w:rPr><w:t>R22</w:t></w:r></w:p></w:tc>
          </w:tr>
        </w:tbl>
        <w:sectPr><w:pgSz w:w="10000" w:h="6000"/><w:pgMar w:top="400" w:right="400" w:bottom="400" w:left="400" w:header="200" w:footer="200"/></w:sectPr>"#
    ));
    let doc = parse_document(
        &xml,
        &StyleTable::default(),
        &Theme::default(),
        &std::collections::HashMap::<String, usize>::new(),
    );
    let Some((lo, _)) = lay(&doc) else { return };
    let (p_mv1, b_mv1) = find_baseline(&lo, "MV1").expect("MV1 line");
    let (p_mv2, b_mv2) = find_baseline(&lo, "MV2").expect("MV2 line");
    let (p_r21, b_r21) = find_baseline(&lo, "R21").expect("R21 line");
    let (p_r22, b_r22) = find_baseline(&lo, "R22").expect("R22 line");
    assert!(
        p_mv1 > 0,
        "merged row should move to page 2, got page {p_mv1}"
    );
    assert_eq!(
        (p_mv1, p_mv2),
        (p_r21, p_r21),
        "merged lines share row 1 page"
    );
    assert_eq!(p_r22, p_r21, "next row stays on same page");
    assert!(
        (b_mv1 - b_r21).abs() < 1.5,
        "merged first line aligns with row band 1: {b_mv1} vs {b_r21}"
    );
    assert!(
        (b_mv2 - b_r22).abs() < 1.5,
        "merged second line aligns with next row band instead of pushing it down: {b_mv2} vs {b_r22}"
    );
    assert!(
        ((b_r21 - b_r22).abs() - lh).abs() < 1.5,
        "next row band pitch should be one row height ({lh}pt), got {}",
        (b_r21 - b_r22).abs()
    );
}

#[test]
fn atleast_trheight_row_splits_when_page_space_reaches_min_height() {
    let Some(lh) = calibrate_line_pitch() else {
        return;
    };
    let h_min_pt = 2.5 * lh;
    let trh_twips = (h_min_pt * 20.0).round() as i32;

    let run_case = |avail_target: f32| -> Option<Vec<(usize, String)>> {
        let f_twips = ((260.0 - avail_target) * 20.0).round() as i32;
        let xml = body(&format!(
            r#"<w:p><w:pPr><w:spacing w:before="0" w:after="0" w:line="{f_twips}" w:lineRule="exact"/></w:pPr></w:p>
            <w:tbl>
              <w:tblPr><w:tblW w:w="8000" w:type="dxa"/><w:tblLayout w:type="fixed"/>
                <w:tblCellMar><w:top w:w="0" w:type="dxa"/><w:bottom w:w="0" w:type="dxa"/><w:left w:w="0" w:type="dxa"/><w:right w:w="0" w:type="dxa"/></w:tblCellMar>
              </w:tblPr>
              <w:tblGrid><w:gridCol w:w="8000"/></w:tblGrid>
              <w:tr><w:trPr><w:trHeight w:val="{trh_twips}"/></w:trPr>
                <w:tc><w:tcPr><w:tcW w:w="8000" w:type="dxa"/>
                  <w:tcBorders><w:top w:val="single" w:sz="4"/><w:left w:val="single" w:sz="4"/><w:bottom w:val="single" w:sz="4"/><w:right w:val="single" w:sz="4"/></w:tcBorders>
                </w:tcPr>
                  <w:p><w:pPr><w:spacing w:before="0" w:after="0"/><w:widowControl w:val="0"/></w:pPr>
                    <w:r><w:rPr><w:sz w:val="22"/></w:rPr><w:t>RL1</w:t><w:br/><w:t>RL2</w:t><w:br/><w:t>RL3</w:t><w:br/><w:t>RL4</w:t></w:r>
                  </w:p>
                </w:tc>
              </w:tr>
            </w:tbl>
            <w:sectPr><w:pgSz w:w="10000" w:h="6000"/><w:pgMar w:top="400" w:right="400" w:bottom="400" w:left="400" w:header="200" w:footer="200"/></w:sectPr>"#
        ));
        let doc = parse_document(
            &xml,
            &StyleTable::default(),
            &Theme::default(),
            &std::collections::HashMap::<String, usize>::new(),
        );
        let (lo, _) = lay(&doc)?;
        let mut found = Vec::new();
        for (pi, pg) in lo.pages.iter().enumerate() {
            for l in &pg.lines {
                let t: String = l.glyphs.iter().map(|g| g.ch).collect();
                for k in 1..=4 {
                    let tag = format!("RL{k}");
                    if t.contains(&tag) {
                        found.push((pi, tag));
                    }
                }
            }
        }
        Some(found)
    };

    // Available space 3.4*lh exceeds the 2.5*lh trHeight minimum but is smaller than
    // the full 4-line row: Word splits 3 lines on page 1 and 1 line on page 2.
    let Some(split_found) = run_case(3.4 * lh) else {
        return;
    };
    let on_first: Vec<&String> = split_found
        .iter()
        .filter(|(pi, _)| *pi == 0)
        .map(|(_, t)| t)
        .collect();
    assert_eq!(
        on_first.len(),
        3,
        "3 lines should stay on page 1 when avail >= trHeight min: {split_found:?}"
    );
    assert!(
        split_found.iter().any(|(pi, t)| *pi == 1 && t == "RL4"),
        "last line continues on page 2: {split_found:?}"
    );

    // Available space below the trHeight minimum moves the row whole to page 2.
    let Some(whole_found) = run_case(2.2 * lh) else {
        return;
    };
    assert!(
        whole_found.iter().all(|(pi, _)| *pi == 1),
        "row moves whole to page 2 when avail < trHeight min: {whole_found:?}"
    );
}

fn cpara_sp(tag: &str, before_tw: u32, after_tw: u32, ctx: bool) -> String {
    let cs = if ctx { "<w:contextualSpacing/>" } else { "" };
    format!(
        r#"<w:p><w:pPr><w:spacing w:before="{before_tw}" w:after="{after_tw}" w:line="260" w:lineRule="exact"/>{cs}<w:widowControl w:val="0"/></w:pPr><w:r><w:t>{tag}</w:t></w:r></w:p>"#
    )
}

fn cbox_sp(inner: &str) -> String {
    format!(
        r#"<w:tc><w:tcPr><w:tcW w:w="8000" w:type="dxa"/><w:tcBorders><w:top w:val="single" w:sz="4"/><w:left w:val="single" w:sz="4"/><w:bottom w:val="single" w:sz="4"/><w:right w:val="single" w:sz="4"/></w:tcBorders></w:tcPr>{inner}</w:tc>"#
    )
}

fn hborders_y(lo: &ream_core::layout::Layout, page: usize) -> Vec<f32> {
    let mut ys: Vec<f32> = lo.pages[page]
        .rects
        .iter()
        .filter(|r| r.w > 100.0 && r.h.abs() < 0.05)
        .map(|r| r.y)
        .collect();
    ys.sort_by(|a, b| b.partial_cmp(a).unwrap());
    let mut out: Vec<f32> = Vec::new();
    for y in ys {
        if out.last().is_none_or(|last| (last - y).abs() > 0.3) {
            out.push(y);
        }
    }
    out
}

fn border_above_and_below(lo: &ream_core::layout::Layout, page: usize, base: f32) -> (f32, f32) {
    let ys = hborders_y(lo, page);
    let top = *ys
        .iter()
        .filter(|&&y| y > base)
        .min_by(|a, b| a.partial_cmp(b).unwrap())
        .expect("top border above baseline");
    let bot = *ys
        .iter()
        .filter(|&&y| y < base)
        .max_by(|a, b| a.partial_cmp(b).unwrap())
        .expect("bottom border below baseline");
    (top, bot)
}

#[test]
fn cell_paragraph_spacing_before_after_max_and_contextual() {
    let tbl_xml = format!(
        r#"<w:tbl><w:tblPr><w:tblW w:w="8000" w:type="dxa"/><w:tblLayout w:type="fixed"/><w:tblCellMar><w:top w:w="0" w:type="dxa"/><w:bottom w:w="0" w:type="dxa"/><w:left w:w="60" w:type="dxa"/><w:right w:w="60" w:type="dxa"/></w:tblCellMar></w:tblPr><w:tblGrid><w:gridCol w:w="8000"/></w:tblGrid>
        <w:tr>{r1}</w:tr><w:tr>{r2}</w:tr><w:tr>{r3}</w:tr></w:tbl>"#,
        r1 = cbox_sp(&format!(
            "{}{}{}",
            cpara_sp("S1", 0, 400, false),
            cpara_sp("S2", 600, 200, false),
            cpara_sp("S3", 0, 0, false)
        )),
        r2 = cbox_sp(&format!(
            "{}{}",
            cpara_sp("S4", 300, 0, false),
            cpara_sp("S5", 0, 0, false)
        )),
        r3 = cbox_sp(&format!(
            "{}{}",
            cpara_sp("C1", 0, 400, true),
            cpara_sp("C2", 600, 300, true)
        )),
    );
    let xml = body(&format!(
        r#"{tbl_xml}<w:sectPr><w:pgSz w:w="10000" w:h="6000"/><w:pgMar w:top="400" w:right="400" w:bottom="400" w:left="400" w:header="200" w:footer="200"/></w:sectPr>"#
    ));
    let doc = parse_document(
        &xml,
        &StyleTable::default(),
        &Theme::default(),
        &std::collections::HashMap::<String, usize>::new(),
    );
    let Some((lo, _)) = lay(&doc) else { return };
    let b = |tag: &str| find_baseline(&lo, tag).map(|(_, y)| y).unwrap();
    let (b_s1, b_s2, b_s3, b_s4, b_s5, b_c1, b_c2) = (
        b("S1"),
        b("S2"),
        b("S3"),
        b("S4"),
        b("S5"),
        b("C1"),
        b("C2"),
    );

    // S1 after=20pt vs S2 before=30pt -> max = 30pt; S2 after=10pt vs S3 before=0 -> 10pt.
    assert!(
        ((b_s1 - b_s2) - 43.0).abs() < 0.5,
        "S1->S2 pitch: {}",
        b_s1 - b_s2
    );
    assert!(
        ((b_s2 - b_s3) - 23.0).abs() < 0.5,
        "S2->S3 pitch: {}",
        b_s2 - b_s3
    );

    // Row 1 outer height ~ 3*13 + 30 + 10 + 0.5 border = 79.5pt.
    let (t1, bo1) = border_above_and_below(&lo, 0, b_s2);
    assert!(((t1 - bo1) - 79.5).abs() < 1.2, "row1 height: {}", t1 - bo1);

    // S4 before=15pt shifts first baseline down by 15pt vs S1 (before=0).
    let (t2, bo2) = border_above_and_below(&lo, 0, b_s4);
    assert!(
        ((t2 - b_s4) - (t1 - b_s1) - 15.0).abs() < 0.8,
        "S4 before offset delta: {}",
        (t2 - b_s4) - (t1 - b_s1)
    );
    assert!(((b_s4 - b_s5) - 13.0).abs() < 0.5, "S4->S5 pitch");
    assert!(((t2 - bo2) - 41.5).abs() < 1.2, "row2 height: {}", t2 - bo2);

    // contextualSpacing on same-style paragraphs: gap = 0 and trailing after suppressed.
    assert!(((b_c1 - b_c2) - 13.0).abs() < 0.5, "C1->C2 pitch");
    let (t3, bo3) = border_above_and_below(&lo, 0, b_c1);
    assert!(((t3 - bo3) - 26.5).abs() < 1.2, "row3 height: {}", t3 - bo3);
}

#[test]
fn cell_first_paragraph_before_survives_explicit_page_break() {
    let xml = body(&format!(
        r#"<w:tbl><w:tblPr><w:tblW w:w="8000" w:type="dxa"/><w:tblLayout w:type="fixed"/></w:tblPr><w:tblGrid><w:gridCol w:w="8000"/></w:tblGrid><w:tr>{}</w:tr></w:tbl>
        <w:p><w:r><w:br w:type="page"/></w:r></w:p>
        <w:tbl><w:tblPr><w:tblW w:w="8000" w:type="dxa"/><w:tblLayout w:type="fixed"/></w:tblPr><w:tblGrid><w:gridCol w:w="8000"/></w:tblGrid><w:tr>{}</w:tr></w:tbl>
        <w:sectPr><w:pgSz w:w="10000" w:h="6000"/><w:pgMar w:top="400" w:right="400" w:bottom="400" w:left="400" w:header="200" w:footer="200"/></w:sectPr>"#,
        cbox_sp(&cpara_sp("PG0", 0, 0, false)),
        cbox_sp(&cpara_sp("PG1", 400, 0, false)),
    ));
    let doc = parse_document(
        &xml,
        &StyleTable::default(),
        &Theme::default(),
        &std::collections::HashMap::<String, usize>::new(),
    );
    let Some((lo, _)) = lay(&doc) else { return };
    let (pi, b_pg1) = find_baseline(&lo, "PG1").expect("PG1 baseline");
    assert_eq!(pi, 1, "second table lands on page 2");
    let (top, bot) = border_above_and_below(&lo, pi, b_pg1);
    // First line baseline sits before (20pt) + exact baseline offset (10.4pt) below row top border.
    assert!(
        ((top - b_pg1) - 30.4).abs() < 1.2,
        "PG1 baseline depth from row top: {}",
        top - b_pg1
    );
    assert!(
        ((top - bot) - 33.5).abs() < 1.2,
        "PG1 row height: {}",
        top - bot
    );
}

#[test]
fn cell_wrap_inner_w_uses_max_of_pad_and_half_border() {
    // Verified by 1-twip Word threshold sweeps: each side deducts max(cell margin, half border
    // thickness) from cell width and no extra edge inset, for fixed and autofit tables alike.
    let tbl_xml = |layout: &str, tw: u32, mar_tw: u32| {
        body(&format!(
            r#"<w:tbl><w:tblPr><w:tblW w:w="{tw}" w:type="dxa"/>{layout}<w:tblCellMar><w:left w:w="{mar_tw}" w:type="dxa"/><w:right w:w="{mar_tw}" w:type="dxa"/></w:tblCellMar></w:tblPr><w:tblGrid><w:gridCol w:w="{tw}"/></w:tblGrid><w:tr><w:tc><w:tcPr><w:tcW w:w="{tw}" w:type="dxa"/><w:tcBorders><w:left w:val="single" w:sz="24" w:space="0"/><w:right w:val="single" w:sz="24" w:space="0"/></w:tcBorders></w:tcPr><w:p><w:r><w:rPr><w:sz w:val="20"/></w:rPr><w:t>alpha beta gamma</w:t></w:r></w:p></w:tc></w:tr></w:tbl>"#
        ))
    };
    let parse_lines = |xml: &str| -> Option<(usize, f32)> {
        let doc = parse_document(
            xml,
            &StyleTable::default(),
            &Theme::default(),
            &std::collections::HashMap::<String, usize>::new(),
        );
        let (lo, _) = lay(&doc)?;
        let lines: Vec<_> = lo.pages[0]
            .lines
            .iter()
            .filter(|l| !l.glyphs.is_empty())
            .collect();
        let n = lines.len();
        let span = if n == 1 {
            let gs = &lines[0].glyphs;
            let first = gs.iter().map(|g| g.x).fold(f32::MAX, f32::min);
            let last = gs.iter().map(|g| g.x + g.adv).fold(f32::MIN, f32::max);
            last - first
        } else {
            0.0
        };
        Some((n, span))
    };

    let fixed_tag = r#"<w:tblLayout w:type="fixed"/>"#;
    // sz=24 borders are 3pt thick -> half-border is 1.5pt per side.
    // Case 1: mar=108 (5.4pt > half-border 1.5pt): deduction is 2*5.4 = 10.8pt, not 10.8 + edge_inset.
    let Some((n_ref, span)) = parse_lines(&tbl_xml("", 8000, 108)) else {
        return;
    };
    assert_eq!(n_ref, 1, "reference cell should fit on one line");
    assert!(span > 20.0, "unexpected reference span {span}");

    let tw_fit = ((span + 10.8 + 0.6) * 20.0).ceil() as u32;
    let tw_wrap = ((span + 10.8 - 0.6) * 20.0).floor() as u32;
    for layout_tag in ["", fixed_tag] {
        let Some((n_fit, _)) = parse_lines(&tbl_xml(layout_tag, tw_fit, 108)) else {
            return;
        };
        assert_eq!(
            n_fit, 1,
            "pad>half_b fit width should wrap once ({layout_tag:?})"
        );
        let Some((n_wrap, _)) = parse_lines(&tbl_xml(layout_tag, tw_wrap, 108)) else {
            return;
        };
        assert_eq!(
            n_wrap, 2,
            "pad>half_b narrow width should wrap twice ({layout_tag:?})"
        );
    }

    // Case 2: mar=0 (pad=0 < half-border 1.5pt): deduction is 2*half_b = 3.0pt.
    let tw_fit_zero = ((span + 3.0 + 0.6) * 20.0).ceil() as u32;
    let tw_wrap_zero = ((span + 3.0 - 0.6) * 20.0).floor() as u32;
    for layout_tag in ["", fixed_tag] {
        let Some((n_fit, _)) = parse_lines(&tbl_xml(layout_tag, tw_fit_zero, 0)) else {
            return;
        };
        assert_eq!(n_fit, 1, "mar=0 wide cell should fit ({layout_tag:?})");
        let Some((n_wrap, _)) = parse_lines(&tbl_xml(layout_tag, tw_wrap_zero, 0)) else {
            return;
        };
        assert_eq!(
            n_wrap, 2,
            "mar=0 must still deduct half-border per side ({layout_tag:?})"
        );
    }
}

#[test]
fn row_split_widow_keeps_cell_paragraph_together() {
    // A 22 pt atLeast floor above the natural line height of common CJK faces at 10.5 pt keeps
    // line pitch deterministic: remaining height on page 1 fits 3 x 22 pt lines of col 2, which
    // lands one line into the third paragraph (`OrphanStart ...`). widowControl moves that partial
    // paragraph to page 2 so page 1 keeps only the first two complete one-line paragraphs of col 2.
    let long_p2 = "OrphanStart lorem ipsum dolor sit amet consectetur adipiscing elit sed do eiusmod tempor incididunt ut labore et dolore magna aliqua";
    let ppr_al =
        r#"<w:pPr><w:spacing w:line="440" w:lineRule="atLeast"/><w:widowControl/></w:pPr>"#;
    let tbl = format!(
        r#"<w:tbl><w:tblPr><w:tblW w:w="10000" w:type="dxa"/><w:tblBorders><w:top w:val="single" w:sz="4"/><w:bottom w:val="single" w:sz="4"/></w:tblBorders></w:tblPr><w:tblGrid><w:gridCol w:w="3000"/><w:gridCol w:w="7000"/></w:tblGrid><w:tr><w:trPr><w:trHeight w:val="4120" w:hRule="exact"/></w:trPr><w:tc><w:p><w:r><w:t>filler</w:t></w:r></w:p></w:tc><w:tc><w:p><w:r><w:t>filler2</w:t></w:r></w:p></w:tc></w:tr><w:tr><w:tc><w:p><w:r><w:t>c1a</w:t></w:r></w:p><w:p><w:r><w:t>c1b</w:t></w:r></w:p></w:tc><w:tc><w:p>{ppr_al}<w:r><w:t>AlphaP0</w:t></w:r></w:p><w:p>{ppr_al}<w:r><w:t>BetaP1</w:t></w:r></w:p><w:p>{ppr_al}<w:r><w:t>{long_p2}</w:t></w:r></w:p></w:tc></w:tr></w:tbl><w:sectPr><w:pgSz w:w="11906" w:h="6000"/><w:pgMar w:top="200" w:right="200" w:bottom="200" w:left="200" w:header="0" w:footer="0"/></w:sectPr>"#
    );
    let doc = parse_document(
        &body(&tbl),
        &StyleTable::default(),
        &Theme::default(),
        &std::collections::HashMap::<String, usize>::new(),
    );
    let Some((lo, _)) = lay(&doc) else {
        return;
    };
    assert_eq!(lo.pages.len(), 2, "row must split across two pages");
    let page_text = |idx: usize| -> String {
        lo.pages[idx]
            .lines
            .iter()
            .flat_map(|l| l.glyphs.iter().map(|g| g.ch))
            .collect::<String>()
    };
    let p1 = page_text(0);
    let p2 = page_text(1);
    assert!(
        p1.contains("AlphaP0") && p1.contains("BetaP1"),
        "page 1 keeps p0 and p1: {p1}"
    );
    assert!(
        !p1.contains("OrphanStart"),
        "page 1 must not orphan the first line of the 3rd paragraph: {p1}"
    );
    assert!(
        p1.contains("c1b") && p2.contains("OrphanStart"),
        "page 1 keeps both c1 lines and page 2 starts with the whole paragraph: p1={p1} p2={p2}"
    );
}

#[test]
fn row_split_budget_respects_atleast_line_band_floor() {
    // Remaining budget is 23.5pt: two default-spaced 10pt lines (~23pt together) would squeeze
    // in on their own, but a sibling cell with atLeast 12.5pt sets a 12.5pt line band floor.
    let tbl = r#"<w:tbl><w:tblPr><w:tblW w:w="8000" w:type="dxa"/><w:tblBorders><w:top w:val="single" w:sz="4"/><w:bottom w:val="single" w:sz="4"/></w:tblBorders></w:tblPr><w:tblGrid><w:gridCol w:w="4000"/><w:gridCol w:w="4000"/></w:tblGrid><w:tr><w:trPr><w:trHeight w:val="5120" w:hRule="exact"/></w:trPr><w:tc><w:p><w:r><w:t>filler</w:t></w:r></w:p></w:tc><w:tc><w:p><w:r><w:t>filler2</w:t></w:r></w:p></w:tc></w:tr><w:tr><w:tc><w:p><w:r><w:rPr><w:sz w:val="20"/></w:rPr><w:t>FirstLine</w:t></w:r></w:p><w:p><w:r><w:rPr><w:sz w:val="20"/></w:rPr><w:t>SecondLine</w:t></w:r></w:p></w:tc><w:tc><w:p><w:pPr><w:spacing w:line="250" w:lineRule="atLeast"/></w:pPr><w:r><w:rPr><w:sz w:val="20"/></w:rPr><w:t>OtherCol</w:t></w:r></w:p></w:tc></w:tr></w:tbl><w:sectPr><w:pgSz w:w="11906" w:h="6000"/><w:pgMar w:top="200" w:right="200" w:bottom="200" w:left="200" w:header="0" w:footer="0"/></w:sectPr>"#;
    let doc = parse_document(
        &body(tbl),
        &StyleTable::default(),
        &Theme::default(),
        &std::collections::HashMap::<String, usize>::new(),
    );
    let Some((lo, _)) = lay(&doc) else {
        return;
    };
    assert_eq!(lo.pages.len(), 2, "row must split across two pages");
    let page_text = |idx: usize| -> String {
        lo.pages[idx]
            .lines
            .iter()
            .flat_map(|l| l.glyphs.iter().map(|g| g.ch))
            .collect::<String>()
    };
    let p1 = page_text(0);
    let p2 = page_text(1);
    assert!(p1.contains("FirstLine"), "first line fits on page 1: {p1}");
    assert!(
        !p1.contains("SecondLine") && p2.contains("SecondLine"),
        "second line must move to page 2 under the atLeast line band floor: p1={p1} p2={p2}"
    );
}
