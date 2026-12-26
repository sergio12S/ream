//! Select simple native WPS body shapes, sharing the header shape model.
use super::*;
use quick_xml::name::ResolveResult;
use std::borrow::Cow;
#[path = "body_shapes_lane.rs"]
mod margin_lane;
const W: &[u8] = b"http://schemas.openxmlformats.org/wordprocessingml/2006/main";
const MC: &[u8] = b"http://schemas.openxmlformats.org/markup-compatibility/2006";
const WPS: &str = "http://schemas.microsoft.com/office/word/2010/wordprocessingShape";
pub(crate) const MARKER: &str = "_ReamBodyShapeInternal_";
pub(crate) struct InlineSlot {
    pub first: usize,
    pub last: usize,
    pub extent: (f32, f32),
    pub effect: [f32; 4],
}
struct NativeShape {
    shapes: Vec<HeaderShape>,
    partial: usize,
    inline: Option<((f32, f32), [f32; 4])>,
}

fn parse_shape(
    raw: &str,
    styles: &StyleTable,
    theme: &Theme,
    media: &HashMap<String, usize>,
    links: &HashMap<String, String>,
) -> Option<NativeShape> {
    if raw.len() > 512 * 1024 {
        return None;
    }
    let mut r = reader(raw);
    let mut stack: Vec<Vec<u8>> = Vec::new();
    let mut anchors = 0;
    let mut inlines = 0;
    let mut shape_count = 0;
    let mut drawings = 0;
    let mut uri = false;
    let mut wrap_none = false;
    let mut wrap_tb = false;
    let mut square_side = None;
    let mut wrap_dist = [0.; 4];
    let mut wrap_dist_valid = true;
    let mut prst = String::new();
    let mut partial = false;
    let mut fill_direct = false;
    let mut line_direct = false;
    let mut fill_ref = None;
    let mut line_ref = None;
    let mut ref_slot = 0;
    let mut ref_color = None;
    let mut ref_idx = 0;
    let mut choices = 0;
    let mut fallbacks = 0;
    let mut in_fallback = false;
    loop {
        let ev = r.read_event().ok()?;
        match ev {
            Event::Start(ref e) | Event::Empty(ref e) => {
                let name = e.local_name();
                let name = name.as_ref();
                let parent = stack.last().map(Vec::as_slice).unwrap_or(b"");
                if name == b"Fallback" {
                    fallbacks += 1;
                    in_fallback = true;
                }
                if !in_fallback {
                    match name {
                        b"Choice" => {
                            choices += 1;
                            if attr(e, b"Requires").as_deref() != Some("wps") {
                                return None;
                            }
                        }
                        b"anchor" => {
                            anchors += 1;
                            for (i, key) in [b"distL", b"distT", b"distR", b"distB"]
                                .into_iter()
                                .enumerate()
                            {
                                let v = attr(e, key)
                                    .map(|v| v.parse::<f32>().ok())
                                    .unwrap_or(Some(0.))
                                    .unwrap_or(f32::NAN)
                                    / 12700.;
                                if v.is_finite() && (0.0..=20000.).contains(&v) {
                                    wrap_dist[i] = v;
                                } else {
                                    wrap_dist_valid = false;
                                }
                            }
                            if attr(e, b"simplePos")
                                .as_deref()
                                .is_some_and(|v| v != "0" && v != "false")
                            {
                                return None;
                            }
                        }
                        b"inline" => inlines += 1,
                        b"wgp" | b"grpSp" | b"pic" | b"custGeom" | b"object" | b"tbl" => {
                            return None
                        }
                        b"wsp" => shape_count += 1,
                        b"drawing" => drawings += 1,
                        b"p" | b"t" if !stack.iter().any(|n| n == b"txbxContent") => return None,
                        b"oMath" | b"oMathPara" | b"altChunk" | b"pict" | b"AlternateContent"
                            if !stack.is_empty() =>
                        {
                            return None
                        }
                        b"gd" | b"fldChar" | b"instrText" => partial = true,
                        b"graphicData" => {
                            uri = attr(e, b"uri").as_deref() == Some(WPS);
                        }
                        b"wrapNone" => wrap_none = true,
                        b"wrapTopAndBottom" => wrap_tb = true,
                        b"wrapSquare" => {
                            square_side = Some(match attr(e, b"wrapText").as_deref() {
                                None | Some("bothSides") => WrapSide::Both,
                                Some("left") => WrapSide::Left,
                                Some("right") => WrapSide::Right,
                                Some("largest") => WrapSide::Largest,
                                _ => return None,
                            })
                        }
                        b"wrapTight" | b"wrapThrough" => return None,
                        b"prstGeom" => prst = attr(e, b"prst")?,
                        b"gradFill" | b"pattFill" | b"blipFill" => {
                            partial = true;
                            if parent == b"spPr" {
                                fill_direct = true;
                            }
                        }
                        b"solidFill" | b"noFill" => {
                            if parent == b"spPr" {
                                fill_direct = true;
                            }
                            if parent == b"ln" {
                                line_direct = true;
                            }
                        }
                        b"lnRef" | b"fillRef" => {
                            ref_slot = if name == b"lnRef" { 2 } else { 1 };
                            ref_idx = attr(e, b"idx")
                                .and_then(|v| v.parse::<u32>().ok())
                                .unwrap_or(0);
                            ref_color = None;
                        }
                        b"effectRef" => {
                            if attr(e, b"idx").as_deref().is_some_and(|v| v != "0") {
                                partial = true;
                            }
                        }
                        b"srgbClr" if ref_slot != 0 => {
                            ref_color =
                                attr(e, b"val").and_then(|v| u32::from_str_radix(&v, 16).ok());
                        }
                        b"schemeClr" if ref_slot != 0 => {
                            ref_color = attr(e, b"val").and_then(|v| theme.scheme_color(&v));
                        }
                        b"shade" | b"tint" | b"lumMod" | b"lumOff" | b"satMod" | b"satOff"
                            if ref_slot != 0 =>
                        {
                            if let (Some(c), Some(v)) = (
                                ref_color,
                                attr(e, b"val").and_then(|v| v.parse::<f32>().ok()),
                            ) {
                                ref_color = Some(match name {
                                    b"shade" => apply_shade(c, v),
                                    b"tint" => apply_tint(c, v),
                                    _ => apply_hsl_mod(c, name, v),
                                });
                            }
                        }
                        b"headEnd" | b"tailEnd" => {
                            if parent != b"ln" || parse_line_end(e).kind == LineEndKind::Unknown {
                                partial = true;
                            }
                        }
                        b"effectLst" | b"effectDag" => partial = true,
                        b"prstDash" => {
                            if attr(e, b"val").as_deref().is_some_and(|v| v != "solid") {
                                partial = true;
                            }
                        }
                        b"bodyPr"
                            if attr(e, b"vert").as_deref().is_some_and(|v| v != "horz")
                                || attr(e, b"rot").as_deref().is_some_and(|v| v != "0")
                                || attr(e, b"numCol").as_deref().is_some_and(|v| v != "1") =>
                        {
                            partial = true
                        }
                        _ => {}
                    }
                }
                if matches!(ev, Event::Start(_)) {
                    stack.push(name.to_vec());
                }
            }
            Event::End(e) => {
                let name = e.local_name();
                let name = name.as_ref();
                if name == b"Fallback" {
                    in_fallback = false;
                }
                if !in_fallback && matches!(name, b"lnRef" | b"fillRef") {
                    if ref_idx > 0 {
                        let c = ref_color.map(|rgb| ShapeColor { rgb, alpha: 1. });
                        if ref_slot == 1 {
                            fill_ref = c.map(|c| (ref_idx, c));
                        } else if ref_slot == 2 {
                            line_ref = c.map(|c| (ref_idx, c));
                        }
                    }
                    ref_slot = 0;
                }
                stack.pop();
            }
            Event::Eof => break,
            _ => {}
        }
    }
    if anchors + inlines != 1
        || drawings != 1
        || shape_count != 1
        || !uri
        || (inlines == 0
            && usize::from(wrap_none) + usize::from(wrap_tb) + usize::from(square_side.is_some())
                != 1)
        || choices > 1
        || fallbacks > 1
        || choices != fallbacks
    {
        return None;
    }
    if !matches!(
        prst.as_str(),
        "rect"
            | "roundRect"
            | "ellipse"
            | "triangle"
            | "rightArrow"
            | "star5"
            | "line"
            | "straightConnector1"
    ) {
        return None;
    }
    let mut shapes = parse_drawing_shapes(raw, styles, theme, media, links, inlines == 1);
    if shapes.len() != 1 {
        return None;
    }
    let mut sh = shapes.pop()?;
    if ![sh.w, sh.h, sh.off_h, sh.off_v, sh.rotation]
        .iter()
        .all(|x| x.is_finite() && x.abs() < 20000.)
        || sh.w < 0.
        || sh.h < 0.
        || (sh.w == 0. && sh.h == 0.)
        || (!matches!(prst.as_str(), "line" | "straightConnector1") && (sh.w == 0. || sh.h == 0.))
    {
        return None;
    }
    if inlines == 0
        && (!matches!(
            sh.from_h,
            AnchorFrom::Page | AnchorFrom::Margin | AnchorFrom::Column
        ) || !matches!(
            sh.from_v,
            AnchorFrom::Page | AnchorFrom::Margin | AnchorFrom::Paragraph
        ))
    {
        return None;
    }
    sh.kind = match prst.as_str() {
        "ellipse" => HeaderShapeKind::Ellipse,
        "roundRect" => HeaderShapeKind::RoundRect,
        "triangle" => HeaderShapeKind::Triangle,
        "rightArrow" => HeaderShapeKind::RightArrow,
        "star5" => HeaderShapeKind::Star5,
        "line" | "straightConnector1" => HeaderShapeKind::Line,
        _ => HeaderShapeKind::Rect,
    };
    // References are approximate until theme format styles are interpreted.
    if let Some((_, c)) = fill_ref.filter(|_| !fill_direct) {
        sh.fill = Some(c);
        partial = true;
    }
    if let Some((idx, c)) = line_ref.filter(|_| !line_direct) {
        sh.stroke = Some(c);
        sh.stroke_w = 1. + 0.5 * (idx.clamp(1, 3) - 1) as f32;
        partial = true;
    }
    if sh.rotation != 0. && !sh.text.is_empty() {
        partial = true;
    }
    if sh.kind == HeaderShapeKind::Ellipse && !sh.text.is_empty() {
        let k = (1. - std::f32::consts::FRAC_1_SQRT_2) * 0.5;
        sh.insets[0] += sh.w * k;
        sh.insets[2] += sh.w * k;
        sh.insets[1] += sh.h * k;
        sh.insets[3] += sh.h * k;
    }
    if sh.kind == HeaderShapeKind::RightArrow && !sh.text.is_empty() {
        sh.insets[2] += sh.w.min(sh.h) * 0.5;
        sh.insets[1] += sh.h * 0.25;
        sh.insets[3] += sh.h * 0.25;
    }
    if matches!(
        sh.kind,
        HeaderShapeKind::RightArrow | HeaderShapeKind::Star5
    ) {
        partial = true;
    }
    if wrap_tb || square_side.is_some() {
        // Page-relative, non-rotated body shapes have a stable exclusion region.
        // More complex relative origins/transforms are not silently approximated.
        if !wrap_dist_valid
            || inlines != 0
            || sh.behind
            || sh.from_v != AnchorFrom::Page
            || sh.align_v.is_some()
            || sh.rotation != 0.
            || sh.h <= 0.
            || sh.effect.iter().any(|x| !x.is_finite() || *x < 0.)
        {
            return None;
        }
        if wrap_tb {
            sh.wrap_top_bottom = Some([wrap_dist[1], wrap_dist[3]]);
        }
        if let Some(side) = square_side {
            if sh.from_h != AnchorFrom::Page || sh.align_h.is_some() || sh.w <= 0. {
                return None;
            }
            sh.wrap_square = Some(SquareWrap {
                distance: wrap_dist,
                side,
            });
        }
    }
    sh.anchor_para = 0;
    if sh.fill.is_none() && sh.stroke.is_none() && sh.text.is_empty() {
        return None;
    }
    if inlines == 1 && (sh.w <= 0. || sh.h <= 0.) {
        return None;
    }
    let mut effect = sh.effect;
    if effect
        .iter()
        .any(|x| !x.is_finite() || !(0.0..=20000.).contains(x))
    {
        partial = true;
        effect = [0.; 4];
    }
    let inline = (inlines == 1).then_some(((sh.w, sh.h), effect));
    if inline.is_some() {
        sh.from_h = AnchorFrom::Page;
        sh.from_v = AnchorFrom::Page;
        sh.off_h = 0.0;
        sh.off_v = 0.0;
        sh.align_h = None;
        sh.align_v = None;
    }
    Some(NativeShape {
        shapes: vec![sh],
        partial: usize::from(partial),
        inline,
    })
}

