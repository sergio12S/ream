use std::collections::HashMap;

use crate::font::{FontSet, Metrics};
use crate::model::{
    Align, Block, Doc, Format, Leader, LineRule, PageSetup, Section, TabAlign, TabStop, Table,
    VAlign,
};

/// Word 单倍行距相对字体度量的放大系数。
///
/// 实测 Word 导出 PDF：等线 10/11/12/18pt 单倍行距依次为 13.56/14.88/16.20/24.36pt，
/// 微软雅黑 11pt 为 18.84pt，二者都等于字体 (ascent - descent + lineGap) 的 1.298 倍；
/// 1.5 倍行距是该值 × 1.5，`w:lineRule="exact"` 则直接用 `w:line` 的磅值。
pub const WORD_LINE_HEADROOM: f32 = 1.298;

pub const DEC_BOLD: u8 = 1;
pub const DEC_ITALIC: u8 = 2;
pub const DEC_UNDERLINE: u8 = 4;
pub const DEC_STRIKE: u8 = 8;

#[derive(Clone)]
pub struct Glyph {
    pub gid: u16,
    pub ch: char,
    /// 所属字体槽，决定 PDF 中使用的字体资源。
    pub slot: u8,
    /// 相对版心左边界。
    pub x: f32,
    pub adv: f32,
    pub size: f32,
    pub dec: u8,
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
    /// 基线纵坐标，原点在页面左下角。
    pub baseline: f32,
    pub size: f32,
    pub glyphs: Vec<Glyph>,
}

/// 表格边框，坐标原点在页面左下角。
#[derive(Clone)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub lw: f32,
    /// 填充色 0xRRGGBB；`lw` 为 0 时只填充不描边。
    pub fill: Option<u32>,
}

/// 已落位的图片，坐标原点在页面左下角。
#[derive(Clone)]
pub struct PlacedImage {
    pub id: usize,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

pub struct Page {
    pub lines: Vec<Line>,
    pub rects: Vec<Rect>,
    pub images: Vec<PlacedImage>,
    /// 本页所属节的页面参数。
    pub setup: PageSetup,
    /// 本页所属节的序号，用来选该节的页眉页脚槽位。
    pub sec: usize,
}

pub struct Layout {
    pub pages: Vec<Page>,
    pub page: PageSetup,
}

#[derive(Default)]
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
    /// 行内图片：`x` 相对行首，底边贴基线。
    images: Vec<(f32, f32, f32, usize)>,
    /// 行内图片的最大高度，参与基线定位。
    img_h: f32,
    size: f32,
    /// 该行占用的高度，取行内各字符按自身字体度量的最大值。
    lh: f32,
    align: Align,
    width: f32,
}

/// 中日韩字符判定，决定一个字符取东方字体还是西文字体。
fn is_cjk(ch: char) -> bool {
    matches!(ch,
        '\u{2E80}'..='\u{9FFF}'
        | '\u{F900}'..='\u{FAFF}'
        | '\u{FE30}'..='\u{FE4F}'
        | '\u{FF00}'..='\u{FFEF}'
    )
}

/// 当前文档使用的字体集合，随 `FontSet` 与字体名映射构造。
struct Fonts<'a> {
    faces: Vec<Option<ttf_parser::Face<'a>>>,
    metrics: Vec<Metrics>,
    base_lh: Vec<f32>,
    names: &'a HashMap<String, usize>,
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
        // 1.298 的 headroom 只对含汉字的字体成立：Word 对 CJK 字体把行高抬到约 1.3 em，
        // 西文字体直接用 hhea 的 ascent - descent + lineGap（Times 即 1.15 em）。
        let base_lh = faces
            .iter()
            .zip(metrics.iter())
            .map(|(f, m)| {
                let cjk = f
                    .as_ref()
                    .map(|x| x.glyph_index('中').is_some())
                    .unwrap_or(true);
                m.em_height() * if cjk { WORD_LINE_HEADROOM } else { 1.0 }
            })
            .collect();
        Fonts {
            faces,
            metrics,
            base_lh,
            names,
        }
    }

    fn has_glyph(&self, slot: usize, ch: char) -> bool {
        match self.faces.get(slot).and_then(|f| f.as_ref()) {
            Some(f) => f.glyph_index(ch).is_some(),
            None => false,
        }
    }

    /// 按字符选字体：中文用东亚字体，西文用西文字体，缺字形时逐级回退。
    fn pick(&self, f: &Format, ch: char) -> usize {
        let (primary, secondary) = if is_cjk(ch) {
            (f.font_ea.as_deref(), f.font_ascii.as_deref())
        } else {
            (f.font_ascii.as_deref(), f.font_ea.as_deref())
        };
        let slot_of = |n: Option<&str>| n.and_then(|x| self.names.get(x).copied()).unwrap_or(0);
        let s = slot_of(primary);
        if self.has_glyph(s, ch) {
            return s;
        }
        let s = slot_of(secondary);
        if self.has_glyph(s, ch) {
            return s;
        }
        if self.has_glyph(0, ch) {
            return 0;
        }
        (0..self.faces.len())
            .find(|&i| self.has_glyph(i, ch))
            .unwrap_or(0)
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
}

