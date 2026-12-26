//! Verified page-margin sidebar groups only. A group outside the body strip
//! has no square-wrap effect; normalize that specific position/shape choice
//! into the existing flat native group parser. Never generalize body wrap.
use super::*;
use quick_xml::Reader as XmlReader;
const WP: &[u8] = b"http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing";
const WP14: &[u8] = b"http://schemas.microsoft.com/office/word/2010/wordprocessingDrawing";
const WPG: &[u8] = b"http://schemas.microsoft.com/office/word/2010/wordprocessingGroup";
const A: &[u8] = b"http://schemas.openxmlformats.org/drawingml/2006/main";
const EMU_PT: i64 = 12700;

#[derive(Clone, Copy)]
pub(super) struct Page {
    width: i64,
    height: i64,
    left: i64,
    right: i64,
    top: i64,
}
fn number(e: &BytesStart<'_>, key: &[u8]) -> Option<i64> {
    for a in e.attributes().with_checks(true) {
        let a = a.ok()?;
        if a.key.as_ref() == key {
            return std::str::from_utf8(a.value.as_ref())
                .ok()?
                .trim()
                .parse()
                .ok();
        }
    }
    None
}
fn value(e: &BytesStart<'_>, key: &[u8]) -> Option<String> {
    for a in e.attributes().with_checks(true) {
        let a = a.ok()?;
        if a.key.as_ref() == key {
            return Some(std::str::from_utf8(a.value.as_ref()).ok()?.to_owned());
        }
    }
    None
}
/// Any standard-prefixed tag consumed by the existing group reader must have
/// its actual OOXML namespace, including nested position choices.
pub(super) fn namespace_ok(ns: &ResolveResult<'_>, name: &[u8]) -> bool {
    let Some(p) = name.split(|c| *c == b':').next() else {
        return false;
    };
    if !name.contains(&b':') {
        return false;
    }
    let want = match p {
        b"w" => W,
        b"mc" => MC,
        b"wp" => WP,
        b"wp14" => WP14,
        b"wpg" => WPG,
        b"wps" => WPS.as_bytes(),
        b"a" => A,
        b"w14" => b"http://schemas.microsoft.com/office/word/2010/wordml",
        b"w15" => b"http://schemas.microsoft.com/office/word/2012/wordml",
        b"v" => b"urn:schemas-microsoft-com:vml",
        b"o" => b"urn:schemas-microsoft-com:office:office",
        b"w10" => b"urn:schemas-microsoft-com:office:word",
        _ => return false,
    };
    matches!(ns,ResolveResult::Bound(n) if n.as_ref()==want)
}

