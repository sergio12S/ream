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

/// Conditional formatting inside `w:tblStylePr`; `fmt` cascades by layer and `shade` is paint-only.
#[derive(Debug, Clone, Default)]
pub struct CondProps {
    pub fmt: Format,
    pub shade: Option<u32>,
}

#[derive(Debug, Clone, Default)]
pub struct StyleDef {
    pub name: Option<String>,
    pub based_on: Option<String>,
    pub fmt: Format,
    pub para: ParaFormat,
    pub kind: Option<StyleKind>,
    pub conds: HashMap<String, CondProps>,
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
    /// Whether `docDefaults` declares a `pPrDefault` block.
    pub has_ppr_default: bool,
    /// Whether `docDefaults` declares an `rPrDefault` block.
    pub has_rpr_default: bool,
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

    /// Fill spacing and font-size defaults that Word supplies when `docDefaults` omits them.
    pub fn apply_word_builtin_defaults(&mut self, theme: &Theme) {
        if self.para_defaults.before.is_none() {
            self.para_defaults.before = Some(0.0);
        }
        if self.has_ppr_default {
            if self.para_defaults.after.is_none() {
                self.para_defaults.after = Some(0.0);
            }
            if self.para_defaults.line_rule.is_none() {
                self.para_defaults.line_rule = Some(LineRule::Multiple(1.0));
            }
        } else {
            if self.para_defaults.after.is_none() {
                self.para_defaults.after = Some(8.0);
            }
            if self.para_defaults.line_rule.is_none() {
                self.para_defaults.line_rule = Some(LineRule::Multiple(278.0 / 240.0));
            }
        }
        if self.defaults.size_hp.is_none() {
            self.defaults.size_hp = Some(if self.has_rpr_default { 20 } else { 22 });
        }
        if self.defaults.font_ascii.is_none() {
            self.defaults.font_ascii = Some(if self.has_rpr_default {
                "Times New Roman".to_string()
            } else if !theme.minor.latin.is_empty() {
                theme.minor.latin.clone()
            } else {
                "等线".to_string()
            });
        }
        if self.defaults.font_ea.is_none() {
            self.defaults.font_ea = theme
                .east_asian_for("minorEastAsia")
                .filter(|s| !s.is_empty())
                .or_else(|| (!theme.minor.hans.is_empty()).then(|| theme.minor.hans.clone()))
                .or_else(|| (!theme.minor.ea.is_empty()).then(|| theme.minor.ea.clone()))
                .or_else(|| Some("等线".to_string()));
        }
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

    /// Word paints TOC entries in the TOC paragraph style, ignoring Hyperlink rStyle ink and underline.
    pub fn suppress_hyperlink_rstyle(&self, para_style: Option<&str>, char_style: &str) -> bool {
        let name_of = |id: &str| self.defs.get(id).and_then(|d| d.name.as_deref());
        let toc = para_style
            .and_then(name_of)
            .map(str::to_ascii_lowercase)
            .is_some_and(|n| {
                n.strip_prefix("toc ")
                    .is_some_and(|d| !d.is_empty() && d.bytes().all(|b| b.is_ascii_digit()))
            });
        let link = name_of(char_style).is_some_and(|n| n.eq_ignore_ascii_case("Hyperlink"))
            || (name_of(char_style).is_none() && char_style.eq_ignore_ascii_case("Hyperlink"));
        toc && link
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

    /// Table conditional styles along `basedOn` from root to leaf; child properties win within each region.
    pub fn resolve_conds(&self, id: &str) -> HashMap<String, CondProps> {
        let mut chain = Vec::new();
        let mut cur = Some(id.to_string());
        let mut depth = 0;
        while let Some(c) = cur {
            if depth > 12 {
                break;
            }
            match self.defs.get(&c) {
                Some(d) => {
                    chain.push(&d.conds);
                    cur = d.based_on.clone();
                }
                None => break,
            }
            depth += 1;
        }
        let mut out: HashMap<String, CondProps> = HashMap::new();
        for m in chain.into_iter().rev() {
            for (k, v) in m {
                let e = out.entry(k.clone()).or_default();
                e.fmt.overlay(&v.fmt);
                if v.shade.is_some() {
                    e.shade = v.shade;
                }
            }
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
    /// Active `tblStylePr` region type while collecting its conditional properties.
    cur_cond: Option<(String, CondProps)>,
    cond_rpr: bool,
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
        b"pageBreakBefore" => {
            pf.page_break_before = Some(!matches!(
                attr(e, b"val").as_deref(),
                Some("0") | Some("false") | Some("off")
            ));
        }
        b"snapToGrid" => {
            pf.snap_to_grid = Some(!matches!(
                attr(e, b"val").as_deref(),
                Some("0") | Some("false")
            ));
        }
        b"overflowPunct" => {
            pf.overflow_punct = Some(!matches!(
                attr(e, b"val").as_deref(),
                Some("0") | Some("false") | Some("off")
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
    if name == b"tblStylePr" {
        ctx.cur_cond = attr(e, b"type").map(|ty| (ty, CondProps::default()));
        ctx.cond_rpr = false;
        return;
    }
    if let Some((_, cp)) = ctx.cur_cond.as_mut() {
        match name {
            b"rPr" => ctx.cond_rpr = true,
            b"shd" if !ctx.cond_rpr && attr(e, b"val").as_deref() != Some("nil") => {
                cp.shade = attr(e, b"fill")
                    .filter(|v| v != "auto")
                    .and_then(|v| parse_color(&v));
            }
            _ if ctx.cond_rpr => {
                let theme = ctx.theme.clone();
                apply_rpr(&mut cp.fmt, name, e, &theme);
            }
            _ => {}
        }
        return;
    }
    match name {
        b"rPrDefault" => {
            table.has_rpr_default = true;
            ctx.in_defaults = true;
        }
        b"pPrDefault" => {
            table.has_ppr_default = true;
            ctx.in_ppr = true;
        }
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
                    name: None,
                    based_on: None,
                    fmt: Format::default(),
                    para: ParaFormat::default(),
                    kind,
                    conds: HashMap::new(),
                },
            ));
            ctx.depth += 1;
        }
        b"basedOn" => {
            if let (Some((_, d)), Some(v)) = (ctx.cur.as_mut(), attr(e, b"val")) {
                d.based_on = Some(v);
            }
        }
        b"name" if !ctx.in_ppr && ctx.depth == 1 => {
            if let (Some((_, d)), Some(v)) = (ctx.cur.as_mut(), attr(e, b"val")) {
                d.name = Some(v);
            }
        }
        b"spacing" | b"ind" | b"jc" | b"contextualSpacing" | b"widowControl" | b"keepNext"
        | b"keepLines" | b"snapToGrid" | b"overflowPunct" | b"pageBreakBefore"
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
        cur_cond: None,
        cond_rpr: false,
        depth: 0,
    };
    let mut r = reader(xml);
    while let Ok(ev) = r.read_event() {
        match ev {
            Event::Start(e) => {
                let name = e.local_name().as_ref().to_vec();
                on_element(&mut table, &mut ctx, &name, &e);
            }
            Event::Empty(e) => {
                if e.local_name().as_ref() != b"tblStylePr" {
                    let name = e.local_name().as_ref().to_vec();
                    let cond_rpr = ctx.cond_rpr;
                    on_element(&mut table, &mut ctx, &name, &e);
                    ctx.cond_rpr = cond_rpr;
                }
            }
            Event::End(e) => {
                let name = local_end(e.name().as_ref());
                match name.as_slice() {
                    b"rPrDefault" => ctx.in_defaults = false,
                    b"pPrDefault" => ctx.in_ppr = false,
                    b"tblStylePr" => {
                        if let Some((ty, cp)) = ctx.cur_cond.take() {
                            if let Some((_, d)) = ctx.cur.as_mut() {
                                d.conds.insert(ty, cp);
                            }
                        }
                        ctx.cond_rpr = false;
                    }
                    b"rPr" => ctx.cond_rpr = false,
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
    table.apply_word_builtin_defaults(theme);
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
        b"position" => {
            fmt.position = attr(e, b"val").and_then(|v| v.parse::<i32>().ok());
        }
        b"kern" => {
            fmt.kern_hp = Some(
                attr(e, b"val")
                    .and_then(|v| v.parse::<u16>().ok())
                    .unwrap_or(0),
            );
        }
        b"sz" => {
            if let Some(v) = attr(e, b"val").and_then(|s| s.parse::<u16>().ok()) {
                fmt.size_hp = Some(v);
            }
        }
        b"color" => {
            if let Some(v) = attr(e, b"val") {
                // Explicit `auto` breaks color inheritance from a base style; None keeps inheriting.
                fmt.color = if v == "auto" {
                    Some(0)
                } else {
                    parse_color(&v)
                };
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
