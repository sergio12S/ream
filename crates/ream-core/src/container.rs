use std::fmt;
use std::io::{self, Read};
use std::path::Path;

const MAX_XML_ENTRY_BYTES: u64 = 64 * 1024 * 1024;
const MAX_BINARY_ENTRY_BYTES: u64 = 128 * 1024 * 1024;
const MAX_TOTAL_READ_BYTES: u64 = 1024 * 1024 * 1024;

#[derive(Debug)]
pub enum Error {
    Io(io::Error),
    Zip(zip::result::ZipError),
    Missing(String),
    Xml(String),
    Limit(String),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Io(e) => write!(f, "io: {}", e),
            Error::Zip(e) => write!(f, "zip: {}", e),
            Error::Missing(n) => write!(f, "missing part: {}", n),
            Error::Xml(e) => write!(f, "xml: {}", e),
            Error::Limit(n) => write!(f, "uncompressed size limit exceeded: {}", n),
        }
    }
}

impl From<io::Error> for Error {
    fn from(e: io::Error) -> Self {
        Error::Io(e)
    }
}

impl From<zip::result::ZipError> for Error {
    fn from(e: zip::result::ZipError) -> Self {
        Error::Zip(e)
    }
}

// XML package parts may be UTF-8 or UTF-16. The latter is signaled by a BOM
// or the XML opening byte pattern. Decode before quick-xml reads the text.
fn decode_xml_text(bytes: Vec<u8>) -> Result<String, Error> {
    let encoding = match bytes.as_slice() {
        [0xff, 0xfe, ..] => Some((true, 2)),
        [0xfe, 0xff, ..] => Some((false, 2)),
        [b'<', 0, ..] => Some((true, 0)),
        [0, b'<', ..] => Some((false, 0)),
        _ => None,
    };
    let invalid = |message: String| Error::Io(io::Error::new(io::ErrorKind::InvalidData, message));
    if let Some((little, offset)) = encoding {
        let (pairs, remainder) = bytes[offset..].as_chunks::<2>();
        if !remainder.is_empty() {
            return Err(invalid("odd-length UTF-16 XML".to_string()));
        }
        let units: Vec<u16> = pairs
            .iter()
            .map(|pair| {
                if little {
                    u16::from_le_bytes(*pair)
                } else {
                    u16::from_be_bytes(*pair)
                }
            })
            .collect();
        String::from_utf16(&units).map_err(|e| invalid(e.to_string()))
    } else {
        String::from_utf8(bytes).map_err(|e| invalid(e.to_string()))
    }
}

pub struct Container {
    archive: zip::ZipArchive<io::BufReader<std::fs::File>>,
    total_read: u64,
}

impl Container {
    pub fn open(path: &Path) -> Result<Self, Error> {
        let f = io::BufReader::new(std::fs::File::open(path)?);
        let archive = zip::ZipArchive::new(f)?;
        Ok(Container {
            archive,
            total_read: 0,
        })
    }

    pub fn names(&mut self) -> Result<Vec<String>, Error> {
        let mut out = Vec::new();
        for i in 0..self.archive.len() {
            let name = self.archive.by_index(i)?.name().to_string();
            out.push(name);
        }
        Ok(out)
    }

    pub fn read(&mut self, name: &str) -> Option<Result<String, Error>> {
        match self.read_limited_bytes(name, MAX_XML_ENTRY_BYTES) {
            None => None,
            Some(Err(e)) => Some(Err(e)),
            Some(Ok(bytes)) => Some(decode_xml_text(bytes)),
        }
    }

    /// Best-effort convenience method retained for existing callers.
    /// Use read_bytes_checked to distinguish absent parts from read failures.
    pub fn read_bytes(&mut self, name: &str) -> Option<Vec<u8>> {
        self.read_bytes_checked(name).ok().flatten()
    }

    pub fn read_bytes_checked(&mut self, name: &str) -> Result<Option<Vec<u8>>, Error> {
        self.read_limited_bytes(name, MAX_BINARY_ENTRY_BYTES)
            .transpose()
    }

