//! Paragraph and table pagination rules: `keepLines`, `keepNext`, and their overrides.

mod common;

use std::collections::HashMap;

use ream_core::doc::parse_document;
use ream_core::layout::{layout, Layout};
use ream_core::styles::{parse_styles, StyleTable};
use ream_core::theme::Theme;

const PAGE_SETUP: &str = r#"<w:sectPr><w:pgSz w:w="11906" w:h="16838"/><w:pgMar w:top="1440" w:right="1440" w:bottom="1440" w:left="1440" w:header="851" w:footer="992" w:gutter="0"/></w:sectPr>"#;

/// 20 pt exact line pitch, zero before/after spacing: body height is 697.9 pt on this page setup.
const FILLER_P: &str = r#"<w:p><w:pPr><w:spacing w:before="0" w:after="0" w:line="400" w:lineRule="exact"/></w:pPr><w:r><w:t>x</w:t></w:r></w:p>"#;

fn fillers(n: usize) -> String {
    FILLER_P.repeat(n)
}

fn lines_p(ppr: &str, prefix: &str, n: usize) -> String {
    let mut inner = String::new();
    for i in 0..n {
        if i > 0 {
            inner.push_str("<w:br/>");
        }
        inner.push_str(&format!("<w:t>{prefix}{i}</w:t>"));
    }
    format!(
        r#"<w:p><w:pPr><w:widowControl w:val="0"/><w:spacing w:before="0" w:after="0" w:line="400" w:lineRule="exact"/>{ppr}</w:pPr><w:r>{inner}</w:r></w:p>"#
    )
}

fn one_line_p(ppr: &str, text: &str) -> String {
    format!(
        r#"<w:p><w:pPr><w:spacing w:before="0" w:after="0" w:line="400" w:lineRule="exact"/>{ppr}</w:pPr><w:r><w:t>{text}</w:t></w:r></w:p>"#
    )
}

fn run_layout(inner: &str, styles_xml: Option<&str>) -> Option<Layout> {
    let font = common::font_path()?;
    let styles = match styles_xml {
        Some(s) => parse_styles(s, &Theme::default()),
        None => StyleTable::default(),
    };
    let xml = format!(
        r#"<?xml version="1.0"?><w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body>{inner}{PAGE_SETUP}</w:body></w:document>"#
    );
    let doc = parse_document(&xml, &styles, &Theme::default(), &HashMap::new());
    let set = ream_core::font::FontSet::new(&font).expect("font set");
    Some(layout(&doc, &set, &HashMap::new(), 10.5, &HashMap::new()).0)
}

fn line_text(l: &ream_core::layout::Line) -> String {
    l.glyphs.iter().map(|g| g.ch).collect()
}

/// `(page index, line count on that page)` for lines containing `needle`, skipping empty entries.
fn distribution(lay: &Layout, needle: &str) -> Vec<(usize, usize)> {
    lay.pages
        .iter()
        .enumerate()
        .filter_map(|(i, p)| {
            let n = p
                .lines
                .iter()
                .filter(|l| line_text(l).contains(needle))
                .count();
            (n > 0).then_some((i, n))
        })
        .collect()
}

fn page_of_first(lay: &Layout, needle: &str) -> usize {
    lay.pages
        .iter()
        .position(|p| p.lines.iter().any(|l| line_text(l).contains(needle)))
        .unwrap_or_else(|| panic!("{needle} not found on any page"))
}

#[test]
fn keep_lines_moves_whole_paragraph_to_next_page() {
    // 32 exact 20 pt fillers use 640 pt of 697.9 pt: two target lines fit on page 1, three do not.
    let control = run_layout(&(fillers(32) + &lines_p("", "alpha", 6)), None);
    let Some(control) = control else { return };
    assert_eq!(distribution(&control, "alpha"), vec![(0, 2), (1, 4)]);

    let kept = run_layout(
        &(fillers(32) + &lines_p("<w:keepLines/>", "alpha", 6)),
        None,
    );
    let Some(kept) = kept else { return };
    assert_eq!(distribution(&kept, "alpha"), vec![(1, 6)]);
}