/// Flat, unrotated WPG groups. Map the actual child coordinate system into
/// the anchor's displayed extent without flattening text into the body flow.
fn parse_group(
    raw: &str,
    styles: &StyleTable,
    theme: &Theme,
    media: &HashMap<String, usize>,
    links: &HashMap<String, String>,
) -> Option<NativeShape> {
    const WPG: &str = "http://schemas.microsoft.com/office/word/2010/wordprocessingGroup";
    if raw.len() > 512 * 1024 || !raw.contains(WPG) {
        return None;
    }
    let mut r = reader(raw);
    let mut stack: Vec<Vec<u8>> = Vec::new();
    let mut children = Vec::new();
    let (mut hfrom, mut vfrom) = (String::new(), String::new());
    let (mut hoff, mut voff) = (None, None);
    let (mut outer, mut ch_off, mut ch_ext) = (None, None, None);
    let mut effect = [0.; 4];
    let (mut uri, mut wrap, mut behind) = (false, false, false);
    let mut z_order = 0;
    let (mut choices, mut fallback, mut anchors, mut groups) = (0, 0, 0, 0);
    let mut in_fallback = false;
    let mut inlines = 0;
    let pair = |e: &BytesStart<'_>, a: &[u8], b: &[u8]| -> Option<(f32, f32)> {
        let x = attr(e, a)?.parse::<f32>().ok()?;
        let y = attr(e, b)?.parse::<f32>().ok()?;
        [x, y]
            .iter()
            .all(|v| v.is_finite() && v.abs() < 1e9)
            .then_some((x, y))
    };
    loop {
        let pos = r.buffer_position() as usize;
        let ev = r.read_event().ok()?;
        match ev {
            Event::Start(ref e) | Event::Empty(ref e) => {
                let name = e.local_name();
                let name = name.as_ref();
                let parent = stack.last().map(Vec::as_slice).unwrap_or(b"");
                if name == b"Fallback" {
                    in_fallback = true;
                    fallback += 1;
                }
                if !in_fallback {
                    if parent == b"wgp"
                        && !matches!(name, b"wsp" | b"cNvPr" | b"cNvGrpSpPr" | b"grpSpPr")
                    {
                        return None;
                    }
                    match name {
                        b"Choice" => {
                            choices += 1;
                            if attr(e, b"Requires").as_deref() != Some("wpg") {
                                return None;
                            }
                        }
                        b"anchor" => {
                            anchors += 1;
                            behind = attr(e, b"behindDoc")
                                .as_deref()
                                .is_some_and(|v| matches!(v, "1" | "true"));
                            z_order = attr(e, b"relativeHeight")
                                .and_then(|v| v.parse::<u32>().ok())
                                .unwrap_or(0);
                            if attr(e, b"simplePos")
                                .as_deref()
                                .is_some_and(|s| s != "0" && s != "false")
                            {
                                return None;
                            }
                        }
                        b"positionH" => hfrom = attr(e, b"relativeFrom")?,
                        b"positionV" => vfrom = attr(e, b"relativeFrom")?,
                        b"posOffset" => {
                            let v = r.read_text(e.name()).ok()?.parse::<f32>().ok()?;
                            if !v.is_finite() || v.abs() > 1e9 {
                                return None;
                            }
                            if parent == b"positionH" {
                                hoff = Some(v);
                            } else if parent == b"positionV" {
                                voff = Some(v);
                            }
                            continue;
                        }
                        b"align" => return None,
                        b"extent" if matches!(parent, b"anchor" | b"inline") => {
                            outer = pair(e, b"cx", b"cy")
                        }
                        b"effectExtent" if matches!(parent, b"anchor" | b"inline") => {
                            for (i, key) in [b"l", b"t", b"r", b"b"].into_iter().enumerate() {
                                effect[i] = attr(e, key)
                                    .and_then(|v| v.parse::<f32>().ok())
                                    .unwrap_or(0.)
                                    / 12700.;
                            }
                            if effect
                                .iter()
                                .any(|x| !x.is_finite() || !(0.0..=20000.).contains(x))
                            {
                                return None;
                            }
                        }
                        b"wrapNone" => wrap = true,
                        b"inline" => {
                            inlines += 1;
                            hfrom = "page".into();
                            vfrom = "page".into();
                            hoff = Some(0.);
                            voff = Some(0.);
                        }
                        b"wrapSquare" | b"wrapTight" | b"wrapThrough" | b"wrapTopAndBottom" => {
                            return None
                        }
                        b"graphicData" => uri = attr(e, b"uri").as_deref() == Some(WPG),
                        b"wgp" => {
                            groups += 1;
                            if groups != 1 {
                                return None;
                            }
                        }
                        b"xfrm" if parent == b"grpSpPr" => {
                            if [b"rot".as_slice(), b"flipH", b"flipV"].iter().any(|a| {
                                attr(e, a)
                                    .as_deref()
                                    .is_some_and(|s| !matches!(s, "0" | "false"))
                            }) {
                                return None;
                            }
                        }
                        b"off" if parent == b"xfrm" => {
                            if pair(e, b"x", b"y")? != (0., 0.) {
                                return None;
                            }
                        }
                        b"chOff" => ch_off = pair(e, b"x", b"y"),
                        b"chExt" => ch_ext = pair(e, b"cx", b"cy"),
                        b"wsp" if parent == b"wgp" && matches!(ev, Event::Start(_)) => {
                            r.read_to_end(e.name()).ok()?;
                            let end = r.buffer_position() as usize;
                            children.push(&raw[pos..end]);
                            if children.len() > 32 {
                                return None;
                            }
                            continue;
                        }
                        b"pic" | b"grpSp" | b"object" | b"tbl" => return None,
                        _ => {}
                    }
                }
                if matches!(ev, Event::Start(_)) {
                    stack.push(name.to_vec());
                }
            }
            Event::End(e) => {
                if e.local_name().as_ref() == b"Fallback" {
                    in_fallback = false;
                }
                stack.pop();
            }
            Event::Eof => break,
            _ => {}
        }
    }
    if anchors + inlines != 1
        || groups != 1
        || !uri
        || (inlines == 0 && !wrap)
        || children.is_empty()
        || choices > 1
        || choices != fallback
    {
        return None;
    }
    if !matches!(hfrom.as_str(), "page" | "margin" | "column")
        || !matches!(vfrom.as_str(), "page" | "margin" | "paragraph")
    {
        return None;
    }
    let (ow, oh) = outer?;
    let (cx, cy) = ch_off?;
    let (cw, ch) = ch_ext?;
    if ow <= 0. || oh <= 0. || cw <= 0. || ch <= 0. {
        return None;
    }
    let (sx, sy) = (ow / cw, oh / ch);
    if !(0.01..=100.).contains(&sx) || !(0.01..=100.).contains(&sy) {
        return None;
    }
    let mut result = Vec::new();
    let mut partial = 0;
    let (hoff, voff) = (hoff?, voff?);
    for child in children {
        let mut r = reader(child);
        let mut stack: Vec<Vec<u8>> = Vec::new();
        let (mut off, mut ext) = (None, None);
        loop {
            let ev = r.read_event().ok()?;
            match ev {
                Event::Start(ref e) | Event::Empty(ref e) => {
                    let name = e.local_name();
                    let name = name.as_ref();
                    if stack.last().is_some_and(|n| n == b"xfrm") {
                        if name == b"off" {
                            off = pair(e, b"x", b"y");
                        } else if name == b"ext" {
                            ext = pair(e, b"cx", b"cy");
                        }
                    }
                    if matches!(ev, Event::Start(_)) {
                        stack.push(name.to_vec());
                    }
                }
                Event::End(_) => {
                    stack.pop();
                }
                Event::Eof => break,
                _ => {}
            }
        }
        let (x, y) = off?;
        let (w, h) = ext?;
        let (x, y, w, h) = (hoff + (x - cx) * sx, voff + (y - cy) * sy, w * sx, h * sy);
        if w <= 0. || h < 0. || [x, y, w, h].iter().any(|v| !v.is_finite() || v.abs() > 2e8) {
            return None;
        }
        let synthetic = format!(
            r#"<w:drawing><wp:anchor simplePos="0" relativeHeight="{z_order}" behindDoc="{}"><wp:positionH relativeFrom="{}"><wp:posOffset>{x:.0}</wp:posOffset></wp:positionH><wp:positionV relativeFrom="{}"><wp:posOffset>{y:.0}</wp:posOffset></wp:positionV><wp:extent cx="{w:.0}" cy="{h:.0}"/><wp:wrapNone/><a:graphic><a:graphicData uri="{WPS}">{child}</a:graphicData></a:graphic></wp:anchor></w:drawing>"#,
            usize::from(behind),
            hfrom,
            vfrom
        );
        let mut parsed = parse_shape(&synthetic, styles, theme, media, links)?;
        partial +=
            usize::from(parsed.partial > 0 || (sx - 1.).abs() > 0.001 || (sy - 1.).abs() > 0.001);
        result.push(parsed.shapes.pop()?);
    }
    Some(NativeShape {
        shapes: result,
        partial,
        inline: (inlines == 1).then_some(((ow / 12700., oh / 12700.), effect)),
    })
}

