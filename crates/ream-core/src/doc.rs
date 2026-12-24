use std::collections::HashMap;

use quick_xml::events::{BytesStart, Event};

use crate::model::{
    Align, Block, Border, Cell, Doc, Format, Image, Leader, LineRule, PageSetup, Paragraph, Row,
    Run, Section, TabAlign, TabStop, Table, VAlign,
};
use crate::numbering::{NumState, Numbering};
use crate::styles::{apply_rpr, StyleTable};
use crate::theme::Theme;
use crate::xml::{attr, attr_bool, parse_color, reader, unescape};

struct ParaBuild {
    style_id: Option<String>,
    align: Align,
    before: f32,
    after: f32,
    line_rule: LineRule,
    line_explicit: bool,
    first_indent: f32,
    left_indent: f32,
    right_indent: f32,
    num_id: Option<u32>,
    num_ilvl: Option<u8>,
    left_set: bool,
    first_set: bool,
    fmt: Format,
    runs: Vec<Run>,
    in_table: bool,
    contextual: bool,
    widow: bool,
    keep_next: bool,
    keep_lines: bool,
    auto_space: bool,
    tabs: Vec<TabStop>,
    bookmarks: Vec<Box<str>>,
}

struct RunBuild {
    text: String,
    fmt: Format,
    link: Option<Box<str>>,
    page_ref: Option<Box<str>>,
    note: Option<u32>,
}

struct TblBuild {
    table: Table,
    row: Option<Row>,
    cell: Option<Cell>,
    in_grid: bool,
    in_tbl_borders: bool,
    in_tc_borders: bool,
    outer: Option<f32>,
    inner: Option<f32>,
    tbl_style: Option<String>,
}

impl TblBuild {
    fn new() -> Self {
        TblBuild {
            table: Table {
                cell_pad_l: 5.4,
                cell_pad_r: 5.4,
                cell_pad_tb: 0.0,
                ..Table::default()
            },
            row: None,
            cell: None,
            in_grid: false,
            in_tbl_borders: false,
            in_tc_borders: false,
            outer: None,
            inner: None,
            tbl_style: None,
        }
    }
}

fn twips(e: &BytesStart<'_>, k: &[u8]) -> Option<f32> {
    attr(e, k)
        .and_then(|v| v.parse::<f32>().ok())
        .map(|v| v / 20.0)
}

fn fld_kind_of(instr: &str) -> u8 {
    let u = instr.trim().to_uppercase();
    if u.contains("NUMPAGES") || u.contains("SECTIONPAGES") {
        2
    } else if u.contains("PAGEREF") {
        3
    } else if u.contains("PAGE") {
        1
    } else {
        0
    }
}

/// Bookmark a `PAGEREF` instruction points at, which is the first word after the field name.
fn fld_ref_of(instr: &str) -> Option<Box<str>> {
    instr
        .split_whitespace()
        .nth(1)
        .map(|name| name.trim_matches('"').trim_end_matches('\\').into())
}

fn local_end(q: &[u8]) -> Vec<u8> {
    match q.iter().rposition(|b| *b == b':') {
        Some(i) => q[i + 1..].to_vec(),
        None => q.to_vec(),
    }
}

#[derive(Default)]
struct ImgBuild {
    rid: String,
    w: f32,
    h: f32,
}

struct State {
    theme: Theme,
    /// Image relationship id from `document.xml.rels` to the `word/media` index.
    media: HashMap<String, usize>,
    /// Hyperlink relationship id mapped to its external URI.
    links: HashMap<String, String>,
    /// Target of the `w:hyperlink` being read, copied onto every run inside it; an
    /// external URI, or `#name` for an in-document anchor.
    cur_link: Option<Box<str>>,
    /// Bookmark names read since the last paragraph; the next paragraph owns them.
    bookmarks: Vec<Box<str>>,
    para: Option<ParaBuild>,
    run: Option<RunBuild>,
    img: Option<ImgBuild>,
    tbls: Vec<TblBuild>,
    blocks: Vec<Block>,
    in_ppr: bool,
    in_numpr: bool,
    num_state: Option<NumState>,
    in_t: bool,
    rpr_para: bool,
    page: PageSetup,
    pending_break: bool,
    title_pg: bool,
    /// Finished sections; the last `sectPr` appends on close.
    sec_list: Vec<Section>,
    /// In-paragraph section break: `Block::SectionBreak` follows when the paragraph closes.
    pending_section: Option<usize>,
    in_sect: bool,
    /// `w:type` of the current `sectPr`; empty means nextPage.
    sec_type: String,
    headers: Vec<(String, String)>,
    footers: Vec<(String, String)>,
    in_cell_mar: bool,
    in_tbl_cell_mar: bool,
    in_instr: bool,
    instr_buf: String,
    fld_kind: u8,
    fld_target: Option<Box<str>>,
    fld_out: bool,
    fld_emitted: bool,
    /// Images parsed but not emitted.
    dropped: usize,
    /// Printed number of the footnote whose text is being parsed, set while reading `footnotes.xml`.
    cur_note: Option<u32>,
    /// Footnote id to printed number, assigned in order of first reference.
    note_map: HashMap<u32, u32>,
    /// Footnote ids in order of first reference.
    note_order: Vec<u32>,
}

