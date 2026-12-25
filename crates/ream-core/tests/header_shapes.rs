//! Floating header/footer shapes: DrawingML anchors, fallbacks, and page placement.

mod common;

use std::collections::HashMap;

use ream_core::doc::{parse_document_full, parse_header_shapes, parse_hf_part_with_links};
use ream_core::font::FontSet;
use ream_core::layout::{layout, Layout, PageGraphic};
use ream_core::model::{AnchorAlign, AnchorFrom, Doc, HeaderShapeKind};
use ream_core::styles::StyleTable;
use ream_core::theme::{parse_theme, Theme};

const BODY: &str = r##"<?xml version="1.0"?><w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body><w:p><w:r><w:t>Body</w:t></w:r></w:p><w:sectPr><w:pgSz w:w="11906" w:h="16838"/><w:pgMar w:top="1440" w:right="1440" w:bottom="1440" w:left="1440" w:header="851" w:footer="992" w:gutter="0"/></w:sectPr></w:body></w:document>"##;

const HEADER: &str = r##"<?xml version="1.0"?><w:hdr xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main" xmlns:wp="http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:pic="http://schemas.openxmlformats.org/drawingml/2006/picture" xmlns:wps="http://schemas.microsoft.com/office/word/2010/wordprocessingShape" xmlns:mc="http://schemas.openxmlformats.org/markup-compatibility/2006" xmlns:v="urn:schemas-microsoft-com:vml"><w:p><w:pPr><w:pStyle w:val="ae"/><w:spacing w:after="0"/></w:pPr><w:r><w:t>Head</w:t></w:r><w:r><w:drawing><wp:anchor distT="0" distB="0" distL="114300" distR="114300" simplePos="0" relativeHeight="251658240" behindDoc="0" locked="0" layoutInCell="1" allowOverlap="1"><wp:simplePos x="0" y="0"/><wp:positionH relativeFrom="column"><wp:posOffset>508000</wp:posOffset></wp:positionH><wp:positionV relativeFrom="paragraph"><wp:posOffset>254000</wp:posOffset></wp:positionV><wp:extent cx="762000" cy="508000"/><wp:effectExtent l="0" t="0" r="0" b="6350"/><wp:wrapNone/><wp:docPr id="1" name="Picture 1"/><a:graphic><a:graphicData uri="http://schemas.openxmlformats.org/drawingml/2006/picture"><pic:pic><pic:nvPicPr><pic:cNvPr id="1" name=""/><pic:cNvPicPr/></pic:nvPicPr><pic:blipFill><a:blip r:embed="rId1"/><a:stretch><a:fillRect/></a:stretch></pic:blipFill><pic:spPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="762000" cy="508000"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom></pic:spPr></pic:pic></a:graphicData></a:graphic></wp:anchor></w:drawing></w:r><w:r><mc:AlternateContent><mc:Choice Requires="wps"><w:drawing><wp:anchor distT="0" distB="0" distL="114300" distR="114300" simplePos="0" relativeHeight="251659264" behindDoc="0" locked="0" layoutInCell="1" allowOverlap="1"><wp:positionH relativeFrom="column"><wp:posOffset>863600</wp:posOffset></wp:positionH><wp:positionV relativeFrom="paragraph"><wp:posOffset>-349885</wp:posOffset></wp:positionV><wp:extent cx="1143000" cy="457200"/><wp:effectExtent l="0" t="0" r="19050" b="19050"/><wp:wrapNone/><wp:docPr id="2" name="Rect"/><a:graphic><a:graphicData uri="http://schemas.microsoft.com/office/word/2010/wordprocessingShape"><wps:wsp><wps:cNvSpPr/><wps:spPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="1143000" cy="457200"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom><a:solidFill><a:srgbClr val="FF0000"/></a:solidFill><a:ln w="19050"><a:solidFill><a:srgbClr val="0000FF"/></a:solidFill></a:ln></wps:spPr><wps:bodyPr/></wps:wsp></a:graphicData></a:graphic></wp:anchor></w:drawing></mc:Choice><mc:Fallback><w:pict><v:rect style="width:90pt;height:36pt"><v:textbox><w:txbxContent><w:p><w:r><w:t>FallbackRectText</w:t></w:r></w:p></w:txbxContent></v:textbox></v:rect></w:pict></mc:Fallback></mc:AlternateContent></w:r><w:r><mc:AlternateContent><mc:Choice Requires="wps"><w:drawing><wp:anchor distT="0" distB="0" distL="114300" distR="114300" simplePos="0" relativeHeight="251660288" behindDoc="0" locked="0" layoutInCell="1" allowOverlap="1"><wp:positionH relativeFrom="column"><wp:posOffset>2387600</wp:posOffset></wp:positionH><wp:positionV relativeFrom="paragraph"><wp:posOffset>-222885</wp:posOffset></wp:positionV><wp:extent cx="1524000" cy="0"/><wp:effectExtent l="0" t="0" r="0" b="0"/><wp:wrapNone/><wp:docPr id="3" name="Line"/><a:graphic><a:graphicData uri="http://schemas.microsoft.com/office/word/2010/wordprocessingShape"><wps:wsp><wps:cNvCnPr/><wps:spPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="1524000" cy="0"/></a:xfrm><a:prstGeom prst="line"><a:avLst/></a:prstGeom><a:ln w="25400"><a:solidFill><a:srgbClr val="00FF00"/></a:solidFill></a:ln></wps:spPr><wps:bodyPr/></wps:wsp></a:graphicData></a:graphic></wp:anchor></w:drawing></mc:Choice><mc:Fallback><w:pict><v:line from="188pt,-17.55pt" to="308pt,-17.55pt"><v:textbox><w:txbxContent><w:p><w:r><w:t>FallbackLineText</w:t></w:r></w:p></w:txbxContent></v:textbox></v:line></w:pict></mc:Fallback></mc:AlternateContent></w:r><w:r><mc:AlternateContent><mc:Choice Requires="wps"><w:drawing><wp:anchor distT="0" distB="0" distL="114300" distR="114300" simplePos="0" relativeHeight="251661312" behindDoc="0" locked="0" layoutInCell="1" allowOverlap="1"><wp:positionH relativeFrom="column"><wp:posOffset>4165600</wp:posOffset></wp:positionH><wp:positionV relativeFrom="paragraph"><wp:posOffset>-387985</wp:posOffset></wp:positionV><wp:extent cx="1397000" cy="381000"/><wp:effectExtent l="0" t="0" r="12700" b="19050"/><wp:wrapNone/><wp:docPr id="4" name="TextBox"/><a:graphic><a:graphicData uri="http://schemas.microsoft.com/office/word/2010/wordprocessingShape"><wps:wsp><wps:cNvSpPr txBox="1"/><wps:spPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="1397000" cy="381000"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom><a:solidFill><a:srgbClr val="00FFFF"/></a:solidFill><a:ln w="9525"><a:solidFill><a:srgbClr val="000000"/></a:solidFill></a:ln></wps:spPr><wps:txbx><w:txbxContent><w:p><w:pPr><w:rPr><w:rFonts w:ascii="Calibri" w:hAnsi="Calibri"/><w:sz w:val="20"/></w:rPr></w:pPr><w:r><w:rPr><w:rFonts w:ascii="Calibri" w:hAnsi="Calibri"/><w:sz w:val="20"/></w:rPr><w:t>HeaderBox</w:t></w:r></w:p></w:txbxContent></wps:txbx><wps:bodyPr rot="0" lIns="91440" tIns="45720" rIns="91440" bIns="45720" anchor="t"/></wps:wsp></a:graphicData></a:graphic></wp:anchor></w:drawing></mc:Choice><mc:Fallback><w:pict><v:shape style="width:110pt;height:30pt"><v:textbox><w:txbxContent><w:p><w:r><w:t>FallbackDup</w:t></w:r></w:p></w:txbxContent></v:textbox></v:shape></w:pict></mc:Fallback></mc:AlternateContent></w:r><w:r><w:t>Tail</w:t></w:r></w:p></w:hdr>"##;

