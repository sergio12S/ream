# 更新记录

[English](../../CHANGELOG.md) | **简体中文**

格式遵循 Keep a Changelog；版本号遵循语义化版本规范。

## [Unreleased]

### 新增

- `w:vertAlign` 上下标按绘制字面孔槽缩放（`crates/ream-core/src/layout.rs`）：在含 `'中'` 字形的 CJK 字体槽位（如等线、宋体）上，上下标字号取正文字号四舍五入到整磅后的一半（步长 0.5 pt，下限 2 pt），上标升幅等于缩放后字号，下标降幅为 `(round(base / 8) × 0.5).max(0.5)`；仅有 `vertAlign` 位移时不撑大行盒，Latin 字体槽位取 65% 半磅取整与 `base - size` 升幅。规则取决于解析后的绘制槽位而非字符来源。`c8_contsep_custom` 中等线尾注标号实测为 5.0/5.5 pt（Word 5.04/5.52 pt），相对升幅差在 0.05 pt 内；21 组尾注探针为 21/21 页数一致、58/58 页字符 Dice 100.00%。测试见 `tests/script_position.rs` 与 `tests/endnote_pos.rs`（测试总数 115 项）。
- `w:position` 基线位移与统一包络行盒（`crates/ream-core/src/model.rs`、`styles.rs`、`doc.rs`、`layout.rs`）：从直接 `rPr`、段落标记 `rPr`、字符样式及 `basedOn` 链解析（半磅单位，正值上移，`0` 覆盖样式值）到 `Format::position`。字形按 `val/2` pt 平移且字号不变，与 `vertAlign` 升幅叠加。正文与表格单元格中含位移 run 的行统一按普通字形半行距盒与位移字形平移盒相对未位移普通基线的包络 `(font_lh, up, down)` 建行高：非网格 `auto` 增加 `(up + down - font_lh).max(0)`，`atLeast` 经 `Spacing::AtLeast` 取 `max(spaced_min, up + down)`，`multiple` 在倍乘行高上只加一次包络超出量，吸网格行将 `up + down` 向上取整到 `docGrid` 整数倍，且 `line.baseline` 与字形 `rise` 绘制坐标一致。分页容纳阈值 `edge` 取文字实际占据底部，表格行切片预算与落位推进共用同一 `l.lh`。`lineRule="exact"` 保持固定行盒高 `H` 并将普通基线置于行盒顶下方 `0.8 × H` 处，位移字形按 `rise` 平移。当前源码在 Word 导出基准探针上的实测：`ps3`、`pscript`、`pos_audit`、`notes_audit` 页数与 Word 完全一致且逐页非空白字符 Dice 均为 100.00%（分别为 1/1、2/2、3/3、1/1 页）；`notes_audit` 标签位置与 Word 差不超过 0.3 pt；`pos_audit` P0–P8 组内行距与 Word 差不超过 0.5 pt，吸网格 `G1`/`G2` 行距吸到 36 pt；表格 `auto`/`atLeast` 探针在 `position=±16`（8 pt 位移）下普通基线行距为 22.88 pt（Word 22.81–22.92 pt），字形 `rise` 为 ±8.00 pt（Word ±8.04 pt）。本地 `x86_64-pc-windows-gnu` release 二进制为 904,192 B（上限 2 MiB）。

