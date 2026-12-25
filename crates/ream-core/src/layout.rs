use std::collections::HashMap;

use crate::font::{FontSet, Metrics};
use crate::model::{
    Align, AnchorAlign, AnchorFrom, Block, Cell, Doc, Format, HeaderShape, HeaderShapeKind, Leader,
    LineRule, PageNumFmt, PageSetup, Run, SectBreak, Section, TabAlign, TabStop, Table,
    TextWatermark, VAlign, Vert,
};
use crate::numbering::format_num;

/// Marker for `Glyph::note` on glyphs that carry no footnote reference.
pub const NO_NOTE: u16 = u16::MAX;

/// Separator line width above the footnote area, in pt: Word draws a fixed two inches.
const NOTE_SEP_WIDTH: f32 = 144.0;

/// Superscript and subscript size: 65 % of the run size rounded to half a point, as Word renders
/// it. The half-point rounding meets exact halves such as 15 pt x 0.65 = 9.75 from below.
fn script_size(base: f32) -> f32 {
    ((base * 0.65 * 2.0 - 1e-4).round().max(2.0)) / 2.0
}

/// CJK script size: half of the run size after rounding the run size to whole points, floor 2 pt.
fn cjk_script_size(base: f32) -> f32 {
    (base.round() * 0.5).max(2.0)
}

/// CJK subscript drop: half-point steps from `base / 8` rounded to an integer, floor 0.5 pt.
fn cjk_sub_drop(base: f32) -> f32 {
    ((base / 8.0).round() * 0.5).max(0.5)
}

/// Per-glyph `(size, rise, pos_rise)` for the resolved font slot. CJK superscripts rise by their
/// scaled size; `w:position` adds a half-point baseline shift without changing the script size.
fn run_glyph_metrics(
    base: f32,
    vert: Option<Vert>,
    position: Option<i32>,
    cjk: bool,
) -> (f32, f32, f32) {
    let (size, mut rise) = match vert {
        Some(Vert::Superscript) if cjk => {
            let s = cjk_script_size(base);
            (s, s)
        }
        Some(Vert::Subscript) if cjk => (cjk_script_size(base), -cjk_sub_drop(base)),
        Some(Vert::Superscript) => {
            let s = script_size(base);
            (s, base - s)
        }
        Some(Vert::Subscript) => (script_size(base), -(base * 0.1)),
        _ => (base, 0.0),
    };
    let pos_rise = position.map(|p| p as f32 / 2.0).unwrap_or(0.0);
    rise += pos_rise;
    (size, rise, pos_rise)
}

/// Word single spacing, as a multiplier over the font metrics.
///
/// From Word-exported PDFs: Deng at 10/11/12/18 pt gives 13.56/14.88/16.20/24.36 pt,
/// Microsoft YaHei at 11 pt gives 18.84 pt; both are 1.298 x (ascent - descent + lineGap).
/// 1.5 lines scales that value, while `w:lineRule="exact"` takes `w:line` in points.
pub const WORD_LINE_HEADROOM: f32 = 1.298;

/// (Minimum word-space ratio, max relative line-width overrun) for justified body paragraphs.
const BODY_SQUEEZE: (f32, f32) = (0.75, 0.020);
/// Squeeze band for justified footnote paragraphs, which use tighter line fit near the page bottom.
const FOOTNOTE_SQUEEZE: (f32, f32) = (0.70, 0.018);
/// Squeeze band for justified lines inside table cells.
const CELL_SQUEEZE: (f32, f32) = (0.75, 0.018);

pub const DEC_BOLD: u8 = 1;
pub const DEC_ITALIC: u8 = 2;
pub const DEC_UNDERLINE: u8 = 4;
pub const DEC_STRIKE: u8 = 8;

#[derive(Clone)]
pub struct Glyph {
    pub gid: u16,
    pub ch: char,
    /// Index into `Layout::links`, `u16::MAX` when the glyph belongs to no hyperlink.
    pub link: u16,
    /// Font slot, selecting the PDF font resource.
    pub slot: u8,
    /// Offset from the text-area left edge.
    pub x: f32,
    pub adv: f32,
    pub size: f32,
    pub dec: u8,
    /// Baseline shift for superscripts and subscripts, in pt.
    pub rise: f32,
    /// `w:position` baseline offset in pt (positive = up), kept for line-box envelope sizing.
    pub pos_rise: f32,
    /// Footnote number whose reference mark this glyph is, or `NO_NOTE`.
    pub note: u16,
    /// Text fill color 0xRRGGBB; `None` paints default black.
    pub color: Option<u32>,
}

/// Hyperlink targets of the document, indexed by `Glyph::link`.
#[derive(Default)]
pub struct Links {
    pub uris: Vec<Box<str>>,
}

impl Links {
    fn id(&mut self, uri: &str) -> u16 {
        if let Some(i) = self.uris.iter().position(|u| &**u == uri) {
            return i as u16;
        }
        if self.uris.len() >= u16::MAX as usize {
            return u16::MAX;
        }
        self.uris.push(uri.into());
        (self.uris.len() - 1) as u16
    }
}

fn dec_of(f: &Format) -> u8 {
    let mut d = 0;
    if f.bold == Some(true) {
        d |= DEC_BOLD;
    }
    if f.italic == Some(true) {
        d |= DEC_ITALIC;
    }
    if f.underline == Some(true) {
        d |= DEC_UNDERLINE;
    }
    if f.strike == Some(true) {
        d |= DEC_STRIKE;
    }
    d
}

#[derive(Clone)]
pub struct Line {
    /// Baseline y, origin at the page bottom-left.
    pub baseline: f32,
    pub size: f32,
    pub glyphs: Vec<Glyph>,
}

/// Table border, origin at the page bottom-left.
#[derive(Clone)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub lw: f32,
    /// Fill 0xRRGGBB; `lw` of 0 fills without stroking.
    pub fill: Option<u32>,
}

/// Placed image, origin at the page bottom-left.
#[derive(Clone)]
pub struct PlacedImage {
    pub id: usize,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    /// Clockwise rotation around the image box centre in degrees.
    pub rotation: f32,
    /// Source crop fractions l/t/r/b (`a:srcRect`, 0..1).
    pub crop: [f32; 4],
}

/// Rotated text watermark, drawn behind the page text. `glyphs` sit on a baseline at the origin
/// with `x` centered on the text ink box; `hscale` stretches glyphs and advances horizontally.
#[derive(Clone)]
pub struct PageMark {
    pub glyphs: Vec<Glyph>,
    pub size: f32,
    pub hscale: f32,
    /// Counter-clockwise rotation in PDF page coordinates, in degrees.
    pub rotation: f32,
    /// Baseline origin in PDF page coordinates.
    pub x: f32,
    pub y: f32,
    pub color: u32,
    pub alpha: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShapeGeometry {
    Rect,
    Ellipse,
    RoundRect,
}

/// Floating header/footer shape painted on the page in PDF page coordinates (origin bottom-left).
#[derive(Clone)]
pub enum PageGraphic {
    Rect {
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        geometry: ShapeGeometry,
        /// Explicit rounded-corner radius; zero selects the geometry default.
        round_radius: f32,
        /// Clockwise rotation in degrees about the shape centre.
        rotation: f32,
        fill: Option<(u32, f32)>,
        /// RGB, alpha, stroke width in pt.
        stroke: Option<(u32, f32, f32)>,
    },
    Line {
        x1: f32,
        y1: f32,
        x2: f32,
        y2: f32,
        color: u32,
        alpha: f32,
        width: f32,
    },
}

pub struct Page {
    pub lines: Vec<Line>,
    pub rects: Vec<Rect>,
    pub images: Vec<PlacedImage>,
    pub marks: Vec<PageMark>,
    /// Header/footer floating shapes (rectangles, rules) painted below text.
    pub graphics: Vec<PageGraphic>,
    /// Page geometry of the section this page belongs to.
    pub setup: PageSetup,
    /// Section index owning this page's header and footer slots (first section on the page).
    pub sec: usize,
    /// Whether this page is its section's starting page (used for `titlePg`).
    pub first_of_sec: bool,
    /// Odd/even section-break filler page: blank body and no header or footer, as in Word's PDF export.
    pub no_hf: bool,
    /// Printed page number shown by the `PAGE` field on this page.
    pub page_num: i32,
}

pub struct Layout {
    pub pages: Vec<Page>,
    pub page: PageSetup,
    pub links: Links,
    /// Bookmark name and the index of the page holding its paragraph.
    pub anchors: Vec<(Box<str>, u32)>,
}

#[derive(Default, Clone, Copy)]
pub struct Stats {
    pub pages: usize,
    pub lines: usize,
    pub glyphs: usize,
    pub tables: usize,
    pub skipped_tables: usize,
    pub images: usize,
    pub skipped_images: usize,
}

const NO_LINE_START: &[char] = &[
    '，', '。', '、', '；', '：', '？', '！', '）', '】', '》', '」', '』', '”', '’', '%', '‰',
    '…', '·',
];

const NO_LINE_END: &[char] = &['（', '【', '《', '「', '『', '“', '‘'];

#[derive(Clone)]
struct RawLine {
    glyphs: Vec<Glyph>,
    /// Inline image: `x` from the line start, bottom edge on the baseline.
    images: Vec<(f32, f32, f32, usize)>,
    /// Tallest inline image in the line, used for baseline placement.
    img_h: f32,
    size: f32,
    /// Font slot sizing an empty line's line box; glyph-bearing lines take their first glyph's slot.
    slot_hint: usize,
    /// Line height: the largest per-glyph font metric in the line.
    lh: f32,
    align: Align,
    width: f32,
}

/// Han test deciding whether a character takes the East Asian or Latin font.
pub(crate) fn is_cjk(ch: char) -> bool {
    matches!(ch,
        '\u{2E80}'..='\u{9FFF}'
        | '\u{F900}'..='\u{FAFF}'
        | '\u{FE30}'..='\u{FE4F}'
        | '\u{FF00}'..='\u{FFEF}'
    )
}

/// Font set of the current document, built from `FontSet` and the font-name mapping.
struct Fonts<'a> {
    faces: Vec<Option<ttf_parser::Face<'a>>>,
    metrics: Vec<Metrics>,
    base_lh: Vec<f32>,
    /// Horizontal non-cross-stream `kern` subtables per slot, borrowed from the font data.
    kern_subs: Vec<Vec<ttf_parser::kern::Subtable<'a>>>,
    /// True when the face has Han coverage; script scaling follows the drawing face slot.
    cjk_face: Vec<bool>,
    names: &'a HashMap<String, usize>,
    variants: &'a HashMap<(usize, bool, bool), usize>,
    /// Normalized file stems of loaded faces in slot order, for script-preferred fallbacks.
    stems: Vec<String>,
    /// `(substitute slot, JIS coverage slot)` when MS Mincho falls back to Song outlines.
    mincho_sub: Option<(usize, usize)>,
}

fn is_mincho_name(name: &str) -> bool {
    let s: String = name
        .chars()
        .filter(|c| !c.is_whitespace())
        .flat_map(char::to_lowercase)
        .collect();
    matches!(s.as_str(), "msmincho" | "ｍｓ明朝" | "ms明朝")
}

impl<'a> Fonts<'a> {
    fn new(set: &'a FontSet, names: &'a HashMap<String, usize>) -> Fonts<'a> {
        let faces = set.faces();
        let fallback = Metrics {
            upem: 1000.0,
            ascent: 0.75,
            descender: -0.25,
            line_gap: 0.0,
        };
        let metrics: Vec<Metrics> = faces
            .iter()
            .map(|f| f.as_ref().map(Metrics::of).unwrap_or(fallback))
            .collect();
        let cjk_face: Vec<bool> = faces
            .iter()
            .map(|f| {
                f.as_ref()
                    .map(|x| x.glyph_index('中').is_some())
                    .unwrap_or(true)
            })
            .collect();
        // A face with Han coverage spaces a line at 1.298 em of its body, gap excluded;
        // a Latin face adds its declared gap back: Times 12 pt at single spacing is
        // 13.8 pt, which is 1.149 em of its hhea metrics.
        let base_lh = cjk_face
            .iter()
            .zip(metrics.iter())
            .map(|(cjk, m)| {
                if *cjk {
                    m.em_height() * WORD_LINE_HEADROOM
                } else {
                    m.em_height() + m.line_gap
                }
            })
            .collect();
        let kern_subs: Vec<Vec<ttf_parser::kern::Subtable<'a>>> = faces
            .iter()
            .map(|f| {
                f.as_ref()
                    .and_then(|x| x.tables().kern)
                    .map(|t| {
                        t.subtables
                            .into_iter()
                            .filter(|s| {
                                s.horizontal
                                    && !s.has_cross_stream
                                    && !s.variable
                                    && !s.has_state_machine
                            })
                            .collect()
                    })
                    .unwrap_or_default()
            })
            .collect();
        Fonts {
            faces,
            metrics,
            base_lh,
            kern_subs,
            cjk_face,
            names,
            variants: set.variants(),
            stems: set.stems(),
            mincho_sub: set.msmincho_substitution(),
        }
    }

    fn has_glyph(&self, slot: usize, ch: char) -> bool {
        match self.faces.get(slot).and_then(|f| f.as_ref()) {
            Some(f) => f.glyph_index(ch).is_some(),
            None => false,
        }
    }

    /// Same, with Word's treatment of a space inside a Chinese paragraph: it takes the East Asian
    /// font, which advances half an em, where the western face would give a narrower space.
    fn pick_ctx(&self, f: &Format, ch: char, ea_space: bool) -> usize {
        let (primary, secondary) = if is_cjk(ch) || (ea_space && ch == ' ') {
            (f.font_ea.as_deref(), f.font_ascii.as_deref())
        } else {
            (f.font_ascii.as_deref(), f.font_ea.as_deref())
        };
        let slot_of = |n: Option<&str>| n.and_then(|x| self.names.get(x).copied()).unwrap_or(0);
        let s = slot_of(primary);
        // A substituted MS Mincho covers JIS kanji with Song outlines and routes non-JIS Han
        // characters straight to the platform Han fallback, mirroring MS Mincho font linking.
        let primary_mincho_sub = self.mincho_sub.map(|(sub, _)| sub) == Some(s)
            && primary.map(is_mincho_name).unwrap_or(false);
        let covered = match self.mincho_sub {
            Some((_, cov)) if primary_mincho_sub => self.has_glyph(cov, ch),
            _ => self.has_glyph(s, ch),
        };
        if covered {
            return s;
        }
        // Word draws symbol/dingbat code points from the platform symbol face and Thai from
        // Leelawadee UI before trying the secondary East Asian face, so a Calibri run with DengXian
        // eastAsia still renders U+2610 through Segoe UI Symbol.
        let script_fb = crate::font::script_fallback_stems(ch);
        if !script_fb.is_empty() {
            for &stem in script_fb {
                if let Some(i) = self.stems.iter().position(|s| s == stem) {
                    if self.has_glyph(i, ch) {
                        return i;
                    }
                }
            }
        }
        if !(primary_mincho_sub && is_cjk(ch)) {
            let s2 = slot_of(secondary);
            if self.has_glyph(s2, ch) {
                return s2;
            }
        }
        // Han text under a Latin face, or missing from a CJK font, takes the platform Han face.
        if is_cjk(ch) || (ea_space && ch == ' ') {
            for n in ["Microsoft YaHei", "微软雅黑", "msyh", "宋体", "SimSun"] {
                if let Some(&s) = self.names.get(n) {
                    if self.has_glyph(s, ch) {
                        return s;
                    }
                }
            }
        }
        if self.has_glyph(0, ch) {
            return 0;
        }
        (0..self.faces.len())
            .find(|&i| self.has_glyph(i, ch))
            .unwrap_or(0)
    }

    /// Pick the glyph's slot and decoration flags. Real bold/italic outlines drop the synthetic
    /// stroke or shear bit so they are not emboldened or slanted twice.
    fn resolve_char(&self, f: &Format, ch: char, ea_space: bool) -> (usize, u8) {
        let base = self.pick_ctx(f, ch, ea_space);
        let bold = f.bold == Some(true);
        let italic = f.italic == Some(true);
        let mut slot = base;
        if bold || italic {
            // Missing bold-italic face falls back to the bold outlines with a shear, as in Word.
            let mut variant = self.variants.get(&(base, bold, italic)).copied();
            if variant.is_none() && bold && italic {
                variant = self.variants.get(&(base, true, false)).copied();
            }
            if let Some(v) = variant {
                if self.has_glyph(v, ch) {
                    slot = v;
                }
            }
        }
        let mut d = dec_of(f);
        if let Some(face) = self.faces.get(slot).and_then(|x| x.as_ref()) {
            if face.is_bold() {
                d &= !DEC_BOLD;
            }
            if face.is_italic() {
                d &= !DEC_ITALIC;
            }
        }
        (slot, d)
    }

    fn advance(&self, slot: usize, gid: u16, size: f32) -> f32 {
        let m = &self.metrics[slot];
        match self.faces.get(slot).and_then(|f| f.as_ref()) {
            Some(f) => {
                f.glyph_hor_advance(ttf_parser::GlyphId(gid)).unwrap_or(0) as f32 * size / m.upem
            }
            None => size * 0.5,
        }
    }

    /// Sum of horizontal pair adjustments in points from this face's `kern` subtables, scaled to `size`.
    fn kern_adj(&self, slot: usize, left: u16, right: u16, size: f32) -> f32 {
        let subs = &self.kern_subs[slot];
        if subs.is_empty() || left == 0 || right == 0 {
            return 0.0;
        }
        let mut units = 0i32;
        for sub in subs {
            if let Some(v) =
                sub.glyphs_kerning(ttf_parser::GlyphId(left), ttf_parser::GlyphId(right))
            {
                units += v as i32;
            }
        }
        units as f32 * size / self.metrics[slot].upem
    }
}

/// Tab stop context. Empty `stops` uses the default interval only.
struct TabCfg<'a> {
    stops: &'a [TabStop],
    step: f32,
    /// Left indent: `pos` is measured from the text-area left edge; in-line coordinates start after it.
    left: f32,
}

impl TabCfg<'_> {
    /// Next tab stop; `cur` is measured from the text-area left edge.
    fn next(&self, cur: f32) -> TabStop {
        let found = self.stops.iter().find(|s| s.pos > cur + 0.05).copied();
        found.unwrap_or(TabStop {
            pos: ((cur / self.step).floor() + 1.0) * self.step,
            align: TabAlign::Left,
            leader: Leader::None,
        })
    }
}

/// Target page number and format for a `PAGEREF` placeholder.
#[derive(Debug, Clone, Copy)]
pub struct PageRef {
    pub page_num: i32,
    pub fmt: PageNumFmt,
}

/// Resolve a `PAGEREF` placeholder to its bookmark's printed page number formatted in the
/// target page's format (or an explicit `\*` format switch). Missing bookmarks leave it empty.
fn field_text<'a>(
    run: &'a crate::model::Run,
    refs: &HashMap<Box<str>, PageRef>,
) -> std::borrow::Cow<'a, str> {
    use std::borrow::Cow;
    let Some(name) = run.page_ref.as_deref() else {
        return Cow::Borrowed(run.text.as_str());
    };
    if !run.text.contains('\u{2}') {
        return Cow::Borrowed(run.text.as_str());
    }
    let page = refs
        .get(name)
        .map(|r| format_num(r.page_num, run.page_ref_fmt.unwrap_or(r.fmt).format_name()))
        .unwrap_or_default();
    Cow::Owned(run.text.replace('\u{2}', &page))
}

/// Measure from a character index to the next tab stop or line break.
fn width_ahead(
    runs: &[crate::model::Run],
    from: (usize, usize),
    fonts: &Fonts<'_>,
    default_pt: f32,
    refs: &HashMap<Box<str>, PageRef>,
) -> f32 {
    let mut w = 0.0f32;
    let mut last_g: Option<(usize, u16, f32)> = None;
    for (ri, run) in runs.iter().enumerate().skip(from.0) {
        if let Some(img) = &run.image {
            w += img.w;
            last_g = None;
            continue;
        }
        let skip = if ri == from.0 { from.1 } else { 0 };
        let size = run
            .format
            .size_hp
            .map(|v| v as f32 / 2.0)
            .unwrap_or(default_pt);
        for ch in field_text(run, refs).chars().skip(skip) {
            if ch == '\t' || ch == '\n' {
                return w;
            }
            if ch == '\u{ad}' {
                continue;
            }
            let slot = fonts.resolve_char(&run.format, ch, false).0;
            if let Some(gid) = fonts
                .faces
                .get(slot)
                .and_then(|f| f.as_ref())
                .and_then(|f| f.glyph_index(ch))
            {
                let mut adv = fonts.advance(slot, gid.0, size);
                if run.format.kern_enabled(size) {
                    if let Some((ps, pg, psize)) = last_g {
                        if ps == slot && (psize - size).abs() < 1e-4 {
                            adv += fonts.kern_adj(slot, pg, gid.0, size);
                        }
                    }
                }
                w += adv;
                last_g = Some((slot, gid.0, size));
            }
        }
    }
    w
}

/// For decimal alignment, the distance from the stop to the point; without a point it degrades to right-aligned width.
fn decimal_ahead(
    runs: &[crate::model::Run],
    from: (usize, usize),
    fonts: &Fonts<'_>,
    default_pt: f32,
    refs: &HashMap<Box<str>, PageRef>,
) -> f32 {
    let mut w = 0.0f32;
    let mut last_g: Option<(usize, u16, f32)> = None;
    for (ri, run) in runs.iter().enumerate().skip(from.0) {
        if run.image.is_some() {
            continue;
        }
        let skip = if ri == from.0 { from.1 } else { 0 };
        let size = run
            .format
            .size_hp
            .map(|v| v as f32 / 2.0)
            .unwrap_or(default_pt);
        for ch in field_text(run, refs).chars().skip(skip) {
            if ch == '\t' || ch == '\n' {
                return w;
            }
            if ch == '\u{ad}' {
                continue;
            }
            let slot = fonts.resolve_char(&run.format, ch, false).0;
            let gid_opt = fonts
                .faces
                .get(slot)
                .and_then(|f| f.as_ref())
                .and_then(|f| f.glyph_index(ch));
            if ch == '.' || ch == '\u{ff0e}' {
                return w;
            }
            if !ch.is_ascii_digit() {
                return w;
            }
            if let Some(g) = gid_opt {
                let mut adv = fonts.advance(slot, g.0, size);
                if run.format.kern_enabled(size) {
                    if let Some((ps, pg, psize)) = last_g {
                        if ps == slot && (psize - size).abs() < 1e-4 {
                            adv += fonts.kern_adj(slot, pg, g.0, size);
                        }
                    }
                }
                w += adv;
                last_g = Some((slot, g.0, size));
            }
        }
    }
    w
}

