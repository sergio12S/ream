# 更新记录

[English](../../CHANGELOG.md) | **简体中文**

格式参考 Keep a Changelog，版本号按语义化版本。

## [0.1.0] - 2026-12-23

首个可用版本，单二进制 741,888 B。

### 新增

- ZIP 容器读取与 OOXML 解析：`document.xml`、`styles.xml` 继承链、`theme1.xml` 字体方案、`sectPr` 页面参数。
- 文本排版：字形度量、按字符选字体（中文与西文分槽）、按词断行与换行禁则、分页、段落对齐、段前段后间距、首行与左缩进。
- 行距：单倍、倍数（`auto`）、固定值（`exact`）、最小值（`atLeast`），以及同样式相邻段落不保留段前距（`contextualSpacing`）。
- 表格：三类列宽、行列合并、垂直对齐、按单元格字号与 `tcMar` 计算行高、行跨页切片、跨页重复表头、底纹、`cantSplit` 行整行不拆；按 `tblInd` 定位表格缩进，边框挂在文字左侧一个单元格边距处。
- 分节：各节独立的页面参数与页眉页脚槽位，`continuous` 续排，横向页。
- 页眉页脚：default / first / even 三槽，由 `titlePg` 与 `evenAndOddHeaders` 选择，`PAGE`、`NUMPAGES` 域按实际页号重填，页眉图片。
- 字符装饰：粗体、斜体、下划线、删除线；制表位与四类前导符。
- 内联图片：JPEG 直嵌 `DCTDecode`，PNG 解码后重压，alpha 通道走 `SMask`，按 `wp:extent` 等比缩放。
- 超链接：`w:hyperlink` 经 `document.xml.rels` 解析，输出为 PDF 链接注释，URI 中的括号按 PDF 字符串转义。
- 文内链接：`w:hyperlink/@w:anchor` 解析到书签所在页，写成指向该页正文区顶端的 PDF `Dest`；书签不存在时不生成注释。
- 目录页码：`PAGEREF` 域在第二遍排版中落到书签所在页，书签缺失则留空。
- 含中文的段落里，一个空格前进半角，与 Word 一致；只用西文字面时该空格更窄。
- 汉字与拉丁字母、数字相邻处按 `autoSpaceDE` 与 `autoSpaceDN` 各留 0.25 em，开关逐段读取，默认开启。
- 表格行高计入内侧横线，最多半磅：Word 从一侧边框量到另一侧，9 pt 正文行因此前进 15.92 pt，Word 为 15.94 pt，不再每行矮 0.5 pt。
- 行网格：`docGrid type="lines"` 把行高向上取整到 `linePitch` 的整数倍。倍距时 Word 取“整格×倍率”与“倍率后行高再向上取整”中的较小值，18 pt 网格下 11 pt 宋体因此为 18、27、36 pt。网格行把字身框居中放进整格，页面首行基线落在上边距下 12.95 pt，而不是 10.3 pt。
- 字体回落：所选字体画不出的字符，取书写系统对应的系统字体（韩文、泰文、天城文、希伯来文、阿拉伯文、符号），只在文档需要时读取；覆盖不到任何字符的字面直接丢弃。
- 自研字体子集化与 PDF 1.7 输出，字体按需加载、按子集内嵌。TrueType 与 CFF 轮廓都支持，CFF 的三次曲线转二次后统一输出 TrueType，Linux 与 macOS 的系统字体不会整份内嵌。
- 命令行：`convert`、`parse`、`--font`、`--size`、`--single`，`REAM_FONT` 环境变量，`--help`、`--version`。

### 文档

- README 提供十种语言：`README.md` 在根目录，九个译本在 `docs/i18n/`。各版本顶部有语言切换，章节顺序与表格结构一致。
- `CONTRIBUTING.md`、`CHANGELOG.md`、`SECURITY.md`、`CODE_OF_CONDUCT.md` 以英文放在根目录，简体中文镜像放在 `docs/i18n/`，根目录只保留英文文档。
- 星标历史图：README 嵌入 `api.star-history.com` 的实时曲线，`scripts/star-history.py` 另生成 `docs/assets/star-history.svg` 作为离线副本，由工作流每周刷新。

### 变更

- 行高改为逐行解析：每行取行内最高字体的度量，不再用段落首字符的字体套整段；同一段中纯西文行比中日韩行矮。
- 孤行控制：按 `w:widowControl` 处理，段落不在页底或页首只留一行。
- 行高按文字所属 run 的字号取值：默认 10.5 pt 的文档里，9 pt 的 run 仍按 9 pt 排行。
- 未标注样式的段落与 run 继承默认段落样式：Normal 与 `docDefaults` 字号不同时，字号、断行与单元格内换行都与 Word 一致。
- `cant_split_row_moves_whole` 改为与“单独排版的整行”比较分片高度，不再用页号断言，结果不再受平台字体影响。
- CI 步骤名改为英文；仅改动 `**.md` 或 `docs/assets/**` 的推送不再触发构建。

### 已知限制

- `bug65649`（16 节、21 表、177 页）转换后 178 页，比 Word 多一页；行距已与 Word 一致（13.8 pt），首个分页分歧出现在第 2 页的表格拆分。
- 不处理浮动图片与文字环绕、EMF/WMF/GIF 图片、页眉页脚中的水印与形状、表格内图片。
- 不处理 VBA、加密文档，也不按原样呈现修订标记。
- 目录点线仍每行差一个字形，点线密集的页面因此每个条目都少一个字符。
- 不做双向排版与复杂字形：字符保持文档给出的顺序，阿拉伯文与印度诸文既不连写也不重排。
