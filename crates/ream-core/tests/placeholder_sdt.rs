//! Load-time placeholder content-control (`w:showingPlcHdr`) resolution semantics,
//! matching Word open behavior measured via ContentControl XML and ranges.

use std::io::Write;
use std::sync::atomic::{AtomicUsize, Ordering};

use ream_core::model::{Block, Doc};

static NEXT_ID: AtomicUsize = AtomicUsize::new(0);

const NS: &str = "xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\"";
const DP1: &str = "DefaultPlaceholder_1082065158";
const DP2: &str = "1392C8B8E3DB4D72AFD94BBFFBEDE789";

fn run_t(text: &str) -> String {
    format!("<w:r><w:t xml:space=\"preserve\">{text}</w:t></w:r>")
}

fn sdt(id: u32, dp: &str, showing_xml: &str, content: &str) -> String {
    format!(
        "<w:sdt><w:sdtPr><w:id w:val=\"{id}\"/><w:placeholder><w:docPart w:val=\"{dp}\"/></w:placeholder>{showing_xml}</w:sdtPr><w:sdtContent>{content}</w:sdtContent></w:sdt>"
    )
}

fn sh_on() -> &'static str {
    "<w:showingPlcHdr/>"
}

fn doc_part_xml(name: &str) -> String {
    format!(
        "<w:docPart><w:docPartPr><w:name w:val=\"{name}\"/><w:category><w:name w:val=\"General\"/><w:gallery w:val=\"placeholder\"/></w:category><w:types><w:type w:val=\"bbPlcHdr\"/></w:types><w:behaviors><w:behavior w:val=\"content\"/></w:behaviors><w:guid w:val=\"{{11111111-2222-3333-4444-555555555555}}\"/></w:docPartPr><w:docPartBody><w:p><w:r><w:t>Click here</w:t></w:r></w:p></w:docPartBody></w:docPart>"
    )
}

fn glossary_doc(names: &[&str]) -> String {
    let mut parts = String::new();
    for n in names {
        parts.push_str(&doc_part_xml(n));
    }
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?><w:glossaryDocument {NS}><w:docParts>{parts}</w:docParts></w:glossaryDocument>"
    )
}

fn parse_fixture(body_inner: &str, glossary: Option<&str>) -> Doc {
    let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("ream-plc-sdt-{}-{id}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("create temp dir");
    let path = dir.join("fixture.docx");

    let doc_xml = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?><w:document {NS}><w:body>{body_inner}<w:sectPr><w:pgSz w:w=\"11906\" w:h=\"16838\"/></w:sectPr></w:body></w:document>"
    );
    let rels_xml = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?><Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\"><Relationship Id=\"rId1\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles\" Target=\"styles.xml\"/></Relationships>".to_string();
    let styles_xml = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?><w:styles {NS}><w:docDefaults><w:rPrDefault><w:rPr><w:sz w:val=\"22\"/></w:rPr></w:rPrDefault></w:docDefaults></w:styles>"
    );
    let content_types = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?><Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\"><Default Extension=\"rels\" ContentType=\"application/vnd.openxmlformats-package.relationships+xml\"/><Default Extension=\"xml\" ContentType=\"application/xml\"/><Override PartName=\"/word/document.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml\"/><Override PartName=\"/word/styles.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.wordprocessingml.styles+xml\"/></Types>".to_string();

    let mut parts: Vec<(&str, String)> = vec![
        ("[Content_Types].xml", content_types),
        ("word/_rels/document.xml.rels", rels_xml),
        ("word/styles.xml", styles_xml),
        ("word/document.xml", doc_xml),
    ];
    if let Some(g) = glossary {
        parts.push(("word/glossary/document.xml", g.to_string()));
    }

    let file = std::fs::File::create(&path).expect("create docx");
    let mut zip = zip::ZipWriter::new(file);
    let opts = zip::write::SimpleFileOptions::default();
    for (name, content) in &parts {
        zip.start_file(*name, opts).expect("zip start");
        zip.write_all(content.as_bytes()).expect("zip write");
    }
    zip.finish().expect("zip finish");

    let parsed = ream_core::parse_file(&path).expect("parse fixture");
    let _ = std::fs::remove_dir_all(&dir);
    parsed.doc
}

