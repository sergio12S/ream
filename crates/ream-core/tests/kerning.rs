use std::path::PathBuf;

use ream_core::doc::parse_document;
use ream_core::layout::layout;
use ream_core::model::{Block, Format};
use ream_core::styles::StyleTable;
use ream_core::theme::Theme;

fn doc_with_runs(runs_xml: &str) -> ream_core::model::Doc {
    let xml = format!(
        r#"<?xml version="1.0"?><w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body><w:p>{runs_xml}</w:p></w:body></w:document>"#
    );
    parse_document(
        &xml,
        &StyleTable::default(),
        &Theme::default(),
        &std::collections::HashMap::<String, usize>::new(),
    )
}

#[test]
fn kern_enabled_threshold_and_overlay_rules() {
    let off_default = Format::default();
    assert!(!off_default.kern_enabled(6.0));
    assert!(!off_default.kern_enabled(12.0));

    let mut fmt = Format {
        kern_hp: Some(0),
        ..Format::default()
    };
    assert!(!fmt.kern_enabled(24.0), "w:kern val=0 must disable kerning");

    fmt.kern_hp = Some(24);
    assert!(!fmt.kern_enabled(11.5));
    assert!(!fmt.kern_enabled(11.99));
    assert!(
        fmt.kern_enabled(12.0),
        "size_hp == kern val enables kerning"
    );
    assert!(fmt.kern_enabled(14.0));

    // Unset kern_hp in an overlay keeps inherited value; explicit zero disables it.
    let mut ov = Format {
        kern_hp: None,
        ..Format::default()
    };
    fmt.overlay(&ov);
    assert_eq!(fmt.kern_hp, Some(24));
    ov.kern_hp = Some(0);
    fmt.overlay(&ov);
    assert_eq!(fmt.kern_hp, Some(0));
    assert!(!fmt.kern_enabled(14.0));
}

#[test]
fn wkern_rpr_parsing_from_document_xml() {
    let d = doc_with_runs(
        r#"<w:r><w:rPr><w:kern w:val="28"/></w:rPr><w:t>A</w:t></w:r><w:r><w:rPr><w:kern/></w:rPr><w:t>B</w:t></w:r><w:r><w:rPr><w:kern w:val="0"/></w:rPr><w:t>C</w:t></w:r><w:r><w:t>D</w:t></w:r>"#,
    );
    let Some(Block::Para(p)) = d.blocks.first() else {
        panic!("expected paragraph in body");
    };
    assert_eq!(p.runs.len(), 4);
    assert_eq!(p.runs[0].format.kern_hp, Some(28));
    assert!(p.runs[0].format.kern_enabled(14.0));
    assert!(!p.runs[0].format.kern_enabled(13.5));
    // Empty w:kern without w:val is treated as 0 (off), never None default-enabled.
    assert_eq!(p.runs[1].format.kern_hp, Some(0));
    assert_eq!(p.runs[2].format.kern_hp, Some(0));
    assert_eq!(p.runs[3].format.kern_hp, None);
    assert!(!p.runs[3].format.kern_enabled(24.0));
}

fn kern_font_path() -> Option<PathBuf> {
    let candidates = [
        r"C:\Windows\Fonts\times.ttf",
        "/usr/share/fonts/truetype/liberation/LiberationSerif-Regular.ttf",
        "/usr/share/fonts/truetype/liberation2/LiberationSerif-Regular.ttf",
        "/usr/share/fonts/truetype/dejavu/DejaVuSerif.ttf",
        "/System/Library/Fonts/Supplemental/Times New Roman.ttf",
        "/usr/share/fonts/truetype/liberation/LiberationSans-Regular.ttf",
    ];
    candidates.iter().map(PathBuf::from).find(|p| p.is_file())
}

