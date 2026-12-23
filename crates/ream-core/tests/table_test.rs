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
    Some(layout(doc, &set, &std::collections::HashMap::new(), 10.5))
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
    assert_eq!(page.rects.len(), 4, "两行两列应有四个单元格框");
    assert_eq!(page.lines.len(), 4, "每个单元格各一条文本行");
    let g: Vec<char> = page.lines[0].glyphs.iter().map(|x| x.ch).collect();
    assert_eq!(g, vec!['甲', '乙']);
    let g2: Vec<char> = page.lines[1].glyphs.iter().map(|x| x.ch).collect();
    assert_eq!(g2, vec!['丙', '丁']);
    // 第二列的起点应落在第一列宽度之后
    let third = page.lines[1].glyphs.first().unwrap();
    assert!(third.x > 200.0 && third.x < 230.0, "x {}", third.x);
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
    assert!(st.pages >= 2, "70 行应跨页，实际 {} 页", st.pages);
    for p in &lo.pages {
        for r in &p.rects {
            assert!(
                r.y >= 60.0 && r.y + r.h <= 800.0,
                "框超出页面 {:?}",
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
    assert!(st.pages >= 2, "单行高内容应切片跨页，实际 {} 页", st.pages);
    for p in &lo.pages {
        for r in &p.rects {
            assert!(
                r.y >= -0.5 && r.y + r.h <= lo.page.height + 0.5,
                "框越界 {:?}",
                (r.y, r.h)
            );
        }
    }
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
