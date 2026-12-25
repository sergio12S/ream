use std::collections::HashMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Align {
    #[default]
    Left,
    Center,
    Right,
    Justify,
}

impl Align {
    pub fn from_jc(v: &str) -> Option<Align> {
        match v {
            "left" | "start" => Some(Align::Left),
            "center" => Some(Align::Center),
            "right" | "end" => Some(Align::Right),
            "both" | "distribute" => Some(Align::Justify),
            _ => None,
        }
    }
}

/// Vertical run position from `w:vertAlign`; Word shrinks scripts to 65 % on Latin faces and half of the integer point size on CJK faces.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Vert {
    Baseline,
    Superscript,
    Subscript,
}

/// Character-level formatting. `None` means unset here; the enclosing layer supplies the value.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Format {
    /// East Asian font name, from `w:rFonts/@w:eastAsia` or the theme East Asian font.
    pub font_ea: Option<String>,
    /// Latin font name, from `w:rFonts/@w:ascii` or the theme Latin font.
    pub font_ascii: Option<String>,
    /// Half-points: `w:sz` counts half-points, so 24 is 12 pt.
    pub size_hp: Option<u16>,
    pub bold: Option<bool>,
    pub italic: Option<bool>,
    pub underline: Option<bool>,
    pub strike: Option<bool>,
    /// `w:caps`: render letters in capitals while leaving punctuation and digits unchanged.
    pub caps: Option<bool>,
    /// 0xRRGGBB
    pub color: Option<u32>,
    pub vert: Option<Vert>,
    /// w:position in half-points: positive raises text off the baseline, size unchanged.
    pub position: Option<i32>,
    /// `w:kern` minimum font size for pair kerning in half-points. Absent or `0` disables kerning.
    pub kern_hp: Option<u16>,
}

impl Format {
    /// Overwrite fields set in `other`.
    pub fn overlay(&mut self, other: &Format) {
        if other.font_ea.is_some() {
            self.font_ea = other.font_ea.clone();
        }
        if other.font_ascii.is_some() {
            self.font_ascii = other.font_ascii.clone();
        }
        macro_rules! ov {
            ($f:ident) => {
                if other.$f.is_some() {
                    self.$f = other.$f;
                }
            };
        }
        ov!(size_hp);
        ov!(bold);
        ov!(italic);
        ov!(underline);
        ov!(strike);
        ov!(caps);
        ov!(color);
        ov!(vert);
        ov!(position);
        ov!(kern_hp);
    }

