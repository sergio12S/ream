use std::collections::HashMap;

use quick_xml::events::{BytesStart, Event};

use crate::model::{Align, Format, LineRule, ParaFormat, Vert};
use crate::theme::Theme;
use crate::xml::{attr, attr_bool, parse_color, reader};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StyleKind {
    Paragraph,
    Character,
    Other,
}

#[derive(Debug, Clone, Default)]
pub struct StyleDef {
    pub based_on: Option<String>,
    pub fmt: Format,
    pub para: ParaFormat,
    pub kind: Option<StyleKind>,
}

#[derive(Debug, Clone, Default)]
pub struct StyleTable {
    pub defaults: Format,
    pub para_defaults: ParaFormat,
    pub defs: HashMap<String, StyleDef>,
    /// Style with `type="paragraph" default="1"`: what a paragraph without `pStyle` gets.
    pub default_para: Option<String>,
    /// Style with `type="character" default="1"`.
    pub default_char: Option<String>,
    /// Style with `type="table" default="1"`.
    pub default_table: Option<String>,
}

impl StyleTable {
    /// Fold along the `basedOn` chain from root to leaf, starting at `docDefaults`.
    pub fn resolve(&self, id: &str) -> Format {
        let mut chain = Vec::new();
        let mut cur = Some(id.to_string());
        let mut depth = 0;
        while let Some(c) = cur {
            if depth > 12 {
                break;
            }
            match self.defs.get(&c) {
                Some(d) => {
                    chain.push(d.fmt.clone());
                    cur = d.based_on.clone();
                }
                None => break,
            }
            depth += 1;
        }
        let mut out = self.defaults.clone();
        for f in chain.into_iter().rev() {
            out.overlay(&f);
        }
        out
    }

    /// Paragraph properties along the `basedOn` chain, starting at `docDefaults`.
    pub fn resolve_para(&self, id: &str) -> ParaFormat {
        let mut chain = Vec::new();
        let mut cur = Some(id.to_string());
        let mut depth = 0;
        while let Some(c) = cur {
            if depth > 12 {
                break;
            }
            match self.defs.get(&c) {
                Some(d) => {
                    chain.push(d.para.clone());
                    cur = d.based_on.clone();
                }
                None => break,
            }
            depth += 1;
        }
        let mut out = self.para_defaults.clone();
        for f in chain.into_iter().rev() {
            out.overlay(&f);
        }
        out
    }

    pub fn kind_of(&self, id: &str) -> Option<StyleKind> {
        self.defs.get(id).and_then(|d| d.kind)
    }

    /// Fold `id`'s `basedOn` chain over `base` instead of over `docDefaults`, so a character
    /// style changes only what it declares and keeps the paragraph's own formatting.
    pub fn resolve_over(&self, id: &str, base: &Format) -> Format {
        let mut chain = Vec::new();
        let mut cur = Some(id.to_string());
        let mut depth = 0;
        while let Some(c) = cur {
            if depth > 12 {
                break;
            }
            match self.defs.get(&c) {
                Some(d) => {
                    chain.push(d.fmt.clone());
                    cur = d.based_on.clone();
                }
                None => break,
            }
            depth += 1;
        }
        let mut out = base.clone();
        for f in chain.into_iter().rev() {
            out.overlay(&f);
        }
        out
    }

    /// Character format for a run that names no `rStyle` and inherits no paragraph style.
    pub fn base_format(&self) -> Format {
        match &self.default_para {
            Some(id) => self.resolve(id),
            None => self.defaults.clone(),
        }
    }

    /// Paragraph format for a paragraph that names no `pStyle`.
    pub fn base_para(&self) -> ParaFormat {
        match &self.default_para {
            Some(id) => self.resolve_para(id),
            None => self.para_defaults.clone(),
        }
    }

    /// Paragraph properties declared by `id`'s `basedOn` chain alone, excluding `docDefaults`.
    pub fn style_only_para(&self, id: &str) -> ParaFormat {
        let mut chain = Vec::new();
        let mut cur = Some(id.to_string());
        let mut depth = 0;
        while let Some(c) = cur {
            if depth > 12 {
                break;
            }
            match self.defs.get(&c) {
                Some(d) => {
                    chain.push(d.para.clone());
                    cur = d.based_on.clone();
                }
                None => break,
            }
            depth += 1;
        }
        let mut out = ParaFormat::default();
        for f in chain.into_iter().rev() {
            out.overlay(&f);
        }
        out
    }
}

struct Ctx {
    theme: Theme,
    in_defaults: bool,
    /// Sits in `docDefaults/pPrDefault` or inside a style `pPr`.
    in_ppr: bool,
    in_numpr: bool,
    cur: Option<(String, StyleDef)>,
    depth: usize,
}

