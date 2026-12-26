//! List numbering from `word/numbering.xml`: labels, counters, level overrides, and indents.

use std::collections::HashMap;

use quick_xml::events::{BytesStart, Event};

use crate::model::{Format, Leader, Paragraph, Run, TabAlign, TabStop};
use crate::styles::apply_rpr;
use crate::theme::Theme;
use crate::xml::{attr, reader};

const MAX_ILVL: u8 = 8;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Suff {
    Tab,
    Space,
    Nothing,
}

/// One `w:lvl` definition; `None` fields stay unset so `lvlOverride` can merge over the base level.
#[derive(Debug, Clone, Default)]
struct Level {
    start: Option<i32>,
    fmt: Option<String>,
    text: Option<String>,
    pstyle: Option<String>,
    left: Option<f32>,
    hanging: Option<f32>,
    tabs: Option<Vec<TabStop>>,
    fmt_run: Format,
    suff: Option<Suff>,
}

impl Level {
    /// Overlay fields set in `other` (partial `w:lvl` inside `w:lvlOverride`).
    fn merged(&self, other: &Level) -> Level {
        let mut out = self.clone();
        macro_rules! ov {
            ($f:ident) => {
                if other.$f.is_some() {
                    out.$f = other.$f.clone();
                }
            };
        }
        ov!(start);
        ov!(fmt);
        ov!(text);
        ov!(pstyle);
        ov!(left);
        ov!(hanging);
        ov!(tabs);
        ov!(suff);
        out.fmt_run.overlay(&other.fmt_run);
        out
    }
}

#[derive(Debug, Default, Clone)]
struct LvlOverride {
    start: Option<i32>,
    level: Option<Level>,
}

#[derive(Debug, Default, Clone)]
struct NumDef {
    abstract_id: Option<u32>,
    overrides: HashMap<u8, LvlOverride>,
}

#[derive(Debug, Default)]
pub struct Numbering {
    abstracts: HashMap<u32, HashMap<u8, Level>>,
    nums: HashMap<u32, NumDef>,
    /// Paragraph style id to `(numId, ilvl)` from `w:lvl/w:pStyle` links.
    pstyle_num: HashMap<String, (u32, u8)>,
}

impl Numbering {
    /// Effective level for `numId` and `ilvl`, applying `w:lvlOverride` and `w:startOverride`.
    fn level(&self, num_id: u32, ilvl: u8) -> Option<Level> {
        let num = self.nums.get(&num_id)?;
        let abs = self.abstracts.get(&num.abstract_id?)?;
        let base = abs.get(&ilvl);
        let over = num.overrides.get(&ilvl);
        if base.is_none() && over.and_then(|o| o.level.as_ref()).is_none() {
            return None;
        }
        let mut lvl = base.cloned().unwrap_or_default();
        if let Some(o) = over {
            if let Some(l) = &o.level {
                lvl = lvl.merged(l);
            }
            if let Some(s) = o.start {
                lvl.start = Some(s);
            }
        }
        Some(lvl)
    }

    fn start_of(&self, num_id: u32, ilvl: u8) -> i32 {
        self.level(num_id, ilvl).and_then(|l| l.start).unwrap_or(1)
    }

    /// Level whose `w:pStyle` matches `style_id` in the list bound to `num_id`.
    fn style_ilvl(&self, num_id: u32, style_id: &str) -> Option<u8> {
        let num = self.nums.get(&num_id)?;
        let abs = self.abstracts.get(&num.abstract_id?)?;
        (0..=MAX_ILVL)
            .find(|ilvl| abs.get(ilvl).and_then(|l| l.pstyle.as_deref()) == Some(style_id))
    }

    /// Index `w:lvl/w:pStyle` entries in ascending `numId` order for deterministic ties.
    fn build_style_index(&mut self) {
        let mut ids: Vec<u32> = self.nums.keys().copied().collect();
        ids.sort_unstable();
        for id in ids {
            let Some(num) = self.nums.get(&id) else {
                continue;
            };
            let Some(abs) = num.abstract_id.and_then(|a| self.abstracts.get(&a)) else {
                continue;
            };
            for ilvl in 0..=MAX_ILVL {
                if let Some(ps) = abs.get(&ilvl).and_then(|l| l.pstyle.clone()) {
                    self.pstyle_num.entry(ps).or_insert((id, ilvl));
                }
            }
        }
    }
}

