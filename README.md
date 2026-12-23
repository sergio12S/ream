# Ream

[![ci](https://github.com/tanlei888/ream/actions/workflows/ci.yml/badge.svg)](https://github.com/tanlei888/ream/actions/workflows/ci.yml)
[![license](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue.svg)](#许可)

把 `.docx` 渲染成 `.pdf` 的单二进制引擎。不依赖 Office、LibreOffice、Chromium、Skia 或 Typst，可执行文件控制在 2 MB 以内。

```
ream convert input.docx output.pdf
ream parse input.docx
ream --help
ream --version
```

`convert` 支持 `--font <path>`、`--size <pt>`、`--single`。默认字号 10.5 pt；字体按 `--font`、环境变量 `REAM_FONT`、平台候选路径（等线、微软雅黑、宋体、苹方、Noto Sans CJK、文泉驿）的顺序解析，候选都没命中时报错并提示指定 `--font`。

## 字体

默认按文档自身声明选择字体：解析 `styles.xml` 的 `rFonts`、`theme1.xml` 的 `fontScheme`（`latin` / `ea` / `font script="Hans"`），分别得到西文与东方字体名，再从系统字体目录按名解析。

- 名到文件走别名表（宋体、黑体、楷体、仿宋、微软雅黑、等线、Times、Arial、Calibri 等），未命中才惰性建目录索引，冷启动扫描约 6 ms。
- 一个 run 内的中文与西文可落在不同字体：按字符判定 CJK 范围后逐字选槽，缺字形时依次回落次选字体、默认字体。
- 行高取段内首字符字体的 `(ascender - descender + lineGap) / upem`，再乘 Word 的行高余量常数。
- 输出端每个字体一个 Type0 CID 字体，各自独立子集化；同一字体文件被多个名字引用时只加载一次。
- CFF 轮廓（Linux 的 Noto CJK、macOS 的苹方都是这种）没有 `glyf` 表，子集化时把三次曲线按 1/500 em 的容差转成二次曲线，输出统一为 TrueType；72 pt 字形放大无折线感。

`--single` 忽略文档字体，全部使用 `--font`，供与 Word 做同字体条件对照；不加该参数时文档声明字体优先。

## 构建

```
cargo build --release
```

产物在 `target/release/ream`（Windows 为 `ream.exe`）。发布档已开 `opt-level="z"`、LTO、`codegen-units=1`、`strip`、`panic=abort`，体积即上表。

用 PowerShell 时也可以走 `scripts/cargo.ps1`，它只负责补齐 rustup 位置再透传参数。项目路径含非 ASCII 字符的 Windows 机器需要把 `target-dir` 指到纯 ASCII 目录，否则 lld 链接失败；该配置写在本地 `.cargo/config.toml`，不入库。

## 指标

| 项 | 目标 | 当前 |
|---|---|---|
| 可执行文件 | ≤ 2 MB | 709,120 B |
| 引擎耗时（14 页中文，12,572 字形，1 字体） | ≤ 60 ms | 49.2 ms |
| 引擎耗时（1 页中西混排，291 字形，5 字体） | — | 34.5 ms |
| 引擎耗时（1 页双图，59 字形，3 字体） | — | 28.6 ms |
| 引擎耗时（2 页带页眉页脚，1,110 字形，1 字体） | — | 18.4 ms |
| 引擎耗时（1 页页眉含 logo，312 字形，1 字体） | — | 16.4 ms |
| 引擎耗时（1 页制表位，344 字形，1 字体） | — | 28.1 ms |
| 峰值常驻内存 | ≤ 30 MB | 23.5 MB |
| 输出体积（14 页中文，单字体） | ≤ 输入的 5 倍 + 120 KB | 65,505 B，输入 38,160 B |
| 分页一致率（对比 Word 导出，同字体） | ≥ 90% | 页重合 100%（12 份样本），字符同页 98.0%，语料 14/14 页数一致 |

引擎耗时只统计字体加载、解析、布局、子集化、写出五段，不含进程创建。字体加载按需索引，12 页中文 3 字体为 16.5 ms（扫描 7.1、读取 9.4），5 字体混排为 24.1 ms。本机进程冷启动 50–70 ms，受安全软件扫描影响，单列。

## 状态

结构化文档（`bug65649`，16 节、21 表、177 页）：转换 178 页，差 1 页；页底留白超过半页的页数 17，Word 16。

已完成：ZIP 容器、`document.xml`、`styles.xml` 继承链、`theme1.xml` 字体方案、`sectPr` 页面参数；文本度量、按字符选字体、按词断行（西文回退到最近空格或连接号，汉字逐字可断）、换行禁则、分页、段落对齐、段前段后间距、首行与左缩进、行距（倍数、固定值、最小值、同一样式相邻段落不加段前距）；表格（列宽、合并、垂直对齐、按单元格字号与 `tcMar` 计算行高、行跨页切片与跨页重复表头）；粗体、斜体、下划线与删除线；内联图片（JPEG 直嵌 `DCTDecode`、PNG 解到 8 位像素后重压缩、alpha 走 `SMask`、按 `wp:extent` 等比缩放并居中）；表格底纹（`shd` 填充）、单元格内边距（`tcMar`）、跨页重复表头（`tblHeader`）；页眉页脚（`headerReference`/`footerReference` 经 rels 关联，按 `w:type` 分 default/first/even 三槽，`titlePg` 换用首页、`evenAndOddHeaders` 换用偶数页，每页独立排版，多行按首行整体平移）与 `PAGE`/`NUMPAGES` 域（复杂域与 `fldSimple` 均支持，缓存值丢弃按实际页号重填）；图片按行内元素参与断行（`Run.image`，底贴基线，行高按图撑开），页眉页脚图片读部件自己的 `.rels`；制表位（`pPr/w:tabs` 的左右居中与小数点对齐、点横杠下划线中点四类前导符、`settings.xml` 的默认间距）；分节（`Doc.sections` 按 `sectPr` 切分，每节独立的页面参数与页眉页脚槽位，段内分节符换页、`continuous` 续排、横向页与节级页边距）；自研字体子集化（TrueType `glyf`，复合字形展开）；PDF 1.7 输出（对象表、xref、多 CID 字体、`ToUnicode`、`FlateDecode`）。

语义验证：128 份公开语料中 115 份正常文档全部转换成功，13 份畸形文件按预期报错；正文段落数与顶层表格数已与 python-docx 交叉核对；子集字体逐字形与源字体比对坐标一致；5 字体混排样本逐 span 核对字形落到预期字体。

分页基线：12 份手写样本页数全部一致、页重合 100%、字符同页 98.0%；页数一致语料 14/14；`bug65649` 178 页对 177 页。行高只由字体度量与 `w:spacing` 决定：单倍行距等于 hhea 的 1.1499 em（Times）或 1.298 倍的 CJK 度量乘以字号，`auto` 是单倍的倍数，`atLeast` 取磅值与单倍的较大者，`exact` 直取磅值；`docGrid` 的 `linePitch` 取 240/360/420 twips 时 Word 行高完全相同，据此不让网格参与行高；`1.298` 行高系数只对含汉字的字体成立。逐行基线恒定偏移 0.8–2.7 pt；页眉页脚部件按 `w:type` 分槽，`titlePg` 决定首页是否换用 first、`evenAndOddHeaders` 决定偶数页是否换用 even；页眉页脚基线与 Word 差 0.2 pt、0.1 pt（zh-header）与 2.6 pt、1.5 pt（zh-first-even，正文字体槽行高代入页眉页脚所致）；制表位每行首字 x 与末字 x 均在 0.2 pt 内；`zh-sections` 三节五页页数一致、每页行数 25/5/18/23/11 与 Word 全同、行距差 0.03 pt；表格行高按单元格字号与 `tcMar` 计算，表格内外行距逐组相同（`zh-sizetbl` 五组字号）。

表格行在页尾按剩余空间切开续排，只有 `trHeight` 为 `exact` 的行整行搬到下一页。`bug65649` 因此从 188 页降到 178 页，页底留白超过半页的页数从 61 降到 17（Word 16）。

未实现：页眉页脚中的水印与形状、中西文间距、浮动图片与文字环绕、EMF/WMF/GIF 图片、表格内图片。

Word 实际使用的字体可能与文档声明不一致（本机 zh-10p 声明宋体、Word 实际用微软雅黑），此时按文档字体渲染页数必然不同，对照须固定同一字体。

## 仓库结构

| 路径 | 内容 |
|---|---|
| `crates/ream-core` | 引擎：ZIP 容器、OOXML 解析、版面计算、字形子集化、PDF 写出 |
| `crates/ream-cli` | `ream` 命令行前端 |
| `samples/manual` | 手写样本及 Word 导出的对照 PDF，随仓库分发 |
| `samples/corpus` | Apache POI 的 docx 公开语料，`python scripts/fetch-corpus.py` 按清单拉取，不入库 |
| `scripts` | 回归、对照与诊断脚本 |
| `docs` | 可行性基线、逐轮实测记录与设计说明 |

## 许可

MIT OR Apache-2.0 双协议，任选其一。全文见 `LICENSE-MIT` 与 `LICENSE-APACHE`。