pub fn apply_ppr(pf: &mut ParaFormat, name: &[u8], e: &BytesStart<'_>) {
    match name {
        b"spacing" => {
            if let Some(v) = attr(e, b"before").and_then(|v| v.parse::<f32>().ok()) {
                pf.before = Some(v / 20.0);
            }
            if let Some(v) = attr(e, b"after").and_then(|v| v.parse::<f32>().ok()) {
                pf.after = Some(v / 20.0);
            }
            if let Some(v) = attr(e, b"line").and_then(|v| v.parse::<f32>().ok()) {
                let pt = v / 20.0;
                pf.line_rule = Some(match attr(e, b"lineRule").as_deref() {
                    Some("exact") => LineRule::Exact(pt),
                    Some("atLeast") => LineRule::AtLeast(pt),
                    _ => LineRule::Multiple(pt / 12.0),
                });
            }
        }
        b"ind" => {
            let chars = |k: &[u8]| attr(e, k).and_then(|v| v.parse::<f32>().ok());
            pf.first_indent = chars(b"firstLineChars")
                .map(|v| v / 100.0 * 10.5)
                .or_else(|| chars(b"firstLine").map(|v| v / 20.0))
                .or_else(|| chars(b"hangingChars").map(|v| -v / 100.0 * 10.5))
                .or_else(|| chars(b"hanging").map(|v| -v / 20.0));
            pf.left_indent = chars(b"leftChars").map(|v| v / 100.0 * 10.5).or_else(|| {
                attr(e, b"left")
                    .and_then(|v| v.parse::<f32>().ok())
                    .map(|v| v / 20.0)
            });
            pf.right_indent = chars(b"rightChars").map(|v| v / 100.0 * 10.5).or_else(|| {
                attr(e, b"right")
                    .and_then(|v| v.parse::<f32>().ok())
                    .map(|v| v / 20.0)
            });
        }
        b"jc" => {
            if let Some(v) = attr(e, b"val").and_then(|v| Align::from_jc(&v)) {
                pf.align = Some(v);
            }
        }
        b"contextualSpacing" => {
            pf.contextual = Some(!matches!(
                attr(e, b"val").as_deref(),
                Some("0") | Some("false")
            ));
        }
        b"widowControl" => {
            pf.widow = Some(!matches!(
                attr(e, b"val").as_deref(),
                Some("0") | Some("false")
            ));
        }
        b"keepNext" => {
            pf.keep_next = Some(!matches!(
                attr(e, b"val").as_deref(),
                Some("0") | Some("false")
            ));
        }
        b"keepLines" => {
            pf.keep_lines = Some(!matches!(
                attr(e, b"val").as_deref(),
                Some("0") | Some("false")
            ));
        }
        _ => {}
    }
}

fn local_end(q: &[u8]) -> Vec<u8> {
    match q.iter().rposition(|b| *b == b':') {
        Some(i) => q[i + 1..].to_vec(),
        None => q.to_vec(),
    }
}

fn on_element(table: &mut StyleTable, ctx: &mut Ctx, name: &[u8], e: &BytesStart<'_>) {
    match name {
        b"rPrDefault" => ctx.in_defaults = true,
        b"pPrDefault" => ctx.in_ppr = true,
        b"pPr" => {
            ctx.in_ppr = true;
            ctx.in_numpr = false;
        }
        b"numPr" if ctx.in_ppr => ctx.in_numpr = true,
        b"numId" if ctx.in_numpr => {
            let v = attr(e, b"val").and_then(|s| s.parse::<u32>().ok());
            let tgt = match ctx.cur.as_mut() {
                Some((_, d)) => &mut d.para,
                None => &mut table.para_defaults,
            };
            if v.is_some() {
                tgt.num_id = v;
            }
        }
        b"ilvl" if ctx.in_numpr => {
            let v = attr(e, b"val")
                .and_then(|s| s.parse::<u8>().ok())
                .map(|v| v.min(8));
            let tgt = match ctx.cur.as_mut() {
                Some((_, d)) => &mut d.para,
                None => &mut table.para_defaults,
            };
            if v.is_some() {
                tgt.num_ilvl = v;
            }
        }
        b"style" => {
            let id = attr(e, b"styleId").unwrap_or_default();
            let kind = match attr(e, b"type").as_deref() {
                Some("paragraph") => Some(StyleKind::Paragraph),
                Some("character") => Some(StyleKind::Character),
                _ => Some(StyleKind::Other),
            };
            if matches!(
                attr(e, b"default").as_deref(),
                Some("1") | Some("true") | Some("on")
            ) {
                match kind {
                    Some(StyleKind::Paragraph) => table.default_para = Some(id.clone()),
                    Some(StyleKind::Character) => table.default_char = Some(id.clone()),
                    _ => {
                        if attr(e, b"type").as_deref() == Some("table") {
                            table.default_table = Some(id.clone());
                        }
                    }
                }
            }
            ctx.cur = Some((
                id,
                StyleDef {
                    based_on: None,
                    fmt: Format::default(),
                    para: ParaFormat::default(),
                    kind,
                },
            ));
            ctx.depth += 1;
        }
        b"basedOn" => {
            if let (Some((_, d)), Some(v)) = (ctx.cur.as_mut(), attr(e, b"val")) {
                d.based_on = Some(v);
            }
        }
        b"spacing" | b"ind" | b"jc" | b"contextualSpacing" | b"widowControl" | b"keepNext"
        | b"keepLines"
            if ctx.in_ppr =>
        {
            let tgt = match ctx.cur.as_mut() {
                Some((_, d)) => &mut d.para,
                None => &mut table.para_defaults,
            };
            apply_ppr(tgt, name, e);
        }
        _ => {
            let theme = ctx.theme.clone();
            let tgt = match ctx.cur.as_mut() {
                Some((_, d)) => &mut d.fmt,
                None if ctx.in_defaults => &mut table.defaults,
                None => return,
            };
            apply_rpr(tgt, name, e, &theme);
        }
    }
}