/// Break lines by size and available width; glyph x is relative to the line start.
#[allow(clippy::too_many_arguments)]
fn wrap_runs(
    runs: &[crate::model::Run],
    auto_space: bool,
    fonts: &Fonts<'_>,
    default_pt: f32,
    max_w: f32,
    compress_spaces: bool,
    hang_punct: bool,
    squeeze_band: (f32, f32),
    first_indent: f32,
    nums: PageNums,
    tab: &TabCfg<'_>,
    links: &mut Links,
    refs: &HashMap<Box<str>, PageRef>,
) -> Vec<RawLine> {
    let (squeeze_min_space, squeeze_max_rel) = squeeze_band;
    // A paragraph holding Han text spaces its ASCII spaces with the East Asian face, as Word does.
    let ea_space = runs.iter().any(|r| r.text.chars().any(is_cjk));
    let mut cur_max = max_w;
    let mut out = Vec::new();
    let mut glyphs: Vec<Glyph> = Vec::new();
    let mut images: Vec<(f32, f32, f32, usize)> = Vec::new();
    let mut img_h = 0.0f32;
    // The first line opens at the paragraph's first-line indent; every later line starts at the left indent.
    let mut x = first_indent;
    let mut size_max = 0.0f32;
    let mut lh_max = 0.0f32;
    let mut pending_newline = false;
    // Nearest break opportunity in the line: glyph index and width there. Latin text breaks only at spaces or hyphens.
    let mut brk: Option<(usize, f32)> = None;

    // Line height takes the largest size in the line, and the font of the leading
    // glyph; missing either inflates cells at the default size and shifts page capacity as rows accumulate.
    let flush = |glyphs: &mut Vec<Glyph>,
                 images: &mut Vec<(f32, f32, f32, usize)>,
                 img_h: &mut f32,
                 out: &mut Vec<RawLine>,
                 x: f32,
                 size: f32,
                 lh: f32| {
        glyphs.retain(|g| g.ch != '\u{ad}');
        let base = glyphs
            .first()
            .map(|g| fonts.base_lh.get(g.slot as usize).copied().unwrap_or(1.0))
            .unwrap_or(1.0);
        // Lines without sized text (blank cells, images only) fall back to the default size.
        let size = if size > 0.0 { size } else { default_pt };
        out.push(RawLine {
            width: x,
            glyphs: std::mem::take(glyphs),
            images: std::mem::take(images),
            img_h: std::mem::take(img_h),
            size,
            slot_hint: 0,
            lh: lh.max(size * base),
            align: Align::Left,
        });
    };

    for (ri, run) in runs.iter().enumerate() {
        if let Some(img) = &run.image {
            let w = img.w.min(max_w);
            let h = if img.w > 0.0 {
                img.h * (w / img.w)
            } else {
                img.h
            };
            if w <= 0.0 || h <= 0.0 {
                continue;
            }
            if x + w > cur_max && !glyphs.is_empty() {
                flush(
                    &mut glyphs,
                    &mut images,
                    &mut img_h,
                    &mut out,
                    x,
                    size_max,
                    lh_max,
                );
                x = 0.0;
                cur_max = max_w;
                brk = None;
            }
            images.push((x, w, h, img.id));
            x += w;
            if h > img_h {
                img_h = h;
            }
            if h + size_max * 0.2 > lh_max {
                lh_max = h + size_max * 0.2;
            }
            continue;
        }
        let base = run
            .format
            .size_hp
            .map(|v| v as f32 / 2.0)
            .unwrap_or(default_pt);
        let note = run
            .note
            .map(|n| n.min(NO_NOTE as u32 - 1) as u16)
            .unwrap_or(NO_NOTE);
        let link = run.link.as_deref().map(|u| links.id(u)).unwrap_or(u16::MAX);
        // \u{2}, \u{3}, \u{4} are PAGE, NUMPAGES and SECTIONPAGES placeholders; PageNums::DISABLED
        // (used during body layout) leaves them empty.
        let mut text = field_text(run, refs);
        if text.contains('\u{2}') || text.contains('\u{3}') || text.contains('\u{4}') {
            if nums.active {
                let page = format_num(nums.page, nums.fmt.format_name());
                let total = nums.total.to_string();
                let sec_total = nums.sec_pages.to_string();
                text = std::borrow::Cow::Owned(
                    text.replace('\u{2}', &page)
                        .replace('\u{3}', &total)
                        .replace('\u{4}', &sec_total),
                );
            } else {
                text = std::borrow::Cow::Owned(text.replace(['\u{2}', '\u{3}', '\u{4}'], ""));
            }
        }
        for (ci, ch) in text.chars().enumerate() {
            if ch == '\n' {
                pending_newline = true;
                flush(
                    &mut glyphs,
                    &mut images,
                    &mut img_h,
                    &mut out,
                    x,
                    size_max,
                    lh_max,
                );
                x = 0.0;
                brk = None;
                continue;
            }
            if ch == '\t' {
                let cur = x + tab.left;
                let mut stop = tab.next(cur);
                let ahead = (ri, ci + 1);
                let mut target = stop.pos
                    - tab.left
                    - match stop.align {
                        TabAlign::Left => 0.0,
                        TabAlign::Center => width_ahead(runs, ahead, fonts, default_pt, refs) / 2.0,
                        TabAlign::Right => width_ahead(runs, ahead, fonts, default_pt, refs),
                        TabAlign::Decimal => decimal_ahead(runs, ahead, fonts, default_pt, refs),
                    };
                // Past this stop already: fall back to the next default stop, left aligned.
                if target <= x + 0.05 {
                    let pos = ((cur / tab.step).floor() + 1.0) * tab.step;
                    stop = TabStop {
                        pos,
                        align: TabAlign::Left,
                        leader: Leader::None,
                    };
                    target = pos - tab.left;
                }
                if target > x {
                    let lead = match stop.leader {
                        Leader::None => None,
                        Leader::Dot => Some('.'),
                        Leader::Hyphen => Some('-'),
                        Leader::Underscore => Some('_'),
                        Leader::MidDot => Some('\u{b7}'),
                    };
                    if let Some(lc) = lead {
                        let (lslot, ldec) = fonts.resolve_char(&run.format, lc, false);
                        if let Some(lg) = fonts
                            .faces
                            .get(lslot)
                            .and_then(|f| f.as_ref())
                            .and_then(|f| f.glyph_index(lc))
                        {
                            let (size, _, _) = run_glyph_metrics(
                                base,
                                run.format.vert,
                                run.format.position,
                                fonts.cjk_face[lslot],
                            );
                            let adv = fonts.advance(lslot, lg.0, size);
                            if stop.leader == Leader::Dot {
                                // Word places dot leaders on a grid anchored at the page origin with
                                // pitch equal to the dot glyph advance rounded to twips; each slot ends before the text.
                                let step = ((adv * 20.0).round() / 20.0).max(0.5);
                                let page_x = x + tab.left;
                                let page_target = target + tab.left;
                                let k0 = (page_x / step).ceil();
                                let k1 = ((page_target - step + 0.001) / step).floor();
                                if k1 >= k0 {
                                    for k in k0 as usize..=k1 as usize {
                                        glyphs.push(Glyph {
                                            gid: lg.0,
                                            ch: lc,
                                            slot: lslot as u8,
                                            x: step * k as f32 - tab.left,
                                            adv: step,
                                            size,
                                            dec: ldec,
                                            link,
                                            rise: 0.0,
                                            pos_rise: 0.0,
                                            note: NO_NOTE,
                                            color: run.format.color,
                                        });
                                    }
                                }
                            } else {
                                let start = x + adv * 0.25;
                                let gap = target - start;
                                if gap >= adv * 0.5 {
                                    let n = (gap / adv).floor().max(1.0);
                                    let step = gap / n;
                                    for k in 0..n as usize {
                                        glyphs.push(Glyph {
                                            gid: lg.0,
                                            ch: lc,
                                            slot: lslot as u8,
                                            x: start + step * k as f32,
                                            adv: step,
                                            size,
                                            dec: ldec,
                                            link,
                                            rise: 0.0,
                                            pos_rise: 0.0,
                                            note: NO_NOTE,
                                            color: run.format.color,
                                        });
                                    }
                                }
                            }
                        }
                    }
                    x = target;
                }
                continue;
            }
            if ch == '\u{ad}' {
                // Soft hyphen occupies no advance; a break here swaps it for a drawn '-'.
                let (hslot, hdec) = fonts.resolve_char(&run.format, '-', ea_space);
                let (size, rise, pos_rise) = run_glyph_metrics(
                    base,
                    run.format.vert,
                    run.format.position,
                    fonts.cjk_face[hslot],
                );
                if let Some(hg) = fonts
                    .faces
                    .get(hslot)
                    .and_then(|f| f.as_ref())
                    .and_then(|f| f.glyph_index('-'))
                {
                    glyphs.push(Glyph {
                        gid: hg.0,
                        ch,
                        slot: hslot as u8,
                        x,
                        adv: 0.0,
                        size,
                        dec: hdec,
                        link,
                        rise,
                        pos_rise,
                        note,
                        color: run.format.color,
                    });
                    brk = Some((glyphs.len(), x));
                }
                continue;
            }
            let (slot, ch_dec) = fonts.resolve_char(&run.format, ch, ea_space);
            let (size, rise, pos_rise) = run_glyph_metrics(
                base,
                run.format.vert,
                run.format.position,
                fonts.cjk_face[slot],
            );
            let face = match fonts.faces.get(slot).and_then(|f| f.as_ref()) {
                Some(f) => f,
                None => continue,
            };
            let gid = match face.glyph_index(ch) {
                Some(g) => g.0,
                None => continue,
            };
            // Word gives a space in Chinese text half an em, wider than the western face's own space.
            let adv = if ea_space && ch == ' ' {
                size * 0.5
            } else {
                fonts.advance(slot, gid, size)
            };
            let lh = size * fonts.base_lh[slot];

            // Word separates Han text from Latin letters and digits by a quarter em on either side.
            let mut gap = match glyphs.last().map(|g| g.ch) {
                Some(prev)
                    if auto_space
                        && (is_cjk(prev) != is_cjk(ch))
                        && (is_cjk(ch) || is_cjk(prev)) =>
                {
                    let adj = if is_cjk(ch) {
                        prev.is_ascii_alphanumeric()
                    } else {
                        ch.is_ascii_alphanumeric()
                    };
                    if adj {
                        size * 0.25
                    } else {
                        0.0
                    }
                }
                _ => 0.0,
            };
            // Pair kerning rides in the inter-glyph gap so glyph advances and PDF widths stay natural.
            if run.format.kern_enabled(size) && ch != '\u{ad}' {
                if let Some(prev) = glyphs.last() {
                    if prev.slot as usize == slot
                        && prev.size == size
                        && prev.rise == rise
                        && prev.ch != '\u{ad}'
                        && (x - (prev.x + prev.adv)).abs() < 0.6
                    {
                        gap += fonts.kern_adj(slot, prev.gid, gid, size);
                    }
                }
            }
            let tolerance = if compress_spaces { 0.25 } else { 0.0 };
            // At a word start, squeeze this line's spaces once toward their floor to fit the word.
            // Trigger on the whole upcoming word overflowing (up to a small relative overrun), not
            // only on its first glyph, so a word whose tail barely crosses the measure stays put.
            let at_word_start = glyphs.last().map(|g| g.ch == ' ').unwrap_or(true);
            if compress_spaces && ch != ' ' && at_word_start && !glyphs.is_empty() {
                let mut word_w = 0.0f32;
                let mut wprev: Option<(usize, u16)> = None;
                for c in text.chars().skip(ci) {
                    if matches!(c, ' ' | '\t' | '\n' | '\u{ad}') {
                        break;
                    }
                    let s = fonts.pick_ctx(&run.format, c, ea_space);
                    if let Some(f) = fonts.faces.get(s).and_then(|f| f.as_ref()) {
                        if let Some(gid2) = f.glyph_index(c) {
                            if run.format.kern_enabled(size) {
                                if let Some((ps, pg)) = wprev {
                                    if ps == s {
                                        word_w += fonts.kern_adj(s, pg, gid2.0, size);
                                    }
                                }
                            }
                            word_w += fonts.advance(s, gid2.0, size);
                            wprev = Some((s, gid2.0));
                        }
                    }
                }
                if x + gap + word_w > cur_max + tolerance {
                    let spaces_natural = glyphs.iter().filter(|g| g.ch == ' ').all(|g| {
                        let nat = if ea_space {
                            g.size * 0.5
                        } else {
                            fonts.advance(g.slot as usize, g.gid, g.size)
                        };
                        g.adv >= nat - 0.01
                    });
                    if spaces_natural {
                        let space_base: f32 =
                            glyphs.iter().filter(|g| g.ch == ' ').map(|g| g.adv).sum();
                        if space_base > 0.0 {
                            let need = (x + gap + word_w - cur_max).max(0.0);
                            let rel = if cur_max > 0.0 { need / cur_max } else { 1.0 };
                            if need <= space_base * (1.0 - squeeze_min_space) + 1e-3
                                && rel <= squeeze_max_rel
                            {
                                let ratio = (1.0 - need / space_base).clamp(squeeze_min_space, 1.0);
                                let mut shift = 0.0f32;
                                let mut moved: Vec<(f32, f32)> = Vec::new();
                                for g in &mut glyphs {
                                    g.x += shift;
                                    if g.ch == ' ' {
                                        let d = g.adv * (ratio - 1.0);
                                        moved.push((g.x - shift, d));
                                        g.adv += d;
                                        shift += d;
                                    }
                                }
                                x += shift;
                                for image in &mut images {
                                    image.0 += moved
                                        .iter()
                                        .filter(|(ox, _)| *ox < image.0)
                                        .map(|(_, d)| d)
                                        .sum::<f32>();
                                }
                                if let Some((at, w)) = brk.as_mut() {
                                    if *at > 0 && *at <= glyphs.len() {
                                        *w = glyphs.get(*at).map(|g| g.x).unwrap_or_else(|| {
                                            glyphs[*at - 1].x + glyphs[*at - 1].adv
                                        });
                                    }
                                }
                            }
                        }
                    }
                }
            }
            // Left and justified text may hang a comma or full stop after a word that fits at the margin.
            let hanging = hang_punct
                && matches!(ch, ',' | '.')
                && x + gap <= cur_max + 0.25
                && x + gap + adv > cur_max;
            let over = x + gap + adv > cur_max + tolerance && !glyphs.is_empty() && !hanging;
            if over {
                if ch == ' ' {
                    // A space past the right edge ends the line after the current word; keeping
                    // the older brk would pull back a word that already fits.
                    flush(
                        &mut glyphs,
                        &mut images,
                        &mut img_h,
                        &mut out,
                        x,
                        size_max,
                        lh_max,
                    );
                    x = 0.0;
                    cur_max = max_w;
                    brk = None;
                    size_max = 0.0;
                    lh_max = 0.0;
                    continue;
                }
                // Fall back to the nearest break opportunity and move the trailing word down;
                // without one (long unbroken word, punctuation run) break per character.
                if let Some((at, w)) = brk.filter(|&(at, _)| at > 0 && at <= glyphs.len()) {
                    let mut rest = glyphs.split_off(at);
                    let mut left_w = w;
                    if let Some(sh) = glyphs.pop_if(|g| g.ch == '\u{ad}') {
                        let hadv = fonts.advance(sh.slot as usize, sh.gid, sh.size);
                        let sh_lh = sh.size * fonts.base_lh[sh.slot as usize];
                        if sh.size > size_max {
                            size_max = sh.size;
                        }
                        if sh_lh > lh_max {
                            lh_max = sh_lh;
                        }
                        left_w = sh.x + hadv;
                        glyphs.push(Glyph {
                            gid: sh.gid,
                            ch: '-',
                            slot: sh.slot,
                            x: sh.x,
                            adv: hadv,
                            size: sh.size,
                            dec: sh.dec,
                            link: sh.link,
                            rise: sh.rise,
                            pos_rise: sh.pos_rise,
                            note: sh.note,
                            color: sh.color,
                        });
                    }
                    flush(
                        &mut glyphs,
                        &mut images,
                        &mut img_h,
                        &mut out,
                        left_w,
                        size_max,
                        lh_max,
                    );
                    x = 0.0;
                    cur_max = max_w;
                    brk = None;
                    if rest.first().is_some_and(|g| g.ch == ' ') {
                        rest.remove(0);
                    }
                    if rest.is_empty() {
                        size_max = 0.0;
                        lh_max = 0.0;
                    }
                    if rest.is_empty() && ch == ' ' {
                        continue;
                    }
                    for mut g in rest {
                        g.x = x;
                        x += g.adv;
                        glyphs.push(g);
                    }
                } else if NO_LINE_START.contains(&ch) && glyphs.len() > 1 {
                    let carry = glyphs.pop().unwrap();
                    let cw = x - carry.adv;
                    flush(
                        &mut glyphs,
                        &mut images,
                        &mut img_h,
                        &mut out,
                        cw,
                        size_max,
                        lh_max,
                    );
                    x = 0.0;
                    cur_max = max_w;
                    brk = None;
                    glyphs.push(Glyph {
                        gid: carry.gid,
                        ch: carry.ch,
                        slot: carry.slot,
                        x,
                        adv: carry.adv,
                        size: carry.size,
                        dec: carry.dec,
                        link: carry.link,
                        rise: carry.rise,
                        pos_rise: carry.pos_rise,
                        note: carry.note,
                        color: carry.color,
                    });
                    x += carry.adv;
                } else {
                    flush(
                        &mut glyphs,
                        &mut images,
                        &mut img_h,
                        &mut out,
                        x,
                        size_max,
                        lh_max,
                    );
                    x = 0.0;
                    brk = None;
                }
            }

            if NO_LINE_END.contains(&ch) && x > cur_max - size * 1.5 && !glyphs.is_empty() {
                flush(
                    &mut glyphs,
                    &mut images,
                    &mut img_h,
                    &mut out,
                    x,
                    size_max,
                    lh_max,
                );
                x = 0.0;
                cur_max = max_w;
                brk = None;
            }

            glyphs.push(Glyph {
                gid,
                ch,
                slot: slot as u8,
                x: x + gap,
                adv,
                size,
                dec: ch_dec,
                link,
                rise,
                pos_rise,
                note,
                color: run.format.color,
            });
            // Break before a space and drop it; Han characters and hyphens break after.
            if hanging {
                brk = Some((glyphs.len(), x + gap + adv));
            } else if ch == ' ' {
                brk = Some((glyphs.len() - 1, x));
            } else if is_cjk(ch) || ch == '-' || ch == '/' {
                brk = Some((glyphs.len(), x + gap + adv));
            }
            x += gap + adv;
            if size > size_max {
                size_max = size;
            }
            if lh > lh_max {
                lh_max = lh;
            }
        }
    }

    if !glyphs.is_empty() || !images.is_empty() || pending_newline {
        flush(
            &mut glyphs,
            &mut images,
            &mut img_h,
            &mut out,
            x,
            size_max,
            lh_max,
        );
    }
    out
}

/// Pen position where Word starts the continuation rule: trailing spaces before
/// `w:continuationSeparator` advance by half an em each rather than the face's own space width.
fn cont_sep_pen_end(line: &RawLine) -> f32 {
    let glyphs = &line.glyphs;
    let mut i = glyphs.len();
    while i > 0 && glyphs[i - 1].ch == ' ' {
        i -= 1;
    }
    if i == glyphs.len() {
        return line.width;
    }
    let base = glyphs[..i]
        .iter()
        .map(|g| g.x + g.adv)
        .fold(0.0f32, f32::max);
    let tail: f32 = glyphs[i..].iter().map(|g| 0.5 * g.size).sum();
    base + tail
}

/// Stretch inter-word spaces on every line but the last to fill the measure.
fn finish_justified(lines: &mut [RawLine], avail: f32) {
    let Some((_, rest)) = lines.split_last_mut() else {
        return;
    };
    for line in rest {
        justify_line(line, avail);
    }
}

/// Expand inter-word spaces to the measure; the paragraph's last line stays natural.
fn justify_line(line: &mut RawLine, avail: f32) {
    let spaces: Vec<f32> = line
        .glyphs
        .iter()
        .filter(|g| g.ch == ' ')
        .map(|g| g.x)
        .collect();
    if spaces.is_empty() {
        return;
    }
    let extra = avail - line.width;
    if extra <= 0.01 {
        return;
    }
    let add = extra / spaces.len() as f32;
    let mut shift = 0.0;
    for g in &mut line.glyphs {
        g.x += shift;
        if g.ch == ' ' {
            g.adv += add;
            shift += add;
        }
    }
    for image in &mut line.images {
        let before = spaces.iter().filter(|&&x| x < image.0).count();
        image.0 += before as f32 * add;
    }
    line.width = avail;
}

/// Header/footer slot index: 1 first page (`titlePg` and section's starting page), 2 even printed
/// page numbers, 0 default. Word selects odd/even slots by the printed `PAGE` value.
fn hf_slot(title_pg: bool, even_odd: bool, first_of_sec: bool, page_num: i32) -> usize {
    if title_pg && first_of_sec {
        1
    } else if even_odd && page_num.rem_euclid(2) == 0 {
        2
    } else {
        0
    }
}

/// Values substituted for `PAGE`, `NUMPAGES` and `SECTIONPAGES` field placeholders.
#[derive(Clone, Copy)]
struct PageNums {
    active: bool,
    page: i32,
    total: usize,
    sec_pages: usize,
    fmt: PageNumFmt,
}

impl PageNums {
    const DISABLED: Self = Self {
        active: false,
        page: 0,
        total: 0,
        sec_pages: 0,
        fmt: PageNumFmt::Decimal,
    };
}

/// Starting `pgNumType/@w:start` value shifted up, if needed, to match section odd/even parity.
fn adjusted_pg_start(start: i32, bt: SectBreak) -> i32 {
    match bt {
        SectBreak::OddPage if start.rem_euclid(2) != 1 => start.saturating_add(1),
        SectBreak::EvenPage if start.rem_euclid(2) != 0 => start.saturating_add(1),
        _ => start,
    }
}

/// Apply `w:pgNumType/@w:start` to the open (next) page by updating the printed-number offset.
fn apply_pg_num_restart(ctx: &mut Ctx, s: &Section) {
    if let Some(start) = s.pg_num_start {
        let eff = adjusted_pg_start(start, s.break_type);
        ctx.num_offset = eff - (ctx.pages.len() as i32 + 1);
    }
}

/// Line spacing of a paragraph, as declared by `w:spacing`.
#[derive(Clone, Copy, PartialEq)]
enum Spacing {
    Auto,
    Multiple(f32),
    Fixed(f32),
    /// `w:lineRule="atLeast"`: at least `h` points, growing with tall content or `w:position`.
    AtLeast(f32),
    /// `w:snapToGrid` is off: auto and multiple heights use font metrics without `docGrid` rounding.
    Ungridded(LineRule),
}

/// Vertical metrics of a line, resolved from its fonts and the paragraph spacing.
struct LineBox {
    /// Distance from this line box top to the next.
    lh: f32,
    /// Baseline offset below the box top.
    ascent: f32,
    /// Half leading above the baseline.
    extra: f32,
    /// Room the bottom margin must still hold for this line to start on the page.
    edge: f32,
}

/// One laid-out line of a footnote paragraph, ready to place at the page bottom.
#[derive(Clone)]
struct FnLine {
    raw: RawLine,
    lh: f32,
    ascent: f32,
    extra: f32,
    align: Align,
    left: f32,
    avail: f32,
    /// Space above this line from paragraph spacing, in pt.
    gap: f32,
    /// First paragraph `before` of the footnote, stored on its first line only.
    lead: f32,
    /// Last paragraph `after` of the footnote, stored on its last line only.
    trail: f32,
    /// True on the first laid-out line of a footnote.
    note_start: bool,
    /// Identifies the source paragraph across page breaks.
    para: usize,
    widow: bool,
}

type RegionResult = (Vec<Line>, Vec<PlacedImage>, f32, Vec<(f32, f32)>);

struct Ctx {
    pages: Vec<Page>,
    lines: Vec<Line>,
    rects: Vec<Rect>,
    y: f32,
    top: f32,
    bottom: f32,
    /// Ascender ratio per font slot, used for baseline placement.
    ascent: Vec<f32>,
    /// Descender ratio per font slot, as a positive depth.
    descent: Vec<f32>,
    body_w: f32,
    /// Single line height per font slot, already scaled by 1.298.
    base_lh: Vec<f32>,
    /// Line spacing of the current paragraph, resolved per line against that line's font metrics.
    spacing: Spacing,
    /// Paragraph-mark font size used to size a line that contains only whitespace glyphs.
    para_pt: f32,
    images: Vec<PlacedImage>,
    stats: Stats,
    /// Default tab interval from `settings.xml`.
    default_tab: f32,
    /// Compatibility mode from `settings.xml`; 15+ switches `tblInd` to border-based placement.
    compat_mode: u32,
    /// Header line-box bottom y (from page bottom) per section and slot (0 default, 1 first, 2 even); `INFINITY` when unset.
    hdr_bottom: Vec<[f32; 3]>,
    /// `w:titlePg` of the current section.
    sec_title_pg: bool,
    /// Document `w:evenAndOddHeaders` setting.
    even_odd: bool,
    /// Shift from physical page index to printed page number when section 0 starts on `evenPage`.
    num_offset: i32,
    hf_sec: usize,
    page_is_sec_start: bool,
    /// Page geometry of the current section.
    setup: PageSetup,
    /// Current section index.
    sec: usize,
    /// Style id of the previous body paragraph, for the `w:contextualSpacing` check.
    prev_style: Option<String>,
    /// Space-after of the previous paragraph, settled against the next paragraph's space-before.
    pending_after: f32,
    /// Paragraph line-box extents in the current region, in bottom-origin coordinates.
    /// Only populated for header/footer regions and text boxes.
    para_boxes: Vec<(f32, f32)>,
    track_para_boxes: bool,
    links: Links,
    anchors: Vec<(Box<str>, u32)>,
    /// Page index of every bookmark, so a `PAGEREF` field can print the page it points at.
    page_refs: HashMap<Box<str>, PageRef>,
    /// Footnote lines per printed number: wrapped lines and their total height.
    fn_cache: HashMap<u32, Vec<FnLine>>,
    /// Footnotes anchored on the current page, in order of reference.
    fn_page: Vec<u32>,
    /// Footnote lines that did not fit on their page and continue on the next one.
    fn_carry: Vec<FnLine>,
    /// Font size of the separator slot's paragraph, in pt.
    fn_size: f32,
    /// Base distance from footnote text block top up to the separator paragraph's box bottom
    /// clearance plus baseline descent (excludes the rule's offset above its baseline).
    fn_sep_base_x: f32,
    /// Continuation separator lines precomputed relative to page top: `(glyphs, size, baseline_depth, end_x)`.
    en_cont_lines: Vec<(Vec<Glyph>, f32, f32, f32)>,
    /// Line-box height of the continuation separator block, in pt.
    en_cont_bottom: f32,
    /// Space-after of the last continuation separator paragraph, in pt.
    en_cont_after: f32,
    /// True while laying out an endnote stream's note paragraphs, so new pages carry a continuation rule.
    en_flow: bool,
    /// `pages.len()` when continuation separator was last placed; `usize::MAX` when unset.
    en_cont_pages_len: usize,
    /// Set when the body's last block was a forced `Block::PageBreak`; keeps the trailing blank page Word emits.
    keep_trailing_break_page: bool,
    /// True when body lines reserve full footnote height (`area`), false when they reserve `min_area`.
    fn_area_body: bool,
    /// True once the open page's footnote reservation mode has been chosen.
    fn_mode_decided: bool,
    /// True while a trial layout runs on the live context before rolling back.
    fn_trial: bool,
    /// Trial stops its block loop once `pages.len()` reaches this target.
    trial_stop_pages: usize,
    /// Footnotes referenced on the first page closed during a trial.
    trial_page_notes: Vec<u32>,
}

