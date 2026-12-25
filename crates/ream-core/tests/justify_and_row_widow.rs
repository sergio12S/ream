mod common;

use ream_core::doc::parse_document;
use ream_core::layout::layout;
use ream_core::styles::StyleTable;
use ream_core::theme::Theme;

fn body_with_sect(inner: &str) -> String {
    format!(
        r#"<?xml version="1.0"?><w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body>{inner}<w:sectPr><w:pgSz w:w="22000" w:h="16838"/><w:pgMar w:top="1440" w:right="1440" w:bottom="1440" w:left="1440"/></w:sectPr></w:body></w:document>"#
    )
}

fn lay(body_xml: &str) -> Option<ream_core::layout::Layout> {
    let path = common::font_path()?;
    let set = ream_core::font::FontSet::new(&path)?;
    let doc = parse_document(
        body_xml,
        &StyleTable::default(),
        &Theme::default(),
        &std::collections::HashMap::<String, usize>::new(),
    );
    Some(
        layout(
            &doc,
            &set,
            &std::collections::HashMap::new(),
            10.5,
            &std::collections::HashMap::new(),
        )
        .0,
    )
}

#[test]
fn justified_squeezes_small_word_overhang_into_one_line() {
    let text = "alpha beta gamma delta epsilon zeta endword";
    // Measure the natural unstretched width of the whole string on a very wide measure.
    let wide = body_with_sect(&format!(
        r#"<w:p><w:pPr><w:spacing w:before="0" w:after="0"/><w:jc w:val="left"/><w:rPr><w:sz w:val="24"/></w:rPr></w:pPr><w:r><w:rPr><w:sz w:val="24"/></w:rPr><w:t>{text}</w:t></w:r></w:p>"#
    ));
    let Some(lw) = lay(&wide) else { return };
    assert_eq!(lw.pages[0].lines.len(), 1, "wide measure keeps one line");
    let line = &lw.pages[0].lines[0];
    let natural_w = line.glyphs.last().map(|g| g.x + g.adv).unwrap_or(0.0);
    let space_nat = line
        .glyphs
        .iter()
        .find(|g| g.ch == ' ')
        .map(|g| g.adv)
        .unwrap_or(0.0);
    assert!(natural_w > 100.0 && space_nat > 1.0);

    // First line text area starts at 72pt (left margin); page body width is 22000/20 - 2*72 = 956 pt.
    // Aim for ~0.8% overrun of the measure: within the squeeze band and space floor.
    let target_budget = natural_w / 1.008;
    let body_w = 22000.0 / 20.0 - 144.0;
    let right_twips = ((body_w - target_budget) * 20.0).round() as u32;
    let narrow = body_with_sect(&format!(
        r#"<w:p><w:pPr><w:spacing w:before="0" w:after="0"/><w:ind w:right="{right_twips}"/><w:jc w:val="both"/><w:rPr><w:sz w:val="24"/></w:rPr></w:pPr><w:r><w:rPr><w:sz w:val="24"/></w:rPr><w:t>{text}</w:t></w:r></w:p>"#
    ));
    let Some(ln) = lay(&narrow) else { return };
    assert_eq!(
        ln.pages[0].lines.len(),
        1,
        "small whole-word overrun should squeeze spaces and fit on one line"
    );
    let sl = &ln.pages[0].lines[0];
    for g in sl.glyphs.iter().filter(|g| g.ch == ' ') {
        assert!(
            g.adv < space_nat - 0.01 && g.adv >= space_nat * 0.74,
            "space advance {} should be slightly squeezed from {}",
            g.adv,
            space_nat
        );
    }
}

#[test]
fn justified_squeezes_moderate_overhang_within_new_band() {
    let text = "alpha beta gamma delta epsilon zeta endword";
    let wide = body_with_sect(&format!(
        r#"<w:p><w:pPr><w:spacing w:before="0" w:after="0"/><w:jc w:val="left"/><w:rPr><w:sz w:val="24"/></w:rPr></w:pPr><w:r><w:rPr><w:sz w:val="24"/></w:rPr><w:t>{text}</w:t></w:r></w:p>"#
    ));
    let Some(lw) = lay(&wide) else { return };
    let line = &lw.pages[0].lines[0];
    let natural_w = line.glyphs.last().map(|g| g.x + g.adv).unwrap_or(0.0);
    let space_nat = line
        .glyphs
        .iter()
        .find(|g| g.ch == ' ')
        .map(|g| g.adv)
        .unwrap_or(0.0);
    assert!(natural_w > 100.0 && space_nat > 1.0);

    // ~1.65% overrun lies above the old 1.4% band and inside the 1.8% band.
    let target_budget = natural_w / 1.0165;
    let body_w = 22000.0 / 20.0 - 144.0;
    let right_twips = ((body_w - target_budget) * 20.0).round() as u32;
    let narrow = body_with_sect(&format!(
        r#"<w:p><w:pPr><w:spacing w:before="0" w:after="0"/><w:ind w:right="{right_twips}"/><w:jc w:val="both"/><w:rPr><w:sz w:val="24"/></w:rPr></w:pPr><w:r><w:rPr><w:sz w:val="24"/></w:rPr><w:t>{text}</w:t></w:r></w:p>"#
    ));
    let Some(ln) = lay(&narrow) else { return };
    assert_eq!(
        ln.pages[0].lines.len(),
        1,
        "moderate word overrun should compress spaces within the 1.8% band"
    );
    let sl = &ln.pages[0].lines[0];
    for g in sl.glyphs.iter().filter(|g| g.ch == ' ') {
        assert!(
            g.adv < space_nat - 0.01 && g.adv >= space_nat * 0.70 - 0.02,
            "space advance {} should be compressed without crossing the 0.70 floor from {}",
            g.adv,
            space_nat
        );
    }
}

