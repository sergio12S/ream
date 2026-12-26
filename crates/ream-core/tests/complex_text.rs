//! Strict-mode diagnostics from self-authored Word-oracle samples. Test the
//! preflight, not pixel fidelity: the actual renderer is intentionally unchanged.
mod common;

use std::io::Write;

#[test]
fn complex_script_oracles_retain_pdf_and_report_partial() {
    let Some(font) = common::font_path() else {
        return;
    };
    let temp = std::env::temp_dir().join(format!("ream-complex-text-{}", std::process::id()));
    std::fs::create_dir_all(&temp).unwrap();
    let cases = [
        (
            "arabic-implicit",
            r###"<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body><w:p><w:pPr><w:spacing w:after="240" w:line="240" w:lineRule="auto"/></w:pPr><w:r><w:rPr><w:rFonts w:ascii="Arial" w:hAnsi="Arial" w:eastAsia="Arial" w:cs="Arial"/><w:sz w:val="36"/><w:szCs w:val="36"/><w:lang w:val="ar-SA" w:bidi="ar-SA"/></w:rPr><w:t xml:space="preserve">Start: العربية 123 (ABC) نهاية.</w:t></w:r></w:p><w:p><w:pPr><w:spacing w:after="240" w:line="240" w:lineRule="auto"/></w:pPr><w:r><w:rPr><w:rFonts w:ascii="Arial" w:hAnsi="Arial" w:eastAsia="Arial" w:cs="Arial"/><w:sz w:val="36"/><w:szCs w:val="36"/><w:lang w:val="ar-SA" w:bidi="ar-SA"/></w:rPr><w:t xml:space="preserve">السلام عليكم ورحمة الله وبركاته.</w:t></w:r></w:p><w:sectPr><w:pgSz w:w="12240" w:h="15840"/><w:pgMar w:top="1440" w:right="1440" w:bottom="1440" w:left="1440" w:header="720" w:footer="720" w:gutter="0"/></w:sectPr></w:body></w:document>"###,
            true,
        ),
        (
            "arabic-explicit",
            r###"<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body><w:p><w:pPr><w:bidi/><w:spacing w:after="240" w:line="240" w:lineRule="auto"/></w:pPr><w:r><w:rPr><w:rFonts w:ascii="Arial" w:hAnsi="Arial" w:eastAsia="Arial" w:cs="Arial"/><w:sz w:val="36"/><w:szCs w:val="36"/><w:lang w:val="ar-SA" w:bidi="ar-SA"/><w:rtl/></w:rPr><w:t xml:space="preserve">العربية 123 (ABC) نهاية.</w:t></w:r></w:p><w:p><w:pPr><w:bidi/><w:spacing w:after="240" w:line="240" w:lineRule="auto"/></w:pPr><w:r><w:rPr><w:rFonts w:ascii="Arial" w:hAnsi="Arial" w:eastAsia="Arial" w:cs="Arial"/><w:sz w:val="36"/><w:szCs w:val="36"/><w:lang w:val="ar-SA" w:bidi="ar-SA"/><w:rtl/></w:rPr><w:t xml:space="preserve">السلام عليكم ورحمة الله وبركاته.</w:t></w:r></w:p><w:sectPr><w:pgSz w:w="12240" w:h="15840"/><w:pgMar w:top="1440" w:right="1440" w:bottom="1440" w:left="1440" w:header="720" w:footer="720" w:gutter="0"/></w:sectPr></w:body></w:document>"###,
            true,
        ),
        (
            "hebrew-implicit",
            r###"<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body><w:p><w:pPr><w:spacing w:after="240" w:line="240" w:lineRule="auto"/></w:pPr><w:r><w:rPr><w:rFonts w:ascii="Arial" w:hAnsi="Arial" w:eastAsia="Arial" w:cs="Arial"/><w:sz w:val="36"/><w:szCs w:val="36"/><w:lang w:val="he-IL" w:bidi="he-IL"/></w:rPr><w:t xml:space="preserve">Start: שלום עולם 123 (ABC) סוף.</w:t></w:r></w:p><w:p><w:pPr><w:spacing w:after="240" w:line="240" w:lineRule="auto"/></w:pPr><w:r><w:rPr><w:rFonts w:ascii="Arial" w:hAnsi="Arial" w:eastAsia="Arial" w:cs="Arial"/><w:sz w:val="36"/><w:szCs w:val="36"/><w:lang w:val="he-IL" w:bidi="he-IL"/></w:rPr><w:t xml:space="preserve">אני לומד עברית עכשיו.</w:t></w:r></w:p><w:sectPr><w:pgSz w:w="12240" w:h="15840"/><w:pgMar w:top="1440" w:right="1440" w:bottom="1440" w:left="1440" w:header="720" w:footer="720" w:gutter="0"/></w:sectPr></w:body></w:document>"###,
            true,
        ),
        (
            "hebrew-explicit",
            r###"<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body><w:p><w:pPr><w:bidi/><w:spacing w:after="240" w:line="240" w:lineRule="auto"/></w:pPr><w:r><w:rPr><w:rFonts w:ascii="Arial" w:hAnsi="Arial" w:eastAsia="Arial" w:cs="Arial"/><w:sz w:val="36"/><w:szCs w:val="36"/><w:lang w:val="he-IL" w:bidi="he-IL"/><w:rtl/></w:rPr><w:t xml:space="preserve">שלום עולם 123 (ABC) סוף.</w:t></w:r></w:p><w:p><w:pPr><w:bidi/><w:spacing w:after="240" w:line="240" w:lineRule="auto"/></w:pPr><w:r><w:rPr><w:rFonts w:ascii="Arial" w:hAnsi="Arial" w:eastAsia="Arial" w:cs="Arial"/><w:sz w:val="36"/><w:szCs w:val="36"/><w:lang w:val="he-IL" w:bidi="he-IL"/><w:rtl/></w:rPr><w:t xml:space="preserve">אני לומד עברית עכשיו.</w:t></w:r></w:p><w:sectPr><w:pgSz w:w="12240" w:h="15840"/><w:pgMar w:top="1440" w:right="1440" w:bottom="1440" w:left="1440" w:header="720" w:footer="720" w:gutter="0"/></w:sectPr></w:body></w:document>"###,
            true,
        ),
        (
            "devanagari",
            r###"<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body><w:p><w:pPr><w:spacing w:after="240" w:line="240" w:lineRule="auto"/></w:pPr><w:r><w:rPr><w:rFonts w:ascii="Nirmala UI" w:hAnsi="Nirmala UI" w:eastAsia="Nirmala UI" w:cs="Nirmala UI"/><w:sz w:val="36"/><w:szCs w:val="36"/><w:lang w:val="hi-IN" w:bidi="hi-IN"/></w:rPr><w:t xml:space="preserve">कर्म क्षेत्र प्रार्थना शक्ति क्षत्रिय त्रिशूल ज्ञानी</w:t></w:r></w:p><w:p><w:pPr><w:spacing w:after="240" w:line="240" w:lineRule="auto"/></w:pPr><w:r><w:rPr><w:rFonts w:ascii="Nirmala UI" w:hAnsi="Nirmala UI" w:eastAsia="Nirmala UI" w:cs="Nirmala UI"/><w:sz w:val="36"/><w:szCs w:val="36"/><w:lang w:val="hi-IN" w:bidi="hi-IN"/></w:rPr><w:t xml:space="preserve">कि की कु क्र कृ स्त्री श्रम हिन्दी 123</w:t></w:r></w:p><w:sectPr><w:pgSz w:w="12240" w:h="15840"/><w:pgMar w:top="1440" w:right="1440" w:bottom="1440" w:left="1440" w:header="720" w:footer="720" w:gutter="0"/></w:sectPr></w:body></w:document>"###,
            true,
        ),
        (
            "thai",
            r###"<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body><w:p><w:pPr><w:ind w:right="2880"/><w:spacing w:after="240" w:line="240" w:lineRule="auto"/></w:pPr><w:r><w:rPr><w:rFonts w:ascii="Leelawadee UI" w:hAnsi="Leelawadee UI" w:eastAsia="Leelawadee UI" w:cs="Leelawadee UI"/><w:sz w:val="36"/><w:szCs w:val="36"/><w:lang w:val="th-TH" w:bidi="th-TH"/></w:rPr><w:t xml:space="preserve">ภาษาไทยเขียนติดกันโดยไม่มีช่องว่างระหว่างคำและต้องตัดคำอย่างถูกต้อง</w:t></w:r></w:p><w:p><w:pPr><w:ind w:right="2880"/><w:spacing w:after="240" w:line="240" w:lineRule="auto"/></w:pPr><w:r><w:rPr><w:rFonts w:ascii="Leelawadee UI" w:hAnsi="Leelawadee UI" w:eastAsia="Leelawadee UI" w:cs="Leelawadee UI"/><w:sz w:val="36"/><w:szCs w:val="36"/><w:lang w:val="th-TH" w:bidi="th-TH"/></w:rPr><w:t xml:space="preserve">ข้อความภาษาไทยทดสอบการแบ่งบรรทัดและตำแหน่งเครื่องหมายกำกับเสียง</w:t></w:r></w:p><w:sectPr><w:pgSz w:w="12240" w:h="15840"/><w:pgMar w:top="1440" w:right="1440" w:bottom="1440" w:left="1440" w:header="720" w:footer="720" w:gutter="0"/></w:sectPr></w:body></w:document>"###,
            true,
        ),
        (
            "latin-control",
            r###"<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body><w:p><w:pPr><w:spacing w:after="240" w:line="240" w:lineRule="auto"/></w:pPr><w:r><w:rPr><w:rFonts w:ascii="Arial" w:hAnsi="Arial" w:eastAsia="Arial" w:cs="Arial"/><w:sz w:val="36"/><w:szCs w:val="36"/><w:lang w:val="ar-SA" w:bidi="ar-SA"/></w:rPr><w:t xml:space="preserve">Plain English 123.</w:t></w:r></w:p><w:p><w:pPr><w:spacing w:after="240" w:line="240" w:lineRule="auto"/></w:pPr><w:r><w:rPr><w:rFonts w:ascii="Arial" w:hAnsi="Arial" w:eastAsia="Arial" w:cs="Arial"/><w:sz w:val="36"/><w:szCs w:val="36"/><w:lang w:val="ar-SA" w:bidi="ar-SA"/></w:rPr><w:t xml:space="preserve">Plain English 123.</w:t></w:r></w:p><w:sectPr><w:pgSz w:w="12240" w:h="15840"/><w:pgMar w:top="1440" w:right="1440" w:bottom="1440" w:left="1440" w:header="720" w:footer="720" w:gutter="0"/></w:sectPr></w:body></w:document>"###,
            false,
        ),
        (
            "missing-glyph-control",
            r###"<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body><w:p><w:pPr><w:spacing w:after="240" w:line="240" w:lineRule="auto"/></w:pPr><w:r><w:rPr><w:rFonts w:ascii="Arial" w:hAnsi="Arial" w:eastAsia="Arial" w:cs="Arial"/><w:sz w:val="36"/><w:szCs w:val="36"/><w:lang w:val="ar-SA" w:bidi="ar-SA"/></w:rPr><w:t xml:space="preserve">Plain English ͸.</w:t></w:r></w:p><w:p><w:pPr><w:spacing w:after="240" w:line="240" w:lineRule="auto"/></w:pPr><w:r><w:rPr><w:rFonts w:ascii="Arial" w:hAnsi="Arial" w:eastAsia="Arial" w:cs="Arial"/><w:sz w:val="36"/><w:szCs w:val="36"/><w:lang w:val="ar-SA" w:bidi="ar-SA"/></w:rPr><w:t xml:space="preserve">Plain English ͸.</w:t></w:r></w:p><w:sectPr><w:pgSz w:w="12240" w:h="15840"/><w:pgMar w:top="1440" w:right="1440" w:bottom="1440" w:left="1440" w:header="720" w:footer="720" w:gutter="0"/></w:sectPr></w:body></w:document>"###,
            false,
        ),
        (
            "cjk-control",
            r###"<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body><w:p><w:pPr><w:spacing w:after="240" w:line="240" w:lineRule="auto"/></w:pPr><w:r><w:rPr><w:rFonts w:ascii="Arial" w:hAnsi="Arial" w:eastAsia="Arial" w:cs="Arial"/><w:sz w:val="36"/><w:szCs w:val="36"/><w:lang w:val="ar-SA" w:bidi="ar-SA"/></w:rPr><w:t xml:space="preserve">汉字、日本語、한글 123</w:t></w:r></w:p><w:p><w:pPr><w:spacing w:after="240" w:line="240" w:lineRule="auto"/></w:pPr><w:r><w:rPr><w:rFonts w:ascii="Arial" w:hAnsi="Arial" w:eastAsia="Arial" w:cs="Arial"/><w:sz w:val="36"/><w:szCs w:val="36"/><w:lang w:val="ar-SA" w:bidi="ar-SA"/></w:rPr><w:t xml:space="preserve">汉字、日本語、한글 123</w:t></w:r></w:p><w:sectPr><w:pgSz w:w="12240" w:h="15840"/><w:pgMar w:top="1440" w:right="1440" w:bottom="1440" w:left="1440" w:header="720" w:footer="720" w:gutter="0"/></w:sectPr></w:body></w:document>"###,
            false,
        ),
    ];
    for (name, xml, expected) in cases {
        let input = temp.join(format!("{name}.docx"));
        let output = temp.join(format!("{name}.pdf"));
        let mut z = zip::ZipWriter::new(std::fs::File::create(&input).unwrap());
        for (part, content) in [
            (
                "[Content_Types].xml",
                r###"<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/></Types>"###,
            ),
            (
                "_rels/.rels",
                r###"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="word/document.xml"/></Relationships>"###,
            ),
            ("word/document.xml", xml),
        ] {
            z.start_file(part, zip::write::SimpleFileOptions::default())
                .unwrap();
            z.write_all(content.as_bytes()).unwrap();
        }
        z.finish().unwrap();
        let result = ream_core::convert(&input, &output, &font, 10.5, false);
        let bytes = std::fs::read(&output);
        std::fs::remove_file(&input).unwrap();
        let _ = std::fs::remove_file(&output);
        let st = result.unwrap_or_else(|e| panic!("{name}: {e}"));
        let bytes = bytes.unwrap();
        assert_eq!(st.unsupported_complex_text, expected, "{name}");
        assert!(bytes.starts_with(b"%PDF-1.7"), "{name}");
        assert!(bytes.ends_with(b"%%EOF\n"), "{name}");
        if expected {
            assert!(st.has_known_omissions(), "{name}");
        }
        if name == "missing-glyph-control" {
            assert!(st.uncovered_codepoints > 0);
            assert!(st.has_known_omissions());
        }
    }
    let _ = std::fs::remove_dir(&temp);
}