    /// Whether pair kerning applies at `size_pt` under `w:kern`: a positive `w:val` sets the
    /// minimum font size in half-points, while unset `w:kern` and `w:val="0"` leave it off.
    pub fn kern_enabled(&self, size_pt: f32) -> bool {
        match self.kern_hp {
            Some(k) if k > 0 => size_pt * 2.0 + 1e-3 >= k as f32,
            _ => false,
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct Run {
    pub text: String,
    pub format: Format,
    /// Character properties declared by this run's `rStyle` chain and direct `w:rPr`.
    pub run_rpr: Format,
    /// Inline image; when set, `text` is empty and the run occupies the image width.
    pub image: Option<Image>,
    /// External target of a `w:hyperlink` run, emitted as a PDF link annotation.
    pub link: Option<Box<str>>,
    /// Bookmark of a `PAGEREF` field, whose placeholder resolves to the page holding it.
    pub page_ref: Option<Box<str>>,
    /// Explicit numeric format override from a `PAGEREF` `\*` switch, if present.
    pub page_ref_fmt: Option<PageNumFmt>,
    /// Footnote number whose reference mark this run opens; the noted text sits at the page bottom.
    pub note: Option<u32>,
}

/// Line spacing rule behind `w:spacing/@w:lineRule`.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum LineRule {
    /// Multiple of single spacing (1.0, 1.5, …), also the default when unset.
    #[default]
    Auto,
    Multiple(f32),
    Exact(f32),
    AtLeast(f32),
}

/// Paragraph-level formatting; `None` means unset at this layer.
#[derive(Debug, Clone, Default)]
pub struct ParaFormat {
    pub before: Option<f32>,
    pub after: Option<f32>,
    pub line_rule: Option<LineRule>,
    /// First-line indent in pt; negative values come from `w:hanging`.
    pub first_indent: Option<f32>,
    pub left_indent: Option<f32>,
    pub right_indent: Option<f32>,
    /// `w:numPr/w:numId`; `Some(0)` disables numbering inherited from a style.
    pub num_id: Option<u32>,
    /// `w:numPr/w:ilvl`, 0–8.
    pub num_ilvl: Option<u8>,
    pub align: Option<Align>,
    /// `w:contextualSpacing`: drop space-before between paragraphs of the same style.
    pub contextual: Option<bool>,
    /// `w:widowControl`; absence inherits the style, then defaults to true.
    pub widow: Option<bool>,
    /// `w:keepNext`; keeps the paragraph on the same page as the next block.
    pub keep_next: Option<bool>,
    /// `w:pageBreakBefore`; starts the paragraph on a new page.
    pub page_break_before: Option<bool>,
    /// `w:keepLines`; keeps every line of the paragraph on one page.
    pub keep_lines: Option<bool>,
    /// `w:snapToGrid`; false disables `docGrid` rounding for this paragraph.
    pub snap_to_grid: Option<bool>,
    /// `w:overflowPunct`; false disables trailing comma/period hanging at the right margin.
    pub overflow_punct: Option<bool>,
}

impl ParaFormat {
    pub fn overlay(&mut self, other: &ParaFormat) {
        macro_rules! ov {
            ($f:ident) => {
                if other.$f.is_some() {
                    self.$f = other.$f;
                }
            };
        }
        ov!(before);
        ov!(after);
        ov!(line_rule);
        ov!(first_indent);
        ov!(left_indent);
        ov!(right_indent);
        ov!(num_id);
        ov!(num_ilvl);
        ov!(align);
        ov!(contextual);
        ov!(widow);
        ov!(keep_next);
        ov!(page_break_before);
        ov!(keep_lines);
        ov!(snap_to_grid);
        ov!(overflow_punct);
    }
}

/// Alignment of a custom tab stop.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum TabAlign {
    #[default]
    Left,
    Center,
    Right,
    Decimal,
}

/// Tab stop leader.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum Leader {
    #[default]
    None,
    Dot,
    Hyphen,
    Underscore,
    MidDot,
}

/// `w:tabs/w:tab`; `pos` is measured from the text-area left edge, in pt.
#[derive(Debug, Clone, Copy)]
pub struct TabStop {
    pub pos: f32,
    pub align: TabAlign,
    pub leader: Leader,
}

#[derive(Debug, Clone, Default)]
pub struct Paragraph {
    pub style_id: Option<String>,
    pub align: Align,
    /// Space before and after, in pt.
    pub before: f32,
    pub after: f32,
    pub line_rule: LineRule,
    /// First-line and left indent, in pt.
    pub first_indent: f32,
    pub left_indent: f32,
    pub right_indent: f32,
    pub runs: Vec<Run>,
    pub in_table: bool,
    /// Drop space-before when the previous paragraph shares the style; see `w:contextualSpacing`.
    pub contextual: bool,
    /// `w:widowControl`, on by default: keep two lines of a paragraph on each side of a page break.
    pub widow: bool,
    /// `w:keepNext`: keep this paragraph on the same page as the start of the next block.
    pub keep_next: bool,
    /// `w:pageBreakBefore`: start this paragraph at the top of a new page.
    pub page_break_before: bool,
    /// `w:keepLines`: keep all lines of this paragraph on one page.
    pub keep_lines: bool,
    /// `w:snapToGrid`, on by default: round auto line heights to `docGrid` linePitch.
    pub snap_to_grid: bool,
    /// `w:overflowPunct`, on by default: allow trailing `,` or `.` to hang past the right margin.
    pub overflow_punct: bool,
    /// Paragraph-mark `w:rPr` (`w:pPr/w:rPr` over the style defaults); sizes blank paragraphs.
    pub mark: Format,
    /// Character properties declared by `pStyle`'s `basedOn` chain, excluding `docDefaults` and paragraph-mark `rPr`.
    pub para_rpr: Format,
    /// `w:autoSpaceDE` and `w:autoSpaceDN`, on by default: a quarter em between Han and Latin text.
    pub auto_space: bool,
    pub tabs: Vec<TabStop>,
    /// Bookmark names starting in this paragraph, targets of `w:hyperlink/@w:anchor`.
    pub bookmarks: Vec<Box<str>>,
}