- 节末尾注与跨页续排分隔段（`crates/ream-core/src/doc.rs`、`lib.rs`、`model.rs`、`layout.rs`、`tests/endnote_pos.rs`）：位置由 `settings.xml` 的 `w:endnotePr/w:pos` 决定（`sectEnd` 将每节尾注排在该节末尾，`docEnd` 排在文档末尾；`sectPr/endnotePr/pos` 与 Word 一致不参与位置判定）。`sectEnd` 下编号取各节 `sectPr/endnotePr` 的 `w:numFmt`（默认 `lowerRoman`）、`w:numStart`（默认 `1`）与 `w:numRestart`（`continuous` 或 `eachSect`），按本节范围内正文首次引用顺序编号。尾注流溢出到后续页时，在续排页首前置 `word/endnotes.xml` 的 `continuationSeparator` 段落（缺失时回退到标准分隔段），抑制页首段前 `w:before` 并保留段后 `w:after`；自定义续排分隔段从段落笔位置（含制表位与尾随间距推进）向右页边距绘制 0.72 pt 分隔线。21 组针对性位置、编号与溢出探针实测页数 21/21 与 Word 一致，全部 58 页逐页字符多重集 Sørensen–Dice 均为 100.00%。新增 `sect_end_places_section_notes_and_breaks_page_even_when_continuous`、`sect_end_continuous_break_without_notes_keeps_flow_on_same_page`、`section_numbering_uses_sect_pr_format_start_and_restart_only` 与 `continuation_pages_draw_continuation_rule_above_notes` 测试（测试总数 106 项）。
- 段落 `w:snapToGrid`（`crates/ream-core/src/model.rs`、`styles.rs`、`doc.rs`、`layout.rs`、`tests/spacing.rs`）：段落属性与样式（含 `basedOn` 继承链）支持通过 `<w:snapToGrid w:val="0"/>` 关闭 `docGrid` 网格吸附，改用字体自然行高与半行距排布（段前/段后间距不变），不再强制对齐到网格行距整数倍。在 `w:linePitch="312"` 的尾注探针中，关闭网格吸附的相邻尾注行距与 Word 相差 0.01 pt（修复前为 21.60 pt，Word 为 19.44 pt）。新增 `snap_to_grid_off_uses_natural_line_height_on_grid_page` 集成测试（测试总数 106 项）。

### 修复