#[derive(Debug, Clone, Copy)]
enum Target {
    Abstract(u32, u8),
    Override(u32, u8),
}

struct LvlBuild {
    target: Target,
    lvl: Level,
    in_ppr: bool,
    in_rpr: bool,
    tabs: Vec<TabStop>,
}

#[derive(Default)]
struct Parser {
    num: Numbering,
    abs_id: Option<u32>,
    num_id: Option<u32>,
    override_ilvl: Option<u8>,
    cur: Option<LvlBuild>,
}

impl Parser {
    fn on_start(&mut self, name: &[u8], e: &BytesStart<'_>, theme: &Theme) {
        match name {
            b"abstractNum" => {
                self.abs_id = attr(e, b"abstractNumId").and_then(|v| v.parse::<u32>().ok());
                return;
            }
            b"num" => {
                self.num_id = attr(e, b"numId").and_then(|v| v.parse::<u32>().ok());
                self.override_ilvl = None;
                if let Some(id) = self.num_id {
                    self.num.nums.entry(id).or_default();
                }
                return;
            }
            b"lvlOverride" => {
                if self.num_id.is_some() {
                    self.override_ilvl = attr(e, b"ilvl")
                        .and_then(|v| v.parse::<u8>().ok())
                        .map(|v| v.min(MAX_ILVL));
                }
                return;
            }
            b"lvl" => {
                let target = if let (Some(nid), Some(ilvl)) = (self.num_id, self.override_ilvl) {
                    Some(Target::Override(nid, ilvl))
                } else {
                    match (
                        self.abs_id,
                        attr(e, b"ilvl").and_then(|v| v.parse::<u8>().ok()),
                    ) {
                        (Some(aid), Some(ilvl)) => Some(Target::Abstract(aid, ilvl.min(MAX_ILVL))),
                        _ => None,
                    }
                };
                self.cur = target.map(|target| LvlBuild {
                    target,
                    lvl: Level::default(),
                    in_ppr: false,
                    in_rpr: false,
                    tabs: Vec::new(),
                });
                return;
            }
            _ => {}
        }

        if let Some(nid) = self.num_id {
            let abs_id =
                if self.cur.is_none() && self.override_ilvl.is_none() && name == b"abstractNumId" {
                    attr(e, b"val").and_then(|v| v.parse::<u32>().ok())
                } else {
                    None
                };
            if let Some(aid) = abs_id {
                self.num.nums.entry(nid).or_default().abstract_id = Some(aid);
                return;
            }
            if let Some(ilvl) = self.override_ilvl {
                if name == b"startOverride" {
                    if let Some(s) = attr(e, b"val").and_then(|v| v.parse::<i32>().ok()) {
                        self.num
                            .nums
                            .entry(nid)
                            .or_default()
                            .overrides
                            .entry(ilvl)
                            .or_default()
                            .start = Some(s);
                    }
                    return;
                }
            }
        }

        let Some(slot) = self.cur.as_mut() else {
            return;
        };
        if slot.in_ppr {
            match name {
                b"ind" => {
                    let tw = |k: &[u8]| {
                        attr(e, k)
                            .and_then(|v| v.parse::<f32>().ok())
                            .map(|v| v / 20.0)
                    };
                    if let Some(v) = tw(b"left") {
                        slot.lvl.left = Some(v);
                    }
                    if let Some(v) = tw(b"hanging") {
                        slot.lvl.hanging = Some(v);
                    }
                }
                b"tab" => {
                    let pos = attr(e, b"pos").and_then(|v| v.parse::<f32>().ok());
                    let val = attr(e, b"val").unwrap_or_default();
                    if let Some(pos) = pos {
                        if val != "bar" && val != "clear" {
                            let align = match val.as_str() {
                                "center" => TabAlign::Center,
                                "right" => TabAlign::Right,
                                "decimal" => TabAlign::Decimal,
                                _ => TabAlign::Left,
                            };
                            slot.tabs.push(TabStop {
                                pos: pos / 20.0,
                                align,
                                leader: Leader::None,
                            });
                        }
                    }
                }
                _ => {}
            }
            return;
        }

        match name {
            b"pPr" => {
                slot.in_ppr = true;
                slot.in_rpr = false;
            }
            b"rPr" => slot.in_rpr = true,
            b"start" => {
                slot.lvl.start = attr(e, b"val").and_then(|v| v.parse::<i32>().ok());
            }
            b"numFmt" => slot.lvl.fmt = attr(e, b"val"),
            b"lvlText" => slot.lvl.text = attr(e, b"val"),
            b"pStyle" => slot.lvl.pstyle = attr(e, b"val"),
            b"suff" => {
                slot.lvl.suff = attr(e, b"val").map(|v| match v.as_str() {
                    "space" => Suff::Space,
                    "nothing" => Suff::Nothing,
                    _ => Suff::Tab,
                });
            }
            _ if slot.in_rpr => {
                apply_rpr(&mut slot.lvl.fmt_run, name, e, theme);
            }
            _ => {}
        }
    }