impl Paragraph {
    pub fn text_len(&self) -> usize {
        self.runs.iter().map(|r| r.text.chars().count()).sum()
    }
    pub fn text(&self) -> String {
        self.runs.iter().map(|r| r.text.as_str()).collect()
    }
}

#[derive(Debug, Clone, Default)]
pub struct Table {
    pub rows: usize,
    pub cells: usize,
    /// Column widths in `tblGrid` order, in pt.
    pub cols: Vec<f32>,
    pub row_items: Vec<Row>,
    pub border: Border,
    /// Absolute `tblW`, in pt.
    pub width: Option<f32>,
    /// Fractional `tblW`, 0–1 of the text-area width.
    pub pct: Option<f32>,
    /// Cell left and right padding, in pt.
    pub cell_pad_l: f32,
    pub cell_pad_r: f32,
    pub cell_pad_tb: f32,
    /// `tblInd` in pt (`None` when omitted): border offset under Word 2013+ compatibility;
    /// under earlier modes explicit values are first-cell text offsets and `None` keeps the border at the margin.
    pub indent: Option<f32>,
    /// Horizontal alignment from `w:tblPr/w:jc` (`left`, `center`, `right`); `None` is left.
    pub jc: Option<String>,
    /// True when `tblLayout` is `fixed`; `false` for `autofit` or when omitted.
    pub fixed_layout: bool,
}

#[derive(Debug, Clone, Default)]
pub struct Row {
    pub cells: Vec<Cell>,
    /// Height from `trHeight`, in pt.
    pub height: Option<f32>,
    /// true for the minimum rule, false for exact.
    pub at_least: bool,
    /// `tblHeader`: repeat the row across pages.
    pub header: bool,
    /// `cantSplit`: keep the row on one page.
    pub no_split: bool,
}