impl Ctx {
    fn line_h(&self, size: f32, slot: usize) -> f32 {
        let font_lh = size * self.base_lh.get(slot).copied().unwrap_or(1.0);
        self.spaced(font_lh)
    }

    /// Line height for a natural text height, honouring the grid and the spacing rule.
    ///
    /// A multiple sits between two runs: the grid pitch scaled by the factor, and the
    /// scaled text height rounded up to whole pitches. Word takes the smaller of the two,
    /// which on a one-pitch line gives 1.5 x pitch and on a two-pitch line keeps two.
    fn spaced(&self, font_lh: f32) -> f32 {
        match self.spacing {
            Spacing::Auto => self.snap(font_lh),
            Spacing::Multiple(m) => (self.snap(font_lh) * m).min(self.snap(font_lh * m)),
            // Exact and at-least heights override the grid, as in Word.
            Spacing::Fixed(h) => h,
            Spacing::AtLeast(h) => font_lh.max(h),
            Spacing::Ungridded(rule) => match rule {
                LineRule::Multiple(m) => font_lh * m,
                _ => font_lh,
            },
        }
    }

    /// `docGrid` rounds every auto line up to the next whole pitch; measured on Word exports,
    /// 10.5 pt YaHei in a 15.6 pt grid advances 31.2 pt (two pitches), 11 pt SimSun in 18 pt one 18.
    fn snap(&self, lh: f32) -> f32 {
        match self.setup.grid {
            Some(p) if p > 0.0 => ((lh / p - 1e-4).ceil() * p).max(p),
            _ => lh,
        }
    }

    /// Body starts at `pgMar.top` or below the active header's line-box bottom, whichever is lower on the page.
    fn recalc_top(&mut self) {
        if self.hdr_bottom.is_empty() {
            return;
        }
        let base = self.setup.height - self.setup.margin_top;
        let slots = self
            .hdr_bottom
            .get(self.sec)
            .copied()
            .unwrap_or([f32::INFINITY; 3]);
        let slot = hf_slot(
            self.sec_title_pg,
            self.even_odd,
            self.pages.is_empty(),
            self.pages.len() as i32 + 1 + self.num_offset,
        );
        self.top = base.min(slots[slot]);
    }

    /// Switch section and replace page geometry. `fresh` starts a new page, so the cursor returns to the new text-area top.
    fn enter_section(&mut self, s: &Section, idx: usize, fresh: bool) {
        let page = &s.page;
        let page_has_body =
            !self.lines.is_empty() || !self.rects.is_empty() || !self.images.is_empty();
        if fresh || !page_has_body {
            self.hf_sec = idx;
            self.page_is_sec_start = true;
        }
        self.setup = *page;
        self.body_w = page.body_width();
        self.bottom = page.margin_bottom;
        self.sec = idx;
        self.sec_title_pg = s.title_pg;
        self.recalc_top();
        if fresh {
            self.y = self.top;
            self.pending_after = 0.0;
            self.fn_area_body = true;
            self.fn_mode_decided = false;
        }
    }

    fn end_page(&mut self) {
        self.end_page_inner(false);
    }

    /// Close the current (empty) page as a parity filler page that receives neither header nor footer.
    fn end_blank_page(&mut self) {
        self.end_page_inner(true);
    }

    fn end_page_inner(&mut self, no_hf: bool) {
        if self.fn_trial && self.pages.len() + 1 == self.trial_stop_pages {
            self.trial_page_notes = self.fn_page.clone();
        }
        self.flush_notes();
        self.pages.push(Page {
            lines: std::mem::take(&mut self.lines),
            rects: std::mem::take(&mut self.rects),
            images: std::mem::take(&mut self.images),
            marks: Vec::new(),
            graphics: Vec::new(),
            setup: self.setup,
            sec: self.hf_sec,
            first_of_sec: self.page_is_sec_start,
            no_hf,
            page_num: self.pages.len() as i32 + 1 + self.num_offset,
        });
        self.stats.pages += 1;
        self.hf_sec = self.sec;
        self.page_is_sec_start = false;
        self.recalc_top();
        self.y = self.top;
        self.pending_after = 0.0;
        self.fn_area_body = true;
        self.fn_mode_decided = false;
        if self.en_flow {
            self.place_cont_sep();
        }
    }

    /// True when the open page holds nothing but continuation separator lines.
    fn only_cont_sep_on_page(&self) -> bool {
        self.pages.len() == self.en_cont_pages_len && self.lines.len() <= self.en_cont_lines.len()
    }

    /// Place the continuation separator at the top of an endnote continuation page and draw its rule
    /// from the end of the last separator line to the right margin (same baseline offset as leading rule).
    fn place_cont_sep(&mut self) {
        self.en_cont_pages_len = self.pages.len();
        if self.en_cont_lines.is_empty() {
            return;
        }
        for (glyphs, size, dy, _) in &self.en_cont_lines {
            self.stats.glyphs += glyphs.len();
            self.lines.push(Line {
                baseline: self.top - *dy,
                size: *size,
                glyphs: glyphs.clone(),
            });
            self.stats.lines += 1;
        }
        // Cursor advances past space-after directly: a continuation fragment on this page never
        // passes the paragraph-level `pending_after` deduction.
        self.y = self.top - self.en_cont_bottom - self.en_cont_after;
        self.pending_after = 0.0;
        self.prev_style = None;
        if let Some((_, _, dy, end_x)) = self.en_cont_lines.last() {
            let base = self.top - *dy;
            let x = end_x.clamp(0.0, self.body_w);
            let w = (self.body_w - x).max(0.0);
            self.rects.push(Rect {
                x,
                y: base + 2.4 - 0.36,
                w,
                h: 0.72,
                lw: 0.0,
                fill: Some(0),
            });
        }
    }

    /// Height of the separator slot above the footnote text.
    fn fn_sep_h(&self) -> f32 {
        self.fn_size * 1.15
    }

    /// Distance from footnote text block top (`note_top`, y-up) up to the separator rule center.
    fn fn_sep_offset_x(&self) -> f32 {
        // Separator rule sits about 1.75 pt above the separator paragraph's baseline-descent box.
        self.fn_sep_base_x + 1.75
    }

    /// Height the footnote area takes on the current page, counting `extra` notes that the line
    /// about to be placed would bring. Zero when the page has no notes.
    fn fn_area(&self, extra: &[u32]) -> f32 {
        let new_notes = self
            .fn_page
            .iter()
            .copied()
            .chain(extra.iter().copied().filter(|n| !self.fn_page.contains(n)))
            .flat_map(|n| self.fn_cache.get(&n).into_iter().flatten());
        let (h, tail) = note_block(self.fn_carry.iter().chain(new_notes));
        if h > 0.0 {
            h + tail + self.fn_sep_h()
        } else {
            0.0
        }
    }

    /// Lowest y body text may reach on the current page: the bottom margin plus the footnote area.
    fn limit(&self) -> f32 {
        self.bottom + self.fn_area(&[])
    }

    /// Separator rule: centered at `fn_sep_offset_x()` above the footnote text top,
    /// flush with the text-area left edge.
    fn place_fn_sep(&mut self, note_top: f32, width: f32) {
        let s = self.fn_size;
        let t = (s * 0.05).max(0.4);
        let cy = note_top + self.fn_sep_offset_x();
        self.rects.push(Rect {
            x: 0.0,
            y: cy - t / 2.0,
            w: width,
            h: t,
            lw: 0.0,
            fill: Some(0),
        });
    }

    /// Footnote reservation for baseline/min-area placement and table rows.
    fn body_line_fits(&self, y: f32, edge: f32, area: f32, min_area: f32) -> bool {
        let room = y - edge - self.bottom;
        room >= area.min(min_area) - 0.01
    }

    /// Footnote reservation for body text lines. Under full-area mode the separator rule sits
    /// above the reserved footnote block, and a body line's baseline must stay at least `t_sep`
    /// above that separator. When the line opens new notes, the reservation can fall back to
    /// keeping earlier notes whole and the minimum note prefix.
    fn body_text_fits(&self, y: f32, edge: f32, base_off: f32, fit: NoteFit) -> bool {
        if !self.fn_area_body || self.en_flow {
            return self.body_line_fits(y, edge, fit.area, fit.min_area);
        }
        if fit.area <= 0.01 {
            return y - edge - self.bottom >= -0.01;
        }
        let req_h = if fit.has_new {
            fit.area.min(fit.area_old.max(fit.min_area))
        } else {
            fit.area
        };
        let lines_req = (req_h - self.fn_sep_h()).max(0.0);
        // Minimum vertical clearance from a body baseline to the separator rule center (pt).
        const SEP_CLEARANCE: f32 = 10.4;
        let room_base = y - base_off - self.bottom;
        room_base >= lines_req + self.fn_sep_offset_x() + SEP_CLEARANCE - 0.01
    }

    /// Minimum footnote area on a page whose notes still need lines: footnotes are laid out in
    /// reference order and cut from the end, keeping at least one line per referenced note on
    /// this page and carrying the remaining lines over. Zero when the page holds no notes.
    fn fn_min_area(&self, extra: &[u32]) -> f32 {
        let mut order: Vec<u32> = self.fn_page.clone();
        for n in extra {
            if !order.contains(n) {
                order.push(*n);
            }
        }
        if order.is_empty() {
            if self.fn_carry.is_empty() {
                return 0.0;
            }
            let (h, tail) = note_block(self.fn_carry.iter());
            return h + tail + self.fn_sep_h();
        }
        let rest = order[..order.len() - 1]
            .iter()
            .flat_map(|n| self.fn_cache.get(n).into_iter().flatten());
        let last_first = self
            .fn_cache
            .get(&order[order.len() - 1])
            .and_then(|cached| cached.first())
            .into_iter();
        let (h, tail) = note_block(self.fn_carry.iter().chain(rest).chain(last_first));
        h + tail + self.fn_sep_h()
    }

    /// Move the page's footnotes into the page: the block is bottom-aligned to the bottom margin.
    /// An overflowing block starts below the body already placed, or at the top on a continuation-only page.
    fn flush_notes(&mut self) {
        if self.fn_page.is_empty() && self.fn_carry.is_empty() {
            return;
        }
        let continued = !self.fn_carry.is_empty();
        let has_new = !self.fn_page.is_empty();
        let mut all: Vec<FnLine> = std::mem::take(&mut self.fn_carry);
        for n in std::mem::take(&mut self.fn_page) {
            if let Some(lines) = self.fn_cache.get(&n) {
                all.extend(lines.iter().cloned());
            }
        }
        if all.is_empty() {
            return;
        }
        stitch_note_gaps(&mut all);
        let sep_h = self.fn_sep_h();
        let mut lines_h: f32 = all.iter().map(|l| l.lh + l.gap).sum::<f32>()
            + all.last().map(|l| l.trail).unwrap_or(0.0);
        let has_body = !self.lines.is_empty() || !self.rects.is_empty() || !self.images.is_empty();
        let overflow = sep_h + lines_h > self.y - self.bottom + 0.01;
        let mut take = all.len();
        if overflow {
            let body_end = if has_body { self.y } else { self.top };
            let mut available = body_end - sep_h;
            lines_h = 0.0;
            take = 0;
            for line in &all {
                let need = line.gap + line.lh;
                if take > 0 && available - need < self.bottom - 0.01 {
                    break;
                }
                available -= need;
                lines_h += need;
                take += 1;
            }
        }
        if overflow && take > 1 && take < all.len() {
            let para = all[take - 1].para;
            let remaining = all[take..].iter().take_while(|l| l.para == para).count();
            if all[take - 1].widow && all[take].para == para && remaining == 1 {
                lines_h -= all[take - 1].lh + all[take - 1].gap;
                take -= 1;
            }
        }
        if overflow {
            lines_h += all
                .get(take.saturating_sub(1))
                .map(|l| l.trail)
                .unwrap_or(0.0);
        }
        // Word bottom-aligns the lines that fit, including the partial block of a split note.
        let mut y = self.bottom + lines_h;
        let sep_w = if continued && !has_new && all.len() > 1 {
            self.body_w
        } else {
            NOTE_SEP_WIDTH
        };
        self.place_fn_sep(y, sep_w);
        let mut i = 0;
        while i < take {
            let l = &all[i];
            y -= l.gap;
            let mut glyphs = l.raw.glyphs.clone();
            let right = glyphs
                .last()
                .map(|g| g.x + g.adv)
                .into_iter()
                .chain(l.raw.images.last().map(|m| m.0 + m.1))
                .fold(0.0f32, f32::max);
            let width = (right - l.left).max(0.0);
            let shift = self.align_shift(width, l.avail - l.left, l.align) + l.left;
            if shift != 0.0 {
                for g in glyphs.iter_mut() {
                    g.x += shift;
                }
            }
            let baseline = y - l.ascent - l.extra;
            self.stats.lines += 1;
            self.stats.glyphs += glyphs.len();
            self.lines.push(Line {
                baseline,
                size: l.raw.size,
                glyphs,
            });
            y -= l.lh;
            i += 1;
        }
        if i < all.len() {
            self.fn_carry = all[i..].to_vec();
        }
    }

    fn align_shift(&self, width: f32, avail: f32, align: Align) -> f32 {
        match align {
            Align::Center => (avail - width) / 2.0,
            Align::Right => avail - width,
            _ => 0.0,
        }
    }

    /// Envelope `(font_lh, up, down)` of a `w:position` line relative to its unshifted normal
    /// baseline, or `None` when no glyph carries `w:position`. Drawn baselines sit at
    /// `baseline + g.rise`, so each positioned glyph's half-leading font box shifts by its
    /// visual rise `g.rise` there while plain font boxes stay centered on `baseline`.
    fn pos_envelope(&self, glyphs: &[Glyph]) -> Option<(f32, f32, f32)> {
        if !glyphs
            .iter()
            .any(|g| !g.ch.is_whitespace() && g.pos_rise != 0.0)
        {
            return None;
        }
        let mut font_lh = 0.0f32;
        let mut up = 0.0f32;
        let mut down = 0.0f32;
        for g in glyphs.iter().filter(|g| !g.ch.is_whitespace()) {
            let s = g.slot as usize;
            let rlh = g.size * self.base_lh.get(s).copied().unwrap_or(1.0);
            let rasc = g.size * self.ascent.get(s).copied().unwrap_or(0.75);
            let rdesc = g.size * self.descent.get(s).copied().unwrap_or(0.2);
            let hl = (rlh - rasc - rdesc).max(0.0) * 0.5;
            let a0 = rasc + hl;
            let d0 = (rlh - a0).max(0.0);
            font_lh = font_lh.max(rlh);
            up = up.max(a0);
            down = down.max(d0);
            if g.pos_rise != 0.0 {
                up = up.max(a0 + g.rise);
                down = down.max(d0 - g.rise);
            }
        }
        Some((font_lh, up, down))
    }

    /// Line box of one wrapped line: height, ascent, the half-leading above the baseline,
    /// and the height of the text alone.
    fn line_box(&self, line: &RawLine, size: f32, img_h: f32) -> LineBox {
        self.line_box_slot(line, size, img_h, line.slot_hint)
    }

    fn line_box_slot(&self, line: &RawLine, size: f32, img_h: f32, slot_hint: usize) -> LineBox {
        // One line box per line, sized by the tallest font it holds: a Latin-only line is
        // shorter than a CJK line even inside the same paragraph.
        // Fixed (exact) spacing overrides `w:position` on the line box, keeping plain baselines put.
        let mut font_lh = 0.0f32;
        let mut ascent = 0.0f32;
        let mut descent = 0.0f32;
        // Word sizes a line box from non-whitespace runs: a space in a larger font does not
        // stretch the line height or push the baseline off the surrounding text.
        for g in line.glyphs.iter().filter(|g| !g.ch.is_whitespace()) {
            let s = g.slot as usize;
            font_lh = font_lh.max(g.size * self.base_lh.get(s).copied().unwrap_or(1.0));
            ascent = ascent.max(g.size * self.ascent.get(s).copied().unwrap_or(0.75));
            descent = descent.max(g.size * self.descent.get(s).copied().unwrap_or(0.2));
        }
        let fallback_slot = slot_hint;
        if font_lh <= 0.0 {
            let (fsz, fslot) = if line.glyphs.is_empty() {
                (size, fallback_slot)
            } else {
                (self.para_pt, line.glyphs[0].slot as usize)
            };
            font_lh = fsz * self.base_lh.get(fslot).copied().unwrap_or(1.0);
            ascent = fsz * self.ascent.get(fslot).copied().unwrap_or(0.75);
            descent = fsz * self.descent.get(fslot).copied().unwrap_or(0.2);
        }
        let on_grid = self.setup.grid.is_some() && !matches!(self.spacing, Spacing::Ungridded(_));
        let pos_env = if img_h > 0.0 || matches!(self.spacing, Spacing::Fixed(_)) {
            None
        } else {
            self.pos_envelope(&line.glyphs)
        };
        if let Some((flh, up, down)) = pos_env {
            font_lh = flh;
            let base_lh_sp = self.spaced(font_lh);
            if on_grid {
                let lh = base_lh_sp.max(self.snap(up + down));
                let extra = (lh - up - down).max(0.0) * 0.5;
                return LineBox {
                    lh,
                    ascent: up,
                    extra,
                    edge: up + extra + down,
                };
            }
            let (lh, extra, edge) = match self.spacing {
                Spacing::AtLeast(_) => {
                    let lh = base_lh_sp.max(up + down);
                    (lh, 0.0, lh)
                }
                _ => {
                    let lh = base_lh_sp + (up + down - font_lh).max(0.0);
                    let extra = (font_lh - up - down).max(0.0) * 0.5;
                    (lh, extra, up + extra + down)
                }
            };
            return LineBox {
                lh,
                ascent: up,
                extra,
                edge,
            };
        }
        // Exact line boxes keep fixed pitch, never snap to docGrid, and place the plain baseline
        // at 80% of the box height regardless of font metrics or w:snapToGrid.
        if img_h <= 0.0 {
            if let Spacing::Fixed(h) = self.spacing {
                return LineBox {
                    lh: h,
                    ascent: h * 0.8,
                    extra: 0.0,
                    edge: h,
                };
            }
        }
        let lh = self.spaced(font_lh);
        // Image lines grow to the image height: neither grid snapping nor fixed spacing may squeeze them to one text line.
        let lh = if img_h > 0.0 {
            lh.max(ascent.max(img_h) + size * 0.2)
        } else {
            lh
        };
        // Font half-leading centers the em box inside the natural line height; extra multiple spacing hangs below it.
        // Image lines take no leading gap.
        let extra = if img_h > 0.0 {
            0.0
        } else if on_grid {
            (lh - ascent - descent).max(0.0) * 0.5
        } else {
            (font_lh - ascent - descent).max(0.0) * 0.5
        };
        // Word breaks a page on the text the line actually occupies, not on its spacing:
        // the leading added by multiple spacing hangs into the bottom margin.
        let edge = if img_h > 0.0 {
            lh
        } else {
            match self.spacing {
                Spacing::Fixed(h) => h,
                Spacing::AtLeast(_) => lh,
                _ => font_lh,
            }
        };
        LineBox {
            lh,
            ascent: ascent.max(img_h),
            extra,
            edge,
        }
    }

    /// Lines of `lines` that still fit on the current page, counted without placing them.
    /// A line always starts a page when none is open, so an empty page holds at least one.
    fn count_fit(&self, lines: &[RawLine]) -> usize {
        self.count_fit_from(self.y, lines)
    }

    /// Same count starting from cursor `y0`, used to test whether a block fits on an empty page.
    fn count_fit_from(&self, y0: f32, lines: &[RawLine]) -> usize {
        let mut y = y0;
        let mut n = 0;
        let mut brought: Vec<u32> = Vec::new();
        for l in lines {
            let b = self.line_box(l, l.size, l.img_h);
            let mut new_here: Vec<u32> = Vec::new();
            for g in &l.glyphs {
                if g.note != NO_NOTE {
                    let num = g.note as u32;
                    if !self.fn_page.contains(&num)
                        && !brought.contains(&num)
                        && !new_here.contains(&num)
                    {
                        new_here.push(num);
                    }
                }
            }
            let area_old = self.fn_area(&brought);
            let has_new = !new_here.is_empty();
            brought.extend(new_here.iter().copied());
            let area = self.fn_area(&brought);
            let min_area = self.fn_min_area(&brought);
            if !self.body_text_fits(
                y,
                b.edge,
                b.ascent + b.extra,
                NoteFit {
                    area,
                    min_area,
                    area_old,
                    has_new,
                },
            ) {
                break;
            }
            y -= b.lh;
            n += 1;
        }
        n
    }

    /// Inline images take the baseline as `y`, aligning their bottom edge with the text.
    #[allow(clippy::too_many_arguments)]
    fn push_line(
        &mut self,
        mut glyphs: Vec<Glyph>,
        images: Vec<(f32, f32, f32, usize)>,
        img_h: f32,
        size: f32,
        align: Align,
        avail: f32,
        left: f32,
        slot_hint: usize,
    ) {
        let probe = RawLine {
            glyphs: glyphs.clone(),
            images: Vec::new(),
            img_h,
            size,
            slot_hint,
            lh: 0.0,
            align: Align::Left,
            width: 0.0,
        };
        let b = self.line_box(&probe, size, img_h);
        // Footnotes this line opens, in glyph order; each reserves its text at the page bottom.
        let mut fresh: Vec<u32> = Vec::new();
        for g in &glyphs {
            if g.note != NO_NOTE {
                let num = g.note as u32;
                if !self.fn_page.contains(&num) && !fresh.contains(&num) {
                    fresh.push(num);
                }
            }
        }
        loop {
            let area = self.fn_area(&fresh);
            let min_area = self.fn_min_area(&fresh);
            let area_old = self.fn_area(&[]);
            if self.body_text_fits(
                self.y,
                b.edge,
                b.ascent + b.extra,
                NoteFit {
                    area,
                    min_area,
                    area_old,
                    has_new: !fresh.is_empty(),
                },
            ) {
                break;
            }
            if (self.lines.is_empty() || self.only_cont_sep_on_page())
                && self.fn_page.is_empty()
                && self.fn_carry.is_empty()
            {
                break;
            }
            self.end_page();
        }
        for n in fresh {
            self.fn_page.push(n);
        }
        let right = glyphs
            .last()
            .map(|g| g.x + g.adv)
            .into_iter()
            .chain(images.last().map(|i| i.0 + i.1))
            .fold(0.0f32, f32::max);
        let width = (right - left).max(0.0);
        let shift = self.align_shift(width, avail - left, align) + left;
        if shift != 0.0 {
            for g in glyphs.iter_mut() {
                g.x += shift;
            }
        }
        let baseline = self.y - b.ascent - b.extra;
        self.lines.push(Line {
            baseline,
            size,
            glyphs,
        });
        for (ix, w, h, id) in images {
            self.images.push(PlacedImage {
                id,
                x: ix + shift,
                y: baseline,
                w,
                h,
                rotation: 0.0,
                crop: [0.0; 4],
            });
            self.stats.images += 1;
        }
        self.stats.lines += 1;
        self.y -= b.lh;
    }