/// Exactly one explicit final body section, ordinary portrait, no gutter or
/// multiple columns. No body tables (they may deliberately intrude in margins).
pub(super) fn page(checked: crate::xml::ValidatedXml<'_>) -> Option<Page> {
    let mut r = checked.ns_reader();
    let mut stack: Vec<bool> = Vec::new();
    // Store only the two real Word parent tags of interest.
    let mut parents: Vec<Vec<u8>> = Vec::new();
    let (mut sects, mut sz, mut mar, mut cols) = (0, None, None, false);
    loop {
        let (ns, ev) = r.read_resolved_event().ok()?;
        let word = matches!(ns,ResolveResult::Bound(n) if n.as_ref()==W);
        match ev {
            Event::Start(ref e) | Event::Empty(ref e) => {
                let q = e.local_name();
                let name = q.as_ref();
                let parent = parents.last().map(Vec::as_slice).unwrap_or(b"");
                let wp = stack.last().copied().unwrap_or(false);
                if word {
                    if wp && parent == b"body" && sects > 0 {
                        return None;
                    }
                    if matches!(name, b"sectPr" | b"pgSz" | b"pgMar" | b"cols")
                        && !e.name().as_ref().starts_with(b"w:")
                    {
                        return None;
                    }
                    match name {
                        b"sectPr" => {
                            sects += 1;
                            if sects != 1 || !wp || parent != b"body" {
                                return None;
                            }
                        }
                        b"pgSz" if wp && parent == b"sectPr" => {
                            if sz.is_some()
                                || value(e, b"w:orient").is_some_and(|v| v != "portrait")
                            {
                                return None;
                            }
                            sz = Some((number(e, b"w:w")?, number(e, b"w:h")?));
                        }
                        b"pgMar" if wp && parent == b"sectPr" => {
                            if mar.is_some() || value(e, b"w:gutter").is_some_and(|v| v != "0") {
                                return None;
                            }
                            mar = Some((
                                number(e, b"w:left")?,
                                number(e, b"w:right")?,
                                number(e, b"w:top")?,
                                number(e, b"w:bottom")?,
                            ));
                        }
                        b"cols" if wp && parent == b"sectPr" => {
                            if cols || value(e, b"w:num").is_some_and(|v| v != "1") {
                                return None;
                            }
                            cols = true;
                        }
                        b"col" if wp && parent == b"cols" => return None,
                        b"rtlGutter" | b"sectPrChange" | b"tbl" => return None,
                        _ => {}
                    }
                }
                if matches!(ev, Event::Start(_)) {
                    stack.push(word);
                    parents.push(name.to_vec());
                }
            }
            Event::End(_) => {
                stack.pop()?;
                parents.pop()?;
            }
            Event::Eof => break,
            _ => {}
        }
    }
    let (w, h) = sz?;
    let (l, r, t, b) = mar?;
    if sects != 1
        || !(1440..=31680).contains(&w)
        || !(1440..=31680).contains(&h)
        || [l, r, t, b].iter().any(|v| *v < 0 || *v > 31680)
        || l + r >= w
        || t + b >= h
    {
        return None;
    }
    Some(Page {
        width: w * 635,
        height: h * 635,
        left: l * 635,
        right: r * 635,
        top: t * 635,
    })
}
// Complete small MC subtree grammar, with no extra element or text content.
fn starts(r: &mut XmlReader<&[u8]>, name: &[u8]) -> Option<BytesStart<'static>> {
    loop {
        match r.read_event().ok()? {
            Event::Text(t) if t.as_ref().iter().all(u8::is_ascii_whitespace) => {}
            Event::Start(e) if e.name().as_ref() == name => return Some(e.into_owned()),
            _ => return None,
        }
    }
}
fn ends(r: &mut XmlReader<&[u8]>, name: &[u8]) -> Option<()> {
    loop {
        match r.read_event().ok()? {
            Event::Text(t) if t.as_ref().iter().all(u8::is_ascii_whitespace) => {}
            Event::End(e) if e.name().as_ref() == name => return Some(()),
            _ => return None,
        }
    }
}
fn attrs_exact(e: &BytesStart<'_>, wanted: &[(&[u8], &str)]) -> Option<()> {
    let mut seen = 0;
    for a in e.attributes().with_checks(true) {
        let a = a.ok()?;
        // Validated source namespace declarations have already been checked.
        if a.key.as_ref() == b"xmlns" || a.key.as_ref().starts_with(b"xmlns:") {
            continue;
        }
        let (_, v) = wanted.iter().find(|(k, _)| *k == a.key.as_ref())?;
        if a.value.as_ref() != v.as_bytes() {
            return None;
        }
        seen += 1;
    }
    (seen == wanted.len()).then_some(())
}
fn text_num(r: &mut XmlReader<&[u8]>, tag: &[u8]) -> Option<i64> {
    let e = starts(r, tag)?;
    attrs_exact(&e, &[])?;
    let Event::Text(t) = r.read_event().ok()? else {
        return None;
    };
    let n = std::str::from_utf8(t.as_ref()).ok()?.trim().parse().ok()?;
    ends(r, tag)?;
    Some(n)
}
fn horizontal(raw: &str, page: Page) -> Option<i64> {
    let mut r = XmlReader::from_str(raw);
    attrs_exact(&starts(&mut r, b"mc:AlternateContent")?, &[])?;
    attrs_exact(&starts(&mut r, b"mc:Choice")?, &[(b"Requires", "wp14")])?;
    attrs_exact(
        &starts(&mut r, b"wp:positionH")?,
        &[(b"relativeFrom", "page")],
    )?;
    let pct = text_num(&mut r, b"wp14:pctPosHOffset")?;
    if !(0..=100000).contains(&pct) {
        return None;
    }
    ends(&mut r, b"wp:positionH")?;
    ends(&mut r, b"mc:Choice")?;
    attrs_exact(&starts(&mut r, b"mc:Fallback")?, &[])?;
    attrs_exact(
        &starts(&mut r, b"wp:positionH")?,
        &[(b"relativeFrom", "page")],
    )?;
    let fallback = text_num(&mut r, b"wp:posOffset")?;
    ends(&mut r, b"wp:positionH")?;
    ends(&mut r, b"mc:Fallback")?;
    ends(&mut r, b"mc:AlternateContent")?;
    if !matches!(r.read_event().ok()?, Event::Eof) {
        return None;
    }
    let emu = (page.width.checked_mul(pct)?.checked_add(50000)?) / 100000;
    if !(0..=page.width).contains(&fallback) || (fallback - emu).abs() > 1270 {
        return None;
    }
    Some(emu)
}
fn vertical(raw: &str) -> Option<()> {
    let mut r = XmlReader::from_str(raw);
    attrs_exact(
        &starts(&mut r, b"wp:positionV")?,
        &[(b"relativeFrom", "margin")],
    )?;
    attrs_exact(&starts(&mut r, b"wp:align")?, &[])?;
    let Event::Text(t) = r.read_event().ok()? else {
        return None;
    };
    if t.as_ref() != b"top" {
        return None;
    }
    ends(&mut r, b"wp:align")?;
    ends(&mut r, b"wp:positionV")?;
    matches!(r.read_event().ok()?, Event::Eof).then_some(())
}

