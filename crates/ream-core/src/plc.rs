//! Load-time resolution of placeholder content controls (`w:showingPlcHdr`).
//!
//! On open, Word resolves placeholder controls against the placeholder building-block
//! names registered under `<w:glossaryDocument>/<w:docParts>/<w:docPart>` in
//! `word/glossary/document.xml`:
//! - Only leaf `w:sdt` elements (those whose `w:sdtContent` contains no descendant
//!   `w:sdt`) participate; container controls keep their own wrapper and their inner
//!   leaf controls take part at their own story positions.
//! - A leaf control is eligible when `w:showingPlcHdr` is on (present and `w:val` not
//!   in `0`/`false`/`off`/`no`) and its `w:placeholder/w:docPart` name is non-empty and
//!   listed in the glossary's `w:docParts`.
//! - The first eligible leaf for a given `docPart` name seeds that placeholder's
//!   content (its full `w:sdtContent` children, preserving run properties and breaks)
//!   and keeps its own content. A later eligible leaf with the same `docPart` adopts a
//!   clone of the seed's content if and only if its current story content start is at
//!   or before the original content start of the last leaf control in the body.
//!
//! Rewriting `document.xml` before the regular parser runs keeps layout untouched.

use std::collections::{HashMap, HashSet};

use quick_xml::events::{BytesEnd, BytesStart, Event};
use quick_xml::Writer;

use crate::xml::{attr, unescape};

#[derive(Clone)]
struct El {
    start: BytesStart<'static>,
    children: Vec<Node>,
    self_closing: bool,
}

#[derive(Clone)]
enum Node {
    El(El),
    Ev(Event<'static>),
}

struct SdtInfo {
    /// Child-index path from `w:body` down to this leaf `w:sdt` element.
    path: Vec<usize>,
    orig_st: i64,
    orig_cp: i64,
    showing: bool,
    dp: Option<String>,
    is_block: bool,
}

fn tag_is(el: &El, name: &[u8]) -> bool {
    el.start.local_name().as_ref() == name
}

fn node_is(n: &Node, name: &[u8]) -> bool {
    matches!(n, Node::El(e) if tag_is(e, name))
}

fn child_el<'a>(el: &'a El, name: &[u8]) -> Option<&'a El> {
    el.children.iter().find_map(|n| match n {
        Node::El(e) if tag_is(e, name) => Some(e),
        _ => None,
    })
}

fn child_el_mut<'a>(el: &'a mut El, name: &[u8]) -> Option<&'a mut El> {
    el.children.iter_mut().find_map(|n| match n {
        Node::El(e) if tag_is(e, name) => Some(e),
        _ => None,
    })
}

/// Direct `docPartPr/w:name` values of `w:docPart` children inside `w:docParts`.
fn glossary_names(gxml: &str) -> HashSet<String> {
    let mut names = HashSet::new();
    let mut r = crate::xml::reader(gxml);
    let mut stack: Vec<Vec<u8>> = Vec::new();
    while let Ok(ev) = r.read_event() {
        let is_start = matches!(ev, Event::Start(_));
        let e = match ev {
            Event::End(_) => {
                stack.pop();
                continue;
            }
            Event::Eof => break,
            Event::Empty(e) | Event::Start(e) => e,
            _ => continue,
        };
        let local = e.local_name().as_ref().to_vec();
        if local == b"name"
            && stack.len() >= 3
            && stack[stack.len() - 3] == b"docParts"
            && stack[stack.len() - 2] == b"docPart"
            && stack[stack.len() - 1] == b"docPartPr"
        {
            if let Some(v) = attr(&e, b"val") {
                if !v.is_empty() {
                    names.insert(v);
                }
            }
        }
        if is_start {
            stack.push(local);
        }
    }
    names
}