    fn finish(mut self) -> (Vec<Page>, Stats) {
        loop {
            self.flush_notes();
            let keep_break_page = self.keep_trailing_break_page;
            self.keep_trailing_break_page = false;
            if keep_break_page
                || !self.lines.is_empty()
                || !self.rects.is_empty()
                || !self.images.is_empty()
            {
                self.pages.push(Page {
                    lines: std::mem::take(&mut self.lines),
                    rects: std::mem::take(&mut self.rects),
                    images: std::mem::take(&mut self.images),
                    marks: Vec::new(),
                    graphics: Vec::new(),
                    setup: self.setup,
                    sec: self.hf_sec,
                    first_of_sec: self.page_is_sec_start,
                    no_hf: false,
                    page_num: self.pages.len() as i32 + 1 + self.num_offset,
                });
                self.stats.pages += 1;
            }
            if self.fn_carry.is_empty() {
                break;
            }
            self.y = self.top;
        }
        if self.pages.is_empty() {
            self.pages.push(Page {
                lines: Vec::new(),
                rects: Vec::new(),
                images: Vec::new(),
                marks: Vec::new(),
                graphics: Vec::new(),
                setup: self.setup,
                sec: self.hf_sec,
                first_of_sec: self.page_is_sec_start,
                no_hf: false,
                page_num: self.pages.len() as i32 + 1 + self.num_offset,
            });
            self.stats.pages = 1;
        }
        (self.pages, self.stats)
    }
}

#[derive(Clone)]
struct CellLine {
    raw: RawLine,
    /// Space above this line box inside the cell flow (settled paragraph space-before on a
    /// paragraph's first line, zero on wrapped lines).
    gap_before: f32,
    /// Paragraph `w:lineRule` behind `raw.lh` and the baseline offset.
    rule: LineRule,
    /// Paragraph left indent inside the padded cell, in pt.
    left: f32,
    /// Text measure after cell padding and paragraph indents, in pt.
    width: f32,
    para_start: bool,
    widow: bool,
}

#[derive(Clone)]
struct CellBox {
    x: f32,
    w: f32,
    lines: Vec<CellLine>,
    height: f32,
    valign: VAlign,
    shade: Option<u32>,
    pad_l: f32,
    pad_tb: f32,
    edges: [f32; 4],
    explicit_edges: bool,
    /// Slot belongs to a multi-row `vMerge` group, so its own height is not summed into row content height.
    vm_group: bool,
    /// Extra vertical shift below the usual baseline start for vertical-merge centering.
    vm_offset_y: f32,
}

/// Preferred (`max`, unwrapped) and minimum (`min`, longest unbreakable token) content widths
/// of one paragraph in pt, measured with the same advances as `wrap_runs` and no cell padding.
fn para_content_min_max(
    p: &crate::model::Paragraph,
    fonts: &Fonts<'_>,
    default_pt: f32,
    refs: &HashMap<Box<str>, PageRef>,
    default_tab: f32,
) -> (f32, f32) {
    let ea_space = p.runs.iter().any(|r| r.text.chars().any(is_cjk));
    // Flatten into (ch, advance, size, is_image); skip characters without a drawable glyph like wrap_runs.
    let mut atoms: Vec<(char, f32, f32, bool)> = Vec::new();
    let mut prev_tok: Option<(usize, u16, f32)> = None;
    for run in &p.runs {
        if let Some(img) = &run.image {
            if img.w > 0.0 {
                atoms.push(('\u{fffc}', img.w, 0.0, true));
            }
            prev_tok = None;
            continue;
        }
        let base = run
            .format
            .size_hp
            .map(|v| v as f32 / 2.0)
            .unwrap_or(default_pt);
        let raw = field_text(run, refs);
        let text = if raw.contains('\u{2}') || raw.contains('\u{3}') {
            std::borrow::Cow::Owned(raw.replace(['\u{2}', '\u{3}'], ""))
        } else {
            raw
        };
        for ch in text.chars() {
            if ch == '\n' || ch == '\t' {
                atoms.push((ch, 0.0, 0.0, false));
                prev_tok = None;
                continue;
            }
            let slot = fonts.resolve_char(&run.format, ch, ea_space).0;
            let size = run_glyph_metrics(
                base,
                run.format.vert,
                run.format.position,
                fonts.cjk_face[slot],
            )
            .0;
            let adv = if ch == '\u{ad}' {
                Some(0.0)
            } else {
                fonts
                    .faces
                    .get(slot)
                    .and_then(|f| f.as_ref())
                    .and_then(|f| f.glyph_index(ch))
                    .map(|g| {
                        let mut a = if ea_space && ch == ' ' {
                            size * 0.5
                        } else {
                            fonts.advance(slot, g.0, size)
                        };
                        if ch != '\u{ad}' && run.format.kern_enabled(size) {
                            if let Some((ps, pg, psize)) = prev_tok {
                                if ps == slot && (psize - size).abs() < 1e-4 {
                                    a += fonts.kern_adj(slot, pg, g.0, size);
                                }
                            }
                        }
                        prev_tok = Some((slot, g.0, size));
                        a
                    })
            };
            if let Some(a) = adv {
                atoms.push((ch, a, size, false));
            }
        }
    }

    let mut seg_min = 0.0f32;
    let mut seg_max = 0.0f32;
    let mut tok_w = 0.0f32;
    let mut cur_seg_w = 0.0f32;
    let mut prev_ch: Option<char> = None;
    let step = default_tab.max(1.0);

    for i in 0..atoms.len() {
        let (ch, adv, size, is_img) = atoms[i];
        if is_img {
            cur_seg_w += adv;
            tok_w += adv;
            continue;
        }
        if ch == '\n' {
            seg_min = seg_min.max(tok_w);
            seg_max = seg_max.max(cur_seg_w);
            tok_w = 0.0;
            cur_seg_w = 0.0;
            prev_ch = None;
            continue;
        }
        if ch == '\t' {
            cur_seg_w = ((cur_seg_w / step).floor() + 1.0) * step;
            seg_min = seg_min.max(tok_w);
            tok_w = 0.0;
            prev_ch = None;
            continue;
        }
        let gap = match prev_ch {
            Some(prev)
                if p.auto_space && (is_cjk(prev) != is_cjk(ch)) && (is_cjk(ch) || is_cjk(prev)) =>
            {
                let adj = if is_cjk(ch) {
                    prev.is_ascii_alphanumeric()
                } else {
                    ch.is_ascii_alphanumeric()
                };
                if adj {
                    size * 0.25
                } else {
                    0.0
                }
            }
            _ => 0.0,
        };
        cur_seg_w += gap + adv;
        if ch == ' ' {
            seg_min = seg_min.max(tok_w);
            tok_w = 0.0;
            prev_ch = Some(' ');
            continue;
        }
        tok_w += gap + adv;

        let can_break = match atoms.get(i + 1).map(|a| a.0) {
            None => false,
            Some(' ' | '\t' | '\n') => true,
            _ if ch == '\u{ad}' => true,
            Some(next) if NO_LINE_START.contains(&next) => false,
            _ if NO_LINE_END.contains(&ch) => false,
            _ if ch == '-' || ch == '/' || is_cjk(ch) => true,
            Some(next) if is_cjk(next) => true,
            _ => false,
        };
        if can_break {
            seg_min = seg_min.max(tok_w);
            tok_w = 0.0;
        }
        prev_ch = Some(ch);
    }
    (seg_min.max(tok_w), seg_max.max(cur_seg_w))
}

/// Cell minimum and preferred content widths in twips, including left/right cell padding and indents.
fn cell_content_bounds_tw(
    cell: &Cell,
    tbl: &Table,
    fonts: &Fonts<'_>,
    default_pt: f32,
    refs: &HashMap<Box<str>, PageRef>,
    default_tab: f32,
) -> (f64, f64) {
    let mut mn = 0.0f64;
    let mut mx = 0.0f64;
    for p in &cell.paras {
        let (pmn, pmx) = para_content_min_max(p, fonts, default_pt, refs, default_tab);
        let ind = (p.left_indent + p.right_indent).max(0.0) as f64;
        mn = mn.max(pmn as f64 + ind);
        mx = mx.max(pmx as f64 + p.first_indent.max(0.0) as f64 + ind);
    }
    let pad = (cell.pad_l.unwrap_or(tbl.cell_pad_l) + cell.pad_r.unwrap_or(tbl.cell_pad_r)) as f64;
    // Small slack on preferred width absorbs integer-twip rounding during column resolution.
    ((mn + pad) * 20.0, (mx + pad) * 20.0 + 4.0)
}

/// Column widths in pt from `tblW`, `tblLayout`, `tcW`, `tblGrid` and cell content, following Word's
/// `fixed` and `autofit` layout rules. Fixed tables use `tcW`/`tblGrid` geometry only; autofit tables
/// balance content bounds, pinned `dxa`/`pct` columns, and `gridSpan` group constraints.
fn resolve_cols(
    tbl: &Table,
    body_w: f32,
    fonts: &Fonts<'_>,
    default_pt: f32,
    refs: &HashMap<Box<str>, PageRef>,
    default_tab: f32,
    compat_mode: u32,
) -> Vec<f32> {
    let mut ncols = tbl.cols.len().max(1);
    for r in &tbl.row_items {
        ncols = ncols.max(r.cells.iter().map(|c| c.span.max(1)).sum());
    }
    let fixed = tbl.fixed_layout;
    let mut col_min = vec![0.0f64; ncols];
    let mut col_min_c = vec![0.0f64; ncols];
    let mut col_max = vec![0.0f64; ncols];
    let mut is_dxa = vec![false; ncols];
    let mut is_pct = vec![false; ncols];
    let mut pct_frac = vec![0.0f64; ncols];
    // (grid start, span, content preferred max twips, explicit dxa tcW twips, is percentage tcW)
    let mut spans: Vec<(usize, usize, f64, Option<f64>, bool)> = Vec::new();

    for r in &tbl.row_items {
        let mut ci = 0usize;
        for cell in &r.cells {
            let sp = cell.span.max(1);
            let (cmin_c, cmax_c) =
                cell_content_bounds_tw(cell, tbl, fonts, default_pt, refs, default_tab);
            let dxa_tw = cell.width.filter(|w| *w > 0.0).map(|w| w as f64 * 20.0);
            let pct = cell.width_pct.filter(|p| *p > 0.0).map(|p| p as f64);
            let is_pc = pct.is_some();
            if sp == 1 && ci < ncols {
                col_min_c[ci] = col_min_c[ci].max(cmin_c);
                if let Some(tw) = dxa_tw {
                    col_min[ci] = col_min[ci].max(tw);
                    col_max[ci] = col_max[ci].max(tw);
                    is_dxa[ci] = true;
                } else if let Some(frac) = pct {
                    is_pct[ci] = true;
                    pct_frac[ci] = pct_frac[ci].max(frac);
                    col_min[ci] = col_min[ci].max(cmin_c);
                    col_max[ci] = col_max[ci].max(cmax_c);
                } else {
                    col_min[ci] = col_min[ci].max(cmin_c);
                    col_max[ci] = col_max[ci].max(cmax_c);
                }
            }
            if sp > 1 && ci < ncols {
                spans.push((ci, sp, cmax_c, dxa_tw, is_pc));
            }
            ci += sp;
        }
    }

    let auto_w = !(tbl.width.is_some_and(|w| w > 0.0) || tbl.pct.is_some_and(|p| p > 0.0));
    let base_tw = ((body_w - tbl.border.outer).max(1.0) as f64) * 20.0;
    // Word's autofit table width cap excludes the outer border; legacy compatibility adds left padding.
    let cap_tw = if compat_mode >= 15 {
        base_tw
    } else {
        base_tw + tbl.cell_pad_l as f64 * 20.0
    };
    let target: f64 = if let Some(w) = tbl.width.filter(|w| *w > 0.0) {
        w as f64 * 20.0
    } else if let Some(p) = tbl.pct.filter(|p| *p > 0.0) {
        p as f64 * base_tw
    } else {
        0.0
    };

    let interp = |mins: &[f64], maxs: &[f64], t: f64| -> Vec<f64> {
        let smn: f64 = mins.iter().sum();
        let smx: f64 = maxs.iter().sum();
        if smx <= 1e-6 {
            vec![t / ncols as f64; ncols]
        } else if t >= smx - 1e-6 {
            maxs.iter().map(|m| m * t / smx).collect()
        } else if t >= smn {
            let f = if smx > smn {
                (t - smn) / (smx - smn)
            } else {
                0.0
            };
            mins.iter()
                .zip(maxs)
                .map(|(a, b)| a + (b - a) * f)
                .collect()
        } else {
            mins.iter().map(|m| m * t / smn.max(1e-6)).collect()
        }
    };

    if fixed {
        let fmax: Vec<f64> = (0..ncols)
            .map(|j| {
                let gw = tbl.cols.get(j).copied().unwrap_or(0.0) as f64 * 20.0;
                if is_dxa[j] {
                    col_max[j]
                } else if is_pct[j] && !auto_w {
                    pct_frac[j] * target
                } else if gw > 0.0 {
                    gw
                } else if !auto_w && target > 0.0 {
                    0.0
                } else {
                    col_max[j]
                }
            })
            .collect();
        let t_eff = if auto_w {
            fmax.iter().sum::<f64>()
        } else {
            target
        };
        if t_eff <= 1e-6 {
            let fb: Vec<f64> = (0..ncols)
                .map(|j| tbl.cols.get(j).copied().unwrap_or(0.0) as f64 * 20.0)
                .collect();
            if fb.iter().sum::<f64>() > 0.0 {
                return fb.iter().map(|x| (x / 20.0) as f32).collect();
            }
            let tot = t_eff.max(1.0);
            return vec![(tot / ncols as f64 / 20.0) as f32; ncols];
        }
        let w = interp(&fmax, &fmax, t_eff);
        let mut ri: Vec<i64> = w.iter().map(|x| (x.round() as i64).max(1)).collect();
        if !ri.is_empty() {
            ri[0] = (ri[0] + t_eff.round() as i64 - ri.iter().sum::<i64>()).max(1);
        }
        return ri.into_iter().map(|t| (t as f64 / 20.0) as f32).collect();
    }

    // Percentage cells pin to their fraction of a specified table width; when `tblGrid` already
    // defines non-uniform columns, its proportions govern percentage columns instead.
    let non_unif_grid = if tbl.cols.len() >= 2 {
        let mx = tbl.cols.iter().copied().fold(f32::MIN, f32::max);
        let mn = tbl.cols.iter().copied().fold(f32::MAX, f32::min);
        (mx - mn) * 20.0 > 0.5
    } else {
        false
    };
    if !auto_w {
        for j in 0..ncols {
            if is_pct[j] {
                let gw = tbl.cols.get(j).copied().unwrap_or(0.0) as f64 * 20.0;
                let v = if non_unif_grid && gw > 0.0 {
                    gw
                } else {
                    pct_frac[j] * target
                };
                col_min[j] = v;
                col_max[j] = v;
            }
        }
    }

    // Propagate spanned-cell constraints into preferred maxima before column interpolation:
    // a dxa spanned cell raises only the last covered column by any unmet excess over the others,
    // while an auto spanned cell scales its covered columns proportionally to its content bound.
    for (c0, sp, gmax, dxa_tw, is_pc) in &spans {
        let end = (*c0 + *sp).min(ncols);
        if *c0 >= end {
            continue;
        }
        if let Some(g) = dxa_tw {
            let last = end - 1;
            let others_sum: f64 = col_max[*c0..last].iter().sum();
            col_max[last] = col_max[last].max(*g - others_sum);
        } else if !*is_pc {
            let tg = *gmax;
            let cur: f64 = col_max[*c0..end].iter().sum();
            if cur < tg && cur > 0.0 {
                let fac = tg / cur;
                for v in &mut col_max[*c0..end] {
                    *v *= fac;
                }
            }
        }
    }

    let has_pct = is_pct.iter().any(|&b| b);
    let pct_all = ncols > 0 && is_pct.iter().all(|&b| b);
    let pct_sf: f64 = (0..ncols).filter(|&j| is_pct[j]).map(|j| pct_frac[j]).sum();
    let pct_min_frac = (0..ncols)
        .filter(|&j| is_pct[j])
        .map(|j| pct_frac[j])
        .fold(f64::INFINITY, f64::min);

    let t_eff = if auto_w {
        let raw = if has_pct && !pct_all {
            let npm: f64 = (0..ncols).filter(|&j| !is_pct[j]).map(|j| col_max[j]).sum();
            npm / (1.0 - pct_sf).max(0.05)
        } else {
            col_max.iter().sum()
        };
        raw.min(cap_tw)
    } else {
        target
    };

    let sum_min_c: f64 = col_min_c.iter().sum();
    let wm: &Vec<f64> = if spans.is_empty() {
        &col_min
    } else {
        &col_min_c
    };
    let sum_min: f64 = wm.iter().sum();
    let sum_max: f64 = col_max.iter().sum();

    let (w, tot_target): (Vec<f64>, f64) =
        if auto_w && has_pct && !pct_all && pct_sf <= 1.0 && t_eff >= sum_min_c - 1e-6 {
            // Mixed percentage and non-percentage columns on an auto-width table: percentage columns
            // take their fraction of the table budget and the remaining columns share the remainder.
            let mut ws: Vec<f64> = (0..ncols)
                .map(|j| if is_pct[j] { pct_frac[j] * t_eff } else { 0.0 })
                .collect();
            let npc: Vec<usize> = (0..ncols).filter(|&j| !is_pct[j]).collect();
            let rem = (t_eff - ws.iter().sum::<f64>()).max(0.0);
            let nps: f64 = npc.iter().map(|&j| col_max[j]).sum();
            for &j in &npc {
                ws[j] = if nps > 1e-6 {
                    rem * col_max[j] / nps
                } else if !npc.is_empty() {
                    rem / npc.len() as f64
                } else {
                    0.0
                };
            }
            (ws, t_eff)
        } else if auto_w && pct_all && pct_sf <= 1.0 && pct_min_frac > 1e-6 {
            // Auto-width table whose columns are all percentages summing to at most 100%: each column's
            // share is proportional to its percentage, with table width expanded so the smallest
            // percentage share also accommodates preferred content, capped at the page budget.
            let cm_ref = (0..ncols)
                .filter(|&j| is_pct[j])
                .map(|j| (col_max[j] - 4.0).max(0.0))
                .fold(0.0f64, f64::max);
            let t_pct = (cm_ref / (pct_min_frac * pct_sf)).min(cap_tw / pct_sf);
            let ws: Vec<f64> = (0..ncols)
                .map(|j| (pct_frac[j] * t_pct).max(col_min_c[j]))
                .collect();
            let tot = ws.iter().sum();
            (ws, tot)
        } else if t_eff < sum_min_c {
            (col_min_c.clone(), sum_min_c)
        } else if t_eff < sum_min {
            (interp(&col_min_c, &col_max, t_eff), t_eff)
        } else if t_eff >= sum_max - 1e-6 {
            let auto_cols: Vec<usize> = (0..ncols).filter(|&j| !is_dxa[j] && !is_pct[j]).collect();
            if !auto_cols.is_empty() && spans.is_empty() {
                let pinned_sum: f64 = (0..ncols)
                    .filter(|j| !auto_cols.contains(j))
                    .map(|j| col_max[j])
                    .sum();
                let r = (t_eff - pinned_sum).max(0.0);
                let ams: f64 = auto_cols.iter().map(|&j| col_max[j]).sum();
                let ws = (0..ncols)
                    .map(|j| {
                        if !auto_cols.contains(&j) {
                            col_max[j]
                        } else if ams > 1e-6 {
                            r * col_max[j] / ams
                        } else {
                            r / auto_cols.len() as f64
                        }
                    })
                    .collect();
                (ws, t_eff)
            } else if has_pct && is_dxa.iter().any(|&b| b) && spans.is_empty() {
                let ps: f64 = (0..ncols).filter(|&j| is_pct[j]).map(|j| col_max[j]).sum();
                let r = (t_eff - ps).max(0.0);
                let dms: f64 = (0..ncols).filter(|&j| is_dxa[j]).map(|j| col_max[j]).sum();
                let ws = (0..ncols)
                    .map(|j| {
                        if is_pct[j] {
                            col_max[j]
                        } else if dms > 1e-6 {
                            r * col_max[j] / dms
                        } else {
                            0.0
                        }
                    })
                    .collect();
                (ws, t_eff)
            } else {
                (interp(wm, &col_max, t_eff), t_eff)
            }
        } else {
            (interp(wm, &col_max, t_eff), t_eff)
        };

    let mut ri: Vec<i64> = w.iter().map(|x| (x.round() as i64).max(1)).collect();
    if !ri.is_empty() {
        ri[0] = (ri[0] + tot_target.round() as i64 - ri.iter().sum::<i64>()).max(1);
    }
    ri.into_iter().map(|t| (t as f64 / 20.0) as f32).collect()
}

fn row_top_rule(boxes: &[CellBox]) -> f32 {
    boxes
        .iter()
        .filter(|b| !b.vm_group)
        .map(|b| b.edges[0])
        .fold(0.0f32, f32::max)
        .max(0.0)
}

/// Footnote numbers referenced by lines `cursors[i]..cursors[i]+takes[i]` not yet on this page.
fn segment_notes(ctx: &Ctx, boxes: &[CellBox], cursors: &[usize], takes: &[usize]) -> Vec<u32> {
    let mut fresh: Vec<u32> = Vec::new();
    for (i, b) in boxes.iter().enumerate() {
        let start = cursors[i].min(b.lines.len());
        let end = (start + takes[i]).min(b.lines.len());
        for cl in &b.lines[start..end] {
            for g in &cl.raw.glyphs {
                if g.note != NO_NOTE {
                    let num = g.note as u32;
                    if !ctx.fn_page.contains(&num) && !fresh.contains(&num) {
                        fresh.push(num);
                    }
                }
            }
        }
    }
    fresh
}

fn commit_notes(ctx: &mut Ctx, notes: &[u32]) {
    for &n in notes {
        if !ctx.fn_page.contains(&n) {
            ctx.fn_page.push(n);
        }
    }
}

fn new_page(
    ctx: &mut Ctx,
    tbl: &Table,
    head: &[(Vec<CellBox>, f32)],
    cols_total: f32,
    next_top_rule: f32,
) {
    ctx.end_page();
    if let Some((first, _)) = head.first() {
        ctx.y -= row_top_rule(first);
    }
    for (boxes, h) in head {
        let takes: Vec<usize> = boxes.iter().map(|b| b.lines.len()).collect();
        let mut cur = vec![0usize; boxes.len()];
        place_segment(ctx, tbl, boxes, &takes, &mut cur, *h, cols_total, true);
        ctx.y -= *h;
    }
    if head.is_empty() {
        ctx.y -= next_top_rule;
    }
}