fn para_text(p: &ream_core::model::Paragraph) -> String {
    p.runs.iter().map(|r| r.text.as_str()).collect()
}

fn para_texts(doc: &Doc) -> Vec<String> {
    doc.blocks
        .iter()
        .filter_map(|b| match b {
            Block::Para(p) => Some(para_text(p)),
            _ => None,
        })
        .collect()
}

#[test]
fn inline_target_before_last_adopts_seed_and_last_keeps() {
    let body = format!(
        "<w:p>{}{}{}{}{}</w:p>",
        sdt(1, DP1, sh_on(), &run_t(&"M".repeat(10))),
        run_t(" "),
        sdt(2, DP1, sh_on(), &run_t(&"O".repeat(4))),
        run_t(" "),
        sdt(3, DP1, sh_on(), &run_t(&"P".repeat(20))),
    );
    let doc = parse_fixture(&body, Some(&glossary_doc(&[DP1])));
    assert_eq!(
        para_texts(&doc),
        vec![format!(
            "{} {} {}",
            "M".repeat(10),
            "M".repeat(10),
            "P".repeat(20)
        )]
    );
}

#[test]
fn two_controls_boundary_overwrites_last_control() {
    // cs[k] == os_last at equality (no prior shifts): threshold is inclusive (`<=`).
    let body = format!(
        "<w:p>{}{}{}</w:p>",
        sdt(11, DP1, sh_on(), &run_t(&"M".repeat(12))),
        run_t(" "),
        sdt(12, DP1, sh_on(), &run_t(&"x".repeat(30))),
    );
    let doc = parse_fixture(&body, Some(&glossary_doc(&[DP1])));
    assert_eq!(
        para_texts(&doc),
        vec![format!("{} {}", "M".repeat(12), "M".repeat(12))]
    );
}

#[test]
fn seed_run_properties_replace_target_properties() {
    let seed_runs = "<w:r><w:rPr><w:b/><w:i/></w:rPr><w:t>BoldIt</w:t></w:r><w:r><w:rPr><w:b/></w:rPr><w:t>OnlyB</w:t></w:r>";
    let target_runs = "<w:r><w:rPr><w:u w:val=\"single\"/></w:rPr><w:t>UUUU</w:t></w:r>";
    let body = format!(
        "<w:p>{}{}{}{}{}</w:p>",
        sdt(21, DP1, sh_on(), seed_runs),
        run_t(" "),
        sdt(22, DP1, sh_on(), target_runs),
        run_t(" "),
        sdt(23, DP2, sh_on(), &run_t("TAIL")),
    );
    let g = glossary_doc(&[DP1, DP2]);
    let doc = parse_fixture(&body, Some(&g));
    let texts = para_texts(&doc);
    assert_eq!(texts, vec!["BoldItOnlyB BoldItOnlyB TAIL".to_string()]);
    let Block::Para(p) = &doc.blocks[0] else {
        panic!("expected paragraph");
    };
    let non_space_runs: Vec<_> = p
        .runs
        .iter()
        .filter(|r| !r.text.trim().is_empty())
        .take(4)
        .collect();
    assert_eq!(non_space_runs.len(), 4);
    assert_eq!(non_space_runs[0].text, "BoldIt");
    assert_eq!(non_space_runs[0].format.bold, Some(true));
    assert_eq!(non_space_runs[0].format.italic, Some(true));
    assert_eq!(non_space_runs[1].text, "OnlyB");
    assert_eq!(non_space_runs[1].format.bold, Some(true));
    assert_ne!(non_space_runs[1].format.italic, Some(true));
    assert_eq!(non_space_runs[2].text, "BoldIt");
    assert_eq!(non_space_runs[2].format.bold, Some(true));
    assert_eq!(non_space_runs[2].format.italic, Some(true));
    assert_eq!(non_space_runs[3].text, "OnlyB");
    assert_eq!(non_space_runs[3].format.bold, Some(true));
    assert_ne!(non_space_runs[3].format.italic, Some(true));
    for r in &non_space_runs {
        assert_ne!(r.format.underline, Some(true));
    }
}

