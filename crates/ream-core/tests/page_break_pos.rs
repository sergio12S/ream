//! Positional placement of `<w:br w:type="page"/>` inside paragraphs and bookmark ownership.

mod common;

use std::collections::HashMap;

use ream_core::doc::parse_document;
use ream_core::layout::{layout, Layout};
use ream_core::styles::parse_styles;
use ream_core::theme::Theme;

const SECT: &str = r#"<w:sectPr><w:pgSz w:w="11906" w:h="16838"/><w:pgMar w:top="1440" w:right="1440" w:bottom="1440" w:left="1440" w:header="720" w:footer="720" w:gutter="0"/></w:sectPr>"#;

fn line_text(l: &ream_core::layout::Line) -> String {
    l.glyphs.iter().map(|g| g.ch).collect()
}

fn run_body(body: &str) -> Option<(Layout, f32)> {
    let font = common::font_path()?;
    let styles = parse_styles(
        r#"<w:styles xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:style w:type="paragraph" w:styleId="Normal" w:default="1"/></w:styles>"#,
        &Theme::default(),
    );
    let xml = format!(
        r#"<?xml version="1.0"?><w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body>{body}{SECT}</w:body></w:document>"#
    );
    let doc = parse_document(&xml, &styles, &Theme::default(), &HashMap::new());
    let set = ream_core::font::FontSet::new(&font).expect("font set");
    let lay = layout(&doc, &set, &HashMap::new(), 12.0, &HashMap::new()).0;
    Some((lay, 841.9 - 72.0))
}

fn page_with_text(lay: &Layout, needle: &str) -> Vec<usize> {
    lay.pages
        .iter()
        .enumerate()
        .filter(|(_, p)| p.lines.iter().any(|l| line_text(l).contains(needle)))
        .map(|(i, _)| i)
        .collect()
}

fn baseline_of(lay: &Layout, pno: usize, needle: &str) -> f32 {
    lay.pages[pno]
        .lines
        .iter()
        .find(|l| line_text(l).contains(needle))
        .unwrap_or_else(|| panic!("missing {needle} on page {pno}"))
        .baseline
}

fn first_x_of(lay: &Layout, pno: usize, needle: &str) -> f32 {
    lay.pages[pno]
        .lines
        .iter()
        .find(|l| line_text(l).contains(needle))
        .unwrap_or_else(|| panic!("missing {needle} on page {pno}"))
        .glyphs[0]
        .x
}

#[test]
fn leading_page_break_places_title_after_break_at_top_of_new_page() {
    let body = concat!(
        r#"<w:p><w:pPr><w:spacing w:line="400" w:lineRule="exact"/></w:pPr><w:r><w:t>AlphaPara</w:t></w:r></w:p>"#,
        r#"<w:p><w:pPr><w:keepNext/><w:keepLines/><w:ind w:firstLine="567"/><w:spacing w:before="0" w:after="0" w:line="280" w:lineRule="exact"/></w:pPr>"#,
        r#"<w:r><w:br w:type="page"/></w:r><w:r><w:t>TitleAfterBreak</w:t></w:r></w:p>"#,
        r#"<w:p><w:pPr><w:spacing w:before="0" w:after="0" w:line="400" w:lineRule="exact"/></w:pPr><w:r><w:t>FollowsTitle</w:t></w:r></w:p>"#,
    );
    let Some((lay, top)) = run_body(body) else {
        return;
    };
    assert_eq!(
        lay.pages.len(),
        2,
        "title must sit after the page break on page 2"
    );
    assert_eq!(page_with_text(&lay, "TitleAfterBreak"), vec![1]);
    assert_eq!(page_with_text(&lay, "FollowsTitle"), vec![1]);
    let ty = baseline_of(&lay, 1, "TitleAfterBreak");
    assert!(
        ty > top - 18.0,
        "title baseline {ty} should be at page top {top}"
    );
    let fy = baseline_of(&lay, 1, "FollowsTitle");
    assert!(fy < ty, "following paragraph must flow below title");
}

#[test]
fn mid_paragraph_page_break_keeps_left_on_p1_and_drops_first_line_indent_after() {
    let body = concat!(
        r#"<w:p><w:pPr><w:spacing w:line="400" w:lineRule="exact"/></w:pPr><w:r><w:t>FillerTop</w:t></w:r></w:p>"#,
        r#"<w:p><w:pPr><w:ind w:firstLine="567"/><w:spacing w:before="240" w:after="120" w:line="280" w:lineRule="exact"/></w:pPr>"#,
        r#"<w:r><w:t>BeforeBreakText</w:t><w:br w:type="page"/><w:t>AfterBreakText</w:t></w:r></w:p>"#,
    );
    let Some((lay, top)) = run_body(body) else {
        return;
    };
    assert_eq!(page_with_text(&lay, "BeforeBreakText"), vec![0]);
    assert_eq!(page_with_text(&lay, "AfterBreakText"), vec![1]);
    let x_before = first_x_of(&lay, 0, "BeforeBreakText");
    let x_after = first_x_of(&lay, 1, "AfterBreakText");
    assert!(
        (x_before - x_after - 28.35).abs() < 1.0,
        "before-break line keeps firstLine indent ({x_before}), after-break line drops it ({x_after})"
    );
    let by = baseline_of(&lay, 1, "AfterBreakText");
    assert!(
        by > top - 18.0,
        "continuation baseline {by} near page top {top}"
    );
}

