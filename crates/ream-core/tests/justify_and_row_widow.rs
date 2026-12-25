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
            g.adv < space_nat - 0.01 && g.adv >= space_nat * 0.75 - 1e-4,
            "space advance {} should be slightly squeezed without crossing the 0.75 floor from {}",
            g.adv,
            space_nat
        );
    }
}

#[test]
fn justified_squeezes_moderate_overhang_within_two_percent_band() {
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

    // Pick a space cut that stays both above the 0.75 space floor (ratio 0.77) and inside the
    // 2.0% relative band (rel <= 1.6%), so both bounds hold across fonts of any space width.
    let n_spaces = line.glyphs.iter().filter(|g| g.ch == ' ').count() as f32;
    let space_base = n_spaces * space_nat;
    let need = (space_base * 0.23).min(natural_w * (0.016 / 1.016));
    let target_budget = natural_w - need;
    let body_w = 22000.0 / 20.0 - 144.0;
    let right_twips = ((body_w - target_budget) * 20.0).round() as u32;
    let narrow = body_with_sect(&format!(
        r#"<w:p><w:pPr><w:spacing w:before="0" w:after="0"/><w:ind w:right="{right_twips}"/><w:jc w:val="both"/><w:rPr><w:sz w:val="24"/></w:rPr></w:pPr><w:r><w:rPr><w:sz w:val="24"/></w:rPr><w:t>{text}</w:t></w:r></w:p>"#
    ));
    let Some(ln) = lay(&narrow) else { return };
    assert_eq!(
        ln.pages[0].lines.len(),
        1,
        "moderate word overrun should compress spaces within the 2.0% body band"
    );
    let sl = &ln.pages[0].lines[0];
    for g in sl.glyphs.iter().filter(|g| g.ch == ' ') {
        assert!(
            g.adv < space_nat - 0.01 && g.adv >= space_nat * 0.75 - 1e-4,
            "space advance {} should be compressed without crossing the 0.75 floor from {}",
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
fn body_justified_squeeze_honors_floor_and_separate_cell_rel_band() {
    // Part A: four long words and three spaces -> 0.25*space_base is well inside the 2.0%
    // relative band on every base font, so the 0.75 word-space floor governs the fold point.
    let text_a = "internationalization extraordinarily comprehensive characterization";
    let body_count = |text: &str, width_tw: u32| -> Option<(usize, f32)> {
        let right_mar = 22000u32 - 1440 - width_tw;
        let xml = format!(
            r#"<?xml version="1.0"?><w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body><w:p><w:pPr><w:spacing w:before="0" w:after="0"/><w:jc w:val="both"/><w:rPr><w:sz w:val="24"/></w:rPr></w:pPr><w:r><w:rPr><w:sz w:val="24"/></w:rPr><w:t>{text}</w:t></w:r></w:p><w:sectPr><w:pgSz w:w="22000" w:h="16838"/><w:pgMar w:top="1440" w:right="{right_mar}" w:bottom="1440" w:left="1440"/></w:sectPr></w:body></w:document>"#
        );
        let l = lay(&xml)?;
        let lines: Vec<_> = l.pages[0]
            .lines
            .iter()
            .filter(|l| !l.glyphs.is_empty())
            .collect();
        let min_sp = lines
            .iter()
            .flat_map(|l| l.glyphs.iter())
            .filter(|g| g.ch == ' ')
            .map(|g| g.adv)
            .fold(f32::MAX, f32::min);
        Some((lines.len(), min_sp))
    };
    let cell_count = |text: &str, width_tw: u32| -> Option<usize> {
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

    let wide_xml = body_with_sect(&format!(
        r#"<w:p><w:pPr><w:spacing w:before="0" w:after="0"/><w:jc w:val="left"/><w:rPr><w:sz w:val="24"/></w:rPr></w:pPr><w:r><w:rPr><w:sz w:val="24"/></w:rPr><w:t>{text_a}</w:t></w:r></w:p>"#
    ));
    let Some(lw) = lay(&wide_xml) else { return };
    let wide_line = &lw.pages[0].lines[0];
    let natural_w = wide_line.glyphs.last().map(|g| g.x + g.adv).unwrap_or(0.0);
    let space_nat = wide_line
        .glyphs
        .iter()
        .find(|g| g.ch == ' ')
        .map(|g| g.adv)
        .unwrap_or(0.0);
    let space_base_nat = space_nat * 3.0;
    assert!(natural_w > 100.0 && space_base_nat > 0.0);

    let min_width_a = |lo: u32, hi: u32| -> Option<u32> {
        if body_count(text_a, lo)?.0 != 2 || body_count(text_a, hi)?.0 != 1 {
            return None;
        }
        let (mut lo, mut hi) = (lo, hi);
        while hi - lo > 1 {
            let mid = (lo + hi) / 2;
            if body_count(text_a, mid)?.0 == 1 {
                hi = mid;
            } else {
                lo = mid;
            }
        }
        Some(hi)
    };
    let Some(a_min) = min_width_a(3000, 20000) else {
        return;
    };
    let (n_at_min, sp_at_min) = body_count(text_a, a_min).unwrap_or((0, 0.0));
    assert_eq!(n_at_min, 1);
    // At the narrowest one-line budget the spaces sit at the 0.75 floor (small twip slack).
    assert!(
        sp_at_min <= space_nat * 0.765 + 0.02 && sp_at_min >= space_nat * 0.75 - 1e-4,
        "minimum one-line budget must squeeze body spaces to the 0.75 floor: sp={sp_at_min} nat={space_nat}"
    );
    // The needed width cut at a_min must be well inside the 2.0% rel band, and narrowing by 2 pt wraps.
    let cut_frac = (natural_w - a_min as f32 / 20.0) / natural_w;
    assert!(
        cut_frac > 0.0 && cut_frac < 0.018,
        "0.75 floor must bind before the 2.0% rel band: cut_frac={cut_frac}"
    );
    let (n_below, _) = body_count(text_a, a_min - 40).unwrap_or((0, 0.0));
    assert_eq!(
        n_below, 2,
        "narrowing past the 0.75 floor capacity must wrap"
    );

    // Part B: with many small words relative to spaces, body (2.0% rel band) reaches one line
    // at a narrower budget than a table cell (1.8% rel band), with spaces above 0.75 of natural.
    let text_b = "alpha beta gamma delta epsilon zeta eta theta iota";
    let body_b = |width_tw: u32| body_count(text_b, width_tw).map(|v| v.0);
    let min_one_line_b = |f: &dyn Fn(u32) -> Option<usize>| -> Option<u32> {
        if f(500)? != 2 || f(30000)? != 1 {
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
    let Some(body_min) = min_one_line_b(&body_b) else {
        return;
    };
    let Some(cell_min) = min_one_line_b(&|w| cell_count(text_b, w)) else {
        return;
    };
    assert!(
        body_min < cell_min,
        "body (2.0% rel band) must reach one line at a narrower budget than cell (1.8% rel band): \
         body_min={body_min} cell_min={cell_min}"
    );
    let mid = (body_min + cell_min) / 2;
    let Some((body_lines_mid, body_sp_mid)) = body_count(text_b, mid) else {
        return;
    };
    assert_eq!(body_lines_mid, 1);
    assert_eq!(cell_count(text_b, mid), Some(2));
    assert!(body_sp_mid >= space_nat * 0.75 - 1.0);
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

#[test]
fn left_aligned_period_hangs_unless_overflow_punct_off() {
    use ream_core::doc::parse_document_full;
    use ream_core::styles::parse_styles;

    let text = "alpha beta gamma delta end.";
    let wide = body_with_sect(&format!(
        r#"<w:p><w:pPr><w:spacing w:before="0" w:after="0"/><w:jc w:val="left"/><w:rPr><w:sz w:val="24"/></w:rPr></w:pPr><w:r><w:rPr><w:sz w:val="24"/></w:rPr><w:t>{text}</w:t></w:r></w:p>"#
    ));
    let Some(lw) = lay(&wide) else { return };
    assert_eq!(lw.pages[0].lines.len(), 1, "wide measure keeps one line");
    let line = &lw.pages[0].lines[0];
    let first_x = line.glyphs.first().map(|g| g.x).unwrap_or(0.0);
    let dot = line
        .glyphs
        .iter()
        .find(|g| g.ch == '.')
        .expect("period glyph");
    let before_dot = dot.x - first_x;
    assert!(before_dot > 50.0 && dot.adv > 0.5);
    // Place measure slightly past pen-before-dot so only the period itself crosses the margin.
    let target_budget = before_dot + dot.adv * 0.3;
    let body_w = 22000.0 / 20.0 - 144.0;
    let right_twips = ((body_w - target_budget) * 20.0).round() as u32;

    let para_with = |ppr_extra: &str| -> String {
        format!(
            r#"<w:p><w:pPr><w:spacing w:before="0" w:after="0"/><w:ind w:right="{right_twips}"/><w:jc w:val="left"/>{ppr_extra}<w:rPr><w:sz w:val="24"/></w:rPr></w:pPr><w:r><w:rPr><w:sz w:val="24"/></w:rPr><w:t>{text}</w:t></w:r></w:p>"#
        )
    };
    let default_on = body_with_sect(&para_with(""));
    let l_on = lay(&default_on).expect("layout");
    assert_eq!(
        l_on.pages[0].lines.len(),
        1,
        "default w:overflowPunct lets trailing period hang outside measure"
    );
    let last_ch = l_on.pages[0].lines[0]
        .glyphs
        .iter()
        .rev()
        .find(|g| !g.ch.is_whitespace())
        .map(|g| g.ch);
    assert_eq!(last_ch, Some('.'));

    let direct_off = body_with_sect(&para_with(r#"<w:overflowPunct w:val="0"/>"#));
    let l_off = lay(&direct_off).expect("layout");
    assert_eq!(
        l_off.pages[0].lines.len(),
        2,
        "w:overflowPunct=0 wraps instead of hanging the period"
    );

    // Style-level w:overflowPunct in a basedOn chain must be inherited as well.
    let styles_xml = r#"<w:styles xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:style w:type="paragraph" w:styleId="BaseOP"><w:pPr><w:overflowPunct w:val="off"/></w:pPr></w:style><w:style w:type="paragraph" w:styleId="ChildOP"><w:basedOn w:val="BaseOP"/></w:style></w:styles>"#;
    let styles = parse_styles(styles_xml, &Theme::default());
    let style_doc_xml = format!(
        r#"<?xml version="1.0"?><w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body>{}<w:sectPr><w:pgSz w:w="22000" w:h="16838"/><w:pgMar w:top="1440" w:right="1440" w:bottom="1440" w:left="1440"/></w:sectPr></w:body></w:document>"#,
        para_with("").replace("<w:pPr>", r#"<w:pPr><w:pStyle w:val="ChildOP"/>"#)
    );
    let doc = parse_document_full(
        &style_doc_xml,
        &styles,
        &Theme::default(),
        &std::collections::HashMap::new(),
        &std::collections::HashMap::new(),
        None,
    );
    let path = common::font_path().expect("font");
    let set = ream_core::font::FontSet::new(&path).expect("font set");
    let lay_s = layout(
        &doc,
        &set,
        &std::collections::HashMap::new(),
        10.5,
        &std::collections::HashMap::new(),
    )
    .0;
    assert_eq!(
        lay_s.pages[0].lines.len(),
        2,
        "inherited style overflowPunct=off disables hanging"
    );
}

#[test]
fn page_break_before_pagination_rules() {
    use ream_core::doc::parse_document_full;
    use ream_core::styles::parse_styles;

    fn p_xml(text: &str, ppr: &str) -> String {
        format!(
            r#"<w:p><w:pPr><w:spacing w:before="0" w:after="0"/>{ppr}</w:pPr><w:r><w:t>{text}</w:t></w:r></w:p>"#
        )
    }
    fn page_texts(l: &ream_core::layout::Layout) -> Vec<String> {
        l.pages
            .iter()
            .map(|pg| {
                pg.lines
                    .iter()
                    .map(|ln| ln.glyphs.iter().map(|g| g.ch).collect::<String>())
                    .collect::<Vec<_>>()
                    .join(" ")
            })
            .collect()
    }

    // 1. Ordinary mid-page paragraph breaks onto a new page.
    let l = lay(&body_with_sect(&format!(
        "{}{}",
        p_xml("Alpha", ""),
        p_xml("Beta", "<w:pageBreakBefore/>")
    )))
    .expect("font");
    let t = page_texts(&l);
    assert_eq!(t.len(), 2);
    assert!(t[0].contains("Alpha") && !t[0].contains("Beta"));
    assert!(t[1].contains("Beta"));

    // 2. First paragraph with pageBreakBefore stays on page 1.
    let l = lay(&body_with_sect(&format!(
        "{}{}",
        p_xml("First", "<w:pageBreakBefore/>"),
        p_xml("Second", "")
    )))
    .expect("font");
    assert_eq!(l.pages.len(), 1);

    // 3. Immediately after an explicit page break: no extra blank page.
    let br_p = r#"<w:p><w:r><w:br w:type="page"/></w:r></w:p>"#;
    let l = lay(&body_with_sect(&format!(
        "{}{}{}",
        p_xml("Alpha", ""),
        br_p,
        p_xml("Beta", "<w:pageBreakBefore/>")
    )))
    .expect("font");
    assert_eq!(l.pages.len(), 2);
    let t = page_texts(&l);
    assert!(t[0].contains("Alpha") && t[1].contains("Beta"));

    // 4. Two consecutive pageBreakBefore paragraphs each start their own page.
    let l = lay(&body_with_sect(&format!(
        "{}{}{}",
        p_xml("Alpha", ""),
        p_xml("Beta", "<w:pageBreakBefore/>"),
        p_xml("Gamma", "<w:pageBreakBefore/>")
    )))
    .expect("font");
    assert_eq!(l.pages.len(), 3);
    let t = page_texts(&l);
    assert!(t[0].contains("Alpha") && t[1].contains("Beta") && t[2].contains("Gamma"));

    // 5. Explicit w:val="0" and w:val="false" turn it off.
    for val in ["0", "false"] {
        let l = lay(&body_with_sect(&format!(
            "{}{}",
            p_xml("Alpha", ""),
            p_xml("Beta", &format!(r#"<w:pageBreakBefore w:val="{val}"/>"#))
        )))
        .expect("font");
        assert_eq!(l.pages.len(), 1, "w:val={val} disables pageBreakBefore");
    }

    // 6. Inside a table cell pageBreakBefore is ignored.
    let tbl = format!(
        r#"<w:tbl><w:tblGrid><w:gridCol w:w="4000"/></w:tblGrid><w:tr><w:tc><w:tcPr><w:tcW w:w="4000" w:type="dxa"/></w:tcPr>{}</w:tc></w:tr></w:tbl>"#,
        p_xml("CellText", "<w:pageBreakBefore/>")
    );
    let l = lay(&body_with_sect(&format!(
        "{}{}",
        tbl,
        p_xml("AfterTable", "")
    )))
    .expect("font");
    assert_eq!(l.pages.len(), 1, "table cell pageBreakBefore ignored");

    // 7. Mid-paragraph manual page break: first fragment starts new page, post-break text goes to next.
    let mixed = r#"<w:p><w:pPr><w:pageBreakBefore/></w:pPr><w:r><w:t>BeforeBr</w:t><w:br w:type="page"/><w:t>AfterBr</w:t></w:r></w:p>"#;
    let l = lay(&body_with_sect(&format!("{}{}", p_xml("Alpha", ""), mixed))).expect("font");
    assert_eq!(
        l.pages.len(),
        3,
        "pageBreakBefore plus inner br page yields 3 pages"
    );
    let t = page_texts(&l);
    assert!(t[1].contains("BeforeBr") && !t[1].contains("AfterBr"));
    assert!(t[2].contains("AfterBr"));

    // 8. Style inheritance via basedOn and override via w:val="off" on child style.
    let styles_xml = r#"<w:styles xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:style w:type="paragraph" w:styleId="BasePBB"><w:pPr><w:pageBreakBefore/></w:pPr></w:style><w:style w:type="paragraph" w:styleId="ChildPBB"><w:basedOn w:val="BasePBB"/></w:style><w:style w:type="paragraph" w:styleId="ChildOff"><w:basedOn w:val="BasePBB"/><w:pPr><w:pageBreakBefore w:val="off"/></w:pPr></w:style></w:styles>"#;
    let styles = parse_styles(styles_xml, &Theme::default());
    let run_case = |sid: &str| -> usize {
        let body = format!(
            "{}{}",
            p_xml("Alpha", ""),
            p_xml("Beta", &format!(r#"<w:pStyle w:val="{sid}"/>"#))
        );
        let doc_xml = body_with_sect(&body);
        let doc = parse_document_full(
            &doc_xml,
            &styles,
            &Theme::default(),
            &std::collections::HashMap::new(),
            &std::collections::HashMap::new(),
            None,
        );
        let path = common::font_path().expect("font");
        let set = ream_core::font::FontSet::new(&path).expect("font set");
        layout(
            &doc,
            &set,
            &std::collections::HashMap::new(),
            10.5,
            &std::collections::HashMap::new(),
        )
        .0
        .pages
        .len()
    };
    assert_eq!(run_case("ChildPBB"), 2, "basedOn inherits pageBreakBefore");
    assert_eq!(
        run_case("ChildOff"),
        1,
        "child style w:val=off overrides pageBreakBefore"
    );

    // 9. Effective space above the page top after pageBreakBefore is max(0, before - prev_after).
    let probe_body = |prev_after: u32, before: u32| -> String {
        format!(
            r#"<w:p><w:pPr><w:spacing w:before="0" w:after="{prev_after}" w:line="240" w:lineRule="auto"/></w:pPr><w:r><w:rPr><w:sz w:val="24"/></w:rPr><w:t>Alpha</w:t></w:r></w:p><w:p><w:pPr><w:pageBreakBefore/><w:spacing w:before="{before}" w:after="0" w:line="240" w:lineRule="auto"/></w:pPr><w:r><w:rPr><w:sz w:val="24"/></w:rPr><w:t>Beta</w:t></w:r></w:p>"#
        )
    };
    let beta_y = |prev_after: u32, before: u32| -> f32 {
        let l = lay(&body_with_sect(&probe_body(prev_after, before))).expect("font");
        assert_eq!(l.pages.len(), 2);
        l.pages[1]
            .lines
            .iter()
            .find(|ln| ln.glyphs.iter().any(|g| g.ch == 'B'))
            .map(|ln| ln.baseline)
            .expect("Beta line on page 2")
    };
    let y0 = beta_y(0, 0);
    assert!((beta_y(200, 160) - y0).abs() < 0.05);
    assert!(((y0 - beta_y(0, 600)).abs() - 30.0).abs() < 0.05);
    assert!(((y0 - beta_y(200, 600)).abs() - 20.0).abs() < 0.05);
}