#[derive(Debug, Clone, Default)]
pub struct Cell {
    pub paras: Vec<Paragraph>,
    /// `shd` fill, 0xRRGGBB.
    pub shade: Option<u32>,
    /// `tcMar` overriding table-level padding, in pt.
    pub pad_l: Option<f32>,
    pub pad_r: Option<f32>,
    pub pad_tb: Option<f32>,
    /// `gridSpan`; 1 when absent.
    pub span: usize,
    /// `tcW` in dxa, in pt; `None` for `auto`, `pct`, zero, or missing `tcW`.
    pub width: Option<f32>,
    /// Fractional `tcW` (`w:type="pct"`, fraction of preferred table width).
    pub width_pct: Option<f32>,
    pub valign: VAlign,
    /// `tcBorders` widths in `top, left, bottom, right` order, in pt; `None` inherits the table default.
    pub borders: [Option<f32>; 4],
    /// `vMerge`: `Some(true)` starts a vertical merge, `Some(false)` continues one, `None` is unmerged.
    pub vmerge: Option<bool>,
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum VAlign {
    #[default]
    Top,
    Center,
    Bottom,
}

/// Line width in pt; 0 skips the edge.
#[derive(Debug, Clone, Copy, Default)]
pub struct Border {
    pub outer: f32,
    pub inner: f32,
    /// True when `insideH` was explicitly declared rather than defaulted.
    pub inner_h_explicit: bool,
}

#[derive(Debug, Clone)]
pub struct Image {
    /// Index into `word/media`, used to fetch the original bytes.
    pub id: usize,
    /// Displayed size in pt, from the `wp:extent` EMU values.
    pub w: f32,
    pub h: f32,
    pub align: Align,
}

#[derive(Debug, Clone)]
pub enum Block {
    Para(Paragraph),
    Table(Table),
    Image(Image),
    /// Forced page break from `w:br/@w:type="page"`.
    PageBreak,
    /// Section break: following content lays out as section k of `Doc::sections`.
    SectionBreak(usize),
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PageSetup {
    pub width: f32,
    pub height: f32,
    pub margin_top: f32,
    pub margin_right: f32,
    pub margin_bottom: f32,
    pub margin_left: f32,
    pub header_dist: f32,
    pub footer_dist: f32,
    pub landscape: bool,
    /// `docGrid` line pitch in pt when the section snaps lines to a grid.
    pub grid: Option<f32>,
}

impl Default for PageSetup {
    /// A4 with 2.54 cm top/bottom and 3.18 cm left/right, the usual Word default.
    fn default() -> Self {
        PageSetup {
            width: 595.28,
            height: 841.89,
            margin_top: 72.0,
            margin_right: 90.0,
            margin_bottom: 72.0,
            margin_left: 90.0,
            grid: None,
            header_dist: 42.55,
            footer_dist: 49.61,
            landscape: false,
        }
    }
}

impl PageSetup {
    /// Text-area width, in pt.
    pub fn body_width(&self) -> f32 {
        self.width - self.margin_left - self.margin_right
    }
    /// Text-area height, in pt.
    pub fn body_height(&self) -> f32 {
        self.height - self.margin_top - self.margin_bottom
    }
}

/// Endnote numbering settings of one `sectPr/w:endnotePr`. Word reads numbering per section
/// from `sectPr` (`settings.xml` supplies only the placement `pos` and separator references).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EndnoteSecPr {
    pub fmt: String,
    pub start: u32,
    pub each_sect: bool,
}

impl Default for EndnoteSecPr {
    fn default() -> Self {
        Self {
            fmt: "lowerRoman".to_string(),
            start: 1,
            each_sect: false,
        }
    }
}

/// Page number format of `w:pgNumType/@w:fmt` (`decimal` when absent or unmodelled).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PageNumFmt {
    /// `decimal` (1, 2, 3, …).
    #[default]
    Decimal,
    LowerRoman,
    UpperRoman,
    LowerLetter,
    UpperLetter,
    DecimalZero,
}

impl PageNumFmt {
    pub fn from_ooxml(val: &str) -> Self {
        match val {
            "lowerRoman" => Self::LowerRoman,
            "upperRoman" => Self::UpperRoman,
            "lowerLetter" => Self::LowerLetter,
            "upperLetter" => Self::UpperLetter,
            "decimalZero" => Self::DecimalZero,
            _ => Self::Decimal,
        }
    }

    /// Format name accepted by `numbering::format_num`.
    pub fn format_name(self) -> &'static str {
        match self {
            Self::Decimal => "decimal",
            Self::LowerRoman => "lowerRoman",
            Self::UpperRoman => "upperRoman",
            Self::LowerLetter => "lowerLetter",
            Self::UpperLetter => "upperLetter",
            Self::DecimalZero => "decimalZero",
        }
    }
}

/// How a section starts, from `w:sectPr/w:type/@w:val`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SectBreak {
    /// `nextPage` (also used for absent or unmodelled values such as `nextColumn`).
    #[default]
    NextPage,
    /// `continuous`: continues on the current page when it holds body content.
    Continuous,
    /// `oddPage`: starts on an odd-numbered page.
    OddPage,
    /// `evenPage`: starts on an even-numbered page.
    EvenPage,
}