#[test]
fn justified_wraps_word_when_overhang_exceeds_squeeze_band() {
    let text = "alpha beta gamma delta epsilon zeta endword";
    let wide = body_with_sect(&format!(
        r#"<w:p><w:pPr><w:spacing w:before="0" w:after="0"/><w:jc w:val="left"/><w:rPr><w:sz w:val="24"/></w:rPr></w:pPr><w:r><w:rPr><w:sz w:val="24"/></w:rPr><w:t>{text}</w:t></w:r></w:p>"#
    ));
    let Some(lw) = lay(&wide) else { return };
    let line = &lw.pages[0].lines[0];
    let natural_w = line.glyphs.last().map(|g| g.x + g.adv).unwrap_or(0.0);
    // ~3% overrun exceeds the relative squeeze band and must wrap normally.
    let target_budget = natural_w / 1.03;
    let body_w = 22000.0 / 20.0 - 144.0;
    let right_twips = ((body_w - target_budget) * 20.0).round() as u32;
    let narrow = body_with_sect(&format!(
        r#"<w:p><w:pPr><w:spacing w:before="0" w:after="0"/><w:ind w:right="{right_twips}"/><w:jc w:val="both"/><w:rPr><w:sz w:val="24"/></w:rPr></w:pPr><w:r><w:rPr><w:sz w:val="24"/></w:rPr><w:t>{text}</w:t></w:r></w:p>"#
    ));
    let Some(ln) = lay(&narrow) else { return };
    assert_eq!(
        ln.pages[0].lines.len(),
        2,
        "large overrun above the squeeze band must wrap instead of over-squeezing spaces"
    );
    let second_txt: String = ln.pages[0].lines[1].glyphs.iter().map(|g| g.ch).collect();
    assert_eq!(second_txt.trim(), "endword");
}

#[test]
fn table_cell_justified_squeeze_keeps_stricter_space_floor_than_body() {
    // Multiple spaces so (0.25..0.30)*space_base exceeds twip quantization on every font.
    let text = "alpha beta gamma delta epsilon zeta eta theta iota";
    let line_count_body = |width_tw: u32| -> Option<usize> {
        let right_mar = 22000u32 - 1440 - width_tw;
        let xml = format!(
            r#"<?xml version="1.0"?><w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body><w:p><w:pPr><w:spacing w:before="0" w:after="0"/><w:jc w:val="both"/><w:rPr><w:sz w:val="24"/></w:rPr></w:pPr><w:r><w:rPr><w:sz w:val="24"/></w:rPr><w:t>{text}</w:t></w:r></w:p><w:sectPr><w:pgSz w:w="22000" w:h="16838"/><w:pgMar w:top="1440" w:right="{right_mar}" w:bottom="1440" w:left="1440"/></w:sectPr></w:body></w:document>"#
        );
        let l = lay(&xml)?;
        Some(
            l.pages[0]
                .lines
                .iter()
                .filter(|l| !l.glyphs.is_empty())
                .count(),
        )
    };
    // Zero margins and nil borders -> cell inner measure equals width_tw/20 exactly.
    let line_count_cell = |width_tw: u32| -> Option<usize> {
        let xml = body_with_sect(&format!(
            r#"<w:tbl><w:tblPr><w:tblW w:w="{width_tw}" w:type="dxa"/><w:tblLayout w:type="fixed"/><w:tblBorders><w:top w:val="nil"/><w:left w:val="nil"/><w:bottom w:val="nil"/><w:right w:val="nil"/><w:insideH w:val="nil"/><w:insideV w:val="nil"/></w:tblBorders><w:tblCellMar><w:left w:w="0" w:type="dxa"/><w:right w:w="0" w:type="dxa"/></w:tblCellMar></w:tblPr><w:tblGrid><w:gridCol w:w="{width_tw}"/></w:tblGrid><w:tr><w:tc><w:tcPr><w:tcW w:w="{width_tw}" w:type="dxa"/></w:tcPr><w:p><w:pPr><w:spacing w:before="0" w:after="0"/><w:jc w:val="both"/><w:rPr><w:sz w:val="24"/></w:rPr></w:pPr><w:r><w:rPr><w:sz w:val="24"/></w:rPr><w:t>{text}</w:t></w:r></w:p></w:tc></w:tr></w:tbl>"#
        ));
        let l = lay(&xml)?;
        Some(
            l.pages[0]
                .lines
                .iter()
                .filter(|l| !l.glyphs.is_empty())
                .count(),
        )
    };
    let min_one_line = |f: &dyn Fn(u32) -> Option<usize>| -> Option<u32> {
        if f(500)? != 1 || f(30000)? != 1 {
            return None;
        }
        let (mut lo, mut hi) = (500u32, 30000u32);
        while hi - lo > 1 {
            let mid = (lo + hi) / 2;
            if f(mid)? == 1 {
                hi = mid;
            } else {
                lo = mid;
            }
        }
        Some(hi)
    };

    let Some(body_min) = min_one_line(&line_count_body) else {
        return;
    };
    let Some(cell_min) = min_one_line(&line_count_cell) else {
        return;
    };
    assert!(
        body_min < cell_min,
        "body (0.70 floor) must reach a single line at a narrower budget than cell (0.75 floor): \
         body_min={body_min} cell_min={cell_min}"
    );
    let mid = (body_min + cell_min) / 2;
    assert_eq!(line_count_body(mid), Some(1));
    assert_eq!(line_count_cell(mid), Some(2));
}