#[test]
fn seed_break_content_replaces_target_text() {
    let seed = format!(
        "<w:r><w:t>HEAD</w:t></w:r><w:r><w:br/></w:r>{}",
        run_t("TAIL")
    );
    let target = format!("{}<w:r><w:br/></w:r>{}", run_t("OOOO"), run_t("OOOO"));
    let body = format!(
        "<w:p>{}{}{}{}</w:p>",
        sdt(31, DP1, sh_on(), &seed),
        run_t(" "),
        sdt(32, DP1, sh_on(), &target),
        sdt(33, DP2, sh_on(), &run_t(&"Z".repeat(20))),
    );
    let g = glossary_doc(&[DP1, DP2]);
    let doc = parse_fixture(&body, Some(&g));
    let texts = para_texts(&doc);
    assert_eq!(texts.len(), 1);
    assert!(
        !texts[0].contains('O'),
        "target OOOO should be replaced: {}",
        texts[0]
    );
    assert!(texts[0].contains("HEAD"), "seed HEAD missing: {}", texts[0]);
    assert!(texts[0].contains("TAIL"), "seed TAIL missing: {}", texts[0]);
}

#[test]
fn showing_plc_hdr_val_zero_and_false_do_not_seed_or_overwrite() {
    // `w:val="0"` on first control: it neither seeds nor overwrites; second seeds its own N*4.
    let sh0 = "<w:showingPlcHdr w:val=\"0\"/>";
    let body = format!(
        "<w:p>{}{}{}{}{}</w:p>",
        sdt(41, DP1, sh0, &run_t(&"M".repeat(12))),
        run_t(" "),
        sdt(42, DP1, sh_on(), &run_t(&"N".repeat(4))),
        run_t(" "),
        sdt(43, DP1, sh_on(), &run_t(&"P".repeat(25))),
    );
    let doc = parse_fixture(&body, Some(&glossary_doc(&[DP1])));
    assert_eq!(
        para_texts(&doc),
        vec![format!(
            "{} {} {}",
            "M".repeat(12),
            "N".repeat(4),
            "N".repeat(4)
        )]
    );

    // `w:val="false"` on target: target keeps own text while later control uses first seed.
    let shf = "<w:showingPlcHdr w:val=\"false\"/>";
    let body2 = format!(
        "<w:p>{}{}{}{}{}{}</w:p>",
        sdt(44, DP1, sh_on(), &run_t(&"M".repeat(12))),
        run_t(" "),
        sdt(45, DP1, shf, &run_t(&"N".repeat(4))),
        run_t(" "),
        sdt(46, DP1, sh_on(), &run_t(&"Q".repeat(20))),
        sdt(47, DP2, sh_on(), &run_t(&"R".repeat(50))),
    );
    let doc2 = parse_fixture(&body2, Some(&glossary_doc(&[DP1])));
    assert_eq!(
        para_texts(&doc2),
        vec![format!(
            "{} {} {}{}",
            "M".repeat(12),
            "N".repeat(4),
            "M".repeat(12),
            "R".repeat(50)
        )]
    );
}

#[test]
fn placeholder_must_be_listed_inside_glossary_doc_parts() {
    let body = format!(
        "<w:p>{}{}{}</w:p>",
        sdt(51, "NotInGlossary", sh_on(), &run_t(&"M".repeat(12))),
        run_t(" "),
        sdt(52, "NotInGlossary", sh_on(), &run_t(&"x".repeat(8))),
    );
    let doc = parse_fixture(&body, Some(&glossary_doc(&[DP1])));
    assert_eq!(
        para_texts(&doc),
        vec![format!("{} {}", "M".repeat(12), "x".repeat(8))]
    );

    // A w:docPart placed directly under w:glossaryDocument (outside w:docParts) is ignored.
    let stray = format!(
        "<?xml version=\"1.0\"?><w:glossaryDocument {NS}><w:docParts>{}</w:docParts>{}</w:glossaryDocument>",
        doc_part_xml("OtherName"),
        doc_part_xml("StrayOutsideParts")
    );
    let body2 = format!(
        "<w:p>{}{}{}</w:p>",
        sdt(53, "StrayOutsideParts", sh_on(), &run_t(&"M".repeat(12))),
        run_t(" "),
        sdt(54, "StrayOutsideParts", sh_on(), &run_t(&"x".repeat(8))),
    );
    let doc2 = parse_fixture(&body2, Some(&stray));
    assert_eq!(
        para_texts(&doc2),
        vec![format!("{} {}", "M".repeat(12), "x".repeat(8))]
    );
}

