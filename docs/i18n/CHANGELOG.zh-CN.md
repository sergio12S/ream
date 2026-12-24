# 更新记录

[English](../../CHANGELOG.md) | **简体中文**

格式参考 Keep a Changelog，版本号按语义化版本。

## [Unreleased]

Windows x86_64 发布二进制为 877,056 B（856.5 KiB），低于 2 MB 的 CI 上限。

### Added

- CLI 批量转换：`ream convert` 支持一次传入多个 `.docx` 文件或目录并配合 `--out-dir <dir>`、`--jobs <n>` 工作线程池使用（目录展开其直接子级 `.docx`，不递归、按路径排序；`--jobs` 默认取可用 CPU 并行度与任务数的较小值）。同名输出自动按不区分大小写消歧为 `name-2.pdf`，结果行按输入顺序打印；单个文件失败不影响其余任务（退出码：`0` 全成功、`1` 至少一个失败、`2` 参数错误）。原单文件 `convert <input> <output>` 的行为与 stdout 格式保持不变（`ream-cli` 5 项单元测试，`crates/ream-core/tests/parallel.rs` 验证冷缓存串行、热缓存串行与 4 线程并发 PDF 逐字节一致）。
- 单元格逐边边框（`w:tcBorders`）支持 `nil` 边并按边绘制；文字在左右边框内侧面以内换行；对显式边框行的 `atLeast` 行高计入底边框宽度。
- 跨行纵向合并（`w:vMerge`）：起始格与续行格共享合并组行高，在显式边框表格中不画合并区内部横线，并按合并范围计算垂直对齐偏移。
- 段落行距规则（`w:spacing` 的 `auto`、倍数、`exact`、`atLeast`）同样应用于表格单元格内段落，不再只作用于正文段落。
- `word/footnotes.xml` 中的脚注排在引用所在页底部；表格单元格内的脚注引用尚未接入页面脚注区。
- 段落 `w:keepNext` 与 `w:keepLines` 分页属性支持样式继承与 `w:val="0"` 覆盖，并对连续 `keepNext` 段落做链式断页预测（`keep.rs`，7 项测试）。
- 字符 `w:caps` 属性支持样式继承与 `w:val="0"` 覆盖（`caps.rs`，6 项测试）。
- `word/numbering.xml` 列表编号（`numbering.rs`）：抽象级别与实例级别、`lvlOverride` 合并、标签模板、缩进及 `suff` 分隔符（`numbering.rs`，11 项测试）。
- 加载真正的粗体、斜体与粗斜体字轮廓，并保留合成回退（缺真粗体面时用 PDF `2 Tr` 填充加描边、线宽 `size/35` pt；缺真斜体面时用 0.21 斜切）；写入完整 PDF 字体元数据（`BaseFont` PostScript 名加 6 字母子集前缀、`/FontName`、`/Flags`、`/ItalicAngle`、`/StemV`）、稀疏交叉引用表与 Flate 压缩内容流（`font_style.rs`，3 项测试）。
- 文字 `w:color` 颜色全链路输出：解析后的字符颜色随排版字形传递到 PDF，以 `rg`（填充）与 `RG`（描边）算子同时作用于字形轮廓、合成粗体描边（`2 Tr`）以及下划线/删除线；`w:color` 值为 `auto` 时截断基础样式的颜色继承。
- 表格条件样式：`tblStylePr` 字符格式（`rPr` 中的 `w:b`、`w:i`、`w:color` 等）与单元格底纹（`w:shd`）沿 `basedOn` 链继承合并，并按 `tblLook` 开关与标志位选取（`wholeTable`、水平/垂直条带、首末行与首末列、四角单元格；显式 `w:firstRow`/`w:firstColumn`/`w:noHBand` 等属性优先于 `w:val` 位掩码）。单元格自身底纹及更高层级的字符属性优先于条件样式。
- 带样式表格单元格内的完整字符级联：`tblStyle` `rPr` 与匹配的 `tblStylePr` `rPr` 位于段落样式 `rPr`（`pStyle` 继承链与 `w:pPr/w:rPr`）之下、段落样式未声明的属性则由条件层补齐；字符样式 `rStyle` 与 run 直接 `w:rPr` 再覆盖其上。表格样式的 `pPr` `before`/`after` 覆盖 `docDefaults`，段落或其 `pStyle` 声明同名属性时优先。
- 目录条目墨色与 Word 一致：段落样式 `w:name` 匹配 `toc <N>` 的目录段落忽略域结果缓存中残留的 `Hyperlink` 字符样式颜色与下划线，同时保留 run 直接 `w:color`。
- 新增 `color.rs`（6 项测试），覆盖直接与继承 `w:color`、`auto` 重置、目录 `Hyperlink` 抑制、PDF 颜色算子以及 `tblStylePr` 的 `tblLook` 选取与级联优先级。

