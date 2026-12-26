//! Native anchored body objects retain their own stacking and text resources.
mod common;
use ream_core::{font::FontSet, layout::layout, parse_file};
use std::{collections::HashMap, io::Write};

fn shape(z: u32, behind: u8, color: &str, text: &str) -> String {
    format!(
        r#"<w:r><w:drawing><wp:anchor simplePos="0" relativeHeight="{z}" behindDoc="{behind}"><wp:positionH relativeFrom="page"><wp:posOffset>889000</wp:posOffset></wp:positionH><wp:positionV relativeFrom="page"><wp:posOffset>889000</wp:posOffset></wp:positionV><wp:extent cx="2286000" cy="825500"/><wp:wrapNone/><a:graphic><a:graphicData uri="http://schemas.microsoft.com/office/word/2010/wordprocessingShape"><wps:wsp><wps:spPr><a:prstGeom prst="rect"/><a:solidFill><a:srgbClr val="{color}"/></a:solidFill><a:ln><a:noFill/></a:ln></wps:spPr><wps:txbx><w:txbxContent><w:p><w:r><w:t>{text}</w:t></w:r></w:p></w:txbxContent></wps:txbx><wps:bodyPr/></wps:wsp></a:graphicData></a:graphic></wp:anchor></w:drawing></w:r>"#
    )
}
fn streams(pdf: &[u8]) -> String {
    let find = |bytes: &[u8], marker: &[u8]| bytes.windows(marker.len()).position(|w| w == marker);
    let marker = b"/Filter /FlateDecode >>\nstream\n";
    let mut pos = 0;
    let mut out = String::new();
    while let Some(rel) = find(&pdf[pos..], marker) {
        let start = pos + rel + marker.len();
        let Some(n) = find(&pdf[start..], b"\nendstream") else {
            break;
        };
        let end = start + n;
        if let Ok(raw) = miniz_oxide::inflate::decompress_to_vec_zlib(&pdf[start..end]) {
            let s = String::from_utf8_lossy(&raw);
            if s.contains(" Tf") {
                out.push_str(&s)
            }
        }
        pos = end + b"\nendstream".len();
    }
    out
}
#[test]
fn anchored_objects_have_independent_back_to_front_paint_units() {
    let Some(font) = common::font_path() else {
        return;
    };
    let src = std::env::temp_dir().join(format!("ream-layer-{}.docx", std::process::id()));
    let out = std::env::temp_dir().join(format!("ream-layer-{}.pdf", std::process::id()));
    let doc = format!(
        r#"<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main" xmlns:wp="http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:wps="http://schemas.microsoft.com/office/word/2010/wordprocessingShape"><w:body><w:p><w:r><w:t>Body</w:t></w:r>{}{}{}</w:p></w:body></w:document>"#,
        shape(30, 0, "FF0000", "Red"),
        shape(10, 0, "00FF00", "Green"),
        shape(40, 1, "0000FF", "Blue")
    );
    let mut zip = zip::ZipWriter::new(std::fs::File::create(&src).unwrap());
    zip.start_file(
        "word/document.xml",
        zip::write::SimpleFileOptions::default(),
    )
    .unwrap();
    zip.write_all(doc.as_bytes()).unwrap();
    zip.finish().unwrap();
    let parsed = parse_file(&src).unwrap();
    let set = FontSet::new(&font).unwrap();
    let (laid, stats) = layout(&parsed.doc, &set, &HashMap::new(), 10.5, &HashMap::new());
    assert_eq!(stats.partial_shapes, 0);
    let page = &laid.pages[0];
    assert_eq!(
        page.shape_layers
            .iter()
            .map(|l| (l.behind, l.z_order))
            .collect::<Vec<_>>(),
        vec![(true, 40), (false, 10), (false, 30)]
    );
    assert_eq!(page.all_graphics().count(), 3);
    let text = page
        .all_lines()
        .map(|l| l.glyphs.iter().map(|g| g.ch).collect::<String>())
        .collect::<Vec<_>>();
    for expected in ["Body", "Red", "Green", "Blue"] {
        assert!(text.iter().any(|s| s == expected), "missing {expected}");
    }
    let converted = ream_core::convert(&src, &out, &font, 10.5, true).unwrap();
    assert_eq!(converted.unsupported_objects, 0);
    let raw = streams(&std::fs::read(&out).unwrap());
    let blue = raw.find("0.000 0.000 1.000 rg").unwrap();
    let green = raw.find("0.000 1.000 0.000 rg").unwrap();
    let red = raw.find("1.000 0.000 0.000 rg").unwrap();
    assert!(blue < green && green < red);
    assert_eq!(raw[blue..green].matches("BT\n").count(), 2);
    assert_eq!(raw[green..red].matches("BT\n").count(), 1);
    assert_eq!(raw[red..].matches("BT\n").count(), 1);
    let _ = std::fs::remove_file(src);
    let _ = std::fs::remove_file(out);
}