impl State {
    fn new(theme: &Theme, media: &HashMap<String, usize>, links: &HashMap<String, String>) -> Self {
        State {
            theme: theme.clone(),
            media: media.clone(),
            links: links.clone(),
            cur_link: None,
            bookmarks: Vec::new(),
            para: None,
            run: None,
            img: None,
            tbls: Vec::new(),
            blocks: Vec::new(),
            in_ppr: false,
            in_numpr: false,
            num_state: None,
            in_t: false,
            rpr_para: false,
            page: PageSetup::default(),
            pending_break: false,
            title_pg: false,
            sec_list: Vec::new(),
            pending_section: None,
            in_sect: false,
            sec_type: String::new(),
            headers: Vec::new(),
            footers: Vec::new(),
            in_cell_mar: false,
            in_tbl_cell_mar: false,
            in_instr: false,
            instr_buf: String::new(),
            fld_kind: 0,
            fld_target: None,
            fld_out: false,
            fld_emitted: false,
            dropped: 0,
            cur_note: None,
            note_map: HashMap::new(),
            note_order: Vec::new(),
        }
    }

    /// Printed number of a footnote id; ids are numbered by first reference in the body.
    fn note_number(&mut self, id: u32) -> u32 {
        if let Some(n) = self.note_map.get(&id) {
            return *n;
        }
        let n = self.note_order.len() as u32 + 1;
        self.note_map.insert(id, n);
        self.note_order.push(id);
        n
    }

