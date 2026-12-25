//! `w:sectPr/w:type` `oddPage` / `evenPage` section starts: page parity, header/footer-free
//! filler pages in the new section's page geometry, `pgNumType/@w:start` interaction and
//! chains of adjacent section breaks, verified against Word `ExportAsFixedFormat` probes.

mod common;

use std::collections::HashMap;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use ream_core::layout::{layout, Layout, Page};

static NEXT_DIR: AtomicUsize = AtomicUsize::new(0);

const NS: &str = "xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\" xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\"";
const PPR_SP: &str = r#"<w:spacing w:before="0" w:after="0" w:line="480" w:lineRule="exact"/>"#;

const CT: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">
<Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/>
<Default Extension="xml" ContentType="application/xml"/>
<Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/>
<Override PartName="/word/styles.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.styles+xml"/>
<Override PartName="/word/settings.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.settings+xml"/>
<Override PartName="/word/header1.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.header+xml"/>
<Override PartName="/word/header2.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.header+xml"/>
<Override PartName="/word/header3.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.header+xml"/>
<Override PartName="/word/header4.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.header+xml"/>
<Override PartName="/word/footer1.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.footer+xml"/>
<Override PartName="/word/footer2.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.footer+xml"/>
<Override PartName="/word/footer3.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.footer+xml"/>
<Override PartName="/word/footer4.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.footer+xml"/>
</Types>"#;

const RELS: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
<Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="word/document.xml"/>
</Relationships>"#;

const DRELS: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
<Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles" Target="styles.xml"/>
<Relationship Id="rId2" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/settings" Target="settings.xml"/>
<Relationship Id="rId10" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/header" Target="header1.xml"/>
<Relationship Id="rId11" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/header" Target="header2.xml"/>
<Relationship Id="rId12" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/header" Target="header3.xml"/>
<Relationship Id="rId13" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/header" Target="header4.xml"/>
<Relationship Id="rId14" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/footer" Target="footer1.xml"/>
<Relationship Id="rId15" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/footer" Target="footer2.xml"/>
<Relationship Id="rId16" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/footer" Target="footer3.xml"/>
<Relationship Id="rId17" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/footer" Target="footer4.xml"/>
</Relationships>"#;

fn styles_xml() -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><w:styles {NS}><w:docDefaults><w:rPrDefault><w:rPr><w:sz w:val="24"/></w:rPr></w:rPrDefault><w:pPrDefault><w:pPr>{PPR_SP}</w:pPr></w:pPrDefault></w:docDefaults></w:styles>"#
    )
}

fn hdr(text: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><w:hdr {NS}><w:p><w:r><w:t>{text}</w:t></w:r></w:p></w:hdr>"#
    )
}

fn ftr(prefix: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><w:ftr {NS}><w:p><w:r><w:t>{prefix}:</w:t></w:r><w:fldSimple w:instr=" PAGE "><w:r><w:t>0</w:t></w:r></w:fldSimple><w:r><w:t>/</w:t></w:r><w:fldSimple w:instr=" NUMPAGES "><w:r><w:t>0</w:t></w:r></w:fldSimple></w:p></w:ftr>"#
    )
}