#[test]
fn break_only_paragraphs_preserve_blank_pages_and_suppress_next_before() {
    let br_p = r#"<w:p><w:pPr><w:spacing w:before="240" w:after="120" w:line="280" w:lineRule="exact"/></w:pPr><w:r><w:br w:type="page"/></w:r></w:p>"#;
    let q4 = format!(
        r#"<w:p><w:pPr><w:spacing w:before="240" w:after="120" w:line="280" w:lineRule="exact"/></w:pPr><w:r><w:t>W1Start</w:t></w:r></w:p>{br_p}{br_p}<w:p><w:pPr><w:spacing w:before="240" w:line="280" w:lineRule="exact"/></w:pPr><w:r><w:t>W2AfterBreaks</w:t></w:r></w:p>"#
    );
    let Some((lay, top)) = run_body(&q4) else {
        return;
    };
    assert_eq!(
        lay.pages.len(),
        3,
        "two explicit breaks yield a blank middle page"
    );
    assert_eq!(page_with_text(&lay, "W1Start"), vec![0]);
    assert_eq!(page_with_text(&lay, "W2AfterBreaks"), vec![2]);
    let w1y = baseline_of(&lay, 0, "W1Start");
    let w2y = baseline_of(&lay, 2, "W2AfterBreaks");
    assert!(
        (w2y - w1y - 12.0).abs() < 0.05,
        "W1 keeps 12pt before on page 1 while W2 drops before after hard break: {w1y} vs {w2y}"
    );
    assert!(w2y > top - 18.0, "W2 baseline {w2y} near page top {top}");

    let q2 = format!(
        r#"<w:p><w:pPr><w:spacing w:before="240" w:after="120" w:line="280" w:lineRule="exact"/></w:pPr><w:r><w:t>Y1Only</w:t></w:r></w:p>{br_p}"#
    );
    let Some((lay2, _)) = run_body(&q2) else {
        return;
    };
    assert_eq!(
        lay2.pages.len(),
        2,
        "trailing explicit break keeps trailing blank page"
    );
    assert_eq!(page_with_text(&lay2, "Y1Only"), vec![0]);
}

#[test]
fn bookmark_inside_paragraph_binds_to_its_own_paragraph() {
    let body = concat!(
        r#"<w:p><w:bookmarkStart w:id="1" w:name="own"/><w:r><w:t>BookmarkOwner</w:t></w:r><w:bookmarkEnd w:id="1"/></w:p>"#,
        r#"<w:p><w:r><w:br w:type="page"/></w:r></w:p>"#,
        r#"<w:p><w:r><w:t>PageTwoContent</w:t></w:r></w:p>"#,
    );
    let Some((lay, _)) = run_body(body) else {
        return;
    };
    assert!(
        lay.anchors
            .iter()
            .any(|(name, page)| &**name == "own" && *page == 0),
        "bookmark must anchor to page 0 where its paragraph sits: {:?}",
        lay.anchors
            .iter()
            .map(|(n, p)| (n.as_ref(), *p))
            .collect::<Vec<_>>()
    );
}

#[test]
fn standalone_break_line_requires_space_but_inline_and_multiple_breaks_do_not() {
    // A4 body is 697.9pt. Forty-three exact 16pt rows leave 9.9pt.
    for (count, line, before, after, prior_after, kind, expected) in [
        (42, 320, 0, 0, 0, "standalone", 2),
        (43, 320, 0, 0, 0, "standalone", 3),
        (43, 160, 0, 0, 0, "standalone", 2),
        (43, 160, 160, 0, 0, "standalone", 3),
        (43, 160, 0, 160, 0, "standalone", 2),
        (43, 160, 0, 0, 160, "standalone", 3),
        (43, 320, 0, 0, 0, "leading", 2),
        (43, 320, 0, 0, 0, "trailing", 2),
        (43, 320, 0, 0, 0, "multiple", 3),
    ] {
        let mut body = String::new();
        for i in 0..count {
            let extra = if i + 1 == count && kind == "trailing" {
                r#"<w:br w:type="page"/>"#
            } else {
                ""
            };
            let pa = if i + 1 == count { prior_after } else { 0 };
            body += &format!(
                r#"<w:p><w:pPr><w:spacing w:before="0" w:after="{pa}" w:line="320" w:lineRule="exact"/></w:pPr><w:r><w:t>Row{i}</w:t>{extra}</w:r></w:p>"#
            );
        }
        if kind != "trailing" {
            let extra = match kind {
                "leading" => "<w:t>AfterBreak</w:t>",
                "multiple" => r#"<w:br w:type="page"/>"#,
                _ => "",
            };
            body += &format!(
                r#"<w:p><w:pPr><w:spacing w:before="{before}" w:after="{after}" w:line="{line}" w:lineRule="exact"/></w:pPr><w:r><w:br w:type="page"/>{extra}</w:r></w:p>"#
            );
        }
        if kind != "leading" {
            body += r#"<w:p><w:pPr><w:spacing w:line="320" w:lineRule="exact"/></w:pPr><w:r><w:t>AfterBreak</w:t></w:r></w:p>"#;
        }
        let Some((l, _)) = run_body(&body) else {
            return;
        };
        assert_eq!(
            l.pages.len(),
            expected,
            "{count} {line} {before} {after} {prior_after} {kind}"
        );
        assert_eq!(page_with_text(&l, "AfterBreak"), vec![expected - 1]);
        if expected == 3 {
            assert!(l.pages[1].lines.iter().all(|line| line.glyphs.is_empty()));
        }
    }
}