/// Expected sum of eligible horizontal `kern` adjustments for `text` at `size_pt`, or `None` if the
/// font exposes no eligible `kern` subtable pair data.
fn expected_kern_span(data: &[u8], text: &str, size_pt: f32) -> Option<f32> {
    let face = ttf_parser::Face::parse(data, 0).ok()?;
    let kern = face.tables().kern?;
    let subs: Vec<_> = kern
        .subtables
        .into_iter()
        .filter(|s| s.horizontal && !s.has_cross_stream && !s.variable && !s.has_state_machine)
        .collect();
    if subs.is_empty() {
        return None;
    }
    let upem = face.units_per_em() as f32;
    let mut chars = text.chars();
    let first = chars.next()?;
    let mut prev_gid = face.glyph_index(first)?;
    let mut units = 0i32;
    for ch in chars {
        let gid = face.glyph_index(ch)?;
        for sub in &subs {
            if let Some(v) = sub.glyphs_kerning(prev_gid, gid) {
                units += v as i32;
            }
        }
        prev_gid = gid;
    }
    Some(units as f32 * size_pt / upem)
}

#[test]
fn kern_table_applies_only_at_or_above_wkern_size() {
    let Some(path) = kern_font_path() else {
        return;
    };
    let Ok(data) = std::fs::read(&path) else {
        return;
    };
    // Find a pair whose repetition produces a measurable non-zero kern adjustment at 12pt.
    let pairs = [
        ('A', 'V'),
        ('V', 'A'),
        ('T', 'o'),
        ('W', 'a'),
        ('L', 'T'),
        ('Y', 'o'),
        ('P', 'a'),
        ('F', 'o'),
    ];
    let mut chosen: Option<(String, f32)> = None;
    for (a, b) in pairs {
        let mut s = String::new();
        for _ in 0..12 {
            s.push(a);
            s.push(b);
        }
        if let Some(k) = expected_kern_span(&data, &s, 12.0) {
            if k.abs() > 2.0 {
                chosen = Some((s, k));
                break;
            }
        }
    }
    let Some((text, expected_kern_pt)) = chosen else {
        return;
    };

    let Some(set) = ream_core::font::FontSet::new(&path) else {
        return;
    };
    let span_for = |rpr: &str| -> Option<(f32, usize)> {
        let xml = format!(
            r#"<?xml version="1.0"?><w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body><w:p><w:pPr><w:spacing w:before="0" w:after="0"/><w:jc w:val="left"/></w:pPr><w:r><w:rPr><w:rFonts w:ascii="Times New Roman" w:hAnsi="Times New Roman"/><w:sz w:val="24"/>{rpr}</w:rPr><w:t>{text}</w:t></w:r></w:p><w:sectPr><w:pgSz w:w="24000" w:h="16838"/><w:pgMar w:top="720" w:right="720" w:bottom="720" w:left="720"/></w:sectPr></w:body></w:document>"#
        );
        let doc = parse_document(
            &xml,
            &StyleTable::default(),
            &Theme::default(),
            &std::collections::HashMap::<String, usize>::new(),
        );
        let (lo, _) = layout(
            &doc,
            &set,
            &std::collections::HashMap::new(),
            12.0,
            &std::collections::HashMap::new(),
        );
        let line = lo.pages.first()?.lines.first()?;
        let first = line.glyphs.first()?;
        let last = line.glyphs.last()?;
        Some((last.x + last.adv - first.x, line.glyphs.len()))
    };

    let Some((span_off, n_off)) = span_for("") else {
        return;
    };
    let Some((span_on, n_on)) = span_for(r#"<w:kern w:val="24"/>"#) else {
        return;
    };
    let Some((span_above_thresh, _)) = span_for(r#"<w:kern w:val="25"/>"#) else {
        return;
    };

    assert_eq!(n_off, n_on, "wide page must keep test string on one line");
    assert_eq!(
        n_on,
        text.chars().count(),
        "single unbroken token has no line-break loss"
    );
    let measured_delta = span_on - span_off;
    assert!(
        (measured_delta - expected_kern_pt).abs() < 0.25,
        "measured kern delta {measured_delta} should match kern table delta {expected_kern_pt}"
    );
    assert!(
        (span_above_thresh - span_off).abs() < 0.05,
        "w:kern threshold above 12pt (25 half-points) must leave advances unkerned"
    );
}
