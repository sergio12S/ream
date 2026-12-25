mod common;

use ream_core::doc::parse_document;
use ream_core::layout::{layout, Layout};
use ream_core::styles::StyleTable;
use ream_core::theme::Theme;

fn body_with_sect(inner: &str) -> String {
    format!(
        r#"<?xml version="1.0"?><w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body>{inner}<w:sectPr><w:pgSz w:w="22000" w:h="16838"/><w:pgMar w:top="1440" w:right="1440" w:bottom="1440" w:left="1440"/></w:sectPr></w:body></w:document>"#
    )
}

fn lay(inner: &str) -> Option<Layout> {
    let path = common::font_path()?;
    let set = ream_core::font::FontSet::new(&path)?;
    let xml = body_with_sect(inner);
    let doc = parse_document(
        &xml,
        &StyleTable::default(),
        &Theme::default(),
        &std::collections::HashMap::<String, usize>::new(),
    );
    Some(
        layout(
            &doc,
            &set,
            &std::collections::HashMap::new(),
            12.0,
            &std::collections::HashMap::new(),
        )
        .0,
    )
}

fn para(text_xml: &str, extra_ppr: &str) -> String {
    format!(
        r#"<w:p><w:pPr><w:spacing w:before="0" w:after="0"/><w:jc w:val="left"/>{extra_ppr}</w:pPr><w:r><w:rPr><w:sz w:val="24"/></w:rPr>{text_xml}</w:r></w:p>"#
    )
}

fn line_text(l: &ream_core::layout::Line) -> String {
    l.glyphs.iter().map(|g| g.ch).collect()
}

fn line_end(l: &ream_core::layout::Line) -> f32 {
    l.glyphs.last().map(|g| g.x + g.adv).unwrap_or(0.0)
}

#[test]
fn soft_hyphen_tag_parses_from_own_run_and_inline() {
    let xml = body_with_sect(
        r#"<w:p><w:r><w:t>Техни</w:t></w:r><w:r><w:softHyphen/></w:r><w:r><w:t>ческому</w:t></w:r></w:p>"#,
    );
    let doc = parse_document(
        &xml,
        &StyleTable::default(),
        &Theme::default(),
        &std::collections::HashMap::<String, usize>::new(),
    );
    let ps: Vec<_> = doc.paragraphs().collect();
    assert_eq!(ps.len(), 1);
    assert_eq!(ps[0].text(), "Техни\u{ad}ческому");

    let inline_xml =
        body_with_sect(r#"<w:p><w:r><w:t>a</w:t><w:softHyphen/><w:t>b</w:t></w:r></w:p>"#);
    let doc2 = parse_document(
        &inline_xml,
        &StyleTable::default(),
        &Theme::default(),
        &std::collections::HashMap::<String, usize>::new(),
    );
    let ps2: Vec<_> = doc2.paragraphs().collect();
    assert_eq!(ps2[0].text(), "a\u{ad}b");
}

#[test]
fn unbroken_soft_hyphen_is_invisible_and_zero_width() {
    let plain = para("<w:t>international</w:t>", "");
    let soft = para("<w:t>inter</w:t><w:softHyphen/><w:t>national</w:t>", "");
    let Some(lp) = lay(&plain) else { return };
    let Some(ls) = lay(&soft) else { return };
    assert_eq!(lp.pages[0].lines.len(), 1);
    assert_eq!(ls.pages[0].lines.len(), 1);
    let pl = &lp.pages[0].lines[0];
    let sl = &ls.pages[0].lines[0];
    assert_eq!(line_text(sl), "international");
    assert!(sl.glyphs.iter().all(|g| g.ch != '\u{ad}' && g.ch != '-'));
    assert!(
        (line_end(sl) - line_end(pl)).abs() < 0.01,
        "unbroken soft hyphen must add zero width: soft={} plain={}",
        line_end(sl),
        line_end(pl)
    );
}

#[test]
fn broken_soft_hyphen_draws_trailing_hyphen_and_splits_word() {
    let Some(lp) = lay(&para("<w:t>inter</w:t>", "")) else {
        return;
    };
    let Some(ln) = lay(&para("<w:t>n</w:t>", "")) else {
        return;
    };
    let Some(lh) = lay(&para("<w:t>-</w:t>", "")) else {
        return;
    };
    let w_pre = line_end(&lp.pages[0].lines[0]);
    let n_adv = ln.pages[0].lines[0].glyphs[0].adv;
    let h_adv = lh.pages[0].lines[0].glyphs[0].adv;
    assert!(h_adv > 2.0 && n_adv > h_adv * 0.5 + 1.0);

    // Available width fits "inter" easily but neither a hyphen nor 'n' after it on the same budget.
    let budget = w_pre + h_adv * 0.5;
    let body_w = 22000.0 / 20.0 - 144.0;
    let right_twips = ((body_w - budget) * 20.0).round() as u32;
    let extra = format!(r#"<w:ind w:right="{right_twips}"/>"#);
    let Some(ls) = lay(&para(
        "<w:t>inter</w:t><w:softHyphen/><w:t>national</w:t>",
        &extra,
    )) else {
        return;
    };
    assert!(
        ls.pages[0].lines.len() >= 2,
        "word breaks at soft hyphen when full word does not fit"
    );
    let l0 = &ls.pages[0].lines[0];
    let l1 = &ls.pages[0].lines[1];
    assert_eq!(line_text(l0), "inter-");
    assert_eq!(l1.glyphs.first().map(|g| g.ch), Some('n'));
    let all_text: String = ls.pages[0].lines.iter().map(line_text).collect();
    assert_eq!(all_text, "inter-national");
    assert_eq!(all_text.matches('-').count(), 1);
    assert!(ls.pages[0]
        .lines
        .iter()
        .all(|l| l.glyphs.iter().all(|g| g.ch != '\u{ad}')));
    assert!((line_end(l0) - (w_pre + h_adv)).abs() < 0.1);
}

#[test]
fn soft_hyphen_before_tab_takes_zero_width_in_tab_alignment() {
    let ppr = r#"<w:tabs><w:tab w:val="right" w:pos="8000"/></w:tabs>"#;
    let plain = para("<w:t>ab</w:t><w:tab/><w:t>X</w:t>", ppr);
    let soft = para(
        r#"<w:t>a</w:t><w:softHyphen/><w:t>b</w:t><w:tab/><w:t>X</w:t>"#,
        ppr,
    );
    let Some(lp) = lay(&plain) else { return };
    let Some(ls) = lay(&soft) else { return };
    assert_eq!(ls.pages[0].lines.len(), 1);
    let pl = &lp.pages[0].lines[0];
    let sl = &ls.pages[0].lines[0];
    assert_eq!(line_text(sl), "abX");
    assert_eq!(sl.glyphs.len(), pl.glyphs.len());
    for (sg, pg) in sl.glyphs.iter().zip(pl.glyphs.iter()) {
        assert!(
            (sg.x - pg.x).abs() < 0.02,
            "tab-aligned glyph positions match without soft hyphen"
        );
        assert!((sg.adv - pg.adv).abs() < 0.02);
    }
}
