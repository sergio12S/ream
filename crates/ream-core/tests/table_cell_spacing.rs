mod common;
use ream_core::doc::parse_document;
use ream_core::layout::{layout, Layout};
use ream_core::model::Doc;
use ream_core::styles::parse_styles;
use ream_core::theme::Theme;
use std::collections::HashMap;

fn p(t: &str) -> String {
    format!(
        r#"<w:p><w:pPr><w:spacing w:before="0" w:after="0" w:line="320" w:lineRule="exact"/></w:pPr><w:r><w:t>{t}</w:t></w:r></w:p>"#
    )
}
fn cell(t: &str, pr: &str) -> String {
    format!("<w:tc><w:tcPr>{pr}</w:tcPr>{}</w:tc>", p(t))
}
fn row(i: usize, pr: &str) -> String {
    format!(
        "<w:tr>{pr}{}{}</w:tr>",
        cell(&format!("R{i}A"), ""),
        cell(&format!("R{i}B"), "")
    )
}
fn table(pr: &str, rows: &str, grid: bool) -> String {
    let borders = if grid {
        r#"<w:tblBorders><w:top w:val="single" w:sz="8"/><w:left w:val="single" w:sz="8"/><w:bottom w:val="single" w:sz="8"/><w:right w:val="single" w:sz="8"/><w:insideH w:val="single" w:sz="8"/><w:insideV w:val="single" w:sz="8"/></w:tblBorders>"#
    } else {
        ""
    };
    format!(
        r#"<w:tbl><w:tblPr><w:tblW w:w="4000" w:type="dxa"/><w:tblLayout w:type="fixed"/><w:tblInd w:w="0"/><w:tblCellMar><w:top w:w="0"/><w:left w:w="0"/><w:bottom w:w="0"/><w:right w:w="0"/></w:tblCellMar>{borders}{pr}</w:tblPr><w:tblGrid><w:gridCol w:w="2000"/><w:gridCol w:w="2000"/></w:tblGrid>{rows}</w:tbl>"#
    )
}
fn doc(styles: &str, body: &str) -> Doc {
    let th = Theme::default();
    let mut d = parse_document(
        &format!(r#"<w:document xmlns:w="urn:w"><w:body>{body}</w:body></w:document>"#),
        &parse_styles(
            &format!(r#"<w:styles xmlns:w="urn:w">{styles}</w:styles>"#),
            &th,
        ),
        &th,
        &HashMap::new(),
    );
    d.compat_mode = 15;
    d
}
fn lay(d: &Doc) -> Option<Layout> {
    let font = common::font_path()?;
    let fs = ream_core::font::FontSet::new(&font)?;
    Some(layout(d, &fs, &HashMap::new(), 12., &HashMap::new()).0)
}
fn locate(l: &Layout, t: &str) -> (f32, f32) {
    let ln = l.pages[0]
        .lines
        .iter()
        .find(|ln| ln.glyphs.iter().map(|g| g.ch).collect::<String>() == t)
        .unwrap();
    (ln.glyphs[0].x, ln.baseline)
}
fn close(a: f32, b: f32) {
    assert!((a - b).abs() < 0.02, "actual {a} expected {b}");
}

#[test]
fn spacing_cascade_distinguishes_absent_and_explicit_zero() {
    let styles = r#"<w:style w:type="table" w:styleId="Base"><w:tblPr><w:tblCellSpacing w:w="40" w:type="dxa"/></w:tblPr></w:style><w:style w:type="table" w:styleId="Child"><w:basedOn w:val="Base"/></w:style>"#;
    let rows = row(0, "")
        + &row(
            1,
            r#"<w:tblPrEx><w:tblCellSpacing w:w="80" w:type="dxa"/></w:tblPrEx><w:trPr><w:tblCellSpacing w:w="0" w:type="dxa"/></w:trPr>"#,
        )
        + &row(
            2,
            r#"<w:tblPrEx><w:tblCellSpacing w:w="20" w:type="dxa"/></w:tblPrEx>"#,
        );
    let d = doc(
        styles,
        &(table(r#"<w:tblStyle w:val="Child"/>"#, &rows, false)
            + &table(
                r#"<w:tblCellSpacing w:w="5000" w:type="pct"/>"#,
                &row(0, ""),
                false,
            )
            + &table("", &row(0, ""), false)),
    );
    let ts: Vec<_> = d.tables().collect();
    assert_eq!(ts[0].cell_spacing, Some(2.));
    assert_eq!(ts[0].row_spacing(&ts[0].row_items[0]), Some(2.));
    assert_eq!(ts[0].row_spacing(&ts[0].row_items[1]), Some(0.));
    assert_eq!(ts[0].row_spacing(&ts[0].row_items[2]), Some(1.));
    assert_eq!(ts[1].cell_spacing, Some(0.));
    assert_eq!(ts[2].cell_spacing, None);
}

#[test]
fn separated_grid_and_borderless_spacing_match_word_pitch_and_insets() {
    let rows = row(0, "") + &row(1, "");
    for (pr, grid, pitch, left, step) in [
        ("", true, 17., 1., 100.),
        (r#"<w:tblCellSpacing w:w="0"/>"#, true, 18., 1.5, 100.),
        (r#"<w:tblCellSpacing w:w="40"/>"#, true, 22., 5.5, 98.),
        (r#"<w:tblCellSpacing w:w="0"/>"#, false, 16., 0., 100.),
        (r#"<w:tblCellSpacing w:w="40"/>"#, false, 20., 4., 98.),
    ] {
        let Some(l) = lay(&doc(
            "",
            &(p("Start") + &table(pr, &rows, grid) + &p("After")),
        )) else {
            return;
        };
        let start = locate(&l, "Start");
        let a = locate(&l, "R0A");
        let b = locate(&l, "R0B");
        let c = locate(&l, "R1A");
        let after = locate(&l, "After");
        close(start.1 - a.1, pitch);
        close(a.1 - c.1, pitch);
        close(c.1 - after.1, pitch);
        close(a.0 - start.0, left);
        close(b.0 - a.0, step);
    }
}

#[test]
fn spaced_frame_and_independent_cell_rule_colors_are_retained() {
    let pr = r#"<w:tblCellSpacing w:w="40"/><w:tblBorders><w:top w:val="single" w:sz="8" w:color="C00000"/><w:bottom w:val="single" w:sz="8" w:color="C00000"/><w:left w:val="single" w:sz="8" w:color="C00000"/><w:right w:val="single" w:sz="8" w:color="C00000"/><w:insideH w:val="single" w:sz="8" w:color="008800"/><w:insideV w:val="single" w:sz="8" w:color="008800"/></w:tblBorders>"#;
    let rows = format!(
        "<w:tr>{}{}</w:tr>{}",
        cell(
            "Direct",
            r#"<w:tcBorders><w:right w:val="single" w:sz="8" w:color="0000CC"/></w:tcBorders>"#
        ),
        cell("Adjacent", ""),
        row(1, "")
    );
    let Some(l) = lay(&doc("", &table(pr, &rows, false))) else {
        return;
    };
    let rects = &l.pages[0].rects;
    assert_eq!(
        rects
            .iter()
            .filter(|r| r.border_paint.is_some_and(|(s, _)| s.color == 0xC00000) && r.w > 190.)
            .count(),
        2
    );
    assert_eq!(
        rects
            .iter()
            .filter(|r| r.border_paint.is_some_and(|(s, _)| s.color == 0x0000CC))
            .count(),
        1
    );
    assert!(
        rects
            .iter()
            .filter(|r| r.border_paint.is_some_and(|(s, _)| s.color == 0x008800))
            .count()
            >= 10
    );
    assert!(rects
        .iter()
        .filter(|r| r.border_paint.is_some_and(|(s, _)| s.color == 0x008800) && r.w > 1.)
        .all(|r| r.w < 100.));
}

#[test]
fn mixed_spacing_uses_local_declarations_and_neighbor_gap() {
    let rows = row(0, "")
        + &row(1, r#"<w:trPr><w:tblCellSpacing w:w="0"/></w:trPr>"#)
        + &row(2, r#"<w:tblPrEx><w:tblCellSpacing w:w="40"/></w:tblPrEx>"#)
        + &row(3, "");
    let Some(l) = lay(&doc(
        "",
        &(p("Start") + &table("", &rows, true) + &p("After")),
    )) else {
        return;
    };
    let start = locate(&l, "Start");
    for (t, dy, dx) in [
        ("R0A", 17., 1.),
        ("R1A", 34., 1.5),
        ("R2A", 54., 5.5),
        ("R3A", 74., 1.),
    ] {
        let q = locate(&l, t);
        close(start.1 - q.1, dy);
        close(q.0 - start.0, dx);
    }
    close(start.1 - locate(&l, "After").1, 91.);
}

#[test]
fn spaced_minimum_row_height_includes_padding_and_separate_rules() {
    let h = r#"<w:trPr><w:trHeight w:val="480" w:hRule="atLeast"/></w:trPr>"#;
    let rows = row(0, h) + &row(1, h);
    let t = table(r#"<w:tblCellSpacing w:w="40"/>"#, &rows, true)
        .replace(r#"<w:top w:w="0"/>"#, r#"<w:top w:w="20"/>"#)
        .replace(r#"<w:bottom w:w="0"/>"#, r#"<w:bottom w:w="40"/>"#);
    let Some(l) = lay(&doc("", &(p("Start") + &t + &p("After")))) else {
        return;
    };
    let start = locate(&l, "Start");
    let a = locate(&l, "R0A");
    let b = locate(&l, "R1A");
    close(start.1 - a.1, 23.);
    close(a.1 - b.1, 33.);
    close(start.1 - locate(&l, "After").1, 88.);
}

#[test]
fn spaced_table_repeats_header_and_closes_frame_at_page_end() {
    let rows = (0..46)
        .map(|i| {
            row(
                i,
                if i == 0 {
                    r#"<w:trPr><w:tblHeader/></w:trPr>"#
                } else {
                    ""
                },
            )
        })
        .collect::<String>();
    let pr = r#"<w:tblCellSpacing w:w="40"/><w:tblBorders><w:top w:val="single" w:sz="8" w:color="C00000"/><w:left w:val="single" w:sz="8" w:color="C00000"/><w:bottom w:val="single" w:sz="8" w:color="C00000"/><w:right w:val="single" w:sz="8" w:color="C00000"/><w:insideH w:val="single" w:sz="8" w:color="008800"/><w:insideV w:val="single" w:sz="8" w:color="008800"/></w:tblBorders>"#;
    let body = p("Start")
        + &table(pr, &rows, false)
        + &p("After")
        + r#"<w:sectPr><w:pgSz w:w="12240" w:h="15840"/><w:pgMar w:top="900" w:bottom="900" w:left="1800" w:right="1800" w:header="360" w:footer="360" w:gutter="0"/></w:sectPr>"#;
    let Some(l) = lay(&doc("", &body)) else {
        return;
    };
    assert_eq!(l.pages.len(), 2);
    let texts = |i: usize| {
        l.pages[i]
            .lines
            .iter()
            .map(|ln| ln.glyphs.iter().map(|g| g.ch).collect::<String>())
            .collect::<Vec<_>>()
    };
    let a = texts(0);
    let b = texts(1);
    assert!(a.contains(&"R30A".to_string()) && !a.contains(&"R31A".to_string()));
    assert_eq!(&b[..4], ["R0A", "R0B", "R31A", "R31B"]);
    for pg in &l.pages {
        let red = pg
            .rects
            .iter()
            .filter(|r| r.border_paint.is_some_and(|(s, _)| s.color == 0xC00000) && r.w > 190.)
            .count();
        assert_eq!(
            red, 2,
            "each fragment must have top and bottom table frames"
        );
    }
}

#[test]
fn spaced_vertical_merge_has_no_horizontal_inner_separator_and_continuous_sides() {
    let left = |t: &str, pr: &str| cell(t, pr);
    let rows = format!(
        "<w:tr>{}{}</w:tr><w:tr>{}{}</w:tr><w:tr>{}{}</w:tr>",
        left(
            "Merged",
            r#"<w:vMerge w:val="restart"/><w:vAlign w:val="center"/><w:shd w:fill="EEEEEE"/>"#
        ),
        cell("One", ""),
        left("", r#"<w:vMerge/><w:shd w:fill="EEEEEE"/>"#),
        cell("Two", ""),
        left("", r#"<w:vMerge/><w:shd w:fill="EEEEEE"/>"#),
        cell("Three", "")
    );
    let Some(l) = lay(&doc(
        "",
        &table(r#"<w:tblCellSpacing w:w="40"/>"#, &rows, true),
    )) else {
        return;
    };
    let m = locate(&l, "Merged");
    let mid = locate(&l, "Two");
    close(m.1, mid.1);
    let fills: Vec<_> = l.pages[0]
        .rects
        .iter()
        .filter(|r| r.fill == Some(0xEEEEEE))
        .collect();
    assert_eq!(fills.len(), 3);
    assert!(
        fills[0].y + 0.1 >= fills[1].y + fills[1].h,
        "fills may touch but not leave an inter-row gap"
    );
    assert!((fills[0].y - (fills[1].y + fills[1].h)).abs() < 0.02);
}

fn auto_table(pr: &str, rows: &str) -> String {
    table(pr, rows, true)
        .replace(
            r#"<w:tblW w:w="4000" w:type="dxa"/>"#,
            r#"<w:tblW w:w="0" w:type="auto"/>"#,
        )
        .replace(
            r#"<w:tblLayout w:type="fixed"/>"#,
            r#"<w:tblLayout w:type="autofit"/>"#,
        )
}
fn outer_width(l: &Layout) -> f32 {
    l.pages[0].rects.iter().map(|r| r.w).fold(0.0f32, f32::max)
}

#[test]
fn spaced_autofit_expands_content_bounds_before_layout() {
    let rows = row(0, "") + &row(1, "");
    let pitch = |pr: &str| {
        // One-point margins cover the collapsed half-rules in the comparison baseline.
        let body = auto_table(pr, &rows)
            .replace(r#"<w:left w:w="0"/>"#, r#"<w:left w:w="20"/>"#)
            .replace(r#"<w:right w:w="0"/>"#, r#"<w:right w:w="20"/>"#);
        lay(&doc("", &body)).map(|l| {
            let a = locate(&l, "R0A");
            let b = locate(&l, "R0B");
            (
                b.0 - a.0,
                l.pages[0]
                    .lines
                    .iter()
                    .filter(|l| !l.glyphs.is_empty())
                    .count(),
            )
        })
    };
    let (Some(base), Some(zero), Some(spaced)) = (
        pitch(""),
        pitch(r#"<w:tblCellSpacing w:w="0"/>"#),
        pitch(r#"<w:tblCellSpacing w:w="40"/>"#),
    ) else {
        return;
    };
    close(zero.0 - base.0, 2.);
    close(spaced.0 - base.0, 6.);
    assert_eq!((base.1, zero.1, spaced.1), (4, 4, 4));
}

#[test]
fn declared_dxa_preferences_add_gaps_and_respect_table_target() {
    let rows = format!(
        "<w:tr>{}{}</w:tr>",
        cell("A0", r#"<w:tcW w:w="1600" w:type="dxa"/>"#),
        cell("B0", r#"<w:tcW w:w="2400" w:type="dxa"/>"#)
    );
    let pr = r#"<w:tblCellSpacing w:w="40"/>"#;
    for fixed in [false, true] {
        let a = auto_table(pr, &rows);
        let d = table(pr, &rows, true);
        let a = if fixed {
            a.replace("autofit", "fixed")
        } else {
            a
        };
        let d = if fixed {
            d
        } else {
            d.replace("fixed", "autofit")
        };
        let (Some(a), Some(d)) = (lay(&doc("", &a)), lay(&doc("", &d))) else {
            return;
        };
        close(outer_width(&a), 212.);
        close(locate(&a, "B0").0 - locate(&a, "A0").0, 84.);
        close(outer_width(&d), 200.);
        let pitch = locate(&d, "B0").0 - locate(&d, "A0").0;
        if fixed {
            // Proportional shrink of the two declared widths including their gaps.
            assert!((pitch - (86. * 200. / 212. - 2.)).abs() < 0.06, "{pitch}");
        } else {
            // Word measures 79.44 pt with Deng; autofit interpolation uses font-dependent minima.
            assert!((78.8..80.1).contains(&pitch), "{pitch}");
        }
    }
}

#[test]
fn spaced_spanning_preferred_width_reserves_only_actual_cell_edges() {
    let r0 = format!(
        "<w:tr>{}{}{}</w:tr>",
        cell("A", r#"<w:tcW w:w="1200" w:type="dxa"/>"#),
        cell("B", r#"<w:tcW w:w="1800" w:type="dxa"/>"#),
        cell("C", r#"<w:tcW w:w="2400" w:type="dxa"/>"#)
    );
    let r1 = format!(
        "<w:tr>{}{}</w:tr>",
        cell(
            "AB",
            r#"<w:gridSpan w:val="2"/><w:tcW w:w="3000" w:type="dxa"/>"#
        ),
        cell("C1", r#"<w:tcW w:w="2400" w:type="dxa"/>"#)
    );
    let body=auto_table(r#"<w:tblCellSpacing w:w="40"/>"#,&(r0+&r1)).replace(r#"<w:tblGrid><w:gridCol w:w="2000"/><w:gridCol w:w="2000"/></w:tblGrid>"#,r#"<w:tblGrid><w:gridCol w:w="1200"/><w:gridCol w:w="1800"/><w:gridCol w:w="2400"/></w:tblGrid>"#);
    let Some(l) = lay(&doc("", &body)) else {
        return;
    };
    close(outer_width(&l), 286.);
    close(locate(&l, "B").0 - locate(&l, "A").0, 64.);
    close(locate(&l, "C").0 - locate(&l, "B").0, 94.);
    close(locate(&l, "C1").0 - locate(&l, "AB").0, 158.);
}

#[test]
fn spaced_pct_width_uses_legacy_text_extents_and_modern_frame() {
    let pr = r#"<w:tblCellSpacing w:w="40"/>"#;
    let rows = row(0, "");
    let section = r#"<w:sectPr><w:pgSz w:w="12240" w:h="15840"/><w:pgMar w:top="900" w:bottom="900" w:left="1800" w:right="1800" w:header="360" w:footer="360" w:gutter="0"/></w:sectPr>"#;
    let body = table(pr, &rows, true)
        .replace(
            r#"<w:tblW w:w="4000" w:type="dxa"/>"#,
            r#"<w:tblW w:w="2500" w:type="pct"/>"#,
        )
        .replace("fixed", "autofit")
        .replace(r#"<w:left w:w="0"/>"#, r#"<w:left w:w="20"/>"#)
        .replace(r#"<w:right w:w="0"/>"#, r#"<w:right w:w="20"/>"#)
        + section;
    let mut old = doc("", &body);
    old.compat_mode = 14;
    let (Some(o), Some(n)) = (lay(&old), lay(&doc("", &body))) else {
        return;
    };
    close(outer_width(&o), 222.);
    close(outer_width(&n), 215.5);
}

#[test]
fn legacy_spaced_right_alignment_anchors_first_cell_not_last_margin() {
    let rows = row(0, "");
    let b = table(
        r#"<w:tblCellSpacing w:w="40"/><w:jc w:val="right"/>"#,
        &rows,
        true,
    );
    for (left, right, delta) in [(20, 100, 6.5), (100, 20, 10.5)] {
        let body = b
            .replace(
                r#"<w:left w:w="0"/>"#,
                &format!(r#"<w:left w:w="{left}"/>"#),
            )
            .replace(
                r#"<w:right w:w="0"/>"#,
                &format!(r#"<w:right w:w="{right}"/>"#),
            );
        let mut old = doc("", &body);
        old.compat_mode = 14;
        let (Some(o), Some(n)) = (lay(&old), lay(&doc("", &body))) else {
            return;
        };
        close(locate(&o, "R0A").0 - locate(&n, "R0A").0, delta);
    }
}

#[test]
fn spaced_narrow_minimum_keeps_unbreakable_words() {
    let r = format!("<w:tr>{}{}</w:tr>", cell("short", ""), cell("words", ""));
    let b = table(r#"<w:tblCellSpacing w:w="40"/>"#, &r, true)
        .replace(
            r#"<w:tblW w:w="4000" w:type="dxa"/>"#,
            r#"<w:tblW w:w="1" w:type="dxa"/>"#,
        )
        .replace("fixed", "autofit");
    let Some(l) = lay(&doc("", &b)) else { return };
    assert_eq!(
        l.pages[0]
            .lines
            .iter()
            .filter(|l| !l.glyphs.is_empty())
            .count(),
        2
    );
    let _ = locate(&l, "short");
    let _ = locate(&l, "words");
}

#[test]
fn spaced_full_row_continuation_reserves_half_gap_without_repeated_header() {
    let rows = (0..32).map(|i| row(i, "")).collect::<String>();
    let section = r#"<w:sectPr><w:pgSz w:w="12240" w:h="15840"/><w:pgMar w:top="900" w:bottom="900" w:left="1800" w:right="1800" w:header="360" w:footer="360" w:gutter="0"/></w:sectPr>"#;
    let body = p("Start") + &table(r#"<w:tblCellSpacing w:w="40"/>"#, &rows, true) + section;
    let Some(l) = lay(&doc("", &body)) else {
        return;
    };
    assert_eq!(l.pages.len(), 2);
    let first = &l.pages[1].lines[0];
    assert_eq!(
        first.glyphs.iter().map(|g| g.ch).collect::<String>(),
        "R31A"
    );
    close(l.pages[1].setup.height - 45. - first.baseline, 16.8);
}

#[test]
fn collapsed_autofit_accounts_for_raw_rule_when_margin_is_smaller() {
    for (margin, border, grid) in [
        (0, 8, true),
        (0, 24, true),
        (20, 24, true),
        (40, 24, true),
        (0, 0, false),
    ] {
        let cells = format!("<w:tr>{}{}</w:tr>", cell("Alpha", ""), cell("Beta", ""));
        let b = auto_table("", &cells)
            .replace("w:sz=\"8\"", &format!("w:sz=\"{border}\""))
            .replace(
                r#"<w:left w:w="0"/>"#,
                &format!(r#"<w:left w:w="{margin}"/>"#),
            )
            .replace(
                r#"<w:right w:w="0"/>"#,
                &format!(r#"<w:right w:w="{margin}"/>"#),
            );
        let b = if grid {
            b
        } else {
            b.replace("w:val=\"single\"", "w:val=\"nil\"")
        };
        let Some(l) = lay(&doc("", &b)) else { return };
        let a = locate(&l, "Alpha");
        let b = locate(&l, "Beta");
        close(a.1, b.1);
        assert_eq!(
            l.pages[0]
                .lines
                .iter()
                .filter(|l| !l.glyphs.is_empty())
                .count(),
            2
        );
    }
}

#[test]
fn collapsed_long_breakable_preferred_width_saturates() {
    let measure = |n| {
        let rows = format!(
            "<w:tr>{}{}</w:tr>",
            cell("A short text", ""),
            cell(&format!("B {}", "wide words ".repeat(n)), "")
        );
        let body = auto_table("", &rows)
            .replace(r#"<w:left w:w="0"/>"#, r#"<w:left w:w="20"/>"#)
            .replace(r#"<w:right w:w="0"/>"#, r#"<w:right w:w="20"/>"#);
        lay(&doc("", &body)).map(|l| {
            l.pages[0]
                .lines
                .iter()
                .find(|line| line.glyphs.first().is_some_and(|g| g.ch == 'B'))
                .expect("second cell start")
                .glyphs[0]
                .x
        })
    };
    let (Some(a), Some(b)) = (measure(80), measure(160)) else {
        return;
    };
    close(a, b);
}