pub(super) struct Normalized {
    pub(super) xml: String,
    page: Page,
    left: bool,
    off: i64,
    width: i64,
    height: i64,
}
impl Normalized {
    /// Child coordinates must remain inside the confirmed group lane. Refuse
    /// rotations/flips and oversized children rather than clipping them.
    pub(super) fn verify(&self, shapes: &[HeaderShape]) -> Option<()> {
        for sh in shapes {
            if sh.from_h != AnchorFrom::Page
                || sh.from_v != AnchorFrom::Margin
                || sh.rotation != 0.
                || sh.flip_h
                || sh.flip_v
                || sh.align_h.is_some()
                || sh.align_v.is_some()
                || [sh.w, sh.h, sh.off_h, sh.off_v, sh.stroke_w]
                    .iter()
                    .any(|v| !v.is_finite())
                || sh.w <= 0.
                || sh.h <= 0.
                || sh.stroke_w < 0.
            {
                return None;
            }
            let (x, y, w, h, stroke) = (
                sh.off_h as f64 * EMU_PT as f64,
                sh.off_v as f64 * EMU_PT as f64,
                sh.w as f64 * EMU_PT as f64,
                sh.h as f64 * EMU_PT as f64,
                sh.stroke_w as f64 * EMU_PT as f64,
            );
            let tol = 1270.;
            if x < self.off as f64 - tol
                || x + w > (self.off + self.width) as f64 + tol
                || y < -tol
                || y + h > self.height as f64 + tol
            {
                return None;
            }
            if self.left {
                if x + w + stroke > self.page.left as f64 - EMU_PT as f64 {
                    return None;
                }
            } else if x - stroke < (self.page.width - self.page.right + EMU_PT) as f64 {
                return None;
            }
        }
        Some(())
    }
}