fn layout_table(ctx: &mut Ctx, tbl: &Table, fonts: &Fonts<'_>, default_pt: f32) {
    if tbl.row_items.is_empty() {
        ctx.stats.skipped_tables += 1;
        return;
    }
    ctx.stats.tables += 1;

    let cols = resolve_cols(
        tbl,
        ctx.body_w,
        fonts,
        default_pt,
        &ctx.page_refs,
        ctx.default_tab,
        ctx.compat_mode,
    );
    let pad_l = tbl.cell_pad_l;
    let pad_r = tbl.cell_pad_r;
    let pad_tb = tbl.cell_pad_tb;
    let cols_total: f32 = cols.iter().sum();
    // Leading tblHeader rows replay at the top of each new page.
    let mut head_rows: Vec<(Vec<CellBox>, f32)> = Vec::new();

    // Collect multi-row `vMerge` groups by matching grid column and span on continuation rows.
    let find_slot = |r: usize, col0: usize, span: usize| -> Option<usize> {
        let mut gc = 0usize;
        for (ci, c) in tbl.row_items[r].cells.iter().enumerate() {
            let s = c.span.max(1);
            if gc == col0 && s == span {
                return Some(ci);
            }
            if gc > col0 {
                return None;
            }
            gc += s;
        }
        None
    };
    let mut vm_in_group: Vec<Vec<bool>> = tbl
        .row_items
        .iter()
        .map(|r| vec![false; r.cells.len()])
        .collect();
    let mut vm_groups: Vec<(usize, Vec<usize>)> = Vec::new();
    for ri in 0..tbl.row_items.len() {
        let mut col0 = 0usize;
        for (ci, cell) in tbl.row_items[ri].cells.iter().enumerate() {
            let span = cell.span.max(1);
            if cell.vmerge == Some(true) {
                let mut indices = vec![ci];
                let mut rj = ri + 1;
                while rj < tbl.row_items.len() {
                    let next = find_slot(rj, col0, span)
                        .filter(|&cj| tbl.row_items[rj].cells[cj].vmerge == Some(false));
                    match next {
                        Some(cj) => {
                            indices.push(cj);
                            rj += 1;
                        }
                        None => break,
                    }
                }
                if indices.len() > 1 {
                    for (k, &slot) in indices.iter().enumerate() {
                        vm_in_group[ri + k][slot] = true;
                    }
                    vm_groups.push((ri, indices));
                }
            }
            col0 += span;
        }
    }

    let mut all_boxes: Vec<Vec<CellBox>> = Vec::with_capacity(tbl.row_items.len());
    for (ri, row) in tbl.row_items.iter().enumerate() {
        let mut boxes: Vec<CellBox> = Vec::new();
        let mut col = 0usize;
        let mut x = 0.0f32;

        for (ci, cell) in row.cells.iter().enumerate() {
            let span = cell.span.max(1);
            let mut w = 0.0f32;
            for i in 0..span {
                w += cols.get(col + i).copied().unwrap_or(0.0);
            }
            if w <= 0.0 {
                w = cell.width.unwrap_or(ctx.body_w);
            }
            col += span;

            let c_l = cell.pad_l.unwrap_or(pad_l);
            let c_r = cell.pad_r.unwrap_or(pad_r);
            let c_tb = cell.pad_tb.unwrap_or(pad_tb);
            let edges = [
                cell.borders[0].unwrap_or(if ri == 0 {
                    tbl.border.outer
                } else {
                    tbl.border.inner
                }),
                cell.borders[1].unwrap_or(if ci == 0 {
                    tbl.border.outer
                } else {
                    tbl.border.inner
                }),
                cell.borders[2].unwrap_or(if ri + 1 == tbl.row_items.len() {
                    tbl.border.outer
                } else {
                    tbl.border.inner
                }),
                cell.borders[3].unwrap_or(if ci + 1 == row.cells.len() {
                    tbl.border.outer
                } else {
                    tbl.border.inner
                }),
            ];
            // Each side's horizontal inset from its border center is at least half the border
            // thickness and at least the cell margin; Word deducts no extra border width.
            let pad_l_w = c_l.max(edges[1] * 0.5);
            let pad_r_w = c_r.max(edges[3] * 0.5);
            let mut lines: Vec<CellLine> = Vec::new();
            for (pi, p) in cell.paras.iter().enumerate() {
                // Inside a cell Word keeps paragraph space-before above the first line, and
                // separates paragraphs by max(prev.after, cur.before) (zero for same-style
                // contextualSpacing pairs). Unlike body text it is not suppressed at page top.
                let gap0 = if pi == 0 {
                    p.before.max(0.0)
                } else {
                    let prev = &cell.paras[pi - 1];
                    let same_style = p.contextual
                        && p.style_id.as_deref().unwrap_or("")
                            == prev.style_id.as_deref().unwrap_or("");
                    if same_style {
                        0.0
                    } else {
                        prev.after.max(0.0).max(p.before.max(0.0))
                    }
                };
                let inner_w = (w - pad_l_w - pad_r_w - p.left_indent - p.right_indent).max(1.0);
                let tab = TabCfg {
                    stops: &p.tabs,
                    step: ctx.default_tab,
                    left: p.left_indent,
                };
                let mut raw = wrap_runs(
                    &p.runs,
                    p.auto_space,
                    fonts,
                    default_pt,
                    inner_w,
                    p.align == Align::Justify,
                    matches!(p.align, Align::Left | Align::Justify) && p.overflow_punct,
                    CELL_SQUEEZE,
                    p.first_indent,
                    PageNums::DISABLED,
                    &tab,
                    &mut ctx.links,
                    &ctx.page_refs,
                );
                if raw.is_empty()
                    && p.runs
                        .iter()
                        .all(|r| r.text.is_empty() && r.image.is_none())
                {
                    let size = p.mark.size_hp.map(|v| v as f32 / 2.0).unwrap_or(default_pt);
                    let slot = p
                        .mark
                        .font_ascii
                        .as_deref()
                        .and_then(|n| fonts.names.get(n).copied())
                        .unwrap_or(0);
                    raw.push(RawLine {
                        glyphs: Vec::new(),
                        images: Vec::new(),
                        img_h: 0.0,
                        size,
                        slot_hint: slot,
                        lh: size * fonts.base_lh[slot],
                        align: p.align,
                        width: 0.0,
                    });
                }
                if p.align == Align::Justify {
                    finish_justified(&mut raw, inner_w);
                }
                let n_raw = raw.len();
                for (li, mut l) in raw.into_iter().enumerate() {
                    l.lh = match p.line_rule {
                        LineRule::Auto => l.lh,
                        LineRule::Multiple(m) => l.lh * m,
                        LineRule::Exact(pt) => pt,
                        LineRule::AtLeast(pt) => l.lh.max(pt),
                    };
                    let pos_env = if matches!(p.line_rule, LineRule::Exact(_)) {
                        None
                    } else {
                        ctx.pos_envelope(&l.glyphs)
                    };
                    if let Some((flh, up, down)) = pos_env {
                        l.lh = match p.line_rule {
                            LineRule::AtLeast(_) => l.lh.max(up + down),
                            _ => l.lh + (up + down - flh).max(0.0),
                        };
                    }
                    l.align = p.align;
                    lines.push(CellLine {
                        raw: l,
                        gap_before: if li == 0 { gap0 } else { 0.0 },
                        rule: p.line_rule,
                        left: p.left_indent,
                        width: inner_w,
                        para_start: li == 0 || n_raw == 0,
                        widow: p.widow,
                    });
                }
            }
            if lines.is_empty() {
                lines.push(CellLine {
                    raw: RawLine {
                        glyphs: Vec::new(),
                        images: Vec::new(),
                        img_h: 0.0,
                        size: default_pt,
                        slot_hint: 0,
                        lh: default_pt * fonts.base_lh[0],
                        align: Align::Left,
                        width: 0.0,
                    },
                    gap_before: 0.0,
                    rule: LineRule::Auto,
                    left: 0.0,
                    width: (w - pad_l_w - pad_r_w).max(1.0),
                    para_start: true,
                    widow: false,
                });
            }
            let lines_h: f32 = lines.iter().map(|cl| cl.gap_before + cl.raw.lh).sum();
            // With contextualSpacing the trailing space-after is suppressed at the cell end.
            let trailing_after = cell
                .paras
                .last()
                .filter(|p| !p.contextual)
                .map(|p| p.after.max(0.0))
                .unwrap_or(0.0);
            let content_h = lines_h + trailing_after;

            boxes.push(CellBox {
                x,
                w,
                lines,
                height: content_h,
                valign: cell.valign,
                shade: cell.shade,
                pad_l: c_l,
                pad_tb: c_tb,
                edges,
                explicit_edges: cell.borders.iter().any(Option::is_some),
                vm_group: vm_in_group[ri][ci],
                vm_offset_y: 0.0,
            });
            x += w;
        }
        all_boxes.push(boxes);
    }

    // Internal horizontal rules do not cross a vertical merge, and merged content bounds the group total.
    for (start, indices) in &vm_groups {
        for k in 0..indices.len() - 1 {
            let above = *start + k;
            let below = above + 1;
            all_boxes[above][indices[k]].edges[2] = 0.0;
            all_boxes[below][indices[k + 1]].edges[0] = 0.0;
        }
    }

    let fallback_lh = ctx.line_h(default_pt, 0);
    let row_height_of = |ri: usize, boxes: &[CellBox]| -> f32 {
        let row = &tbl.row_items[ri];
        let content_h = boxes
            .iter()
            .filter(|b| !b.vm_group)
            .fold(0.0f32, |a, b| a.max(b.height + b.pad_tb * 2.0));
        // Word measures a row border to border, so the horizontal rule sits inside the height it
        // reports; a borderless table adds nothing.
        let inked = boxes
            .iter()
            .any(|b| b.lines.iter().any(|cl| !cl.raw.glyphs.is_empty()));
        let explicit_edges_row = boxes.iter().any(|b| b.explicit_edges);
        // A shared boundary is stroked by either side's border: a nil bottom border above an
        // explicit top border still reserves the drawn rule below this row's interior.
        let own_bot = boxes.iter().map(|b| b.edges[2]).fold(0.0f32, f32::max);
        let next_top = all_boxes
            .get(ri + 1)
            .zip(tbl.row_items.get(ri + 1))
            .map(|(nboxes, nrow)| {
                nboxes
                    .iter()
                    .zip(&nrow.cells)
                    .map(|(b, c)| {
                        if b.vm_group {
                            0.0
                        } else if let Some(w) = c.borders[0] {
                            w
                        } else if tbl.border.inner_h_explicit {
                            b.edges[0]
                        } else {
                            0.0
                        }
                    })
                    .fold(0.0f32, f32::max)
            })
            .unwrap_or(0.0);
        let bot_rule = if explicit_edges_row {
            own_bot.max(next_top)
        } else if inked && ri + 1 < tbl.row_items.len() {
            tbl.border.inner.min(0.5)
        } else {
            0.0
        };
        let mut row_h = content_h + bot_rule;
        if let Some(h) = row.height {
            row_h = if row.at_least {
                // At-least `trHeight` bounds the text area; a drawn bottom rule sits below it.
                if explicit_edges_row {
                    row_h.max(h + bot_rule)
                } else {
                    row_h.max(h)
                }
            } else {
                h.max(content_h)
            };
        }
        if row_h <= 0.0 {
            fallback_lh
        } else {
            row_h
        }
    };

    let mut all_row_h: Vec<f32> = all_boxes
        .iter()
        .enumerate()
        .map(|(ri, boxes)| row_height_of(ri, boxes))
        .collect();

    for (start, indices) in &vm_groups {
        let ri0 = *start;
        let ri_end = ri0 + indices.len() - 1;
        let group_h_sum: f32 = all_row_h[ri0..=ri_end].iter().sum();
        let (cell_h, pad_tb, taken_h) = {
            let b = &all_boxes[ri0][indices[0]];
            (b.height + b.pad_tb * 2.0, b.pad_tb, b.height)
        };
        if cell_h > group_h_sum {
            all_row_h[ri_end] += cell_h - group_h_sum;
        }
        let total_h: f32 = all_row_h[ri0..=ri_end].iter().sum();
        let b = &mut all_boxes[ri0][indices[0]];
        let slack = (total_h - pad_tb * 2.0 - taken_h).max(0.0);
        let want_gap = match b.valign {
            VAlign::Top => 0.0,
            VAlign::Center => slack * 0.5,
            VAlign::Bottom => slack,
        };
        // Compensate for what place_segment already applies for this row's own height.
        let row_slack = (all_row_h[ri0] - pad_tb * 2.0 - taken_h).max(0.0);
        let row_gap = match b.valign {
            VAlign::Top => 0.0,
            VAlign::Center => row_slack * 0.5,
            VAlign::Bottom => row_slack,
        };
        b.vm_offset_y = want_gap - row_gap;
    }

    // Rows stay bound to the next row when marked keepNext in their paragraphs or as header rows.
    // A row only needs to fit beside the first line of the next row, not the whole next row.
    let row_keep_next: Vec<bool> = tbl
        .row_items
        .iter()
        .map(|row| {
            row.header
                || row
                    .cells
                    .iter()
                    .any(|c| c.paras.last().is_some_and(|p| p.keep_next))
        })
        .collect();
    let first_line_h = |boxes: &[CellBox]| -> f32 {
        boxes
            .iter()
            .filter_map(|b| b.lines.first())
            .map(|l| l.gap_before + l.raw.lh)
            .fold(0.0f32, f32::max)
            + pad_tb * 2.0
    };

    let mut deferred_vm: Vec<Vec<(usize, Vec<CellLine>)>> = vec![Vec::new(); tbl.row_items.len()];
    let mut vm_next_slot: Vec<Vec<Option<usize>>> = tbl
        .row_items
        .iter()
        .map(|r| vec![None; r.cells.len()])
        .collect();
    for (start, indices) in &vm_groups {
        for k in 0..indices.len().saturating_sub(1) {
            vm_next_slot[start + k][indices[k]] = Some(indices[k + 1]);
        }
    }

    let mut in_head = true;
    for (ri, row) in tbl.row_items.iter().enumerate() {
        let row_h = all_row_h[ri];
        // On a fresh page the top border is drawn inside the page top margin, so the first row's
        // inner top starts below that top rule rather than on the page margin line.
        if head_rows.is_empty()
            && ctx.lines.is_empty()
            && ctx.rects.is_empty()
            && (ctx.y - ctx.top).abs() < 0.01
            && row_top_rule(&all_boxes[ri]) > 0.0
            && deferred_vm[ri].is_empty()
        {
            // Only adjust when this row was not already offset by new_page (which resets ctx.y below ctx.top).
            ctx.y -= row_top_rule(&all_boxes[ri]);
        }
        let page_h = ctx.top - ctx.limit();
        let avail_now = ctx.y - ctx.limit();
        if row_keep_next[ri] && !ctx.lines.is_empty() {
            let mut need = 0.0f32;
            let mut k = ri;
            while k < tbl.row_items.len() && row_keep_next[k] {
                need += all_row_h[k];
                k += 1;
            }
            if k < tbl.row_items.len() {
                let nk = if tbl.row_items[k].no_split
                    || (tbl.row_items[k].height.is_some() && !tbl.row_items[k].at_least)
                {
                    all_row_h[k]
                } else {
                    first_line_h(&all_boxes[k])
                };
                need += nk;
            }
            if need <= page_h + 0.01
                && need > avail_now + 0.01
                && (!ctx.lines.is_empty() || !ctx.rects.is_empty())
            {
                new_page(
                    ctx,
                    tbl,
                    &head_rows,
                    cols_total,
                    row_top_rule(&all_boxes[ri]),
                );
            }
        }
        // Deliver merged-cell lines deferred from the previous page onto this continuation row.
        for (slot, mut lines) in deferred_vm[ri].drain(..) {
            if slot >= all_boxes[ri].len() || lines.is_empty() {
                continue;
            }
            let b = &mut all_boxes[ri][slot];
            if b.lines.iter().all(|cl| cl.raw.glyphs.is_empty()) {
                b.lines = lines;
            } else {
                b.lines.append(&mut lines);
            }
            b.height = b.lines.iter().map(|cl| cl.gap_before + cl.raw.lh).sum();
            b.valign = VAlign::Top;
            b.vm_offset_y = 0.0;
            let need_h = b.height + b.pad_tb * 2.0 + 0.75;
            if all_row_h[ri] < need_h {
                all_row_h[ri] = need_h;
            }
        }

        // A vertical-merge cell starts its text in the restart row and flows down across the merged
        // band. If that band crosses a page boundary, lines that fall below the current page bottom
        // continue on the next page inside the first continuation row rather than past the margin.
        // Only partial spills move; rows whose first merged line also sits at the margin keep the
        // normal row placement untouched.
        if all_row_h[ri] <= ctx.y - ctx.limit() + 0.01 {
            for slot in 0..all_boxes[ri].len() {
                let Some(next_slot) = vm_next_slot[ri][slot] else {
                    continue;
                };
                if ri + 1 >= tbl.row_items.len() {
                    continue;
                }
                let (avail_y, shift_y_orig) = {
                    let b = &all_boxes[ri][slot];
                    let slack = (all_row_h[ri] - b.pad_tb * 2.0 - b.height).max(0.0);
                    let shift_y = match b.valign {
                        VAlign::Top => 0.0,
                        VAlign::Center => slack * 0.5,
                        VAlign::Bottom => slack,
                    };
                    (
                        (ctx.y - b.pad_tb - shift_y - b.vm_offset_y - ctx.limit()).max(0.0),
                        shift_y,
                    )
                };
                let mut acc = 0.0f32;
                let mut n_fit = 0usize;
                for cl in &all_boxes[ri][slot].lines {
                    acc += cl.gap_before + cl.raw.lh;
                    if acc <= avail_y + 0.01 {
                        n_fit += 1;
                    } else {
                        break;
                    }
                }
                let total = all_boxes[ri][slot].lines.len();
                if n_fit > 0 && n_fit < total {
                    let b = &mut all_boxes[ri][slot];
                    let rest = b.lines.split_off(n_fit);
                    let rest_h: f32 = rest.iter().map(|cl| cl.gap_before + cl.raw.lh).sum();
                    b.height = (b.height - rest_h).max(0.0);
                    b.valign = VAlign::Top;
                    b.vm_offset_y += shift_y_orig;
                    deferred_vm[ri + 1].push((next_slot, rest));
                }
            }
        }

        let mut boxes = std::mem::take(&mut all_boxes[ri]);

        if in_head && row.header {
            head_rows.push((boxes.clone(), row_h));
        } else {
            in_head = false;
        }

        let page_h = ctx.top - ctx.limit();
        let avail = ctx.y - ctx.limit();
        let mut cursors = vec![0usize; boxes.len()];
        let whole_takes: Vec<usize> = boxes.iter().map(|b| b.lines.len()).collect();
        let row_fresh = segment_notes(ctx, &boxes, &cursors, &whole_takes);
        let row_area = ctx.fn_area(&row_fresh);
        let row_min = ctx.fn_min_area(&row_fresh);

        if row_h <= avail && row_h <= page_h && ctx.body_line_fits(ctx.y, row_h, row_area, row_min)
        {
            commit_notes(ctx, &row_fresh);
            place_segment(
                ctx,
                tbl,
                &boxes,
                &whole_takes,
                &mut cursors,
                row_h,
                cols_total,
                true,
            );
            ctx.y -= row_h;
        } else if (row.height.is_some() && !row.at_least) || (row.no_split && row_h <= page_h) {
            // The row must stay whole: exact height, or cantSplit. A row taller than the page
            // still splits, or it would never fit.
            if !ctx.lines.is_empty() || !ctx.rects.is_empty() {
                new_page(ctx, tbl, &head_rows, cols_total, row_top_rule(&boxes));
            }
            commit_notes(ctx, &row_fresh);
            place_segment(
                ctx,
                tbl,
                &boxes,
                &whole_takes,
                &mut cursors,
                row_h,
                cols_total,
                true,
            );
            ctx.y -= row_h;
        } else {
            // Rows may split: cut at whole lines inside the remaining space; slices share row borders.
            let mut retried = false;
            let mut placed_h = 0.0f32;
            let explicit_edges_row = boxes.iter().any(|b| b.explicit_edges);
            let content_h_row = boxes
                .iter()
                .filter(|b| !b.vm_group)
                .fold(0.0f32, |a, b| a.max(b.height + b.pad_tb * 2.0));
            let seg_rule = if explicit_edges_row {
                boxes.iter().map(|b| b.edges[2]).fold(0.0f32, f32::max)
            } else {
                0.0
            };
            loop {
                let remaining: usize = boxes
                    .iter()
                    .enumerate()
                    .map(|(i, b)| b.lines.len() - cursors[i])
                    .sum();
                if remaining == 0 {
                    break;
                }
                let pad = pad_tb * 2.0;
                let mut takes = vec![0usize; boxes.len()];
                let mut heights = vec![0.0f32; boxes.len()];
                // An explicit `atLeast` line spacing in a non-vm cell sets a minimum line-band
                // height for the row slice budget (images or oversized glyph metrics do not).
                let atleast_floor = boxes
                    .iter()
                    .enumerate()
                    .filter(|(i, b)| !b.vm_group && cursors[*i] < b.lines.len())
                    .fold(0.0f32, |a, (i, b)| match b.lines[cursors[i]].rule {
                        crate::model::LineRule::AtLeast(pt) => a.max(pt),
                        _ => a,
                    });
                let line_step = |cl: &CellLine| {
                    let lh = if matches!(cl.rule, crate::model::LineRule::Exact(_)) {
                        cl.raw.lh
                    } else {
                        cl.raw.lh.max(atleast_floor)
                    };
                    cl.gap_before + lh
                };
                // A slice brings the footnotes referenced by its lines; reserve that area and
                // re-trim the line counts until the reserved area and the line set agree.
                let mut slice_area = ctx.fn_area(&[]);
                for _ in 0..4 {
                    let avail = (ctx.y - ctx.bottom - slice_area).max(0.0);
                    let budget = (avail - pad - seg_rule).max(0.0);
                    takes.fill(0);
                    for (i, b) in boxes.iter().enumerate() {
                        let cursor = cursors[i];
                        if b.vm_group {
                            // Merged-band lines flow down from this row's top across the merge band
                            // and never inflate the slice height of a single row.
                            takes[i] = b.lines.len() - cursor;
                            heights[i] = 0.0;
                            continue;
                        }
                        let mut h = 0.0f32;
                        while cursor + takes[i] < b.lines.len() {
                            let cl = &b.lines[cursor + takes[i]];
                            let step = line_step(cl);
                            if h + step > budget + 0.01 {
                                break;
                            }
                            h += step;
                            takes[i] += 1;
                        }
                        // Honor paragraph widow/orphan control when a row slice splits a paragraph.
                        if takes[i] > 0 && cursor + takes[i] < b.lines.len() {
                            let idx = cursor + takes[i];
                            if !b.lines[idx].para_start && b.lines[idx].widow {
                                // Count lines of the split paragraph itself (not the whole cell):
                                // an orphan (<2 lines of that paragraph on this page) or widow (<2 on
                                // the next) is resolved by moving that paragraph's partial lines
                                // onto the next page, which lands on a paragraph start.
                                let mut ps = idx;
                                while ps > cursor && !b.lines[ps].para_start {
                                    ps -= 1;
                                }
                                let mut p_end = idx;
                                while p_end < b.lines.len() && !b.lines[p_end].para_start {
                                    p_end += 1;
                                }
                                if idx - ps < 2 || p_end - idx < 2 {
                                    let keep = ps - cursor;
                                    if keep < takes[i] {
                                        takes[i] = keep;
                                        h = b.lines[cursor..cursor + keep]
                                            .iter()
                                            .map(&line_step)
                                            .sum();
                                    }
                                }
                            }
                        }
                        heights[i] = h;
                    }
                    let fresh = segment_notes(ctx, &boxes, &cursors, &takes);
                    let area = ctx.fn_area(&fresh).min(ctx.fn_min_area(&fresh));
                    if (area - slice_area).abs() < 0.01 {
                        slice_area = area;
                        break;
                    }
                    slice_area = area;
                }
                let avail = (ctx.y - ctx.bottom - slice_area).max(0.0);
                // The first line band of a row stays whole across cells; never cut inside line one.
                let first_seg = cursors
                    .iter()
                    .enumerate()
                    .all(|(i, &c)| boxes[i].vm_group || c == 0);
                let orphan_first = first_seg
                    && boxes
                        .iter()
                        .enumerate()
                        .any(|(i, b)| !b.vm_group && cursors[i] < b.lines.len() && takes[i] == 0);
                let all_zero = boxes
                    .iter()
                    .enumerate()
                    .filter(|(i, b)| !b.vm_group && cursors[*i] < b.lines.len())
                    .all(|(i, _)| takes[i] == 0);
                let seg_inner = if all_zero || orphan_first {
                    if !retried {
                        retried = true;
                        new_page(ctx, tbl, &head_rows, cols_total, row_top_rule(&boxes));
                        continue;
                    }
                    // Fresh page still cannot hold one line (line taller than the text area): force one.
                    let mut mx = 0.0f32;
                    for (i, b) in boxes.iter().enumerate() {
                        if !b.vm_group && cursors[i] < b.lines.len() {
                            takes[i] = 1;
                            mx = mx.max(b.lines[cursors[i]].raw.lh);
                        }
                    }
                    mx
                } else {
                    (0..boxes.len())
                        .filter(|&i| !boxes[i].vm_group)
                        .map(|i| heights[i])
                        .fold(0.0f32, f32::max)
                };
                // The final slice still honors the row's minimum height (`atLeast` trHeight) and bottom rule.
                let base_h = seg_inner + pad + seg_rule;
                let finished = boxes
                    .iter()
                    .enumerate()
                    .all(|(i, b)| cursors[i] + takes[i] >= b.lines.len());
                let slice_min_h = row
                    .height
                    .filter(|h| row.at_least && explicit_edges_row && *h <= content_h_row + 1.0)
                    .map(|h| h + pad + seg_rule);
                // A framed `atLeast` row splits on the current page once the remaining space
                // covers its minimum outer slice height (trHeight plus both horizontal rules);
                // otherwise the whole row moves to the next page. Continuation slices keep the
                // minimum height via `slice_min_h`.
                let below_min_slice =
                    !finished && slice_min_h.is_some_and(|min_h| avail + 0.02 < min_h + seg_rule);
                if below_min_slice && !retried {
                    retried = true;
                    new_page(ctx, tbl, &head_rows, cols_total, row_top_rule(&boxes));
                    continue;
                }
                let seg_h = if let Some(min_h) = slice_min_h {
                    base_h.max(min_h)
                } else if finished {
                    (row_h - placed_h).max(base_h)
                } else {
                    base_h
                };
                // Framed slice exceeds the space left on the page while a fresh page holds it
                // whole: move the row once instead of painting past the bottom margin.
                if seg_h > avail + 0.01 && !retried {
                    retried = true;
                    if !ctx.lines.is_empty() || !ctx.rects.is_empty() {
                        new_page(ctx, tbl, &head_rows, cols_total, row_top_rule(&boxes));
                    }
                    continue;
                }
                // Commit step (all page-break retries are done): merged lines that fall below
                // this page's bottom continue in the next row's continuation slot.
                for (i, b) in boxes.iter_mut().enumerate() {
                    if !b.vm_group || cursors[i] >= b.lines.len() {
                        continue;
                    }
                    let vm_room = (ctx.y - ctx.limit() - b.pad_tb - b.vm_offset_y).max(0.0);
                    let mut vh = 0.0f32;
                    let mut keep = 0usize;
                    while cursors[i] + keep < b.lines.len() {
                        let cl = &b.lines[cursors[i] + keep];
                        let step = cl.gap_before + cl.raw.lh;
                        if vh + step > vm_room + 0.01 {
                            break;
                        }
                        vh += step;
                        keep += 1;
                    }
                    if keep < b.lines.len() - cursors[i] {
                        if let Some(next_slot) =
                            vm_next_slot[ri][i].filter(|_| ri + 1 < tbl.row_items.len())
                        {
                            let rest = b.lines.split_off(cursors[i] + keep);
                            takes[i] = keep;
                            deferred_vm[ri + 1].push((next_slot, rest));
                        }
                    }
                }
                commit_notes(ctx, &segment_notes(ctx, &boxes, &cursors, &takes));
                place_segment(
                    ctx,
                    tbl,
                    &boxes,
                    &takes,
                    &mut cursors,
                    seg_h,
                    cols_total,
                    false,
                );
                ctx.y -= seg_h;
                placed_h += seg_h;
                retried = false;
            }
        }
    }
}