    fn open(&mut self, name: &[u8], e: &BytesStart<'_>, styles: &StyleTable) {
        match name {
            b"p" => {
                // A paragraph without `pStyle` still inherits the default paragraph style.
                let pd = styles.base_para();
                self.para = Some(ParaBuild {
                    style_id: None,
                    align: pd.align.unwrap_or(Align::Left),
                    before: pd.before.unwrap_or(0.0),
                    after: pd.after.unwrap_or(0.0),
                    line_rule: pd.line_rule.unwrap_or(LineRule::Auto),
                    line_explicit: false,
                    first_indent: pd.first_indent.unwrap_or(0.0),
                    left_indent: pd.left_indent.unwrap_or(0.0),
                    right_indent: pd.right_indent.unwrap_or(0.0),
                    num_id: pd.num_id,
                    num_ilvl: pd.num_ilvl,
                    left_set: pd.left_indent.is_some(),
                    first_set: pd.first_indent.is_some(),
                    fmt: styles.base_format(),
                    runs: Vec::new(),
                    in_table: !self.tbls.is_empty(),
                    contextual: pd.contextual.unwrap_or(false),
                    widow: pd.widow.unwrap_or(true),
                    keep_next: pd.keep_next.unwrap_or(false),
                    keep_lines: pd.keep_lines.unwrap_or(false),
                    auto_space: true,
                    tabs: Vec::new(),
                    bookmarks: std::mem::take(&mut self.bookmarks),
                });
            }
            b"pPr" => self.in_ppr = true,
            b"pStyle" => {
                if let Some(v) = attr(e, b"val") {
                    let pf = styles.resolve_para(&v);
                    let style_line = styles.style_only_para(&v).line_rule;
                    if let Some(pb) = self.para.as_mut() {
                        pb.fmt = styles.resolve(&v);
                        pb.style_id = Some(v);
                        if let Some(x) = pf.before {
                            pb.before = x;
                        }
                        if let Some(x) = pf.after {
                            pb.after = x;
                        }
                        if let Some(x) = style_line {
                            pb.line_rule = x;
                            pb.line_explicit = true;
                        }
                        if let Some(x) = pf.first_indent {
                            pb.first_indent = x;
                            pb.first_set = true;
                        }
                        if let Some(x) = pf.left_indent {
                            pb.left_indent = x;
                            pb.left_set = true;
                        }
                        if pf.num_id.is_some() {
                            pb.num_id = pf.num_id;
                        }
                        if pf.num_ilvl.is_some() {
                            pb.num_ilvl = pf.num_ilvl;
                        }
                        if let Some(x) = pf.right_indent {
                            pb.right_indent = x;
                        }
                        if let Some(x) = pf.align {
                            pb.align = x;
                        }
                        if let Some(x) = pf.contextual {
                            pb.contextual = x;
                        }
                        if let Some(x) = pf.widow {
                            pb.widow = x;
                        }
                        if let Some(x) = pf.keep_next {
                            pb.keep_next = x;
                        }
                        if let Some(x) = pf.keep_lines {
                            pb.keep_lines = x;
                        }
                    }
                }
            }
            b"spacing" if self.in_ppr => {
                if let Some(pb) = self.para.as_mut() {
                    if let Some(v) = twips(e, b"before") {
                        pb.before = v;
                    }
                    if let Some(v) = twips(e, b"after") {
                        pb.after = v;
                    }
                    if let Some(v) = attr(e, b"line").and_then(|v| v.parse::<f32>().ok()) {
                        let pt = v / 20.0;
                        pb.line_explicit = true;
                        pb.line_rule = match attr(e, b"lineRule").as_deref() {
                            Some("exact") => LineRule::Exact(pt),
                            Some("atLeast") => LineRule::AtLeast(pt),
                            _ => LineRule::Multiple(pt / 12.0),
                        };
                    }
                }
            }
            b"ind" if self.in_ppr => {
                if let Some(pb) = self.para.as_mut() {
                    let chars = |k: &[u8]| attr(e, k).and_then(|v| v.parse::<f32>().ok());
                    // 1 char counts as 10.5 pt; explicit twips apply only without a character unit.
                    pb.first_indent = chars(b"firstLineChars")
                        .map(|v| v / 100.0 * 10.5)
                        .or_else(|| twips(e, b"firstLine"))
                        .or_else(|| chars(b"hangingChars").map(|v| -v / 100.0 * 10.5))
                        .or_else(|| twips(e, b"hanging").map(|v| -v))
                        .unwrap_or(0.0);
                    pb.left_indent = chars(b"leftChars")
                        .map(|v| v / 100.0 * 10.5)
                        .or_else(|| twips(e, b"left"))
                        .unwrap_or(0.0);
                    pb.right_indent = chars(b"rightChars")
                        .map(|v| v / 100.0 * 10.5)
                        .or_else(|| twips(e, b"right"))
                        .unwrap_or(0.0);
                    if chars(b"left").is_some() || chars(b"leftChars").is_some() {
                        pb.left_set = true;
                    }
                    if chars(b"firstLine").is_some()
                        || chars(b"firstLineChars").is_some()
                        || chars(b"hanging").is_some()
                        || chars(b"hangingChars").is_some()
                    {
                        pb.first_set = true;
                    }
                }
            }
            b"numPr" if self.in_ppr => self.in_numpr = true,
            b"numId" if self.in_numpr => {
                if let (Some(v), Some(pb)) = (
                    attr(e, b"val").and_then(|s| s.parse::<u32>().ok()),
                    self.para.as_mut(),
                ) {
                    pb.num_id = Some(v);
                }
            }
            b"ilvl" if self.in_numpr => {
                if let (Some(v), Some(pb)) = (
                    attr(e, b"val")
                        .and_then(|s| s.parse::<u8>().ok())
                        .map(|v| v.min(8)),
                    self.para.as_mut(),
                ) {
                    pb.num_ilvl = Some(v);
                }
            }
            b"contextualSpacing" if self.in_ppr => {
                if let Some(pb) = self.para.as_mut() {
                    pb.contextual =
                        !matches!(attr(e, b"val").as_deref(), Some("0") | Some("false"));
                }
            }
            b"autoSpaceDE" | b"autoSpaceDN" if self.in_ppr => {
                if let Some(pb) = self.para.as_mut() {
                    pb.auto_space =
                        !matches!(attr(e, b"val").as_deref(), Some("0") | Some("false"));
                }
            }
            b"widowControl" if self.in_ppr => {
                if let Some(pb) = self.para.as_mut() {
                    pb.widow = !matches!(attr(e, b"val").as_deref(), Some("0") | Some("false"));
                }
            }
            b"keepNext" if self.in_ppr => {
                if let Some(pb) = self.para.as_mut() {
                    pb.keep_next = !matches!(attr(e, b"val").as_deref(), Some("0") | Some("false"));
                }
            }
            b"keepLines" if self.in_ppr => {
                if let Some(pb) = self.para.as_mut() {
                    pb.keep_lines =
                        !matches!(attr(e, b"val").as_deref(), Some("0") | Some("false"));
                }
            }
            b"jc" => {
                if self.in_ppr {
                    if let Some(v) = attr(e, b"val").and_then(|v| Align::from_jc(&v)) {
                        if let Some(pb) = self.para.as_mut() {
                            pb.align = v;
                        }
                    }
                }
            }
            b"r" => {
                let base = self
                    .para
                    .as_ref()
                    .map(|p| p.fmt.clone())
                    .unwrap_or_default();
                self.run = Some(RunBuild {
                    text: String::new(),
                    fmt: base,
                    link: self.cur_link.clone(),
                    page_ref: None,
                    note: None,
                });
            }
            b"hyperlink" => {
                // `w:anchor` names a bookmark in this document, `r:id` an external target.
                self.cur_link = match attr(e, b"anchor") {
                    Some(a) if !a.is_empty() => Some(format!("#{a}").into()),
                    _ => attr(e, b"id")
                        .and_then(|id| self.links.get(&id).cloned())
                        .map(Into::into),
                };
            }
            b"bookmarkStart" => {
                // Word writes `_GoBack` on the caret position; it is not a link target.
                if let Some(n) = attr(e, b"name") {
                    if !n.starts_with("_GoBack") {
                        self.bookmarks.push(n.into());
                    }
                }
            }
            b"rPr" => self.rpr_para = self.in_ppr || self.run.is_none(),
            b"rStyle" => {
                if let Some(v) = attr(e, b"val") {
                    if self.rpr_para {
                        if let Some(pb) = self.para.as_mut() {
                            pb.fmt = styles.resolve_over(&v, &pb.fmt);
                        }
                    } else if let Some(rb) = self.run.as_mut() {
                        rb.fmt = styles.resolve_over(&v, &rb.fmt);
                    }
                }
            }
            b"b" | b"i" | b"u" | b"strike" | b"caps" | b"sz" | b"color" | b"rFonts"
            | b"vertAlign" => {
                if self.rpr_para {
                    if let Some(pb) = self.para.as_mut() {
                        apply_rpr(&mut pb.fmt, name, e, &self.theme);
                    }
                } else if let Some(rb) = self.run.as_mut() {
                    apply_rpr(&mut rb.fmt, name, e, &self.theme);
                }
            }
            b"footnoteReference" => {
                // The reference mark prints the footnote number; the id only links to its text.
                if let Some(id) = attr(e, b"id").and_then(|v| v.parse::<u32>().ok()) {
                    if id > 0 {
                        let n = self.note_number(id);
                        if let Some(rb) = self.run.as_mut() {
                            rb.text.push_str(&n.to_string());
                            rb.note = Some(n);
                        }
                    }
                }
            }
            b"footnoteRef" => {
                // Inside the footnote text this stands for the note's own number.
                if let Some(n) = self.cur_note {
                    if let Some(rb) = self.run.as_mut() {
                        rb.text.push_str(&n.to_string());
                    }
                }
            }
            b"t" => self.in_t = true,
            b"tab" => {
                // `w:tab` inside `pPr` defines a tab stop; inside a run it is the tab character.
                if self.in_ppr {
                    if let Some(pos) = attr(e, b"pos").and_then(|v| v.parse::<f32>().ok()) {
                        let val = attr(e, b"val").unwrap_or_default();
                        if val != "bar" && val != "clear" {
                            let align = match val.as_str() {
                                "center" => TabAlign::Center,
                                "right" => TabAlign::Right,
                                "decimal" => TabAlign::Decimal,
                                _ => TabAlign::Left,
                            };
                            let leader = match attr(e, b"leader").unwrap_or_default().as_str() {
                                "dot" => Leader::Dot,
                                "hyphen" => Leader::Hyphen,
                                "underscore" => Leader::Underscore,
                                "middleDot" => Leader::MidDot,
                                _ => Leader::None,
                            };
                            if let Some(pb) = self.para.as_mut() {
                                pb.tabs.push(TabStop {
                                    pos: pos / 20.0,
                                    align,
                                    leader,
                                });
                            }
                        }
                    }
                } else if let Some(rb) = self.run.as_mut() {
                    rb.text.push('\t');
                }
            }
            b"br" => {
                if attr(e, b"type").as_deref() == Some("page") {
                    self.pending_break = true;
                } else if let Some(rb) = self.run.as_mut() {
                    rb.text.push('\n');
                }
            }
            b"drawing" => self.img = Some(ImgBuild::default()),
            b"blip" => {
                if let (Some(v), Some(i)) = (attr(e, b"embed"), self.img.as_mut()) {
                    i.rid = v;
                }
            }
            b"extent" => {
                if let Some(i) = self.img.as_mut() {
                    // EMU to pt: 914400 EMU per inch.
                    let emu = |k: &[u8]| attr(e, k).and_then(|v| v.parse::<f32>().ok());
                    if let (Some(cx), Some(cy)) = (emu(b"cx"), emu(b"cy")) {
                        i.w = cx / 12700.0;
                        i.h = cy / 12700.0;
                    }
                }
            }
            b"tbl" => self.tbls.push(TblBuild::new()),
            b"tblGrid" => {
                if let Some(t) = self.tbls.last_mut() {
                    t.in_grid = true;
                }
            }
            b"gridCol" => {
                if let Some(t) = self.tbls.last_mut() {
                    if t.in_grid {
                        if let Some(w) = twips(e, b"w") {
                            t.table.cols.push(w);
                        }
                    }
                }
            }
            b"tblW" => {
                if let Some(t) = self.tbls.last_mut() {
                    if let Some(v) = attr(e, b"type") {
                        if v == "pct" {
                            if let Some(p) = attr(e, b"w").and_then(|x| x.parse::<f32>().ok()) {
                                t.table.pct = Some(p / 5000.0);
                            }
                        } else if let Some(w) = twips(e, b"w") {
                            t.table.width = Some(w);
                        }
                    }
                }
            }
            b"tblInd" => {
                if let Some(t) = self.tbls.last_mut() {
                    if attr(e, b"type").as_deref() != Some("pct") {
                        t.table.indent = twips(e, b"w");
                    }
                }
            }
            b"tblBorders" => {
                if let Some(t) = self.tbls.last_mut() {
                    t.in_tbl_borders = true;
                }
            }
            b"tcBorders" => {
                if let Some(t) = self.tbls.last_mut() {
                    t.in_tc_borders = true;
                    t.in_tbl_borders = false;
                }
            }
            b"tblCellMar" => {
                self.in_cell_mar = true;
                self.in_tbl_cell_mar = true;
            }
            b"tblStyle" => {
                if let Some(t) = self.tbls.last_mut() {
                    t.tbl_style = attr(e, b"val");
                }
            }
            b"tcW" => {
                if let Some(t) = self.tbls.last_mut() {
                    if let Some(c) = t.cell.as_mut() {
                        if let Some(v) = attr(e, b"type") {
                            if v != "pct" {
                                c.width = twips(e, b"w");
                            }
                        }
                    }
                }
            }
            b"gridSpan" => {
                if let Some(t) = self.tbls.last_mut() {
                    if let Some(c) = t.cell.as_mut() {
                        if let Some(v) = attr(e, b"val").and_then(|x| x.parse::<usize>().ok()) {
                            c.span = v.max(1);
                        }
                    }
                }
            }
            b"vAlign" => {
                if let Some(t) = self.tbls.last_mut() {
                    if let Some(c) = t.cell.as_mut() {
                        c.valign = match attr(e, b"val").as_deref() {
                            Some("center") => VAlign::Center,
                            Some("bottom") => VAlign::Bottom,
                            _ => VAlign::Top,
                        };
                    }
                }
            }
            b"vMerge" => {
                if let Some(t) = self.tbls.last_mut() {
                    if let Some(c) = t.cell.as_mut() {
                        c.vmerge = Some(matches!(attr(e, b"val").as_deref(), Some("restart")));
                    }
                }
            }
            b"tblHeader" => {
                if attr_bool(e).unwrap_or(true) {
                    if let Some(t) = self.tbls.last_mut() {
                        if let Some(r) = t.row.as_mut() {
                            r.header = true;
                        }
                    }
                }
            }
            b"shd" => {
                if !self.in_ppr {
                    if let Some(c) = self.tbls.last_mut().and_then(|t| t.cell.as_mut()) {
                        if attr(e, b"val").as_deref() != Some("nil") {
                            c.shade = attr(e, b"fill").and_then(|v| parse_color(&v));
                        }
                    }
                }
            }
            b"tcMar" => {
                self.in_cell_mar = true;
                self.in_tbl_cell_mar = false;
            }
            b"left" | b"right" | b"top" | b"bottom" if self.in_cell_mar => {
                if let Some(v) = twips(e, b"w") {
                    if self.in_tbl_cell_mar {
                        if let Some(t) = self.tbls.last_mut() {
                            match name {
                                b"left" => t.table.cell_pad_l = v,
                                b"right" => t.table.cell_pad_r = v,
                                _ => t.table.cell_pad_tb = v,
                            }
                        }
                    } else if let Some(c) = self.tbls.last_mut().and_then(|t| t.cell.as_mut()) {
                        match name {
                            b"left" => c.pad_l = Some(v),
                            b"right" => c.pad_r = Some(v),
                            b"top" => c.pad_tb = Some(v),
                            _ => c.pad_tb = Some(c.pad_tb.unwrap_or(0.0).max(v)),
                        }
                    }
                }
            }
            b"trHeight" => {
                if let Some(t) = self.tbls.last_mut() {
                    if let Some(r) = t.row.as_mut() {
                        r.height = twips(e, b"val");
                        r.at_least = attr(e, b"hRule").as_deref() != Some("exact");
                    }
                }
            }
            b"cantSplit" => {
                if attr_bool(e).unwrap_or(true) {
                    if let Some(r) = self.tbls.last_mut().and_then(|t| t.row.as_mut()) {
                        r.no_split = true;
                    }
                }
            }
            b"sectPr" => {
                self.in_sect = true;
                self.sec_type.clear();
            }
            b"type" if self.in_sect => {
                if let Some(v) = attr(e, b"val") {
                    self.sec_type = v;
                }
            }
            b"instrText" => self.in_instr = true,
            b"fldChar" => match attr(e, b"fldCharType").as_deref() {
                Some("begin") => {
                    self.fld_out = false;
                    self.fld_emitted = false;
                    self.fld_kind = 0;
                    self.fld_target = None;
                }
                Some("separate") => {
                    self.fld_out = true;
                    self.fld_emitted = false;
                }
                Some("end") => {
                    self.fld_out = false;
                    self.fld_kind = 0;
                    self.fld_target = None;
                }
                _ => {}
            },
            b"fldSimple" => {
                // A simple field holds one instruction and already counts as inside the output region.
                if let Some(v) = attr(e, b"instr") {
                    self.fld_kind = fld_kind_of(&v);
                    self.fld_target = fld_ref_of(&v);
                    self.fld_out = self.fld_kind > 0;
                    self.fld_emitted = false;
                }
            }
            b"titlePg" => self.title_pg = true,
            b"headerReference" => {
                if let (Some(kind), Some(id)) = (attr(e, b"type"), attr(e, b"id")) {
                    self.headers.push((kind, id));
                }
            }
            b"footerReference" => {
                if let (Some(kind), Some(id)) = (attr(e, b"type"), attr(e, b"id")) {
                    self.footers.push((kind, id));
                }
            }
            b"pgSz" => {
                let w = attr(e, b"w").and_then(|v| v.parse::<f32>().ok());
                let h = attr(e, b"h").and_then(|v| v.parse::<f32>().ok());
                if let Some(w) = w {
                    self.page.width = w / 20.0;
                }
                if let Some(h) = h {
                    self.page.height = h / 20.0;
                }
                if attr(e, b"orient").as_deref() == Some("landscape") {
                    self.page.landscape = true;
                }
            }
            b"pgMar" => {
                let tw = |k: &[u8], d: f32| -> f32 {
                    attr(e, k)
                        .and_then(|v| v.parse::<f32>().ok())
                        .map(|v| v / 20.0)
                        .unwrap_or(d)
                };
                self.page.margin_top = tw(b"top", self.page.margin_top);
                self.page.margin_right = tw(b"right", self.page.margin_right);
                self.page.margin_bottom = tw(b"bottom", self.page.margin_bottom);
                self.page.margin_left = tw(b"left", self.page.margin_left);
                self.page.header_dist = tw(b"header", self.page.header_dist);
                self.page.footer_dist = tw(b"footer", self.page.footer_dist);
            }
            b"docGrid" if self.in_sect => {
                // Only `type="lines"` pins text baselines to whole line pitches; other types leave flow alone.
                self.page.grid = match attr(e, b"type").as_deref() {
                    Some("lines") => twips(e, b"linePitch").filter(|p| *p > 0.0),
                    _ => None,
                };
            }
            b"tr" => {
                if let Some(t) = self.tbls.last_mut() {
                    t.table.rows += 1;
                    t.row = Some(Row::default());
                }
            }
            b"tc" => {
                if let Some(t) = self.tbls.last_mut() {
                    t.table.cells += 1;
                    t.cell = Some(Cell {
                        span: 1,
                        ..Cell::default()
                    });
                }
            }
            b"top" | b"left" | b"bottom" | b"right" | b"insideH" | b"insideV" => {
                if let Some(t) = self.tbls.last_mut() {
                    if t.in_tbl_borders || t.in_tc_borders {
                        let w = match attr(e, b"val").as_deref() {
                            Some("none") | Some("nil") => 0.0,
                            _ => attr(e, b"sz")
                                .and_then(|v| v.parse::<f32>().ok())
                                .map(|v| v / 8.0)
                                .unwrap_or(0.5),
                        };
                        if t.in_tc_borders {
                            let idx = match name {
                                b"top" => Some(0),
                                b"left" => Some(1),
                                b"bottom" => Some(2),
                                b"right" => Some(3),
                                _ => None,
                            };
                            if let (Some(idx), Some(c)) = (idx, t.cell.as_mut()) {
                                c.borders[idx] = Some(w);
                            }
                        } else {
                            let inner = name == b"insideH" || name == b"insideV";
                            let slot = if inner { &mut t.inner } else { &mut t.outer };
                            *slot = Some(slot.unwrap_or(0.0).max(w));
                        }
                    }
                }
            }
            _ => {}
        }
    }