/// 制表位上下文。`stops` 为空时只使用默认间距。
struct TabCfg<'a> {
    stops: &'a [TabStop],
    step: f32,
    /// 段落左缩进：`pos` 相对文本区左边界，行内坐标从缩进后起算。
    left: f32,
}

impl TabCfg<'_> {
    /// 下一个制表位；`cur` 相对文本区左边界。
    fn next(&self, cur: f32) -> TabStop {
        let found = self.stops.iter().find(|s| s.pos > cur + 0.05).copied();
        found.unwrap_or(TabStop {
            pos: ((cur / self.step).floor() + 1.0) * self.step,
            align: TabAlign::Left,
            leader: Leader::None,
        })
    }
}

/// 从指定字符位置起量到下一个制表符或换行前的宽度。
fn width_ahead(
    runs: &[crate::model::Run],
    from: (usize, usize),
    fonts: &Fonts<'_>,
    default_pt: f32,
) -> f32 {
    let mut w = 0.0f32;
    for (ri, run) in runs.iter().enumerate().skip(from.0) {
        if let Some(img) = &run.image {
            w += img.w;
            continue;
        }
        let skip = if ri == from.0 { from.1 } else { 0 };
        let size = run
            .format
            .size_hp
            .map(|v| v as f32 / 2.0)
            .unwrap_or(default_pt);
        for ch in run.text.chars().skip(skip) {
            if ch == '\t' || ch == '\n' {
                return w;
            }
            let slot = fonts.pick(&run.format, ch);
            if let Some(gid) = fonts
                .faces
                .get(slot)
                .and_then(|f| f.as_ref())
                .and_then(|f| f.glyph_index(ch))
            {
                w += fonts.advance(slot, gid.0, size);
            }
        }
    }
    w
}

/// 小数点对齐时，制表位到小数点的距离；没有小数点则退化为右对齐宽度。
fn decimal_ahead(
    runs: &[crate::model::Run],
    from: (usize, usize),
    fonts: &Fonts<'_>,
    default_pt: f32,
) -> f32 {
    let mut w = 0.0f32;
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
        for ch in run.text.chars().skip(skip) {
            if ch == '\t' || ch == '\n' {
                return w;
            }
            let slot = fonts.pick(&run.format, ch);
            let adv = fonts
                .faces
                .get(slot)
                .and_then(|f| f.as_ref())
                .and_then(|f| f.glyph_index(ch))
                .map(|g| fonts.advance(slot, g.0, size))
                .unwrap_or(0.0);
            if ch == '.' || ch == '\u{ff0e}' {
                return w;
            }
            if !ch.is_ascii_digit() {
                return w;
            }
            w += adv;
        }
    }
    w
}