#[test]
fn missing_glossary_or_missing_showing_keeps_original() {
    let body = format!(
        "<w:p>{}{}{}</w:p>",
        sdt(61, DP1, sh_on(), &run_t(&"M".repeat(12))),
        run_t(" "),
        sdt(62, DP1, sh_on(), &run_t(&"x".repeat(8))),
    );
    let doc_no_g = parse_fixture(&body, None);
    assert_eq!(
        para_texts(&doc_no_g),
        vec![format!("{} {}", "M".repeat(12), "x".repeat(8))]
    );

    let body_no_sh = format!(
        "<w:p>{}{}{}</w:p>",
        sdt(63, DP1, "", &run_t(&"M".repeat(12))),
        run_t(" "),
        sdt(64, DP1, "", &run_t(&"x".repeat(8))),
    );
    let doc_no_sh = parse_fixture(&body_no_sh, Some(&glossary_doc(&[DP1])));
    assert_eq!(
        para_texts(&doc_no_sh),
        vec![format!("{} {}", "M".repeat(12), "x".repeat(8))]
    );
}

#[test]
fn distinct_doc_part_names_seed_independently() {
    let body = format!(
        "<w:p>{}{}{}{}{}{}{}{}{}</w:p>",
        sdt(71, DP1, sh_on(), &run_t(&"Q".repeat(12))),
        run_t(" "),
        sdt(72, DP2, sh_on(), &run_t(&"M".repeat(12))),
        run_t(" "),
        sdt(73, DP1, sh_on(), &run_t(&"x".repeat(30))),
        run_t(" "),
        sdt(74, DP2, sh_on(), &run_t(&"x".repeat(8))),
        run_t(" "),
        sdt(75, "NoSuchDpAnchor", sh_on(), &run_t("ENDANCHOR")),
    );
    // Last control has dp not in glossary: stays own text even with cs <= os_last.
    let doc = parse_fixture(&body, Some(&glossary_doc(&[DP1, DP2])));
    assert_eq!(
        para_texts(&doc),
        vec![format!(
            "{} {} {} {} ENDANCHOR",
            "Q".repeat(12),
            "M".repeat(12),
            "Q".repeat(12),
            "M".repeat(12)
        )]
    );
}

#[test]
fn block_controls_replace_block_content() {
    let s0 = format!(
        "<w:sdt><w:sdtPr><w:id w:val=\"81\"/><w:placeholder><w:docPart w:val=\"{DP1}\"/></w:placeholder><w:showingPlcHdr/></w:sdtPr><w:sdtContent><w:p><w:r><w:t>BlockSeedText</w:t></w:r></w:p></w:sdtContent></w:sdt>"
    );
    let s1 = format!(
        "<w:sdt><w:sdtPr><w:id w:val=\"82\"/><w:placeholder><w:docPart w:val=\"{DP1}\"/></w:placeholder><w:showingPlcHdr/></w:sdtPr><w:sdtContent><w:p><w:r><w:t>Short</w:t></w:r></w:p></w:sdtContent></w:sdt>"
    );
    let s2 = format!(
        "<w:sdt><w:sdtPr><w:id w:val=\"83\"/><w:placeholder><w:docPart w:val=\"{DP1}\"/></w:placeholder><w:showingPlcHdr/></w:sdtPr><w:sdtContent><w:p><w:r><w:t>TrailingBlockControlWithLongerOwnText</w:t></w:r></w:p></w:sdtContent></w:sdt>"
    );
    let body = format!(
        "{s0}<w:p><w:r><w:t>sep</w:t></w:r></w:p>{s1}<w:p><w:r><w:t>sep2</w:t></w:r></w:p>{s2}"
    );
    let doc = parse_fixture(&body, Some(&glossary_doc(&[DP1])));
    let texts = para_texts(&doc);
    assert_eq!(
        texts,
        vec![
            "BlockSeedText".to_string(),
            "sep".to_string(),
            "BlockSeedText".to_string(),
            "sep2".to_string(),
            "TrailingBlockControlWithLongerOwnText".to_string(),
        ]
    );
}