    /// Close the current paragraph and reopen a continuation, to insert an image or another block mid-paragraph.
    fn push_text(&mut self, s: &str) {
        if self.in_instr {
            self.instr_buf.push_str(s);
            return;
        }
        if self.fld_out && self.fld_kind > 0 {
            // Replace the cached field result with one placeholder character.
            if !self.fld_emitted {
                if let Some(rb) = self.run.as_mut() {
                    rb.text
                        .push(if self.fld_kind == 2 { '\u{3}' } else { '\u{2}' });
                    if self.fld_kind == 3 {
                        rb.page_ref = self.fld_target.clone();
                    }
                }
                self.fld_emitted = true;
            }
            return;
        }
        if let Some(rb) = self.run.as_mut() {
            rb.text.push_str(s);
        }
    }

    fn close(&mut self, name: &[u8], styles: &StyleTable) {
        if name == b"tcMar" || name == b"tblCellMar" {
            self.in_cell_mar = false;
            self.in_tbl_cell_mar = false;
            return;
        }
        if name == b"instrText" {
            if self.in_instr {
                self.fld_kind = fld_kind_of(&self.instr_buf);
                self.fld_target = fld_ref_of(&self.instr_buf);
                self.fld_out = self.fld_kind > 0;
                self.fld_emitted = false;
                self.in_instr = false;
                self.instr_buf.clear();
            }
            return;
        }
        match name {
            b"drawing" => {
                let Some(i) = self.img.take() else { return };
                // Missing relationship or unsupported format: empty `a:blip`, GIF/EMF/WMF, or a floating image carried by VML.
                let Some(&id) = self.media.get(&i.rid) else {
                    self.dropped += 1;
                    return;
                };
                if i.w <= 0.0 || i.h <= 0.0 {
                    self.dropped += 1;
                    return;
                }
                // Images inside table cells stay out of layout.
                if !self.tbls.is_empty() {
                    self.dropped += 1;
                    return;
                }
                let fmt = self.run.as_ref().map(|r| r.fmt.clone()).unwrap_or_default();
                match self.para.as_mut() {
                    // In-paragraph images lay out inline, sharing the baseline with surrounding text.
                    Some(pb) => pb.runs.push(Run {
                        text: String::new(),
                        format: fmt,
                        link: None,
                        page_ref: None,
                        note: None,
                        image: Some(Image {
                            id,
                            w: i.w,
                            h: i.h,
                            align: Align::Left,
                        }),
                    }),
                    None => {
                        let align = Align::Left;
                        self.blocks.push(Block::Image(Image {
                            id,
                            w: i.w,
                            h: i.h,
                            align,
                        }));
                    }
                }
            }
            b"t" => self.in_t = false,
            b"numPr" => self.in_numpr = false,
            b"pPr" => {
                self.in_ppr = false;
                self.rpr_para = false;
                self.in_numpr = false;
            }
            b"r" => {
                if let (Some(mut rb), Some(pb)) = (self.run.take(), self.para.as_mut()) {
                    if rb.fmt.caps.unwrap_or(false) {
                        rb.text = rb.text.to_uppercase();
                    }
                    if !rb.text.is_empty() {
                        pb.runs.push(Run {
                            text: rb.text,
                            format: rb.fmt,
                            image: None,
                            link: rb.link,
                            page_ref: rb.page_ref,
                            note: rb.note,
                        });
                    }
                }
            }
            b"hyperlink" => self.cur_link = None,
            b"sectPr" => {
                // `sectPr` inside `pPr` ends this section and later content belongs to the next; the `body`-level one only closes the last section.
                let sec = Section {
                    page: self.page,
                    header_refs: std::mem::take(&mut self.headers),
                    footer_refs: std::mem::take(&mut self.footers),
                    header_slot: [None; 3],
                    footer_slot: [None; 3],
                    title_pg: std::mem::take(&mut self.title_pg),
                    continuous: std::mem::take(&mut self.sec_type) == "continuous",
                };
                self.sec_list.push(sec);
                // A `sectPr` inside a paragraph ends the section and later content belongs to the next; the `body`-level one does not break the page.
                self.pending_section = if self.in_ppr {
                    Some(self.sec_list.len())
                } else {
                    None
                };
                self.in_sect = false;
            }
            b"p" => {
                if let Some(pb) = self.para.take() {
                    // An empty paragraph carrying only a section break takes no line; Word leaves no height either.
                    let only_break = self.pending_section.is_some()
                        && pb
                            .runs
                            .iter()
                            .all(|r| r.text.is_empty() && r.image.is_none());
                    // A table style's `pPr` line spacing overrides `docDefaults` inside its cells,
                    // unless the paragraph itself or its paragraph style set `w:line`.
                    let mut line_rule = pb.line_rule;
                    if pb.in_table && !pb.line_explicit {
                        if let Some(tb) = self.tbls.iter().rev().find(|t| t.cell.is_some()) {
                            let tsid = tb
                                .tbl_style
                                .clone()
                                .or_else(|| styles.default_table.clone());
                            if let Some(tsid) = tsid {
                                if let Some(lr) = styles.style_only_para(&tsid).line_rule {
                                    line_rule = lr;
                                }
                            }
                        }
                    }
                    let (num_id, num_ilvl, left_set, first_set) =
                        (pb.num_id, pb.num_ilvl, pb.left_set, pb.first_set);
                    let mut p = Paragraph {
                        style_id: pb.style_id,
                        align: pb.align,
                        before: pb.before,
                        after: pb.after,
                        line_rule,
                        first_indent: pb.first_indent,
                        left_indent: pb.left_indent,
                        right_indent: pb.right_indent,
                        runs: pb.runs,
                        in_table: pb.in_table,
                        contextual: pb.contextual,
                        widow: pb.widow,
                        keep_next: pb.keep_next,
                        keep_lines: pb.keep_lines,
                        auto_space: pb.auto_space,
                        tabs: {
                            let mut t = pb.tabs;
                            t.sort_by(|a, b| a.pos.total_cmp(&b.pos));
                            t
                        },
                        bookmarks: pb.bookmarks,
                        mark: pb.fmt,
                    };
                    if !only_break {
                        if let Some(ns) = self.num_state.as_mut() {
                            ns.apply(&mut p, num_id, num_ilvl, left_set, first_set);
                        }
                    }
                    match self.tbls.last_mut().and_then(|t| t.cell.as_mut()) {
                        Some(c) => c.paras.push(p),
                        None if !only_break => self.blocks.push(Block::Para(p)),
                        None => {}
                    }
                    if std::mem::take(&mut self.pending_break) {
                        self.blocks.push(Block::PageBreak);
                    }
                    if let Some(k) = self.pending_section.take() {
                        self.blocks.push(Block::SectionBreak(k));
                    }
                }
            }
            b"tblGrid" => {
                if let Some(t) = self.tbls.last_mut() {
                    t.in_grid = false;
                }
            }
            b"tblBorders" => {
                if let Some(t) = self.tbls.last_mut() {
                    t.in_tbl_borders = false;
                }
            }
            b"tcBorders" => {
                if let Some(t) = self.tbls.last_mut() {
                    t.in_tc_borders = false;
                }
            }
            b"tc" => {
                if let Some(t) = self.tbls.last_mut() {
                    if let (Some(c), Some(r)) = (t.cell.take(), t.row.as_mut()) {
                        r.cells.push(c);
                    }
                }
            }
            b"tr" => {
                if let Some(t) = self.tbls.last_mut() {
                    if let Some(r) = t.row.take() {
                        t.table.row_items.push(r);
                    }
                }
            }
            b"tbl" => {
                let last = self.tbls.pop();
                match last {
                    Some(mut t) if self.tbls.is_empty() => {
                        t.table.border = Border {
                            outer: t.outer.unwrap_or(0.5),
                            inner: t.inner.unwrap_or(0.5),
                        };
                        self.blocks.push(Block::Table(t.table));
                    }
                    // Nested tables stay out of layout; their cell text merges into the outer cell so no text is lost.
                    Some(t) => {
                        let mut paras: Vec<Paragraph> = Vec::new();
                        for r in &t.table.row_items {
                            for c in &r.cells {
                                paras.extend(c.paras.iter().cloned());
                            }
                        }
                        // Merge straight into the outermost cell, avoiding per-level copies that blow up on deep nesting.
                        match self.tbls.first_mut().and_then(|x| x.cell.as_mut()) {
                            Some(parent) => parent.paras.extend(paras),
                            None => {
                                for p in paras {
                                    self.blocks.push(Block::Para(p));
                                }
                            }
                        }
                    }
                    None => {}
                }
            }
            _ => {}
        }
    }
}