#[test]
fn top_bottom_exclusion_places_lines_below_band_and_bounds_unstable_anchor() {
    let Some(font) = common::font_path() else {
        return;
    };
    let set = FontSet::new(&font).unwrap();
    for unstable in [false, true] {
        let src =
            std::env::temp_dir().join(format!("ream-band-{}-{unstable}.docx", std::process::id()));
        let mut drawing = shape(10, 0, "A5C3DF", "Native")
            .replace(
                "simplePos=\"0\"",
                "simplePos=\"0\" distT=\"63500\" distB=\"127000\"",
            )
            .replace("<wp:wrapNone/>", "<wp:wrapTopAndBottom/>");
        if unstable {
            drawing = drawing.replace("cy=\"825500\"", "cy=\"12700000\"").replace(
                "<wp:positionV relativeFrom=\"page\"><wp:posOffset>889000",
                "<wp:positionV relativeFrom=\"page\"><wp:posOffset>0",
            );
        }
        let doc = format!(
            r#"<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main" xmlns:wp="http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:wps="http://schemas.microsoft.com/office/word/2010/wordprocessingShape"><w:body><w:p><w:r><w:t>First body line.</w:t></w:r>{drawing}</w:p><w:p><w:r><w:t>Second body line.</w:t></w:r></w:p><w:sectPr><w:pgSz w:w="12240" w:h="15840"/><w:pgMar w:top="1440" w:bottom="1440" w:left="1440" w:right="1440"/></w:sectPr></w:body></w:document>"#
        );
        let mut zip = zip::ZipWriter::new(std::fs::File::create(&src).unwrap());
        zip.start_file(
            "word/document.xml",
            zip::write::SimpleFileOptions::default(),
        )
        .unwrap();
        zip.write_all(doc.as_bytes()).unwrap();
        zip.finish().unwrap();
        let parsed = parse_file(&src).unwrap();
        assert_eq!(parsed.doc.shapes[0].wrap_top_bottom, Some([5., 10.]));
        let (laid, stats) = layout(&parsed.doc, &set, &HashMap::new(), 10.5, &HashMap::new());
        assert_eq!(
            laid.pages.len(),
            1,
            "nonconvergent layout must restore the bounded original flow"
        );
        let page = &laid.pages[0];
        let lines: Vec<_> = page
            .all_lines()
            .map(|l| l.glyphs.iter().map(|g| g.ch).collect::<String>())
            .collect();
        for expected in ["First body line.", "Second body line.", "Native"] {
            assert!(lines.iter().any(|s| s == expected), "lost {expected}");
        }
        if unstable {
            assert!(stats.partial_shapes > 0);
        } else {
            assert_eq!(stats.partial_shapes, 0);
            for l in &page.lines {
                if !l.glyphs.is_empty() {
                    assert!(
                        page.setup.height - l.baseline > 145.,
                        "body baseline intersects band"
                    );
                }
            }
        }
        let _ = std::fs::remove_file(src);
    }
}