/// Left border offset from the left text margin.
/// `compatibilityMode >= 15` measures `tblInd` (defaulting to 0 when omitted) from the border.
/// Earlier modes measure an explicit `tblInd` from first-cell text (placing the border one left
/// cell margin further out), while an omitted `tblInd` keeps the border on the left margin.
fn table_offset(tbl: &Table, body_w: f32, cols_total: f32, compat_mode: u32) -> f32 {
    match tbl.jc.as_deref() {
        Some("center") => return (body_w - cols_total) * 0.5,
        Some("right" | "end") => return body_w - cols_total,
        _ => {}
    }
    if compat_mode >= 15 {
        return tbl.indent.unwrap_or(0.0);
    }
    let Some(ind) = tbl.indent else {
        return 0.0;
    };
    let pad = tbl
        .row_items
        .first()
        .and_then(|r| r.cells.first())
        .and_then(|c| c.pad_l)
        .unwrap_or(tbl.cell_pad_l);
    ind - pad
}

/// Draws one row segment at the cursor, consuming the lines listed in `takes`.
#[allow(clippy::too_many_arguments)]
fn place_segment(
    ctx: &mut Ctx,
    tbl: &Table,
    boxes: &[CellBox],
    takes: &[usize],
    cursors: &mut [usize],
    seg_h: f32,
    cols_total: f32,
    respect_valign: bool,
) {
    let top = ctx.y;
    let dx = table_offset(tbl, ctx.body_w, cols_total, ctx.compat_mode);
    for (i, b) in boxes.iter().enumerate() {
        let take = takes[i];
        let taken_h: f32 = b.lines[cursors[i]..cursors[i] + take]
            .iter()
            .map(|cl| cl.gap_before + cl.raw.lh)
            .sum();
        let slack = (seg_h - b.pad_tb * 2.0 - taken_h).max(0.0);
        let shift_y = if respect_valign {
            match b.valign {
                VAlign::Top => 0.0,
                VAlign::Center => slack / 2.0,
                VAlign::Bottom => slack,
            }
        } else {
            0.0
        };
        let mut y = top - b.pad_tb - shift_y - b.vm_offset_y;
        for cl in &b.lines[cursors[i]..cursors[i] + take] {
            y -= cl.gap_before;
            let line = &cl.raw;
            let mut glyphs: Vec<Glyph> = Vec::new();
            if !line.glyphs.is_empty() {
                let shift = ctx.align_shift(line.width, cl.width, line.align);
                for g in &line.glyphs {
                    glyphs.push(Glyph {
                        gid: g.gid,
                        ch: g.ch,
                        slot: g.slot,
                        x: b.x + dx + b.edges[1] * 0.5 + b.pad_l + cl.left + shift + g.x,
                        adv: g.adv,
                        size: g.size,
                        dec: g.dec,
                        link: g.link,
                        rise: g.rise,
                        pos_rise: g.pos_rise,
                        note: g.note,
                        color: g.color,
                    });
                }
            }
            let lh = line.lh;
            let mut font_lh = 0.0f32;
            let mut ascent = 0.0f32;
            let mut descent = 0.0f32;
            for g in &glyphs {
                let s = g.slot as usize;
                font_lh = font_lh.max(g.size * ctx.base_lh.get(s).copied().unwrap_or(1.0));
                ascent = ascent.max(g.size * ctx.ascent.get(s).copied().unwrap_or(0.75));
                descent = descent.max(g.size * ctx.descent.get(s).copied().unwrap_or(0.2));
            }
            if font_lh <= 0.0 {
                font_lh = line.size * ctx.base_lh.first().copied().unwrap_or(1.0);
                ascent = line.size * ctx.ascent.first().copied().unwrap_or(0.75);
                descent = line.size * ctx.descent.first().copied().unwrap_or(0.2);
            }
            // Word places plain text in exact line boxes at 80% of the fixed height. Outside
            // exact spacing a `w:position` line puts normal text at its envelope top offset `up`,
            // while each positioned glyph shifts from there by its own `rise` (never double-counted).
            let plain_off = ((font_lh + ascent - descent) * 0.5).max(ascent);
            let baseline_off = if let LineRule::Exact(pt) = cl.rule {
                pt * 0.8
            } else if let Some((flh, up, down)) = ctx.pos_envelope(&line.glyphs) {
                up + (flh - up - down).max(0.0) * 0.5
            } else {
                plain_off
            };
            ctx.lines.push(Line {
                baseline: y - baseline_off,
                size: line.size,
                glyphs,
            });
            ctx.stats.lines += 1;
            ctx.stats.glyphs += line.glyphs.len();
            y -= lh;
        }

        let left_edge = b.x <= 0.5;
        let right_edge = (b.x + b.w) >= (cols_total - 0.5);
        let lw = if left_edge || right_edge {
            tbl.border.outer.max(tbl.border.inner)
        } else {
            tbl.border.inner
        };
        if let Some(c) = b.shade {
            ctx.rects.push(Rect {
                x: b.x + dx,
                y: top - seg_h,
                w: b.w,
                h: seg_h,
                lw: 0.0,
                fill: Some(c),
            });
        }
        if b.explicit_edges {
            let v_bot = top - seg_h + b.edges[2] * 0.5;
            let v_h = (seg_h - (b.edges[0] + b.edges[2]) * 0.5).max(0.0);
            for (x, y, w, h, lw) in [
                (b.x + dx, top + b.edges[0] * 0.5, b.w, 0.0, b.edges[0]),
                (
                    b.x + dx,
                    top - seg_h + b.edges[2] * 0.5,
                    b.w,
                    0.0,
                    b.edges[2],
                ),
                (b.x + dx, v_bot, 0.0, v_h, b.edges[1]),
                (b.x + dx + b.w, v_bot, 0.0, v_h, b.edges[3]),
            ] {
                if lw > 0.0 {
                    ctx.rects.push(Rect {
                        x,
                        y,
                        w,
                        h,
                        lw,
                        fill: None,
                    });
                }
            }
        } else if lw > 0.0 {
            ctx.rects.push(Rect {
                x: b.x + dx,
                y: top - seg_h,
                w: b.w,
                h: seg_h,
                lw,
                fill: None,
            });
        }
        cursors[i] += take;
    }
}

/// Line spacing of a paragraph, resolved from its font metrics and `w:spacing`.
fn para_spacing(p: &crate::model::Paragraph) -> Spacing {
    let base = match p.line_rule {
        LineRule::Auto => Spacing::Auto,
        LineRule::Multiple(m) => Spacing::Multiple(m),
        LineRule::Exact(pt) => Spacing::Fixed(pt),
        LineRule::AtLeast(pt) => Spacing::AtLeast(pt),
    };
    if p.snap_to_grid || matches!(base, Spacing::Fixed(_) | Spacing::AtLeast(_)) {
        base
    } else {
        Spacing::Ungridded(p.line_rule)
    }
}

/// Wrap a paragraph at measure `max_w`; a blank paragraph yields one empty line.
fn wrap_para_avail(
    ctx: &mut Ctx,
    p: &crate::model::Paragraph,
    fonts: &Fonts<'_>,
    default_pt: f32,
    nums: PageNums,
    max_w: f32,
    squeeze_band: (f32, f32),
) -> Vec<RawLine> {
    let size = p
        .runs
        .iter()
        .filter_map(|r| r.format.size_hp)
        .map(|v| v as f32 / 2.0)
        .fold(default_pt, f32::max);
    if p.runs
        .iter()
        .all(|r| r.text.is_empty() && r.image.is_none())
    {
        let mark_pt = p.mark.size_hp.map(|v| v as f32 / 2.0).unwrap_or(size);
        let mark_slot = p
            .mark
            .font_ascii
            .as_deref()
            .and_then(|n| fonts.names.get(n).copied())
            .unwrap_or(0);
        return vec![RawLine {
            glyphs: Vec::new(),
            images: Vec::new(),
            img_h: 0.0,
            size: mark_pt,
            slot_hint: mark_slot,
            lh: 0.0,
            align: Align::Left,
            width: 0.0,
        }];
    }
    let tab = TabCfg {
        stops: &p.tabs,
        step: ctx.default_tab,
        left: p.left_indent,
    };
    let mut raw = wrap_runs(
        &p.runs,
        p.auto_space,
        fonts,
        default_pt,
        max_w,
        p.align == Align::Justify,
        matches!(p.align, Align::Left | Align::Justify) && p.overflow_punct,
        squeeze_band,
        p.first_indent,
        nums,
        &tab,
        &mut ctx.links,
        &ctx.page_refs,
    );
    if p.align == Align::Justify {
        finish_justified(&mut raw, max_w);
    }
    raw
}

/// Height of the first row of a table for `keepNext` lookahead.
fn first_table_row_h(
    ctx: &mut Ctx,
    tbl: &Table,
    fonts: &Fonts<'_>,
    default_pt: f32,
    nums: PageNums,
) -> f32 {
    let Some(row) = tbl.row_items.first() else {
        return 0.0;
    };
    let cols = resolve_cols(
        tbl,
        ctx.body_w,
        fonts,
        default_pt,
        &ctx.page_refs,
        ctx.default_tab,
        ctx.compat_mode,
    );
    let mut col = 0usize;
    let mut max_cell_h = 0.0f32;
    for cell in &row.cells {
        let span = cell.span.max(1);
        let mut w: f32 = (0..span)
            .map(|i| cols.get(col + i).copied().unwrap_or(0.0))
            .sum();
        if w <= 0.0 {
            w = cell.width.unwrap_or(ctx.body_w);
        }
        col += span;
        let pad_l_w = cell
            .pad_l
            .unwrap_or(tbl.cell_pad_l)
            .max(cell.borders[1].unwrap_or(tbl.border.inner) * 0.5);
        let pad_r_w = cell
            .pad_r
            .unwrap_or(tbl.cell_pad_r)
            .max(cell.borders[3].unwrap_or(tbl.border.inner) * 0.5);
        let mut cell_h = 0.0f32;
        for p in &cell.paras {
            let inner_w = (w - pad_l_w - pad_r_w - p.left_indent - p.right_indent).max(1.0);
            ctx.spacing = para_spacing(p);
            let lines = wrap_para_avail(ctx, p, fonts, default_pt, nums, inner_w, CELL_SQUEEZE);
            for l in &lines {
                cell_h += ctx.line_box(l, l.size, l.img_h).lh;
            }
        }
        max_cell_h = max_cell_h.max(cell_h);
    }
    max_cell_h + tbl.cell_pad_tb * 2.0 + tbl.border.inner.min(0.5)
}

/// Whether the keepNext chain of non-table paragraphs `cs..=ce` (inclusive) fits on the current
/// page from cursor `y_start` (first paragraph's before gap already applied). When the chain's
/// last paragraph has keepNext before a table, the table's first row must also fit.
#[allow(clippy::too_many_arguments)]
fn chain_fits_here(
    ctx: &mut Ctx,
    blocks: &[Block],
    cs: usize,
    ce: usize,
    y_start: f32,
    fonts: &Fonts<'_>,
    default_pt: f32,
    nums: PageNums,
) -> bool {
    let saved_spacing = ctx.spacing;
    let links_len = ctx.links.uris.len();
    let mut y = y_start;
    let mut extra_notes: Vec<u32> = Vec::new();
    let mut prev_after = 0.0f32;
    let mut prev_style: Option<&str> = None;
    let mut fits = true;

    for k in cs..=ce {
        let Some(Block::Para(q)) = blocks.get(k) else {
            fits = false;
            break;
        };
        if q.in_table {
            fits = false;
            break;
        }
        if k > cs {
            // Empty style key represents the default paragraph style (`w:pStyle` omitted).
            let same_style =
                q.contextual && prev_style == Some(q.style_id.as_deref().unwrap_or(""));
            let qb = if same_style { 0.0 } else { q.before.max(0.0) };
            y -= if same_style { 0.0 } else { prev_after.max(qb) };
        }
        ctx.spacing = para_spacing(q);
        let avail = (ctx.body_w - q.left_indent - q.right_indent).max(1.0);
        let lines = wrap_para_avail(ctx, q, fonts, default_pt, nums, avail, BODY_SQUEEZE);
        let total = lines.len();
        let mut y_local = y;
        let mut extra_local = extra_notes.clone();
        let mut n_fit = 0usize;
        for l in &lines {
            let mut new_here = Vec::new();
            for g in &l.glyphs {
                if g.note != NO_NOTE {
                    let num = g.note as u32;
                    if !ctx.fn_page.contains(&num)
                        && !extra_local.contains(&num)
                        && !new_here.contains(&num)
                    {
                        new_here.push(num);
                    }
                }
            }
            let mut trial_notes = extra_local.clone();
            let area_old = ctx.fn_area(&extra_local);
            trial_notes.extend(new_here.iter().copied());
            let area = ctx.fn_area(&trial_notes);
            let min_area = ctx.fn_min_area(&trial_notes);
            let b = ctx.line_box(l, l.size, l.img_h);
            if !ctx.body_text_fits(
                y_local,
                b.edge,
                b.ascent + b.extra,
                NoteFit {
                    area,
                    min_area,
                    area_old,
                    has_new: !new_here.is_empty(),
                },
            ) {
                break;
            }
            y_local -= b.lh;
            extra_local = trial_notes;
            n_fit += 1;
        }
        if n_fit > 0 && n_fit < total && q.widow && total >= 2 {
            if total - n_fit == 1 {
                n_fit -= 1;
            }
            if n_fit == 1 {
                n_fit = 0;
            }
        }
        if n_fit > 0 && n_fit < total && q.keep_lines {
            n_fit = 0;
        }
        if n_fit == 0 {
            fits = false;
            break;
        }
        if !q.keep_lines && n_fit < total {
            break;
        }
        y = y_local;
        extra_notes = extra_local;
        prev_after = q.after.max(0.0);
        prev_style = Some(q.style_id.as_deref().unwrap_or(""));
    }

    if fits {
        if let Some(Block::Para(q_last)) = blocks.get(ce) {
            if q_last.keep_next {
                if let Some(Block::Table(t)) = blocks.get(ce + 1) {
                    ctx.spacing = para_spacing(q_last);
                    let th = first_table_row_h(ctx, t, fonts, default_pt, nums);
                    let need_y = y - q_last.after.max(0.0);
                    let area = ctx.fn_area(&extra_notes);
                    let min_area = ctx.fn_min_area(&extra_notes);
                    if !ctx.body_line_fits(need_y, th, area, min_area) {
                        fits = false;
                    }
                }
            }
        }
    }

    ctx.links.uris.truncate(links_len);
    ctx.spacing = saved_spacing;
    fits
}

/// Section-end endnotes grouped by section, laid out before each section break when active.
struct SectEndNotes<'a> {
    sep: &'a [Block],
    notes: &'a [Vec<Block>],
}

/// Footnote reservation budgets for one candidate body line.
#[derive(Clone, Copy)]
struct NoteFit {
    area: f32,
    min_area: f32,
    area_old: f32,
    has_new: bool,
}

/// Mutable page-flow state of `Ctx` saved around a trial run. Append-only collections are
/// rolled back by length and `pages` by `truncate` so pre-existing pages stay untouched.
struct FlowSnap {
    pages_len: usize,
    lines: Vec<Line>,
    rects: Vec<Rect>,
    images: Vec<PlacedImage>,
    y: f32,
    top: f32,
    bottom: f32,
    body_w: f32,
    spacing: Spacing,
    stats: Stats,
    prev_style: Option<String>,
    pending_after: f32,
    links_len: usize,
    anchors_len: usize,
    setup: PageSetup,
    sec: usize,
    hf_sec: usize,
    num_offset: i32,
    page_is_sec_start: bool,
    sec_title_pg: bool,
    fn_page: Vec<u32>,
    fn_carry: Vec<FnLine>,
    en_flow: bool,
    en_cont_pages_len: usize,
    keep_trailing_break_page: bool,
    fn_area_body: bool,
    fn_mode_decided: bool,
}

impl FlowSnap {
    fn capture(ctx: &Ctx) -> Self {
        Self {
            pages_len: ctx.pages.len(),
            lines: ctx.lines.clone(),
            rects: ctx.rects.clone(),
            images: ctx.images.clone(),
            y: ctx.y,
            top: ctx.top,
            bottom: ctx.bottom,
            body_w: ctx.body_w,
            spacing: ctx.spacing,
            stats: ctx.stats,
            prev_style: ctx.prev_style.clone(),
            pending_after: ctx.pending_after,
            links_len: ctx.links.uris.len(),
            anchors_len: ctx.anchors.len(),
            setup: ctx.setup,
            sec: ctx.sec,
            hf_sec: ctx.hf_sec,
            num_offset: ctx.num_offset,
            page_is_sec_start: ctx.page_is_sec_start,
            sec_title_pg: ctx.sec_title_pg,
            fn_page: ctx.fn_page.clone(),
            fn_carry: ctx.fn_carry.clone(),
            en_flow: ctx.en_flow,
            en_cont_pages_len: ctx.en_cont_pages_len,
            keep_trailing_break_page: ctx.keep_trailing_break_page,
            fn_area_body: ctx.fn_area_body,
            fn_mode_decided: ctx.fn_mode_decided,
        }
    }

    fn restore(&self, ctx: &mut Ctx) {
        ctx.pages.truncate(self.pages_len);
        ctx.lines = self.lines.clone();
        ctx.rects = self.rects.clone();
        ctx.images = self.images.clone();
        ctx.y = self.y;
        ctx.top = self.top;
        ctx.bottom = self.bottom;
        ctx.body_w = self.body_w;
        ctx.spacing = self.spacing;
        ctx.stats = self.stats;
        ctx.prev_style = self.prev_style.clone();
        ctx.pending_after = self.pending_after;
        ctx.links.uris.truncate(self.links_len);
        ctx.anchors.truncate(self.anchors_len);
        ctx.setup = self.setup;
        ctx.sec = self.sec;
        ctx.hf_sec = self.hf_sec;
        ctx.num_offset = self.num_offset;
        ctx.page_is_sec_start = self.page_is_sec_start;
        ctx.sec_title_pg = self.sec_title_pg;
        ctx.fn_page = self.fn_page.clone();
        ctx.fn_carry = self.fn_carry.clone();
        ctx.en_flow = self.en_flow;
        ctx.en_cont_pages_len = self.en_cont_pages_len;
        ctx.keep_trailing_break_page = self.keep_trailing_break_page;
        ctx.fn_area_body = self.fn_area_body;
        ctx.fn_mode_decided = self.fn_mode_decided;
    }
}

/// Word reserves full footnote height on a page unless doing so pushes a footnote reference off
/// the page that the minimum-area layout keeps there. Trial both modes on the live layout state
/// up to the next page break, then keep one mode for the open page.
#[allow(clippy::too_many_arguments)]
fn decide_page_fn_mode(
    ctx: &mut Ctx,
    blocks: &[Block],
    bi: usize,
    fonts: &Fonts<'_>,
    default_pt: f32,
    nums: PageNums,
    secs: &[Section],
    sect_end: Option<&SectEndNotes<'_>>,
) {
    let snap = FlowSnap::capture(ctx);
    let target_pages = snap.pages_len + 1;

    let run_trial = |ctx: &mut Ctx, area_mode: bool| -> Vec<u32> {
        snap.restore(ctx);
        ctx.fn_trial = true;
        ctx.fn_area_body = area_mode;
        ctx.fn_mode_decided = true;
        ctx.trial_stop_pages = target_pages;
        ctx.trial_page_notes.clear();
        layout_blocks(ctx, &blocks[bi..], fonts, default_pt, nums, secs, sect_end);
        if ctx.pages.len() >= target_pages {
            ctx.trial_page_notes.clone()
        } else {
            ctx.fn_page.clone()
        }
    };

    let notes_a = run_trial(ctx, true);
    let notes_m = run_trial(ctx, false);

    snap.restore(ctx);
    ctx.fn_trial = false;
    ctx.trial_stop_pages = 0;
    ctx.trial_page_notes.clear();
    ctx.fn_area_body = notes_m.iter().all(|n| notes_a.contains(n));
    ctx.fn_mode_decided = true;
}

/// Record a paragraph's bookmarks on the page holding its first placed line. Called after
/// `push_line` returns so page moves from `keepNext` chains, `keepLines`, widow control or
/// footnote area fitting are reflected in both `PAGEREF` fields and internal link targets.
fn record_para_bookmarks(ctx: &mut Ctx, names: &[Box<str>]) {
    for name in names {
        ctx.anchors.push((name.clone(), ctx.pages.len() as u32));
    }
}