- 有无 `w:rPrDefault` 下的默认字体与字号播种（`crates/ream-core/src/styles.rs`、`lib.rs`、`tests/style_defaults.rs`）：`StyleTable` 记录 `has_rpr_default`（`w:docDefaults` 下是否存在 `<w:rPrDefault>`），由 `apply_word_builtin_defaults` 补齐缺失的 `defaults.size_hp`、`defaults.font_ascii` 与 `defaults.font_ea` 种子。存在 `rPrDefault` 时，缺省字号播种为 20 半磅（10 pt）、缺省西文字体播种为 `Times New Roman`；缺省 `rPrDefault`（包括缺少 `word/styles.xml`）时，字号播种为 22 半磅（11 pt），西文字体在 `theme.minor.latin` 非空时取其值、否则取 `等线`。缺省 `font_ea` 依次回退到 `theme.east_asian_for("minorEastAsia")`、`theme.minor.hans`、`theme.minor.ea` 与 `等线`。显式 `w:sz` 与 `w:rFonts` 属性、`basedOn` 样式链、默认段落样式与直接 run `rPr` 仍可正常覆盖种子值。在 14 组组合了 `styles.xml`、`rPrDefault`、`pPrDefault`、`theme1.xml` 与部分 `rFonts` 属性的 Word 导出探针上，14/14 页数、西文与东亚字体族均与 Word 一致，字形字号差小于 0.3 pt，行距差小于 0.25 pt。当前源码外部回归保持 15 份语料均值 99.3216%、页数 15/15 一致，21/21 份手工基准逐页 Dice 100.00% 且相对基线零退步，21/21 组尾注探针 58/58 页 Dice 100.00%。`tests/style_defaults.rs` 新增四项测试覆盖（测试总数 132 项）。本地 `x86_64-pc-windows-gnu` release 二进制为 919,552 B（上限 2 MiB）。
- 内置段落间距兜底、未定义 `pStyle` 回退与默认字号（`crates/ream-core/src/styles.rs`、`doc.rs`、`lib.rs`、`tests/style_defaults.rs`）：`StyleTable` 记录 `has_ppr_default` 并由 `apply_word_builtin_defaults` 播入缺失的级联默认种子。存在 `docDefaults/pPrDefault` 时，缺省的 `before`、`after` 与 `line` 分别播种为 0 pt、0 pt 与单倍行距（`Multiple(1.0)`）；缺省 `pPrDefault`（包括缺少 `word/styles.xml`）时，缺省的 `after` 与 `line` 播种为 8 pt 与 `line="278"` 自动行距（`Multiple(278/240)`）、`before` 播种为 0 pt，以上种子均可被 `pPrDefault` 显式属性、`basedOn` 样式链与段落直接 `w:spacing` 覆盖（段落 `<w:spacing>` 省略 `line` 时保留级联继承的行距规则）。`w:pStyle` 指向未定义样式或非段落样式时保留段落打开时已装载的默认段落样式字符与间距属性，同时仍记录 `style_id` 供编号级别匹配使用；已定义但缺少 `basedOn` 的段落样式继承 `docDefaults` 而不折叠默认段落样式。`docDefaults/rPrDefault` 未给出 `w:sz` 时，样式解析后播种 `defaults.size_hp = 22`（11 pt），且不改动 CLI `--size` 回退值。在 44 组 Word 导出间距与字号矩阵探针上，44/44 页数与 Word 一致（各 1/1 页），渲染字号集合完全一致且逐页非空白字符 Dice 均为 100.0%；扣除字体族行高度量差异后，行距倍数与 `after` 间距增量与 Word 吻合。当前源码外部回归保持 15 份语料均值 99.3216%、页数 15/15 一致，21/21 份手工基准逐页 Dice 100.00% 且相对基线零退步，21/21 组尾注探针 58/58 页 Dice 100.00%。由 `tests/style_defaults.rs` 五项测试覆盖（测试总数 128 项）。本地 `x86_64-pc-windows-gnu` release 二进制为 919,040 B（上限 2 MiB）。
- `tblLayout="auto"` 内容自适应列宽解析与宽度类型解析（`crates/ream-core/src/model.rs`、`doc.rs`、`layout.rs`、`tests/table_test.rs`）：`w:tblW` 与 `w:tcW` 按 `w:type`（`dxa`、`pct`、`auto` 或缺省 `type`，`auto` 不产出固定磅宽）解析到 `Table.width`/`Table.pct` 与 `Cell.width`/`Cell.width_pct`，`w:tblLayout` 写入 `Table.fixed_layout`。`resolve_cols` 对 `fixed` 表按 `tblGrid` 与显式 `tcW` 几何并按 `tblW` 缩放；对 `auto` 表综合各列内容最小宽与首选宽（按字体 advance 度量并计入段落缩进与中西文自动间距，首选宽附加 4 twips 取整余量）、`tcW`（`dxa`/`pct`）、`tblW`（`dxa`/`pct`/`auto`）、`tblGrid` 比例（`tblW` 指定宽度时 `pct` 单元格优先遵循非等宽 `tblGrid` 比例）以及 `gridSpan` 跨列格进行平衡分配，并将 `tblW="auto"` 的表宽增长封顶到版心宽度。非 `fixed` 且 `tcW` 为 `auto` 或缺省的单元格折行采用零额外行内缩进（仅计单元格内边距）。在单元格内边距一致（`tblCellMar` 左右各 108 twips）时，73 组自动布局探针中 67 组 PDF 列边框位置与 Word 相差不超过 1 pt、70 组不超过 3 pt（超出项为不规则非对称 `gridSpan` 场景），固定布局探针列宽均在 1 pt 以内。当前源码外部回归保持 15 份语料平均非空白字符 Dice 99.3216%、页数 15/15 一致（`bug65649` 177/177 页、均值 98.85%，六个分节标题位于第 22、35、53、70、78、88 页），21/21 份带 Word 参照手工基准页数一致且逐页 Dice 100.00%（相对基线零退步），21 组尾注探针 21/21 页数一致、58/58 页 Dice 100.00%。新增 `tests/table_test.rs` 中八项测试覆盖（测试总数 123 项）。本地 `x86_64-pc-windows-gnu` release 二进制为 918,528 B（上限 2 MiB）。
- `lineRule="exact"` 普通基线位置模型（`crates/ream-core/src/layout.rs`、`tests/header_clear.rs`、`tests/script_position.rs`）：固定行距行盒保持固定行盒高 `H`（`w:line` 半磅/缇换算后的磅值），无论是否存在 `docGrid` 或 `w:snapToGrid` 取何值均不做网格吸附；正文、页眉、页脚（`line_box_slot`）与表格单元格（`place_segment`）的普通基线统一置于行盒顶下方 `0.8 × H` 处。位移字形仍在 `line.baseline + rise` 处绘制，`exact` 分页容纳判定（`edge`、`count_fit_from`、`body_line_fits`）仍按 `H` 计算。在 6 份 Word 导出固定行距矩阵（覆盖 Times New Roman、等线、宋体的纯西文、纯汉字与中西混排，字号 9–18 pt，`H` 取 12、16、18、20、24、30 pt，含 `docGrid` 吸网格开与关及 `snapToGrid` 开与关，共 648 行正文行）上，6/6 文件页数与 Word 一致（各 4/4 页），逐页非空白字符 Dice 均为 100.00%，相对每页首行基线的普通基线位置与 Word 最大差 0.13 pt；`vertAlign`/`position` 与 `exact` 组合矩阵同样 5/5 页与 Word 页数一致且逐页 Dice 100.00%。`pos_audit` 第 3 页固定行距表格单元格中，普通与位移标签基线距页顶为 `426.00` pt（Word `426.65` pt，差 0.65 pt）；`header_clear.rs` 的固定行距页眉与正文组合基线与 Word 导出值差不超过 0.1 pt。新增 `exact_body_baseline_uses_eighty_percent_height_on_and_off_grid` 与 `exact_table_cell_baseline_uses_eighty_percent_height_with_valign` 测试（测试总数 115 项）。
- `w:position` 行盒在不同行距规则与表格单元格中的一致性（`crates/ream-core/src/layout.rs`、`tests/script_position.rs`）：表格单元格与正文共用统一的 `pos_envelope` 包络计算，消除普通基线下移与字形 `rise` 绘制叠加相互抵消的问题；非网格 `lineRule="atLeast"` 映射为独立的 `Spacing::AtLeast`（`font_lh.max(h)` 下限，不走固定行距覆写）；`Multiple` 行高不再被折行与表格布局重复累加膨胀；非 `Exact` 表格行统一以同一个 `l.lh` 用于切片预算、行高求和与放置步进。由普通与位移字形共同决定的 `up`/`down` 使普通 run 的基线位置贴合 Word：吸网格 `G1`/`G2` 行标签基线与 Word 相差不超过 0.2 pt，`notes_audit` 中 `EN_NOSTYLE` 未设样式的标号与同基线 11 pt 后文处于同一水平线。新增 `position_table_cells_expand_envelope_and_keep_exact_pitch` 与 `position_envelope_multiple_grid_and_vert_align_combination` 测试（测试总数 115 项）。
- `w:endnoteReference` 与 `w:endnoteRef` 字符样式级联（`crates/ream-core/src/doc.rs`、`tests/endnote_pos.rs`）：解析器不再给尾注标号 run 硬编码 `Vert::Superscript`，统一从直接 `rPr`、字符 `rStyle`（如带 `vertAlign="superscript"` 的 `EndnoteReference`）与显式 `vertAlign="baseline"` 覆盖解析上下标，行为与脚注标号一致；无 `rStyle` 的注内 `<w:endnoteRef/>` 按 run 自身字号排在注文基线上。在 15 条尾注且 `<w:endnoteRef/>` 均无 `rStyle` 的探针上，Ream 输出 1 页与 Word 一致、非空白文本序列完全一致，且字号差超过 0.08 pt 的字形数为 0。新增 `endnote_marks_follow_style_cascade_instead_of_forcing_superscript` 测试（测试总数 115 项）。
- 当前源码外部回归实测：15 份 Word 参照语料平均非空白字符重合率 99.3216%、页数 15/15 一致；21 份手工基准样本页数 21/21 一致且逐页 Dice 全部 100.00%（相对基线零退步）；`bug65649` 为 177/177 页（均值 98.85%），六个分节标题落在 Word 的第 22、35、53、70、78、88 页且纵向差在 0.8 pt 内；21 组尾注位置/编号/溢出探针页数 21/21 一致、58/58 页 Dice 为 100.00%，`endnotes.docx` 为 1/1 页 100.00% Dice。
- 节边界尾注分页、孤行控制继承与自定义续排分隔段细节（`crates/ream-core/src/doc.rs`、`layout.rs`、`tests/endnote_pos.rs`）：在 `sectEnd` 尾注流之后进入新节时不再清空前一正文段落的段后 `after` 间距，避免下一节首注分隔线被抬高（修复前探针偏差 6.00 pt，修复后各节分隔线位置差在 0.03 pt 内）。尾注段落的 `widowControl` 按 `docDefaults` 与自身 `basedOn` 样式链解析，不再继承与其无关的默认段落样式（如 Normal）上的 `widowControl=0`；段落直接声明的 `widowControl=0` 仍允许页底单独保留一行。自定义 `continuationSeparator` 续排流在页首抑制 `w:before`、在分隔段下方计入 `w:after` 后排续排尾注。新增 `sect_end_section_break_keeps_body_space_after_before_separator` 与 `endnote_widow_uses_style_chain_default_unless_explicitly_disabled` 测试（测试总数 106 项）。