pub fn parse_document(
    xml: &str,
    styles: &StyleTable,
    theme: &Theme,
    media: &HashMap<String, usize>,
) -> Doc {
    parse_document_full(xml, styles, theme, media, &HashMap::new(), None)
}

/// Same parse, with `w:hyperlink` targets resolved through `document.xml.rels`.
pub fn parse_document_with_links(
    xml: &str,
    styles: &StyleTable,
    theme: &Theme,
    media: &HashMap<String, usize>,
    links: &HashMap<String, String>,
) -> Doc {
    parse_document_full(xml, styles, theme, media, links, None)
}

/// Parse with optional list numbering applied once as runs and indents.
pub fn parse_document_full(
    xml: &str,
    styles: &StyleTable,
    theme: &Theme,
    media: &HashMap<String, usize>,
    links: &HashMap<String, String>,
    numbering: Option<Numbering>,
) -> Doc {
    let mut st = State::new(theme, media, links);
    st.num_state = numbering.map(NumState::new);
    let mut body_open = false;
    let mut r = reader(xml);
    while let Ok(ev) = r.read_event() {
        match ev {
            Event::Start(e) => {
                let name = e.local_name().as_ref().to_vec();
                // Header and footer parts root at hdr/ftr, with no body wrapper.
                if name == b"body" || name == b"hdr" || name == b"ftr" {
                    body_open = true;
                    continue;
                }
                if body_open {
                    st.open(&name, &e, styles);
                }
            }
            Event::Empty(e) => {
                let name = e.local_name().as_ref().to_vec();
                if body_open {
                    st.open(&name, &e, styles);
                    st.close(&name, styles);
                }
            }
            Event::Text(t) => {
                if st.in_t || st.in_instr {
                    let s = unescape(&String::from_utf8_lossy(t.as_ref()));
                    st.push_text(&s);
                }
            }
            Event::CData(t) => {
                if st.in_t || st.in_instr {
                    let s = String::from_utf8_lossy(t.as_ref()).into_owned();
                    st.push_text(&s);
                }
            }
            Event::End(e) => {
                let name = local_end(e.name().as_ref());
                if name == b"body" || name == b"hdr" || name == b"ftr" {
                    break;
                }
                if body_open {
                    st.close(&name, styles);
                }
            }
            Event::Eof => break,
            _ => {}
        }
    }
    let secs = if st.sec_list.is_empty() {
        vec![Section {
            page: st.page,
            header_refs: st.headers,
            footer_refs: st.footers,
            header_slot: [None; 3],
            footer_slot: [None; 3],
            title_pg: st.title_pg,
            continuous: false,
        }]
    } else {
        st.sec_list
    };
    let page = secs[0].page;
    Doc {
        blocks: st.blocks,
        page,
        sections: secs,
        headers: Vec::new(),
        footers: Vec::new(),
        even_odd: false,
        dropped_images: st.dropped,
        default_tab: 36.0,
        footnotes: HashMap::new(),
        note_order: st.note_order,
        note_sep_size: 0.0,
    }
}

