<div align="center">

<img src="../assets/logo.svg" width="112" alt="Ream logo">

# Ream

**在单一原生二进制内完成确定性的 `.docx` → `.pdf` 转换。**

纯 Rust 排版引擎、TrueType/CFF 子集化器与 PDF 1.7 写出器，不依赖 Office、LibreOffice 或浏览器运行时。

[![CI](https://github.com/tanlei888/ream/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/tanlei888/ream/actions/workflows/ci.yml) [![License: MIT OR Apache-2.0](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue)](../../LICENSE-MIT) [![Binary size](https://img.shields.io/badge/binary-828.5%20KiB-blue)](#实测数据) [![Rust](https://img.shields.io/badge/rust-stable%20%C2%B7%20edition%202021-orange?logo=rust)](https://www.rust-lang.org/) [![Unsafe code](https://img.shields.io/badge/unsafe-forbidden-success)](../../Cargo.toml)

[English](../../README.md) | **简体中文** | [繁體中文](README.zh-TW.md) | [日本語](README.ja.md) | [한국어](README.ko.md)<br>
[Español](README.es.md) | [Français](README.fr.md) | [Deutsch](README.de.md) | [Русский](README.ru.md) | [Português (BR)](README.pt-BR.md)

[功能范围](#功能范围) · [架构](#架构) · [快速开始](#快速开始) · [实测数据](#实测数据) · [分页模型](#分页模型) · [已知差异](#已知差异)

</div>

---

Ream 以 **848,384 B（828.5 KiB）** 的单个精简二进制将 `.docx` 转换为 PDF 1.7。容器解析、样式层叠、字体解析、排版、子集化与 PDF 写出全部位于 `ream-core`，仅链接 **4 个直接依赖**（`zip` 仅开启 `deflate`、`quick-xml`、`ttf-parser`、`miniz_oxide`；正常依赖树共 16 个外部 crate）。全工作区 `unsafe_code = "forbid"`，配合 `BTreeSet`/`BTreeMap` 有序遍历，相同输入与相同字体文件重复转换得到逐字节一致的 PDF。

![Word vs Ream on page 1 of zh-10p](../assets/preview-word-vs-ream.png)

左：Word `ExportAsFixedFormat` 导出的参照 PDF。右：不传 `--font`、使用默认字体解析的 Ream 发布二进制。两页的非空白字符完全一致，`zh-10p` 全部 14 页页数一致。

## 功能范围

| 范围 | 支持内容 |
|---|---|
| 文档结构 | 多节文档，每节独立的页面尺寸、页边距与方向（`sectPr`）；`docDefaults` 以及沿 `basedOn` 继承的段落、字符与表格样式。 |
| 字符样式 | 字号、`w:color`（`auto` 截断样式颜色继承）、粗体、斜体、`w:caps`、下划线与删除线，覆盖拉丁、CJK 与多文字 run。颜色输出到字形填充、合成粗体描边和装饰线；有真粗/斜体字形文件时优先使用，缺失时回退 PDF 描边与斜切。 |
| 文字排印与文字系统 | 按字符分槽选择中西文字体、`rFonts` 与 `theme1.xml` `fontScheme`（含 `themeFontLang` 脚本字体）、东亚避头尾禁则、`autoSpaceDE`/`autoSpaceDN` 的 1/4 em 中西文间距。 |
| 表格 | 表格样式 `pPr` 间距级联、按 `tblLook` 选取的 `tblStylePr` 条件字符格式与单元格底纹（`wholeTable`、行/列条带、首末行与首末列、四角单元格），以及 `gridSpan`、`vMerge`、含 `nil` 的逐边 `tcBorders`、`tcMar`/`tblCellMar`、`trHeight`（`atLeast`/`exact`）、`cantSplit` 与 `tblHeader` 跨页重复表头。表格 `tblInd` 定位按 `settings.xml` 的 `compatibilityMode` 区分基准（15 及以后相对外框，14 及更早相对首格文字），并支持 `w:tblPr/w:jc` 水平对齐（`left`、`center`、`right`）。 |
| 列表与编号 | `word/numbering.xml` 的 `abstractNum`/`num` 级别、`lvlOverride` 合并、`w:numPr` 标签模板、缩进与 `suff` 分隔符；支持 `decimal`、`decimalZero`、大小写 `Letter`、大小写 `Roman` 与 `ordinal` 格式。 |
| 间距与分页 | `w:spacing` `auto`/`atLeast`/`exact`、`docGrid`（`type="lines"`）网格吸附、孤行控制、`w:keepNext` 与 `w:keepLines` 分页、同页相邻段落 `max(after, before)`、左/中/右/两端对齐、制表位与点前导。 |
| 页眉页脚与域 | 默认、首页、奇偶页页眉页脚（`titlePg`、`evenAndOddHeaders`），排在引用页底部的脚注，以及 `PAGE`、`NUMPAGES`、`PAGEREF` 域。 |
| 图像 | JPEG 不经解码直接以 DCTDecode 嵌入；8 位非隔行 PNG（RGB/RGBA）解码后嵌入。 |
| PDF 输出 | PDF 1.7，FlateDecode 压缩内容流，每个实际绘制的字形面生成独立 Type0 CID 子集（`glyf` 轮廓，CFF 转 TrueType 二次曲线），写入 PostScript `BaseFont` 名与 6 字母子集前缀，附 URI 与锚点链接注释。 |

**明确不支持的范围：** VBA 宏、加密文档包、修订标记原样渲染、OMML 数学公式排版、浮动形状与文字环绕、EMF/WMF/GIF 图像、双向文本重排以及阿拉伯文/印度文复杂整形。

`w:hyperlink` 会在文字矩形上生成 URI 链接注释；锚点链接（`w:anchor` 与目录书签）链接到书签所在的页面。

## 架构

转换沿 `ream-core/src` 内一条直线流水线推进，字体加载由 `lib.rs` 统一编排，排版过程不调用任何操作系统图形接口。

![Ream conversion pipeline](../assets/architecture.svg)

| 模块 | 职责 |
|---|---|
| `container.rs` · `xml.rs` | 通过 `zip`（仅 deflate 特性）读取 ZIP 条目，基于 `quick-xml` 的 XML 遍历辅助函数。 |
| `doc.rs` | 将正文、表格、页眉页脚与脚注 XML 解析为 run、段落、行与节结构。 |
| `styles.rs` · `theme.rs` | 样式级联（`basedOn` 继承链、`docDefaults`、`tblStyle` 的 `pPr`/`rPr` 与 `tblStylePr` 条件层）及按文字种属解析 `theme1.xml` 字体方案。 |
| `model.rs` | 解析器、排版引擎与 PDF 写出器共享的内存文档结构。 |
| `numbering.rs` | 解析 `word/numbering.xml` 列表编号：级别查找、`lvlOverride` 合并、计数器状态、标签模板、数字格式与段落缩进。 |
| `font.rs` | 别名表、按需构建的字体目录索引、`rFonts` 回退、`themeFontLang` 脚本查询，以及各字体面的度量（`em_height`、`ascent`、`descender`、`line_gap`）。 |
| `layout.rs` | 断行、避头尾禁则、网格吸附、行距与两端对齐、分页、表格、脚注、制表位、前导符与基线定位。 |
| `subset.rs` | TrueType `glyf` 子集化与误差 1/500 em 的 CFF 三次曲线转二次曲线，输出纯 TrueType 轮廓。 |
| `image.rs` · `pdf.rs` | JPEG/PNG 探测与解码、PDF 1.7 对象图、内容流、Type0 CID 字体嵌入与链接注释。 |

### 设计不变量

- **按需两遍排版**：先跑一遍排版收集书签页码，仅在存在 `PAGEREF` 引用时才执行第二遍排版。
- **确定性迭代顺序**：字体名、字符集与已用字形 ID 均经 `BTreeSet`/`BTreeMap` 排序；18/18 手工样本连续两次转换的 PDF SHA-256 完全一致。
- **精简可审计的依赖面**：4 个直接依赖；`zip` 关闭 `default-features` 且仅开启 `deflate`；全工作区禁用 `unsafe_code`。

## 快速开始

### 构建

需要 Rust stable（edition 2021）。在仓库根目录执行：

```sh
cargo build --release
# target/release/ream (.exe on Windows)
```

发布配置设置 `opt-level="z"`、LTO、`codegen-units=1`、`strip` 与 `panic="abort"`。Windows 下项目路径含非 ASCII 字符会导致 lld 链接失败，请在不入库的 `.cargo/config.toml` 中把 `target-dir` 指向纯 ASCII 目录。

### 命令行

```sh
ream convert input.docx output.pdf
ream parse input.docx
ream --help
ream --version
```

| 选项 | 说明 |
|---|---|
| `--font <path>` | 基础字体文件（`.ttf`、`.ttc`、`.otf`）。优先级：`--font` > 环境变量 `REAM_FONT` > 平台候选列表。 |
| `--size <pt>` | 文档未声明字号时的默认字号，默认为 `10.5` pt。 |
| `--single` | 强制所有字符使用同一字体，用于与 Word 做字形级对照。 |

平台候选字体文件按以下顺序检查：Windows 为等线 / 微软雅黑 / 宋体 / 黑体，macOS 为 PingFang / Hiragino Sans GB / Arial Unicode，Linux 为 Noto Sans CJK / 文泉驿微米黑 / 文泉驿正黑。`parse` 只输出结构统计（段落、表格、run、字符、字体名、字号、颜色），不写出 PDF。

单次运行的原始输出示例（每条命令打印一行包含产物计数和各阶段毫秒耗时的统计；下方为便于阅读折行，逐次耗时存在波动，中位数见实测数据一节）：

```text
$ ream convert samples/manual/zh-10p.docx out.pdf
pages=14 lines=392 glyphs=12572 tables=0 skippedTables=0 images=0 skippedImages=0 fonts=10
  font=91444 bytes pdf=92223 bytes  load=181.2ms(scan=6.3,read=117.1) parse=9.9ms layout=41.7ms
  subset=4.2ms write=22.6ms total=265.5ms
```

### 作为 Rust 库调用

`ream-core` 直接暴露 `convert` 与 `parse_file`。`font_path` 传入任意有效的 `.ttf`、`.ttc` 或 `.otf` 路径即可；其余字体按文档声明与系统字体目录解析。

```toml
[dependencies]
ream-core = { path = "path/to/ream/crates/ream-core" }
```

```rust
use std::path::Path;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let stats = ream_core::convert(
        Path::new("input.docx"),
        Path::new("output.pdf"),
        Path::new("C:/Windows/Fonts/msyh.ttc"), // base font file (.ttf, .ttc or .otf)
        10.5,                                  // default font size (pt)
        false,                                 // single_font: force one face for every character
    )?;
    println!("{} pages, {} bytes", stats.pages, stats.pdf_bytes);
    Ok(())
}
```

## 实测数据

### 二进制、内存与产物体积

| 指标 | 实测值 | 测量口径 |
|---|---|---|
| 剥离后的发布二进制 | 848,384 B (828.5 KiB) | Windows x86_64 上 `cargo build --release`（`opt-level="z"`、LTO、`strip`） |
| 直接 / 外部常规依赖 crate 数 | 4 / 16 | `cargo tree -p ream-core --edges normal`（不含 `ream-core` 自身） |
| 峰值常驻内存（`zh-10p`） | 145.9 MB | `zh-10p` 经 4 次预热与 10 次实测的最大 `PeakWorkingSetSize`（默认字体，含预加载粗斜体变体字形面） |
| 进程墙钟耗时（18 份手工样本） | 195.3–264.5 ms | 每个样本 4 次预热后 10 次运行的进程墙钟时间中位数（含进程创建与退出） |
| 产物 `pdf` / 源 `docx` 字节比（中位数 / 总体） | 0.47 / 0.63 | 115 份有效语料的 `pdf/docx` 字节比（中位数与总比值）；单文件最大比值 4.80 |

### 分阶段耗时

| 样本 | 页数 / 字形数 | 字体加载(读盘) ms | 解析 ms | 排版 ms | 子集化 ms | 写出 ms | 总计 ms |
|---|---|---|---|---|---|---|---|
| `zh-10p` | 14 / 12,572 | 173.8 (112.8) | 9.4 | 10.7 | 3 | 23.1 | **232.4** |
| `zh-toc` | 7 / 5,600 | 165.1 (17.2) | 3.2 | 3.3 | 0.7 | 5.3 | **184.3** |
| `zh-sections` | 5 / 2,349 | 175.5 (116.2) | 9.2 | 0.95 | 0.5 | 2.6 | **195.9** |
| `zh-table` | 2 / 1,067 | 170.8 (112.1) | 9.2 | 1 | 0.85 | 3.5 | **192.2** |
| `zh-sample` | 1 / 898 | 156.4 (10.0) | 0.6 | 0.45 | 2.95 | 9.8 | **174.9** |

Windows 下默认字体解析（不传 `--font`）经 4 次预热后 10 次实测的中位数。字体加载占主要耗时：`load` 包含字体索引与字形面文件读取，括号内为纯磁盘读取时间。14 页的 `zh-10p` 纯排版（layout）耗时为 10.7 ms。`total` 为引擎内部总耗时，还包含未单列的字体覆盖扫描与字符字槽解析时间。

### Word 一致性与语料鲁棒性

| 测试集 | 结果 |
|---|---|
| 手工回归集（18 份带 Word 参照 PDF 的样本） | 18/18 页数与 Word 一致；逐页非空白字符重合率均值 **100.00%**（18/18 份样本每一页均达到 100.00%） |
| 公开语料集（128 份 Apache POI / ClusterFuzz 文件） | **115** 份转出有效 PDF（`pdf-fail=0`，0 次 panic）；**13** 个 ClusterFuzz 畸形压缩包在 ZIP EOCD/CDFH 解析阶段被拒绝；单文件平均引擎耗时 **162.1 ms** |
| 带 Word 参照 PDF 的语料子集（15 份） | **15/15** 页数与 Word 一致；文档字符重合率均值 **99.08%**（`55966` 为 90.98%，源于 Word GUI 对第二个 `w:showingPlcHdr` 控件的渲染方式，见已知差异） |
| `bug65649` (15 个 `sectPr`、21 张表) | **177/177** 页；`ЛОКАЛЬНАЯ СМЕТА № 1–5` 起始页与 Word 完全一致（第 22、35、53、70、78 页），第 6 份落在第 87 页（Word 为第 88 页）；平均逐页字符重合率 **95.28%** |
| 输出确定性（PDF 的 SHA-256） | 默认字体下连续两次生成的 SHA-256 逐字节一致：**18/18** |

![Detail crops](../assets/detail-crops.png)

### 复现方式

```sh
cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings
cargo test --release --all
cargo build --release
target/release/ream convert samples/manual/zh-10p.docx out.pdf
```

先运行 `cargo build --release`，再执行 `target/release/ream`（Windows 为 `target/release/ream.exe`）。字符重合率是 Ream PDF 某页非空白字符多重集与 `samples/word-ref/manual/` 内对应 Word 参照 PDF 页面非空白字符多重集之间的 Sørensen–Dice 系数。页数一致性要求 18 份带参照的手工样本页数全部相等（`zh-scripts.docx` 无参照 PDF，因为阿拉伯文与印度文复杂 shaping 不在范围内）。耗时数据为发布二进制预热 4 次后实测 10 次的中位数。不入库的公开语料文件名清单见 `samples/corpus.txt`（来自 `apache/poi` 仓库 `test-data/document`，`trunk` 分支，可下载到 `samples/corpus/`）；`samples/word-ref/corpus/` 中 15 份本地 Word 参照 PDF 为可选目录。各样本验证的行为见 `samples/README.md`。

## 字体

字体按字符逐个解析，而不是整份文档或整个 run 共用一个字体。

1. **文档声明**：run 上的 `w:rFonts`，沿 `rStyle`/`pStyle` 链和 `docDefaults` 继承，再回退到 `theme1.xml` `fontScheme`（`latin`、`ea` 与 `<a:font script="Hans|Hant|Jpan|Hang">`）。
2. **主题脚本语言**：当 `a:ea` 为空时，按 `w:themeFontLang` 的 `w:eastAsia` 选取 `<a:font script="...">`（`ja` → `Jpan`，`ko` → `Hang`，`zh-TW`/`zh-HK`/`zh-MO` → `Hant`，`zh` → `Hans`）；只有中文回退才使用 `Hans`。
3. **字体名到文件及变体**：中文与西文别名（`宋体`、`微软雅黑`、`ＭＳ 明朝`、Times、Arial、Calibri 等）先映射到文件名主干，再由惰性构建的目录索引扫描系统字体目录。粗体、斜体、粗斜体文件（`bd`/`b`/`bold`、`i`/`it`/`italic`、`bi`/`z`/`bolditalic` 命名，并通过 OS/2 与 head 表标志校验）随主字体一并预取。
4. **字形覆盖与文字回退**：所选字形面缺少的字符依次回退到副字体、平台汉字字体（Windows 为微软雅黑与宋体），再回退到按需加载的文字专用字体（谚文、泰文、天城文、希伯来文、阿拉伯文、符号）。系统未安装 `msmincho.ttc` 时，`MS Mincho` 仅以 MS Gothic 作覆盖判定：覆盖内的汉字用宋体衬线轮廓绘制，超出 MS Gothic 字库范围的简体专属汉字直接使用微软雅黑。

- 同一 run 内的汉字与拉丁字母/数字可使用不同字体面并各自计入度量；只声明西文字体的汉字 run 使用平台汉字字体绘制，并按该字体度量决定行高。
- 汉字与拉丁字母/数字相邻时按 `autoSpaceDE` 与 `autoSpaceDN` 两侧各插入四分之一全角间距，段落可关闭该行为。
- CJK 字体面的单倍行高不计 `lineGap`（`base_lh = em_height × 1.298`）；西文字体面使用 `em_height + line_gap`（Times 约为 `1.15` em）。
- CFF 轮廓字体（Linux 的 Noto CJK、macOS 的 PingFang）没有 `glyf` 表；子集化时把三次曲线按 1/500 em 误差转换为二次曲线，嵌入结果保持纯 TrueType，高倍放大依然平滑。
- 真粗体、真斜体与粗斜体轮廓按自身字宽步进，且不携带合成标志。缺少对应真变体的字形面回退为 PDF 填充加描边（`2 Tr`，线宽 `size/35` pt）模拟粗体、0.21 文本矩阵斜切模拟斜体。只为实际绘制过字符的槽位生成字体字典，并写入 PostScript `BaseFont` 名与确定性 6 字母子集前缀。

## 分页模型

行高只由字体度量与 `w:spacing` 决定，不依赖任何图形输出表面。

| 规则 | 公式 |
|---|---|
| 单倍（`auto` 1.0 倍） | 各字体的 `base_lh`：CJK 面 `1.298 × (ascender − descender) / upem`，西文面 `(ascender − descender + lineGap) / upem` |
| 多倍（`auto` `m` 倍） | `min(snap(f) × m, snap(f × m))`，其中 `f = base_lh × size`（无 `docGrid` 时 `snap` 为恒等，结果即 `f × m`） |
| 最小值（`atLeast`） | `max(磅值, 单倍行高)`（单位 pt），覆盖 `docGrid` |
| 固定值（`exact`） | `磅值`（单位 pt），覆盖 `docGrid` |

- **按行取最高字体**：一行自然高度取行内所有字形 `size × base_lh` 的最大值，因此中文段落里的纯西文行会更矮。空段落字号取自段落标记（`w:pPr/w:rPr`）。
- **`docGrid`（`type="lines"`）**：`snap` 向上吸附到整数倍 `linePitch`。18 pt 网格下 11 pt 宋体的单倍、1.5 倍、双倍行距分别走 18、27、36 pt；15.55 pt 网格下 10.5 pt 微软雅黑在这三档下都占 2 个网格（31.1 pt）。只写 `linePitch` 而省略 `w:type` 的 `docGrid` 不吸附。
- **分页规则**：孤行控制保证断页两侧至少各留两行。`w:keepLines` 将单页可容纳的整段移到下一页；`w:keepNext` 将段落末行与下一块首行绑定，并做链式断页预测：若下一段因自身 `keepNext`/孤行规则在当前页一行也放不下，则把当前段一并下移；预测仅在整体换页确实能改善落位时触发，避免整篇标了 `keepNext` 的文档被逐页推空。同页相邻段落间距取 `max(prev.after, next.before)`。
- **表格分页**：未设置 `cantSplit` 或 `exact` `trHeight` 的行，按扣除单元格上下内边距后的剩余空间以完整文本行边界拆分（除非整行高度超过一页，否则无法容纳的行整行移到下一页）。若某行在当前页的首个分段无法为每个仍有文本行的单元格各放下至少一行，则该分段移到下一页，避免横向切断第一行带；当单行高度超过整个版心高度时，每次仍强制推进每个未完成单元格一行，以保证排版过程必然终止。前导 `tblHeader` 行在每页重复。表格样式的 `pPr` `before`/`after` 与行距覆盖 `docDefaults`，除非段落或其 `pStyle` 显式声明了同名属性；单元格末段的 `after` 计入行高。
- **前导符与基线**：`w:leader="dot"` 在锚定于页原点 `x=0` 的网格上取点，步距为 `round(advance × 20) / 20` pt，每个点的末端不超过目标位置。非 `docGrid` 下 `auto` 行距的基线位于行盒顶部下方 `ascent + (font_lh − ascent − descent) / 2` 处，使倍数行距多出的行距挂在基线下方；`docGrid`（`type="lines"`）下字框在吸附后的行高内居中。表格单元格基线位于行盒顶部下方 `max((font_lh + ascent − descent) / 2, ascent)` 处。

## 已知差异

| 范围 | 现状 |
|---|---|
| `bug65649` 章节落页 | 总页数与 Word 一致（177 页），第 1–5 节起始页与 Word 完全相同（第 22、35、53、70、78 页），但第 6 节（`ЛОКАЛЬНАЯ СМЕТА № 6`）落在第 87 页而非 Word 的第 88 页（平均逐页字符重合率 95.28%）。 |
| 表格单元格内脚注 | 表格单元格内的脚注引用尚未接入页面底部脚注区。 |
| 占位内容控件（`w:sdt`） | 带 `w:showingPlcHdr` 的控件按存储的 `sdtContent` run 渲染。在 `55966` 上，Word GUI 导出 PDF 时会在第二个控件（含 `<w:br/>` 且无 `PlaceholderText` 字符样式）内重复前一个控件的文本并丢掉换行，而不是绘制存储的第二行文本（1/1 页数一致，字符重合率 90.98%）。 |
| 表格列宽 | 固定列宽手工表（`zh-table`、`zh-table2`）竖向边框与 Word 偏差在 0.15 pt 以内；按兼容模式处理的 `tblInd` 与 `w:jc` 对齐使 `bug65649` 第 100 页边框偏差为 0.18–0.33 pt、居中表外框偏差不超过 0.12 pt。尚未实现按内容自适应列宽（`tblLayout="auto"`）：列宽取自 `tblGrid` 与 `tcW`，缺少 `tblGrid` 时在 `tblW`（或版心宽度）内等分。 |
| 页脚基线 | 带页眉页脚的参照样本中页脚基线距 Word 差 0.64–0.83 pt（距页顶 y 差值 Ream 减 Word：`zh-header` +0.64 pt、`zh-sections` +0.81 pt、`zh-first-even` −0.78 pt）；`zh-toc` 页脚相差 0.08–0.16 pt。 |
| 水印与页眉形状 | 直接跳过，不绘制。 |
| 双向文本与复杂整形 | 字符保持文档原顺序；阿拉伯文与印度文字母不做连写与重排。 |
| 跨页纵向合并单元格 | 跨页切片的 `vMerge` 按剩余空间排布，尚未使用专门的续页合并单元格布局。 |
| 过低页眉下方的正文起点 | 当节的上边距 `pgMar.top` 落在页眉垂直范围内时，Word 会把首行正文下推到页眉之下，Ream 则从 `pgMar.top` 起排（`zh-sections` 第 3 页，`pgMar.top` 40 pt、页眉基线 49.20 pt：Word 首行正文基线 67.22 pt，Ream 53.18 pt）。 |

## 参与贡献

构建配置、样本重新生成规范、编码约定（注释与 CLI 输出统一英文、禁用 `unsafe`）与 CI 检查项见 [CONTRIBUTING.md](../../CONTRIBUTING.md)。

安全问题报告流程见 [SECURITY.md](../../SECURITY.md)，社区行为规范见 [CODE_OF_CONDUCT.md](../../CODE_OF_CONDUCT.md)，已发布与未发布变更记录见 [CHANGELOG.md](../../CHANGELOG.md)。

每份手工 `.docx` 样本所隔离验证的行为索引见 [samples/README.md](../../samples/README.md)。

## 许可证

采用 MIT 或 Apache-2.0 双许可证，可任选其一。全文见： [LICENSE-MIT](../../LICENSE-MIT) · [LICENSE-APACHE](../../LICENSE-APACHE)<br>
Copyright (c) 2026 Tan Lei

## Star history

<div align="center">

[![Star history](https://api.star-history.com/svg?repos=tanlei888/ream&type=Date)](https://github.com/tanlei888/ream/stargazers)

</div>