#[test]
fn container_control_is_skipped_inner_leaf_seeds() {
    // e_nest_0 layout verified in Word: outer(A*5, inner(I*3), B*5) keeps A*5 I*3 B*5;
    // inner keeps I*3 (it seeds the dp cache); s_after (Z*4) and s_after2 (Y*10) become I*3.
    let inner = sdt(92, DP1, sh_on(), &run_t("III"));
    let outer = sdt(
        91,
        DP1,
        sh_on(),
        &format!("{}{}{}", run_t("AAAAA"), inner, run_t("BBBBB")),
    );
    let body = format!(
        "<w:p>{}{}{}{}{}</w:p>",
        outer,
        run_t(" "),
        sdt(93, DP1, sh_on(), &run_t("ZZZZ")),
        run_t(" "),
        sdt(94, DP1, sh_on(), &run_t("YYYYYYYYYY")),
    );
    let doc = parse_fixture(&body, Some(&glossary_doc(&[DP1])));
    assert_eq!(para_texts(&doc), vec!["AAAAAIIIBBBBB III III".to_string()]);
}

#[test]
fn table_cell_controls_follow_story_rule() {
    // e_tbl_0 layout verified in Word: B15 seed, table C4 -> B15, D6 keeps D6, E5 after table keeps E5.
    let sb = sdt(101, DP1, sh_on(), &run_t(&"B".repeat(15)));
    let sc1 = sdt(102, DP1, sh_on(), &run_t(&"C".repeat(4)));
    let sd1 = sdt(103, DP1, sh_on(), &run_t(&"D".repeat(6)));
    let se5 = sdt(104, DP1, sh_on(), &run_t(&"E".repeat(5)));
    let tbl = format!(
        "<w:tbl><w:tblPr><w:tblW w:w=\"5000\" w:type=\"dxa\"/></w:tblPr><w:tblGrid><w:gridCol w:w=\"2500\"/><w:gridCol w:w=\"2500\"/></w:tblGrid><w:tr><w:tc><w:tcPr><w:tcW w:w=\"2500\" w:type=\"dxa\"/></w:tcPr><w:p>{sc1}</w:p></w:tc><w:tc><w:tcPr><w:tcW w:w=\"2500\" w:type=\"dxa\"/></w:tcPr><w:p>{sd1}</w:p></w:tc></w:tr></w:tbl>"
    );
    let body = format!("<w:p>{sb}</w:p>{tbl}<w:p>{se5}</w:p>");
    let doc = parse_fixture(&body, Some(&glossary_doc(&[DP1])));
    assert_eq!(doc.blocks.len(), 3);
    let Block::Para(p0) = &doc.blocks[0] else {
        panic!("expected paragraph 0");
    };
    assert_eq!(para_text(p0), "B".repeat(15));
    let Block::Table(t) = &doc.blocks[1] else {
        panic!("expected table");
    };
    assert_eq!(para_text(&t.row_items[0].cells[0].paras[0]), "B".repeat(15));
    assert_eq!(para_text(&t.row_items[0].cells[1].paras[0]), "D".repeat(6));
    let Block::Para(p2) = &doc.blocks[2] else {
        panic!("expected paragraph 2");
    };
    assert_eq!(para_text(p2), "E".repeat(5));
}

#[test]
fn document_without_sdt_keeps_text_and_unicode_intact() {
    let body = "<w:p><w:r><w:t>Hello 中文 &amp; 🦀 world</w:t></w:r></w:p><w:p><w:r><w:t>Second</w:t></w:r></w:p>";
    let doc = parse_fixture(body, Some(&glossary_doc(&[DP1])));
    assert_eq!(
        para_texts(&doc),
        vec!["Hello 中文 & 🦀 world".to_string(), "Second".to_string()]
    );
}
