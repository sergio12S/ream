//! `w:pgNumType` page-number restart (`w:start`) and format (`w:fmt`), `SECTIONPAGES`,
//! per-section `titlePg` and continuous-section shared-page header ownership, verified
//! against Word `ExportAsFixedFormat` probe output.

mod common;

use std::collections::HashMap;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use ream_core::layout::{layout, Layout, Page};

static NEXT_DIR: AtomicUsize = AtomicUsize::new(0);

const NS: &str = "xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\" xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\"";
const SP: &str = r#"<w:spacing w:before="0" w:after="0" w:line="480" w:lineRule="exact"/>"#;

struct HfParts {
    /// `(key, xml_inner)`; referenced in `sectPr` as `rIdH{key}` / `rIdF{key}`.
    headers: Vec<(&'static str, String)>,
    footers: Vec<(&'static str, String)>,
}

fn fld(instr: &str) -> String {
    format!(r#"<w:fldSimple w:instr="{instr}"><w:r><w:t>0</w:t></w:r></w:fldSimple>"#)
}

fn ptext(text: &str) -> String {
    format!(r#"<w:p><w:r><w:t>{text}</w:t></w:r></w:p>"#)
}

fn hf_f(text: &str, f1: &str, f2: &str) -> String {
    format!(
        "<w:p><w:r><w:t>{text}</w:t></w:r>{}{}{}</w:p>",
        fld(f1),
        r#"<w:r><w:t>/</w:t></w:r>"#,
        fld(f2)
    )
}

#[allow(clippy::too_many_arguments)]
fn sect(
    wtype: &str,
    start: Option<i32>,
    fmt: Option<&str>,
    title_pg: bool,
    hdr: &str,
    ftr: &str,
    first_hdr: Option<&str>,
    first_ftr: Option<&str>,
) -> String {
    let mut s = format!(r#"<w:headerReference w:type="default" r:id="rIdH{hdr}"/>"#);
    if let Some(h) = first_hdr {
        s.push_str(&format!(
            r#"<w:headerReference w:type="first" r:id="rIdH{h}"/>"#
        ));
    }
    s.push_str(&format!(
        r#"<w:footerReference w:type="default" r:id="rIdF{ftr}"/>"#
    ));
    if let Some(f) = first_ftr {
        s.push_str(&format!(
            r#"<w:footerReference w:type="first" r:id="rIdF{f}"/>"#
        ));
    }
    if title_pg {
        s.push_str("<w:titlePg/>");
    }
    s.push_str(
        r#"<w:pgSz w:w="11906" w:h="16838"/><w:pgMar w:top="1440" w:right="1440" w:bottom="1440" w:left="1440" w:header="720" w:footer="720" w:gutter="0"/>"#,
    );
    if wtype != "nextPage" {
        s.push_str(&format!(r#"<w:type w:val="{wtype}"/>"#));
    }
    let mut attrs = String::new();
    if let Some(st) = start {
        attrs.push_str(&format!(r#" w:start="{st}""#));
    }
    if let Some(fm) = fmt {
        attrs.push_str(&format!(r#" w:fmt="{fm}""#));
    }
    if !attrs.is_empty() {
        s.push_str(&format!("<w:pgNumType{attrs}/>"));
    }
    format!("<w:sectPr>{s}</w:sectPr>")
}

fn para(text: &str, bm: Option<(&str, u32)>, sect_xml: Option<&str>) -> String {
    let ppr = match sect_xml {
        Some(sx) => format!("<w:pPr>{SP}{sx}</w:pPr>"),
        None => format!("<w:pPr>{SP}</w:pPr>"),
    };
    let bm_s = bm
        .map(|(n, id)| format!(r#"<w:bookmarkStart w:id="{id}" w:name="{n}"/>"#))
        .unwrap_or_default();
    let bm_e = bm
        .map(|(_, id)| format!(r#"<w:bookmarkEnd w:id="{id}"/>"#))
        .unwrap_or_default();
    format!(r#"<w:p>{ppr}{bm_s}<w:r><w:t>{text}</w:t></w:r>{bm_e}</w:p>"#)
}

const BR: &str = r#"<w:p><w:r><w:br w:type="page"/></w:r></w:p>"#;

fn write_docx(dir: &Path, body: &str, body_sect: &str, hf: &HfParts, even_odd: bool) -> PathBuf {
    let doc = format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><w:document {NS}><w:body>{body}{body_sect}</w:body></w:document>"#
    );
    let mut rels = String::from(
        r#"<Relationship Id="rIdStyles" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles" Target="styles.xml"/><Relationship Id="rIdSettings" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/settings" Target="settings.xml"/>"#,
    );
    let mut hf_overrides = String::new();
    let mut parts: Vec<(String, String)> = vec![
        ("[Content_Types].xml".into(), String::new()),
        ("_rels/.rels".into(), String::new()),
        ("word/document.xml".into(), doc),
    ];
    for (key, inner) in &hf.headers {
        let rid = format!("rIdH{key}");
        let target = format!("header_{key}.xml");
        rels.push_str(&format!(r#"<Relationship Id="{rid}" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/header" Target="{target}"/>"#));
        hf_overrides.push_str(&format!(
            "<Override PartName=\"/word/{target}\" ContentType=\"application/vnd.openxmlformats-officedocument.wordprocessingml.header+xml\"/>"
        ));
        parts.push((
            format!("word/{target}"),
            format!(r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><w:hdr {NS}>{inner}</w:hdr>"#),
        ));
    }
    for (key, inner) in &hf.footers {
        let rid = format!("rIdF{key}");
        let target = format!("footer_{key}.xml");
        rels.push_str(&format!(r#"<Relationship Id="{rid}" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/footer" Target="{target}"/>"#));
        hf_overrides.push_str(&format!(
            "<Override PartName=\"/word/{target}\" ContentType=\"application/vnd.openxmlformats-officedocument.wordprocessingml.footer+xml\"/>"
        ));
        parts.push((
            format!("word/{target}"),
            format!(r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><w:ftr {NS}>{inner}</w:ftr>"#),
        ));
    }
    parts[0].1 = format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/><Override PartName="/word/styles.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.styles+xml"/><Override PartName="/word/settings.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.settings+xml"/>{hf_overrides}</Types>"#
    );
    parts[1].1 = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="word/document.xml"/></Relationships>"#.to_string();
    parts.push((
        "word/_rels/document.xml.rels".into(),
        format!(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">{rels}</Relationships>"#
        ),
    ));
    parts.push((
        "word/styles.xml".into(),
        format!(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><w:styles {NS}><w:docDefaults><w:rPrDefault><w:rPr><w:sz w:val="22"/></w:rPr></w:rPrDefault><w:pPrDefault><w:pPr>{SP}</w:pPr></w:pPrDefault></w:docDefaults><w:style w:type="paragraph" w:default="1" w:styleId="Normal"><w:name w:val="Normal"/></w:style></w:styles>"#
        ),
    ));
    parts.push((
        "word/settings.xml".into(),
        format!(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><w:settings {NS}>{}</w:settings>"#,
            if even_odd { "<w:evenAndOddHeaders/>" } else { "" }
        ),
    ));

    let path = dir.join("pgnum.docx");
    let mut zip = zip::ZipWriter::new(std::fs::File::create(&path).expect("create docx"));
    let opts = zip::write::SimpleFileOptions::default();
    for (name, content) in parts {
        zip.start_file(name, opts).expect("zip entry");
        zip.write_all(content.as_bytes()).expect("write entry");
    }
    zip.finish().expect("finish zip");
    path
}

fn run_layout(body: &str, body_sect: &str, hf: &HfParts, even_odd: bool) -> Option<Layout> {
    let font_path = common::font_path()?;
    let id = NEXT_DIR.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("ream-pgnum-{}-{id}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("create temp dir");
    let path = write_docx(&dir, body, body_sect, hf, even_odd);

    let parsed = ream_core::parse_file(&path).expect("parse fixture");
    let set = ream_core::font::FontSet::new(&font_path).expect("font set");
    let font_map: HashMap<String, usize> = HashMap::new();
    let empty: HashMap<Box<str>, ream_core::layout::PageRef> = HashMap::new();
    let (first, _) = layout(&parsed.doc, &set, &font_map, 11.0, &empty);
    let result = if first.anchors.is_empty() {
        first
    } else {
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
        layout(&parsed.doc, &set, &font_map, 11.0, &pages_of).0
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

#[test]
fn pg_num_start_restarts_and_adjusts_parity_without_filler_pages() {
    let hf = HfParts {
        headers: vec![],
        footers: vec![
            ("A", hf_f("A:", "PAGE", "NUMPAGES")),
            ("B", hf_f("B:", "PAGE", "NUMPAGES")),
        ],
    };
    // S1 two pages (1, 2); S2 evenPage start=1 -> starts printed 2 on physical p3, no filler page.
    let s0 = sect("nextPage", None, None, false, "A", "A", None, None);
    let body = format!(
        "{}{}{}{}",
        para("S1A", None, None),
        BR,
        para("S1B", None, Some(&s0)),
        para("S2A", None, None),
    );
    let l = run_layout(
        &body,
        &sect("evenPage", Some(1), None, false, "B", "B", None, None),
        &hf,
        false,
    )
    .unwrap();
    assert_eq!(l.pages.len(), 3);
    assert!(
        page_text(&l.pages[2]).contains("B:2/3"),
        "{}",
        page_text(&l.pages[2])
    );

    // S1 one page; S2 oddPage start=2 -> shifted up to 3 on physical p2.
    let body = format!(
        "{}{}",
        para("S1A", None, Some(&s0)),
        para("S2A", None, None),
    );
    let l = run_layout(
        &body,
        &sect("oddPage", Some(2), None, false, "B", "B", None, None),
        &hf,
        false,
    )
    .unwrap();
    assert_eq!(l.pages.len(), 2);
    assert!(
        page_text(&l.pages[1]).contains("B:3/2"),
        "{}",
        page_text(&l.pages[1])
    );
}

#[test]
fn pg_num_fmt_roman_to_decimal_resets_format_but_continues_value() {
    let hf = HfParts {
        headers: vec![],
        footers: vec![("F", hf_f("FN:", "PAGE", "NUMPAGES"))],
    };
    // S1 lowerRoman start=1 on 3 pages -> i/5, ii/5, iii/5; S2 decimal start=1 -> 1/5, 2/5.
    let s0 = sect(
        "nextPage",
        Some(1),
        Some("lowerRoman"),
        false,
        "F",
        "F",
        None,
        None,
    );
    let body = format!(
        "{}{BR}{}{BR}{}{}{BR}{}",
        para("S1a", None, None),
        para("S1b", None, None),
        para("S1c", None, Some(&s0)),
        para("S2a", None, None),
        para("S2b", None, None),
    );
    let l = run_layout(
        &body,
        &sect(
            "nextPage",
            Some(1),
            Some("decimal"),
            false,
            "F",
            "F",
            None,
            None,
        ),
        &hf,
        false,
    )
    .unwrap();
    assert_eq!(l.pages.len(), 5);
    for (i, exp) in ["FN:i/5", "FN:ii/5", "FN:iii/5", "FN:1/5", "FN:2/5"]
        .iter()
        .enumerate()
    {
        assert!(
            page_text(&l.pages[i]).contains(exp),
            "page {i}: {}",
            page_text(&l.pages[i])
        );
    }

    // S2 omits pgNumType: value continues (2 -> 3) but format resets to decimal (3, not iii).
    let body = format!(
        "{}{BR}{}{}{BR}{}",
        para("R1", None, None),
        para("R2", None, Some(&s0)),
        para("N1", None, None),
        para("N2", None, None),
    );
    let l = run_layout(
        &body,
        &sect("nextPage", None, None, false, "F", "F", None, None),
        &hf,
        false,
    )
    .unwrap();
    assert_eq!(l.pages.len(), 4);
    assert!(
        page_text(&l.pages[2]).contains("FN:3/4"),
        "{}",
        page_text(&l.pages[2])
    );
    assert!(
        page_text(&l.pages[3]).contains("FN:4/4"),
        "{}",
        page_text(&l.pages[3])
    );

    // start=0 displays 0 on first page (NUMPAGES still decimal total).
    let l = run_layout(
        &format!("{}{BR}{}", para("Z1", None, None), para("Z2", None, None)),
        &sect("nextPage", Some(0), None, false, "F", "F", None, None),
        &hf,
        false,
    )
    .unwrap();
    assert_eq!(l.pages.len(), 2);
    assert!(
        page_text(&l.pages[0]).contains("FN:0/2"),
        "{}",
        page_text(&l.pages[0])
    );
    assert!(
        page_text(&l.pages[1]).contains("FN:1/2"),
        "{}",
        page_text(&l.pages[1])
    );
}

#[test]
fn pg_num_fmt_letters_roman_and_decimal_zero() {
    let hf = HfParts {
        headers: vec![],
        footers: vec![("F", hf_f("F:", "PAGE", "NUMPAGES"))],
    };
    let mut b = String::new();
    for i in 0..4 {
        if i > 0 {
            b.push_str(BR);
        }
        b.push_str(&para(&format!("L{i}"), None, None));
    }
    let l = run_layout(
        &b,
        &sect(
            "nextPage",
            Some(25),
            Some("lowerLetter"),
            false,
            "F",
            "F",
            None,
            None,
        ),
        &hf,
        false,
    )
    .unwrap();
    assert_eq!(l.pages.len(), 4);
    for (i, exp) in ["F:y/4", "F:z/4", "F:aa/4", "F:bb/4"].iter().enumerate() {
        assert!(
            page_text(&l.pages[i]).contains(exp),
            "page {i}: {}",
            page_text(&l.pages[i])
        );
    }

    let l = run_layout(
        &para("U", None, None),
        &sect(
            "nextPage",
            Some(4),
            Some("upperRoman"),
            false,
            "F",
            "F",
            None,
            None,
        ),
        &hf,
        false,
    )
    .unwrap();
    assert!(
        page_text(&l.pages[0]).contains("F:IV/1"),
        "{}",
        page_text(&l.pages[0])
    );

    let l = run_layout(
        &format!("{}{BR}{}", para("D1", None, None), para("D2", None, None)),
        &sect(
            "nextPage",
            Some(4),
            Some("decimalZero"),
            false,
            "F",
            "F",
            None,
            None,
        ),
        &hf,
        false,
    )
    .unwrap();
    assert!(page_text(&l.pages[0]).contains("F:04/2"));
    assert!(page_text(&l.pages[1]).contains("F:05/2"));
}

#[test]
fn continuous_section_ignores_pg_num_and_shared_page_uses_first_section_hf() {
    let hf = HfParts {
        headers: vec![("H0", ptext("HDR-S0")), ("H1", ptext("HDR-S1"))],
        footers: vec![
            ("F0", hf_f("F0:", "PAGE", "NUMPAGES")),
            ("F1", hf_f("F1:", "PAGE", "NUMPAGES")),
        ],
    };
    // S0 ends on S0-A; body sectPr continuous start=5 -> shares p1, keeps S0 header/footer and page 1.
    let body = format!(
        "{}{}",
        para(
            "S0-A",
            None,
            Some(&sect("nextPage", None, None, false, "H0", "F0", None, None))
        ),
        para("S1-B", None, None),
    );
    let l = run_layout(
        &body,
        &sect(
            "continuous",
            Some(5),
            Some("lowerRoman"),
            false,
            "H1",
            "F1",
            None,
            None,
        ),
        &hf,
        false,
    )
    .unwrap();
    assert_eq!(l.pages.len(), 1);
    let t = page_text(&l.pages[0]);
    assert!(t.contains("HDR-S0") && !t.contains("HDR-S1"), "{t}");
    assert!(t.contains("F0:1/1") && !t.contains("F1:"), "{t}");
}

#[test]
fn section_pages_reports_section_length_separately_from_total() {
    let sp_ftr = format!(
        "<w:p><w:r><w:t>SP:</w:t></w:r>{}<w:r><w:t>:</w:t></w:r>{}</w:p>",
        fld("PAGE"),
        fld("SECTIONPAGES")
    );
    let hf = HfParts {
        headers: vec![],
        footers: vec![("SP", sp_ftr)],
    };
    let s0 = sect(
        "nextPage",
        Some(1),
        Some("lowerRoman"),
        false,
        "SP",
        "SP",
        None,
        None,
    );
    let body = format!(
        "{}{BR}{}{BR}{}{}{BR}{}",
        para("A1", None, None),
        para("A2", None, None),
        para("A3", None, Some(&s0)),
        para("B1", None, None),
        para("B2", None, None),
    );
    let l = run_layout(
        &body,
        &sect(
            "nextPage",
            Some(1),
            Some("decimal"),
            false,
            "SP",
            "SP",
            None,
            None,
        ),
        &hf,
        false,
    )
    .unwrap();
    assert_eq!(l.pages.len(), 5);
    for (i, exp) in ["SP:i:3", "SP:ii:3", "SP:iii:3", "SP:1:2", "SP:2:2"]
        .iter()
        .enumerate()
    {
        assert!(
            page_text(&l.pages[i]).contains(exp),
            "page {i}: {}",
            page_text(&l.pages[i])
        );
    }
}

#[test]
fn pageref_uses_target_format_and_switch_overrides() {
    let hf = HfParts {
        headers: vec![],
        footers: vec![("F", hf_f("F:", "PAGE", "NUMPAGES"))],
    };
    let s0 = sect(
        "nextPage",
        Some(1),
        Some("lowerRoman"),
        false,
        "F",
        "F",
        None,
        None,
    );
    let refs_para = format!(
        concat!(
            "<w:p><w:r><w:t>R1=</w:t></w:r>{d1}",
            "<w:r><w:t>|R2=</w:t></w:r>{d2}",
            "<w:r><w:t>|R3=</w:t></w:r>{d3}",
            "<w:r><w:t>|R4=</w:t></w:r>{d4}",
            "<w:r><w:t>|R5=</w:t></w:r>{d5}",
            "<w:r><w:t>|R6=</w:t></w:r>{cx}</w:p>"
        ),
        d1 = fld("PAGEREF bmB"),
        d2 = fld("PAGEREF bmB \\* arabic"),
        d3 = fld("PAGEREF bmB \\* ROMAN"),
        d4 = fld("PAGEREF bmB \\* ALPHABETIC"),
        d5 = fld("PAGEREF bmB \\h"),
        cx = concat!(
            r#"<w:r><w:fldChar w:fldCharType="begin"/></w:r>"#,
            r#"<w:r><w:instrText xml:space="preserve"> PAGEREF bmB \* alphabetic </w:instrText></w:r>"#,
            r#"<w:r><w:fldChar w:fldCharType="separate"/></w:r><w:r><w:t>0</w:t></w:r>"#,
            r#"<w:r><w:fldChar w:fldCharType="end"/></w:r>"#,
        ),
    );
    let body = format!(
        "{}{BR}{}{}{}",
        para("RB1", Some(("bmA", 1)), None),
        para("RB2", Some(("bmB", 2)), Some(&s0)),
        para("R1", None, None),
        refs_para,
    );
    let l = run_layout(
        &body,
        &sect(
            "nextPage",
            Some(1),
            Some("decimal"),
            false,
            "F",
            "F",
            None,
            None,
        ),
        &hf,
        false,
    )
    .unwrap();
    assert_eq!(l.pages.len(), 3);
    let joined: String = l.pages.iter().map(page_text).collect::<Vec<_>>().join("\n");
    for exp in ["R1=ii", "R2=2", "R3=II", "R4=B", "R5=ii", "R6=b"] {
        assert!(joined.contains(exp), "missing {exp} in {joined}");
    }
    // PDF link anchors still record physical 0-based page indices (page 2 -> 1).
    let bm_b = l.anchors.iter().find(|(n, _)| n.as_ref() == "bmB").unwrap();
    assert_eq!(bm_b.1, 1);
}

#[test]
fn title_pg_applies_per_section_and_shared_page_keeps_first_section_hf() {
    let hf = HfParts {
        headers: vec![
            ("S0", ptext("S0DEF")),
            ("S1", ptext("S1DEF")),
            ("S2", ptext("S2DEF")),
            ("S3", ptext("S3DEF")),
            ("F0", ptext("S0FST")),
            ("F1", ptext("S1FST")),
            ("F2", ptext("S2FST")),
            ("F3", ptext("S3FST")),
            ("E2", ptext("S2EVN")),
        ],
        footers: vec![
            ("DF", hf_f("DF:", "PAGE", "NUMPAGES")),
            ("FF", hf_f("FF:", "PAGE", "NUMPAGES")),
        ],
    };
    let mk_sect = |wtype: &str, h: &str, fh: &str, extra_even: bool| -> String {
        let ev = if extra_even {
            r#"<w:headerReference w:type="even" r:id="rIdHE2"/>"#
        } else {
            ""
        };
        let mut s = format!(r#"<w:headerReference w:type="default" r:id="rIdH{h}"/>"#);
        if !ev.is_empty() {
            s.push_str(ev);
        }
        s.push_str(&format!(
            r#"<w:headerReference w:type="first" r:id="rIdH{fh}"/>"#
        ));
        s.push_str(r#"<w:footerReference w:type="default" r:id="rIdFDF"/><w:footerReference w:type="first" r:id="rIdFFF"/>"#);
        s.push_str("<w:titlePg/>");
        s.push_str(
            r#"<w:pgSz w:w="11906" w:h="16838"/><w:pgMar w:top="1440" w:right="1440" w:bottom="1440" w:left="1440" w:header="720" w:footer="720" w:gutter="0"/>"#,
        );
        if wtype != "nextPage" {
            s.push_str(&format!(r#"<w:type w:val="{wtype}"/>"#));
        }
        format!("<w:sectPr>{s}</w:sectPr>")
    };
    // S0: 1 page (p1 -> S0FST). S1: nextPage titlePg, 2 pages (p2 -> S1FST; p3 -> S1DEF).
    // S2: continuous titlePg starting on p3 (shared with S1) -> p3 keeps S1DEF, p4 (S2's 2nd page) uses even slot.
    // S3: nextPage titlePg starting on p5 -> S3FST.
    let s0_s = mk_sect("nextPage", "S0", "F0", false);
    let s1_s = mk_sect("nextPage", "S1", "F1", false);
    let s2_s = mk_sect("continuous", "S2", "F2", true);
    let s3_s = mk_sect("nextPage", "S3", "F3", false);
    let body = format!(
        "{}{}{}{}{}{}{}{}",
        para("S0P1", None, Some(&s0_s)),
        para("S1P1", None, None),
        BR,
        para("S1P2", None, Some(&s1_s)),
        para("S2P1", None, None),
        BR,
        para("S2P2", None, Some(&s2_s)),
        para("S3P1", None, None),
    );
    let l = run_layout(&body, &s3_s, &hf, true).unwrap();
    assert_eq!(l.pages.len(), 5);
    for (i, exp) in ["S0FST", "S1FST", "S1DEF", "S2EVN", "S3FST"]
        .iter()
        .enumerate()
    {
        let t = page_text(&l.pages[i]);
        assert!(t.contains(exp), "page {} expected {exp}: {t}", i + 1);
    }
}
