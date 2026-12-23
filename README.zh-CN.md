# Ream

[English](README.md) | **简体中文**

[![CI](https://github.com/tanlei888/ream/actions/workflows/ci.yml/badge.svg)](https://github.com/tanlei888/ream/actions/workflows/ci.yml)
[![License](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue.svg)](#许可)

Ream 把 `.docx` 渲染成 PDF，全部在一个静态二进制内完成。ZIP 读取、OOXML 解析、断行、TrueType 子集化与 PDF 写出均为自研实现，宿主不需要安装 Office、LibreOffice、Chromium、Skia 或 Typst，发布体积保持在 2 MB 以内。

## 范围

| 处理 | 输出 |
|---|---|
| Word、LibreOffice 等 OOXML 工具写出的 `.docx` 包 | PDF 1.7，每个实际使用的字面一套 CID 字体，字形子集内嵌 |
| 含分节、表格、页眉页脚的数百页文档 | 文字、框线、底纹、行内图片、页眉页脚、页码域 |

明确不做：VBA、加密包、按原样呈现修订标记、`OMML` 公式输出为图形、浮动图形与文字环绕、EMF/WMF/GIF 图片。

## 构建

```
cargo build --release
```

产物在 `target/release/ream`（Windows 为 `ream.exe`）。发布档开启 `opt-level="z"`、LTO、`codegen-units=1`、`strip` 与 `panic=abort`，体积 709,120 B。

Rust 稳定版，edition 2021。`scripts/cargo.ps1` 补齐 rustup 位置后透传参数，供未继承工具链环境的 shell 使用。项目路径含非 ASCII 字符的 Windows 机器须把 `target-dir` 指到 ASCII 路径，否则 lld 链接失败；该配置写在本地 `.cargo/config.toml`，不入库。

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
| `--font <path>` | 字体文件（`.ttf`、`.ttc`、`.otf`），缺省按平台候选路径查找，其次读 `REAM_FONT` |
| `--size <pt>` | 文档未声明字号时使用的值，10.5 pt |
| `--single` | 全部字符使用同一字体，用于与 Word 做字形级对照 |

`parse` 只输出结构统计，不写 PDF。两个子命令都会打印一行统计：页数、行数、字形数、表格数、图片数、字体数、字节数与分段耗时。

## 字体

字体名取自文档：先读 `styles.xml` 的 `rFonts`，再读 `theme1.xml` 的 `fontScheme`（`latin`、`ea`、`script="Hans"`）。解析顺序为中文字体别名表（宋体、黑体、楷体、仿宋、微软雅黑、等线、Times、Arial、Calibri），未命中时才惰性建立目录索引，冷启动扫描约 6 ms。

- 一个 run 内的中文与西文可落在不同字面：按字符判定后逐字选槽，缺字形时依次回落到次选字体与默认字体。
- 行高取段内首字符字体的 `(ascender - descender + lineGap) / upem`，再乘 Word 的行高余量常数。
- CFF 轮廓（Linux 的 Noto CJK、macOS 的苹方）没有 `glyf` 表。子集化把三次曲线按 1/500 em 的容差转成二次曲线并输出 TrueType，72 pt 字形放大后无折线感。
- 同一字体文件被多个名字引用时只加载一次；每个字面输出一套 Type0 CID 字体，各自子集化。

## 实测

| 项 | 目标 | 当前 |
|---|---|---|
| 发布体积 | ≤ 2 MB | 709,120 B |
| 14 页中文，12,572 字形，1 字体 | ≤ 60 ms | 49.2 ms |
| 1 页，291 字形，5 字体 | — | 34.5 ms |
| 1 页，双图，59 字形 | — | 28.6 ms |
| 2 页带页眉页脚，1,110 字形 | — | 18.4 ms |
| 1 页页眉含 logo，312 字形 | — | 16.4 ms |
| 1 页制表位，344 字形 | — | 28.1 ms |
| 峰值常驻内存 | ≤ 30 MB | 23.5 MB |
| 输出体积，14 页中文，单字面 | ≤ 输入的 5 倍 + 120 KB | 65,505 B，输入 38,160 B |
| 页数与 Word 导出一致，同字体 | ≥ 90% | 12/12 样本页数一致，页重合 100%，字符同页 98.0% |
| 128 份公开语料 | — | 115 份转换成功，13 份畸形文件按预期报错，均值 47.5 ms |

耗时只统计字体加载、解析、布局、子集化、写出五段，不含进程创建。本机冷启动 50–70 ms，主要受安全软件扫描影响，单列。

## 分页规则

行高只由字体度量与 `w:spacing` 决定。

| 规则 | 取值 |
|---|---|
| 单倍 | Times 类度量 1.1499 em，中日韩度量 1.298 倍，均乘以字号 |
| 倍数（`auto`） | 单倍行距 × 倍数 |
| 最小值（`atLeast`） | 磅值与单倍的较大者 |
| 固定值（`exact`） | 磅值 |

`docGrid` 不参与行高：`linePitch` 取 240、360、420 twips 时 Word 行高完全相同。1.298 系数只对含汉字的字面成立。

表格行在页尾按剩余空间切开续排；`trHeight` 为 `exact` 或带 `cantSplit` 的行整行搬到下一页，行高超过整页时仍按切片处理。

## 已知差距

| 项 | 现状 |
|---|---|
| `bug65649`（16 节、21 表、177 页） | 178 页，多一页 |
| `zh-10p` 第二页分页点 | 比 Word 早一行 |
| `cantSplit` | 已按整行处理，语料内 5 处 |
| 表格列宽 | 与 Word 解析结果差 1–10 pt |
| 页眉基线 | 比 Word 低 0.2–2.6 pt |
| 页眉页脚中的水印与形状 | 跳过 |
| 中西文自动间距 | 未实现 |

Word 实际使用的字体可能与文档声明不一致（本机 `zh-10p` 声明宋体，Word 按微软雅黑渲染），字面不同则页数必然不同，对照须固定同一字体。

## 仓库结构

| 路径 | 内容 |
|---|---|
| `crates/ream-core` | ZIP 容器、OOXML 解析、版面计算、字形子集化、PDF 写出 |
| `crates/ream-cli` | `ream` 命令行前端 |
| `samples/manual` | 手写样本与 Word 导出的参照 PDF |
| `samples/corpus` | Apache POI 公开语料，由 `python scripts/fetch-corpus.py` 按清单拉取，不入库 |
| `scripts` | 回归、对照与诊断脚本 |
| `docs` | 可行性基线、逐轮实测记录与设计说明 |
| `docs/evidence` | 上述测量引用的渲染证据图 |

## 参与

贡献流程见 [CONTRIBUTING.zh-CN.md](CONTRIBUTING.zh-CN.md)，安全问题按 [SECURITY.zh-CN.md](SECURITY.zh-CN.md) 报告，改动记录见 [CHANGELOG.zh-CN.md](CHANGELOG.zh-CN.md)。

## 许可

MIT OR Apache-2.0 双协议，任选其一。全文见 `LICENSE-MIT` 与 `LICENSE-APACHE`。