/// One layout section: page geometry and header/footer references from a single `sectPr`.
#[derive(Debug, Clone, Default)]
pub struct Section {
    pub page: PageSetup,
    /// `(w:type, r:id)`, resolved into `header_slot` once parts are parsed.
    pub header_refs: Vec<(String, String)>,
    pub footer_refs: Vec<(String, String)>,
    /// Header part slot: 0 default, 1 first, 2 even.
    pub header_slot: [Option<usize>; 3],
    pub footer_slot: [Option<usize>; 3],
    pub title_pg: bool,
    /// `sectPr/w:type` section start behaviour (`nextPage`, `continuous`, `oddPage`, `evenPage`).
    pub break_type: SectBreak,
    /// `sectPr/w:pgNumType/@w:start`: explicit starting page number for this section.
    pub pg_num_start: Option<i32>,
    /// `sectPr/w:pgNumType/@w:fmt`: format of this section's `PAGE` numbers (not inherited across sections).
    pub pg_num_fmt: PageNumFmt,
    /// `sectPr/w:endnotePr` numbering properties of this section.
    pub endnote_pr: EndnoteSecPr,
}

/// VML text watermark (`v:shape` with `v:textpath`) anchored in a header or footer part.
#[derive(Debug, Clone, Default)]
pub struct TextWatermark {
    pub text: String,
    pub font: Option<String>,
    pub color: u32,
    pub alpha: f32,
    pub width: f32,
    pub height: f32,
    /// VML `rotation` in degrees clockwise.
    pub rotation: f32,
    /// Anchor box follows the page instead of the margin box.
    pub page_x: bool,
    pub page_y: bool,
    /// `v:textpath/@fitpath` or `@trim`: glyph ink fills the shape box in both dimensions.
    pub fit_path: bool,
    pub bold: bool,
    pub italic: bool,
}

/// Reference box of a floating header/footer shape (`wp:positionH|V/@relativeFrom`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AnchorFrom {
    #[default]
    Margin,
    Page,
    Column,
    Paragraph,
    Line,
    Character,
    LeftMargin,
    RightMargin,
    TopMargin,
    BottomMargin,
    InsideMargin,
    OutsideMargin,
    Other,
}

/// Alignment form of `wp:positionH|V` (`wp:align`); `None` means an explicit offset.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AnchorAlign {
    Left,
    Center,
    Right,
    Top,
    Bottom,
    Inside,
    Outside,
}

/// Solid fill or stroke colour with opacity (`a:srgbClr` / theme `a:schemeClr` + `a:alpha`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ShapeColor {
    pub rgb: u32,
    pub alpha: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum HeaderShapeKind {
    #[default]
    Rect,
    Ellipse,
    RoundRect,
    Line,
    Picture,
    TextBox,
    Other,
}

/// Floating drawing anchored in a header or footer part (`wp:anchor`): picture, rectangle,
/// straight connector, or text box. Coordinates are relative to a page/margin/header/footer box.
#[derive(Debug, Clone, Default)]
pub struct HeaderShape {
    pub kind: HeaderShapeKind,
    pub from_h: AnchorFrom,
    pub from_v: AnchorFrom,
    /// Zero-based index of the containing top-level header/footer paragraph.
    pub anchor_para: usize,
    /// `wp:posOffset` in pt when `align_h` / `align_v` is absent.
    pub off_h: f32,
    pub off_v: f32,
    pub align_h: Option<AnchorAlign>,
    pub align_v: Option<AnchorAlign>,
    /// Shape width and height in pt (`wp:extent`).
    pub w: f32,
    pub h: f32,
    /// `wp:effectExtent` l/t/r/b in pt; alignment centres use the visual extent including effects.
    pub effect: [f32; 4],
    /// `a:xfrm/@rot` clockwise degrees.
    pub rotation: f32,
    pub flip_h: bool,
    pub flip_v: bool,
    /// `behindDoc="1"`: draw below text (all header/footer graphics currently sit below text).
    pub behind: bool,
    pub fill: Option<ShapeColor>,
    pub stroke: Option<ShapeColor>,
    pub stroke_w: f32,
    /// Resolved media index for `Picture` shapes.
    pub image: Option<usize>,
    /// Explicit rounded-corner radius in pt; zero selects the format default.
    pub round_radius: f32,
    /// `a:srcRect` crop fractions l/t/r/b of the source image (0..1).
    pub crop: [f32; 4],
    /// Text box paragraphs parsed from `w:txbxContent`.
    pub text: Vec<Block>,
    /// Text box insets l/t/r/b in pt.
    pub insets: [f32; 4],
    /// Text box vertical anchor: 0 top, 1 center, 2 bottom.
    pub vert_anchor: u8,
}