### Changed

- 字体字节与 stem 查找在进程内跨文档共享：`FontSet::Slot` 改为持有 `Arc<[u8]>` 并由进程级缓存支撑（单文件超过 256 MiB 不驻留缓存），同一路径的并发首次未命中通过每项 `OnceLock` 合并为一次磁盘读取；stem 到路径的查找结果（含未命中）与字体目录索引在进程内只构建一次并备忘，`prefetch` 仅为缓存未命中的文件开启 scoped 读取线程。`convert` 不持有全局可变状态，文档与排版状态均为调用内局部变量，因此库内多线程并发输出与串行逐字节一致，同时消除了重复读字体和路径探测。实测 136 任务集合（34 份文档重复 4 次，AMD Ryzen 5 5500U 6C/12T，1 轮预热后第 2–4 轮中位数）：进程内调用 `convert` 在 1 线程下耗时 4.78 s（28.4 文件/秒，峰值私有内存 295 MB），12 线程下耗时 1.77 s（76.9 文件/秒，峰值私有内存 513 MB）；CLI 目录批量 136 份文件在 `--jobs 1` 下耗时 4.86 s，在 `--jobs 12` 下耗时 1.89 s（71.9 文件/秒）。所有线程档输出的 PDF 均逐字节一致（字节差异为 0）。缓存的字体路径与字节以进程生命周期内字体文件与目录不变为前提。
- 未安装 `msmincho.ttc` 时 `MS Mincho` 回退改为以 MS Gothic 仅作 JIS 覆盖判定：覆盖内的日文汉字用宋体衬线轮廓绘制，非 JIS 的简体专属汉字直接进入微软雅黑。这样复现了 `themeFontLang eastAsia="ja-JP"` 下 Word 混排明朝/雅黑的真实粗细，且避免了宋体覆盖简体字导致的行高膨胀。
- 变体槽位与字符绘制共用同一套宽度测量（`width_ahead`、小数点对齐、制表位与前导点），粗斜体按自身字宽步进；未绘制字符的字体槽位不再写入 PDF 字体资源字典。
- 空段落行高按段落标记（`w:pPr/w:rPr`）计算，不再统一取文档默认字体行高。
- 两端对齐调整空格宽度；按段落应用右缩进；单元格内边距与表格缩进区分左右取值。
- README 的 Star history 直接嵌入 `star-history.com` 实时图，不再使用仓库内生成的 SVG 或定时机器人提交任务。

### Removed

- 此前误入库的开发临时文件：`samples/manual/` 内 4 个 Ream 自己输出的 PDF、`docs/evidence/` 调试截图，以及早期中文内部笔记（`docs/00-项目总览.md`、`docs/01-可行性基线.md`）。
- 探针脚本（`probe-*.py`、`corpus-check.ps1`）、零散的 `make-*.py` 样本生成脚本、自绘星标图脚本和工作流，以及其余 Python/PowerShell 辅助脚本（`scripts/*.py`、`scripts/*.ps1`）和硬编码本机路径的 `crates/ream-core/examples/probe.rs`。构建、测试与样本对照现在只需要 Cargo 和 `ream` 二进制。

### Fixed