fn layout_blocks(
    ctx: &mut Ctx,
    blocks: &[Block],
    fonts: &Fonts<'_>,
    default_pt: f32,
    nums: PageNums,
    secs: &[Section],
    sect_end: Option<&SectEndNotes<'_>>,
) {
    for (bi, block) in blocks.iter().enumerate() {
        if ctx.fn_trial && ctx.pages.len() >= ctx.trial_stop_pages {
            break;
        }
        let decide_here = !ctx.fn_trial
            && !ctx.en_flow
            && !ctx.fn_mode_decided
            && !ctx.fn_cache.is_empty()
            && (!ctx.fn_carry.is_empty()
                || match block {
                    Block::Para(p) if !p.in_table => p
                        .runs
                        .iter()
                        .any(|r| r.note.is_some_and(|n| !ctx.fn_page.contains(&n))),
                    _ => false,
                });
        if decide_here {
            decide_page_fn_mode(ctx, blocks, bi, fonts, default_pt, nums, secs, sect_end);
        }
        match block {
            Block::Para(p) => {
                // `w:pageBreakBefore` starts a new page unless already at a fresh page top
                // (document start, after an explicit break, or after a section break).
                let broke_for_pbb =
                    p.page_break_before && !p.in_table && !ctx.en_flow && ctx.top - ctx.y > 0.05;
                // After `w:pageBreakBefore`, Word keeps only `max(0, before - prev_after)` above
                // the first line rather than full space-before or zero.
                let pbb_before = if broke_for_pbb {
                    (p.before.max(0.0) - ctx.pending_after).max(0.0)
                } else {
                    0.0
                };
                if broke_for_pbb {
                    ctx.end_page();
                    ctx.prev_style = None;
                }
                let body_w = ctx.body_w;
                let size = p
                    .runs
                    .iter()
                    .filter_map(|r| r.format.size_hp)
                    .map(|v| v as f32 / 2.0)
                    .fold(default_pt, f32::max);
                // Line height depends only on font metrics and `w:spacing`; docGrid linePitch stays out.
                ctx.spacing = para_spacing(p);
                ctx.para_pt = p
                    .mark
                    .size_hp
                    .or(p.para_rpr.size_hp)
                    .map(|v| v as f32 / 2.0)
                    .unwrap_or(default_pt);
                // `w:contextualSpacing` suppresses space-before only between same-style paragraphs; space-after still applies.
                // Word keeps space-before at the top of the document and after page or section breaks; a paragraph
                // pushed to a fresh page by flow loses it, which `take == 0` below already does.
                let same_style = p.contextual
                    && !p.in_table
                    && ctx.prev_style.as_deref() == Some(p.style_id.as_deref().unwrap_or(""));
                // On one page adjacent paragraph spacing is max(after, before); a fresh page top
                // starts with `pending_after` already cleared, so only space-before applies there.
                // With `w:contextualSpacing` between matching styles both sides' spacing is ignored.
                let before = if same_style { 0.0 } else { p.before.max(0.0) };
                let pending_after = if same_style { 0.0 } else { ctx.pending_after };
                let keeps_next = |b: &Block| -> bool {
                    match b {
                        Block::Para(q) => !q.in_table && q.keep_next,
                        Block::Table(t) => t.row_items.last().is_some_and(|row| {
                            row.cells
                                .iter()
                                .any(|c| c.paras.last().is_some_and(|p| p.keep_next))
                        }),
                        _ => false,
                    }
                };
                let linked_from_prev = bi > 0 && keeps_next(&blocks[bi - 1]);
                let mut ce = bi;
                while matches!(blocks.get(ce), Some(Block::Para(q)) if !q.in_table && q.keep_next)
                    && matches!(blocks.get(ce + 1), Some(Block::Para(q)) if !q.in_table)
                {
                    ce += 1;
                }
                let body_page_nonempty = ctx.top - ctx.y > 0.05;
                // A keepNext chain moves to the next page only as a whole from its start when it
                // cannot fit on the current page; once a chain has begun on a page (also across a
                // keepNext-bound table), later paragraphs flow by their own keepLines and widow rules.
                let mut broke_for_chain = false;
                if !linked_from_prev && p.keep_next && body_page_nonempty {
                    let start_y = ctx.y - pending_after.max(before);
                    if !chain_fits_here(ctx, blocks, bi, ce, start_y, fonts, default_pt, nums) {
                        ctx.end_page();
                        broke_for_chain = true;
                    }
                }
                ctx.y -= if broke_for_pbb {
                    pbb_before
                } else if broke_for_chain {
                    pending_after
                } else {
                    pending_after.max(before)
                };
                ctx.pending_after = 0.0;
                // `relativeFrom="paragraph"` uses this first line-box top, after
                // resolving the preceding after/before gap.
                let para_top = ctx.y;
                let left = p.left_indent;
                let avail = (body_w - left - p.right_indent).max(1.0);
                if p.runs
                    .iter()
                    .all(|r| r.text.is_empty() && r.image.is_none())
                {
                    // An empty paragraph's line box is sized by its paragraph mark (w:pPr/w:rPr),
                    // not by a neighbouring run's size or the document default font.
                    let mark_pt = p.mark.size_hp.map(|v| v as f32 / 2.0).unwrap_or(size);
                    let mark_slot = p
                        .mark
                        .font_ascii
                        .as_deref()
                        .and_then(|n| fonts.names.get(n).copied())
                        .unwrap_or(0);
                    ctx.push_line(
                        Vec::new(),
                        Vec::new(),
                        0.0,
                        mark_pt,
                        Align::Left,
                        body_w - p.right_indent,
                        left,
                        mark_slot,
                    );
                    record_para_bookmarks(ctx, &p.bookmarks);
                } else {
                    let tab = TabCfg {
                        stops: &p.tabs,
                        step: ctx.default_tab,
                        left,
                    };
                    let mut pending = wrap_runs(
                        &p.runs,
                        p.auto_space,
                        fonts,
                        default_pt,
                        avail,
                        p.align == Align::Justify,
                        matches!(p.align, Align::Left | Align::Justify) && p.overflow_punct,
                        BODY_SQUEEZE,
                        p.first_indent,
                        nums,
                        &tab,
                        &mut ctx.links,
                        &ctx.page_refs,
                    );
                    if p.align == Align::Justify {
                        finish_justified(&mut pending, avail);
                    }
                    // Widow and orphan control: Word keeps two lines of a paragraph together
                    // across a page break, so a lone line at either edge moves to the next page.
                    // `keepLines` moves the whole paragraph when it fits on one page.
                    let mut bm_recorded = p.bookmarks.is_empty();
                    while !pending.is_empty() {
                        let total = pending.len();
                        let fit = ctx.count_fit(&pending);
                        let mut take = fit;
                        if take > 0
                            && take < total
                            && p.keep_lines
                            && !p.in_table
                            && ctx.count_fit_from(ctx.top, &pending) >= total
                        {
                            take = 0;
                        }
                        if take < total && p.widow && !p.in_table && total >= 2 {
                            if total - take == 1 {
                                take -= 1;
                            }
                            if take == 1 {
                                take = 0;
                            }
                        }
                        if take == 0 {
                            if ctx.only_cont_sep_on_page()
                                && ctx.fn_page.is_empty()
                                && ctx.fn_carry.is_empty()
                            {
                                take = fit.max(1);
                            } else if ctx.lines.is_empty()
                                && ctx.fn_page.is_empty()
                                && ctx.fn_carry.is_empty()
                            {
                                take = 1;
                            } else {
                                ctx.end_page();
                                continue;
                            }
                        }
                        for mut l in pending.drain(..take) {
                            ctx.stats.glyphs += l.glyphs.len();
                            ctx.push_line(
                                l.glyphs,
                                std::mem::take(&mut l.images),
                                l.img_h,
                                l.size,
                                p.align,
                                body_w - p.right_indent,
                                left,
                                0,
                            );
                            if !bm_recorded {
                                record_para_bookmarks(ctx, &p.bookmarks);
                                bm_recorded = true;
                            }
                        }
                    }
                    if !bm_recorded {
                        record_para_bookmarks(ctx, &p.bookmarks);
                    }
                }
                if ctx.track_para_boxes {
                    ctx.para_boxes.push((para_top, ctx.y));
                }
                ctx.pending_after = p.after.max(0.0);
                ctx.prev_style = Some(p.style_id.clone().unwrap_or_default());
                ctx.spacing = Spacing::Auto;
            }
            Block::Table(t) => {
                ctx.y -= ctx.pending_after;
                ctx.pending_after = 0.0;
                ctx.prev_style = None;
                layout_table(ctx, t, fonts, default_pt);
                ctx.pending_after = 0.0;
            }
            Block::Image(img) => {
                ctx.y -= ctx.pending_after;
                ctx.pending_after = 0.0;
                ctx.prev_style = None;
                let body_w = ctx.body_w;
                let w = img.w.min(body_w);
                let h = if img.w > 0.0 {
                    img.h * (w / img.w)
                } else {
                    img.h
                };
                if h > 0.0 && h <= ctx.top - ctx.limit() {
                    ctx.spacing = Spacing::Auto;
                    if !ctx.lines.is_empty() && ctx.y - h < ctx.limit() {
                        ctx.end_page();
                    }
                    let x = match img.align {
                        Align::Center => (body_w - w) / 2.0,
                        Align::Right => body_w - w,
                        _ => 0.0,
                    };
                    ctx.images.push(PlacedImage {
                        id: img.id,
                        x,
                        y: ctx.y - h,
                        w,
                        h,
                        rotation: 0.0,
                        crop: [0.0; 4],
                    });
                    ctx.stats.images += 1;
                    ctx.y -= h;
                } else {
                    ctx.stats.skipped_images += 1;
                }
            }
            Block::PageBreak => {
                ctx.pending_after = 0.0;
                ctx.prev_style = None;
                ctx.end_page();
            }
            // Section break: flush this section's endnotes when placed at `sectEnd`, then start the
            // next section on a new page. Word ends the page after section-end notes even for `continuous`.
            Block::SectionBreak(k) => {
                let Some(sec) = secs.get(*k) else { continue };
                let mut notes_flushed_page = false;
                let prev_notes = sect_end.and_then(|se| se.notes.get(k.saturating_sub(1)));
                if let (Some(se), Some(sn)) = (sect_end, prev_notes) {
                    if !sn.is_empty() {
                        // Keep the preceding paragraph's space-after before the leading separator,
                        // matching the document-final endnote stream.
                        layout_endnote_stream(ctx, se.sep, sn, fonts, default_pt, nums, secs);
                        ctx.pending_after = 0.0;
                        if !ctx.lines.is_empty() || !ctx.rects.is_empty() || !ctx.images.is_empty()
                        {
                            ctx.end_page();
                        }
                        notes_flushed_page = true;
                    }
                }
                ctx.pending_after = 0.0;
                // Two adjacent section breaks mean the section in between had only an invisible
                // section-break paragraph. A non-continuous break already gave that section a fresh
                // page, which belongs to it even though it carries no body glyphs.
                let prev_break_fresh = bi > 0
                    && matches!(
                        blocks.get(bi - 1),
                        Some(Block::SectionBreak(pk))
                            if secs.get(*pk).is_some_and(|s| s.break_type != SectBreak::Continuous)
                    );
                let body_empty =
                    ctx.lines.is_empty() && ctx.rects.is_empty() && ctx.images.is_empty();
                let must_close = !notes_flushed_page && (prev_break_fresh || !body_empty);
                match sec.break_type {
                    SectBreak::Continuous if !notes_flushed_page => {
                        // Word ignores pgNumType restarts when a continuous section shares a page.
                        if body_empty {
                            apply_pg_num_restart(ctx, sec);
                        }
                        ctx.enter_section(sec, *k, body_empty);
                    }
                    SectBreak::NextPage | SectBreak::Continuous => {
                        if must_close {
                            ctx.end_page();
                        }
                        apply_pg_num_restart(ctx, sec);
                        ctx.enter_section(sec, *k, true);
                    }
                    SectBreak::OddPage | SectBreak::EvenPage => {
                        if must_close {
                            ctx.end_page();
                        }
                        // With pgNumType/@w:start the restarted number is shifted to match parity
                        // instead of inserting a physical filler page.
                        apply_pg_num_restart(ctx, sec);
                        ctx.enter_section(sec, *k, true);
                        let want_odd = sec.break_type == SectBreak::OddPage;
                        let next_no = ctx.pages.len() as i32 + 1 + ctx.num_offset;
                        let on_parity = next_no.rem_euclid(2) == if want_odd { 1 } else { 0 };
                        if !on_parity {
                            // Filler page uses the new section's page geometry (set by enter_section above).
                            ctx.end_blank_page();
                        }
                    }
                }
            }
        }
    }
}

/// Lay out one endnote run in body flow: leading separator paragraph and rule, then note paragraphs.
/// Pages entered while note paragraphs are being placed receive the continuation separator at page top.
fn layout_endnote_stream(
    ctx: &mut Ctx,
    sep: &[Block],
    notes: &[Block],
    fonts: &Fonts<'_>,
    default_pt: f32,
    nums: PageNums,
    secs: &[Section],
) {
    if notes.is_empty() {
        return;
    }
    if !sep.is_empty() {
        // Word lays out the separator pseudo-paragraph outside the docGrid: its line box
        // keeps the natural font height even when it inherits snap-to-grid.
        let mut sep_blocks = sep.to_vec();
        for b in &mut sep_blocks {
            if let Block::Para(p) = b {
                p.snap_to_grid = false;
            }
        }
        layout_blocks(ctx, &sep_blocks, fonts, default_pt, nums, secs, None);
        if let Some(base) = ctx.lines.last().map(|l| l.baseline) {
            ctx.rects.push(Rect {
                x: 0.0,
                y: base + 2.4 - 0.36,
                w: NOTE_SEP_WIDTH.min(ctx.body_w),
                h: 0.72,
                lw: 0.0,
                fill: Some(0),
            });
        }
    }
    ctx.en_flow = true;
    layout_blocks(ctx, notes, fonts, default_pt, nums, secs, None);
    ctx.en_flow = false;
    ctx.en_cont_pages_len = usize::MAX;
}

/// Lay out every footnote at the body width once; the page pass only moves the lines it needs.
/// Effective gap above a footnote line: footnote-start lines take `max(prev after, lead)`, the first line takes 0.
fn eff_note_gap(l: &FnLine, prev_trail: Option<f32>) -> f32 {
    match prev_trail {
        None => 0.0,
        Some(pt) if l.note_start => pt.max(l.lead),
        Some(_) => l.gap,
    }
}

/// Returns (sum of line heights and effective gaps, trailing `after` of the last line).
fn note_block<'a>(it: impl Iterator<Item = &'a FnLine>) -> (f32, f32) {
    let mut h = 0.0f32;
    let mut prev_trail: Option<f32> = None;
    for l in it {
        h += l.lh + eff_note_gap(l, prev_trail);
        prev_trail = Some(l.trail);
    }
    (h, prev_trail.unwrap_or(0.0))
}

/// Base offset from the footnote text block top up to the separator rule, excluding the
/// rule's offset above the separator paragraph baseline: separator space-after plus the
/// distance from the separator line-box baseline down to its box bottom.
fn sep_base_offset_x(
    size: f32,
    slot: usize,
    after: f32,
    rule: LineRule,
    base_lh: &[f32],
    ascent: &[f32],
    descent: &[f32],
) -> f32 {
    let blh = base_lh.get(slot).copied().unwrap_or(1.0);
    let asc = size * ascent.get(slot).copied().unwrap_or(0.75);
    let desc = size * descent.get(slot).copied().unwrap_or(0.2);
    let font_lh = size * blh;
    let (lh, base_off) = match rule {
        LineRule::Exact(h) => (h, h * 0.8),
        LineRule::AtLeast(h) => {
            let lh = font_lh.max(h);
            let extra = (font_lh - asc - desc).max(0.0) * 0.5;
            (lh, asc + extra)
        }
        LineRule::Auto => {
            let extra = (font_lh - asc - desc).max(0.0) * 0.5;
            (font_lh, asc + extra)
        }
        LineRule::Multiple(m) => {
            let lh = font_lh * m;
            let extra = (font_lh - asc - desc).max(0.0) * 0.5;
            (lh, asc + extra)
        }
    };
    after.max(0.0) + (lh - base_off).max(0.0)
}

fn stitch_note_gaps(lines: &mut [FnLine]) {
    let mut prev_trail: Option<f32> = None;
    for (i, l) in lines.iter_mut().enumerate() {
        l.gap = if i == 0 {
            0.0
        } else {
            eff_note_gap(l, prev_trail)
        };
        prev_trail = Some(l.trail);
    }
}

fn wrap_footnotes(
    ctx: &mut Ctx,
    src: &HashMap<u32, Vec<Block>>,
    fonts: &Fonts<'_>,
    default_pt: f32,
) {
    let mut para_id = 0usize;
    for (&num, blocks) in src {
        let mut out: Vec<FnLine> = Vec::new();
        let mut pending_gap = 0.0f32;
        let mut last_after = 0.0f32;
        for block in blocks {
            let Block::Para(p) = block else { continue };
            let this_para = para_id;
            para_id += 1;
            let fn_base = match p.line_rule {
                LineRule::Auto => Spacing::Auto,
                LineRule::Multiple(m) => Spacing::Multiple(m),
                LineRule::Exact(pt) => Spacing::Fixed(pt),
                LineRule::AtLeast(pt) => Spacing::AtLeast(pt),
            };
            ctx.spacing =
                if p.snap_to_grid || matches!(fn_base, Spacing::Fixed(_) | Spacing::AtLeast(_)) {
                    fn_base
                } else {
                    Spacing::Ungridded(p.line_rule)
                };
            let left = p.left_indent;
            let avail = ctx.body_w - left;
            let tab = TabCfg {
                stops: &p.tabs,
                step: ctx.default_tab,
                left,
            };
            let mut raw = wrap_runs(
                &p.runs,
                p.auto_space,
                fonts,
                default_pt,
                avail,
                p.align == Align::Justify,
                matches!(p.align, Align::Left | Align::Justify) && p.overflow_punct,
                FOOTNOTE_SQUEEZE,
                p.first_indent,
                PageNums::DISABLED,
                &tab,
                &mut ctx.links,
                &ctx.page_refs,
            );
            if raw.is_empty()
                && p.runs
                    .iter()
                    .all(|r| r.text.is_empty() && r.image.is_none())
            {
                raw.push(RawLine {
                    glyphs: Vec::new(),
                    images: Vec::new(),
                    img_h: 0.0,
                    size: default_pt,
                    slot_hint: 0,
                    lh: default_pt * fonts.base_lh[0],
                    align: p.align,
                    width: 0.0,
                });
            }
            let is_note_first = out.is_empty();
            let mut first = true;
            if p.align == Align::Justify {
                finish_justified(&mut raw, avail);
            }
            for mut l in raw {
                l.align = p.align;
                let b = ctx.line_box(&l, l.size, l.img_h);
                // Space before the first footnote is dropped; later paragraphs keep their spacing.
                let gap = if first {
                    if out.is_empty() {
                        0.0
                    } else {
                        pending_gap.max(p.before)
                    }
                } else {
                    0.0
                };
                out.push(FnLine {
                    raw: l,
                    lh: b.lh,
                    ascent: b.ascent,
                    extra: b.extra,
                    align: p.align,
                    left,
                    avail,
                    gap,
                    lead: if is_note_first && first {
                        p.before.max(0.0)
                    } else {
                        0.0
                    },
                    trail: 0.0,
                    note_start: is_note_first && first,
                    para: this_para,
                    widow: p.widow,
                });
                first = false;
            }
            pending_gap = p.after.max(0.0);
            last_after = pending_gap;
        }
        if let Some(last) = out.last_mut() {
            last.trail = last_after;
        }
        ctx.fn_cache.insert(num, out);
    }
    ctx.spacing = Spacing::Auto;
}

/// Fit a VML text watermark into its shape box. `fitpath` stretches glyph ink to the box in both
/// axes; older textpath markup fixes the font size to the shape height and the advance to its width.
fn place_watermark(
    wm: &TextWatermark,
    fonts: &Fonts<'_>,
    setup: &PageSetup,
    page_refs: &HashMap<Box<str>, PageRef>,
) -> Option<PageMark> {
    let fmt = Format {
        font_ascii: wm.font.clone(),
        font_ea: wm.font.clone(),
        size_hp: Some(200),
        bold: wm.bold.then_some(true),
        italic: wm.italic.then_some(true),
        ..Format::default()
    };
    let run = Run {
        text: wm.text.clone(),
        format: fmt,
        ..Run::default()
    };
    let mut links = Links::default();
    let tab = TabCfg {
        stops: &[],
        step: 36.0,
        left: 0.0,
    };
    let raw = wrap_runs(
        std::slice::from_ref(&run),
        false,
        fonts,
        100.0,
        1.0e7,
        false,
        false,
        (1.0, 0.0),
        0.0,
        PageNums::DISABLED,
        &tab,
        &mut links,
        page_refs,
    );
    let line = raw.first()?;
    if line.glyphs.is_empty() {
        return None;
    }
    let mut glyphs = line.glyphs.clone();
    let mut min_x = f32::INFINITY;
    let mut max_x = f32::NEG_INFINITY;
    let mut min_y = f32::INFINITY;
    let mut max_y = f32::NEG_INFINITY;
    for g in &glyphs {
        let Some(face) = fonts.faces.get(g.slot as usize).and_then(|f| f.as_ref()) else {
            continue;
        };
        let upem = fonts.metrics[g.slot as usize].upem;
        let Some(b) = face.glyph_bounding_box(ttf_parser::GlyphId(g.gid)) else {
            continue;
        };
        let s = g.size / upem;
        min_x = min_x.min(g.x + b.x_min as f32 * s);
        max_x = max_x.max(g.x + b.x_max as f32 * s);
        min_y = min_y.min(b.y_min as f32 * s);
        max_y = max_y.max(b.y_max as f32 * s);
    }
    if !(min_x.is_finite() && max_x > min_x && max_y > min_y) {
        return None;
    }
    let (size_em, hscale) = if wm.fit_path {
        let size_em = 100.0 * wm.height / (max_y - min_y);
        let ink_w = (max_x - min_x) * size_em / 100.0;
        (size_em, wm.width / ink_w)
    } else {
        let size_em = wm.height;
        let advance_w = line.width * size_em / 100.0;
        (size_em, wm.width / advance_w)
    };
    if !(size_em.is_finite() && hscale.is_finite() && hscale > 0.0) {
        return None;
    }
    let scale = size_em / 100.0;
    let center_x = (min_x + max_x) * 0.5 * scale;
    let baseline_offset = -(min_y + max_y) * 0.5 * scale;
    for g in &mut glyphs {
        g.x = g.x * scale - center_x;
        g.adv *= scale;
        g.size = size_em;
        g.rise = 0.0;
        g.pos_rise = 0.0;
        g.link = u16::MAX;
    }
    let cx = if wm.page_x {
        setup.width * 0.5
    } else {
        setup.margin_left + setup.body_width() * 0.5
    };
    let cy = if wm.page_y {
        setup.height * 0.5
    } else {
        setup.margin_bottom + setup.body_height() * 0.5
    };
    let deg = (360.0 - wm.rotation.rem_euclid(360.0)).rem_euclid(360.0);
    let rad = deg.to_radians();
    let (sin, cos) = rad.sin_cos();
    Some(PageMark {
        glyphs,
        size: size_em,
        hscale,
        rotation: deg,
        x: cx - sin * baseline_offset,
        y: cy + cos * baseline_offset,
        color: wm.color,
        alpha: wm.alpha,
    })
}