fn header_doc() -> Doc {
    let styles = StyleTable::default();
    let theme = Theme::default();
    let mut media = HashMap::new();
    media.insert("rId1".to_string(), 0usize);
    let mut h = Box::new(parse_hf_part_with_links(
        HEADER,
        &styles,
        &theme,
        &media,
        &HashMap::new(),
    ));
    h.shapes = parse_header_shapes(HEADER, &styles, &theme, &media, &HashMap::new());
    *h
}

fn layout_with_header(header: Doc) -> Layout {
    let Some(font) = common::font_path() else {
        eprintln!("no system font; skipping layout assertions");
        return Layout {
            pages: Vec::new(),
            page: Default::default(),
            links: Default::default(),
            anchors: Vec::new(),
        };
    };
    let styles = StyleTable::default();
    let theme = Theme::default();
    let mut doc = parse_document_full(
        BODY,
        &styles,
        &theme,
        &HashMap::new(),
        &HashMap::new(),
        None,
    );
    doc.headers.push(Box::new(header));
    doc.sections[0].header_slot[0] = Some(0);
    let set = FontSet::new(&font).expect("font set");
    layout(&doc, &set, &HashMap::new(), 10.5, &HashMap::new()).0
}

fn page_text(lay: &Layout) -> (usize, usize) {
    let mut headerbox = 0;
    let mut fallback = 0;
    for l in &lay.pages[0].lines {
        let s: String = l.glyphs.iter().map(|g| g.ch).collect();
        if s.contains("HeaderBox") {
            headerbox += 1;
        }
        if s.contains("Fallback") {
            fallback += 1;
        }
    }
    (headerbox, fallback)
}