- 尾注支持（`crates/ream-core/src/doc.rs`、`lib.rs`、`model.rs`、`layout.rs`、`tests/endnote_pos.rs`）：正文 `w:endnoteReference` 渲染标号（样式由 run 与字符样式级联决定，经 `EndnoteReference` 样式或直接 `vertAlign` 呈上标），不进入页底脚注队列；按 `settings.xml` 中 `w:endnotePr` 的 `w:numFmt`（默认 `lowerRoman`）与 `w:numStart`（默认 `1`）格式化编号。正文标号与 `word/endnotes.xml` 内的 `w:endnoteRef` 均按正文首次引用顺序编号（跳过 separator 类型与未被正文引用的尾注）。尾注正文块在文档正文流之后走普通段落排版（与页底脚注共存时遵循分页和段前/段后间距），前置 `endnotes.xml` 中 separator 段落（缺失时回退为单倍 240 自动行距段落）以及位于分隔段基线上方 2.4 pt、宽 144 pt、厚 0.72 pt 的分隔线。`endnotes.docx` 实测 Word 与 Ream 均输出 1 页、词级 Dice 100%；相对最后正文行基线的尾注首行偏移与 Word 相差 0.09 pt，分隔线位置偏移相差 0.00 pt。新增 `inline_endnote_marks_are_superscript_without_page_notes`、`endnote_section_orders_notes_draws_rule_and_skips_orphans`、`endnote_number_formats_and_starts_apply`、`endnotes_move_to_next_page_when_rule_cannot_fit` 四个集成测试（测试总数 99 项）。