#[test]
fn square_wrap_has_true_same_row_fragments_and_can_continue_next_page() {
    let Some(font) = common::font_path() else {
        return;
    };
    let set = FontSet::new(&font).unwrap();
    for h in [15840, 5200] {
        let src = std::env::temp_dir().join(format!("ream-square-{}-{h}.docx", std::process::id()));
        let drawing = shape(10, 0, "A5C3DF", "Native")
            .replace("<wp:wrapNone/>", "<wp:wrapSquare wrapText=\"bothSides\"/>")
            .replace(
                "<wp:positionH relativeFrom=\"page\"><wp:posOffset>889000",
                "<wp:positionH relativeFrom=\"page\"><wp:posOffset>2641600",
            )
            .replace(
                "<wp:positionV relativeFrom=\"page\"><wp:posOffset>889000",
                "<wp:positionV relativeFrom=\"page\"><wp:posOffset>1651000",
            )
            .replace(
                "simplePos=\"0\"",
                "simplePos=\"0\" distL=\"114300\" distR=\"114300\"",
            );
        let body="The layout engine must preserve every word in the original document and break real lines in their correct positions. This test puts a central object between fragments of the same line to make sure that both sides contain real words. The paragraph continues for several lines after the object and should recover its ordinary full width. The next page should use the original width instead of inheriting the first page exclusion.";
        let ppr = r#"<w:pPr><w:widowControl w:val="0"/><w:spacing w:line="360" w:lineRule="exact"/></w:pPr>"#;
        let doc = format!(
            r#"<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main" xmlns:wp="http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:wps="http://schemas.microsoft.com/office/word/2010/wordprocessingShape"><w:body><w:p>{ppr}<w:r><w:t>Before.</w:t></w:r></w:p><w:p>{ppr}<w:r><w:t>{body}</w:t></w:r>{drawing}</w:p><w:sectPr><w:pgSz w:w="12240" w:h="{h}"/><w:pgMar w:top="1440" w:bottom="1440" w:left="1440" w:right="1440"/></w:sectPr></w:body></w:document>"#
        );
        let mut zip = zip::ZipWriter::new(std::fs::File::create(&src).unwrap());
        zip.start_file(
            "word/document.xml",
            zip::write::SimpleFileOptions::default(),
        )
        .unwrap();
        zip.write_all(doc.as_bytes()).unwrap();
        zip.finish().unwrap();
        let parsed = parse_file(&src).unwrap();
        assert!(parsed.doc.shapes[0].wrap_square.is_some());
        let (laid, stats) = layout(&parsed.doc, &set, &HashMap::new(), 10.5, &HashMap::new());
        assert_eq!(stats.partial_shapes, 0);
        assert!(
            laid.pages[0].lines.iter().any(|l| {
                let y = laid.pages[0].setup.height - l.baseline;
                let left = l
                    .glyphs
                    .iter()
                    .any(|g| g.x + 72. < 199. && !g.ch.is_whitespace());
                let right = l
                    .glyphs
                    .iter()
                    .any(|g| g.x + 72. >= 397. && !g.ch.is_whitespace());
                y > 130. && y < 195. && left && right
            }),
            "missing both-side row"
        );
        if h == 5200 {
            assert!(laid.pages.len() > 1);
        }
        let text = laid
            .pages
            .iter()
            .flat_map(|p| p.lines.iter())
            .flat_map(|l| l.glyphs.iter())
            .filter(|g| !g.ch.is_whitespace())
            .map(|g| g.ch)
            .collect::<String>();
        assert_eq!(
            text,
            format!("Before.{body}")
                .split_whitespace()
                .collect::<String>()
        );
        let _ = std::fs::remove_file(src);
    }
}