fn parse_tree(xml: &str) -> Option<Vec<Node>> {
    let mut reader = crate::xml::reader(xml);
    let mut roots: Vec<Node> = Vec::new();
    let mut stack: Vec<El> = Vec::new();
    loop {
        match reader.read_event() {
            Ok(Event::Eof) => break,
            Ok(Event::Start(e)) => {
                stack.push(El {
                    start: e.into_owned(),
                    children: Vec::new(),
                    self_closing: false,
                });
            }
            Ok(Event::Empty(e)) => {
                let node = Node::El(El {
                    start: e.into_owned(),
                    children: Vec::new(),
                    self_closing: true,
                });
                if let Some(top) = stack.last_mut() {
                    top.children.push(node);
                } else {
                    roots.push(node);
                }
            }
            Ok(Event::End(_)) => {
                if let Some(el) = stack.pop() {
                    let node = Node::El(el);
                    if let Some(top) = stack.last_mut() {
                        top.children.push(node);
                    } else {
                        roots.push(node);
                    }
                }
            }
            Ok(ev) => {
                let node = Node::Ev(ev.into_owned());
                if let Some(top) = stack.last_mut() {
                    top.children.push(node);
                } else {
                    roots.push(node);
                }
            }
            Err(_) => return None,
        }
    }
    while let Some(el) = stack.pop() {
        let node = Node::El(el);
        if let Some(top) = stack.last_mut() {
            top.children.push(node);
        } else {
            roots.push(node);
        }
    }
    Some(roots)
}

fn write_node(w: &mut Writer<Vec<u8>>, n: &Node) -> std::io::Result<()> {
    match n {
        Node::El(el) => {
            if el.self_closing && el.children.is_empty() {
                w.write_event(Event::Empty(el.start.clone()))?;
            } else {
                w.write_event(Event::Start(el.start.clone()))?;
                for ch in &el.children {
                    write_node(w, ch)?;
                }
                let qname = String::from_utf8_lossy(el.start.name().as_ref()).into_owned();
                w.write_event(Event::End(BytesEnd::new(qname)))?;
            }
        }
        Node::Ev(ev) => w.write_event(ev.clone())?,
    }
    Ok(())
}

fn text_cp(e: &El) -> i64 {
    let mut raw = String::new();
    for n in &e.children {
        match n {
            Node::Ev(Event::Text(t)) => {
                raw.push_str(&unescape(&String::from_utf8_lossy(t.as_ref())))
            }
            Node::Ev(Event::CData(t)) => raw.push_str(&String::from_utf8_lossy(t.as_ref())),
            _ => {}
        }
    }
    let s = if attr(&e.start, b"space").as_deref() == Some("preserve") {
        raw.as_str()
    } else {
        raw.trim_matches(' ')
    };
    s.encode_utf16().count() as i64
}

fn inline_cp(el: &El) -> i64 {
    let mut cp = 0i64;
    for n in &el.children {
        let Node::El(ch) = n else {
            continue;
        };
        if tag_is(ch, b"t") {
            cp += text_cp(ch);
        } else if tag_is(ch, b"br") || tag_is(ch, b"cr") || tag_is(ch, b"tab") {
            cp += 1;
        } else if tag_is(ch, b"sdt") {
            cp += 2;
            if let Some(sc) = child_el(ch, b"sdtContent") {
                cp += inline_cp(sc);
            }
        } else if tag_is(ch, b"pPr") || tag_is(ch, b"rPr") {
            continue;
        } else {
            cp += inline_cp(ch);
        }
    }
    cp
}

fn count_desc_p(el: &El) -> i64 {
    let mut n = 0i64;
    for ch in &el.children {
        if let Node::El(e) = ch {
            if tag_is(e, b"p") {
                n += 1;
            }
            n += count_desc_p(e);
        }
    }
    n
}

fn has_sub_sdt(sc: &El) -> bool {
    for n in &sc.children {
        if let Node::El(e) = n {
            if tag_is(e, b"sdt") || has_sub_sdt(e) {
                return true;
            }
        }
    }
    false
}