### 修复

- 表格分页与行切片（`crates/ream-core/src/layout.rs`、`doc.rs`、`model.rs`）：
  - 表格外空段与 `wrap_para_avail` 前瞻中的空段统一按段落标记（`w:pPr/w:rPr` 的字号与字体槽位）计算行高；`RawLine` 记录字体槽位并贯穿 `line_box`，使分页前瞻与实际落位计算完全一致的行高。
  - 行高计入底部共享边框宽度（取本行下边框与下一行上边框的最大值），新页首行按顶部边框外沿起算内顶位置，显式边框线以单元格内顶/内底为中心线绘制，边框不再压入单元格内容区。
  - `Border.inner_h_explicit` 记录文档是否显式声明了 `tblBorders/insideH`，使显式边框表在底部共享边框预留中把下一行继承的表内横线宽度也计为实际绘制的边框。
  - `atLeast` 行切片按 `slice_min_h` 预留剩余 `trHeight` 最小高度，并在非末段预留底部边框空间；当切片加上边框后的总高（`seg_h`）超过当前页剩余高度时，整行移到新页一次，不再把内容画到页下边距线之外。
- 表格单元格内脚注引用（`crates/ream-core/src/layout.rs`、`tests/table_test.rs`）：整行与跨页行切片在放置前把所在分片行实际引用的脚注编号登记到当前页并预留页底脚注区高度，分片行数与脚注预留高度迭代收敛到一致；超出的脚注行沿用现有脚注顺延缓冲续排到下一页。当页底剩余空间能放下整行本身但放不下“整行 + 脚注首行”时，整行连同脚注移到下一页（新增 `table_cell_footnote_renders_in_page_bottom_area` 与 `table_cell_footnote_moves_with_row_when_page_bottom_is_tight` 两个集成测试，测试总数 93 项）。
- 页脚基线锚定与多段页脚连续排布（`crates/ream-core/src/layout.rs`、`tests/footer_pos.rs`）：页眉页脚区域改为在无合成换页的连续盒子内排版，多段或折行页脚不再因游标被 `end_page` 重置而与前面的行重叠；页脚整体锚定改为把末行线盒底放在页底向上 `pgMar.footer` 处（此前在最低基线上加固定常量偏移 `size * (1 - ascent + gap)`）。与 Word 的页脚基线差（页顶向下 y 差，Ream 减 Word）由原先的 `+0.64`、`+0.81~+0.83`、`-0.78 pt` 收敛为：`zh-header` 与 `zh-header-logo` −0.19 pt、`zh-sections` −0.13 至 −0.15 pt、`zh-first-even` −0.09 pt。新增 `exact_footer_line_box_bottom_sits_at_footer_dist` 与 `multi_line_footer_anchors_last_line_box_and_keeps_pitch` 两个集成测试（测试总数 95 项）。
- `bug65649` 实测（页数 177/177 与 Word 一致）：全部 6 个分节标题（`ЛОКАЛЬНАЯ СМЕТА № 1–6`）均落在 Word 的精确起始页（22、35、53、70、78、88），纵向坐标与 Word 相差不超过 0.82 pt；全部 6 条脚注（5 条正文引用、1 条表格内引用）均落在 Word 的精确页码（第 3、3、7、7、18、132 页）。平均逐页字符重合率由 96.45% 提升至 98.85%，100.00% 重合页数由 48 页增至 99 页（第 22–34 页与第 53–88 页以及第 132 页均为 100.00%）。15 份带 Word 参照的语料平均重合率为 99.32%，15/15 页数一致，其余 14 份页数零变化；18 份带参照的手工样本保持全部 100.00% 且页数一致（全部 21 份手工样本页数一致且均为 100.00%）。第 148、155、156、170–172 共 6 页设备规格表因窄列单词折行差异相对 Word 偏移一行，详见 Known gaps。

