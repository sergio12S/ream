[English](../../README.md) | **简体中文** | [繁體中文](README.zh-TW.md) | [日本語](README.ja.md) | [한국어](README.ko.md) | [Español](README.es.md) | [Français](README.fr.md) | [Deutsch](README.de.md) | [Русский](README.ru.md) | [Português (BR)](README.pt-BR.md)

<div align="center">

# Ream

**单个二进制文件完成 `.docx` → `.pdf` 的确定性转换。**

不依赖 Office、LibreOffice、Chromium、Skia 或 Typst。

[![CI](https://github.com/tanlei888/ream/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/tanlei888/ream/actions/workflows/ci.yml)
[![License](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue.svg)](#许可)
[![Rust](https://img.shields.io/badge/rust-stable%20%C2%B7%20edition%202021-dea584.svg)](https://doc.rust-lang.org/edition-guide/rust-2021/)
[![Platforms](https://img.shields.io/badge/platforms-Windows%20%7C%20macOS%20%7C%20Linux-lightgrey.svg)](#构建)
[![Runtime dependencies](https://img.shields.io/badge/runtime%20dependencies-none-brightgreen.svg)](#构建)
[![Binary](https://img.shields.io/badge/binary-724%20KB-success.svg)](#实测)
[![Translations](https://img.shields.io/badge/translations-10-blueviolet.svg)](#多语言版本)

[目录](#目录) · [构建](#构建) · [用法](#用法) · [字体](#字体) · [实测](#实测) · [已知差距](#已知差距) · [参与](#参与)

</div>

---

Ream 用单个静态二进制把 `.docx` 渲染为 PDF。它自带 ZIP 读取、OOXML 解析、断行、TrueType 子集化和 PDF 写出，宿主机不需要安装 Office、LibreOffice、Chromium、Skia 或 Typst，发布二进制保持在 2 MB 以内。

## 目录

- [适用范围](#适用范围)
- [构建](#构建)
- [用法](#用法)
- [字体](#字体)
- [实测](#实测)
- [分页规则](#分页规则)
- [已知差距](#已知差距)
- [仓库结构](#仓库结构)
- [多语言版本](#多语言版本)
- [参与](#参与)
- [许可](#许可)
- [星标历史](#星标历史)
## 适用范围

| 处理 | 输出 |
|---|---|
| Word、LibreOffice 或其他 OOXML 工具写出的 `.docx` 包 | PDF 1.7，每个实际使用的字面一份 CID 字体，嵌入字形子集 |
| 含分节、表格、页眉页脚、可达数百页的文档 | 文字、边框、底纹、内联图片、页眉页脚、页码域 |

明确不做：VBA、加密包、修订标记原样呈现、`OMML` 公式出图、浮动形状与文字环绕、EMF/WMF/GIF 图片。

`w:hyperlink` 的超链接输出为覆盖同一段文字的链接注释。

## 构建

```
cargo build --release
```

产物位于 `target/release/ream`（Windows 为 `ream.exe`）。release 配置启用 `opt-level="z"`、LTO、`codegen-units=1`、`strip` 与 `panic=abort`，当前体积为 741,888 B。

Rust stable、edition 2021。`scripts/cargo.ps1` 会补回 rustup 位置并转发参数，供未继承工具链环境的 shell 使用。Windows 上项目路径含非 ASCII 字符时，须把 `target-dir` 指向纯 ASCII 路径，否则 lld 链接失败；该设置写在本机 `.cargo/config.toml`，不入库。

## 用法

```
ream convert input.docx output.pdf
ream parse input.docx
ream --help
ream --version
```

`convert` 支持：

| 选项 | 含义 |
|---|---|
| `--font <path>` | 字体文件（`.ttf`、`.ttc`、`.otf`）。默认取平台候选，其次读 `REAM_FONT` |
| `--size <pt>` | 文档未声明字号时使用的字号；10.5 pt |
| `--single` | 全部字符共用一个字体，用于与 Word 做字形级对照 |

`parse` 只统计结构，不写 PDF。两个命令都输出一行统计：页数、行数、字形数、表格数、图片数、字体数、字节数与各阶段耗时。

## 字体

字体名取自文档：先查 `styles.xml` 的 `rFonts`，再查 `theme1.xml` 的 `fontScheme`（`latin`、`ea`、`script="Hans"`）。解析顺序是中文字体别名表（SimSun、SimHei、KaiTi、FangSong、微软雅黑、等线、Times、Arial、Calibri），随后是按需建立的字体目录索引，冷启动约 6 ms。

- 同一 run 内的中文与拉丁字符可分别取用不同字面：逐字符分类后各自占槽，缺字形时回落到次级字体，再回落到默认字体。
- 所选字体画不出的字符，按书写系统回落到系统字体（韩文、泰文、天城文、希伯来文、阿拉伯文、符号），按需加载。从右到左与连写文字保持文档中的字符顺序，不做重排与字形结合。
- 中文与西文自动间距按 `autoSpaceDE` 与 `autoSpaceDN` 处理：汉字与拉丁字母、数字相邻处各留 0.25 em，段落可单独关闭。
- 主题未指定东亚字体时，`script="Hans"` 只对中文生效；`w:lang` 为其他语言时取渲染器默认字面，与 Word 一致。
- 行高只用上伸与下伸，`lineGap` 不计入；声明了该值的字面（宋体、Times）不会因此变高。
- 只声明西文字面的 run 里若含汉字，汉字按平台汉字字面绘制，行高也由该字面决定。
- 行高为首字符字体的 `(ascender - descender) / upem`，乘以 Word 的余量常数。
- CFF 轮廓（Linux 的 Noto CJK、macOS 的苹方）没有 `glyf` 表。子集化按 1/500 em 容差把三次曲线转为二次并输出 TrueType，72 pt 字形放大后仍是平滑曲线。
- 同一字体文件被多个字体名引用时只加载一次；每个字面生成一份 Type0 CID 字体及其子集。

## 实测

| 项目 | 目标 | 当前 |
|---|---|---|
| 发布二进制 | ≤ 2 MB | 741,888 B |
| 14 页、12,572 字形、1 种字体 | ≤ 60 ms | 40.0 ms |
| 1 页、291 字形、5 种字体 | — | 34.5 ms |
| 1 页、两张图片、59 字形 | — | 28.6 ms |
| 2 页含页眉页脚、1,110 字形 | — | 18.4 ms |
| 1 页、页眉 logo、312 字形 | — | 16.4 ms |
| 1 页、制表位、344 字形 | — | 28.1 ms |
| 峰值常驻内存 | ≤ 30 MB | 23.5 MB |
| 输出，14 页中文、单一字面 | ≤ 5× 输入 + 120 KB | 65,505 B / 输入 38,160 B |
| 与 Word 导出比对页数，同字体 | 一致率 ≥ 90 % | 18/18 样本，页重合 99 %，字符同页 99.3 % |
| 语料，128 份公开文档 | — | 115 份转换成功，13 份按畸形拒绝，均值 55.5 ms |

耗时含字体加载、解析、排版、子集化与写出，不含进程创建。冷启动在开发机上为 50–70 ms，主要花在安全软件扫描二进制上，单独统计。

## 分页规则

行高只由字体度量与 `w:spacing` 决定。

| 规则 | 取值 |
|---|---|
| 单倍 | Times 类度量为 1.1499 em，含汉字字面为 1.298 × 度量，均为字号倍数 |
| 多倍（`auto`） | 单倍行距 × 倍数 |
| 最小值（`atLeast`） | 磅值与单倍行距取较大者 |
| 固定值（`exact`） | 即该磅值 |

`docGrid` 的 `type="lines"` 把单倍行距向上取整到 `linePitch` 的整数倍。倍距在两条线之间取值：整格乘以倍率，或倍率后的行高再向上取整，Word 取较小者。与 Word 实测：11 pt 宋体在 18 pt 网格下单行 18 pt，1.5 倍 27 pt，双倍 36 pt；10.5 pt 微软雅黑在 15.55 pt 网格下三种倍率都是两格 31.1 pt。`exact` 与 `atLeast` 覆盖网格。

每一行按行内最高的字体取行高，同一段中纯西文行比中日韩行更矮。孤行控制保证段落跨页时两侧各留两行。

表格行按页底剩余空间切片；`trHeight` 为 `exact` 或带 `cantSplit` 的行整行搬页，行高超过整页时仍切片。

## 已知差距

| 范围 | 状态 |
|---|---|
| `bug65649`（16 节、21 表、177 页） | 174 页，少 3 页 |
| `cantSplit` | 整行搬页；语料中含 5 个此类行 |
| 表格行高 | 计入内侧横线，行距 15.92 pt，Word 为 15.94 pt |
| 表格列宽 | 与 Word 解析宽度差 1–10 pt |
| 页眉基线 | 比 Word 低 0.2–2.6 pt |
| 页眉中的水印、形状 | 跳过 |
| 拉丁与中文间自动间距 | 未实现 |
| 双向文本、复杂字形 | 字符保持文档给出的顺序；阿拉伯文与印度诸文不做连写与重排 |
| 目录页文字 | `zh-toc` 与 Word 逐页对齐，八条页码与跳转目标一致；点线每行仍差一个字形 |

Word 可能使用文档未声明的字面（开发机上 `zh-10p` 声明宋体，Word 实际用微软雅黑）；字面不同必然改变页数，因此比对时固定同一字体。

## 仓库结构

| 路径 | 内容 |
|---|---|
| `crates/ream-core` | ZIP 容器、OOXML 解析、排版、子集化、PDF 写出 |
| `crates/ream-cli` | `ream` 命令行前端 |
| `samples/manual` | 手写样本及其 Word 参照 PDF |
| `samples/corpus` | 公开 Apache POI 语料，由 `python scripts/fetch-corpus.py` 拉取，不入库 |
| `scripts` | 回归、比对与诊断脚本 |
| `docs` | 可行性基线、每轮实测记录、设计说明 |
| `docs/i18n` | README 与政策文档的各语言译本 |
| `docs/evidence` | 实测引用的渲染图 |

## 多语言版本

| 语言 | 文件 |
|---|---|
| English | `README.md` |
| 简体中文 | `docs/i18n/README.zh-CN.md` |
| 繁體中文 | `docs/i18n/README.zh-TW.md` |
| 日本語 | `docs/i18n/README.ja.md` |
| 한국어 | `docs/i18n/README.ko.md` |
| Español | `docs/i18n/README.es.md` |
| Français | `docs/i18n/README.fr.md` |
| Deutsch | `docs/i18n/README.de.md` |
| Русский | `docs/i18n/README.ru.md` |
| Português (BR) | `docs/i18n/README.pt-BR.md` |

README 各语言版本与英文同步维护。`CONTRIBUTING.md`、`CHANGELOG.md`、`SECURITY.md` 仅有英文与简体中文，需要其他语言可提 issue。

## 参与

见 [CONTRIBUTING.md](../../CONTRIBUTING.md)。安全问题按 [SECURITY.md](../../SECURITY.md) 提交。变更记录见 [CHANGELOG.md](../../CHANGELOG.md)。

## 许可

MIT OR Apache-2.0，二者任选。全文见 `LICENSE-MIT` 与 `LICENSE-APACHE`。

## 星标历史

[![星标历史](https://api.star-history.com/svg?repos=tanlei888/ream&type=Date)](https://star-history.com/#tanlei888/ream&Date)

曲线由 [star-history.com](https://star-history.com/#tanlei888/ream&Date) 依据 GitHub 星标数据绘制，实时更新，仓库内无需存图。`docs/assets/star-history.svg` 是离线副本，由 `.github/workflows/star-history.yml` 每周刷新，供访问不到该服务的读者使用。仓库为私有时服务读不到数据，曲线为空；公开后开始有曲线。
