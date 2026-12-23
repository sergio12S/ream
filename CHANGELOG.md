# 更新记录

格式参考 Keep a Changelog，版本号按语义化版本。

## [0.1.0] - 2026-12-23

首个可用版本，单二进制 709,120 B。

### 新增

- ZIP 容器读取与 OOXML 解析：`document.xml`、`styles.xml` 继承链、`theme1.xml` 字体方案、`sectPr` 页面参数。
- 文本排版：字形度量、按字符选字体（中文与西文分槽）、按词断行与换行禁则、分页、段落对齐、段前段后间距、首行与左缩进。
- 行距：单倍、倍数（`auto`）、固定值（`exact`）、最小值（`atLeast`），以及同样式相邻段落不保留段前距（`contextualSpacing`）。
- 表格：三类列宽、行列合并、垂直对齐、按单元格字号与 `tcMar` 计算行高、行跨页切片、跨页重复表头、底纹。
- 分节：多节各自的页面参数与页眉页脚槽位，`continuous` 续排，横向页。
- 页眉页脚：default / first / even 三槽，`titlePg`、`evenAndOddHeaders`，`PAGE`、`NUMPAGES` 域重填，页眉图片。
- 字符装饰：粗体、斜体、下划线、删除线；制表位与前导符。
- 内联图片：JPEG 直嵌 `DCTDecode`、PNG 重压、alpha 通道走 `SMask`，按 `wp:extent` 等比缩放。
- 自研字体子集化与 PDF 1.7 输出，字体按需加载、按子集内嵌。TrueType 与 CFF 轮廓都支持，CFF 的三次曲线转二次后统一输出 TrueType，Linux 与 macOS 的系统字体不会整份内嵌。
- 命令行：`convert`、`parse`，`--font`、`--size`、`--single`，`REAM_FONT` 环境变量，`--help`、`--version`。

### 已知限制

- `bug65649` 结构化文档 178 页，Word 177 页，差 1 页。
- 不处理浮动图片与文字环绕、中西文自动间距、EMF/WMF/GIF 图片、页眉页脚中的水印与形状、表格内图片。
- 不处理 VBA、加密文档、修订标记原样呈现。