#[test]
fn parses_anchored_shapes_and_skips_alternate_fallbacks() {
    let styles = StyleTable::default();
    let theme = Theme::default();
    let mut media = HashMap::new();
    media.insert("rId1".to_string(), 0usize);
    let hf = parse_hf_part_with_links(HEADER, &styles, &theme, &media, &HashMap::new());
    let shapes = parse_header_shapes(HEADER, &styles, &theme, &media, &HashMap::new());
    assert_eq!(shapes.len(), 4);

    let pic = shapes
        .iter()
        .find(|s| s.kind == HeaderShapeKind::Picture)
        .unwrap();
    assert_eq!(pic.image, Some(0));
    assert_eq!(pic.from_h, AnchorFrom::Column);
    assert_eq!(pic.from_v, AnchorFrom::Paragraph);
    assert!((pic.w - 60.0).abs() < 0.01 && (pic.h - 40.0).abs() < 0.01);
    assert!((pic.off_h - 40.0).abs() < 0.01 && (pic.off_v - 20.0).abs() < 0.01);

    let rect = shapes
        .iter()
        .find(|s| s.kind == HeaderShapeKind::Rect)
        .unwrap();
    assert!((rect.w - 90.0).abs() < 0.01 && (rect.h - 36.0).abs() < 0.01);
    assert!((rect.off_h - 68.0).abs() < 0.01 && (rect.off_v + 27.55).abs() < 0.05);
    let fill = rect.fill.unwrap();
    assert_eq!(fill.rgb, 0xFF0000);
    let stroke = rect.stroke.unwrap();
    assert_eq!(stroke.rgb, 0x0000FF);
    assert!((rect.stroke_w - 1.5).abs() < 0.01);

    let line = shapes
        .iter()
        .find(|s| s.kind == HeaderShapeKind::Line)
        .unwrap();
    assert!((line.w - 120.0).abs() < 0.01 && line.h.abs() < 0.01);
    assert_eq!(line.stroke.unwrap().rgb, 0x00FF00);
    assert!((line.stroke_w - 2.0).abs() < 0.01);

    let tb = shapes
        .iter()
        .find(|s| s.kind == HeaderShapeKind::TextBox)
        .unwrap();
    assert_eq!(tb.fill.unwrap().rgb, 0x00FFFF);
    assert_eq!(tb.stroke.unwrap().rgb, 0x000000);
    assert!((tb.stroke_w - 0.75).abs() < 0.01);
    assert!((tb.insets[0] - 7.2).abs() < 0.01 && (tb.insets[1] - 3.6).abs() < 0.01);
    let text: String = tb
        .text
        .iter()
        .filter_map(|b| match b {
            ream_core::model::Block::Para(p) => Some(p.text()),
            _ => None,
        })
        .collect();
    assert_eq!(text, "HeaderBox");

    let body_text: String = hf
        .paragraphs()
        .map(|p| p.text())
        .collect::<Vec<_>>()
        .join("");
    assert!(body_text.contains("Head"));
    assert!(body_text.contains("Tail"));
    assert!(!body_text.contains("Fallback"));
    assert!(!body_text.contains("HeaderBox"));
}