    fn on_end(&mut self, name: &[u8]) {
        match name {
            b"abstractNum" => {
                self.abs_id = None;
                self.cur = None;
            }
            b"num" => {
                self.num_id = None;
                self.override_ilvl = None;
                self.cur = None;
            }
            b"lvlOverride" => {
                self.override_ilvl = None;
            }
            b"lvl" => {
                if let Some(mut slot) = self.cur.take() {
                    if !slot.tabs.is_empty() {
                        slot.lvl.tabs = Some(std::mem::take(&mut slot.tabs));
                    }
                    match slot.target {
                        Target::Abstract(aid, ilvl) => {
                            self.num
                                .abstracts
                                .entry(aid)
                                .or_default()
                                .insert(ilvl, slot.lvl);
                        }
                        Target::Override(nid, ilvl) => {
                            self.num
                                .nums
                                .entry(nid)
                                .or_default()
                                .overrides
                                .entry(ilvl)
                                .or_default()
                                .level = Some(slot.lvl);
                        }
                    }
                }
            }
            b"pPr" => {
                if let Some(slot) = self.cur.as_mut() {
                    slot.in_ppr = false;
                }
            }
            b"rPr" => {
                if let Some(slot) = self.cur.as_mut() {
                    slot.in_rpr = false;
                }
            }
            _ => {}
        }
    }
}

pub fn parse_numbering(xml: &str, theme: &Theme) -> Numbering {
    let mut p = Parser::default();
    let mut r = reader(xml);
    while let Ok(ev) = r.read_event() {
        match ev {
            Event::Start(e) => {
                let name = e.local_name().as_ref().to_vec();
                p.on_start(&name, &e, theme);
            }
            Event::Empty(e) => {
                let name = e.local_name().as_ref().to_vec();
                p.on_start(&name, &e, theme);
                p.on_end(&name);
            }
            Event::End(e) => {
                let name = e.local_name().as_ref().to_vec();
                p.on_end(&name);
            }
            Event::Eof => break,
            _ => {}
        }
    }
    p.num.build_style_index();
    p.num
}

/// Counter state for one document story, advanced in paragraph parse order.
pub struct NumState {
    numbering: Numbering,
    counters: HashMap<u32, Counters>,
}

struct Counters {
    /// Current issued value per level; `start` before first issue so `%n` on unseen ancestors gives `start`.
    cur: [i32; 9],
    issued: [bool; 9],
}

impl NumState {
    pub fn new(numbering: Numbering) -> Self {
        Self {
            numbering,
            counters: HashMap::new(),
        }
    }

