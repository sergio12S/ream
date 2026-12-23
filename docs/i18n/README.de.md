<div align="center">

<img src="../assets/logo.svg" width="112" alt="Ream logo">

# Ream

**Deterministische `.docx` → `.pdf`-Konvertierung in einer einzigen nativen Binärdatei.**

Reines Rust-Layout-Modul, TrueType/CFF-Subsetting und PDF-1.7-Ausgabe — ohne Office, LibreOffice oder Browser-Laufzeit.

[![CI](https://github.com/tanlei888/ream/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/tanlei888/ream/actions/workflows/ci.yml) [![License: MIT OR Apache-2.0](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue)](../../LICENSE-MIT) [![Binary size](https://img.shields.io/badge/binary-751%20KiB-blue)](#messwerte) [![Rust](https://img.shields.io/badge/rust-stable%20%C2%B7%20edition%202021-orange?logo=rust)](https://www.rust-lang.org/) [![Unsafe code](https://img.shields.io/badge/unsafe-forbidden-success)](../../Cargo.toml)

[English](../../README.md) | [简体中文](README.zh-CN.md) | [繁體中文](README.zh-TW.md) | [日本語](README.ja.md) | [한국어](README.ko.md)<br>
[Español](README.es.md) | [Français](README.fr.md) | **Deutsch** | [Русский](README.ru.md) | [Português (BR)](README.pt-BR.md)

[Funktionsumfang](#funktionsumfang) · [Architektur](#architektur) · [Schnellstart](#schnellstart) · [Messwerte](#messwerte) · [Seitenmodell](#seitenmodell) · [Bekannte Abweichungen](#bekannte-abweichungen)

</div>

---

Ream wandelt `.docx` mit einer gestrippten Release-Binärdatei von **769,024 B (751 KiB)** in PDF 1.7 um. Layout, Zeilenumbruch, Schriftauflösung, Subsetting und PDF-Ausgabe liegen in `ream-core`, das nur **4 direkte Crates** einbindet (`zip` nur mit deflate, `quick-xml`, `ttf-parser`, `miniz_oxide`) und im normalen Abhängigkeitsbaum insgesamt `16` Crates hat. Im gesamten Workspace ist `unsafe_code = "forbid"` gesetzt; wiederholte Umwandlungen mit gleicher Eingabe und denselben Schriftdateien erzeugen bytegleiche PDFs.

![Word vs Ream on page 1 of zh-10p](../assets/preview-word-vs-ream.png)

Links: von Word per `ExportAsFixedFormat` exportiertes Referenz-PDF. Rechts: Ream-Release-Binärdatei mit Standard-Schriftauflösung (ohne `--font`). Beide Seiten tragen dieselben Nicht-Leerraum-Zeichen; die Seitenzahl stimmt über alle 14 Seiten von `zh-10p` überein.

## Funktionsumfang

| Bereich | Unterstützung |
|---|---|
| Dokumentstruktur | Mehrere Abschnitte mit eigenem Seitenmaß, eigenen Rändern und Ausrichtung (`sectPr`); `docDefaults` sowie Vererbung von Absatz-, Zeichen- und Tabellenformaten entlang `basedOn`. |
| Zeichenformatierung | Schriftgrad, Farbe, Fett, Kursiv, Unterstrichen und Durchgestrichen für lateinische, CJK- und mehrsprachige Läufe. |
| Typografie und Schriften | Zeichenweises CJK/Latein-Fontslot-Mapping, `rFonts` und `fontScheme` aus `theme1.xml` mit `themeFontLang`-Skriptschriften, ostasiatische Umbruchverbote (Kinsoku) und 1/4-em-Abstand über `autoSpaceDE`/`autoSpaceDN`. |
| Tabellen | Vererbung von `tblStyle` und Standard-Tabellenformat, `gridSpan`, `vMerge`, `tcBorders` je Kante (inkl. `nil`), `tcMar`/`tblCellMar`, Zellenschattierung, `trHeight` (`atLeast`/`exact`), `cantSplit` und Wiederholung von `tblHeader`-Kopfzeilen. |
| Abstände und Umbrüche | `w:spacing` `auto`/`atLeast`/`exact`, Einrasten im Dokumentraster `docGrid` (`type="lines"`), Schusterjungen-/Hurenkinderregelung, `max(after, before)` zwischen Absätzen, links-/zentriert-/rechtsbündig und Blocksatz, Tabstopps und Punkt-Leader. |
| Kopf-/Fußzeilen und Felder | Standard-, Erstseiten- und gerade/ungerade Kopf- und Fußzeilen (`titlePg`, `evenAndOddHeaders`), Fußnoten am unteren Seitenrand der Referenzseite, Felder `PAGE`, `NUMPAGES` und `PAGEREF`. |
| Bilder | JPEG wird ohne Neudekodierung direkt als DCTDecode eingebettet; 8-Bit-PNG ohne Interlacing (RGB/RGBA) wird dekodiert und eingebettet. |
| PDF-Ausgabe | PDF 1.7, eine Type0-CID-Schrift je eingebetteter Schriftdatei mit `glyf`-Untermengen (CFF-Konturen in quadratische TrueType-Kurven umgewandelt), FlateDecode-Streams. |

**Bewusst nicht im Umfang:** VBA-Makros, verschlüsselte Pakete, unveränderte Darstellung von Änderungsverfolgung, OMML-Formelsatz, schwebende Formen und Textfluss, EMF/WMF/GIF-Bilder, bidirektionale Umordnung und komplexes Shaping für Arabisch oder indische Schriften.

`w:hyperlink` erzeugt URI-Linkanmerkungen über dem Textrechteck; interne Verknüpfungen (`w:anchor` und Lesezeichen des Inhaltsverzeichnisses) verweisen auf die Seite mit dem Lesezeichen.

## Architektur

Die Umwandlung folgt einer linearen Pipeline in `ream-core/src`; `lib.rs` orchestriert das Laden der Schriften, und das Layout ruft keine Grafik-API des Betriebssystems auf.

![Ream conversion pipeline](../assets/architecture.svg)

| Modul | Aufgabe |
|---|---|
| `container.rs` · `xml.rs` | ZIP-Eintragszugriff über `zip` (nur deflate-Feature) und XML-Hilfsfunktionen auf Basis von `quick-xml`. |
| `doc.rs` | Parst Haupttext, Tabellen, Kopf-/Fußzeilen und Fußnoten in Runs, Absätze, Zeilen und Abschnitte. |
| `styles.rs` · `theme.rs` | Formatkaskade (`basedOn`-Ketten, `docDefaults`, `tblStyle`) und skriptabhängige Auflösung des `fontScheme` aus `theme1.xml`. |
| `model.rs` | Gemeinsame Dokumentstrukturen im Speicher für Parser, Layout-Engine und PDF-Writer. |
| `font.rs` | Alias-Tabelle, bedarfsgestützt aufgebauter Schriftartenverzeichnis-Index, `rFonts`-Fallback, `themeFontLang`-Skriptsuche und Metriken je Schriftdatei (`em_height`, `ascent`, `descender`, `line_gap`). |
| `layout.rs` | Zeilenumbruch, Kinsoku, Rastereinrastung, Zeilenabstand und Blocksatz, Seitenumbruch, Tabellen, Fußnoten, Tabstopps, Leader und Baseline-Platzierung. |
| `subset.rs` | TrueType-`glyf`-Subsetting und Umwandlung kubischer CFF-Kurven in quadratische mit 1/500-em-Toleranz unter Ausgabe von TrueType-Konturen. |
| `image.rs` · `pdf.rs` | JPEG/PNG-Erkennung und Dekodierung, PDF-1.7-Objektgraph, Inhaltsstreams, Type0-CID-Einbettung und Linkanmerkungen. |

### Design-Invarianten

- **Bedingter Zwei-Pass-Lauf**: Der erste Layoutlauf sammelt die Seitennummern der Lesezeichen, ein zweiter läuft nur bei vorhandenen `PAGEREF`-Verweisen.
- **Deterministische Reihenfolge**: Schriftnamen, Zeichenmengen und benutzte Glyph-IDs laufen über `BTreeSet`/`BTreeMap`; 18/18 manuelle Beispiele ergaben in zwei aufeinanderfolgenden Läufen denselben SHA-256-Hash.
- **Kleine prüfbare Abhängigkeitsfläche**: 4 direkte Crates; `zip` mit `default-features = false` und nur `deflate`; `unsafe_code` im gesamten Workspace verboten.

## Schnellstart

### Bauen

Benötigt Rust stable (edition 2021). Im Wurzelverzeichnis des Repositories:

```sh
cargo build --release
# target/release/ream (.exe on Windows)
```

Das Release-Profil nutzt `opt-level="z"`, LTO, `codegen-units=1`, `strip` und `panic="abort"` und ergibt 769,024 B. `scripts/cargo.ps1` stellt die rustup-Umgebung wieder her und reicht Argumente weiter, wenn eine Shell `RUSTUP_HOME` nicht erbt. Unter Windows schlägt die lld-Links bei Pfaden mit Nicht-ASCII-Zeichen fehl; setze `target-dir` in einer nicht versionierten `.cargo/config.toml` auf einen reinen ASCII-Pfad.

### CLI

```sh
ream convert input.docx output.pdf
ream parse input.docx
ream --help
ream --version
```

| Option | Bedeutung |
|---|---|
| `--font <path>` | Basisschriftdatei (`.ttf`, `.ttc`, `.otf`). Rangfolge: `--font` > Umgebungsvariable `REAM_FONT` > Plattform-Kandidatenliste. |
| `--size <pt>` | Schriftgrad, wenn das Dokument keinen angibt; Standard ist `10.5` pt. |
| `--single` | Erzwingt eine einzige Schrift für alle Zeichen, für den Glyphen-für-Glyphe-Vergleich mit Word. |

Plattform-Kandidaten werden in dieser Reihenfolge geprüft: Windows DengXian / Microsoft YaHei / SimSun / SimHei, macOS PingFang / Hiragino Sans GB, Linux Noto Sans CJK / WenQuanYi. `parse` gibt Strukturzahlen (Absätze, Tabellen, Runs, Zeichen, Schriftnamen, Grade, Farben) aus, ohne eine PDF zu schreiben.

Beide Unterbefehle geben eine Statistikzeile mit Ausgabemaßen und den Phasenzeiten in Millisekunden aus (ein echter Lauf; die einzeilige Ausgabe ist hier zur Lesbarkeit umbrochen, Mediane unter Messwerte):

```text
$ ream convert samples/manual/zh-10p.docx out.pdf
pages=14 lines=392 glyphs=12572 tables=0 skippedTables=0 images=0 skippedImages=0 fonts=4
  font=69660 bytes pdf=85554 bytes  load=105.3ms(scan=6.1,read=99.2) parse=14.4ms layout=7.4ms
  subset=2.2ms write=22.5ms total=154.5ms
```

### Als Rust-Bibliothek

`ream-core` stellt `convert` und `parse_file` direkt bereit. `font_path` akzeptiert einen beliebigen gültigen Pfad zu einer `.ttf`-, `.ttc`- oder `.otf`-Datei; weitere Schriften werden aus dem Dokument und den Systemverzeichnissen aufgelöst.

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

## Messwerte

### Binärdatei, Speicher und Ausgabegröße

| Kennzahl | Gemessen | Messgrundlage |
|---|---|---|
| Gestrippte Release-Binärdatei | 769,024 B (751.0 KiB) | Standard-Release-Profil `opt-level="z"` (`cargo build --release`) |
| Normale Crate-Abhängigkeiten (direkt / gesamt) | 4 / 16 | Zählung aus `cargo tree -p ream-core --edges normal` |
| Maximaler physischer Speicher (`zh-10p`) | 53.4 MB | Maximales `PeakWorkingSetSize` per `GetProcessMemoryInfo` über 14 Läufe mit Standardschriften |
| Wanduhrzeit je Prozess (18 manuelle Beispiele) | 57.8–184.4 ms | Median aus 10 Läufen pro Beispiel, inkl. Prozessstart und -ende |
| Byte-Verhältnis `pdf` / `docx` (Median / gesamt) | 0.48 / 0.60 | 115 umgewandelte Korpusdokumente (max. Einzelverhältnis 4.80) |

### Zeiten nach Phase

| Beispiel | Seiten / Glyphen | Laden (Lesen), ms | Parsen, ms | Layout, ms | Subset, ms | Schreib., ms | Gesamt, ms |
|---|---|---|---|---|---|---|---|
| `zh-10p` | 14 / 12,572 | 106.8 (100.2) | 12.9 | 6.55 | 2.4 | 22.2 | **156.1** |
| `zh-toc` | 7 / 5,600 | 22.9 (16.9) | 3.1 | 2.8 | 0.7 | 5.5 | **39.2** |
| `zh-sections` | 5 / 2,349 | 113.2 (106.3) | 14.3 | 0.95 | 0.4 | 3.4 | **134.7** |
| `zh-table` | 2 / 1,067 | 108.8 (102.5) | 12.6 | 0.9 | 0.8 | 3.6 | **129.5** |
| `zh-sample` | 1 / 898 | 17.1 (10.6) | 0.6 | 0.3 | 2.9 | 9.2 | **33.2** |

Median von 10 Läufen nach 4 Aufwärmläufen unter Windows mit Standard-Schriftauflösung (ohne `--font`). Das Laden der Schriften wird vom Lesen der TTF/TTC-Dateien von der Festplatte dominiert (Klammerwert = reine Lesezeit); das Layout selbst dauert bei den 14 Seiten von `zh-10p` nur 6.55 ms.

### Word-Übereinstimmung und Korpus

| Testsuite | Ergebnis |
|---|---|
| Manuelle Regressionssuite (18 Beispiele mit Word-Referenz-PDF) | Seitenzahl **18/18** wie bei Word; mittlere seitenweise Überlappung der Multimengen nichtleerer Zeichen **99.86%** (17/18 bei 100.00 %, `zh-table` bei 97.53 %) |
| Öffentlicher Korpus (128 Dateien aus Apache POI / ClusterFuzz) | **115** in gültige PDFs umgewandelt (`pdf-fail=0`); **13** defekte ZIP-Archive beim Parsen von EOCD/CDFH abgewiesen; **0** Panics; mittlere interne Zeit **51.8 ms** (Median aus 3 Läufen bei warmem Cache) |
| Korpus-Teilmenge mit Word-Referenz-PDFs (15 Dokumente) | **15/15** Seitenzahlen stimmen mit Word überein |
| `bug65649` (16 Abschnitte, 21 Tabellen) | **177** Seiten wie bei Word; Überschrift von Abschnitt 6 steht auf Seite 87 (Word: 88) |
| Deterministische Ausgabe (SHA-256 der PDF) | **18/18** in zwei aufeinanderfolgenden Läufen bytegleich |

![Detail crops](../assets/detail-crops.png)

### Werte reproduzieren

```sh
cargo build --release
python scripts/paginate-compare.py samples/manual --ref samples/word-ref/manual
cargo test --release
cargo clippy --release --all-targets -- -D warnings
```

`paginate-compare.py` vergleicht seitenweise die Multimengen der Nicht-Leerraum-Zeichen (Sørensen–Dice) mit den im Repository eingecheckten PDFs unter `samples/word-ref/manual/` und sucht die Binärdatei unter `target/release/ream`, sofern `REAM_EXE` nicht gesetzt ist. Auf diesem Rechner liefert die Standardschriftauflösung dieselben Werte wie `--font C:\Windows\Fonts\msyh.ttc` (18/18 Seitenzahlen, 99.86% mittlere Überlappung). Der Korpus ist nicht versioniert: mit `python scripts/fetch-corpus.py` herunterladen und danach `python scripts/corpus-convert.py` ausführen (nutzt ebenfalls `REAM_EXE`), um die Korpuszeilen zu reproduzieren. Was jedes Beispiel prüft, steht in `samples/README.md`.

## Schriften

Schriften werden je Zeichen aufgelöst, nicht pauschal für das Dokument oder den Run.

1. **Angabe im Dokument**: `w:rFonts` am Run, vererbt über die `rStyle`/`pStyle`-Kette und `docDefaults`, danach das `fontScheme` aus `theme1.xml` (`latin`, `ea` und `<a:font script="Hans|Hant|Jpan|Hang">`).
2. **Skriptsprache des Themes**: Ist `a:ea` leer, wird `<a:font script="...">` über `w:themeFontLang` `w:eastAsia` gewählt (`ja` → `Jpan`, `ko` → `Hang`, `zh-TW`/`zh-HK`/`zh-MO` → `Hant`, `zh` → `Hans`); `Hans` ist nur der Fallback für Chinesisch.
3. **Vom Namen zur Datei**: Zuerst greift die chinesisch-lateinische Alias-Tabelle (`宋体`, `微软雅黑`, `ＭＳ 明朝`, Times, Arial, Calibri …), dann ein nur bei Bedarf aufgebauter Index der Systemschriftverzeichnisse (~6 ms beim ersten Scannen).
4. **Fallback über Glyphenabdeckung**: Fehlende Glyphen fallen auf die zweite Schrift und bei Han auf Microsoft YaHei und SimSun (`MS Mincho` auf `MS Gothic`, falls nicht installiert); weitere Schriftsysteme werden bei Bedarf geladen (Hangul, Thai, Devanagari, Hebräisch, Arabisch, Symbole).

- Han-Zeichen und lateinische Buchstaben/Ziffern im selben Run können verschiedene Schriften nutzen und bringen jeweils eigene Metriken ein; ein Run mit Han-Zeichen, das nur eine lateinische Schrift nennt, wird mit der Han-Schrift der Plattform gezeichnet und übernimmt deren Zeilenhöhenmetrik.
- Gemäß `autoSpaceDE` und `autoSpaceDN` wird zwischen Han und lateinischen Buchstaben/Ziffern links und rechts ein Viertel-Geviert eingefügt; lässt sich pro Absatz abschalten.
- Das von der Schrift deklarierte `lineGap` bleibt bei CJK-Schriften außen vor (`base_lh = em_height × 1.298`); lateinische Schriften nutzen `em_height + line_gap` (bei Times etwa `1.15` em).
- CFF-Konturschriften (Noto CJK unter Linux, PingFang unter macOS) besitzen keine `glyf`-Tabelle; beim Subsetting werden kubische Kurven mit 1/500-em-Toleranz in quadratische umgewandelt, sodass die eingebettete Untermenge reines, beim Vergrößern glattes TrueType bleibt.
- Eine unter mehreren Namen referenzierte Schriftdatei wird nur einmal geladen; jede geladene Schriftdatei wird als eine Type0-CID-Schrift nur mit ihren tatsächlich benutzten Glyphen eingebettet.

## Seitenmodell

Die Zeilenhöhe hängt nur von Schriftmetriken und `w:spacing` ab, unabhängig von einer Zeichenfläche.

| Regel | Formel |
|---|---|
| Einfach (`auto` mit 1.0) | `base_lh` je Schrift: CJK-Schriften `1.298 × (ascender − descender) / upem`, lateinische `(ascender − descender + lineGap) / upem` |
| Mehrfach (`auto` Faktor `m`) | `min(snap(f) × m, snap(f × m))` mit `f = base_lh × size` (ohne `docGrid` ist `snap` die Identität, also `f × m`) |
| Mindestens (`atLeast`) | `max(Punktwert, einfacher Abstand)` in pt; hat Vorrang vor `docGrid` |
| Exakt (`exact`) | `Punktwert` in pt; hat Vorrang vor `docGrid` |

- **Höchste Schrift der Zeile**: Die natürliche Höhe einer Zeile ist das größte `size × base_lh` ihrer Glyphen, weshalb rein lateinische Zeilen in einem CJK-Absatz niedriger sind. Leere Absätze übernehmen ihren Grad aus der Absatzmarke (`w:pPr/w:rPr`).
- **`docGrid` (`type="lines"`)**: `snap` rundet auf das nächste ganze Vielfache von `linePitch` auf. Bei 18-pt-Raster und 11-pt-SimSun rücken einfach, 1.5-fach und doppelt um 18, 27 bzw. 36 pt vor; 10.5-pt-Microsoft YaHei in einem 15.55-pt-Raster nimmt bei allen drei Faktoren zwei Raster (31.1 pt). Ein `docGrid` mit `linePitch`, aber ohne `w:type`, rastet nicht ein.
- **Umbruchsteuerung**: Die Schusterjungen-/Hurenkinderregelung belässt mindestens zwei Zeilen auf jeder Seite des Umbruchs. Benachbarte Absätze auf derselben Seite stehen im Abstand `max(prev.after, next.before)`; `before` entfällt, wenn ein Absatz natürlich auf eine neue Seite läuft, und aufgeschobenes `after` wird am Seitenwechsel zurückgesetzt.
- **Tabellenfluss**: Zeilen teilen sich am unteren Seitenrand nach Restplatz, außer bei `cantSplit` oder `exact` `trHeight` (diese wandern als Ganzes auf die nächste Seite, sofern sie nicht höher als eine Seite sind). Führende `tblHeader`-Zeilen wiederholen sich auf jeder Seite. Der Zeilenabstand in `tblStyle` `pPr` überschreibt `docDefaults`, sofern Absatz oder sein `pStyle` kein `w:line` setzt.
- **Leader und Baselines**: `w:leader="dot"` liegt auf einem am Seitenursprung `x=0` verankerten Raster mit Abstand `round(advance × 20) / 20` pt; jeder Punkt endet vor dem Zielpunkt. In Tabellenzellen liegt die Baseline jeder Zeile bei `max((font_lh + ascent − descent) / 2, ascent)` unter der Oberkante der Zeilenbox.

## Bekannte Abweichungen

| Bereich | Stand |
|---|---|
| Abschnittsposition in `bug65649` | Gesamtseitenzahl stimmt mit Word überein (177), aber die Überschrift von Abschnitt 6 fällt auf Seite 87 statt auf Seite 88 wie bei Word. |
| Fußnoten in Tabellenzellen | Fußnotenverweise in Zellen werden nicht dem Fußnotenbereich der Seite zugeordnet; 5 von 6 Fußnoten in `bug65649` landen auf den Seiten wie bei Word. |
| Vertikale Tabellenposition (`zh-table`) | Der Zeilenabstand liegt nahe an Word (18.49 gegenüber 18.48 pt) und Seite 1 stimmt zu 98.09 %, doch kumulierte Differenzen von rund 0.5 pt schieben die Zeile mit der Aufschrift `行24` auf die nächste Seite (Durchschnitt 97.53 % im Dokument). |
| Spaltenbreiten | Aufgelöste Spaltenbreiten weichen bei manchen Tabellen um 1–10 pt von Word ab. |
| Baseline der Kopfzeile | Kopfzeilen-Baselines liegen 0.2–2.6 pt unter denen von Word. |
| Wasserzeichen und Formen in Kopfzeilen | Werden übersprungen statt gezeichnet. |
| Bidirektionaler Text und komplexes Shaping | Zeichen behalten die Dokumentreihenfolge; Arabisch und indische Schriften werden weder verbunden noch umsortiert. |
| Über Seiten getrennte `vMerge`-Zellen | `vMerge`-Abschnitte über Seitengrenzen werden nach Restplatz platziert, ohne spezielles Folgeseitenlayout. |

## Repository-Struktur

| Pfad | Inhalt |
|---|---|
| `crates/ream-core` | Konvertierungs-Engine: ZIP/XML-Einlesen, Stil- und Themenmodell, Schriftarten, Layout, Subsetting und PDF-Writer. |
| `crates/ream-cli` | `ream` CLI-Oberfläche (`convert`, `parse`). |
| `samples/manual` | Manuelle `.docx`-Beispiele (Hauptverzeichnis und `latin/`), XML-Quelle von `zh-sample` in `src/`. |
| `samples/word-ref/manual` | Word-Referenz-PDFs zu den Beispielen (versioniert für Vergleiche ohne Word). |
| `samples/README.md` | Übersicht der Beispiele, geprüften Verhalten und Zusammensetzung des Korpus. |
| `samples/corpus` | Öffentlicher Apache-POI-Korpus (nicht versioniert; Abruf über `python scripts/fetch-corpus.py` aus `samples/corpus.txt`). |
| `scripts` | Korpus-Download und -Prüfung, Überlappungsvergleich, Word-PDF-Export und `cargo`-Wrapper. |
| `docs/assets` | SVG-Diagramme und Word-Vergleichsbilder im README. |
| `docs/i18n` | README-Übersetzungen sowie vereinfacht-chinesische Fassungen von Richtlinien und Changelog. |
| `.github/workflows` | `ci.yml`: Formatierung, Clippy, Release-Tests, Build und 2-MB-Größenprüfung. |

## Mitwirken

Lies [CONTRIBUTING.md](../../CONTRIBUTING.md) für Build-Konfiguration, das Hinzufügen manueller Beispiele, Codierungsregeln (Kommentare und CLI auf Englisch, kein `unsafe`) und CI-Prüfungen.

Sicherheitsberichte folgen [SECURITY.md](../../SECURITY.md), Verhaltensregeln folgen [CODE_OF_CONDUCT.md](../../CODE_OF_CONDUCT.md), und veröffentlichte wie unveröffentlichte Änderungen stehen in [CHANGELOG.md](../../CHANGELOG.md).

Welches Verhalten jedes manuelle Beispiel isoliert prüft, steht in [samples/README.md](../../samples/README.md).

## Lizenz

Doppellizenziert unter MIT oder Apache-2.0, nach Wahl. Volltexte: [LICENSE-MIT](../../LICENSE-MIT) · [LICENSE-APACHE](../../LICENSE-APACHE)<br>
Copyright (c) 2026 Tan Lei

## Star history

<div align="center">

[![Star history](https://api.star-history.com/svg?repos=tanlei888/ream&type=Date)](https://github.com/tanlei888/ream/stargazers)

</div>