/// Content CP length `c1` (paragraph separators between inner `w:p` count 1 each),
/// inner paragraph count `n_p`, and whether the control is block-level.
fn sdt_c1_np(sdt: &El) -> (i64, i64, bool) {
    let Some(sc) = child_el(sdt, b"sdtContent") else {
        return (0, 0, false);
    };
    let ps: Vec<&El> = sc
        .children
        .iter()
        .filter_map(|n| match n {
            Node::El(e) if tag_is(e, b"p") => Some(e),
            _ => None,
        })
        .collect();
    if !ps.is_empty() {
        let sum: i64 = ps.iter().map(|p| inline_cp(p)).sum();
        let n_p = ps.len() as i64;
        (sum + n_p - 1, n_p, true)
    } else {
        (inline_cp(sc), 0, false)
    }
}

fn on_off(el: &El) -> bool {
    match attr(&el.start, b"val") {
        None => true,
        Some(v) => !matches!(
            v.to_ascii_lowercase().as_str(),
            "0" | "false" | "off" | "no"
        ),
    }
}

fn sdt_meta(sdt: &El) -> (bool, Option<String>) {
    let Some(pr) = child_el(sdt, b"sdtPr") else {
        return (false, None);
    };
    let showing = pr
        .children
        .iter()
        .find_map(|n| match n {
            Node::El(e) if tag_is(e, b"showingPlcHdr") => Some(on_off(e)),
            _ => None,
        })
        .unwrap_or(false);
    let dp = child_el(pr, b"placeholder")
        .and_then(|ph| child_el(ph, b"docPart"))
        .and_then(|d| attr(&d.start, b"val"))
        .filter(|s| !s.is_empty());
    (showing, dp)
}

fn handle_sdt(sdt: &El, cur: &mut i64, path: &mut Vec<usize>, out: &mut Vec<SdtInfo>) {
    let s0 = *cur;
    let (c1, _n_p, blk) = sdt_c1_np(sdt);
    let (showing, dp) = sdt_meta(sdt);
    if let Some(sc) = child_el(sdt, b"sdtContent") {
        let sc_idx = sdt
            .children
            .iter()
            .position(|n| matches!(n, Node::El(e) if tag_is(e, b"sdtContent")));
        if has_sub_sdt(sc) {
            // Container control: only descendant leaf controls take part.
            *cur = s0 + 1;
            if let Some(sci) = sc_idx {
                if blk {
                    for (ci, chn) in sc.children.iter().enumerate() {
                        let Node::El(ch) = chn else {
                            continue;
                        };
                        path.push(sci);
                        path.push(ci);
                        if tag_is(ch, b"p") {
                            walk_inline(ch, cur, path, out);
                            *cur += 1;
                        } else if tag_is(ch, b"tbl") {
                            walk_tbl(ch, cur, path, out);
                        }
                        path.pop();
                        path.pop();
                    }
                } else {
                    path.push(sci);
                    walk_inline(sc, cur, path, out);
                    path.pop();
                }
            }
        } else {
            out.push(SdtInfo {
                path: path.clone(),
                orig_st: s0 + 1,
                orig_cp: c1,
                showing,
                dp,
                is_block: blk,
            });
        }
    } else {
        out.push(SdtInfo {
            path: path.clone(),
            orig_st: s0 + 1,
            orig_cp: c1,
            showing,
            dp,
            is_block: blk,
        });
    }
    // Story span: start marker + content range + (trailing CR when block) + end marker.
    *cur = s0 + if blk { c1 + 3 } else { c1 + 2 };
}

fn walk_inline(el: &El, cur: &mut i64, path: &mut Vec<usize>, out: &mut Vec<SdtInfo>) {
    for (i, n) in el.children.iter().enumerate() {
        let Node::El(ch) = n else {
            continue;
        };
        if tag_is(ch, b"pPr") || tag_is(ch, b"rPr") {
            continue;
        }
        path.push(i);
        if tag_is(ch, b"sdt") {
            handle_sdt(ch, cur, path, out);
        } else if has_sub_sdt(ch) {
            walk_inline(ch, cur, path, out);
        } else {
            *cur += inline_cp(ch);
        }
        path.pop();
    }
}