/// 按字号与可用宽度断行，字形坐标相对行首。
fn wrap_runs(
    runs: &[crate::model::Run],
    fonts: &Fonts<'_>,
    default_pt: f32,
    max_w: f32,
    first_w: f32,
    nums: (usize, usize),
    tab: &TabCfg<'_>,
) -> Vec<RawLine> {
    let mut cur_max = first_w;
    let mut out = Vec::new();
    let mut glyphs: Vec<Glyph> = Vec::new();
    let mut images: Vec<(f32, f32, f32, usize)> = Vec::new();
    let mut img_h = 0.0f32;
    let mut x = 0.0f32;
    let mut size_max = default_pt;
    let mut lh_max = 0.0f32;
    let mut pending_newline = false;
    // 当前行最近的可断点：字形下标与该处宽度。西文只在空格或连字符处断行。
    let mut brk: Option<(usize, f32)> = None;

    // 行高取行内最大字号，字体由行首字形决定；两者缺一都会让单元格
    // 在默认字号的行高上虚高，表行累积后整页容量偏移。
    let flush = |glyphs: &mut Vec<Glyph>,
                 images: &mut Vec<(f32, f32, f32, usize)>,
                 img_h: &mut f32,
                 out: &mut Vec<RawLine>,
                 x: f32,
                 size: f32,
                 lh: f32| {
        let base = glyphs
            .first()
            .map(|g| fonts.base_lh.get(g.slot as usize).copied().unwrap_or(1.0))
            .unwrap_or(1.0);
        out.push(RawLine {
            width: x,
            glyphs: std::mem::take(glyphs),
            images: std::mem::take(images),
            img_h: std::mem::take(img_h),
            size,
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
        let size = run
            .format
            .size_hp
            .map(|v| v as f32 / 2.0)
            .unwrap_or(default_pt);
        let dec = dec_of(&run.format);
        // \u{2} 是域占位，按当前页替换；正文排版时 (0, 0) 表示不解析页码。
        let text: std::borrow::Cow<'_, str> =
            if run.text.contains('\u{2}') || run.text.contains('\u{3}') {
                let page = if nums.0 > 0 {
                    nums.0.to_string()
                } else {
                    String::new()
                };
                let total = if nums.1 > 0 {
                    nums.1.to_string()
                } else {
                    String::new()
                };
                std::borrow::Cow::Owned(run.text.replace('\u{2}', &page).replace('\u{3}', &total))
            } else {
                std::borrow::Cow::Borrowed(run.text.as_str())
            };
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
                        TabAlign::Center => width_ahead(runs, ahead, fonts, default_pt) / 2.0,
                        TabAlign::Right => width_ahead(runs, ahead, fonts, default_pt),
                        TabAlign::Decimal => decimal_ahead(runs, ahead, fonts, default_pt),
                    };
                // 内容宽度已越过该制表位时，退到下一个默认制表位并左对齐。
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
                        let lslot = fonts.pick(&run.format, lc);
                        if let Some(lg) = fonts
                            .faces
                            .get(lslot)
                            .and_then(|f| f.as_ref())
                            .and_then(|f| f.glyph_index(lc))
                        {
                            let adv = fonts.advance(lslot, lg.0, size);
                            // 前导符与正文之间留半个字宽，余下空隙由全部前导符均分，末符贴住目标位置。
                            let start = x + adv * 0.5;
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
                                        dec,
                                    });
                                }
                            }
                        }
                    }
                    x = target;
                }
                continue;
            }
            let slot = fonts.pick(&run.format, ch);
            let face = match fonts.faces.get(slot).and_then(|f| f.as_ref()) {
                Some(f) => f,
                None => continue,
            };
            let gid = match face.glyph_index(ch) {
                Some(g) => g.0,
                None => continue,
            };
            let adv = fonts.advance(slot, gid, size);
            let lh = size * fonts.base_lh[slot];

            let over = x + adv > cur_max && !glyphs.is_empty();
            if over {
                // 回退到行内最近的可断点，把尾部的整词搬到下一行；行内没有可断点时
                // （单个超长词、连续标点）才退回按字断行。
                if let Some((at, w)) = brk.filter(|&(at, _)| at > 0 && at < glyphs.len()) {
                    let mut rest = glyphs.split_off(at);
                    flush(
                        &mut glyphs,
                        &mut images,
                        &mut img_h,
                        &mut out,
                        w,
                        size_max,
                        lh_max,
                    );
                    x = 0.0;
                    cur_max = max_w;
                    brk = None;
                    if rest.first().is_some_and(|g| g.ch == ' ') {
                        rest.remove(0);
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
                x,
                adv,
                size,
                dec,
            });
            // 空格前断开并丢弃该空格；汉字与连接号后断开。
            if ch == ' ' {
                brk = Some((glyphs.len() - 1, x));
            } else if is_cjk(ch) || ch == '-' || ch == '/' {
                brk = Some((glyphs.len(), x + adv));
            }
            x += adv;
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

struct Ctx {
    pages: Vec<Page>,
    lines: Vec<Line>,
    rects: Vec<Rect>,
    y: f32,
    top: f32,
    bottom: f32,
    /// 各字体槽的 ascender 比例，用于基线定位。
    ascent: Vec<f32>,
    body_w: f32,
    /// 各字体槽的单倍行高（已乘 1.298）。
    base_lh: Vec<f32>,
    /// 当前段落的绝对行高，由 `w:spacing` 与文档网格决定，`None` 表示用字体度量。
    cur_lh: Option<f32>,
    images: Vec<PlacedImage>,
    stats: Stats,
    /// 默认制表位间距，来自 `settings.xml`。
    default_tab: f32,
    /// 当前节的页面参数。
    setup: PageSetup,
    /// 当前节序号。
    sec: usize,
    /// 上一个正文段落的样式 ID，用于 `w:contextualSpacing` 的相邻判定。
    prev_style: Option<String>,
}

impl Ctx {
    fn line_h(&self, size: f32, slot: usize) -> f32 {
        match self.cur_lh {
            Some(h) => h,
            None => size * self.base_lh.get(slot).copied().unwrap_or(1.0),
        }
    }

    /// 切节：页面参数整体替换。`fresh` 表示从新页开始，纵坐标要回到新页版心顶。
    fn enter_section(&mut self, s: &Section, idx: usize, fresh: bool) {
        let page = &s.page;
        self.setup = *page;
        self.body_w = page.body_width();
        self.top = page.height - page.margin_top;
        self.bottom = page.margin_bottom;
        self.sec = idx;
        if fresh {
            self.y = self.top;
        }
    }

    fn end_page(&mut self) {
        self.pages.push(Page {
            lines: std::mem::take(&mut self.lines),
            rects: std::mem::take(&mut self.rects),
            images: std::mem::take(&mut self.images),
            setup: self.setup,
            sec: self.sec,
        });
        self.stats.pages += 1;
        self.y = self.top;
    }

    fn align_shift(&self, width: f32, avail: f32, align: Align) -> f32 {
        match align {
            Align::Center => (avail - width) / 2.0,
            Align::Right => avail - width,
            _ => 0.0,
        }
    }

    /// 行内图片的 `y` 取基线，与文字底边对齐。
    #[allow(clippy::too_many_arguments)]
    fn push_line(
        &mut self,
        mut glyphs: Vec<Glyph>,
        images: Vec<(f32, f32, f32, usize)>,
        img_h: f32,
        size: f32,
        lh: f32,
        align: Align,
        avail: f32,
        left: f32,
    ) {
        let slot = glyphs.first().map(|g| g.slot as usize).unwrap_or(0);
        let ascent = *self.ascent.get(slot).unwrap_or(&0.75);
        // 图片行按图片高度撑开：网格吸附与固定行距都不能把它压回一行文字的高度。
        let lh = match self.cur_lh.unwrap_or(lh) {
            base if img_h > 0.0 => base.max((size * ascent).max(img_h) + size * 0.2),
            base => base,
        };
        if !self.lines.is_empty() && self.y - lh < self.bottom {
            self.end_page();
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
        // 行高大于字体单倍行高时，多出的空间在行盒上下均分，基线随之下移一半。
        let font_lh = size * self.base_lh.get(slot).copied().unwrap_or(1.0);
        // 图片行顶对齐行盒顶，不再均分间隙。
        let extra = if img_h > 0.0 {
            0.0
        } else {
            (lh - font_lh).max(0.0) * 0.5
        };
        let baseline = self.y - (size * ascent).max(img_h) - extra;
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
            });
            self.stats.images += 1;
        }
        self.stats.lines += 1;
        self.y -= lh;
    }

    fn finish(mut self) -> (Vec<Page>, Stats) {
        if !self.lines.is_empty() || !self.rects.is_empty() || !self.images.is_empty() {
            self.pages.push(Page {
                lines: std::mem::take(&mut self.lines),
                rects: std::mem::take(&mut self.rects),
                images: std::mem::take(&mut self.images),
                setup: self.setup,
                sec: self.sec,
            });
            self.stats.pages += 1;
        }
        if self.pages.is_empty() {
            self.pages.push(Page {
                lines: Vec::new(),
                rects: Vec::new(),
                images: Vec::new(),
                setup: self.setup,
                sec: self.sec,
            });
            self.stats.pages = 1;
        }
        (self.pages, self.stats)
    }
}