#[derive(Debug, Clone, Default)]
pub struct Doc {
    pub blocks: Vec<Block>,
    pub page: PageSetup,
    /// Resolved header and footer parts.
    pub headers: Vec<Box<Doc>>,
    pub footers: Vec<Box<Doc>>,
    /// Text watermarks anchored in this header/footer part (empty for the body).
    pub watermarks: Vec<TextWatermark>,
    /// Floating shapes and pictures anchored in this header/footer part (empty for the body).
    pub shapes: Vec<HeaderShape>,
    /// Per-section page geometry and header/footer references; at least one section.
    pub sections: Vec<Section>,
    /// `w:evenAndOddHeaders` from `settings.xml`: even pages take the even header and footer.
    pub even_odd: bool,
    /// Images dropped while parsing: unknown format, zero size, or inside a table cell.
    pub dropped_images: usize,
    /// `w:defaultTabStop` from `settings.xml`, in pt.
    pub default_tab: f32,
    /// `w:compatSetting` `compatibilityMode` from `settings.xml`; defaults to 14 when absent.
    pub compat_mode: u32,
    /// Footnote blocks by printed number, starting at 1; taken from `word/footnotes.xml`.
    pub footnotes: HashMap<u32, Vec<Block>>,
    /// Footnote ids in order of first reference; index plus one is the printed number.
    pub note_order: Vec<u32>,
    /// Font size of the Normal style, in pt, which sizes the separator line and its slot.
    pub note_sep_size: f32,
    /// Space-after of the separator footnote paragraph (default paragraph style), in pt.
    pub note_sep_after: f32,
    /// Line spacing rule of the separator footnote paragraph (default paragraph style).
    pub note_sep_rule: LineRule,
    /// Latin font name of the separator footnote paragraph (default paragraph style).
    pub note_sep_font: Option<String>,
    /// Endnote ids in order of first reference in the body.
    pub endnote_order: Vec<u32>,
    /// Printed mark of each referenced endnote id, formatted per its section's numbering.
    pub endnote_marks: HashMap<u32, String>,
    /// Referenced endnote ids per section, in order of first reference within that section.
    pub endnote_sec_ids: Vec<Vec<u32>>,
    /// True when `settings.xml` `w:endnotePr/w:pos` is `sectEnd` (place notes at each section end).
    pub endnote_pos_sect: bool,
    /// Endnote text blocks keyed by `w:id` from `word/endnotes.xml` (referenced ids only).
    pub endnotes: HashMap<u32, Vec<Block>>,
    /// Separator paragraphs preceding an endnote run when non-empty.
    pub endnote_sep: Vec<Block>,
    /// Continuation separator paragraphs placed at the top of continuation pages.
    pub endnote_cont_sep: Vec<Block>,
    /// True when `word/endnotes.xml` continuationSeparator contains a `w:continuationSeparator` mark.
    pub endnote_cont_has_mark: bool,
}

impl Doc {
    pub fn paragraphs(&self) -> impl Iterator<Item = &Paragraph> {
        self.blocks.iter().filter_map(|b| match b {
            Block::Para(p) => Some(p),
            _ => None,
        })
    }
    pub fn tables(&self) -> impl Iterator<Item = &Table> {
        self.blocks.iter().filter_map(|b| match b {
            Block::Table(t) => Some(t),
            _ => None,
        })
    }
}