pub fn layout(
    doc: &Doc,
    set: &FontSet,
    names: &HashMap<String, usize>,
    default_pt: f32,
    page_refs: &HashMap<Box<str>, PageRef>,
) -> (Layout, Stats) {
    let fonts = Fonts::new(set, names);
    let ascent: Vec<f32> = fonts.metrics.iter().map(|m| m.ascent).collect();
    let descent: Vec<f32> = fonts.metrics.iter().map(|m| -m.descender).collect();
    let base_lh = fonts.base_lh.clone();

    // Lay out blocks at the given top cursor y; used for header/footer regions outside body margins.
    let region =
        |blocks: &[Block], y0: f32, nums: PageNums, pw: f32, setup: &PageSetup| -> RegionResult {
            let mut c = Ctx {
                pages: Vec::new(),
                lines: Vec::new(),
                rects: Vec::new(),
                images: Vec::new(),
                y: y0,
                top: y0,
                // Header and footer boxes flow without page breaks; the caller anchors the result.
                bottom: f32::NEG_INFINITY,
                ascent: ascent.clone(),
                descent: descent.clone(),
                body_w: pw,
                base_lh: base_lh.clone(),
                spacing: Spacing::Auto,
                para_pt: default_pt,
                stats: Stats::default(),
                default_tab: doc.default_tab,
                compat_mode: doc.compat_mode,
                hdr_bottom: Vec::new(),
                sec_title_pg: false,
                even_odd: false,
                num_offset: 0,
                hf_sec: 0,
                page_is_sec_start: true,
                setup: *setup,
                sec: 0,
                prev_style: None,
                pending_after: 0.0,
                para_boxes: Vec::new(),
                track_para_boxes: true,
                links: Links::default(),
                anchors: Vec::new(),
                page_refs: page_refs.clone(),
                fn_cache: HashMap::new(),
                fn_page: Vec::new(),
                fn_carry: Vec::new(),
                fn_size: 0.0,
                fn_sep_base_x: 0.0,
                en_cont_lines: Vec::new(),
                en_cont_bottom: 0.0,
                en_cont_after: 0.0,
                en_flow: false,
                en_cont_pages_len: usize::MAX,
                keep_trailing_break_page: false,
                fn_area_body: false,
                fn_mode_decided: false,
                fn_trial: false,
                trial_stop_pages: 0,
                trial_page_notes: Vec::new(),
            };
            layout_blocks(&mut c, blocks, &fonts, default_pt, nums, &[], None);
            let end_y = c.y;
            let para_boxes = std::mem::take(&mut c.para_boxes);
            let (p, _) = c.finish();
            let mut lines = Vec::new();
            let mut images = Vec::new();
            for x in p {
                lines.extend(x.lines);
                images.extend(x.images);
            }
            // Header and footer links would index into the body table; drop them instead of mapping wrongly.
            for l in &mut lines {
                for g in &mut l.glyphs {
                    g.link = u16::MAX;
                }
            }
            (lines, images, end_y, para_boxes)
        };

    // Floating header/footer shapes: resolve anchor coordinates against the section page box,
    // paint rectangles/rules below page text, and flow text box paragraphs through `region`.
    let place_shapes = |shapes: &[HeaderShape],
                        setup: &PageSetup,
                        nums: PageNums,
                        is_footer: bool,
                        footer_top_page: f32,
                        para_boxes: &[(f32, f32)]|
     -> (Vec<Line>, Vec<PlacedImage>, Vec<PageGraphic>) {
        let mut lines = Vec::new();
        let mut images = Vec::new();
        let mut graphics = Vec::new();
        let page_w = setup.width;
        let page_h = setup.height;
        let marg_l = setup.margin_left;
        let marg_r = page_w - setup.margin_right;
        let marg_t = setup.margin_top;
        let marg_b = page_h - setup.margin_bottom;
        let h_region = |from: AnchorFrom| -> (f32, f32) {
            match from {
                AnchorFrom::Page => (0.0, page_w),
                _ => (marg_l, marg_r),
            }
        };
        let para_v_box = |idx: usize| para_boxes.get(idx).copied();
        let v_region = |from: AnchorFrom, para_idx: usize| -> (f32, f32) {
            match from {
                AnchorFrom::Page => (0.0, page_h),
                AnchorFrom::Margin => (marg_t, marg_b),
                AnchorFrom::Paragraph | AnchorFrom::Line | AnchorFrom::Character => {
                    if let Some((top, bottom)) = para_v_box(para_idx) {
                        (top, bottom)
                    } else if is_footer {
                        (
                            footer_top_page,
                            footer_top_page + (marg_b - marg_t).max(0.0),
                        )
                    } else {
                        (setup.header_dist, marg_b.max(setup.header_dist))
                    }
                }
                AnchorFrom::BottomMargin | AnchorFrom::OutsideMargin => (marg_b, page_h),
                _ => (marg_t, marg_b),
            }
        };
        let h_origin = |from: AnchorFrom| -> f32 {
            match from {
                AnchorFrom::Page => 0.0,
                AnchorFrom::RightMargin | AnchorFrom::OutsideMargin => marg_r,
                _ => marg_l,
            }
        };
        let v_origin = |from: AnchorFrom, para_idx: usize| -> f32 {
            match from {
                AnchorFrom::Page => 0.0,
                AnchorFrom::Margin => marg_t,
                AnchorFrom::Paragraph | AnchorFrom::Line | AnchorFrom::Character => {
                    if let Some((top, _)) = para_v_box(para_idx) {
                        top
                    } else if is_footer {
                        footer_top_page
                    } else {
                        setup.header_dist
                    }
                }
                AnchorFrom::BottomMargin | AnchorFrom::OutsideMargin => marg_b,
                _ => marg_t,
            }
        };
        for sh in shapes {
            if sh.kind == HeaderShapeKind::Other {
                continue;
            }
            let (hl, hr) = h_region(sh.from_h);
            let x = match sh.align_h {
                Some(AnchorAlign::Center) => {
                    let vis = sh.w + sh.effect[0] + sh.effect[2];
                    hl + (hr - hl - vis) * 0.5 + sh.effect[0]
                }
                Some(AnchorAlign::Right | AnchorAlign::Outside) => hr - sh.w - sh.effect[2],
                Some(
                    AnchorAlign::Left
                    | AnchorAlign::Inside
                    | AnchorAlign::Top
                    | AnchorAlign::Bottom,
                ) => hl + sh.effect[0],
                None => h_origin(sh.from_h) + sh.off_h,
            };
            let (vt, vb) = v_region(sh.from_v, sh.anchor_para);
            // Word treats vertical `align` on a paragraph-relative header/footer
            // anchor as top alignment; only margin/page regions use the full box.
            let y_top = if sh.from_v == AnchorFrom::Paragraph && sh.align_v.is_some() {
                v_origin(sh.from_v, sh.anchor_para) + sh.effect[1]
            } else {
                match sh.align_v {
                    Some(AnchorAlign::Center) => {
                        let vis = sh.h + sh.effect[1] + sh.effect[3];
                        vt + (vb - vt - vis) * 0.5 + sh.effect[1]
                    }
                    Some(AnchorAlign::Bottom | AnchorAlign::Outside) => vb - sh.h - sh.effect[3],
                    Some(
                        AnchorAlign::Top
                        | AnchorAlign::Inside
                        | AnchorAlign::Left
                        | AnchorAlign::Right,
                    ) => vt + sh.effect[1],
                    None => v_origin(sh.from_v, sh.anchor_para) + sh.off_v,
                }
            };
            match sh.kind {
                HeaderShapeKind::Picture => {
                    if let Some(id) = sh.image {
                        images.push(PlacedImage {
                            id,
                            x: x - marg_l,
                            y: page_h - y_top - sh.h,
                            w: sh.w,
                            h: sh.h,
                            rotation: sh.rotation,
                            crop: sh.crop,
                        });
                    }
                }
                HeaderShapeKind::Line => {
                    if let Some(c) = sh.stroke {
                        if sh.stroke_w > 0.0 {
                            let cx = x + sh.w * 0.5;
                            let cy = y_top + sh.h * 0.5;
                            let mut x1 = x + if sh.flip_h { sh.w } else { 0.0 };
                            let mut y1 = y_top + if sh.flip_v { sh.h } else { 0.0 };
                            let mut x2 = x + if sh.flip_h { 0.0 } else { sh.w };
                            let mut y2 = y_top + if sh.flip_v { 0.0 } else { sh.h };
                            if sh.rotation != 0.0 {
                                let rad = sh.rotation.to_radians();
                                let (s, co) = (rad.sin(), rad.cos());
                                for (px, py) in [(&mut x1, &mut y1), (&mut x2, &mut y2)] {
                                    let dx = *px - cx;
                                    let dy = *py - cy;
                                    *px = cx + dx * co - dy * s;
                                    *py = cy + dx * s + dy * co;
                                }
                            }
                            graphics.push(PageGraphic::Line {
                                x1,
                                y1: page_h - y1,
                                x2,
                                y2: page_h - y2,
                                color: c.rgb,
                                alpha: c.alpha,
                                width: sh.stroke_w,
                            });
                        }
                    }
                }
                HeaderShapeKind::Rect
                | HeaderShapeKind::Ellipse
                | HeaderShapeKind::RoundRect
                | HeaderShapeKind::TextBox => {
                    let stroke = sh
                        .stroke
                        .filter(|_| sh.stroke_w > 0.0)
                        .map(|c| (c.rgb, c.alpha, sh.stroke_w));
                    let fill = sh.fill.map(|c| (c.rgb, c.alpha));
                    if fill.is_some() || stroke.is_some() {
                        let geometry = match sh.kind {
                            HeaderShapeKind::Ellipse => ShapeGeometry::Ellipse,
                            HeaderShapeKind::RoundRect => ShapeGeometry::RoundRect,
                            _ => ShapeGeometry::Rect,
                        };
                        graphics.push(PageGraphic::Rect {
                            x,
                            y: page_h - y_top - sh.h,
                            w: sh.w,
                            h: sh.h,
                            geometry,
                            round_radius: sh.round_radius,
                            rotation: sh.rotation,
                            fill,
                            stroke,
                        });
                    }
                    if sh.kind == HeaderShapeKind::TextBox && !sh.text.is_empty() {
                        let (l_ins, t_ins, r_ins, b_ins) =
                            (sh.insets[0], sh.insets[1], sh.insets[2], sh.insets[3]);
                        let inner_w = (sh.w - l_ins - r_ins).max(1.0);
                        let inner_h = (sh.h - t_ins - b_ins).max(0.0);
                        let inner_top = page_h - y_top - t_ins;
                        let (mut ls, mut im, end_y, _) =
                            region(&sh.text, inner_top, nums, inner_w, setup);
                        let tail_after = match sh.text.last() {
                            Some(Block::Para(p)) => p.after.max(0.0),
                            _ => 0.0,
                        };
                        let block_h = (inner_top - end_y) + tail_after;
                        let extra = if sh.vert_anchor == 1 {
                            ((inner_h - block_h) * 0.5).max(0.0)
                        } else if sh.vert_anchor == 2 {
                            (inner_h - block_h).max(0.0)
                        } else {
                            0.0
                        };
                        let dx = x + l_ins - marg_l;
                        for l in ls.iter_mut() {
                            l.baseline -= extra;
                            for g in l.glyphs.iter_mut() {
                                g.x += dx;
                            }
                        }
                        for i in im.iter_mut() {
                            i.x += dx;
                            i.y -= extra;
                        }
                        lines.extend(ls);
                        images.extend(im);
                    }
                }
                HeaderShapeKind::Other => {}
            }
        }
        (lines, images, graphics)
    };

    // Header line-box bottoms from each page bottom, so low headers push body text below them.
    let mut hdr_bottom = Vec::with_capacity(doc.sections.len());
    for sec in &doc.sections {
        let setup = sec.page;
        let mut slots = [f32::INFINITY; 3];
        for (slot_i, part) in sec.header_slot.iter().enumerate() {
            if let Some(k) = part.and_then(|k| doc.headers.get(k)) {
                let (_, _, end_y, _) = region(
                    k.blocks.as_slice(),
                    setup.height - setup.header_dist,
                    PageNums {
                        active: true,
                        page: 1,
                        total: 1,
                        sec_pages: 1,
                        fmt: sec.pg_num_fmt,
                    },
                    setup.body_width(),
                    &setup,
                );
                // Word places body text below the header's trailing paragraph
                // space-after as well as below its last line box.
                let tail_after = match k.blocks.last() {
                    Some(Block::Para(p)) => p.after.max(0.0),
                    _ => 0.0,
                };
                slots[slot_i] = end_y - tail_after;
            }
        }
        hdr_bottom.push(slots);
    }

    let first = doc.sections.first().map(|s| s.page).unwrap_or_default();
    // Precompute the continuation separator lines and rule geometry once so page-break hooks
    // can stamp them without font wrapping inside `end_page`.
    let (en_cont_lines, en_cont_bottom, en_cont_after) = if doc.endnote_cont_sep.is_empty() {
        (Vec::new(), 0.0, 0.0)
    } else {
        // Compatibility mode 15 suppresses continuation-separator space-before at page top;
        // earlier modes (and absent compatibilityMode) keep it above the line box.
        let cs_before = if doc.compat_mode >= 15 {
            0.0
        } else {
            doc.endnote_cont_sep
                .iter()
                .find_map(|b| match b {
                    Block::Para(p) => Some(p.before.max(0.0)),
                    _ => None,
                })
                .unwrap_or(0.0)
        };
        let mut cs = doc.endnote_cont_sep.clone();
        if let Some(Block::Para(p)) = cs.iter_mut().find(|b| matches!(b, Block::Para(_))) {
            p.before = 0.0;
            // Like the leading separator, Word keeps the continuation separator off the docGrid.
            p.snap_to_grid = false;
        }
        let (ls, _, end_y, _) = region(&cs, 0.0, PageNums::DISABLED, first.body_width(), &first);
        let base_bottom = (-end_y).max(0.0);
        let first_dy = ls.first().map(|l| -l.baseline).unwrap_or(0.0);
        // `w:continuationSeparator` acts as a default-size mark on the line box.
        let mark_box: Option<(f32, f32)> = if doc.endnote_cont_has_mark {
            cs.iter()
                .find_map(|b| match b {
                    Block::Para(p0) => Some(p0),
                    _ => None,
                })
                .map(|p0| {
                    let mrun = p0
                        .runs
                        .iter()
                        .find(|r| r.text.is_empty() && r.image.is_none());
                    let mark_pt_sz = mrun
                        .and_then(|r| r.format.size_hp)
                        .or(p0.mark.size_hp)
                        .or(p0.para_rpr.size_hp)
                        .map(|v| v as f32 / 2.0)
                        .unwrap_or(default_pt);
                    let fname = mrun
                        .and_then(|r| r.format.font_ascii.as_deref())
                        .or(p0.mark.font_ascii.as_deref())
                        .or(p0.para_rpr.font_ascii.as_deref());
                    let slot = fname
                        .and_then(|n| names.get(n).copied())
                        .or_else(|| {
                            ls.first()
                                .and_then(|l| l.glyphs.iter().find(|g| !g.ch.is_whitespace()))
                                .map(|g| g.slot as usize)
                        })
                        .unwrap_or(0);
                    let flh = mark_pt_sz * base_lh.get(slot).copied().unwrap_or(1.0);
                    let asc = mark_pt_sz * ascent.get(slot).copied().unwrap_or(0.75);
                    let desc = mark_pt_sz * descent.get(slot).copied().unwrap_or(0.2);
                    let sp = para_spacing(p0);
                    let on_grid = first.grid.is_some() && !matches!(sp, Spacing::Ungridded(_));
                    let snap = |x: f32| match first.grid {
                        Some(g) if g > 0.0 => ((x / g - 1e-4).ceil() * g).max(g),
                        _ => x,
                    };
                    if let Spacing::Fixed(h) = sp {
                        (h, h * 0.8)
                    } else {
                        let lh = match sp {
                            Spacing::Auto => snap(flh),
                            Spacing::Multiple(m) => (snap(flh) * m).min(snap(flh * m)),
                            Spacing::AtLeast(h) => flh.max(h),
                            Spacing::Ungridded(LineRule::Multiple(m)) => flh * m,
                            _ => flh,
                        };
                        let extra = if on_grid {
                            (lh - asc - desc).max(0.0) * 0.5
                        } else {
                            (flh - asc - desc).max(0.0) * 0.5
                        };
                        (lh, asc + extra)
                    }
                })
        } else {
            None
        };
        // Pen end per wrapped line includes tab stops and trailing spaces that leave no glyph.
        let mut pen_ends: Vec<f32> = Vec::with_capacity(ls.len());
        for b in &cs {
            if let Block::Para(p) = b {
                if p.runs
                    .iter()
                    .all(|r| r.text.is_empty() && r.image.is_none())
                {
                    pen_ends.push(p.left_indent.max(0.0));
                    continue;
                }
                let left = p.left_indent;
                let avail = (first.body_width() - left - p.right_indent).max(1.0);
                let tab = TabCfg {
                    stops: &p.tabs,
                    step: doc.default_tab,
                    left,
                };
                let mut rls = wrap_runs(
                    &p.runs,
                    p.auto_space,
                    &fonts,
                    default_pt,
                    avail,
                    p.align == Align::Justify,
                    matches!(p.align, Align::Left | Align::Justify) && p.overflow_punct,
                    BODY_SQUEEZE,
                    p.first_indent,
                    PageNums::DISABLED,
                    &tab,
                    &mut Links::default(),
                    page_refs,
                );
                if p.align == Align::Justify {
                    finish_justified(&mut rls, avail);
                }
                let mut ends: Vec<f32> = rls.iter().map(|rl| rl.width).collect();
                if let (Some(last), Some(end)) = (rls.last(), ends.last_mut()) {
                    *end = cont_sep_pen_end(last);
                }
                pen_ends.extend(ends);
            }
        }
        let mut pen_iter = pen_ends.into_iter();
        let mut lines: Vec<(Vec<Glyph>, f32, f32, f32)> = ls
            .into_iter()
            .map(|l| {
                let end_x = pen_iter
                    .next()
                    .unwrap_or_else(|| l.glyphs.iter().map(|g| g.x + g.adv).fold(0.0f32, f32::max));
                (l.glyphs, l.size, -l.baseline, end_x)
            })
            .collect();
        let after = doc
            .endnote_cont_sep
            .iter()
            .rev()
            .find_map(|b| match b {
                Block::Para(p) => Some(p.after.max(0.0)),
                _ => None,
            })
            .unwrap_or(0.0);
        let mut bottom = base_bottom + cs_before;
        if let Some((lh_m, off_m)) = mark_box {
            if lh_m > base_bottom + 1e-3 {
                let lift_o = (off_m - first_dy).max(0.0);
                for item in &mut lines {
                    item.2 += cs_before + lift_o;
                }
                bottom += lh_m - base_bottom;
            } else {
                for item in &mut lines {
                    item.2 += cs_before;
                }
            }
        } else {
            for item in &mut lines {
                item.2 += cs_before;
            }
        }
        (lines, bottom, after)
    };
    let sep_fn_size = if doc.note_sep_size > 0.0 {
        doc.note_sep_size
    } else {
        10.0
    };
    let sep_slot = doc
        .note_sep_font
        .as_deref()
        .and_then(|n| names.get(n).copied())
        .unwrap_or(0);
    let fn_sep_base_x = sep_base_offset_x(
        sep_fn_size,
        sep_slot,
        doc.note_sep_after,
        doc.note_sep_rule,
        &base_lh,
        &ascent,
        &descent,
    );
    // Section 0 starting on `evenPage` without a restart takes printed page number 2 on physical
    // page 1; pgNumType/@w:start takes start (shifted for odd/even parity) on physical page 1.
    let first_num_offset: i32 = match doc.sections.first() {
        Some(s) => match s.pg_num_start {
            Some(st) => adjusted_pg_start(st, s.break_type) - 1,
            None if s.break_type == SectBreak::EvenPage => 1,
            None => 0,
        },
        None => 0,
    };
    let mut ctx = Ctx {
        pages: Vec::new(),
        lines: Vec::new(),
        rects: Vec::new(),
        y: first.height - first.margin_top,
        top: first.height - first.margin_top,
        bottom: first.margin_bottom,
        ascent: ascent.clone(),
        descent: descent.clone(),
        body_w: first.body_width(),
        base_lh: base_lh.clone(),
        spacing: Spacing::Auto,
        para_pt: default_pt,
        images: Vec::new(),
        stats: Stats {
            pages: 0,
            lines: 0,
            glyphs: 0,
            tables: 0,
            skipped_tables: 0,
            images: 0,
            skipped_images: doc.dropped_images
                + doc
                    .headers
                    .iter()
                    .chain(doc.footers.iter())
                    .map(|d| d.dropped_images)
                    .sum::<usize>(),
        },
        default_tab: doc.default_tab,
        compat_mode: doc.compat_mode,
        hdr_bottom,
        sec_title_pg: doc.sections.first().map(|s| s.title_pg).unwrap_or(false),
        even_odd: doc.even_odd,
        num_offset: first_num_offset,
        hf_sec: 0,
        page_is_sec_start: true,
        setup: first,
        sec: 0,
        prev_style: None,
        pending_after: 0.0,
        para_boxes: Vec::new(),
        track_para_boxes: false,
        links: Links::default(),
        anchors: Vec::new(),
        page_refs: page_refs.clone(),
        fn_cache: HashMap::new(),
        fn_page: Vec::new(),
        fn_carry: Vec::new(),
        fn_size: sep_fn_size,
        fn_sep_base_x,
        en_cont_lines,
        en_cont_bottom,
        en_cont_after,
        en_flow: false,
        en_cont_pages_len: usize::MAX,
        keep_trailing_break_page: false,
        fn_area_body: true,
        fn_mode_decided: false,
        fn_trial: false,
        trial_stop_pages: 0,
        trial_page_notes: Vec::new(),
    };
    ctx.recalc_top();
    ctx.y = ctx.top;
    if !doc.footnotes.is_empty() {
        wrap_footnotes(&mut ctx, &doc.footnotes, &fonts, default_pt);
    }

    let sect_notes: Vec<Vec<Block>> = if doc.endnote_pos_sect {
        (0..doc.sections.len())
            .map(|s| {
                let mut v = Vec::new();
                if let Some(ids) = doc.endnote_sec_ids.get(s) {
                    for id in ids {
                        if let Some(bs) = doc.endnotes.get(id) {
                            v.extend_from_slice(bs);
                        }
                    }
                }
                v
            })
            .collect()
    } else {
        Vec::new()
    };
    let sect_plan = if doc.endnote_pos_sect {
        Some(SectEndNotes {
            sep: &doc.endnote_sep,
            notes: &sect_notes,
        })
    } else {
        None
    };
    layout_blocks(
        &mut ctx,
        &doc.blocks,
        &fonts,
        default_pt,
        PageNums::DISABLED,
        &doc.sections,
        sect_plan.as_ref(),
    );
    // Endnotes continue body flow: separator paragraph and rule, then notes in reference order;
    // `docEnd` places all notes after the body, `sectEnd` places each section's notes at its break.
    if !doc.endnote_order.is_empty() {
        if doc.endnote_pos_sect {
            if let Some(last) = sect_notes.last() {
                layout_endnote_stream(
                    &mut ctx,
                    &doc.endnote_sep,
                    last,
                    &fonts,
                    default_pt,
                    PageNums::DISABLED,
                    &doc.sections,
                );
            }
        } else {
            let mut all = Vec::new();
            for id in &doc.endnote_order {
                if let Some(bs) = doc.endnotes.get(id) {
                    all.extend_from_slice(bs);
                }
            }
            layout_endnote_stream(
                &mut ctx,
                &doc.endnote_sep,
                &all,
                &fonts,
                default_pt,
                PageNums::DISABLED,
                &doc.sections,
            );
        }
    }

    let links = std::mem::take(&mut ctx.links);
    let anchors = std::mem::take(&mut ctx.anchors);
    ctx.keep_trailing_break_page = matches!(doc.blocks.last(), Some(Block::PageBreak));
    // A trailing non-continuous section break whose last section holds no body blocks still
    // emits that section's own page with its header and footer (as Word does).
    let trailing_empty_sect = matches!(
        doc.blocks.last(),
        Some(Block::SectionBreak(k))
            if doc.sections.get(*k).is_some_and(|s| s.break_type != SectBreak::Continuous)
    ) && !ctx.pages.is_empty()
        && ctx.lines.is_empty()
        && ctx.rects.is_empty()
        && ctx.images.is_empty();
    if trailing_empty_sect && doc.endnote_order.is_empty() {
        ctx.keep_trailing_break_page = true;
    }
    let (mut pages, mut stats) = ctx.finish();

    // Lay out the header and footer once per page with that page's numbers and format.
    let total = pages.len();
    let mut sec_page_counts = vec![0usize; doc.sections.len()];
    for p in &pages {
        if !p.no_hf {
            if let Some(c) = sec_page_counts.get_mut(p.sec) {
                *c += 1;
            }
        }
    }
    // Header lines keep the spacing produced inside the header box; the last footer line box
    // bottom sits at footer_dist above the page edge.
    // First uses first with `titlePg` on the section's starting page; even uses even on even printed numbers.
    let pick = |slots: [Option<usize>; 3],
                title_pg: bool,
                first_of_sec: bool,
                page_num: i32|
     -> Option<usize> {
        slots[hf_slot(title_pg, doc.even_odd, first_of_sec, page_num)]
    };
    for p in pages.iter_mut() {
        if p.no_hf {
            continue;
        }
        let setup = p.setup;
        let pw = setup.body_width();
        let sec = doc.sections.get(p.sec);
        let nums = PageNums {
            active: true,
            page: p.page_num,
            total,
            sec_pages: sec_page_counts.get(p.sec).copied().unwrap_or(total),
            fmt: sec.map(|s| s.pg_num_fmt).unwrap_or_default(),
        };
        if let Some(k) =
            sec.and_then(|s| pick(s.header_slot, s.title_pg, p.first_of_sec, p.page_num))
        {
            let (ls, im, _, para_boxes) = region(
                doc.headers[k].blocks.as_slice(),
                setup.height - setup.header_dist,
                nums,
                pw,
                &setup,
            );
            stats.images += im.len();
            p.lines.extend(ls);
            p.images.extend(im);
            for wm in &doc.headers[k].watermarks {
                if let Some(m) = place_watermark(wm, &fonts, &setup, page_refs) {
                    p.marks.push(m);
                }
            }
            let para_boxes_page: Vec<(f32, f32)> = para_boxes
                .iter()
                .map(|(top, bottom)| (setup.height - *top, setup.height - *bottom))
                .collect();
            let (sls, sims, sgs) = place_shapes(
                &doc.headers[k].shapes,
                &setup,
                nums,
                false,
                0.0,
                &para_boxes_page,
            );
            stats.images += sims.len();
            p.lines.extend(sls);
            p.images.extend(sims);
            p.graphics.extend(sgs);
        }
        if let Some(k) =
            sec.and_then(|s| pick(s.footer_slot, s.title_pg, p.first_of_sec, p.page_num))
        {
            let (mut ls, im, end_y, para_boxes) =
                region(doc.footers[k].blocks.as_slice(), 0.0, nums, pw, &setup);
            // Word anchors the footer paragraph box including its trailing space-after at the
            // footer distance, so that spacing sits below the last line box.
            let tail_after = match doc.footers[k].blocks.last() {
                Some(Block::Para(p)) => p.after.max(0.0),
                _ => 0.0,
            };
            let footer_shift = setup.footer_dist - end_y + tail_after;
            let footer_top_page = setup.height - footer_shift;
            if !ls.is_empty() {
                for l in ls.iter_mut() {
                    l.baseline += footer_shift;
                }
            }
            stats.images += im.len();
            p.lines.extend(ls);
            p.images.extend(im);
            for wm in &doc.footers[k].watermarks {
                if let Some(m) = place_watermark(wm, &fonts, &setup, page_refs) {
                    p.marks.push(m);
                }
            }
            let para_boxes_page: Vec<(f32, f32)> = para_boxes
                .iter()
                .map(|(top, bottom)| (footer_top_page - *top, footer_top_page - *bottom))
                .collect();
            let (sls, sims, sgs) = place_shapes(
                &doc.footers[k].shapes,
                &setup,
                nums,
                true,
                footer_top_page,
                &para_boxes_page,
            );
            stats.images += sims.len();
            p.lines.extend(sls);
            p.images.extend(sims);
            p.graphics.extend(sgs);
        }
    }

    (
        Layout {
            pages,
            page: first,
            links,
            anchors,
        },
        stats,
    )
}
