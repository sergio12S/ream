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

/// 字符级格式。`None` 表示未显式指定，继承上一层的值。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Format {
    /// 中日韩字符的字体名，来自 `w:rFonts/@w:eastAsia` 或主题的东亚字体。
    pub font_ea: Option<String>,
    /// 西文字体名，来自 `w:rFonts/@w:ascii` 或主题的西文字体。
    pub font_ascii: Option<String>,
    /// 半磅。OOXML 的 `w:sz` 单位是半磅，24 表示 12pt。
    pub size_hp: Option<u16>,
    pub bold: Option<bool>,
    pub italic: Option<bool>,
    pub underline: Option<bool>,
    pub strike: Option<bool>,
    /// 0xRRGGBB
    pub color: Option<u32>,
}

impl Format {
    /// 用 `other` 中已设置的字段覆盖自身。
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
        ov!(color);
    }
}

#[derive(Debug, Clone, Default)]
pub struct Run {
    pub text: String,
    pub format: Format,
    /// 行内图片；非空时 `text` 为空，按字符宽度占位。
    pub image: Option<Image>,
}

/// `w:spacing/@w:lineRule` 对应的行距规则。
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum LineRule {
    /// 单倍、1.5 倍等倍数行距，以及未显式指定时的默认值。
    #[default]
    Auto,
    Multiple(f32),
    Exact(f32),
    AtLeast(f32),
}

/// 段落级格式，`None` 表示未在该层指定。
#[derive(Debug, Clone, Default)]
pub struct ParaFormat {
    pub before: Option<f32>,
    pub after: Option<f32>,
    pub line_rule: Option<LineRule>,
    pub first_indent: Option<f32>,
    pub left_indent: Option<f32>,
    pub align: Option<Align>,
    /// `w:contextualSpacing`：同一样式的相邻段落之间不保留段前距。
    pub contextual: Option<bool>,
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
        ov!(align);
        ov!(contextual);
    }
}

/// 自定义制表位的对齐方式。
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum TabAlign {
    #[default]
    Left,
    Center,
    Right,
    Decimal,
}

/// 制表位前导符。
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum Leader {
    #[default]
    None,
    Dot,
    Hyphen,
    Underscore,
    MidDot,
}

/// `w:tabs/w:tab`，`pos` 相对文本区左边界，单位 pt。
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
    /// 段前、段后间距，单位 pt。
    pub before: f32,
    pub after: f32,
    pub line_rule: LineRule,
    /// 首行缩进与左缩进，单位 pt。
    pub first_indent: f32,
    pub left_indent: f32,
    pub runs: Vec<Run>,
    pub in_table: bool,
    /// 与上一段样式相同时不保留段前距，见 `w:contextualSpacing`。
    pub contextual: bool,
    pub tabs: Vec<TabStop>,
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
    /// 列宽，按 `tblGrid` 顺序排列，单位 pt。
    pub cols: Vec<f32>,
    pub row_items: Vec<Row>,
    pub border: Border,
    /// `tblW` 的绝对值，单位 pt。
    pub width: Option<f32>,
    /// `tblW` 的百分比形式，0–1，相对版心宽度。
    pub pct: Option<f32>,
    /// 单元格左右内边距，单位 pt。
    pub cell_pad_lr: f32,
    pub cell_pad_tb: f32,
}

#[derive(Debug, Clone, Default)]
pub struct Row {
    pub cells: Vec<Cell>,
    /// `trHeight` 给出的高度，单位 pt。
    pub height: Option<f32>,
    /// true 为「最小值」，false 为「固定值」。
    pub at_least: bool,
    /// `tblHeader`，跨页时重复该行。
    pub header: bool,
}

#[derive(Debug, Clone, Default)]
pub struct Cell {
    pub paras: Vec<Paragraph>,
    /// `shd` 填充色，0xRRGGBB。
    pub shade: Option<u32>,
    /// `tcMar` 覆盖表格级内边距，单位 pt。
    pub pad_lr: Option<f32>,
    pub pad_tb: Option<f32>,
    /// `gridSpan`，缺省为 1。
    pub span: usize,
    /// `tcW`，单位 pt。
    pub width: Option<f32>,
    pub valign: VAlign,
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum VAlign {
    #[default]
    Top,
    Center,
    Bottom,
}

/// 线宽单位 pt，0 表示该边不画线。
#[derive(Debug, Clone, Copy, Default)]
pub struct Border {
    pub outer: f32,
    pub inner: f32,
}

#[derive(Debug, Clone)]
pub struct Image {
    /// `word/media` 中的序号，用于取回原始字节。
    pub id: usize,
    /// 显示尺寸，单位 pt，来自 `wp:extent` 的 EMU 值。
    pub w: f32,
    pub h: f32,
    pub align: Align,
}

#[derive(Debug, Clone)]
pub enum Block {
    Para(Paragraph),
    Table(Table),
    Image(Image),
    /// `w:br/@w:type="page"` 产生的强制分页。
    PageBreak,
    /// 分节符：之后的内容按 `Doc::sections` 的第 k 节排版。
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
}

impl Default for PageSetup {
    /// A4，上下 2.54 cm、左右 3.18 cm，对应 Word 中文文档的常见默认值。
    fn default() -> Self {
        PageSetup {
            width: 595.28,
            height: 841.89,
            margin_top: 72.0,
            margin_right: 90.0,
            margin_bottom: 72.0,
            margin_left: 90.0,
            header_dist: 42.55,
            footer_dist: 49.61,
            landscape: false,
        }
    }
}

impl PageSetup {
    /// 版心宽度（pt）。
    pub fn body_width(&self) -> f32 {
        self.width - self.margin_left - self.margin_right
    }
    /// 版心高度（pt）。
    pub fn body_height(&self) -> f32 {
        self.height - self.margin_top - self.margin_bottom
    }
}

/// 一个排版节：页面参数、页眉页脚引用，对应一个 `sectPr`。
#[derive(Debug, Clone, Default)]
pub struct Section {
    pub page: PageSetup,
    /// `(w:type, r:id)`，在部件解析完成后折算成 `header_slot`。
    pub header_refs: Vec<(String, String)>,
    pub footer_refs: Vec<(String, String)>,
    /// 页眉部件槽位：0 default、1 first、2 even。
    pub header_slot: [Option<usize>; 3],
    pub footer_slot: [Option<usize>; 3],
    pub title_pg: bool,
    /// `w:type[@w:val="continuous"]`：不换页，接着当前页排。
    pub continuous: bool,
}

#[derive(Debug, Clone, Default)]
pub struct Doc {
    pub blocks: Vec<Block>,
    pub page: PageSetup,
    /// 解析后的页眉页脚部件。
    pub headers: Vec<Box<Doc>>,
    pub footers: Vec<Box<Doc>>,
    /// 各节的页面参数与页眉页脚引用，至少一节。
    pub sections: Vec<Section>,
    /// `settings.xml` 的 `w:evenAndOddHeaders`，偶数页使用 even 页眉页脚。
    pub even_odd: bool,
    /// 解析阶段被丢弃的图片数：格式不识别、尺寸为零、位于表格单元格内。
    pub dropped_images: usize,
    /// `settings.xml` 的 `w:defaultTabStop`，单位 pt。
    pub default_tab: f32,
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