    /// Prepend the label run and apply level indents and tab stops to a numbered paragraph.
    pub fn apply(
        &mut self,
        p: &mut Paragraph,
        num_id: Option<u32>,
        num_ilvl: Option<u8>,
        left_set: bool,
        first_set: bool,
    ) {
        let (num_id, ilvl) = match num_id {
            Some(0) => return,
            Some(id) => {
                let ilvl = match num_ilvl {
                    Some(l) => l.min(MAX_ILVL),
                    None => p
                        .style_id
                        .as_deref()
                        .and_then(|s| self.numbering.style_ilvl(id, s))
                        .unwrap_or(0),
                };
                (id, ilvl)
            }
            None => {
                let found = p
                    .style_id
                    .as_deref()
                    .and_then(|s| self.numbering.pstyle_num.get(s).copied());
                let Some(pair) = found else { return };
                pair
            }
        };
        let Some(lvl) = self.numbering.level(num_id, ilvl) else {
            return;
        };
        let fmt_name = lvl.fmt.as_deref().unwrap_or("decimal");
        if fmt_name == "none" {
            return;
        }

        let mut init = Counters {
            cur: [1; 9],
            issued: [false; 9],
        };
        for (i, v) in init.cur.iter_mut().enumerate() {
            *v = self.numbering.start_of(num_id, i as u8);
        }
        let c = self.counters.entry(num_id).or_insert(init);
        if c.issued[ilvl as usize] {
            c.cur[ilvl as usize] += 1;
        } else {
            c.issued[ilvl as usize] = true;
        }
        let cur_vals = c.cur;
        for (j, v) in c.cur.iter_mut().enumerate().skip(ilvl as usize + 1) {
            *v = self.numbering.start_of(num_id, j as u8);
            c.issued[j] = false;
        }

        let default_text = if fmt_name == "bullet" {
            "•".to_string()
        } else {
            format!("%{}.", ilvl + 1)
        };
        let raw_text = lvl.text.clone().unwrap_or(default_text);
        let text = expand_template(&raw_text, &cur_vals, num_id, &self.numbering);
        if fmt_name == "bullet" && text.is_empty() {
            return;
        }
        let suff = lvl.suff.unwrap_or(Suff::Tab);
        let suffix = match suff {
            Suff::Tab => "\t",
            Suff::Space => " ",
            Suff::Nothing => "",
        };
        let mut fmt = p.mark.clone();
        fmt.overlay(&lvl.fmt_run);
        fmt.caps = None;

        if !left_set {
            if let Some(l) = lvl.left {
                p.left_indent = l;
            }
        }
        if !first_set {
            if let Some(h) = lvl.hanging {
                p.first_indent = -h;
            }
        }

        if suff == Suff::Tab {
            if let Some(ltabs) = &lvl.tabs {
                for t in ltabs {
                    if !p.tabs.iter().any(|s| (s.pos - t.pos).abs() < 0.5) {
                        p.tabs.push(*t);
                    }
                }
            }
            let target = p.left_indent;
            if !p.tabs.iter().any(|s| (s.pos - target).abs() < 0.5) {
                p.tabs.push(TabStop {
                    pos: target,
                    align: TabAlign::Left,
                    leader: Leader::None,
                });
            }
            p.tabs.sort_by(|a, b| a.pos.total_cmp(&b.pos));
        }

        let label_run = |text: String, format: Format| Run {
            text,
            run_rpr: format.clone(),
            format,
            ..Run::default()
        };
        if fmt_name == "bullet" && is_legacy_symbol_font(fmt.font_ascii.as_deref()) {
            // A label may contain several legacy glyph codes. Preserve each one
            // independently instead of conflating different Dingbats into a bullet.
            let mut runs: Vec<Run> = text
                .chars()
                .map(|ch| {
                    let mut format = fmt.clone();
                    let semantic = bullet_char(ch, fmt.font_ascii.as_deref());
                    format.legacy_symbol = legacy_code(ch).map(|code| (semantic, code));
                    label_run(semantic.to_string(), format)
                })
                .collect();
            if let Some(last) = runs.last_mut() {
                last.text.push_str(suffix);
            }
            p.runs.splice(0..0, runs);
        } else {
            let mut text = if fmt_name == "bullet" {
                text.chars()
                    .map(|c| bullet_char(c, fmt.font_ascii.as_deref()))
                    .collect()
            } else {
                text
            };
            text.push_str(suffix);
            p.runs.insert(0, label_run(text, fmt));
        }
    }
}

/// Expand `%1`..`%9` placeholders with counters formatted by each referenced level's `numFmt`.
fn expand_template(raw: &str, vals: &[i32; 9], num_id: u32, numbering: &Numbering) -> String {
    let mut out = String::with_capacity(raw.len() + 8);
    let mut chars = raw.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '%' {
            match chars.peek().copied() {
                Some(d @ '1'..='9') => {
                    chars.next();
                    let idx = (d as u8 - b'1') as usize;
                    let fmt = numbering
                        .level(num_id, idx as u8)
                        .and_then(|l| l.fmt)
                        .unwrap_or_else(|| "decimal".to_string());
                    out.push_str(&format_num(vals[idx], &fmt));
                }
                _ => out.push('%'),
            }
        } else {
            out.push(c);
        }
    }
    out
}

