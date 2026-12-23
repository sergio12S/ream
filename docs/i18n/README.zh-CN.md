<div align="center">

<img src="../assets/logo.svg" width="112" alt="Ream logo">

# Ream

**在单一原生二进制内完成确定性的 `.docx` → `.pdf` 转换。**

纯 Rust 排版引擎、TrueType/CFF 子集化器与 PDF 1.7 写出器，不依赖 Office、LibreOffice 或浏览器运行时。

[![CI](https://github.com/tanlei888/ream/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/tanlei888/ream/actions/workflows/ci.yml) [![License: MIT OR Apache-2.0](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue)](../../LICENSE-MIT) [![Binary size](https://img.shields.io/badge/binary-751%20KiB-blue)](#实测数据) [![Rust](https://img.shields.io/badge/rust-stable%20%C2%B7%20edition%202021-orange?logo=rust)](https://www.rust-lang.org/) [![Unsafe code](https://img.shields.io/badge/unsafe-forbidden-success)](../../Cargo.toml)

[English](../../README.md) | **简体中文** | [繁體中文](README.zh-TW.md) | [日本語](README.ja.md) | [한국어](README.ko.md)<br>
[Español](README.es.md) | [Français](README.fr.md) | [Deutsch](README.de.md) | [Русский](README.ru.md) | [Português (BR)](README.pt-BR.md)

[功能范围](#功能范围) · [架构](#架构) · [快速开始](#快速开始) · [实测数据](#实测数据) · [分页模型](#分页模型) · [已知差异](#已知差异)

</div>

---

Ream 以 **769,024 B（751 KiB）** 的剥离发布二进制将 `.docx` 渲染为 PDF 1.7。排版、断行、字体解析、子集化与 PDF 写出全部位于 `ream-core` 内，仅直接依赖 **4 个 crate**（仅开启 deflate 的 `zip`、`quick-xml`、`ttf-parser`、`miniz_oxide`），常规依赖树合计 `16` 个 crate。整个 workspace 设置 `unsafe_code = "forbid"`，在输入与字体文件相同时重复转换可得到字节完全一致的 PDF。

![Word vs Ream on page 1 of zh-10p](../assets/preview-word-vs-ream.png)

左：Word `ExportAsFixedFormat` 导出的参照 PDF。右：不传 `--font`、使用默认字体解析的 Ream 发布二进制。两页的非空白字符完全一致，`zh-10p` 全部 14 页页数一致。

## 功能范围

| 范围 | 支持内容 |
|---|---|
| 文档结构 | 多节文档，每节独立的页面尺寸、页边距与方向（`sectPr`）；`docDefaults` 以及沿 `basedOn` 继承的段落、字符与表格样式。 |
| 字符样式 | 拉丁、中日韩与多文字混排下的字号、颜色、粗体、斜体、下划线与删除线。 |
| 文字排印与文字系统 | 按字符分槽选择中西文字体、`rFonts` 与 `theme1.xml` `fontScheme`（含 `themeFontLang` 脚本字体）、东亚避头尾禁则、`autoSpaceDE`/`autoSpaceDN` 的 1/4 em 中西文间距。 |
| 表格 | `tblStyle` 与默认表格样式继承、`gridSpan`、`vMerge`、逐边 `tcBorders`（含 `nil`）、`tcMar`/`tblCellMar`、单元格底纹、`trHeight`（`atLeast`/`exact`）、`cantSplit` 与 `tblHeader` 跨页重复表头。 |
| 间距与分页 | `w:spacing` 的 `auto`/`atLeast`/`exact`、`docGrid`（`type="lines"`）网格吸附、孤行控制、相邻段落 `max(after, before)` 间距、左/中/右/两端对齐、制表位与点前导。 |
| 页眉页脚与域 | 默认、首页、奇偶页页眉页脚（`titlePg`、`evenAndOddHeaders`），排在引用页底部的脚注，以及 `PAGE`、`NUMPAGES`、`PAGEREF` 域。 |
| 图像 | JPEG 不经解码直接以 DCTDecode 嵌入；8 位非隔行 PNG（RGB/RGBA）解码后嵌入。 |
| PDF 输出 | PDF 1.7，每个嵌入字体对应一个带 `glyf` 子集的 Type0 CID 字体（CFF 轮廓转换为 TrueType 二次曲线），FlateDecode 流。 |

**明确不支持的范围：** VBA 宏、加密文档包、修订标记原样渲染、OMML 数学公式排版、浮动形状与文字环绕、EMF/WMF/GIF 图像、双向文本重排以及阿拉伯文/印度文复杂整形。

`w:hyperlink` 会在文字矩形上生成 URI 链接注释；锚点链接（`w:anchor` 与目录书签）链接到书签所在的页面。

## 架构

转换沿 `ream-core/src` 内一条直线流水线推进，字体加载由 `lib.rs` 统一编排，排版过程不调用任何操作系统图形接口。

![Ream conversion pipeline](../assets/architecture.svg)

| 模块 | 职责 |
|---|---|
| `container.rs` · `xml.rs` | 通过 `zip`（仅 deflate 特性）读取 ZIP 条目，基于 `quick-xml` 的 XML 遍历辅助函数。 |
| `doc.rs` | 将正文、表格、页眉页脚与脚注 XML 解析为 run、段落、行与节结构。 |
| `styles.rs` · `theme.rs` | 样式层叠（`basedOn` 链、`docDefaults`、`tblStyle`）与 `theme1.xml` 按脚本选定的字体方案解析。 |
| `model.rs` | 解析器、排版引擎与 PDF 写出器共享的内存文档结构。 |
| `font.rs` | 别名表、按需构建的字体目录索引、`rFonts` 回退、`themeFontLang` 脚本查询，以及各字体面的度量（`em_height`、`ascent`、`descender`、`line_gap`）。 |
| `layout.rs` | 断行、避头尾禁则、网格吸附、行距与两端对齐、分页、表格、脚注、制表位、前导符与基线定位。 |
| `subset.rs` | TrueType `glyf` 子集化与误差 1/500 em 的 CFF 三次曲线转二次曲线，输出纯 TrueType 轮廓。 |
| `image.rs` · `pdf.rs` | JPEG/PNG 探测与解码、PDF 1.7 对象图、内容流、Type0 CID 字体嵌入与链接注释。 |

### 设计不变量

- **按需两遍排版**：先跑一遍排版收集书签页码，仅在存在 `PAGEREF` 引用时才执行第二遍排版。
- **确定性迭代顺序**：字体名、字符集与已用字形 ID 均经 `BTreeSet`/`BTreeMap` 排序；18/18 手工样本连续两次转换的 PDF SHA-256 完全一致。
- **精简可审计的依赖面**： 4 个直接依赖 crate；`zip` 关闭 `default-features` 且仅开启 `deflate`；全 workspace 禁用 `unsafe_code`。

## 快速开始

### 构建

需要 Rust stable（edition 2021）。在仓库根目录执行：

```sh
cargo build --release
# target/release/ream (.exe on Windows)
```

发布配置启用 `opt-level="z"`、LTO、`codegen-units=1`、`strip` 与 `panic="abort"`，产物为 769,024 B。`scripts/cargo.ps1` 用于在未继承 `RUSTUP_HOME` 的 shell 中恢复 rustup 环境并转发参数。Windows 下若项目路径包含非 ASCII 字符会导致 lld 链接失败，可在未跟踪的 `.cargo/config.toml` 中将 `target-dir` 指向纯 ASCII 目录。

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

平台候选顺序：Windows 为 DengXian / Microsoft YaHei / SimSun / SimHei，macOS 为 PingFang / Hiragino Sans GB，Linux 为 Noto Sans CJK / WenQuanYi。`parse` 仅输出结构统计（段落、表格、run、字符数、字体名、字号、颜色），不写出 PDF。

两个子命令都会打印一行包含输出规模与各阶段毫秒耗时的统计信息（下方为一次真实运行，原单行统计输出为便于阅读在此折行，中位数见实测数据）：

```text
$ ream convert samples/manual/zh-10p.docx out.pdf
pages=14 lines=392 glyphs=12572 tables=0 skippedTables=0 images=0 skippedImages=0 fonts=4
  font=69660 bytes pdf=85554 bytes  load=105.3ms(scan=6.1,read=99.2) parse=14.4ms layout=7.4ms
  subset=2.2ms write=22.5ms total=154.5ms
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
| 剥离后的发布二进制 | 769,024 B (751.0 KiB) | `opt-level="z"` 标准发布配置（`cargo build --release`） |
| 常规依赖 crate 数 | 4 / 16 | `cargo tree -p ream-core --edges normal` 统计（直接依赖 / 总数） |
| 峰值常驻内存（`zh-10p`） | 53.4 MB | 默认字体下运行 14 次，通过 `GetProcessMemoryInfo` 读取的最大 `PeakWorkingSetSize` |
| 进程墙钟耗时（18 份手工样本） | 57.8–184.4 ms | 每份样本跑 10 次取中位数，含进程创建与退出 |
| 产物 `pdf` / 源 `docx` 字节比（中位数 / 总体） | 0.48 / 0.60 | 115 份成功转换的语料文档（单份比值最大 4.80） |

### 分阶段耗时

| 样本 | 页数 / 字形数 | 字体加载(读盘) ms | 解析 ms | 排版 ms | 子集化 ms | 写出 ms | 总计 ms |
|---|---|---|---|---|---|---|---|
| `zh-10p` | 14 / 12,572 | 106.8 (100.2) | 12.9 | 6.55 | 2.4 | 22.2 | **156.1** |
| `zh-toc` | 7 / 5,600 | 22.9 (16.9) | 3.1 | 2.8 | 0.7 | 5.5 | **39.2** |
| `zh-sections` | 5 / 2,349 | 113.2 (106.3) | 14.3 | 0.95 | 0.4 | 3.4 | **134.7** |
| `zh-table` | 2 / 1,067 | 108.8 (102.5) | 12.6 | 0.9 | 0.8 | 3.6 | **129.5** |
| `zh-sample` | 1 / 898 | 17.1 (10.6) | 0.6 | 0.3 | 2.9 | 9.2 | **33.2** |

Windows 默认字体解析（不传 `--font`）下预热 4 次后取 10 次中位数。字体加载时间主要来自从磁盘读取 TTF/TTC 合集（括号内为其中纯读盘耗时）；14 页的 `zh-10p` 纯排版耗时仅 6.55 ms。

### Word 一致性与语料鲁棒性

| 测试集 | 结果 |
|---|---|
| 手工回归集（18 份带 Word 参照 PDF 的样本） | 页数 **18/18** 与 Word 一致；逐页非空白字符多重集平均重合率 **99.86%**（17/18 为 100.00%，`zh-table` 为 97.53%） |
| 公开语料集（128 份 Apache POI / ClusterFuzz 文件） | **115** 份生成有效 PDF（`pdf-fail=0`）；**13** 份畸形压缩包在 ZIP EOCD/CDFH 解析阶段被拒绝；**0** 次 panic；引擎平均内部耗时 **51.8 ms**（3 次热缓存运行中位数） |
| 带 Word 参照 PDF 的语料子集（15 份） | 页数 **15/15** 与 Word 一致 |
| `bug65649`（16 节、21 张表） | 总页数 **177** 与 Word 一致；第 6 节标题落在第 87 页（Word 在第 88 页） |
| 输出确定性（PDF 的 SHA-256） | 连续两次运行 **18/18** 字节完全一致 |

![Detail crops](../assets/detail-crops.png)

### 复现方式

```sh
cargo build --release
python scripts/paginate-compare.py samples/manual --ref samples/word-ref/manual
cargo test --release
cargo clippy --release --all-targets -- -D warnings
```

`paginate-compare.py` 以逐页非空白字符多重集（Sørensen–Dice）对照仓库内已跟踪的 `samples/word-ref/manual/` PDF；未设置 `REAM_EXE` 时默认查找 `target/release/ream`。本机上默认字体解析与 `--font C:\Windows\Fonts\msyh.ttc` 结果相同（18/18 页数一致、平均重合率 99.86%）。公开语料不入库，先用 `python scripts/fetch-corpus.py` 拉取，再运行 `python scripts/corpus-convert.py`（同样读取 `REAM_EXE`）即可复现语料行。每份样本的覆盖点见 `samples/README.md`。

## 字体

字体按字符逐个解析，而不是整份文档或整个 run 共用一个字体。

1. **文档声明**：run 上的 `w:rFonts`，沿 `rStyle`/`pStyle` 链和 `docDefaults` 继承，再回退到 `theme1.xml` `fontScheme`（`latin`、`ea` 与 `<a:font script="Hans|Hant|Jpan|Hang">`）。
2. **主题脚本语言**：当 `a:ea` 为空时，按 `w:themeFontLang` 的 `w:eastAsia` 选取 `<a:font script="...">`（`ja` → `Jpan`，`ko` → `Hang`，`zh-TW`/`zh-HK`/`zh-MO` → `Hant`，`zh` → `Hans`）；只有中文回退才使用 `Hans`。
3. **字体名映射文件**：先查中英文别名表（`宋体`、`微软雅黑`、`ＭＳ 明朝`、Times、Arial、Calibri 等），再查按需构建的系统字体目录索引（首次扫描约 6 ms）。
4. **字形覆盖回退**：所选字体缺字形时回退到次字体，汉字再回退微软雅黑与宋体（未安装 `MS Mincho` 时回退 `MS Gothic`），其余文字系统按需加载对应字体（谚文、泰文、天城文、希伯来文、阿拉伯文、符号）。

- 同一 run 内的汉字与拉丁字母/数字可使用不同字体面并各自计入度量；只声明西文字体的汉字 run 使用平台汉字字体绘制，并按该字体度量决定行高。
- 汉字与拉丁字母/数字相邻时按 `autoSpaceDE` 与 `autoSpaceDN` 两侧各插入四分之一全角间距，段落可关闭该行为。
- CJK 字体面的单倍行高不计 `lineGap`（`base_lh = em_height × 1.298`）；西文字体面使用 `em_height + line_gap`（Times 约为 `1.15` em）。
- CFF 轮廓字体（Linux 的 Noto CJK、macOS 的 PingFang）没有 `glyf` 表；子集化时把三次曲线按 1/500 em 误差转换为二次曲线，嵌入结果保持纯 TrueType，高倍放大依然平滑。
- 同一字体文件被多个名字引用时只加载一次；每个已加载字体面作为一个 Type0 CID 字体嵌入，仅包含实际用到的字形。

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
- **分页控制**：孤行控制保证跨页两侧各至少保留两行。同页相邻段落间距取 `max(prev.after, next.before)`；段落自然流入新页时丢弃 `before`，分页处清空延迟结算的 `after`。
- **表格跨页**：页底剩余空间不足时按行切分，除非行设了 `cantSplit` 或 `exact` `trHeight`（此类行整体移到下一页，除非行高超过整页）。开头连续的 `tblHeader` 行在每页重复。`tblStyle` 的 `pPr` 行距覆盖 `docDefaults`，段落自身或其 `pStyle` 设置 `w:line` 时优先。
- **前导符与基线**：`w:leader="dot"` 在锚定于页原点 `x=0` 的网格上取点，步距为 `round(advance × 20) / 20` pt，每个点的末端不超过目标位置。表格单元格内每行基线位于行盒顶部下方 `max((font_lh + ascent − descent) / 2, ascent)` 处。

## 已知差异

| 范围 | 现状 |
|---|---|
| `bug65649` 章节落页 | 总页数与 Word 一致（177 页），但第 6 节标题落在第 87 页而非 Word 的第 88 页。 |
| 表格单元格内脚注 | 单元格内的脚注引用尚未接入页面底部脚注区；`bug65649` 中 6 条脚注有 5 条与 Word 同页。 |
| 表格纵向位置（`zh-table`） | 行距与 Word 接近（18.49 对 18.48 pt），第 1 页字符重合率 98.09%，但前行累计约 0.5 pt 行高微差使标注为 `行24` 的一行跨页到下一页（整份平均重合率 97.53%）。 |
| 表格列宽 | 部分表格的解析列宽与 Word 相差 1–10 pt。 |
| 页眉基线 | 页眉基线比 Word 低 0.2–2.6 pt。 |
| 水印与页眉形状 | 直接跳过，不绘制。 |
| 双向文本与复杂整形 | 字符保持文档原顺序；阿拉伯文与印度文字母不做连写与重排。 |
| 跨页纵向合并单元格 | 跨页切片的 `vMerge` 按剩余空间排布，尚未使用专门的续页合并单元格布局。 |

## 仓库结构

| 路径 | 内容 |
|---|---|
| `crates/ream-core` | 转换引擎：ZIP/XML 解析、样式与主题模型、字体、排版、子集化与 PDF 写出器。 |
| `crates/ream-cli` | `ream` 命令行前端（`convert`、`parse`）。 |
| `samples/manual` | 手工 `.docx` 样本（顶层与 `latin/`），`src/` 内附 `zh-sample` 的 XML 包源文件。 |
| `samples/word-ref/manual` | 手工样本对应的 Word 参照 PDF（已入库，无 Word 环境也可运行一致性对比）。 |
| `samples/README.md` | 手工样本索引、各自验证的行为与语料构成说明。 |
| `samples/corpus` | Apache POI 公开语料（不入库；由 `python scripts/fetch-corpus.py` 按 `samples/corpus.txt` 拉取）。 |
| `scripts` | 语料下载与转换验证、页面重合度对比、Word PDF 导出及 `cargo` 包装脚本。 |
| `docs/assets` | README 内嵌的 SVG 图和与 Word 对照的渲染图。 |
| `docs/i18n` | README 译本以及政策文档和更新记录的简体中文镜像。 |
| `.github/workflows` | `ci.yml`：格式检查、Clippy、发布模式测试、构建及 2 MB 二进制体积检查。 |

## 参与贡献

请先阅读 [CONTRIBUTING.md](../../CONTRIBUTING.md) 了解构建配置、新增手工样本流程、编码规范（注释与 CLI 输出统一英文、禁用 `unsafe`）与 CI 检查项。

安全问题报告流程见 [SECURITY.md](../../SECURITY.md)，社区行为规范见 [CODE_OF_CONDUCT.md](../../CODE_OF_CONDUCT.md)，版本与未发布变更记录见 [CHANGELOG.md](../../CHANGELOG.md)。

各手工样本分别验证的行为索引见 [samples/README.md](../../samples/README.md)。

## 许可证

采用 MIT 或 Apache-2.0 双许可证，可任选其一。全文见： [LICENSE-MIT](../../LICENSE-MIT) · [LICENSE-APACHE](../../LICENSE-APACHE)<br>
Copyright (c) 2026 Tan Lei

## Star history

<div align="center">

[![Star history](https://api.star-history.com/svg?repos=tanlei888/ream&type=Date)](https://github.com/tanlei888/ream/stargazers)

</div>