#[test]
fn places_picture_rect_line_and_textbox_on_page() {
    let lay = layout_with_header(header_doc());
    if lay.pages.is_empty() {
        return;
    }
    let p = &lay.pages[0];
    let setup = p.setup;
    // Picture: margin left 72 + 40, header top 42.55 + 20; extent 60 x 40.
    assert_eq!(p.images.len(), 1);
    let im = &p.images[0];
    assert_eq!(im.id, 0);
    assert!(
        (setup.margin_left + im.x - 112.0).abs() < 0.05,
        "image x {}",
        setup.margin_left + im.x
    );
    assert!(
        (setup.height - im.y - 40.0 - 62.55).abs() < 0.05,
        "image top {}",
        setup.height - im.y - 40.0
    );
    assert!((im.w - 60.0).abs() < 0.01 && (im.h - 40.0).abs() < 0.01);

    // Three graphics: red/blue rectangle, green rule, cyan/black textbox fill.
    assert_eq!(p.graphics.len(), 3);
    let mut saw_rect = false;
    let mut saw_line = false;
    let mut saw_box = false;
    for g in &p.graphics {
        match g {
            PageGraphic::Rect {
                x,
                y,
                w,
                h,
                fill,
                stroke,
                ..
            } => {
                let top = setup.height - *y - *h;
                if (*x - 140.0).abs() < 0.05 && (top - 15.0).abs() < 0.05 {
                    saw_rect = true;
                    assert!((*w - 90.0).abs() < 0.01 && (*h - 36.0).abs() < 0.01);
                    assert_eq!(fill.unwrap().0, 0xFF0000);
                    let st = stroke.unwrap();
                    assert_eq!(st.0, 0x0000FF);
                    assert!((st.2 - 1.5).abs() < 0.01);
                } else if (*x - 400.0).abs() < 0.05 && (top - 12.0).abs() < 0.05 {
                    saw_box = true;
                    assert!((*w - 110.0).abs() < 0.01 && (*h - 30.0).abs() < 0.01);
                    assert_eq!(fill.unwrap().0, 0x00FFFF);
                    assert_eq!(stroke.unwrap().0, 0x000000);
                }
            }
            PageGraphic::Line {
                x1,
                y1,
                x2,
                y2,
                color,
                width,
                ..
            } => {
                if (*x1 - 260.0).abs() < 0.05 && (setup.height - *y1 - 25.0).abs() < 0.05 {
                    saw_line = true;
                    assert!((*x2 - 380.0).abs() < 0.05);
                    assert!((setup.height - *y2 - 25.0).abs() < 0.05);
                    assert_eq!(*color, 0x00FF00);
                    assert!((*width - 2.0).abs() < 0.01);
                }
            }
        }
    }
    assert!(
        saw_rect && saw_line && saw_box,
        "rect {saw_rect} line {saw_line} box {saw_box}"
    );

    let (headerbox, fallback) = page_text(&lay);
    assert_eq!(headerbox, 1);
    assert_eq!(fallback, 0);
    let tb_line = p
        .lines
        .iter()
        .find(|l| {
            l.glyphs
                .iter()
                .map(|g| g.ch)
                .collect::<String>()
                .contains("HeaderBox")
        })
        .unwrap();
    // Text starts at box left 400 + 7.2 pt inset, stored relative to the left margin.
    let first_x = tb_line.glyphs[0].x;
    assert!(
        (setup.margin_left + first_x - 407.2).abs() < 0.6,
        "text x {}",
        setup.margin_left + first_x
    );
}