/// Footnote text of `word/footnotes.xml`, keyed by printed number. Separator notes carry a
/// type and share none of the text, so they are skipped.
pub fn parse_footnotes(
    xml: &str,
    styles: &StyleTable,
    theme: &Theme,
    media: &HashMap<String, usize>,
    links: &HashMap<String, String>,
    numbers: &HashMap<u32, u32>,
) -> HashMap<u32, Vec<Block>> {
    let mut st = State::new(theme, media, links);
    let mut out = HashMap::new();
    let mut cur: Option<u32> = None;
    let mut r = reader(xml);
    while let Ok(ev) = r.read_event() {
        match ev {
            Event::Start(e) => {
                let name = e.local_name().as_ref().to_vec();
                if name == b"footnote" {
                    let id = attr(&e, b"id").and_then(|v| v.parse::<u32>().ok());
                    let typed = attr(&e, b"type").is_some_and(|v| !v.is_empty() && v != "normal");
                    cur = match id {
                        Some(id) if !typed => numbers.get(&id).copied(),
                        _ => None,
                    };
                    st.blocks.clear();
                    st.cur_note = cur;
                }
                st.open(&name, &e, styles);
            }
            Event::Empty(e) => {
                let name = e.local_name().as_ref().to_vec();
                st.open(&name, &e, styles);
                st.close(&name, styles);
            }
            Event::Text(t) => {
                if st.in_t || st.in_instr {
                    let s = unescape(&String::from_utf8_lossy(t.as_ref()));
                    st.push_text(&s);
                }
            }
            Event::CData(t) => {
                if st.in_t || st.in_instr {
                    let s = String::from_utf8_lossy(t.as_ref()).into_owned();
                    st.push_text(&s);
                }
            }
            Event::End(e) => {
                let name = local_end(e.name().as_ref());
                if name == b"footnote" {
                    if let Some(n) = cur.take() {
                        out.insert(n, std::mem::take(&mut st.blocks));
                    }
                    st.cur_note = None;
                    continue;
                }
                st.close(&name, styles);
            }
            Event::Eof => break,
            _ => {}
        }
    }
    out
}