## [0.1.0] - 2026-12-24

首个正式发布版本。Windows x86_64 发布二进制大小为 877,056 B（856.5 KiB），低于 2 MiB（`2,097,152` B）的 CI 门禁上限。

### 新增

- 命令行接口：单文件 `ream convert <input.docx> <output.pdf>`，以及批量转换（支持一次传入多个 `.docx` 文件或目录，配合 `--out-dir <dir>` 与 `--jobs <n>`；目录非递归展开并按路径排序，`--jobs` 默认取可用 CPU 并行度与任务数的较小值）。同名输出按不区分大小写消歧为 `name-2.pdf`，结果行按输入顺序打印；单文件失败不影响其余任务（退出码 `0` 全成功、`1` 至少一个失败、`2` 参数错误）。另提供 `parse`、`--font`、`--size`、`--single`、`--help`、`--version` 与环境变量 `REAM_FONT`。
- 并发转换的进程级字体共享：字体字节缓存（`Arc<[u8]>`，单文件超过 256 MiB 不驻留缓存）、同一路径并发首次未命中经每项 `OnceLock` 合并为一次磁盘读取、stem 到路径查找与进程级目录索引备忘；`convert` 不持有全局可变状态，文档与排版状态均为调用内局部变量，串行与并发输出的 PDF 逐字节一致。
- 实测吞吐（136 任务集合，34 份文档重复 4 次，AMD Ryzen 5 5500U 6C/12T，1 轮预热后第 2–4 轮中位数）：进程内调用 `convert` 在 1 线程下耗时 4.78 s（28.4 文件/秒，峰值私有内存 295 MB），12 线程下 1.77 s（76.9 文件/秒，513 MB）；CLI 目录批量 136 份文件在 `--jobs 1` 下 4.86 s、`--jobs 12` 下 1.89 s（71.9 文件/秒），各线程档 PDF 字节差异均为 0。
- ZIP 容器与 OOXML 解析：`document.xml`、`styles.xml` 继承链（含默认段落样式覆盖 `docDefaults`）、`theme1.xml` 字体方案、`settings.xml`（`compatibilityMode`、`evenAndOddHeaders`）、`numbering.xml`、`footnotes.xml` 与 `document.xml.rels`。
- 字体管线：Windows、Linux、macOS 系统字体按需查找；按字符选字体（中文与西文分槽）；加载真实粗体、斜体与粗斜体轮廓并提供合成回退（无真粗体用 PDF `2 Tr` 填充加描边，无真斜体用 0.21 斜切）；字宽测量与字形绘制共用同一度量；`w:caps`（含样式继承）；`w:color` 以 PDF `rg`/`RG` 算子同时作用于字形轮廓、合成粗体描边与线条规则。
- 自研 TrueType/CFF 子集化与 PDF 1.7 写出器：CFF 三次曲线转二次曲线后统一嵌入 TrueType 程序，系统字体仅按子集内嵌；写出完整字体元数据（带 6 字母子集前缀的 `BaseFont` PostScript 名、`/FontName`、`/Flags`、`/ItalicAngle`、`/StemV`）、稀疏交叉引用表与 Flate 压缩内容流，输出具有确定性。
- 文本排版：按词断行与中文换行禁则、段落对齐（左对齐、居中、右对齐、两端对齐调整空格宽度）、右缩进逐段生效、首行与左缩进、`contextualSpacing`、相邻段落间距取 `max(after, before)`（流式分页处丢弃段前距，文档开头与手动分页/分节后保留）。
- 行距与行网格：正文与表格单元格内段落均支持 `auto`（倍数）、`exact`、`atLeast` 行距规则；`docGrid`（`type="lines"`）行网格吸附与基线落点；空段落行高取段落标记；行高按行内实际字体度量解析（汉字字面 1.298 em，西文字面取声明的 ascent+descent+gap）。
- 中文排版与主题字体：含中文段内空格半角步进、`autoSpaceDE` 与 `autoSpaceDN` 中西文相邻 0.25 em 间距、`w:themeFontLang` 与空 `a:ea` 下按脚本解析主题东亚字体（`Jpan`、`Hang`、`Hant`、`Hans`）、汉字缺字形回退（微软雅黑优先于宋体；`MS Mincho` 回退以 MS Gothic 作 JIS 覆盖判定），以及韩文、泰文、天城文、希伯来文、阿拉伯文与符号的按需系统字体回退。
- 列表与行内格式：`numbering.xml` 列表编号（抽象/实例级别、`lvlOverride` 合并、标签模板、缩进、`suff` 分隔符）；制表位与四类前导符；点前导按页原点网格（步距为点号字宽按 twip 舍入）排布；下划线与删除线。
- 段落分页控制：`w:keepNext` 与 `w:keepLines`（含样式继承、`w:val="0"` 覆盖与连续 `keepNext` 链式断页预测）以及 `w:widowControl` 孤行控制。
- 表格：三类列宽、`gridSpan` 横向合并与 `w:vMerge` 纵向合并、垂直对齐、`w:tcBorders` 逐边边框（含 `nil`）与 `w:tblBorders`、单元格底纹（`w:shd`）与边距（`tcMar`）、条件表格样式（`tblStylePr` 的 `rPr`/`shd` 沿 `basedOn` 继承并按 `tblLook` 选取，显式标志位优先与完整字符样式级联）、`tblStyle` 段落间距继承、`cantSplit` 整行保留、跨页重复表头、按 `trHeight`（`atLeast`/`exact`）与底边框计入的跨页行切片，以及按 `compatibilityMode` 解释 `tblInd` 与支持 `w:jc`（`left`、`center`、`right`）的水平定位。
- 分节、页眉页脚与脚注：各节独立页面参数与纸张方向（纵向/横向）、`continuous` 续排、由 `titlePg` 与 `evenAndOddHeaders` 选择的 default/first/even 三槽页眉页脚、按实际页号重填的 `PAGE` 与 `NUMPAGES` 域、页眉内图片、页眉行盒底边越过 `pgMar.top` 时正文自动下移避让，以及将 `word/footnotes.xml` 正文引用对应的脚注排在引用所在页底部。
- 超链接、书签与域：`w:hyperlink` 外部链接输出为 PDF 链接注释（URI 字符按 PDF 规则转义），`w:hyperlink/@w:anchor` 输出指向书签所在页的 PDF `Dest`，`PAGEREF` 域经第二遍排版解析页码；`toc <N>` 段落样式抑制域缓存中 `Hyperlink` 的颜色与下划线并保留 run 直接 `w:color`。
- 内联图片：JPEG 以 `DCTDecode` 直接嵌入，PNG 解码后 Flate 重压并以 `SMask` 处理 alpha 通道，按 `wp:extent` 等比缩放。
- 测试套件：91 项 Rust 单元与集成测试（`cargo test --workspace`），`crates/ream-core/tests/parallel.rs` 验证确定性与多线程逐字节一致输出。
- 持续集成（Ubuntu、Windows、macOS）：`cargo fmt`、`cargo clippy -D warnings`、`cargo test --release --all`、2 MiB（`2,097,152` B）发布二进制体积门禁、CLI 单文件与批量冒烟测试，以及 Linux musl 目标编译检查。
- 发布流水线（`release.yml`）：推送与 Cargo workspace 版本一致的 `v*` 标签时，构建并验证预编译包（`ream-linux-x86_64.tar.gz` musl 静态版、`ream-windows-x86_64.zip` MSVC 版、`ream-macos-aarch64.tar.gz` 与 `ream-macos-x86_64.tar.gz`），每个二进制均小于 2 MiB，连同 `SHA256SUMS.txt` 与自动生成的发布说明一并发布到 GitHub Releases。