#[test]
fn centers_using_effect_extent_and_anchors_footer_paragraph_at_footer_box() {
    let styles = StyleTable::default();
    let theme = Theme::default();
    // Margin-centered rectangle whose effect extends 2 pt right and 1.5 pt down; footer paragraph
    // anchored textbox sits relative to the footer paragraph top (including its trailing spacing).
    let hdr = r##"<?xml version="1.0"?><w:hdr xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main" xmlns:wp="http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:wps="http://schemas.microsoft.com/office/word/2010/wordprocessingShape"><w:p><w:r><w:drawing><wp:anchor><wp:positionH relativeFrom="margin"><wp:align>center</wp:align></wp:positionH><wp:positionV relativeFrom="margin"><wp:align>center</wp:align></wp:positionV><wp:extent cx="1270000" cy="381000"/><wp:effectExtent l="0" t="0" r="25400" b="19050"/><a:graphic><a:graphicData><wps:wsp><wps:spPr><a:prstGeom prst="rect"><a:avLst/></a:prstGeom><a:solidFill><a:srgbClr val="FFFFFF"/></a:solidFill><a:ln w="9525"><a:solidFill><a:srgbClr val="000000"/></a:solidFill></a:ln></wps:spPr><wps:bodyPr/></wps:wsp></a:graphicData></a:graphic></wp:anchor></w:drawing></w:r></w:p></w:hdr>"##;
    let ftr = r##"<?xml version="1.0"?><w:ftr xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main" xmlns:wp="http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:wps="http://schemas.microsoft.com/office/word/2010/wordprocessingShape"><w:p><w:pPr><w:spacing w:after="160" w:line="240" w:lineRule="exact"/></w:pPr><w:r><w:rPr><w:rFonts w:ascii="Calibri" w:hAnsi="Calibri"/><w:sz w:val="18"/></w:rPr><w:t>Footer</w:t></w:r><w:r><w:drawing><wp:anchor><wp:positionH relativeFrom="column"><wp:posOffset>-406400</wp:posOffset></wp:positionH><wp:positionV relativeFrom="paragraph"><wp:posOffset>-9693910</wp:posOffset></wp:positionV><wp:extent cx="1143000" cy="304800"/><a:graphic><a:graphicData><wps:wsp><wps:spPr><a:prstGeom prst="rect"><a:avLst/></a:prstGeom><a:solidFill><a:srgbClr val="00FFFF"/></a:solidFill><a:ln w="9525"><a:solidFill><a:srgbClr val="000000"/></a:solidFill></a:ln></wps:spPr><wps:txbx><w:txbxContent><w:p><w:r><w:t>FootBox</w:t></w:r></w:p></w:txbxContent></wps:txbx><wps:bodyPr/></wps:wsp></a:graphicData></a:graphic></wp:anchor></w:drawing></w:r></w:p></w:ftr>"##;
    let h = {
        let mut d = Box::new(parse_hf_part_with_links(
            hdr,
            &styles,
            &theme,
            &HashMap::new(),
            &HashMap::new(),
        ));
        d.shapes = parse_header_shapes(hdr, &styles, &theme, &HashMap::new(), &HashMap::new());
        d
    };
    let f = {
        let mut d = Box::new(parse_hf_part_with_links(
            ftr,
            &styles,
            &theme,
            &HashMap::new(),
            &HashMap::new(),
        ));
        d.shapes = parse_header_shapes(ftr, &styles, &theme, &HashMap::new(), &HashMap::new());
        d
    };
    assert_eq!(h.shapes.len(), 1);
    assert_eq!(h.shapes[0].align_h, Some(AnchorAlign::Center));
    assert_eq!(h.shapes[0].align_v, Some(AnchorAlign::Center));
    assert_eq!(f.shapes.len(), 1);

    let Some(font) = common::font_path() else {
        return;
    };
    let mut doc = parse_document_full(
        BODY,
        &styles,
        &theme,
        &HashMap::new(),
        &HashMap::new(),
        None,
    );
    doc.headers.push(h);
    doc.footers.push(f);
    doc.sections[0].header_slot[0] = Some(0);
    doc.sections[0].footer_slot[0] = Some(0);
    let set = FontSet::new(&font).expect("font set");
    let lay = layout(&doc, &set, &HashMap::new(), 10.5, &HashMap::new()).0;
    let p = &lay.pages[0];
    let setup = p.setup;
    // Centered rectangle includes effect extent in the visual box.
    let rect = p.graphics.iter().find_map(|g| match g {
        PageGraphic::Rect { x, y, w, h, .. } if (*w - 100.0).abs() < 0.01 => {
            Some((*x, setup.height - *y - *h))
        }
        _ => None,
    });
    let (rx, rtop) = rect.expect("centered rect");
    let exp_x = 72.0 + (setup.width - 144.0 - 102.0) / 2.0;
    let exp_top = 72.0 + (setup.height - 144.0 - 31.5) / 2.0;
    assert!((rx - exp_x).abs() < 0.05, "rect x {rx} vs {exp_x}");
    assert!(
        (rtop - exp_top).abs() < 0.05,
        "rect top {rtop} vs {exp_top}"
    );
    // Footer textbox rect (~90 x 24 at x 40) sits relative to the footer paragraph top.
    // The footer paragraph uses an exact 12 pt line box so the vertical anchor geometry
    // stays independent of which base font the test sweep selects.
    let box_top = p
        .graphics
        .iter()
        .find_map(|g| match g {
            PageGraphic::Rect { x, y, w, h, .. }
                if (*w - 90.0).abs() < 0.01 && (*x - 40.0).abs() < 0.05 =>
            {
                Some(setup.height - *y - *h)
            }
            _ => None,
        })
        .expect("footer textbox rect");
    // Word probe: box top at 10.01 pt from page top for this anchor offset.
    assert!(
        (box_top - 10.01).abs() < 1.2,
        "footer textbox top {box_top}"
    );
}

