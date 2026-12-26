mod common;

use ream_core::doc::parse_document;
use ream_core::layout::{layout, Layout};
use ream_core::styles::StyleTable;
use ream_core::theme::Theme;

fn body(inner: &str) -> String {
    format!(
        r#"<?xml version="1.0"?><w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body>{}<w:sectPr><w:pgSz w:w="11906" w:h="16838"/><w:pgMar w:top="1440" w:right="1440" w:bottom="1440" w:left="1440" w:header="720" w:footer="720" w:gutter="0"/></w:sectPr></w:body></w:document>"#,
        inner
    )
}

fn tbl_pr(extra: &str) -> String {
    format!(
        r#"<w:tblPr><w:tblW w:w="0" w:type="auto"/><w:tblCellMar><w:left w:w="108" w:type="dxa"/><w:right w:w="108" w:type="dxa"/></w:tblCellMar><w:tblBorders><w:top w:val="single" w:sz="4" w:space="0" w:color="000000"/><w:left w:val="single" w:sz="4" w:space="0" w:color="000000"/><w:bottom w:val="single" w:sz="4" w:space="0" w:color="000000"/><w:right w:val="single" w:sz="4" w:space="0" w:color="000000"/><w:insideH w:val="single" w:sz="4" w:space="0" w:color="000000"/><w:insideV w:val="single" w:sz="4" w:space="0" w:color="000000"/></w:tblBorders>{extra}</w:tblPr>"#
    )
}