#[derive(Clone)]
struct CellBox {
    x: f32,
    w: f32,
    lines: Vec<(RawLine, f32)>,
    height: f32,
    valign: VAlign,
    shade: Option<u32>,
    pad_lr: f32,
    pad_tb: f32,
}

fn resolve_cols(tbl: &Table, body_w: f32) -> Vec<f32> {
    let cols = if tbl.cols.is_empty() {
        let mut n = 1usize;
        for r in &tbl.row_items {
            n = n.max(r.cells.iter().map(|c| c.span.max(1)).sum());
        }
        let total = tbl.width.or(tbl.pct.map(|p| p * body_w)).unwrap_or(body_w);
        vec![total / n as f32; n]
    } else {
        tbl.cols.clone()
    };

    // 表格网格等宽而单元格各自写了宽度时，以单元格宽度为准。
    let uniform = cols
        .first()
        .map(|w| cols.iter().all(|x| (x - w).abs() < 0.01))
        .unwrap_or(false);
    if uniform {
        for r in &tbl.row_items {
            if r.cells.is_empty() || !r.cells.iter().all(|c| c.span == 1 && c.width.is_some()) {
                continue;
            }
            let widths: Vec<f32> = r.cells.iter().map(|c| c.width.unwrap()).collect();
            if widths.iter().any(|w| (w - widths[0]).abs() > 0.01) {
                return widths;
            }
        }
    }
    cols
}