#[test]
fn verified_margin_lane_group_preserves_cached_text_as_native_layer() {
    let Some(font) = common::font_path() else {
        return;
    };
    let base = std::env::temp_dir().join(format!("ream-margin-lane-{}", std::process::id()));
    let src = base.with_extension("docx");
    let pdf = base.with_extension("pdf");
    let xml = r#"<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main" xmlns:wp="http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing" xmlns:wp14="http://schemas.microsoft.com/office/word/2010/wordprocessingDrawing" xmlns:mc="http://schemas.openxmlformats.org/markup-compatibility/2006" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:wps="http://schemas.microsoft.com/office/word/2010/wordprocessingShape" xmlns:wpg="http://schemas.microsoft.com/office/word/2010/wordprocessingGroup"><w:body><w:p><w:r><w:t>FLOW</w:t><mc:AlternateContent><mc:Choice Requires="wpg"><w:drawing><wp:anchor simplePos="0" distL="91440" distR="91440"><mc:AlternateContent><mc:Choice Requires="wp14"><wp:positionH relativeFrom="page"><wp14:pctPosHOffset>5900</wp14:pctPosHOffset></wp:positionH></mc:Choice><mc:Fallback><wp:positionH relativeFrom="page"><wp:posOffset>458470</wp:posOffset></wp:positionH></mc:Fallback></mc:AlternateContent><wp:positionV relativeFrom="margin"><wp:align>top</wp:align></wp:positionV><wp:extent cx="1270000" cy="635000"/><wp:wrapSquare wrapText="bothSides"/><a:graphic><a:graphicData uri="http://schemas.microsoft.com/office/word/2010/wordprocessingGroup"><wpg:wgp><wpg:grpSpPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="1270000" cy="635000"/><a:chOff x="0" y="0"/><a:chExt cx="1270000" cy="635000"/></a:xfrm></wpg:grpSpPr><wps:wsp><wps:spPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="1270000" cy="635000"/></a:xfrm><a:prstGeom prst="rect"/><a:solidFill><a:srgbClr val="DCEAF6"/></a:solidFill><a:ln><a:noFill/></a:ln></wps:spPr><wps:txbx><w:txbxContent><w:sdt><w:sdtPr><w:id w:val="94"/><w:text/></w:sdtPr><w:sdtContent><w:p><w:r><w:t>CACHE</w:t></w:r></w:p></w:sdtContent></w:sdt></w:txbxContent></wps:txbx><wps:bodyPr/></wps:wsp></wpg:wgp></a:graphicData></a:graphic></wp:anchor></w:drawing></mc:Choice><mc:Fallback><w:pict><w:txbxContent><w:p><w:r><w:t>CACHE</w:t></w:r></w:p></w:txbxContent></w:pict></mc:Fallback></mc:AlternateContent></w:r></w:p><w:sectPr><w:pgSz w:w="12240" w:h="15840"/><w:pgMar w:top="1080" w:right="720" w:bottom="1080" w:left="4752" w:gutter="0"/></w:sectPr></w:body></w:document>"#;
    let set = FontSet::new(&font).unwrap();
    for mirror in [false, true] {
        let mut z = zip::ZipWriter::new(std::fs::File::create(&src).unwrap());
        z.start_file(
            "word/document.xml",
            zip::write::SimpleFileOptions::default(),
        )
        .unwrap();
        z.write_all(xml.as_bytes()).unwrap();
        if mirror {
            z.start_file(
                "word/settings.xml",
                zip::write::SimpleFileOptions::default(),
            )
            .unwrap();
            z.write_all(br#"<w:settings xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:mirrorMargins/></w:settings>"#).unwrap();
        }
        z.finish().unwrap();
        let parsed = parse_file(&src).unwrap();
        if mirror {
            assert!(parsed.doc.shapes.is_empty());
            continue;
        }
        assert_eq!(parsed.doc.shapes.len(), 1);
        assert!((parsed.doc.shapes[0].off_h - 36.108).abs() < 0.01);
        let (laid, _) = layout(&parsed.doc, &set, &HashMap::new(), 10.5, &HashMap::new());
        assert_eq!(laid.pages.len(), 1);
        assert_eq!(laid.pages[0].shape_layers.len(), 1);
        let text = laid.pages[0]
            .all_lines()
            .map(|l| l.glyphs.iter().map(|g| g.ch).collect::<String>())
            .collect::<Vec<_>>();
        assert_eq!(text.iter().filter(|s| s.as_str() == "CACHE").count(), 1);
        assert_eq!(text.iter().filter(|s| s.as_str() == "FLOW").count(), 1);
        let st = ream_core::convert(&src, &pdf, &font, 10.5, true).unwrap();
        assert!(st.unsupported_objects > 0); // explicitly partial margin-lane semantics
    }
    std::fs::remove_file(src).unwrap();
    std::fs::remove_file(pdf).unwrap();
}
