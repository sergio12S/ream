<div align="center">

[English](../../README.md) | [简体中文](README.zh-CN.md) | **繁體中文** | [日本語](README.ja.md) | [한국어](README.ko.md) | [Español](README.es.md) | [Français](README.fr.md) | [Deutsch](README.de.md) | [Русский](README.ru.md) | [Português (BR)](README.pt-BR.md)

# Ream

**以單一執行檔完成 `.docx` → `.pdf` 的決定性轉換。**

不依賴 Office、LibreOffice、Chromium、Skia 或 Typst。

[![CI](https://github.com/tanlei888/ream/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/tanlei888/ream/actions/workflows/ci.yml)
[![License](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue.svg)](#授權)
[![Rust](https://img.shields.io/badge/rust-stable%20%C2%B7%20edition%202021-dea584.svg)](https://doc.rust-lang.org/edition-guide/rust-2021/)
[![Platforms](https://img.shields.io/badge/platforms-Windows%20%7C%20macOS%20%7C%20Linux-lightgrey.svg)](#建置)
[![Runtime dependencies](https://img.shields.io/badge/runtime%20dependencies-none-brightgreen.svg)](#建置)
[![Binary](https://img.shields.io/badge/binary-751%20KB-success.svg)](#實測)
[![Translations](https://img.shields.io/badge/translations-10-blueviolet.svg)](#多語版本)

[目錄](#目錄) · [建置](#建置) · [用法](#用法) · [字型](#字型) · [實測](#實測) · [已知落差](#已知落差) · [參與](#參與)

</div>

---

Ream 以單一靜態執行檔把 `.docx` 算繪為 PDF。它自帶 ZIP 讀取、OOXML 解析、斷行、TrueType 子集化與 PDF 輸出，主機不需安裝 Office、LibreOffice、Chromium、Skia 或 Typst，發行檔維持在 2 MB 以內。

## 目錄

- [適用範圍](#適用範圍)
- [建置](#建置)
- [用法](#用法)
- [字型](#字型)
- [實測](#實測)
- [分頁規則](#分頁規則)
- [已知落差](#已知落差)
- [儲存庫結構](#儲存庫結構)
- [多語版本](#多語版本)
- [參與](#參與)
- [授權](#授權)
- [星標歷史](#星標歷史)
## 適用範圍

| 處理 | 輸出 |
|---|---|
| Word、LibreOffice 或其他 OOXML 工具產生的 `.docx` 封裝 | PDF 1.7，每個實際使用的字面一份 CID 字型，嵌入字集子集 |
| 含分節、表格、頁首頁尾、可達數百頁的文件 | 文字、框線、底紋、內嵌圖片、頁首頁尾、頁碼欄位 |

明確不做：VBA、加密封裝、修訂標記原樣呈現、`OMML` 公式轉圖形、浮動物件與文繞圖、EMF/WMF/GIF 圖片。

`w:hyperlink` 的超連結輸出為覆蓋同一段文字的連結註解。

## 建置

```
cargo build --release
```

產物位於 `target/release/ream`（Windows 為 `ream.exe`）。release 設定啟用 `opt-level="z"`、LTO、`codegen-units=1`、`strip` 與 `panic=abort`，目前大小為 769,024 B。

Rust stable、edition 2021。`scripts/cargo.ps1` 會補回 rustup 位置並轉發參數，供未繼承工具鏈環境的 shell 使用。Windows 上專案路徑含非 ASCII 字元時，須把 `target-dir` 指向純 ASCII 路徑，否則 lld 連結失敗；該設定寫在本機 `.cargo/config.toml`，不納入版本控制。

## 用法

```
ream convert input.docx output.pdf
ream parse input.docx
ream --help
ream --version
```

`convert` 支援：

| 選項 | 意義 |
|---|---|
| `--font <path>` | 字型檔（`.ttf`、`.ttc`、`.otf`）。預設取平台候選，其次讀 `REAM_FONT` |
| `--size <pt>` | 文件未宣告字級時使用的字級；10.5 pt |
| `--single` | 所有字元共用一個字型，用於與 Word 做字形級對照 |

`parse` 只統計結構，不輸出 PDF。兩個指令都印出一行統計：頁數、行數、字形數、表格數、圖片數、字型數、位元組數與各階段耗時。

## 字型

字型名取自文件：先查 `styles.xml` 的 `rFonts`，再查 `theme1.xml` 的 `fontScheme`（`latin`、`ea`、`script="Hans"`）。解析順序為中文字型別名表（SimSun、SimHei、KaiTi、FangSong、微軟雅黑、等線、Times、Arial、Calibri），其後是依需求建立的目錄索引，冷啟動約 6 ms。

- 同一 run 內的中文與拉丁字元可分別取用不同字面：逐字元分類後各自佔槽，缺字形時退回次級字型，再退回預設字型。
- 所選字型畫不出的字元，依書寫系統回落到系統字型（韓文、泰文、天城文、希伯來文、阿拉伯文、符號），按需載入。由右至左與連寫文字維持文件中的字元順序，不做重排與字形結合。
- 中文與西文自動間距依 `autoSpaceDE` 與 `autoSpaceDN` 處理：漢字與拉丁字母、數字相鄰處各留 0.25 em，段落可個別關閉。
- 主題的 `a:ea` 為空時，東亞字型解析先依 `w:themeFontLang` 的 `w:eastAsia` 選擇 `<a:font script="...">`（`ja` → `Jpan`，`ko` → `Hang`，`zh-TW`/`zh-HK`/`zh-MO` → `Hant`，`zh` → `Hans`）；`script="Hans"` 僅作中文兜底。`MS Mincho` 字型缺失時回退到度量與 JIS 字形涵蓋一致的 `MS Gothic`。
- 行高只用上伸與下伸，`lineGap` 不計入；宣告該值的字面（宋體、Times）不會因此變高。
- 只宣告西文字面的 run 若含漢字，漢字以平台漢字字面繪製，行高也由該字面決定。
- 行高為首字元字型的 `(ascender - descender) / upem`，乘上 Word 的餘量常數。
- CFF 輪廓（Linux 的 Noto CJK、macOS 的蘋方）沒有 `glyf` 表。子集化以 1/500 em 容差把三次曲線轉為二次並輸出 TrueType，72 pt 字形放大後仍為平滑曲線。
- 同一字型檔被多個字型名引用時只載入一次；每個字面產生一份 Type0 CID 字型及其子集。

## 實測

| 項目 | 目標 | 目前 |
|---|---|---|
| 發行檔 | ≤ 2 MB | 769,024 B |
| 14 頁、12,572 字形、3 種字型 | ≤ 60 ms | 49.0 ms |
| 1 頁、291 字形、5 種字型 | — | 34.5 ms |
| 1 頁、兩張圖片、59 字形 | — | 28.6 ms |
| 2 頁含頁首頁尾、1,110 字形 | — | 18.4 ms |
| 1 頁、頁首 logo、312 字形 | — | 16.4 ms |
| 1 頁、定位點、344 字形 | — | 28.1 ms |
| 峰值常駐記憶體 | ≤ 30 MB | 23.5 MB |
| 輸出，14 頁中文、單一字面 | ≤ 5× 輸入 + 120 KB | 65,505 B / 輸入 38,160 B |
| 與 Word 匯出比對頁數（透過 `--font` 指定同字型） | 一致率 ≥ 90 % | 18/18 頁數一致；逐頁非空白字元重合率均值 99.86 %（17/18 篇為 100.00 %） |
| 語料，128 份公開文件 | — | 115 份轉換成功，13 份判定為畸形，平均 55.5 ms |
| 語料頁數（15 份附 Word 對照 PDF 的文件） | — | 15/15 與 Word 一致 |

頁數與字元重疊率由 `python scripts/paginate-compare.py samples/manual --ref samples/word-ref/manual --font C:\Windows\Fonts\msyh.ttc`（不加 `--single`）測得，逐頁比較非空白字元多重集（Sørensen–Dice）。不傳 `--font`、走內建字型解析時本機結果完全相同：頁數一致 18/18，字元重合率均值 99.86 %。

耗時含字型載入、解析、排版、子集化與輸出，不含程序建立。冷啟動在開發機為 50–70 ms，主要耗於安全軟體掃描執行檔，另行統計。

## 分頁規則

行高只由字型度量與 `w:spacing` 決定。

| 規則 | 取值 |
|---|---|
| 單行 | Times 類度量為 1.1499 em，含漢字字面為 1.298 × 度量，皆為字級倍數 |
| 多行（`auto`） | 單行間距 × 倍數 |
| 最小值（`atLeast`） | 磅值與單行間距取較大者 |
| 固定值（`exact`） | 即該磅值 |

`docGrid` 的 `type="lines"` 把單倍行距向上取整到 `linePitch` 的整數倍。倍距在兩條線之間取值：整格乘以倍率，或倍率後的行高再向上取整，Word 取較小者。與 Word 實測：11 pt 宋體在 18 pt 格線下單行 18 pt，1.5 倍 27 pt，雙倍 36 pt；10.5 pt 微軟雅黑在 15.55 pt 格線下三種倍率都是兩格 31.1 pt。`exact` 與 `atLeast` 覆蓋格線。

每一列按列內最高的字體取行高，同一段中純西文列比中日韓列更矮。孤行控制保證段落跨頁時兩側各留兩行。

同一頁上的相鄰段落間距取 max(前段 after, 後段 before) 而非相加；段落自然流入新頁時捨棄其段前距。

表格列依頁底剩餘空間分割；`trHeight` 為 `exact` 或帶 `cantSplit` 的列整列換頁，列高超過整頁時仍分割。

表格儲存格內的段落行距同樣遵循 `w:spacing` 規則。`tcBorders` 支援逐邊寬度（含 `nil`）；文字在左右框線內側面以內換行。跨列垂直合併（`w:vMerge`）按合併組分配列高，合併列之間不畫內部橫線。 表格樣式的 `pPr`（`tblStyle` 或預設表格樣式）的行距覆寫 `docDefaults`，段落自身或其段落樣式設定 `w:line` 時優先。點前導（`w:leader="dot"`）排在以頁面原點為錨的網格上，步距取點號字寬按 twip 捨入，每個點槽落在對齊文字起點之前結束。 表格儲存格內，每行基線將單倍字型框垂直置中（`(font_lh + ascent - descent) / 2`），不再取首字元的 ascent。

## 已知落差

| 範圍 | 狀態 |
|---|---|
| `bug65649`（16 節、21 表） | 總頁數與 Word 一致（177 頁）；第 6 節標題落在第 87 頁（Word 為第 88 頁） |
| 表格內註腳 | 儲存格內的註腳引用尚未接入頁面註腳區；`bug65649` 中 6 條註腳有 5 條與 Word 同頁 |
| `cantSplit` | 整列換頁；語料含 5 個此類列 |
| 表格垂直位置 | `zh-table` 列距與 Word 一致（18.49 對 18.48 pt），`行1` 基線比 Word 高 2.64 pt（288.53 對 291.17），但前序列約 0.5 pt 的列高差使第 24 列被擠入下一頁（逐頁字元重疊率 97.53 %） |
| 表格欄寬 | 與 Word 解析寬度差 1–10 pt |
| 頁首基線 | 比 Word 低 0.2–2.6 pt |
| 頁首中的浮水印、圖形 | 略過 |
| 雙向文字、複雜字形 | 字元保持文件給出的順序；阿拉伯文與印度諸文不做連寫與重排 |

## 儲存庫結構

| 路徑 | 內容 |
|---|---|
| `crates/ream-core` | ZIP 容器、OOXML 解析、排版、子集化、PDF 輸出 |
| `crates/ream-cli` | `ream` 命令列前端 |
| `samples/manual` | 手寫樣本及其 Word 參照 PDF |
| `samples/corpus` | 公開 Apache POI 語料，由 `python scripts/fetch-corpus.py` 取得，不納入版本控制 |
| `scripts` | 回歸、比對與診斷腳本 |
| `docs` | 可行性基線、每輪實測紀錄、設計說明 |
| `docs/i18n` | README 與政策文件的各語言譯本 |
| `docs/evidence` | 實測引用的算繪圖 |

## 多語版本

[English](README.md) · [简体中文](docs/i18n/README.zh-CN.md) · [繁體中文](docs/i18n/README.zh-TW.md) · [日本語](docs/i18n/README.ja.md) · [한국어](docs/i18n/README.ko.md) · [Español](docs/i18n/README.es.md) · [Français](docs/i18n/README.fr.md) · [Deutsch](docs/i18n/README.de.md) · [Русский](docs/i18n/README.ru.md) · [Português (BR)](docs/i18n/README.pt-BR.md)

## 參與

見 [CONTRIBUTING.md](../../CONTRIBUTING.md)。安全問題依 [SECURITY.md](../../SECURITY.md) 提交。變更紀錄見 [CHANGELOG.md](../../CHANGELOG.md)。

## 授權

MIT OR Apache-2.0，兩者任選。全文見 `LICENSE-MIT` 與 `LICENSE-APACHE`。

## 星標歷史

[![星標歷史](https://api.star-history.com/svg?repos=tanlei888/ream&type=Date)](https://star-history.com/#tanlei888/ream&Date)