fn walk_tbl(tbl: &El, cur: &mut i64, path: &mut Vec<usize>, out: &mut Vec<SdtInfo>) {
    for (ti, trn) in tbl.children.iter().enumerate() {
        let Node::El(tr) = trn else {
            continue;
        };
        if !tag_is(tr, b"tr") {
            continue;
        }
        path.push(ti);
        for (ci, tcn) in tr.children.iter().enumerate() {
            let Node::El(tc) = tcn else {
                continue;
            };
            if !tag_is(tc, b"tc") {
                continue;
            }
            path.push(ci);
            for (bi, bn) in tc.children.iter().enumerate() {
                let Node::El(ch) = bn else {
                    continue;
                };
                path.push(bi);
                if tag_is(ch, b"p") {
                    walk_inline(ch, cur, path, out);
                    *cur += 1;
                } else if tag_is(ch, b"sdt") {
                    handle_sdt(ch, cur, path, out);
                } else if tag_is(ch, b"tbl") {
                    walk_tbl(ch, cur, path, out);
                }
                path.pop();
            }
            path.pop();
        }
        path.pop();
        // End-of-row mark contributes one CP after the cell paragraphs' marks.
        *cur += 1;
    }
}

fn collect_leafs(body: &El) -> Vec<SdtInfo> {
    let mut out = Vec::new();
    let mut cur = 0i64;
    let mut path = Vec::new();
    for (i, chn) in body.children.iter().enumerate() {
        let Node::El(ch) = chn else {
            continue;
        };
        path.push(i);
        if tag_is(ch, b"p") {
            walk_inline(ch, &mut cur, &mut path, &mut out);
            cur += 1;
        } else if tag_is(ch, b"sdt") {
            handle_sdt(ch, &mut cur, &mut path, &mut out);
        } else if tag_is(ch, b"tbl") {
            walk_tbl(ch, &mut cur, &mut path, &mut out);
        } else if tag_is(ch, b"sectPr") {
            // Section properties do not advance body story CP.
        } else if has_sub_sdt(ch) {
            for (si, subn) in ch.children.iter().enumerate() {
                let Node::El(sub) = subn else {
                    continue;
                };
                path.push(si);
                if tag_is(sub, b"p") {
                    walk_inline(sub, &mut cur, &mut path, &mut out);
                    cur += 1;
                } else if tag_is(sub, b"sdt") {
                    handle_sdt(sub, &mut cur, &mut path, &mut out);
                }
                path.pop();
            }
        } else {
            cur += inline_cp(ch) + count_desc_p(ch) + 1;
        }
        path.pop();
    }
    out
}

fn el_at<'a>(roots: &'a [Node], full_path: &[usize]) -> Option<&'a El> {
    let first = *full_path.first()?;
    let mut cur = match roots.get(first)? {
        Node::El(e) => e,
        _ => return None,
    };
    for &idx in &full_path[1..] {
        cur = match cur.children.get(idx)? {
            Node::El(e) => e,
            _ => return None,
        };
    }
    Some(cur)
}

fn el_at_mut<'a>(roots: &'a mut [Node], full_path: &[usize]) -> Option<&'a mut El> {
    let first = *full_path.first()?;
    let mut cur = match roots.get_mut(first)? {
        Node::El(e) => e,
        _ => return None,
    };
    for &idx in &full_path[1..] {
        cur = match cur.children.get_mut(idx)? {
            Node::El(e) => e,
            _ => return None,
        };
    }
    Some(cur)
}

