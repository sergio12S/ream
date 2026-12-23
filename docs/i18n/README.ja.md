<div align="center">

[English](../../README.md) | [简体中文](README.zh-CN.md) | [繁體中文](README.zh-TW.md) | **日本語** | [한국어](README.ko.md) | [Español](README.es.md) | [Français](README.fr.md) | [Deutsch](README.de.md) | [Русский](README.ru.md) | [Português (BR)](README.pt-BR.md)

# Ream

**単一バイナリで `.docx` を `.pdf` へ決定的に変換する。**

Office も LibreOffice も Chromium も Skia も Typst も不要。

[![CI](https://github.com/tanlei888/ream/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/tanlei888/ream/actions/workflows/ci.yml)
[![License](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue.svg)](#ライセンス)
[![Rust](https://img.shields.io/badge/rust-stable%20%C2%B7%20edition%202021-dea584.svg)](https://doc.rust-lang.org/edition-guide/rust-2021/)
[![Platforms](https://img.shields.io/badge/platforms-Windows%20%7C%20macOS%20%7C%20Linux-lightgrey.svg)](#ビルド)
[![Runtime dependencies](https://img.shields.io/badge/runtime%20dependencies-none-brightgreen.svg)](#ビルド)
[![Binary](https://img.shields.io/badge/binary-751%20KB-success.svg)](#計測値)
[![Translations](https://img.shields.io/badge/translations-10-blueviolet.svg)](#翻訳)

[目次](#目次) · [ビルド](#ビルド) · [使い方](#使い方) · [フォント](#フォント) · [計測値](#計測値) · [既知の差](#既知の差) · [コントリビュート](#コントリビュート)

</div>

---

Ream は単一の静的バイナリで `.docx` を PDF にレンダリングする。ZIP 読み取り、OOXML 解析、行分割、TrueType サブセット化、PDF 書き出しをすべて内蔵するため、ホストに Office、LibreOffice、Chromium、Skia、Typst の導入は要らず、リリースバイナリは 2 MB 未満に収まる。

## 目次

- [対象範囲](#対象範囲)
- [ビルド](#ビルド)
- [使い方](#使い方)
- [フォント](#フォント)
- [計測値](#計測値)
- [ページ分割の規則](#ページ分割の規則)
- [既知の差](#既知の差)
- [リポジトリ構成](#リポジトリ構成)
- [翻訳](#翻訳)
- [コントリビュート](#コントリビュート)
- [ライセンス](#ライセンス)
- [スター履歴](#スター履歴)
## 対象範囲

| 入力 | 出力 |
|---|---|
| Word、LibreOffice その他の OOXML ツールが生成した `.docx` パッケージ | PDF 1.7、実際に使う書体ごとに CID フォント1つ、グリフサブセットを埋め込み |
| セクション、表、ヘッダー／フッターを含む数百ページまでの文書 | 文字、罫線、網掛け、インライン画像、ヘッダー／フッター、ページ番号フィールド |

設計上扱わないもの：VBA、暗号化パッケージ、変更履歴のそのまま表示、`OMML` 数式の図形化、浮動図形と文字列の回り込み、EMF/WMF/GIF 画像。

`w:hyperlink` のハイパーリンクは、同じ文字範囲を覆うリンク注釈として出力する。

## ビルド

```
cargo build --release
```

成果物は `target/release/ream`（Windows では `ream.exe`）。release プロファイルは `opt-level="z"`、LTO、`codegen-units=1`、`strip`、`panic=abort` を指定し、サイズは 769,024 B。

Rust stable、edition 2021。`scripts/cargo.ps1` は rustup の位置を補って引数を転送する。ツールチェーン環境を継承しないシェル向け。Windows でプロジェクトのパスに非 ASCII 文字が含まれる場合は `target-dir` を ASCII のみのパスへ向ける必要がある（さもないと lld のリンクに失敗する）。この設定はローカルの `.cargo/config.toml` に置き、追跡しない。

## 使い方

```
ream convert input.docx output.pdf
ream parse input.docx
ream --help
ream --version
```

`convert` のオプション：

| オプション | 意味 |
|---|---|
| `--font <path>` | フォントファイル（`.ttf`、`.ttc`、`.otf`）。既定はプラットフォーム候補、次に `REAM_FONT` |
| `--size <pt>` | 文書がサイズを指定しない場合の値。10.5 pt |
| `--single` | 全文字を1書体で組む。Word とのグリフ単位の比較用 |

`parse` は PDF を書かずに構造の数だけを報告する。両コマンドとも統計1行を出力する：ページ数、行数、グリフ数、表、画像、フォント、バイト数、各段階の所要時間。

## フォント

フォント名は文書から取得する。まず `styles.xml` の `rFonts`、次に `theme1.xml` の `fontScheme`（`latin`、`ea`、`script="Hans"`）。解決順は中国語フォント別名表（SimSun、SimHei、KaiTi、FangSong、Microsoft YaHei、DengXian、Times、Arial、Calibri）、続いて必要時に構築するディレクトリ索引で、コールドスタートで約 6 ms。

- 同じ run 内の CJK とラテン文字は別書体を取り得る。文字ごとに分類して別スロットへ割り当て、グリフ欠落時は第二フォント、次に既定フォントへ退避する。
- 選択したフォントが描けない文字は、書体系ごとのシステムフォント（ハングル、タイ、デーヴァナーガリー、ヘブライ、アラビア、記号）へ実行時にフォールバックする。右から左へ書く文字と連綿体は文書の文字順のままで、並べ替えも字形結合もしない。
- 漢字とラテン文字・数字の境界には `autoSpaceDE` と `autoSpaceDN` に従い両側 0.25 em の間隔が入り、段落単位で無効にできる。
- テーマの `a:ea` が空の場合、東アジアフォント解決は `w:themeFontLang` の `w:eastAsia` に応じて `<a:font script="...">` を優先する（`ja` → `Jpan`、`ko` → `Hang`、`zh-TW`/`zh-HK`/`zh-MO` → `Hant`、`zh` → `Hans`）。`script="Hans"` は中国語向けのフォールバックに限られる。`MS Mincho` が無い環境では字幅・行高メトリクスと JIS 収録範囲が共通な `MS Gothic` に回す。
- 行の高さは上伸と下伸だけで決まり、`lineGap` は含めない。ギャップを宣言する書体（SimSun、Times）も高くならない。
- ラテン書体だけを指定した run の漢字はプラットフォームの漢字書体で描かれ、行の高さもその書体のメトリクスで決まる。
- 行の高さは先頭文字のフォントの `(ascender - descender) / upem` に Word の余裕係数を掛けた値。
- CFF 輪郭（Linux の Noto CJK、macOS の PingFang）には `glyf` 表がない。サブセット化は 1/500 em の許容誤差で三次曲線を二次へ変換し TrueType として出力するため、72 pt のグリフも拡大時に滑らかなまま。
- 複数の名前から参照されるフォントファイルは一度だけ読み込み、書体ごとに Type0 CID フォント1つとそのサブセットを生成する。

## 計測値

| 項目 | 目標 | 現在 |
|---|---|---|
| リリースバイナリ | ≤ 2 MB | 769,024 B |
| 14 ページ、12,572 グリフ、3 フォント | ≤ 60 ms | 49.0 ms |
| 1 ページ、291 グリフ、5 フォント | — | 34.5 ms |
| 1 ページ、画像2枚、59 グリフ | — | 28.6 ms |
| ヘッダーとフッター付き 2 ページ、1,110 グリフ | — | 18.4 ms |
| 1 ページ、ヘッダーにロゴ、312 グリフ | — | 16.4 ms |
| 1 ページ、タブストップ、344 グリフ | — | 28.1 ms |
| ピーク常駐メモリ | ≤ 30 MB | 23.5 MB |
| 出力、中国語 14 ページ、1 書体 | ≤ 入力の 5 倍 + 120 KB | 38,160 B から 65,505 B |
| Word 書き出しとのページ数一致（`--font` で同一フォント指定） | 一致率 ≥ 90 % | 18/18 で頁数一致、非空白文字のページ別重合率平均 99.86 %（17/18 件が 100.00 %） |
| コーパス、公開文書 128 件 | — | 115 件変換、13 件は不正として拒否、平均 55.5 ms |
| コーパス頁数（Word 参照 PDF 付き 15 件） | — | 15/15 が Word と一致 |

計測は `python scripts/paginate-compare.py samples/manual --ref samples/word-ref/manual --font C:\Windows\Fonts\msyh.ttc`（`--single` なし）による。非空白文字の多重集合をページごとに比較する（Sørensen–Dice）。`--font` を付けない内蔵フォント解決でも、この環境では結果は同一になる（頁数一致 18/18、重合率平均 99.86 %）。

所要時間はフォント読み込み、解析、配置、サブセット化、書き出しを含み、プロセス生成は含まない。コールドスタートは開発機で 50–70 ms、主にセキュリティソフトによるバイナリスキャンで、別途計測する。

## ページ分割の規則

行の高さはフォントメトリクスと `w:spacing` だけで決まる。

| 規則 | 値 |
|---|---|
| 単一 | Times 系メトリクスは 1.1499 em、CJK を含む書体は 1.298 × メトリクス、いずれも文字サイズの倍数 |
| 倍数（`auto`） | 単一行間 × 係数 |
| 最小値（`atLeast`） | ポイント値と単一行間の大きい方 |
| 固定値（`exact`） | そのポイント値 |

`docGrid` の `type="lines"` は行を `linePitch` の整数倍に切り上げる。倍数指定は二つの候補、倍率を掛けたグリッドと、倍率後の行高を切り上げた値の間で、Word は小さい方を採る。Word 実測: 18 pt グリッドの 11 pt SimSun は 18 pt、1.5 倍で 27 pt、2 倍で 36 pt、15.55 pt グリッドの 10.5 pt Microsoft YaHei はどの倍率でも 2 グリッド 31.1 pt。`exact` と `atLeast` はグリッドより優先する。

行の高さは行内で最も大きいフォントで決まり、同じ段落でもラテン文字だけの行は CJK の行より低くなる。孤行制御により、段落が改ページをまたぐときは前後のページにそれぞれ 2 行以上を残す。

同一ページ内で隣接する段落の間隔は合計ではなく max(前段の after, 後段の before) になる。段落が自然に次頁へ流れた場合は、その段前余白を捨てる。

表の行はページ下端の残り空間で分割される。`trHeight` が `exact` の行、または `cantSplit` の行は行単位で次ページへ移る。ただし行が1ページより高い場合は分割する。

表セル内の段落の行送りも同じ `w:spacing` ルールに従う。`tcBorders` は `nil` を含む辺ごとの幅を設定し、文字は左右罫線の内側面の内側で折り返す。複数行の縦結合（`w:vMerge`）はグループ全体で行高を共有し、結合された行の間の内側横罫線は描かない。 表スタイルの `pPr`（`tblStyle` または既定の表スタイル）の行送りは `docDefaults` を上書きし、段落自身またはその段落スタイルが `w:line` を指定した場合はそちらが優先される。点リーダー（`w:leader="dot"`）はページ原点を基準にしたグリッド上に置かれ、ピッチは点の字送りを twip に丸めた値となる。各スロットは配置後のテキストより手前で終わる。 表のセル内では、各行のベースラインは先頭文字の ascent ではなく、単倍フォントボックスを垂直方向に中央配置した位置に置かれる（`(font_lh + ascent - descent) / 2`）。

## 既知の差

| 範囲 | 状態 |
|---|---|
| `bug65649`（16 セクション、21 表） | 総頁数は Word と一致（177 頁）。第 6 節見出しは第 87 頁に入り、Word は第 88 頁 |
| 表内の脚注 | セル内の脚注参照はページの脚注領域に未接続。`bug65649` の脚注 6 件中 5 件は Word と同じ頁 |
| `cantSplit` | 行は分割されない。コーパスに該当行が5つ |
| 表の縦方向位置 | `zh-table` は行送りが Word と一致する（18.49 pt 対 18.48 pt）ほか、`行1` のベースラインは Word より 2.64 pt 上にある（288.53 対 291.17）。ただし前行群の約 0.5 pt の行高差が積み重なり、24 行目が次ページへ送られる（ページ別文字重合率 97.53 %） |
| 表の列幅 | Word の解決幅と 1–10 pt の差 |
| ヘッダーのベースライン | Word より 0.2–2.6 pt 低い |
| ヘッダー内の透かし、図形 | 省略 |
| 双方向テキスト、複雑な字形 | 文字は文書の順序のまま。アラビア語とインド系文字は連結も並べ替えもない |

## リポジトリ構成

| パス | 内容 |
|---|---|
| `crates/ream-core` | ZIP コンテナ、OOXML 解析、配置、サブセット化、PDF 書き出し |
| `crates/ream-cli` | `ream` コマンドラインのフロントエンド |
| `samples/manual` | 手書きサンプルと Word 参照 PDF |
| `samples/corpus` | 公開 Apache POI コーパス。`python scripts/fetch-corpus.py` で取得し、追跡しない |
| `scripts` | 回帰、比較、診断スクリプト |
| `docs` | 実現性の基準値、各ラウンドの計測、設計メモ |
| `docs/i18n` | README とポリシー文書の各言語訳 |
| `docs/evidence` | 計測値が参照するレンダリング画像 |

## 翻訳

[English](README.md) · [简体中文](docs/i18n/README.zh-CN.md) · [繁體中文](docs/i18n/README.zh-TW.md) · [日本語](docs/i18n/README.ja.md) · [한국어](docs/i18n/README.ko.md) · [Español](docs/i18n/README.es.md) · [Français](docs/i18n/README.fr.md) · [Deutsch](docs/i18n/README.de.md) · [Русский](docs/i18n/README.ru.md) · [Português (BR)](docs/i18n/README.pt-BR.md)

## コントリビュート

[CONTRIBUTING.md](../../CONTRIBUTING.md) を参照。セキュリティ報告は [SECURITY.md](../../SECURITY.md) に従う。変更履歴は [CHANGELOG.md](../../CHANGELOG.md)。

## ライセンス

MIT OR Apache-2.0、いずれかを選択。全文は `LICENSE-MIT` と `LICENSE-APACHE`。

## スター履歴

[![スター履歴](https://api.star-history.com/svg?repos=tanlei888/ream&type=Date)](https://star-history.com/#tanlei888/ream&Date)