pub fn parse_styles(xml: &str, theme: &Theme) -> StyleTable {
    let mut table = StyleTable::default();
    let mut ctx = Ctx {
        theme: theme.clone(),
        in_defaults: false,
        in_ppr: false,
        in_numpr: false,
        cur: None,
        depth: 0,
    };
    let mut r = reader(xml);
    while let Ok(ev) = r.read_event() {
        match ev {
            Event::Start(e) | Event::Empty(e) => {
                let name = e.local_name().as_ref().to_vec();
                on_element(&mut table, &mut ctx, &name, &e);
            }
            Event::End(e) => {
                let name = local_end(e.name().as_ref());
                match name.as_slice() {
                    b"rPrDefault" => ctx.in_defaults = false,
                    b"pPrDefault" => ctx.in_ppr = false,
                    b"pPr" => {
                        ctx.in_ppr = false;
                        ctx.in_numpr = false;
                    }
                    b"numPr" => ctx.in_numpr = false,
                    b"style" => {
                        if ctx.depth > 0 {
                            ctx.depth -= 1;
                        }
                        if ctx.depth == 0 {
                            if let Some((id, d)) = ctx.cur.take() {
                                if !id.is_empty() {
                                    table.defs.insert(id, d);
                                }
                            }
                        }
                    }
                    _ => {}
                }
            }
            Event::Eof => break,
            _ => {}
        }
    }
    table
}

pub fn apply_rpr(fmt: &mut Format, name: &[u8], e: &BytesStart<'_>, theme: &Theme) {
    match name {
        b"b" => fmt.bold = attr_bool(e),
        b"i" => fmt.italic = attr_bool(e),
        b"u" => {
            fmt.underline = match attr(e, b"val").as_deref() {
                Some("none") | Some("0") | Some("false") => Some(false),
                Some(_) => Some(true),
                None => Some(true),
            }
        }
        b"strike" => fmt.strike = attr_bool(e),
        b"caps" => fmt.caps = attr_bool(e),
        b"vertAlign" => {
            fmt.vert = match attr(e, b"val").as_deref() {
                Some("superscript") => Some(Vert::Superscript),
                Some("subscript") => Some(Vert::Subscript),
                Some(_) => Some(Vert::Baseline),
                None => None,
            }
        }
        b"sz" => {
            if let Some(v) = attr(e, b"val").and_then(|s| s.parse::<u16>().ok()) {
                fmt.size_hp = Some(v);
            }
        }
        b"color" => {
            if let Some(v) = attr(e, b"val") {
                if v != "auto" {
                    fmt.color = parse_color(&v);
                }
            }
        }
        b"rFonts" => {
            let direct = |k: &[u8]| attr(e, k).filter(|v| !v.is_empty());
            let ea = direct(b"eastAsia")
                .or_else(|| attr(e, b"eastAsiaTheme").and_then(|k| theme.east_asian_for(&k)));
            let ascii = direct(b"ascii")
                .or_else(|| attr(e, b"asciiTheme").and_then(|k| theme.latin_for(&k)))
                .or_else(|| direct(b"hAnsi"));
            if ea.is_some() {
                fmt.font_ea = ea;
            }
            if ascii.is_some() {
                fmt.font_ascii = ascii;
            }
        }
        _ => {}
    }
}