pub(crate) fn format_num(n: i32, fmt: &str) -> String {
    match fmt {
        "decimalZero" => format!("{n:02}"),
        "lowerLetter" => letter_seq(n, false),
        "upperLetter" => letter_seq(n, true),
        "lowerRoman" => roman(n).to_lowercase(),
        "upperRoman" => roman(n),
        "ordinal" => ordinal(n),
        _ => n.to_string(),
    }
}

/// ECMA-376 letter sequence: `a`..`z`, then `aa`, `bb`, …, `aaa`, …
fn letter_seq(n: i32, upper: bool) -> String {
    if n <= 0 {
        return String::new();
    }
    let idx = (n - 1) as u32;
    let base = if upper { b'A' } else { b'a' };
    let ch = (base + (idx % 26) as u8) as char;
    let reps = (idx / 26 + 1) as usize;
    std::iter::repeat_n(ch, reps).collect()
}

fn roman(n: i32) -> String {
    if n <= 0 {
        return String::new();
    }
    const TABLE: &[(i32, &str)] = &[
        (1000, "M"),
        (900, "CM"),
        (500, "D"),
        (400, "CD"),
        (100, "C"),
        (90, "XC"),
        (50, "L"),
        (40, "XL"),
        (10, "X"),
        (9, "IX"),
        (5, "V"),
        (4, "IV"),
        (1, "I"),
    ];
    let mut rem = n;
    let mut out = String::new();
    for &(v, s) in TABLE {
        while rem >= v {
            out.push_str(s);
            rem -= v;
        }
    }
    out
}

fn ordinal(n: i32) -> String {
    if n <= 0 {
        return n.to_string();
    }
    let suffix = match n % 100 {
        11..=13 => "th",
        _ => match n % 10 {
            1 => "st",
            2 => "nd",
            3 => "rd",
            _ => "th",
        },
    };
    format!("{n}{suffix}")
}

/// Legacy symbol fonts have a Microsoft symbol cmap in the F000–F0FF range.
fn is_legacy_symbol_font(font: Option<&str>) -> bool {
    font.is_some_and(|f| {
        ["Symbol", "Wingdings", "Wingdings 2", "Wingdings 3"]
            .iter()
            .any(|name| f.eq_ignore_ascii_case(name))
    })
}
fn legacy_code(ch: char) -> Option<char> {
    match ch as u32 {
        0x20..=0xff => char::from_u32(0xf000 + ch as u32),
        0xf000..=0xf0ff => Some(ch),
        _ => None,
    }
}

/// Preserve explicitly named legacy symbol glyphs and their known Unicode semantics.
/// Unlike list bullets, arbitrary nonlegacy symbols must not be converted to bullets.
pub(crate) fn explicit_symbol(ch: char, font: &str) -> (char, Option<(char, char)>) {
    if is_legacy_symbol_font(Some(font)) {
        let semantic = bullet_char(ch, Some(font));
        (semantic, legacy_code(ch).map(|code| (semantic, code)))
    } else {
        (ch, None)
    }
}

/// Known semantic mappings follow the Word output; unrecognized dingbats
/// retain their private-use code (instead of being falsely extracted as •).
fn bullet_char(ch: char, font: Option<&str>) -> char {
    if is_legacy_symbol_font(font) {
        let Some(code) = legacy_code(ch) else {
            return ch;
        };
        let f = font.unwrap_or_default();
        return match (
            f.eq_ignore_ascii_case("Symbol"),
            f.eq_ignore_ascii_case("Wingdings"),
            code as u32,
        ) {
            (true, _, 0xf0b7) => '\u{2022}',
            (_, true, 0xf0a7) => '\u{25aa}',
            (_, true, 0xf0d8) => '\u{27a2}',
            (_, true, 0xf0fc) => '\u{2713}',
            (_, true, 0xf06c) => '\u{26ab}',
            (_, true, 0xf06e) => '\u{25fc}',
            _ => code,
        };
    }
    // A non-legacy font (e.g. OpenSymbol) can carry a Unicode or generic PUA bullet.
    match ch as u32 {
        0xf0b7 => '\u{2022}',
        0xf02d => '-',
        0xe000..=0xf8ff => '\u{2022}',
        _ => ch,
    }
}