#[test]
fn parses_theme_colors_and_picture_crop_rotation() {
    const THEME_XML: &str = r##"<a:theme xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><a:themeElements><a:clrScheme name="Office"><a:dk1><a:sysClr val="windowText" lastClr="000000"/></a:dk1><a:lt1><a:sysClr val="window" lastClr="FFFFFF"/></a:lt1><a:dk2><a:srgbClr val="44546A"/></a:dk2><a:lt2><a:srgbClr val="E7E6E6"/></a:lt2><a:accent1><a:srgbClr val="4472C4"/></a:accent1><a:accent2><a:srgbClr val="ED7D31"/></a:accent2><a:accent3><a:srgbClr val="A5A5A5"/></a:accent3><a:accent4><a:srgbClr val="FFC000"/></a:accent4><a:accent5><a:srgbClr val="5B9BD5"/></a:accent5><a:accent6><a:srgbClr val="70AD47"/></a:accent6><a:hlink><a:srgbClr val="0563C1"/></a:hlink><a:folHlink><a:srgbClr val="954F72"/></a:folHlink></a:clrScheme></a:themeElements></a:theme>"##;
    // Word probe: accent1 tint 60000 fill (#B0BCDE) and accent2 shade 75000 1 pt outline
    // (#D16D2A), plus a 15-degree picture at page (120, 10) with 1/6 crop on all sides.
    const HDR: &str = r##"<?xml version="1.0"?><w:hdr xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main" xmlns:wp="http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:pic="http://schemas.openxmlformats.org/drawingml/2006/picture" xmlns:wps="http://schemas.microsoft.com/office/word/2010/wordprocessingShape"><w:p><w:r><w:drawing><wp:anchor><wp:positionH relativeFrom="page"><wp:posOffset>254000</wp:posOffset></wp:positionH><wp:positionV relativeFrom="page"><wp:posOffset>1079500</wp:posOffset></wp:positionV><wp:extent cx="762000" cy="304800"/><a:graphic><a:graphicData><wps:wsp><wps:spPr><a:prstGeom prst="rect"><a:avLst/></a:prstGeom><a:solidFill><a:schemeClr val="accent1"><a:tint val="60000"/></a:schemeClr></a:solidFill><a:ln w="12700"><a:solidFill><a:schemeClr val="accent2"><a:shade val="75000"/></a:schemeClr></a:solidFill></a:ln></wps:spPr><wps:bodyPr/></wps:wsp></a:graphicData></a:graphic></wp:anchor></w:drawing></w:r><w:r><w:drawing><wp:anchor><wp:positionH relativeFrom="page"><wp:posOffset>1524000</wp:posOffset></wp:positionH><wp:positionV relativeFrom="page"><wp:posOffset>127000</wp:posOffset></wp:positionV><wp:extent cx="508000" cy="338667"/><a:graphic><a:graphicData uri="http://schemas.openxmlformats.org/drawingml/2006/picture"><pic:pic><pic:nvPicPr><pic:cNvPr id="1" name=""/><pic:cNvPicPr/></pic:nvPicPr><pic:blipFill><a:blip r:embed="rId1"/><a:srcRect l="16667" t="16667" r="16667" b="16667"/><a:stretch><a:fillRect/></a:stretch></pic:blipFill><pic:spPr><a:xfrm rot="900000"><a:off x="0" y="0"/><a:ext cx="508000" cy="338667"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom></pic:spPr></pic:pic></a:graphicData></a:graphic></wp:anchor></w:drawing></w:r></w:p></w:hdr>"##;

    let styles = StyleTable::default();
    let theme = parse_theme(THEME_XML);
    let mut media = HashMap::new();
    media.insert("rId1".to_string(), 0usize);
    let shapes = parse_header_shapes(HDR, &styles, &theme, &media, &HashMap::new());
    assert_eq!(shapes.len(), 2);

    let rect = shapes
        .iter()
        .find(|s| s.kind == HeaderShapeKind::Rect)
        .unwrap();
    let fill = rect.fill.unwrap();
    assert_eq!(fill.rgb, 0xB0BCDE, "tint is evaluated in linear RGB");
    assert_eq!(rect.stroke.unwrap().rgb, 0xD16D2A);
    assert!((rect.stroke_w - 1.0).abs() < 0.01);

    let pic = shapes
        .iter()
        .find(|s| s.kind == HeaderShapeKind::Picture)
        .unwrap();
    assert_eq!(pic.image, Some(0));
    assert!((pic.rotation - 15.0).abs() < 0.01);
    for edge in pic.crop {
        assert!((edge - 1.0 / 6.0).abs() < 0.0001, "crop {edge}");
    }

    let Some(font) = common::font_path() else {
        return;
    };
    let mut h = Box::new(parse_hf_part_with_links(
        HDR,
        &styles,
        &theme,
        &media,
        &HashMap::new(),
    ));
    h.shapes = shapes;
    let mut doc = parse_document_full(BODY, &styles, &theme, &media, &HashMap::new(), None);
    doc.headers.push(h);
    doc.sections[0].header_slot[0] = Some(0);
    let set = FontSet::new(&font).expect("font set");
    let lay = layout(&doc, &set, &HashMap::new(), 10.5, &HashMap::new()).0;
    let p = &lay.pages[0];
    let setup = p.setup;
    let im = p.images.first().expect("picture placed");
    assert!((setup.margin_left + im.x - 120.0).abs() < 0.05);
    assert!((setup.height - im.y - im.h - 10.0).abs() < 0.05);
    assert!((im.rotation - 15.0).abs() < 0.01);
    for edge in im.crop {
        assert!((edge - 1.0 / 6.0).abs() < 0.0001);
    }
    let mut saw_tint_rect = false;
    for g in &p.graphics {
        if let PageGraphic::Rect {
            x,
            y,
            w,
            h,
            fill,
            stroke,
            ..
        } = g
        {
            let top = setup.height - *y - *h;
            if (*x - 20.0).abs() < 0.05 && (top - 85.0).abs() < 0.05 {
                saw_tint_rect = true;
                assert!((*w - 60.0).abs() < 0.01 && (*h - 24.0).abs() < 0.01);
                assert_eq!(fill.unwrap().0, 0xB0BCDE);
                assert_eq!(stroke.unwrap().0, 0xD16D2A);
            }
        }
    }
    assert!(saw_tint_rect, "theme-coloured rect placed");
}