fn sect_inner(ty: Option<&str>, pg_start: Option<i32>, s2: bool, height_pt: i32) -> String {
    let t = ty
        .map(|v| format!(r#"<w:type w:val="{v}"/>"#))
        .unwrap_or_default();
    let (hd, ev, ft, eft) = if s2 {
        (
            r#"<w:headerReference w:type="default" r:id="rId12"/>"#,
            r#"<w:headerReference w:type="even" r:id="rId13"/>"#,
            r#"<w:footerReference w:type="default" r:id="rId16"/>"#,
            r#"<w:footerReference w:type="even" r:id="rId17"/>"#,
        )
    } else {
        (
            r#"<w:headerReference w:type="default" r:id="rId10"/>"#,
            r#"<w:headerReference w:type="even" r:id="rId11"/>"#,
            r#"<w:footerReference w:type="default" r:id="rId14"/>"#,
            r#"<w:footerReference w:type="even" r:id="rId15"/>"#,
        )
    };
    let h_twips = height_pt * 20;
    let pn = pg_start
        .map(|n| format!(r#"<w:pgNumType w:start="{n}"/>"#))
        .unwrap_or_default();
    format!(
        "{hd}{ev}{ft}{eft}{t}<w:pgSz w:w=\"12000\" w:h=\"{h_twips}\"/><w:pgMar w:top=\"360\" w:right=\"360\" w:bottom=\"360\" w:left=\"360\" w:header=\"200\" w:footer=\"200\" w:gutter=\"0\"/>{pn}"
    )
}

fn sect_xml(ty: &str, pg_start: Option<i32>, s2: bool, height_pt: i32) -> String {
    format!(
        "<w:sectPr>{}</w:sectPr>",
        sect_inner(Some(ty), pg_start, s2, height_pt)
    )
}

fn body_sect(ty: Option<&str>, pg_start: Option<i32>, s2: bool, height_pt: i32) -> String {
    format!(
        "<w:sectPr>{}</w:sectPr>",
        sect_inner(ty, pg_start, s2, height_pt)
    )
}

fn para(text: &str, sect: Option<&str>, page_break_before: bool) -> String {
    let pbb = if page_break_before {
        "<w:pageBreakBefore/>"
    } else {
        ""
    };
    let sx = sect.unwrap_or("");
    format!(r#"<w:p><w:pPr>{PPR_SP}{pbb}{sx}</w:pPr><w:r><w:t>{text}</w:t></w:r></w:p>"#)
}

fn empty_break_para(ty: &str, s2: bool, height_pt: i32) -> String {
    let sx = sect_xml(ty, None, s2, height_pt);
    format!(r#"<w:p><w:pPr>{PPR_SP}{sx}</w:pPr></w:p>"#)
}

fn write_docx(dir: &Path, body: &str, settings_extra: &str) -> PathBuf {
    let doc = format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><w:document {NS}><w:body>{body}</w:body></w:document>"#
    );
    let settings = format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><w:settings {NS}>{settings_extra}</w:settings>"#
    );
    let path = dir.join("fixture.docx");
    let mut zip = zip::ZipWriter::new(std::fs::File::create(&path).expect("create docx"));
    let opts = zip::write::SimpleFileOptions::default();
    for (name, content) in [
        ("[Content_Types].xml", CT.to_string()),
        ("_rels/.rels", RELS.to_string()),
        ("word/_rels/document.xml.rels", DRELS.to_string()),
        ("word/document.xml", doc),
        ("word/styles.xml", styles_xml()),
        ("word/settings.xml", settings),
        ("word/header1.xml", hdr("HDR-ONE")),
        ("word/header2.xml", hdr("HDR-EVEN")),
        ("word/header3.xml", hdr("HDR-S2")),
        ("word/header4.xml", hdr("HDR-S2-EVEN")),
        ("word/footer1.xml", ftr("P")),
        ("word/footer2.xml", ftr("Q1")),
        ("word/footer3.xml", ftr("Q")),
        ("word/footer4.xml", ftr("QE")),
    ] {
        zip.start_file(name, opts).expect("zip entry");
        zip.write_all(content.as_bytes()).expect("write entry");
    }
    zip.finish().expect("finish zip");
    path
}

fn run_layout(body: &str, settings_extra: &str, two_pass: bool) -> Option<Layout> {
    let font_path = common::font_path()?;
    let id = NEXT_DIR.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("ream-oddeven-{}-{id}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("create temp dir");
    let path = write_docx(&dir, body, settings_extra);

    let parsed = ream_core::parse_file(&path).expect("parse fixture");
    let set = ream_core::font::FontSet::new(&font_path).expect("font set");
    let font_map: HashMap<String, usize> = HashMap::new();
    let refs: HashMap<Box<str>, ream_core::layout::PageRef> = HashMap::new();
    let (first, _) = layout(&parsed.doc, &set, &font_map, 12.0, &refs);
    let result = if two_pass && !first.anchors.is_empty() {
        let pages_of: HashMap<Box<str>, ream_core::layout::PageRef> = first
            .anchors
            .iter()
            .filter_map(|(n, p)| {
                first.pages.get(*p as usize).map(|pg| {
                    let fmt = parsed
                        .doc
                        .sections
                        .get(pg.sec)
                        .map(|s| s.pg_num_fmt)
                        .unwrap_or_default();
                    (
                        n.clone(),
                        ream_core::layout::PageRef {
                            page_num: pg.page_num,
                            fmt,
                        },
                    )
                })
            })
            .collect();
        layout(&parsed.doc, &set, &font_map, 12.0, &pages_of).0
    } else {
        first
    };
    let _ = std::fs::remove_dir_all(&dir);
    Some(result)
}

fn page_text(p: &Page) -> String {
    p.lines
        .iter()
        .map(|l| l.glyphs.iter().map(|g| g.ch).collect::<String>())
        .collect::<Vec<_>>()
        .join("|")
}

fn assert_blank_filler(p: &Page, expected_h_pt: f32) {
    assert!(p.no_hf, "filler page must carry no_hf");
    assert!(
        p.lines.is_empty() && p.rects.is_empty() && p.images.is_empty(),
        "filler page must have no header, footer or body lines: {}",
        page_text(p)
    );
    assert!(
        (p.setup.height - expected_h_pt).abs() < 0.01,
        "filler page height must use the new section's page geometry: got {} expected {}",
        p.setup.height,
        expected_h_pt
    );
}

#[test]
fn section0_even_page_shifts_printed_numbers_and_parity_headers() {
    // Word probe s0_even_numpages_check: section 0 has type=evenPage (starts at printed page 2 on
    // physical page 1, no PDF page inserted) and section 1 has type=evenPage. Printed numbers are
    // 2, 3, 4 on 3 physical pages; NUMPAGES stays 3; odd/even headers and footers follow printed parity.
    let s1 = format!(
        "<w:sectPr>{}</w:sectPr>",
        sect_inner(Some("evenPage"), None, false, 180)
    );
    let body = format!(
        "{}{}{}{}",
        para("S1-first", None, false),
        para("S1-second", Some(&s1), true),
        para("S2-body", None, false),
        body_sect(Some("evenPage"), None, true, 180)
    );
    let l = run_layout(&body, "<w:evenAndOddHeaders/>", false).expect("font available");
    assert_eq!(
        l.pages.len(),
        3,
        "pages: {:?}",
        l.pages.iter().map(page_text).collect::<Vec<_>>()
    );

    let t0 = page_text(&l.pages[0]);
    assert!(t0.contains("S1-first"), "p1 text: {t0}");
    assert!(
        t0.contains("HDR-EVEN"),
        "p1 printed 2 uses even header: {t0}"
    );
    assert!(t0.contains("Q1:2/3"), "p1 footer PAGE=2 NUMPAGES=3: {t0}");

    let t1 = page_text(&l.pages[1]);
    assert!(t1.contains("S1-second"), "p2 text: {t1}");
    assert!(
        t1.contains("HDR-ONE"),
        "p2 printed 3 uses default header: {t1}"
    );
    assert!(t1.contains("P:3/3"), "p2 footer PAGE=3 NUMPAGES=3: {t1}");

    let t2 = page_text(&l.pages[2]);
    assert!(
        !l.pages[2].no_hf,
        "S2 starts on physical page 3 without filler"
    );
    assert!(t2.contains("S2-body"), "p3 text: {t2}");
    assert!(
        t2.contains("HDR-S2-EVEN"),
        "p3 printed 4 uses S2 even header: {t2}"
    );
    assert!(t2.contains("QE:4/3"), "p3 footer PAGE=4 NUMPAGES=3: {t2}");
}

#[test]
fn trailing_empty_noncontinuous_section_emits_its_own_page() {
    // Word probe trailing_empty_sect: S1 paragraph carries sectPr (t1), zero paragraphs follow it,
    // and the body sectPr (t2) closes the last empty section.
    // t2 = NextPage -> 2 pages, S2 header/footer on page 2, no filler.
    let s1_np = format!(
        "<w:sectPr>{}</w:sectPr>",
        sect_inner(Some("nextPage"), None, false, 180)
    );
    let b_np = format!(
        "{}{}",
        para("S1-only", Some(&s1_np), false),
        body_sect(Some("nextPage"), None, true, 180)
    );
    let l = run_layout(&b_np, "", false).expect("font available");
    assert_eq!(
        l.pages.len(),
        2,
        "np pages: {:?}",
        l.pages.iter().map(page_text).collect::<Vec<_>>()
    );
    assert!(page_text(&l.pages[0]).contains("S1-only"));
    assert!(!l.pages[1].no_hf);
    let t1 = page_text(&l.pages[1]);
    assert!(
        t1.contains("HDR-S2") && t1.contains("Q:2/2") && !t1.contains("S1-only"),
        "p2: {t1}"
    );

    // t2 = oddPage -> 3 pages: S1, headerless filler page 2, S2 page 3 (Q:3/3).
    let b_odd = format!(
        "{}{}",
        para("S1-only", Some(&s1_np), false),
        body_sect(Some("oddPage"), None, true, 180)
    );
    let l = run_layout(&b_odd, "", false).expect("font available");
    assert_eq!(
        l.pages.len(),
        3,
        "odd pages: {:?}",
        l.pages.iter().map(page_text).collect::<Vec<_>>()
    );
    assert_blank_filler(&l.pages[1], 180.0);
    let t2 = page_text(&l.pages[2]);
    assert!(
        !l.pages[2].no_hf && t2.contains("HDR-S2") && t2.contains("Q:3/3"),
        "p3: {t2}"
    );

    // t2 = evenPage -> 2 pages: next printed number 2 already even, so S2 lands directly on page 2.
    let b_even = format!(
        "{}{}",
        para("S1-only", Some(&s1_np), false),
        body_sect(Some("evenPage"), None, true, 180)
    );
    let l = run_layout(&b_even, "", false).expect("font available");
    assert_eq!(
        l.pages.len(),
        2,
        "even pages: {:?}",
        l.pages.iter().map(page_text).collect::<Vec<_>>()
    );
    let t1e = page_text(&l.pages[1]);
    assert!(
        !l.pages[1].no_hf && t1e.contains("Q:2/2") && !t1e.contains("QE:"),
        "p2 even: {t1e}"
    );
}

#[test]
fn fld_simple_field_does_not_swallow_surrounding_text() {
    let Some(font_path) = common::font_path() else {
        return;
    };
    let id = NEXT_DIR.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("ream-fldsimple-{}-{id}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("create temp dir");
    // Body: text before, inside cached result, between two simple fields, and after simple fields.
    // Self-closing fldSimple must not leak field state either.
    let body = format!(
        r#"<w:p><w:pPr>{PPR_SP}</w:pPr><w:r><w:t>Alpha</w:t></w:r><w:fldSimple w:instr=" PAGE "><w:r><w:t>99</w:t></w:r></w:fldSimple><w:r><w:t>Beta</w:t></w:r><w:fldSimple w:instr=" NUMPAGES "/><w:r><w:t>Gamma</w:t></w:r></w:p>{}"#,
        body_sect(None, None, false, 180)
    );
    let path = write_docx(&dir, &body, "");
    let parsed = ream_core::parse_file(&path).expect("parse fixture");
    let set = ream_core::font::FontSet::new(&font_path).expect("font set");
    let (l, _) = layout(&parsed.doc, &set, &HashMap::new(), 12.0, &HashMap::new());
    assert_eq!(l.pages.len(), 1);
    let t = page_text(&l.pages[0]);
    // In body flow, field placeholders \u{2} / \u{3} only resolve in header/footer `region` or layout field handling;
    // at minimum every literal run around the fields must survive.
    assert!(t.contains("Alpha"), "text before fldSimple lost: {t}");
    assert!(
        t.contains("Beta"),
        "text between fldSimple fields lost: {t}"
    );
    assert!(t.contains("Gamma"), "text after fldSimple lost: {t}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn odd_and_even_breaks_match_word_page_counts_and_filler_pages() {
    let Some(l1) = run_layout(
        &format!(
            "{}{}{}",
            para(
                "S1-body",
                Some(&sect_xml("nextPage", None, false, 180)),
                false
            ),
            para("S2-body", None, false),
            body_sect(Some("oddPage"), None, true, 180)
        ),
        "",
        false,
    ) else {
        return;
    };
    assert_eq!(l1.pages.len(), 3, "odd from p1 -> 3 pages");
    assert!(page_text(&l1.pages[0]).contains("S1-body"));
    assert!(page_text(&l1.pages[0]).contains("P:1/3"));
    assert_blank_filler(&l1.pages[1], 180.0);
    let p3 = page_text(&l1.pages[2]);
    assert!(!l1.pages[2].no_hf);
    assert!(
        p3.contains("S2-body") && p3.contains("HDR-S2") && p3.contains("Q:3/3"),
        "p3 text: {p3}"
    );

    let s1_np = sect_xml("nextPage", None, false, 180);
    let l2 = run_layout(
        &format!(
            "{}{}{}{}",
            para("S1-first", None, false),
            para("S1-second", Some(&s1_np), true),
            para("S2-body", None, false),
            body_sect(Some("oddPage"), None, true, 180)
        ),
        "",
        false,
    )
    .expect("font available");
    assert_eq!(l2.pages.len(), 3, "odd from p2 -> 3 pages");
    assert!(page_text(&l2.pages[0]).contains("S1-first"));
    assert!(page_text(&l2.pages[1]).contains("S1-second"));
    assert!(l2.pages.iter().all(|p| !p.no_hf));
    assert!(page_text(&l2.pages[2]).contains("Q:3/3"));

    let l3 = run_layout(
        &format!(
            "{}{}{}",
            para("S1-body", Some(&s1_np), false),
            para("S2-body", None, false),
            body_sect(Some("evenPage"), None, true, 180)
        ),
        "",
        false,
    )
    .expect("font available");
    assert_eq!(l3.pages.len(), 2, "even from p1 -> 2 pages");
    assert!(l3.pages.iter().all(|p| !p.no_hf));
    assert!(page_text(&l3.pages[1]).contains("Q:2/2"));

    let l4 = run_layout(
        &format!(
            "{}{}{}{}",
            para("S1-first", None, false),
            para("S1-second", Some(&s1_np), true),
            para("S2-body", None, false),
            body_sect(Some("evenPage"), None, true, 180)
        ),
        "",
        false,
    )
    .expect("font available");
    assert_eq!(l4.pages.len(), 4, "even from p2 -> 4 pages");
    assert!(
        page_text(&l4.pages[0]).contains("S1-first") && page_text(&l4.pages[0]).contains("P:1/4")
    );
    assert!(
        page_text(&l4.pages[1]).contains("S1-second") && page_text(&l4.pages[1]).contains("P:2/4")
    );
    assert_blank_filler(&l4.pages[2], 180.0);
    assert!(page_text(&l4.pages[3]).contains("Q:4/4"));
}

#[test]
fn odd_even_filler_uses_new_page_geometry_and_parity_headers() {
    let s1_np = sect_xml("nextPage", None, false, 180);
    let body = format!(
        "{}{}{}{}",
        para("S1-first", None, false),
        para("S1-second", Some(&s1_np), true),
        para("S2-body", None, false),
        body_sect(Some("evenPage"), None, true, 120)
    );
    let Some(l) = run_layout(&body, "<w:evenAndOddHeaders/>", false) else {
        return;
    };
    assert_eq!(l.pages.len(), 4);
    assert!(page_text(&l.pages[0]).contains("HDR-ONE"));
    assert!(
        page_text(&l.pages[1]).contains("HDR-EVEN") && page_text(&l.pages[1]).contains("Q1:2/4"),
        "even page of S1 takes even header and footer: {}",
        page_text(&l.pages[1])
    );
    assert_blank_filler(&l.pages[2], 120.0);
    assert!((l.pages[3].setup.height - 120.0).abs() < 0.01);
    let p4 = page_text(&l.pages[3]);
    assert!(
        p4.contains("HDR-S2-EVEN") && p4.contains("QE:4/4") && !p4.contains("HDR-ONE"),
        "S2 even page headers: {p4}"
    );

    // S2 lands on odd page 3 after filler p2 when S2 is oddPage and S1 spans 2 pages -> no filler needed; test odd from p1:
    let body_odd = format!(
        "{}{}{}",
        para(
            "S1-only",
            Some(&sect_xml("nextPage", None, false, 180)),
            false
        ),
        para("S2-body", None, false),
        body_sect(Some("oddPage"), None, true, 120)
    );
    let lo = run_layout(&body_odd, "<w:evenAndOddHeaders/>", false).expect("font available");
    assert_eq!(lo.pages.len(), 3);
    assert_blank_filler(&lo.pages[1], 120.0);
    let p3 = page_text(&lo.pages[2]);
    assert!(
        p3.contains("HDR-S2") && !p3.contains("HDR-S2-EVEN") && p3.contains("Q:3/3"),
        "S2 odd page 3 takes default header, not even header: {p3}"
    );
}

#[test]
fn pg_num_start_restart_omits_physical_filler_pages() {
    // With w:pgNumType/@w:start Word adjusts the starting page number's parity rather than
    // inserting a physical filler page, so S2 starts on the very next physical page.
    let s1_np = sect_xml("nextPage", None, false, 180);
    for (s1_two_pages, ty, start, expected_pages) in [
        (false, "oddPage", 1, 2usize),
        (false, "oddPage", 2, 2),
        (true, "evenPage", 1, 3),
        (true, "evenPage", 2, 3),
    ] {
        let s1_part = if s1_two_pages {
            format!(
                "{}{}",
                para("S1-a", None, false),
                para("S1-b", Some(&s1_np), true)
            )
        } else {
            para("S1-a", Some(&s1_np), false)
        };
        let body = format!(
            "{}{}{}",
            s1_part,
            para("S2-body", None, false),
            body_sect(Some(ty), Some(start), true, 180)
        );
        let Some(l) = run_layout(&body, "", false) else {
            return;
        };
        assert_eq!(
            l.pages.len(),
            expected_pages,
            "pgNumType start={start} ty={ty} s1_two={s1_two_pages}"
        );
        assert!(
            l.pages.iter().all(|p| !p.no_hf),
            "no filler page when pgNumType restarts"
        );
        assert!(page_text(&l.pages[expected_pages - 1]).contains("S2-body"));
    }
}

#[test]
fn odd_even_pageref_and_adjacent_section_break_chains() {
    let s1_np = sect_xml("nextPage", None, false, 180);
    let body_pageref = format!(
        r#"<w:p><w:pPr>{PPR_SP}</w:pPr><w:r><w:t>Ref:</w:t></w:r><w:fldSimple w:instr=" PAGEREF bmT "><w:r><w:t>1</w:t></w:r></w:fldSimple></w:p>{}<w:p><w:pPr>{PPR_SP}</w:pPr><w:bookmarkStart w:id="9" w:name="bmT"/><w:r><w:t>Target</w:t></w:r><w:bookmarkEnd w:id="9"/></w:p>{}"#,
        para("S1-end", Some(&s1_np), false),
        body_sect(Some("oddPage"), None, true, 180)
    );
    let Some(l) = run_layout(&body_pageref, "", true) else {
        return;
    };
    assert_eq!(l.pages.len(), 3);
    assert!(
        page_text(&l.pages[0]).contains("Ref:3"),
        "PAGEREF across blank page: {}",
        page_text(&l.pages[0])
    );
    assert!(page_text(&l.pages[2]).contains("Target"));
    let anchor = l
        .anchors
        .iter()
        .find(|(n, _)| &**n == "bmT")
        .map(|(_, p)| *p);
    assert_eq!(anchor, Some(2), "bookmark page index after filler page");

    // Non-empty S2 between two oddPage starts -> p1 S1, p2 blank, p3 S2, p4 blank, p5 S3.
    let b_chain1 = format!(
        "{}{}{}{}",
        para(
            "S1-content",
            Some(&sect_xml("nextPage", None, false, 180)),
            false
        ),
        para(
            "S2-content",
            Some(&sect_xml("oddPage", None, false, 180)),
            false
        ),
        para("S3-content", None, false),
        body_sect(Some("oddPage"), None, true, 180)
    );
    let c1 = run_layout(&b_chain1, "", false).expect("font available");
    assert_eq!(c1.pages.len(), 5);
    assert!(page_text(&c1.pages[0]).contains("S1-content"));
    assert_blank_filler(&c1.pages[1], 180.0);
    assert!(page_text(&c1.pages[2]).contains("S2-content"));
    assert_blank_filler(&c1.pages[3], 180.0);
    assert!(page_text(&c1.pages[4]).contains("S3-content"));

    // Empty S2 (only_break paragraph carrying S2's own sectPr oddPage) between two odd starts -> Word also gives 5 pages.
    let b_chain2 = format!(
        "{}{}{}{}",
        para(
            "S1-content",
            Some(&sect_xml("nextPage", None, false, 180)),
            false
        ),
        empty_break_para("oddPage", false, 180),
        para("S3-content", None, false),
        body_sect(Some("oddPage"), None, true, 180)
    );
    let c2 = run_layout(&b_chain2, "", false).expect("font available");
    assert_eq!(
        c2.pages.len(),
        5,
        "empty S2 still owns its starting page, like Word"
    );
    assert!(page_text(&c2.pages[0]).contains("S1-content"));
    assert_blank_filler(&c2.pages[1], 180.0);
    assert!(
        !page_text(&c2.pages[2]).contains("S3-content")
            && !page_text(&c2.pages[2]).contains("S1-content"),
        "page 3 belongs to empty S2"
    );
    assert_blank_filler(&c2.pages[3], 180.0);
    assert!(page_text(&c2.pages[4]).contains("S3-content"));

    // S1 continuous, empty S2 nextPage, S3 nextPage -> Word gives 3 pages (S2's page 2 stays S2's own page).
    let b_chain3 = format!(
        "{}{}{}{}",
        para(
            "S1A",
            Some(&sect_xml("continuous", None, false, 180)),
            false
        ),
        empty_break_para("nextPage", false, 180),
        para("S3A", None, false),
        body_sect(Some("nextPage"), None, false, 180)
    );
    let c3 = run_layout(&b_chain3, "", false).expect("font available");
    assert_eq!(
        c3.pages.len(),
        3,
        "S1cont + empty S2 nextPage + S3 nextPage -> 3 pages"
    );
    assert!(page_text(&c3.pages[0]).contains("S1A"));
    assert!(page_text(&c3.pages[2]).contains("S3A"));

    // Ordinary single nextPage section break on a trailing empty paragraph still flows S2 straight onto page 2.
    let b_plain = format!(
        "{}{}{}",
        para("S1A", None, false),
        empty_break_para("nextPage", false, 180),
        body_sect(Some("nextPage"), None, false, 180)
    );
    // Put S2A inside S2: S1A + trailing empty break para (sectPr1 nextPage), then S2A in S2.
    let b_plain2 = format!(
        "{}{}{}{}",
        para("S1A", None, false),
        empty_break_para("nextPage", false, 180),
        para("S2A", None, false),
        body_sect(Some("nextPage"), None, false, 180)
    );
    let _ = b_plain;
    let cp = run_layout(&b_plain2, "", false).expect("font available");
    assert_eq!(cp.pages.len(), 2);
    assert!(page_text(&cp.pages[0]).contains("S1A"));
    assert!(page_text(&cp.pages[1]).contains("S2A"));
}