### 文档

- README 提供十种语言：根目录英文 `README.md`，`docs/i18n/` 下九种译本（`zh-CN`、`zh-TW`、`ja`、`ko`、`es`、`fr`、`de`、`ru`、`pt-BR`），章节顺序、表格、徽章与 `star-history.com` 实时星标历史图保持一致。
- 根目录保留英文 `CONTRIBUTING.md`、`CHANGELOG.md`、`SECURITY.md` 与 `CODE_OF_CONDUCT.md`，简体中文镜像位于 `docs/i18n/`。
- GitHub Issue 模板（`bug_report`、`feature_request`）与 Pull Request 模板，引用的均为已入库的样本与基准文件。

### 已知局限

- **`bug65649` 章节落页**：总页数与 Word 一致（177 页），第 1–5 节起始页与 Word 完全相同（第 22、35、53、70、78 页），但第 6 节（`ЛОКАЛЬНАЯ СМЕТА № 6`）落在第 87 页而非 Word 的第 88 页（平均逐页字符重合率 96.45%）。
- **表格单元格内脚注**：表格单元格内的脚注引用尚未接入页面底部脚注区。
- **占位内容控件（`w:sdt`）**：带 `w:showingPlcHdr` 的控件按存储的 `sdtContent` run 渲染。在 `55966` 上，Word GUI 导出 PDF 时会在第二个控件（含 `<w:br/>` 且无 `PlaceholderText` 字符样式）内重复前一个控件的文本并丢掉换行，而不是绘制存储的第二行文本（1/1 页数一致，字符重合率 90.98%）。
- **表格列宽**：固定列宽手工表（`zh-table`、`zh-table2`）竖向边框与 Word 偏差在 0.15 pt 以内；按兼容模式处理的 `tblInd` 与 `w:jc` 对齐使 `bug65649` 第 100 页边框偏差为 0.18–0.33 pt、居中表外框偏差不超过 0.12 pt。尚未实现按内容自适应列宽（`tblLayout="auto"`）：列宽取自 `tblGrid` 与 `tcW`，缺少 `tblGrid` 时在 `tblW`（或版心宽度）内等分。
- **页脚基线**：页脚基线与 Word 的偏差在 0.83 pt 以内（页面顶部起算的 y 差值，Ream 减 Word：`zh-header` +0.64 pt、`zh-sections` +0.81–0.83 pt、`zh-first-even` −0.78 pt）。
- **水印与页眉形状**：直接跳过，不绘制。
- **双向文本与复杂整形**：字符保持文档原顺序；阿拉伯文与印度文字母不做连写与重排。
- **跨页纵向合并单元格**：跨页切片的 `vMerge` 按剩余空间排布，尚未使用专门的续页合并单元格布局。

**明确不支持的范围：** VBA 宏、加密文档包、修订标记原样渲染、OMML 数学公式排版、浮动形状与文字环绕、EMF/WMF/GIF 图像、双向文本重排以及阿拉伯文/印度文复杂整形。

纯数字编号样本名（`bug65649`、`55966`）对应外部语料清单 [samples/corpus.txt](../../samples/corpus.txt) 中的文件名（来自 Apache POI `test-data/document`）；`zh-*` 样本名对应 [samples/README.md](../../samples/README.md) 中索引的手工构造样本。