fn new_page(ctx: &mut Ctx, tbl: &Table, head: &[(Vec<CellBox>, f32)], cols_total: f32) {
    ctx.end_page();
    for (boxes, h) in head {
        let takes: Vec<usize> = boxes.iter().map(|b| b.lines.len()).collect();
        let mut cur = vec![0usize; boxes.len()];
        place_segment(ctx, tbl, boxes, &takes, &mut cur, *h, cols_total, true);
        ctx.y -= *h;
    }
}

fn layout_table(ctx: &mut Ctx, tbl: &Table, fonts: &Fonts<'_>, default_pt: f32) {
    if tbl.row_items.is_empty() {
        ctx.stats.skipped_tables += 1;
        return;
    }
    ctx.stats.tables += 1;

    let cols = resolve_cols(tbl, ctx.body_w);
    let pad_lr = tbl.cell_pad_lr;
    let pad_tb = tbl.cell_pad_tb;
    let cols_total: f32 = cols.iter().sum();
    // 连续开头的 tblHeader 行，跨页时在新页顶部重排。
    let mut head_rows: Vec<(Vec<CellBox>, f32)> = Vec::new();
    let mut in_head = true;

    for row in &tbl.row_items {
        let mut boxes: Vec<CellBox> = Vec::new();
        let mut col = 0usize;
        let mut x = 0.0f32;

        for cell in &row.cells {
            let span = cell.span.max(1);
            let mut w = 0.0f32;
            for i in 0..span {
                w += cols.get(col + i).copied().unwrap_or(0.0);
            }
            if w <= 0.0 {
                w = cell.width.unwrap_or(ctx.body_w);
            }
            col += span;

            let c_lr = cell.pad_lr.unwrap_or(pad_lr);
            let c_tb = cell.pad_tb.unwrap_or(pad_tb);
            let inner_w = (w - c_lr * 2.0).max(1.0);
            let mut lines: Vec<(RawLine, f32)> = Vec::new();
            for p in &cell.paras {
                let tab = TabCfg {
                    stops: &p.tabs,
                    step: ctx.default_tab,
                    left: p.left_indent,
                };
                let mut raw = wrap_runs(&p.runs, fonts, default_pt, inner_w, inner_w, (0, 0), &tab);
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
                        lh: default_pt * fonts.base_lh[0],
                        align: p.align,
                        width: 0.0,
                    });
                }
                for mut l in raw {
                    l.align = p.align;
                    lines.push((l, 0.0));
                }
            }
            if lines.is_empty() {
                lines.push((
                    RawLine {
                        glyphs: Vec::new(),
                        images: Vec::new(),
                        img_h: 0.0,
                        size: default_pt,
                        lh: default_pt * fonts.base_lh[0],
                        align: Align::Left,
                        width: 0.0,
                    },
                    0.0,
                ));
            }
            let content_h: f32 = lines.iter().map(|(l, _)| l.lh).sum();

            boxes.push(CellBox {
                x,
                w,
                lines,
                height: content_h,
                valign: cell.valign,
                shade: cell.shade,
                pad_lr: c_lr,
                pad_tb: c_tb,
            });
            x += w;
        }

        // 行高按各单元格自带的上边距计算，表格级边距只是缺省值。
        let content_h = boxes
            .iter()
            .fold(0.0f32, |a, b| a.max(b.height + b.pad_tb * 2.0));
        let mut row_h = content_h;
        if let Some(h) = row.height {
            row_h = if row.at_least {
                row_h.max(h)
            } else {
                h.max(content_h)
            };
        }
        if row_h <= 0.0 {
            row_h = ctx.line_h(default_pt, 0);
        }

        if in_head && row.header {
            head_rows.push((boxes.clone(), row_h));
        } else {
            in_head = false;
        }

        let page_h = ctx.top - ctx.bottom;
        let avail = ctx.y - ctx.bottom;
        let mut cursors = vec![0usize; boxes.len()];

        if row_h <= avail && row_h <= page_h {
            let takes: Vec<usize> = boxes.iter().map(|b| b.lines.len()).collect();
            place_segment(
                ctx,
                tbl,
                &boxes,
                &takes,
                &mut cursors,
                row_h,
                cols_total,
                true,
            );
            ctx.y -= row_h;
        } else if row.height.is_some() && !row.at_least {
            // 固定行高不可拆分，整行搬到下一页。
            if !ctx.lines.is_empty() || !ctx.rects.is_empty() {
                new_page(ctx, tbl, &head_rows, cols_total);
            }
            let takes: Vec<usize> = boxes.iter().map(|b| b.lines.len()).collect();
            place_segment(
                ctx,
                tbl,
                &boxes,
                &takes,
                &mut cursors,
                row_h,
                cols_total,
                true,
            );
            ctx.y -= row_h;
        } else {
            // 行允许跨页：按剩余空间切片，各切片共用同一行的边框与底纹。
            loop {
                let remaining: usize = boxes
                    .iter()
                    .enumerate()
                    .map(|(i, b)| b.lines.len() - cursors[i])
                    .sum();
                if remaining == 0 {
                    break;
                }
                let avail = ctx.y - ctx.bottom;
                let pad = pad_tb * 2.0;
                // 剩余空间放不下最短的一行时不切片，换页后重新铺。
                let need = boxes
                    .iter()
                    .enumerate()
                    .filter(|(i, b)| cursors[*i] < b.lines.len())
                    .map(|(i, b)| b.lines[cursors[i]].0.lh)
                    .fold(f32::INFINITY, f32::min);
                if avail - pad < need && (!ctx.lines.is_empty() || !ctx.rects.is_empty()) {
                    new_page(ctx, tbl, &head_rows, cols_total);
                    continue;
                }
                let mut takes = vec![0usize; boxes.len()];
                let mut seg_inner = 0.0f32;
                for (i, b) in boxes.iter().enumerate() {
                    let mut h = 0.0f32;
                    let mut n = 0usize;
                    while cursors[i] + n < b.lines.len() {
                        let lh = b.lines[cursors[i] + n].0.lh;
                        if h + lh > (avail - pad).max(lh) && n > 0 {
                            break;
                        }
                        h += lh;
                        n += 1;
                        if h >= avail - pad {
                            break;
                        }
                    }
                    takes[i] = n;
                    seg_inner = seg_inner.max(h);
                }
                if takes.iter().all(|t| *t == 0) {
                    let first = boxes
                        .iter()
                        .enumerate()
                        .find(|(i, b)| cursors[*i] < b.lines.len())
                        .map(|(i, _)| i);
                    match first {
                        Some(i) => {
                            takes[i] = 1;
                            seg_inner = boxes[i].lines[cursors[i]].0.lh;
                        }
                        None => break,
                    }
                }
                let seg_h = seg_inner + pad;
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
            }
        }
    }
}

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
    for (i, b) in boxes.iter().enumerate() {
        let take = takes[i];
        let taken_h: f32 = b.lines[cursors[i]..cursors[i] + take]
            .iter()
            .map(|(l, _)| l.lh)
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
        let mut y = top - b.pad_tb - shift_y;
        for (line, _) in &b.lines[cursors[i]..cursors[i] + take] {
            let mut glyphs: Vec<Glyph> = Vec::new();
            if !line.glyphs.is_empty() {
                let shift = ctx.align_shift(line.width, b.w - b.pad_lr * 2.0, line.align);
                for g in &line.glyphs {
                    glyphs.push(Glyph {
                        gid: g.gid,
                        ch: g.ch,
                        slot: g.slot,
                        x: b.x + b.pad_lr + shift + g.x,
                        adv: g.adv,
                        size: g.size,
                        dec: g.dec,
                    });
                }
            }
            let lh = line.lh;
            let ascent = glyphs
                .first()
                .map(|g| ctx.ascent.get(g.slot as usize).copied().unwrap_or(0.75))
                .unwrap_or(0.75);
            ctx.lines.push(Line {
                baseline: y - line.size * ascent,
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
                x: b.x,
                y: top - seg_h,
                w: b.w,
                h: seg_h,
                lw: 0.0,
                fill: Some(c),
            });
        }
        if lw > 0.0 {
            ctx.rects.push(Rect {
                x: b.x,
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

fn layout_blocks(
    ctx: &mut Ctx,
    blocks: &[Block],
    fonts: &Fonts<'_>,
    default_pt: f32,
    nums: (usize, usize),
    secs: &[Section],
) {
    for block in blocks {
        match block {
            Block::Para(p) => {
                let body_w = ctx.body_w;
                let size = p
                    .runs
                    .iter()
                    .filter_map(|r| r.format.size_hp)
                    .map(|v| v as f32 / 2.0)
                    .fold(default_pt, f32::max);
                // 段落行距由段内首个字符的字体决定，Word 对整段使用同一行高。
                let lead = p
                    .runs
                    .iter()
                    .find_map(|r| r.text.chars().next().map(|c| fonts.pick(&r.format, c)))
                    .unwrap_or(0);
                let font_lh = size * ctx.base_lh[lead];
                // 行高只由字体度量与 `w:spacing` 决定，`docGrid` 的 linePitch 不参与。
                ctx.cur_lh = match p.line_rule {
                    LineRule::Auto => Some(font_lh),
                    LineRule::Multiple(m) => Some(font_lh * m),
                    LineRule::Exact(pt) => Some(pt),
                    LineRule::AtLeast(pt) => Some(font_lh.max(pt)),
                };
                // `w:contextualSpacing` 只抑制同一样式相邻段落的段前距，段后距照常。
                let same_style = p.contextual
                    && !p.in_table
                    && p.style_id.is_some()
                    && ctx.prev_style.as_deref() == p.style_id.as_deref();
                if p.before > 0.0 && !ctx.lines.is_empty() && !same_style {
                    ctx.y -= p.before;
                }
                let left = p.left_indent;
                let avail = body_w - left;
                if p.runs
                    .iter()
                    .all(|r| r.text.is_empty() && r.image.is_none())
                {
                    let lh = ctx.cur_lh.unwrap_or(font_lh);
                    ctx.push_line(
                        Vec::new(),
                        Vec::new(),
                        0.0,
                        size,
                        lh,
                        Align::Left,
                        body_w,
                        left,
                    );
                } else {
                    let tab = TabCfg {
                        stops: &p.tabs,
                        step: ctx.default_tab,
                        left,
                    };
                    let mut lines = wrap_runs(
                        &p.runs,
                        fonts,
                        default_pt,
                        avail,
                        avail - p.first_indent,
                        nums,
                        &tab,
                    );
                    for mut l in lines.drain(..) {
                        ctx.stats.glyphs += l.glyphs.len();
                        ctx.push_line(
                            l.glyphs,
                            std::mem::take(&mut l.images),
                            l.img_h,
                            l.size,
                            l.lh,
                            p.align,
                            body_w,
                            left,
                        );
                    }
                }
                if p.after > 0.0 {
                    ctx.y -= p.after;
                }
                ctx.prev_style = if p.in_table { None } else { p.style_id.clone() };
                ctx.cur_lh = None;
            }
            Block::Table(t) => layout_table(ctx, t, fonts, default_pt),
            Block::Image(img) => {
                let body_w = ctx.body_w;
                let w = img.w.min(body_w);
                let h = if img.w > 0.0 {
                    img.h * (w / img.w)
                } else {
                    img.h
                };
                if h > 0.0 && h <= ctx.top - ctx.bottom {
                    ctx.cur_lh = None;
                    if !ctx.lines.is_empty() && ctx.y - h < ctx.bottom {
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
                    });
                    ctx.stats.images += 1;
                    ctx.y -= h;
                } else {
                    ctx.stats.skipped_images += 1;
                }
            }
            Block::PageBreak => {
                if !ctx.lines.is_empty() || !ctx.rects.is_empty() {
                    ctx.end_page();
                }
            }
            // 分节符：非 continuous 时换页，之后按新节参数排版。
            Block::SectionBreak(k) => {
                let Some(sec) = secs.get(*k) else { continue };
                let has_content = !ctx.lines.is_empty() || !ctx.rects.is_empty();
                if !sec.continuous && has_content {
                    ctx.end_page();
                }
                let fresh = !sec.continuous || !has_content;
                ctx.enter_section(sec, *k, fresh);
            }
        }
    }
}

pub fn layout(
    doc: &Doc,
    set: &FontSet,
    names: &HashMap<String, usize>,
    default_pt: f32,
) -> (Layout, Stats) {
    let fonts = Fonts::new(set, names);
    let ascent: Vec<f32> = fonts.metrics.iter().map(|m| m.ascent).collect();
    let base_lh = fonts.base_lh.clone();

    let first = doc.sections.first().map(|s| s.page).unwrap_or_default();
    let mut ctx = Ctx {
        pages: Vec::new(),
        lines: Vec::new(),
        rects: Vec::new(),
        y: first.height - first.margin_top,
        top: first.height - first.margin_top,
        bottom: first.margin_bottom,
        ascent: ascent.clone(),
        body_w: first.body_width(),
        base_lh: base_lh.clone(),
        cur_lh: None,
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
        setup: first,
        sec: 0,
        prev_style: None,
    };

    layout_blocks(
        &mut ctx,
        &doc.blocks,
        &fonts,
        default_pt,
        (0, 0),
        &doc.sections,
    );

    let (mut pages, mut stats) = ctx.finish();

    // 页眉页脚按所属节的正文宽度排一次，再复制到该节的每一页。
    let total = pages.len();
    let region = |blocks: &[Block],
                  y0: f32,
                  nums: (usize, usize),
                  pw: f32,
                  setup: &PageSetup|
     -> (Vec<Line>, Vec<PlacedImage>) {
        let mut c = Ctx {
            pages: Vec::new(),
            lines: Vec::new(),
            rects: Vec::new(),
            images: Vec::new(),
            y: y0,
            top: y0,
            bottom: 0.0,
            ascent: ascent.clone(),
            body_w: pw,
            base_lh: base_lh.clone(),
            cur_lh: None,
            stats: Stats::default(),
            default_tab: doc.default_tab,
            setup: *setup,
            sec: 0,
            prev_style: None,
        };
        layout_blocks(&mut c, blocks, &fonts, default_pt, nums, &[]);
        let (p, _) = c.finish();
        let mut lines = Vec::new();
        let mut images = Vec::new();
        for x in p {
            lines.extend(x.lines);
            images.extend(x.images);
        }
        (lines, images)
    };

    // 页眉行盒顶、页脚行盒底分别贴住页眉页脚距离，基线再按行盒内的均分间隙下移。
    let asc = ascent.first().copied().unwrap_or(0.75);
    let gap = (base_lh.first().copied().unwrap_or(1.0) - 1.0) / 2.0;
    // 首页用 first 需该节 `titlePg`，偶数页用 even 需文档级 `evenAndOddHeaders`。
    let pick = |slots: [Option<usize>; 3], title_pg: bool, i: usize| -> Option<usize> {
        if title_pg && i == 0 {
            return slots[1];
        }
        if doc.even_odd && (i + 1).is_multiple_of(2) {
            return slots[2];
        }
        slots[0]
    };
    for (i, p) in pages.iter_mut().enumerate() {
        let nums = (i + 1, total);
        let setup = p.setup;
        let pw = setup.body_width();
        let sec = doc.sections.get(p.sec);
        if let Some(k) = sec.and_then(|s| pick(s.header_slot, s.title_pg, i)) {
            let (mut ls, im) = region(
                doc.headers[k].blocks.as_slice(),
                setup.height - setup.header_dist,
                nums,
                pw,
                &setup,
            );
            // 整体平移：首行贴住页眉距离，其余行保持相对位置。
            if let Some(l) = ls.first() {
                let delta = setup.height - setup.header_dist - l.baseline - l.size * (asc + gap);
                for l in ls.iter_mut() {
                    l.baseline += delta;
                }
            }
            stats.images += im.len();
            p.lines.extend(ls);
            p.images.extend(im);
        }
        if let Some(k) = sec.and_then(|s| pick(s.footer_slot, s.title_pg, i)) {
            let (mut ls, im) = region(doc.footers[k].blocks.as_slice(), 0.0, nums, pw, &setup);
            let low = ls.iter().map(|l| l.baseline).fold(f32::MAX, f32::min);
            if low != f32::MAX {
                let size = ls
                    .iter()
                    .find(|l| l.baseline == low)
                    .map(|l| l.size)
                    .unwrap_or(default_pt);
                for l in ls.iter_mut() {
                    l.baseline += setup.footer_dist + size * (1.0 - asc + gap) - low;
                }
            }
            stats.images += im.len();
            p.lines.extend(ls);
            p.images.extend(im);
        }
    }

    (Layout { pages, page: first }, stats)
}