    fn read_limited_bytes(&mut self, name: &str, max_bytes: u64) -> Option<Result<Vec<u8>, Error>> {
        let mut entry = match self.archive.by_name(name) {
            Ok(e) => e,
            Err(zip::result::ZipError::FileNotFound) => return None,
            Err(e) => return Some(Err(Error::Zip(e))),
        };
        let remaining_budget = MAX_TOTAL_READ_BYTES.saturating_sub(self.total_read);
        if entry.size() > max_bytes || remaining_budget == 0 {
            return Some(Err(Error::Limit(name.to_string())));
        }
        let limit = max_bytes.min(remaining_budget);
        let initial = usize::try_from(entry.size().min(limit)).unwrap_or(0);
        let mut buf = Vec::with_capacity(initial.min(8 * 1024 * 1024));
        let res = (&mut entry)
            .take(limit.saturating_add(1))
            .read_to_end(&mut buf);
        self.total_read = self.total_read.saturating_add(buf.len() as u64);
        match res {
            Ok(_) if buf.len() as u64 > limit => Some(Err(Error::Limit(name.to_string()))),
            Ok(_) => Some(Ok(buf)),
            Err(e) => Some(Err(Error::Io(e))),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use std::sync::atomic::{AtomicUsize, Ordering};

    fn temp_zip(entries: &[(&str, &[u8])]) -> std::path::PathBuf {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "ream-container-limit-{}-{}.docx",
            std::process::id(),
            n
        ));
        let f = std::fs::File::create(&path).unwrap();
        let mut w = zip::ZipWriter::new(f);
        let opts = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Deflated);
        for (name, data) in entries {
            w.start_file(*name, opts).unwrap();
            w.write_all(data).unwrap();
        }
        w.finish().unwrap();
        path
    }

    #[test]
    fn oversized_declared_or_streamed_xml_stops_and_archive_remains_usable() {
        let big = vec![b'a'; 8192];
        let path = temp_zip(&[("big.xml", &big), ("small.xml", b"<r/>")]);
        {
            let mut c = Container::open(&path).unwrap();
            assert!(matches!(
                c.read_limited_bytes("big.xml", 1024),
                Some(Err(Error::Limit(_)))
            ));
            assert!(matches!(
                c.read_limited_bytes("big.xml", 16 * 1024),
                Some(Ok(_))
            ));
            c.total_read = MAX_TOTAL_READ_BYTES - 2;
            assert!(matches!(
                c.read_limited_bytes("small.xml", 1024),
                Some(Err(Error::Limit(_)))
            ));
        }
        std::fs::remove_file(path).unwrap();

        // A forged small uncompressed-size header cannot make read_to_end exceed the stream cap.
        let bomb = vec![0u8; 2 * 1024 * 1024];
        let path = temp_zip(&[("bomb.xml", &bomb)]);
        let mut raw = std::fs::read(&path).unwrap();
        let mut forged = 0usize;
        for i in 0..raw.len().saturating_sub(30) {
            if raw[i..i + 4] == [0x50, 0x4b, 0x01, 0x02] {
                raw[i + 24..i + 28].copy_from_slice(&64u32.to_le_bytes());
                forged += 1;
            } else if raw[i..i + 4] == [0x50, 0x4b, 0x03, 0x04] {
                raw[i + 22..i + 26].copy_from_slice(&64u32.to_le_bytes());
            }
        }
        assert!(forged > 0);
        std::fs::write(&path, raw).unwrap();
        {
            let mut c = Container::open(&path).unwrap();
            {
                let entry = c.archive.by_name("bomb.xml").unwrap();
                assert_eq!(entry.size(), 64);
            }
            assert!(matches!(
                c.read_limited_bytes("bomb.xml", 1024),
                Some(Err(Error::Limit(_)))
            ));
        }
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn unsupported_body_objects_are_reported_without_counting_nested_previews_twice() {
        let xml = br#"<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main" xmlns:m="http://schemas.openxmlformats.org/officeDocument/2006/math"><w:body><w:p><w:r><w:object><w:pict/></w:object><w:pict/></w:r><m:oMathPara><m:oMath/></m:oMathPara></w:p><w:altChunk/></w:body></w:document>"#;
        let path = temp_zip(&[("word/document.xml", xml)]);
        let result = crate::parse_file(&path);
        std::fs::remove_file(path).unwrap();
        assert_eq!(result.unwrap().unsupported_objects, 4);
    }

    const WORD_NS: &str = "http://schemas.openxmlformats.org/wordprocessingml/2006/main";
    const MATH: &str = r#"<m:oMath xmlns:m="http://schemas.openxmlformats.org/officeDocument/2006/math"><m:r><m:t>x</m:t></m:r></m:oMath>"#;

    fn placeholder_control(id: usize, part: &str, content: &str) -> String {
        format!(
            r#"<w:sdt><w:sdtPr><w:id w:val="{id}"/><w:placeholder><w:docPart w:val="{part}"/></w:placeholder><w:showingPlcHdr/></w:sdtPr><w:sdtContent>{content}</w:sdtContent></w:sdt>"#
        )
    }

    fn placeholder_package(seed: &str, target: &str) -> crate::Parsed {
        let seed = placeholder_control(1, "Test", seed);
        let target = placeholder_control(2, "Test", target);
        let tail = placeholder_control(3, "Other", "<w:r><w:t>tail</w:t></w:r>");
        let doc = format!(
            r#"<w:document xmlns:w="{WORD_NS}"><w:body><w:p>{seed}{target}{tail}</w:p></w:body></w:document>"#
        );
        let glossary = format!(
            r#"<w:glossaryDocument xmlns:w="{WORD_NS}"><w:docParts><w:docPart><w:docPartPr><w:name w:val="Test"/></w:docPartPr><w:docPartBody><w:p/></w:docPartBody></w:docPart></w:docParts></w:glossaryDocument>"#
        );
        let path = temp_zip(&[
            ("word/document.xml", doc.as_bytes()),
            ("word/glossary/document.xml", glossary.as_bytes()),
        ]);
        let parsed = crate::parse_file(&path);
        std::fs::remove_file(path).unwrap();
        parsed.unwrap()
    }

    #[test]
    fn final_object_counts_cannot_be_cancelled_by_cloned_native_math() {
        // The first control seeds the second. Its opaque object contains a preview
        // pict, which is one object, and a separate native equation. The original
        // tree has one each; the rendered tree contains two each.
        let seed = format!(r#"<w:r><w:t>seed</w:t><w:object><w:pict/></w:object></w:r>{MATH}"#);
        let parsed = placeholder_package(&seed, "<w:r><w:t>target</w:t></w:r>");
        assert_eq!(parsed.doc.native_math, 2);
        assert_eq!(
            parsed.unsupported_objects, 2,
            "native math must not cancel opaque objects copied into the final document"
        );
        assert_eq!(
            parsed
                .doc
                .paragraphs()
                .next()
                .unwrap()
                .text()
                .matches("seed")
                .count(),
            2
        );
    }

    #[test]
    fn final_object_counts_do_not_report_placeholders_that_were_removed() {
        let parsed = placeholder_package(
            "<w:r><w:t>seed</w:t></w:r>",
            "<w:r><w:t>target</w:t><w:object/></w:r>",
        );
        assert_eq!(parsed.doc.native_math, 0);
        assert_eq!(parsed.unsupported_objects, 0);
        assert_eq!(
            parsed
                .doc
                .paragraphs()
                .next()
                .unwrap()
                .text()
                .matches("seed")
                .count(),
            2
        );
    }

    fn chart_alternate_package(fallback: &str, body_tail: &str, chart: bool) -> crate::Parsed {
        let doc = format!(
            r#"<w:document xmlns:w="{WORD_NS}" xmlns:mc="http://schemas.openxmlformats.org/markup-compatibility/2006" xmlns:cx="http://schemas.microsoft.com/office/drawing/2014/chartex" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:wp="http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing" xmlns:c="http://schemas.openxmlformats.org/drawingml/2006/chart" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><w:body><w:p><w:r><mc:AlternateContent><mc:Choice Requires="cx"><w:drawing><wp:inline><wp:extent cx="5080000" cy="3810000"/><a:graphic><a:graphicData uri="http://schemas.microsoft.com/office/drawing/2014/chartex"><c:chart r:id="chart"/></a:graphicData></a:graphic></wp:inline></w:drawing></mc:Choice><mc:Fallback>{fallback}</mc:Fallback></mc:AlternateContent></w:r>{body_tail}</w:p></w:body></w:document>"#
        );
        let rels = br#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="chart" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/chart" Target="charts/chart1.xml"/></Relationships>"#;
        let cache = br#"<cx:chartSpace xmlns:cx="http://schemas.microsoft.com/office/drawing/2014/chartex"><cx:chartData><cx:data id="0"><cx:strDim type="cat"><cx:lvl ptCount="2"><cx:pt idx="0">A</cx:pt><cx:pt idx="1">B</cx:pt></cx:lvl><cx:lvl ptCount="2"><cx:pt idx="0">Root</cx:pt><cx:pt idx="1">Root</cx:pt></cx:lvl></cx:strDim><cx:numDim type="size"><cx:lvl ptCount="2"><cx:pt idx="0">3</cx:pt><cx:pt idx="1">5</cx:pt></cx:lvl></cx:numDim></cx:data></cx:chartData><cx:chart><cx:plotArea><cx:plotAreaRegion><cx:series layoutId="sunburst"><cx:dataLabels pos="ctr"><cx:visibility categoryName="1"/></cx:dataLabels><cx:dataId val="0"/></cx:series></cx:plotAreaRegion></cx:plotArea></cx:chart></cx:chartSpace>"#;
        let mut entries: Vec<(&str, &[u8])> = vec![("word/document.xml", doc.as_bytes())];
        if chart {
            entries.push(("word/_rels/document.xml.rels", rels));
            entries.push(("word/charts/chart1.xml", cache));
        }
        let path = temp_zip(&entries);
        let parsed = crate::parse_file(&path);
        std::fs::remove_file(path).unwrap();
        parsed.unwrap()
    }

    #[test]
    fn final_object_counts_ignore_discarded_chart_preview() {
        // Native ChartEx branch is usable. Its fallback pict is discarded and
        // cannot incorrectly make the otherwise complete parsed document partial.
        let parsed = chart_alternate_package("<w:pict/>", "", true);
        assert_eq!(parsed.doc.native_math, 0);
        assert_eq!(parsed.unsupported_objects, 0);
        assert_eq!(parsed.media.len(), 1);
    }

    #[test]
    fn final_object_counts_keep_failed_chart_and_other_opaque_objects() {
        // Missing primary chart: retained fallback text is usable, but its chart
        // representation is incomplete. One unrelated opaque object also remains.
        let body_tail = format!("<w:r><w:object/></w:r>{MATH}");
        let parsed = chart_alternate_package("<w:t>preview</w:t>", &body_tail, false);
        assert_eq!(parsed.doc.native_math, 1);
        assert_eq!(parsed.unsupported_objects, 2);
        assert!(parsed
            .doc
            .paragraphs()
            .next()
            .unwrap()
            .text()
            .contains("preview"));

        // If the retained fallback itself is unsupported, diagnose both the
        // removed chart primary and the unsupported retained representation.
        let parsed = chart_alternate_package("<w:pict/>", MATH, false);
        assert_eq!(parsed.doc.native_math, 1);
        assert_eq!(parsed.unsupported_objects, 2);
    }

    #[test]
    fn final_object_counts_keep_partial_native_shapes_separate_from_math() {
        let doc = format!(
            r#"<w:document xmlns:w="{WORD_NS}" xmlns:wp="http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:wps="http://schemas.microsoft.com/office/word/2010/wordprocessingShape"><w:body><w:p><w:r><w:drawing><wp:anchor simplePos="0"><wp:positionH relativeFrom="page"><wp:posOffset>0</wp:posOffset></wp:positionH><wp:positionV relativeFrom="page"><wp:posOffset>0</wp:posOffset></wp:positionV><wp:extent cx="1270000" cy="635000"/><wp:wrapNone/><a:graphic><a:graphicData uri="http://schemas.microsoft.com/office/word/2010/wordprocessingShape"><wps:wsp><wps:spPr><a:prstGeom prst="straightConnector1"/><a:ln w="38100"><a:solidFill><a:srgbClr val="804020"/></a:solidFill><a:headEnd type="unrecognized"/></a:ln></wps:spPr></wps:wsp></a:graphicData></a:graphic></wp:anchor></w:drawing></w:r><w:r><w:object/></w:r>{MATH}</w:p></w:body></w:document>"#
        );
        let path = temp_zip(&[("word/document.xml", doc.as_bytes())]);
        let parsed = crate::parse_file(&path).unwrap();
        std::fs::remove_file(path).unwrap();
        assert_eq!(parsed.doc.shapes.len(), 1);
        assert_eq!(parsed.doc.native_math, 1);
        assert_eq!(parsed.unsupported_objects, 2);
    }

    #[test]
    fn xml_accepts_utf16_little_and_big_endian() {
        let text = r#"<?xml version="1.0" encoding="UTF-16"?><w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body><w:p><w:r><w:t>中文 XML</w:t></w:r></w:p></w:body></w:document>"#;
        for little in [true, false] {
            let mut bytes = if little {
                vec![0xff, 0xfe]
            } else {
                vec![0xfe, 0xff]
            };
            for unit in text.encode_utf16() {
                bytes.extend_from_slice(&if little {
                    unit.to_le_bytes()
                } else {
                    unit.to_be_bytes()
                });
            }
            let path = temp_zip(&[("word/document.xml", &bytes)]);
            let parsed = crate::parse_file(&path);
            std::fs::remove_file(path).unwrap();
            assert_eq!(crate::Stats::of(&parsed.unwrap().doc).chars, 6);
        }
    }

    #[test]
    fn malformed_xml_rejects_truncated_or_mismatched_documents() {
        for xml in [
            b"<w:document><w:body><w:p><w:r><w:t>Partial</w:t></w:r></w:p>".as_slice(),
            b"<w:document><w:body><w:p></w:body></w:document>".as_slice(),
            b"<w:document><w:body/></w:document><second/>".as_slice(),
        ] {
            let path = temp_zip(&[("word/document.xml", xml)]);
            let result = crate::parse_file(&path);
            std::fs::remove_file(path).unwrap();
            assert!(
                result.is_err(),
                "malformed XML must not be reported as complete"
            );
        }
    }

    #[test]
    fn optional_part_read_errors_are_not_silenced() {
        let doc = br#"<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body><w:p><w:r><w:t>Content</w:t></w:r></w:p></w:body></w:document>"#;
        let absent = temp_zip(&[("word/document.xml", doc)]);
        let normal = crate::parse_file(&absent);
        std::fs::remove_file(absent).unwrap();
        assert!(
            normal.is_ok(),
            "missing optional styles must remain supported"
        );

        let broken = temp_zip(&[("word/document.xml", doc), ("word/styles.xml", &[0xff])]);
        let result = crate::parse_file(&broken);
        std::fs::remove_file(broken).unwrap();
        assert!(
            result.is_err(),
            "an unreadable optional part must not be treated as absent"
        );
    }

    #[test]
    fn oversized_referenced_media_fails_parse() {
        let doc = br#"<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body><w:p><w:r><w:t>Content</w:t></w:r></w:p></w:body></w:document>"#;
        let rels = br#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/image" Target="media/a.png"/></Relationships>"#;
        let path = temp_zip(&[
            ("word/document.xml", doc),
            ("word/_rels/document.xml.rels", rels),
            ("word/media/a.png", b"small"),
        ]);
        let mut bytes = std::fs::read(&path).unwrap();
        let name = b"word/media/a.png";
        let mut found = false;
        for i in 0..bytes.len().saturating_sub(46 + name.len()) {
            if bytes[i..i + 4] == [0x50, 0x4b, 0x01, 0x02]
                && &bytes[i + 46..i + 46 + name.len()] == name
            {
                bytes[i + 24..i + 28]
                    .copy_from_slice(&((MAX_BINARY_ENTRY_BYTES + 1) as u32).to_le_bytes());
                found = true;
                break;
            }
        }
        assert!(found);
        std::fs::write(&path, bytes).unwrap();
        let result = crate::parse_file(&path);
        std::fs::remove_file(path).unwrap();
        assert!(
            result.is_err(),
            "an oversize referenced image must not be silently dropped"
        );
    }

    #[test]
    fn normal_document_sized_xml_and_media_read_normally() {
        let xml = vec![b'x'; 1024 * 1024];
        let media = vec![0u8; 64 * 1024];
        let path = temp_zip(&[("word/document.xml", &xml), ("word/media/a.bin", &media)]);
        {
            let mut c = Container::open(&path).unwrap();
            assert_eq!(
                c.read("word/document.xml").unwrap().unwrap().len(),
                xml.len()
            );
            assert_eq!(c.read_bytes("word/media/a.bin").unwrap().len(), media.len());
        }
        std::fs::remove_file(path).unwrap();
    }
}