fn dxa_tc(text: &str, w: i32, span: i32) -> String {
    let gs = if span > 1 {
        format!(r#"<w:gridSpan w:val="{span}"/>"#)
    } else {
        String::new()
    };
    format!(
        r#"<w:tc><w:tcPr><w:tcW w:w="{w}" w:type="dxa"/>{gs}</w:tcPr><w:p><w:r><w:rPr><w:sz w:val="21"/></w:rPr><w:t>{text}</w:t></w:r></w:p></w:tc>"#
    )
}

fn lay(doc: &ream_core::model::Doc) -> Option<Layout> {
    let path = common::font_path()?;
    let set = ream_core::font::FontSet::new(&path)?;
    let (lo, _) = layout(
        doc,
        &set,
        &std::collections::HashMap::new(),
        10.5,
        &std::collections::HashMap::new(),
    );
    Some(lo)
}

fn parse(xml: &str, compat_mode: u32) -> ream_core::model::Doc {
    let mut doc = parse_document(
        xml,
        &StyleTable::default(),
        &Theme::default(),
        &std::collections::HashMap::<String, usize>::new(),
    );
    doc.compat_mode = compat_mode;
    doc
}

/// Widths of the cell frames on the row that has `ncols` separate cell rects.
fn unmerged_row_widths(lo: &Layout, ncols: usize) -> Vec<f32> {
    let mut rows: Vec<(i32, Vec<f32>)> = Vec::new();
    for r in &lo.pages[0].rects {
        let key = (r.y * 10.0).round() as i32;
        if let Some(entry) = rows.iter_mut().find(|(k, _)| *k == key) {
            entry.1.push(r.w);
        } else {
            rows.push((key, vec![r.w]));
        }
    }
    for (_, mut ws) in rows {
        if ws.len() == ncols {
            return std::mem::take(&mut ws);
        }
    }
    panic!("no row with {ncols} cell rects found");
}

fn assert_widths(actual: &[f32], expected_pt: &[f32], tol: f32) {
    assert_eq!(actual.len(), expected_pt.len(), "widths {actual:?}");
    for (i, (a, e)) in actual.iter().zip(expected_pt).enumerate() {
        assert!(
            (a - e).abs() <= tol,
            "col {i} width {a}pt != expected {e}pt (tol {tol}): {actual:?} vs {expected_pt:?}"
        );
    }
}

#[test]
fn tbl_ind_left_border_offset_depends_on_compat_mode() {
    let grid = r#"<w:tblGrid><w:gridCol w:w="4000"/></w:tblGrid>"#;
    let row = format!(r#"<w:tr>{}</w:tr>"#, dxa_tc("中", 4000, 1));

    let make_tbl = |ind_twips: Option<i32>| {
        let extra = match ind_twips {
            Some(v) => format!(r#"<w:tblInd w:w="{v}" w:type="dxa"/>"#),
            None => String::new(),
        };
        format!(r#"<w:tbl>{}{grid}{row}</w:tbl>"#, tbl_pr(&extra))
    };

    let ref_tbl = make_tbl(None);
    let mut ref_x = Vec::new();
    for cm in [14u32, 15] {
        let lo = lay(&parse(&body(&ref_tbl), cm)).expect("layout");
        ref_x.push(lo.pages[0].rects[0].x);
    }
    assert!(
        (ref_x[1] - ref_x[0] - 0.25).abs() < 0.01,
        "modern omitted tblInd places the outside of the half-point rule at the margin: {ref_x:?}"
    );

    // Explicit tblInd = 400 twips (20 pt); first-cell left margin = 108 twips (5.4 pt).
    // compatibilityMode >= 15 puts the border at tblInd; mode < 15 puts it at tblInd - pad_l.
    let ind_tbl = make_tbl(Some(400));
    let lo15 = lay(&parse(&body(&ind_tbl), 15)).expect("layout");
    let lo14 = lay(&parse(&body(&ind_tbl), 14)).expect("layout");
    let x15 = lo15.pages[0].rects[0].x;
    let x14 = lo14.pages[0].rects[0].x;
    assert!(
        (x15 - ref_x[1] - 20.0).abs() < 0.1,
        "cm15 border offset from margin should be 20pt: x15={x15} ref={}",
        ref_x[1]
    );
    assert!(
        (x14 - ref_x[0] - (20.0 - 5.4)).abs() < 0.1,
        "cm14 border offset from margin should be 14.6pt: x14={x14} ref={}",
        ref_x[0]
    );
}

#[test]
fn autofit_dxa_span_raises_last_covered_column() {
    // Span 2 with tcW dxa 9000 on a [3000, 3000, 3000] grid, tblW dxa 9000.
    let xml = body(&format!(
        r#"<w:tbl><w:tblPr><w:tblW w:w="9000" w:type="dxa"/><w:tblCellMar><w:left w:w="108" w:type="dxa"/><w:right w:w="108" w:type="dxa"/></w:tblCellMar><w:tblBorders><w:top w:val="single" w:sz="4"/><w:left w:val="single" w:sz="4"/><w:bottom w:val="single" w:sz="4"/><w:right w:val="single" w:sz="4"/><w:insideH w:val="single" w:sz="4"/><w:insideV w:val="single" w:sz="4"/></w:tblBorders></w:tblPr>
        <w:tblGrid><w:gridCol w:w="3000"/><w:gridCol w:w="3000"/><w:gridCol w:w="3000"/></w:tblGrid>
        <w:tr>{}{}</w:tr>
        <w:tr>{}{}{}</w:tr></w:tbl>"#,
        dxa_tc("短", 9000, 2),
        dxa_tc("短", 3000, 1),
        dxa_tc("短", 3000, 1),
        dxa_tc("短", 3000, 1),
        dxa_tc("短", 3000, 1),
    ));
    let lo = lay(&parse(&xml, 15)).expect("layout");
    // Word gridCol ground truth: [2280, 4440, 2280] twips.
    assert_widths(&unmerged_row_widths(&lo, 3), &[114.0, 222.0, 114.0], 0.1);
}

#[test]
fn autofit_dxa_span_in_middle_columns_keeps_leading_column() {
    // Span 2 at columns 1..3 with tcW dxa 9000 on [2000, 2000, 5000], tblW dxa 9000.
    let xml = body(&format!(
        r#"<w:tbl><w:tblPr><w:tblW w:w="9000" w:type="dxa"/><w:tblCellMar><w:left w:w="108" w:type="dxa"/><w:right w:w="108" w:type="dxa"/></w:tblCellMar><w:tblBorders><w:top w:val="single" w:sz="4"/><w:left w:val="single" w:sz="4"/><w:bottom w:val="single" w:sz="4"/><w:right w:val="single" w:sz="4"/><w:insideH w:val="single" w:sz="4"/><w:insideV w:val="single" w:sz="4"/></w:tblBorders></w:tblPr>
        <w:tblGrid><w:gridCol w:w="2000"/><w:gridCol w:w="2000"/><w:gridCol w:w="5000"/></w:tblGrid>
        <w:tr>{}{}</w:tr>
        <w:tr>{}{}{}</w:tr></w:tbl>"#,
        dxa_tc("短", 2000, 1),
        dxa_tc("短", 9000, 2),
        dxa_tc("短", 2000, 1),
        dxa_tc("短", 2000, 1),
        dxa_tc("短", 5000, 1),
    ));
    let lo = lay(&parse(&xml, 15)).expect("layout");
    // Word gridCol ground truth: [1676, 1676, 5648] twips.
    assert_widths(&unmerged_row_widths(&lo, 3), &[83.8, 83.8, 282.4], 0.15);
}

#[test]
fn autofit_four_column_irregular_span_matches_word_grid() {
    // Span 3 at columns 0..3 with tcW dxa 12000 on [3000, 1000, 2000, 2000], tblW dxa 8000.
    let xml = body(&format!(
        r#"<w:tbl><w:tblPr><w:tblW w:w="8000" w:type="dxa"/><w:tblCellMar><w:left w:w="108" w:type="dxa"/><w:right w:w="108" w:type="dxa"/></w:tblCellMar><w:tblBorders><w:top w:val="single" w:sz="4"/><w:left w:val="single" w:sz="4"/><w:bottom w:val="single" w:sz="4"/><w:right w:val="single" w:sz="4"/><w:insideH w:val="single" w:sz="4"/><w:insideV w:val="single" w:sz="4"/></w:tblBorders></w:tblPr>
        <w:tblGrid><w:gridCol w:w="3000"/><w:gridCol w:w="1000"/><w:gridCol w:w="2000"/><w:gridCol w:w="2000"/></w:tblGrid>
        <w:tr>{}{}</w:tr>
        <w:tr>{}{}{}{}</w:tr></w:tbl>"#,
        dxa_tc("短", 12000, 3),
        dxa_tc("短", 2000, 1),
        dxa_tc("短", 3000, 1),
        dxa_tc("短", 1000, 1),
        dxa_tc("短", 2000, 1),
        dxa_tc("短", 2000, 1),
    ));
    let lo = lay(&parse(&xml, 15)).expect("layout");
    // Word gridCol ground truth: [1744, 720, 4304, 1232] twips.
    assert_widths(
        &unmerged_row_widths(&lo, 4),
        &[87.2, 36.0, 215.2, 61.6],
        0.15,
    );
}

#[test]
fn autofit_mixed_pct_table_width_cap_follows_compat_mode() {
    let cell_pct = |frac: i32| {
        format!(
            r#"<w:tc><w:tcPr><w:tcW w:w="{frac}" w:type="pct"/></w:tcPr><w:p><w:r><w:rPr><w:sz w:val="21"/></w:rPr><w:t>短</w:t></w:r></w:p></w:tc>"#
        )
    };
    let cell_auto = r#"<w:tc><w:tcPr><w:tcW w:w="0" w:type="auto"/></w:tcPr><w:p><w:r><w:rPr><w:sz w:val="21"/></w:rPr><w:t>中文测试文本长度用于撑开自动列宽内容宽度使其超过页面预算</w:t></w:r></w:p></w:tc>"#.to_string();
    let xml = body(&format!(
        r#"<w:tbl>{}<w:tblGrid><w:gridCol w:w="2000"/><w:gridCol w:w="2000"/><w:gridCol w:w="5000"/></w:tblGrid><w:tr>{}{}{}</w:tr></w:tbl>"#,
        tbl_pr(""),
        cell_pct(1500),
        cell_pct(1000),
        cell_auto
    ));
    let lo14 = lay(&parse(&xml, 14)).expect("layout");
    let lo15 = lay(&parse(&xml, 15)).expect("layout");
    let w14: f32 = unmerged_row_widths(&lo14, 3).iter().sum();
    let w15: f32 = unmerged_row_widths(&lo15, 3).iter().sum();
    // base_tw = 9026 - 10 = 9016 twips (450.8 pt); cm < 15 adds 108-twip left cell margin (9124 twips = 456.2 pt).
    assert!(
        (w15 - 450.8).abs() < 0.15,
        "cm15 autofit cap should be 450.8pt, got {w15}"
    );
    assert!(
        (w14 - 456.2).abs() < 0.15,
        "cm14 autofit cap should be 456.2pt, got {w14}"
    );
}

#[test]
fn autofit_all_pct_columns_share_table_width_by_fraction() {
    // Three 30% columns on an auto-width table with 3-character CJK text:
    // each column's preferred content width is 3*210 + 216 = 846 twips -> 846 / 0.9 = 940 twips (47 pt).
    let cell_pct = || r#"<w:tc><w:tcPr><w:tcW w:w="1500" w:type="pct"/></w:tcPr><w:p><w:r><w:rPr><w:sz w:val="21"/></w:rPr><w:t>中文字</w:t></w:r></w:p></w:tc>"#;
    let xml = body(&format!(
        r#"<w:tbl>{}<w:tblGrid><w:gridCol w:w="3000"/><w:gridCol w:w="3000"/><w:gridCol w:w="3000"/></w:tblGrid><w:tr>{}{}{}</w:tr></w:tbl>"#,
        tbl_pr(""),
        cell_pct(),
        cell_pct(),
        cell_pct()
    ));
    let lo = lay(&parse(&xml, 15)).expect("layout");
    assert_widths(&unmerged_row_widths(&lo, 3), &[47.0, 47.0, 47.0], 0.2);
}