- 表格跨页拆分的非末段在线预算与段高计算中计入底边框宽度；对显式边框且 `trHeight` 作为高于自然内容高度下限的 `atLeast` 行，若当前页首片达不到该最小高度则整行移至下一页，而 `trHeight` 仅提供额外冗余高度的行仍由末段吸收冗余。`bug65649` 第 54–58 页商品序列与 Word 一致，逐页平均字符重合率由 95.28% 提升至 96.45%（15 份 Word 参照语料平均由 99.08% 提升至 99.16%）；`table_test.rs` 共 21 项测试。
- 可拆分表格行不再在页底剩余行预算放不下某单元格首行时强行切进第一行带（`zh-table` 第 24 行不再跨进第 1 页）：此类首段整体移到下一页；重试后若单行高度超过整个版心，则强制每个未完成单元格推进一行以保证终止（`table_test.rs`）。
- 修复 `atLeast` 多行表格跨页拆分时末段仅按文字行高放置的问题：末段现在补齐扣除前段 `placed_h` 后的剩余 `trHeight` 最小高度与底边框高度，推页后的行保持应有高度（`table_test.rs`）。
- 表格单元格内容高度计入末段 `after` 间距；表格样式 `pPr` 的 `before`/`after` 在单元格内覆盖 `docDefaults`（段落或其 `pStyle` 声明同名属性时优先，`spacing.rs`，4 项测试）。`65099` 数据行步距推进为 19.15 pt（Word 为 19.2 pt），隔行底纹条带之间零累积漂移。
- 非 `docGrid` 的 `auto` 行距将基线放在行盒顶部下方 `ascent + (font_lh − ascent − descent) / 2` 处，使倍数行距多出的行距挂在基线下方；`docGrid`（`type="lines"`）行则将字框在吸附后的行高内居中。参照样本页眉基线与 Word 的偏差由 1.27–2.09 pt 缩小到 0.09 pt 以内（`zh-sections` 49.17 对 49.20 pt、`zh-header` 53.79 对 53.88 pt、`zh-first-even` 45.08 对 45.00 pt、`zh-header-logo` 56.50 对 56.52 pt）；`line=240 auto` 正文（`zh-grid-none`）的平均基线绝对误差从 1.77 pt 降至 0.05 pt。
- 表格水平定位按 `settings.xml` 的 `compatibilityMode` 解释 `w:tblInd`（`compatibilityMode >= 15` 时为相对左页边距的外框偏移，`<= 14` 时为向内缩进一个左单元格边距的首格文字偏移），并支持相对版心宽度的 `w:tblPr/w:jc` 水平对齐（`left`、`center`、`right`）（`table_test.rs` 18 项测试，含 `settings.xml` 解析测试）。`bug65649` 第 100 页竖向边框偏差由约 5.6 pt 降至 0.18–0.33 pt，居中表（`jc=center`）外框偏差不超过 0.12 pt。
- 当页眉行盒底边低于 `pgMar.top` 时，本节各页正文从当前页眉槽位的行盒底边下方起排，不再与页眉重叠（`header_clear.rs`，5 项测试）。`zh-sections` 第 3 页（`pgMar.top` 40 pt、页眉底 54 pt）首行正文基线由 53.18 pt 移至 67.16 pt（Word 为 67.22 pt），第 16 段基线由 513.47 pt 移至 527.45 pt（Word 为 527.98 pt），对应 Known gap 已移除。
- 窄表格列在扣除边框宽度后，西里尔单词的折行位置与 Word 一致。
- 同一页相邻段落间距取 `max(after, before)` 而非相加；延迟结算的段后距在分页处清零。
- 表格单元格内段落行距与段前/段后距继承表格样式的 `pPr`（`tblStyle` 或默认表格样式）并覆盖 `docDefaults`，段落自身或其段落样式设置同名属性时优先。
- 点前导按页原点网格排布，步距取点号字宽按 twip 舍入，`zh-toc` 与 `zh-tabs` 的点数与位置与 Word 一致。
- 主题的 `a:ea` 为空时，按 `w:themeFontLang` 的 `w:eastAsia` 解析 `<a:font script="...">` 脚本字体（`Jpan`、`Hang`、`Hant`、`Hans`），非脚本语言保持原有回退逻辑。内置字体解析（不传 `--font`）下 18/18 手工样本页数与 Word 一致（含 `zh-10p` 的 14 页）。
- 指定东亚字体缺字形时汉字优先回退微软雅黑再回退宋体（上述 `MS Mincho` 的 JIS 覆盖模型除外）。
- 表格单元格内行基线改为垂直居中单倍字体框，不再取首字符 ascent，与 Word 混合字体单元格基线一致。
- 仓库政策文档、样本索引与 PR 模板中的引用统一指向已入库文件与当前样本数。
- 基于发布二进制重新实测结果重建全部十种语言 README，并重绘 Word 与 Ream 整页及局部放大对比图（二进制 849,408 B；手工样本页数一致 18/18、平均逐页字符重合率 100.00%，18/18 份样本每一页均达到 100.00%；`bug65649` 177/177 页、平均逐页字符重合率 95.28%；语料 115 份正常转出、13 份畸形包拒绝且无损坏 PDF；15 份带 Word 参照的语料页数一致 15/15）。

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
- 命令行：`convert`（单文件、多输入与目录批量模式，支持 `--out-dir`、`--jobs`）、`parse`、`--font`、`--size`、`--single`，`REAM_FONT` 环境变量，`--help`、`--version`。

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
- 段前距在文档开头、手动分页和分节之后仍然生效；因版面不足自然挤到下一页的段落不带段前距，与 Word 一致。
- CI 步骤名改为英文；仅改动 `**.md` 或 `docs/assets/**` 的推送不再触发构建。

### 已知限制

- `bug65649`（16 节、21 表、177 页）转换后 178 页，比 Word 多一页。文中的 6 处脚注未排版，封面表格在第 1 页比 Word 紧约 57 pt，正文从第 3 页起逐页错开。
- 不处理浮动图片与文字环绕、EMF/WMF/GIF 图片、页眉页脚中的水印与形状、表格内图片。
- 不处理 VBA、加密文档，也不按原样呈现修订标记。
- 目录点线仍每行差一个字形，点线密集的页面因此每个条目都少一个字符。
- 不做双向排版与复杂字形：字符保持文档给出的顺序，阿拉伯文与印度诸文既不连写也不重排。