/// Top-level run-level shapes only. Unrecognized markup remains untouched.
pub(crate) type Selection<'a> = (Cow<'a, str>, Vec<HeaderShape>, usize, Vec<InlineSlot>);
#[cfg(test)]
pub(crate) fn select<'a>(
    xml: &'a str,
    styles: &StyleTable,
    theme: &Theme,
    media: &HashMap<String, usize>,
    links: &HashMap<String, String>,
) -> Selection<'a> {
    let Ok(checked) = crate::xml::ValidatedXml::new(xml) else {
        return (xml.into(), Vec::new(), 1, Vec::new());
    };
    select_validated(checked, styles, theme, media, links, true)
}

pub(crate) fn select_validated<'a>(
    checked: crate::xml::ValidatedXml<'a>,
    styles: &StyleTable,
    theme: &Theme,
    media: &HashMap<String, usize>,
    links: &HashMap<String, String>,
    margin_lane_allowed: bool,
) -> Selection<'a> {
    let xml = checked.text();
    if (!xml.contains(WPS) && !xml.contains("wordprocessingGroup")) || xml.contains(MARKER) {
        return (xml.into(), Vec::new(), 0, Vec::new());
    }
    let lane_page = if margin_lane_allowed
        && xml.contains("wordprocessingGroup")
        && xml.contains("pctPosHOffset")
        && xml.contains("wrapSquare")
    {
        margin_lane::page(checked)
    } else {
        None
    };
    let (mut r, prefix) = checked.ns_reader_for_ranges();
    let mut depth = 0usize;
    let mut body = None;
    let mut tables = 0usize;
    let mut parents: Vec<bool> = Vec::new();
    let mut candidate = None;
    let mut cuts = Vec::new();
    let mut shapes = Vec::new();
    let mut partial = 0;
    // All selected shapes of a paragraph are committed together. An unsupported
    // textbox could reset the legacy paragraph reader, so never remove its peers
    // unless we can also handle it (and retain the old result instead).
    let mut para: Option<(usize, usize, usize, usize, bool)> = None;
    loop {
        let pos = prefix + r.buffer_position() as usize;
        let Ok((ns, ev)) = r.read_resolved_event() else {
            return (xml.into(), Vec::new(), 0, Vec::new());
        };
        let is_w = matches!(&ns,ResolveResult::Bound(n) if n.as_ref()==W);
        let is_mc = matches!(&ns,ResolveResult::Bound(n) if n.as_ref()==MC);
        if let Some((_, _, ok)) = candidate.as_mut() {
            let q = match &ev {
                Event::Start(e) | Event::Empty(e) => Some(e.name()),
                Event::End(e) => Some(e.name()),
                _ => None,
            };
            if let Some(q) = q {
                *ok &= margin_lane::namespace_ok(&ns, q.as_ref());
            }
        }
        match ev {
            Event::Start(e) => {
                let name = e.local_name();
                let name = name.as_ref();
                if is_w && name == b"body" {
                    body = Some(depth);
                }
                if is_w && name == b"tbl" {
                    tables += 1;
                }
                if is_w && name == b"p" && body.is_some() && tables == 0 && para.is_none() {
                    para = Some((depth, cuts.len(), shapes.len(), partial, false));
                }
                if candidate.is_none()
                    && para.is_some()
                    && tables == 0
                    && parents.last().copied().unwrap_or(false)
                    && ((is_mc && name == b"AlternateContent")
                        || (is_w && matches!(name, b"drawing" | b"pict")))
                {
                    candidate = Some((depth, pos, true));
                }
                parents.push(is_w && name == b"r");
                depth += 1;
            }
            Event::End(e) => {
                depth = depth.saturating_sub(1);
                parents.pop();
                let name = e.local_name();
                let name = name.as_ref();
                if is_w && name == b"tbl" {
                    tables = tables.saturating_sub(1);
                }
                if is_w && name == b"body" {
                    body = None;
                }
                if candidate.is_some_and(|(d, _, _)| d == depth) {
                    let (_, start, lane_ns_ok) = candidate.take().unwrap();
                    let end = prefix + r.buffer_position() as usize;
                    let raw = &xml[start..end];
                    let parsed = parse_shape(raw, styles, theme, media, links)
                        .or_else(|| parse_group(raw, styles, theme, media, links))
                        .or_else(|| {
                            if !lane_ns_ok {
                                return None;
                            }
                            let norm = margin_lane::normalize(raw, lane_page?)?;
                            let mut native = parse_group(&norm.xml, styles, theme, media, links)?;
                            norm.verify(&native.shapes)?;
                            // Cached result and grouping are preserved, but no
                            // claim to general square-wrap/dynamic formatting.
                            native.partial += 1;
                            Some(native)
                        });
                    if let Some(mut native) =
                        parsed.filter(|n| shapes.len() + n.shapes.len() <= 256)
                    {
                        let first = shapes.len();
                        shapes.append(&mut native.shapes);
                        cuts.push((start, end, first, shapes.len(), native.inline));
                        partial += native.partial;
                    } else if let Some(p) = para.as_mut().filter(|_| {
                        raw.contains(WPS)
                            || raw.contains("wordprocessingGroup")
                            || raw.contains("txbxContent")
                    }) {
                        p.4 = true;
                    }
                }
                if para.is_some_and(|(d, _, _, _, _)| d == depth) && is_w && name == b"p" {
                    let (_, k, n, p, bad) = para.take().unwrap();
                    if bad {
                        cuts.truncate(k);
                        shapes.truncate(n);
                        partial = p;
                    }
                }
            }
            Event::Eof => break,
            _ => {}
        }
    }
    if cuts.is_empty() {
        return (xml.into(), shapes, partial, Vec::new());
    }
    let mut out = String::with_capacity(xml.len());
    let mut prev = 0;
    let mut slots = Vec::new();
    for (start, end, first, last, inline) in cuts {
        out.push_str(&xml[prev..start]);
        if let Some(((w, h), effect)) = inline {
            let (cx, cy) = (
                (w + effect[0] + effect[2]) * 12700.,
                (h + effect[1] + effect[3]) * 12700.,
            );
            out.push_str(&format!(r#"<w:drawing><wp:inline xmlns:wp="http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing"><wp:extent cx="{cx:.0}" cy="{cy:.0}"/><a:blip xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" r:embed="{MARKER}{first}"/></wp:inline></w:drawing>"#));
            slots.push(InlineSlot {
                first,
                last,
                extent: (w, h),
                effect,
            });
        } else {
            for id in first..last {
                out.push_str(&format!("<w:bookmarkStart w:name=\"{MARKER}{id}\"/>"));
            }
        }
        prev = end;
    }
    out.push_str(&xml[prev..]);
    (out.into(), shapes, partial, slots)
}

#[cfg(test)]
mod tests {
    use super::*;
    const NS: &str = r#"xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main" xmlns:wp="http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:wps="http://schemas.microsoft.com/office/word/2010/wordprocessingShape" xmlns:mc="http://schemas.openxmlformats.org/markup-compatibility/2006" xmlns:wpg="http://schemas.microsoft.com/office/word/2010/wordprocessingGroup""#;
    fn child(x: i32, text: &str) -> String {
        format!(
            r#"<wps:wsp><wps:spPr><a:xfrm><a:off x="{x}" y="0"/><a:ext cx="1270000" cy="635000"/></a:xfrm><a:prstGeom prst="rect"/><a:solidFill><a:srgbClr val="FF0000"/></a:solidFill><a:ln><a:noFill/></a:ln></wps:spPr><wps:txbx><w:txbxContent><w:p><w:r><w:t>{text}</w:t></w:r></w:p></w:txbxContent></wps:txbx><wps:bodyPr/></wps:wsp>"#
        )
    }
    fn alternate(kind: &str, markup: &str, cx: i32) -> String {
        let uri = if kind == "wps" {
            WPS
        } else {
            "http://schemas.microsoft.com/office/word/2010/wordprocessingGroup"
        };
        format!(
            r#"<w:r><mc:AlternateContent><mc:Choice Requires="{kind}"><w:drawing><wp:anchor simplePos="0"><wp:positionH relativeFrom="column"><wp:posOffset>127000</wp:posOffset></wp:positionH><wp:positionV relativeFrom="paragraph"><wp:posOffset>254000</wp:posOffset></wp:positionV><wp:extent cx="{cx}" cy="635000"/><wp:wrapNone/><a:graphic><a:graphicData uri="{uri}">{markup}</a:graphicData></a:graphic></wp:anchor></w:drawing></mc:Choice><mc:Fallback><w:pict><w:txbxContent><w:p><w:r><w:t>fallback only</w:t></w:r></w:p></w:txbxContent></w:pict></mc:Fallback></mc:AlternateContent></w:r>"#
        )
    }
    fn docxml(markup: &str) -> String {
        format!(r#"<w:document {NS}><w:body><w:p>{markup}</w:p></w:body></w:document>"#)
    }
    #[test]
    fn selects_once_and_preserves_text() {
        let x = docxml(&alternate("wps", &child(0, "primary"), 1270000));
        let t = Theme::default();
        let st = StyleTable::default();
        let m = HashMap::new();
        let l = HashMap::new();
        let (selected, s, p, _) = select(&x, &st, &t, &m, &l);
        assert_eq!((s.len(), p), (1, 0));
        assert!(selected.contains(MARKER));
        assert!(!selected.contains("fallback only"));
        assert!(matches!(&s[0].text[0],Block::Para(p) if p.text()=="primary"));
        let bom = format!("\u{feff}{x}");
        let (with_bom, shapes, partial, _) = select(&bom, &st, &t, &m, &l);
        assert_eq!((shapes.len(), partial), (1, 0));
        assert_eq!(with_bom.as_ref(), format!("\u{feff}{selected}"));
        assert!(crate::xml::ValidatedXml::new(&with_bom).is_ok());
    }
    #[test]
    fn native_inline_slot_preserves_visual_extent_and_primary_branch() {
        let markup = format!(
            r#"<w:r><w:t>before </w:t><w:drawing><wp:inline><wp:extent cx="1270000" cy="635000"/><wp:effectExtent l="12700" t="25400" r="38100" b="50800"/><a:graphic><a:graphicData uri="{WPS}">{}</a:graphicData></a:graphic></wp:inline></w:drawing><w:t> after</w:t></w:r>"#,
            child(0, "primary")
        );
        let x = docxml(&markup);
        let (selected, shapes, partial, slots) = select(
            &x,
            &StyleTable::default(),
            &Theme::default(),
            &HashMap::new(),
            &HashMap::new(),
        );
        assert_eq!((shapes.len(), partial, slots.len()), (1, 0, 1));
        assert_eq!(slots[0].extent, (100., 50.));
        assert_eq!(slots[0].effect, [1., 2., 3., 4.]);
        assert_eq!((shapes[0].w, shapes[0].h), (100., 50.));
        assert!(selected.contains(r#"cx="1320800" cy="711200""#));
        assert_eq!(selected.matches(MARKER).count(), 1);
        assert!(selected.contains("before ") && selected.contains(" after"));
        assert!(!selected.contains("primary"));
        assert!(matches!(&shapes[0].text[0],Block::Para(p) if p.text()=="primary"));
    }

    #[test]
    fn straight_connectors_accept_zero_dimension_and_preserve_ends() {
        for (cx, cy) in [(1270000, 0), (0, 635000)] {
            let markup = format!(
                r#"<w:r><w:drawing><wp:anchor simplePos="0"><wp:positionH relativeFrom="page"><wp:posOffset>0</wp:posOffset></wp:positionH><wp:positionV relativeFrom="page"><wp:posOffset>0</wp:posOffset></wp:positionV><wp:extent cx="{cx}" cy="{cy}"/><wp:wrapNone/><a:graphic><a:graphicData uri="{WPS}"><wps:wsp><wps:spPr><a:prstGeom prst="straightConnector1"/><a:ln w="38100"><a:solidFill><a:srgbClr val="804020"><a:alpha val="50000"/></a:srgbClr></a:solidFill><a:headEnd type="triangle" w="sm" len="lg"/><a:tailEnd type="oval"/></a:ln></wps:spPr></wps:wsp></a:graphicData></a:graphic></wp:anchor></w:drawing></w:r>"#
            );
            let x = docxml(&markup);
            let (selected, shapes, partial, _) = select(
                &x,
                &StyleTable::default(),
                &Theme::default(),
                &HashMap::new(),
                &HashMap::new(),
            );
            assert_eq!((shapes.len(), partial), (1, 0));
            assert!(selected.contains(MARKER));
            let sh = &shapes[0];
            assert_eq!(sh.kind, HeaderShapeKind::Line);
            assert_eq!((sh.w, sh.h), (cx as f32 / 12700., cy as f32 / 12700.));
            assert_eq!(sh.head_end.kind, LineEndKind::Triangle);
            assert_eq!((sh.head_end.width, sh.head_end.length), (2., 5.));
            assert_eq!(sh.tail_end.kind, LineEndKind::Oval);
            assert_eq!(sh.stroke.unwrap().alpha, 0.5);
            let bad = x.replace("triangle", "unrecognized");
            let (_, _, partial, _) = select(
                &bad,
                &StyleTable::default(),
                &Theme::default(),
                &HashMap::new(),
                &HashMap::new(),
            );
            assert_eq!(partial, 1);
        }
    }

    #[test]
    fn group_child_coordinates_and_atomic_unknown() {
        let g = format!(
            r#"<wpg:wgp><wpg:cNvGrpSpPr/><wpg:grpSpPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="2540000" cy="635000"/><a:chOff x="0" y="0"/><a:chExt cx="2540000" cy="635000"/></a:xfrm></wpg:grpSpPr>{}{}</wpg:wgp>"#,
            child(0, "first"),
            child(1270000, "second")
        );
        let x = docxml(&alternate("wpg", &g, 2540000));
        let t = Theme::default();
        let st = StyleTable::default();
        let m = HashMap::new();
        let l = HashMap::new();
        let (selected, s, p, _) = select(&x, &st, &t, &m, &l);
        assert_eq!((s.len(), p), (2, 0));
        assert!((s[0].off_h - 10.).abs() < 0.01);
        assert!((s[1].off_h - 110.).abs() < 0.01);
        assert_eq!(selected.matches(MARKER).count(), 2);
        let missing = alternate(
            "wps",
            &child(0, "unknown").replace("rect", "hexagon"),
            1270000,
        );
        let mixed = docxml(&(alternate("wps", &child(0, "valid"), 1270000) + &missing));
        let (unchanged, s, _, _) = select(&mixed, &st, &t, &m, &l);
        assert!(s.is_empty());
        assert_eq!(unchanged, mixed);
    }
    fn margin_lane_xml() -> String {
        let second = child(0, "cached beta").replace(r#"y="0""#, r#"y="635000""#);
        let first=child(0,"cached alpha").replace("<w:p><w:r><w:t>cached alpha</w:t></w:r></w:p>","<w:sdt><w:sdtPr><w:id w:val='31'/><w:text/></w:sdtPr><w:sdtContent><w:p><w:r><w:t>cached alpha</w:t></w:r></w:p></w:sdtContent></w:sdt>");
        let g = format!(
            r#"<wpg:wgp><wpg:cNvGrpSpPr/><wpg:grpSpPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="1270000" cy="1270000"/><a:chOff x="0" y="0"/><a:chExt cx="1270000" cy="1270000"/></a:xfrm></wpg:grpSpPr>{first}{second}</wpg:wgp>"#
        );
        let raw=alternate("wpg",&g,1270000)
            .replace(r#"<wp:positionH relativeFrom="column"><wp:posOffset>127000</wp:posOffset></wp:positionH>"#,r#"<mc:AlternateContent><mc:Choice Requires="wp14"><wp:positionH relativeFrom="page"><wp14:pctPosHOffset>5900</wp14:pctPosHOffset></wp:positionH></mc:Choice><mc:Fallback><wp:positionH relativeFrom="page"><wp:posOffset>458470</wp:posOffset></wp:positionH></mc:Fallback></mc:AlternateContent>"#)
            .replace(r#"<wp:positionV relativeFrom="paragraph"><wp:posOffset>254000</wp:posOffset></wp:positionV>"#,r#"<wp:positionV relativeFrom="margin"><wp:align>top</wp:align></wp:positionV>"#)
            .replace(r#"<wp:extent cx="1270000" cy="635000"/>"#,r#"<wp:extent cx="1270000" cy="1270000"/>"#)
            .replace("<wp:wrapNone/>",r#"<wp:wrapSquare wrapText="bothSides"/>"#);
        docxml(&raw).replace("<w:document ",r#"<w:document xmlns:wp14="http://schemas.microsoft.com/office/word/2010/wordprocessingDrawing" "#)
            .replace("</w:body>",r#"<w:sectPr><w:pgSz w:w="12240" w:h="15840"/><w:pgMar w:top="1080" w:right="720" w:bottom="1080" w:left="4752" w:gutter="0"/><w:cols w:num="1"/></w:sectPr></w:body>"#)
    }
    #[test]
    fn margin_lane_moves_cached_children_and_removes_fallback_only_when_safe() {
        let xml = margin_lane_xml();
        let st = StyleTable::default();
        let theme = Theme::default();
        let media = HashMap::new();
        let links = HashMap::new();
        let (selected, shapes, partial, slots) = select(&xml, &st, &theme, &media, &links);
        assert_eq!(shapes.len(), 2);
        assert!(partial > 0 && slots.is_empty());
        assert_eq!(selected.matches(MARKER).count(), 2);
        assert!(!selected.contains("fallback only") && !selected.contains("cached alpha"));
        for (i, sh) in shapes.iter().enumerate() {
            assert_eq!(sh.from_h, AnchorFrom::Page);
            assert_eq!(sh.from_v, AnchorFrom::Margin);
            assert!((sh.off_h - 36.108).abs() < 0.01);
            assert!((sh.off_v - i as f32 * 50.).abs() < 0.01);
            assert!(sh.wrap_square.is_none());
        }
        assert!(matches!(&shapes[0].text[0],Block::Para(p) if p.text()=="cached alpha"));
        assert!(matches!(&shapes[1].text[0],Block::Para(p) if p.text()=="cached beta"));
        for bad in [
            xml.replace("458470", "800000"),
            xml.replace(r#"w:left="4752""#, r#"w:left="1440""#),
            xml.replace(r#"w:gutter="0""#, r#"w:gutter="100""#),
            xml.replace(r#"w:num="1""#, r#"w:num="2""#),
            xml.replace(">top</wp:align>", ">bottom</wp:align>"),
            xml.replace(
                "http://schemas.microsoft.com/office/word/2010/wordprocessingDrawing",
                "urn:invalid-wp14",
            ),
            xml.replace("<w:sectPr>", "<w:sectPr/><w:sectPr>"),
            xml.replace("</w:sectPr></w:body>", "</w:sectPr><w:p/></w:body>"),
        ] {
            let (selected, shapes, _, _) = select(&bad, &st, &theme, &media, &links);
            assert!(shapes.is_empty(), "{bad}");
            assert_eq!(selected, bad);
        }
        let checked = crate::xml::ValidatedXml::new(&xml).unwrap();
        let (selected, shapes, _, _) =
            select_validated(checked, &st, &theme, &media, &links, false);
        assert!(shapes.is_empty());
        assert_eq!(selected, xml);
    }
}