#[test]
fn table_row_split_honors_widow_control_for_cell_paragraph() {
    // Fixed page height 16838/20 = 841.9 pt, top/bottom margins 72 pt -> 697.9 pt text area.
    // Leading exact-height paragraph leaves 36 pt of page 1: room for one 24 pt exact line, never two.
    let nil_borders = r#"<w:tblBorders><w:top w:val="nil"/><w:left w:val="nil"/><w:bottom w:val="nil"/><w:right w:val="nil"/><w:insideH w:val="nil"/><w:insideV w:val="nil"/></w:tblBorders>"#;
    for widow_on in [true, false] {
        let widow_el = if widow_on {
            "<w:widowControl/>"
        } else {
            "<w:widowControl w:val=\"0\"/>"
        };
        let inner = format!(
            r#"<w:p><w:pPr><w:spacing w:before="0" w:after="0" w:line="13238" w:lineRule="exact"/></w:pPr><w:r><w:t>Lead</w:t></w:r></w:p><w:tbl><w:tblPr><w:tblW w:w="6000" w:type="dxa"/><w:tblLayout w:type="fixed"/>{nil_borders}<w:tblCellMar><w:left w:w="0" w:type="dxa"/><w:right w:w="0" w:type="dxa"/><w:top w:w="0" w:type="dxa"/><w:bottom w:w="0" w:type="dxa"/></w:tblCellMar></w:tblPr><w:tblGrid><w:gridCol w:w="6000"/></w:tblGrid><w:tr><w:tc><w:tcPr><w:tcW w:w="6000" w:type="dxa"/></w:tcPr><w:p><w:pPr>{widow_el}<w:spacing w:before="0" w:after="0" w:line="480" w:lineRule="exact"/></w:pPr><w:r><w:rPr><w:sz w:val="20"/></w:rPr><w:t>Firstline</w:t></w:r><w:r><w:br/></w:r><w:r><w:rPr><w:sz w:val="20"/></w:rPr><w:t>Secondline</w:t></w:r></w:p></w:tc></w:tr></w:tbl>"#
        );
        let xml = format!(
            r#"<?xml version="1.0"?><w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body>{inner}<w:sectPr><w:pgSz w:w="11906" w:h="16838"/><w:pgMar w:top="1440" w:right="1440" w:bottom="1440" w:left="1440"/></w:sectPr></w:body></w:document>"#
        );
        let Some(l) = lay(&xml) else { return };
        let page_txt = |p: usize| -> String {
            l.pages[p]
                .lines
                .iter()
                .flat_map(|ln| ln.glyphs.iter().map(|g| g.ch))
                .collect()
        };
        assert!(l.pages.len() >= 2, "row should span two pages");
        let p0 = page_txt(0);
        let p1 = page_txt(1);
        if widow_on {
            assert!(
                !p0.contains("Firstline") && p1.contains("Firstline") && p1.contains("Secondline"),
                "widowControl keeps both lines of a two-line cell paragraph together: p0={p0:?} p1={p1:?}"
            );
        } else {
            assert!(
                p0.contains("Firstline") && !p0.contains("Secondline") && p1.contains("Secondline"),
                "without widowControl one line stays on page 1 and one moves: p0={p0:?} p1={p1:?}"
            );
        }
    }
}