#[test]
fn keep_lines_taller_than_page_still_breaks() {
    let Some(lay) = run_layout(&lines_p("<w:keepLines/>", "alpha", 80), None) else {
        return;
    };
    assert!(lay.pages.len() >= 2, "oversized paragraph must span pages");
    assert!(
        lay.pages.len() <= 5,
        "unexpected page count {}",
        lay.pages.len()
    );
    let total: usize = distribution(&lay, "alpha").iter().map(|(_, n)| n).sum();
    assert_eq!(total, 80, "every explicit line is placed once");
    assert_eq!(page_of_first(&lay, "alpha79"), lay.pages.len() - 1);
}

#[test]
fn keep_lines_style_inheritance_and_zero_override() {
    let styles = r#"<?xml version="1.0"?><w:styles xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main">
      <w:style w:type="paragraph" w:styleId="KeepAll"><w:pPr><w:keepLines/></w:pPr></w:style>
    </w:styles>"#;

    let inherited = run_layout(
        &(fillers(32) + &lines_p(r#"<w:pStyle w:val="KeepAll"/>"#, "alpha", 6)),
        Some(styles),
    );
    let Some(inherited) = inherited else { return };
    assert_eq!(distribution(&inherited, "alpha"), vec![(1, 6)]);

    let overridden = run_layout(
        &(fillers(32)
            + &lines_p(
                r#"<w:pStyle w:val="KeepAll"/><w:keepLines w:val="0"/>"#,
                "alpha",
                6,
            )),
        Some(styles),
    );
    let Some(overridden) = overridden else { return };
    assert_eq!(distribution(&overridden, "alpha"), vec![(0, 2), (1, 4)]);
}

#[test]
fn keep_next_keeps_last_line_with_next_paragraph() {
    // 33 fillers leave 37.9 pt: one heading line fits on page 1, heading plus next line does not.
    let control = run_layout(
        &(fillers(33) + &one_line_p("", "headword") + &one_line_p("", "bodyword")),
        None,
    );
    let Some(control) = control else { return };
    assert_eq!(page_of_first(&control, "headword"), 0);
    assert_eq!(page_of_first(&control, "bodyword"), 1);

    let kept = run_layout(
        &(fillers(33) + &one_line_p("<w:keepNext/>", "headword") + &one_line_p("", "bodyword")),
        None,
    );
    let Some(kept) = kept else { return };
    assert_eq!(page_of_first(&kept, "headword"), 1);
    assert_eq!(page_of_first(&kept, "bodyword"), 1);
}

#[test]
fn keep_next_chain_stays_on_one_page() {
    // Two lines fit in the remaining 57.9 pt, three do not; the whole chain moves to page 2.
    let Some(lay) = run_layout(
        &(fillers(32)
            + &one_line_p("<w:keepNext/>", "chaina")
            + &one_line_p("<w:keepNext/>", "chainb")
            + &one_line_p("", "chainc")),
        None,
    ) else {
        return;
    };
    assert_eq!(page_of_first(&lay, "chaina"), 1);
    assert_eq!(page_of_first(&lay, "chainb"), 1);
    assert_eq!(page_of_first(&lay, "chainc"), 1);
}

fn two_row_table(row0_ppr: &str, row0_h: u32, row1_h: u32) -> String {
    let row = |ppr: &str, h: u32, text: &str| {
        format!(
            r#"<w:tr><w:trPr><w:trHeight w:val="{h}" w:hRule="exact"/></w:trPr><w:tc><w:tcPr><w:tcW w:w="4000" w:type="dxa"/></w:tcPr><w:p><w:pPr><w:spacing w:before="0" w:after="0"/>{ppr}</w:pPr><w:r><w:t>{text}</w:t></w:r></w:p></w:tc></w:tr>"#
        )
    };
    format!(
        r#"<w:tbl><w:tblPr><w:tblW w:w="4000" w:type="dxa"/></w:tblPr><w:tblGrid><w:gridCol w:w="4000"/></w:tblGrid>{}{}</w:tbl>"#,
        row(row0_ppr, row0_h, "rzero"),
        row("", row1_h, "rone")
    )
}

#[test]
fn table_row_keep_next_pulls_row_to_next_page() {
    // Find a filler count where two tall rows split across pages without keepNext.
    let mut found = None;
    for n in 15..=38 {
        if let Some(lay) = run_layout(&(fillers(n) + &two_row_table("", 400, 400)), None) {
            if page_of_first(&lay, "rzero") == 0 && page_of_first(&lay, "rone") >= 1 {
                found = Some(n);
                break;
            }
        }
    }
    let Some(n) = found else {
        panic!("expected filler range to produce a split two-row table");
    };

    let Some(lay) = run_layout(
        &(fillers(n) + &two_row_table("<w:keepNext/>", 400, 400)),
        None,
    ) else {
        return;
    };
    let p0 = page_of_first(&lay, "rzero");
    let p1 = page_of_first(&lay, "rone");
    assert_eq!(p0, p1, "keepNext row must share a page with the next row");
    assert!(
        p0 >= 1,
        "both rows move together rather than stranding row 1"
    );
}

#[test]
fn table_header_row_keeps_with_next_row() {
    // A repeated header row near a page bottom must not sit alone without its following row.
    let mut split_without = false;
    for n in 15..=42 {
        let tbl = |hdr: bool| {
            let t = |h: bool, text: &str, htw: u32| {
                let hp = if h { "<w:tblHeader/>" } else { "" };
                format!(
                    r#"<w:tr><w:trPr>{hp}<w:trHeight w:val="{htw}" w:hRule="exact"/></w:trPr><w:tc><w:tcPr><w:tcW w:w="4000" w:type="dxa"/></w:tcPr><w:p><w:pPr><w:spacing w:before="0" w:after="0"/></w:pPr><w:r><w:t>{text}</w:t></w:r></w:p></w:tc></w:tr>"#
                )
            };
            format!(
                r#"<w:tbl><w:tblPr><w:tblW w:w="4000" w:type="dxa"/></w:tblPr><w:tblGrid><w:gridCol w:w="4000"/></w:tblGrid>{}{}{}</w:tbl>"#,
                t(hdr, "hdrrow", 320),
                t(false, "bodya", 600),
                t(false, "bodyb", 360)
            )
        };
        if let Some(plain) = run_layout(&(fillers(n) + &tbl(false)), None) {
            if page_of_first(&plain, "hdrrow") < page_of_first(&plain, "bodya") {
                split_without = true;
            }
            if let Some(lay) = run_layout(&(fillers(n) + &tbl(true)), None) {
                // Repeated headers share a page with body rows; a lone header never stands alone.
                for p in &lay.pages {
                    let has_hdr = p.lines.iter().any(|l| line_text(l).contains("hdrrow"));
                    if has_hdr {
                        let has_body = p.lines.iter().any(|l| {
                            line_text(l).contains("bodya") || line_text(l).contains("bodyb")
                        });
                        assert!(has_body, "header row shares its page with body rows");
                    }
                }
            }
        }
    }
    assert!(
        split_without,
        "test range should exercise header page breaks"
    );
}

fn one_row_table_with_ppr(cell_ppr: &str) -> String {
    format!(
        r#"<w:tbl><w:tblPr><w:tblW w:w="4000" w:type="dxa"/></w:tblPr><w:tblGrid><w:gridCol w:w="4000"/></w:tblGrid><w:tr><w:trPr><w:trHeight w:val="400" w:hRule="exact"/></w:trPr><w:tc><w:tcPr><w:tcW w:w="4000" w:type="dxa"/></w:tcPr><w:p><w:pPr><w:spacing w:before="0" w:after="0"/>{cell_ppr}</w:pPr><w:r><w:t>cellmark</w:t></w:r></w:p></w:tc></w:tr></w:tbl>"#
    )
}

#[test]
fn keep_next_started_chain_relaxes_mid_chain_keep_next() {
    // Chain starts at page 1 top inside a 30-line keepNext filler (600 pt of 697.9 pt used).
    // Q1 (2 lines, keepNext) fits on page 1; Q2 (5 lines, keepLines) does not and moves to page 2.
    let body = lines_p("<w:keepNext/>", "fillk", 30)
        + &lines_p("<w:keepNext/><w:keepLines/>", "qone_", 2)
        + &lines_p("<w:keepLines/>", "qtwo_", 5);
    let Some(lay) = run_layout(&body, None) else {
        return;
    };
    assert_eq!(distribution(&lay, "qone_"), vec![(0, 2)]);
    assert_eq!(distribution(&lay, "qtwo_"), vec![(1, 5)]);
}

#[test]
fn keep_next_fresh_chain_head_moves_multi_para_chain() {
    // Non-keepNext filler leaves 97.9 pt; C1 (2 lines) + C2 (3 lines) + C3 (4 lines) = 180 pt chain
    // cannot fit whole on page 1, so the fresh chain head and its chain start on page 2.
    let body = fillers(30)
        + &lines_p("<w:keepNext/><w:keepLines/>", "c1_", 2)
        + &lines_p("<w:keepNext/><w:keepLines/>", "c2_", 3)
        + &lines_p("<w:keepLines/>", "c3_", 4);
    let Some(lay) = run_layout(&body, None) else {
        return;
    };
    assert_eq!(distribution(&lay, "c1_"), vec![(1, 2)]);
    assert_eq!(distribution(&lay, "c2_"), vec![(1, 3)]);
    assert_eq!(distribution(&lay, "c3_"), vec![(1, 4)]);
}

#[test]
fn keep_next_table_last_row_binds_following_chain() {
    // A keepNext on the last row's cell paragraph links the table to the paragraph after it:
    // T0 after the table is mid-chain on page 1, not a fresh chain head that moves to page 2.
    let chain = one_line_p("<w:keepNext/><w:keepLines/>", "t0a");
    let mut tail = String::new();
    for i in 0..14 {
        let kn = if i < 13 { "<w:keepNext/>" } else { "" };
        tail.push_str(&lines_p(
            &format!("{kn}<w:keepLines/>"),
            &format!("k{i:02}_"),
            4,
        ));
    }
    let body = fillers(6) + &one_row_table_with_ppr("<w:keepNext/>") + &chain + &tail;
    let Some(lay) = run_layout(&body, None) else {
        return;
    };
    assert_eq!(
        page_of_first(&lay, "t0a"),
        0,
        "paragraph linked after keepNext table must stay on page 1"
    );
    assert_eq!(
        page_of_first(&lay, "k00_0"),
        0,
        "chain following keepNext table continues on page 1"
    );
}

#[test]
fn keep_next_chain_started_at_page_top_flows_across_keep_next_table() {
    // Chain head sits at page 1 top, then a keepNext-bound table, then an empty keepNext paragraph
    // and a long chain taller than one page. The page-1 chain already started, so later paragraphs
    // flow on page 1 instead of pushing the post-table paragraph to a fresh page.
    let empty_kn = r#"<w:p><w:pPr><w:keepNext/><w:spacing w:before="0" w:after="0" w:line="400" w:lineRule="exact"/></w:pPr></w:p>"#;
    let mut body = lines_p("<w:keepNext/><w:keepLines/>", "head_", 1)
        + &one_row_table_with_ppr("<w:keepNext/>")
        + empty_kn
        + &lines_p("<w:keepNext/><w:keepLines/>", "postt_", 2);
    for i in 0..14 {
        let kn = if i < 13 { "<w:keepNext/>" } else { "" };
        body.push_str(&lines_p(
            &format!("{kn}<w:keepLines/>"),
            &format!("p{i:02}_"),
            8,
        ));
    }
    let Some(lay) = run_layout(&body, None) else {
        return;
    };
    assert_eq!(page_of_first(&lay, "postt_0"), 0);
    assert_eq!(
        page_of_first(&lay, "p02_0"),
        0,
        "page 1 keeps filling the started chain"
    );
    assert_eq!(page_of_first(&lay, "p03_0"), 1);
}