pub(crate) fn resolve_placeholders(document_xml: &str, glossary_xml: &str) -> String {
    if !document_xml.contains("sdtContent") {
        return document_xml.to_string();
    }
    let names = glossary_names(glossary_xml);
    if names.is_empty() {
        return document_xml.to_string();
    }
    let mut roots = match parse_tree(document_xml) {
        Some(r) => r,
        None => return document_xml.to_string(),
    };
    let Some((doc_idx, doc_el)) = roots.iter().enumerate().find_map(|(i, n)| match n {
        Node::El(e) if tag_is(e, b"document") => Some((i, e)),
        _ => None,
    }) else {
        return document_xml.to_string();
    };
    let Some(body_pos) = doc_el.children.iter().position(|n| node_is(n, b"body")) else {
        return document_xml.to_string();
    };
    let Some(Node::El(body_el)) = doc_el.children.get(body_pos) else {
        return document_xml.to_string();
    };
    let leafs = collect_leafs(body_el);
    let n = leafs.len();
    if n == 0 {
        return document_xml.to_string();
    }

    // Single-pass simulation with a running CP shift (equivalent to shifting all
    // subsequent `cs[m]` by `delta` after each overwrite). Records target and seed
    // leaf indices for each overwrite.
    let os_last = leafs[n - 1].orig_st;
    let mut cur_shift = 0i64;
    let mut cache_seed: HashMap<String, usize> = HashMap::new();
    let mut seed_for_target: Vec<(usize, usize)> = Vec::new();
    for (k, l) in leafs.iter().enumerate() {
        let Some(d) = l.dp.as_ref() else {
            continue;
        };
        if !l.showing || !names.contains(d) {
            continue;
        }
        match cache_seed.get(d) {
            None => {
                cache_seed.insert(d.clone(), k);
            }
            Some(&sk) => {
                if l.orig_st + cur_shift <= os_last {
                    seed_for_target.push((k, sk));
                    cur_shift += leafs[sk].orig_cp - l.orig_cp;
                }
            }
        }
    }
    if seed_for_target.is_empty() {
        return document_xml.to_string();
    }

    // Seed controls are never overwritten, so reading their `sdtContent` children
    // from the unmodified tree is exact; collect all edits before applying any.
    let mut edits: Vec<(Vec<usize>, Vec<Node>)> = Vec::with_capacity(seed_for_target.len());
    for (t_idx, s_idx) in &seed_for_target {
        let target = &leafs[*t_idx];
        let seed = &leafs[*s_idx];
        let mut sp = vec![doc_idx, body_pos];
        sp.extend_from_slice(&seed.path);
        let Some(seed_sdt) = el_at(&roots, &sp) else {
            continue;
        };
        let Some(seed_sc) = child_el(seed_sdt, b"sdtContent") else {
            continue;
        };
        let new_children = match (target.is_block, seed.is_block) {
            (true, true) | (false, false) => seed_sc.children.clone(),
            (true, false) => {
                let qname = String::from_utf8_lossy(seed_sdt.start.name().as_ref()).into_owned();
                let p_qname = match qname.split_once(':') {
                    Some((pfx, _)) => format!("{pfx}:p"),
                    None => "w:p".to_string(),
                };
                vec![Node::El(El {
                    start: BytesStart::new(p_qname),
                    children: seed_sc.children.clone(),
                    self_closing: false,
                })]
            }
            (false, true) => {
                let mut out_ch: Vec<Node> = Vec::new();
                for ch in &seed_sc.children {
                    match ch {
                        Node::El(e) if tag_is(e, b"p") => {
                            for sub in &e.children {
                                if !node_is(sub, b"pPr") {
                                    out_ch.push(sub.clone());
                                }
                            }
                        }
                        _ => out_ch.push(ch.clone()),
                    }
                }
                out_ch
            }
        };
        let mut tp = vec![doc_idx, body_pos];
        tp.extend_from_slice(&target.path);
        edits.push((tp, new_children));
    }

    for (tp, new_children) in edits {
        if let Some(sdt) = el_at_mut(&mut roots, &tp) {
            if let Some(sc) = child_el_mut(sdt, b"sdtContent") {
                sc.children = new_children;
                sc.self_closing = false;
            }
        }
    }

    let mut writer = Writer::new(Vec::with_capacity(document_xml.len() + 256));
    for n in &roots {
        if write_node(&mut writer, n).is_err() {
            return document_xml.to_string();
        }
    }
    match String::from_utf8(writer.into_inner()) {
        Ok(s) => s,
        Err(_) => document_xml.to_string(),
    }
}