/// Rewrite only exact modern/legacy positional alternatives and an
/// out-of-body square-wrap anchor. The outer group MC branch is unchanged.
pub(super) fn normalize(raw: &str, page: Page) -> Option<Normalized> {
    if raw.len() > 512 * 1024 {
        return None;
    }
    let mut r = XmlReader::from_str(raw);
    let mut stack: Vec<Vec<u8>> = vec![];
    let mut cuts: Vec<(usize, usize, String)> = vec![];
    let (mut anchor, mut h, mut v, mut extent, mut wrap, mut distances, mut effect) =
        (0, None, false, None, false, None, None);
    loop {
        let pos = r.buffer_position() as usize;
        let ev = r.read_event().ok()?;
        match ev {
            Event::Start(ref e) | Event::Empty(ref e) => {
                let q = e.name();
                let tag = q.as_ref();
                let parent = stack.last().map(Vec::as_slice).unwrap_or(b"");
                if tag == b"wp:anchor" {
                    anchor += 1;
                    if anchor != 1
                        || value(e, b"behindDoc").is_some_and(|v| v != "0" && v != "false")
                        || value(e, b"simplePos").is_some_and(|v| v != "0" && v != "false")
                    {
                        return None;
                    }
                    let mut d = [0i64; 4];
                    for (i, k) in [b"distL".as_slice(), b"distT", b"distR", b"distB"]
                        .into_iter()
                        .enumerate()
                    {
                        d[i] = match value(e, k) {
                            Some(s) => s.parse().ok()?,
                            None => 0,
                        };
                        if !(0..=25_400_000).contains(&d[i]) {
                            return None;
                        }
                    }
                    distances = Some(d);
                }
                if parent == b"wp:anchor" {
                    match tag {
                        b"mc:AlternateContent" if matches!(ev, Event::Start(_)) => {
                            if h.is_some() {
                                return None;
                            }
                            r.read_to_end(e.name()).ok()?;
                            let end = r.buffer_position() as usize;
                            let off = horizontal(&raw[pos..end], page)?;
                            h = Some(off);
                            cuts.push((pos,end,format!("<wp:positionH relativeFrom=\"page\"><wp:posOffset>{off}</wp:posOffset></wp:positionH>")));
                            continue;
                        }
                        b"wp:positionH" => return None,
                        b"wp:positionV" if matches!(ev, Event::Start(_)) => {
                            if v {
                                return None;
                            }
                            r.read_to_end(e.name()).ok()?;
                            let end = r.buffer_position() as usize;
                            vertical(&raw[pos..end])?;
                            v = true;
                            cuts.push((pos,end,"<wp:positionV relativeFrom=\"margin\"><wp:posOffset>0</wp:posOffset></wp:positionV>".into()));
                            continue;
                        }
                        b"wp:extent" if matches!(ev, Event::Empty(_)) => {
                            if extent.is_some() {
                                return None;
                            }
                            extent = Some((number(e, b"cx")?, number(e, b"cy")?));
                        }
                        b"wp:effectExtent" if matches!(ev, Event::Empty(_)) => {
                            if effect.is_some() {
                                return None;
                            }
                            let fx = [
                                number(e, b"l")?,
                                number(e, b"t")?,
                                number(e, b"r")?,
                                number(e, b"b")?,
                            ];
                            if fx.iter().any(|v| !(0..=25_400_000).contains(v)) {
                                return None;
                            }
                            effect = Some(fx);
                        }
                        b"wp:wrapSquare" if matches!(ev, Event::Empty(_)) => {
                            if wrap {
                                return None;
                            }
                            attrs_exact(e, &[(b"wrapText", "bothSides")])?;
                            wrap = true;
                            cuts.push((pos, r.buffer_position() as usize, "<wp:wrapNone/>".into()));
                        }
                        b"mc:AlternateContent"
                        | b"wp:positionV"
                        | b"wp:extent"
                        | b"wp:effectExtent"
                        | b"wp:wrapSquare"
                        | b"wp:wrapNone"
                        | b"wp:wrapTight"
                        | b"wp:wrapThrough"
                        | b"wp:wrapTopAndBottom" => return None,
                        _ => {}
                    }
                }
                if matches!(ev, Event::Start(_)) {
                    stack.push(tag.to_vec());
                }
            }
            Event::End(_) => {
                stack.pop()?;
            }
            Event::Eof => break,
            _ => {}
        }
    }
    let (w, ht) = extent?;
    let off = h?;
    let [dl, _, dr, _] = distances?;
    let [fl, _, fr, fb] = effect.unwrap_or([0; 4]);
    if anchor != 1
        || !v
        || !wrap
        || w <= 0
        || w > page.width
        || ht <= 0
        || ht > page.height
        || off < 0
        || off + w > page.width
        || page.top + ht + fb > page.height
    {
        return None;
    }
    let left = off + w + fr + dr <= page.left - EMU_PT;
    let right = off - fl - dl >= page.width - page.right + EMU_PT;
    if !left && !right {
        return None;
    }
    let mut xml = String::with_capacity(raw.len());
    let mut previous = 0;
    for (start, end, replacement) in cuts {
        if start < previous {
            return None;
        }
        xml.push_str(&raw[previous..start]);
        xml.push_str(&replacement);
        previous = end;
    }
    xml.push_str(&raw[previous..]);
    Some(Normalized {
        xml,
        page,
        left,
        off,
        width: w,
        height: ht,
    })
}
