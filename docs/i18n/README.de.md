<div align="center">

[English](../../README.md) | [简体中文](README.zh-CN.md) | [繁體中文](README.zh-TW.md) | [日本語](README.ja.md) | [한국어](README.ko.md) | [Español](README.es.md) | [Français](README.fr.md) | **Deutsch** | [Русский](README.ru.md) | [Português (BR)](README.pt-BR.md)

# Ream

**Deterministische `.docx`-zu-`.pdf`-Umwandlung in einem einzigen Binary.**

Kein Office. Kein LibreOffice. Kein Chromium. Kein Skia. Kein Typst.

[![CI](https://github.com/tanlei888/ream/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/tanlei888/ream/actions/workflows/ci.yml)
[![License](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue.svg)](#lizenz)
[![Rust](https://img.shields.io/badge/rust-stable%20%C2%B7%20edition%202021-dea584.svg)](https://doc.rust-lang.org/edition-guide/rust-2021/)
[![Platforms](https://img.shields.io/badge/platforms-Windows%20%7C%20macOS%20%7C%20Linux-lightgrey.svg)](#build)
[![Runtime dependencies](https://img.shields.io/badge/runtime%20dependencies-none-brightgreen.svg)](#build)
[![Binary](https://img.shields.io/badge/binary-751%20KB-success.svg)](#messungen)
[![Translations](https://img.shields.io/badge/translations-10-blueviolet.svg)](#übersetzungen)

[Inhalt](#inhalt) · [Build](#build) · [Nutzung](#nutzung) · [Schriften](#schriften) · [Messungen](#messungen) · [Bekannte Abweichungen](#bekannte-abweichungen) · [Mitwirken](#mitwirken)

</div>

---

Ream rendert `.docx` mit einem einzigen statischen Binary nach PDF. Es bringt eigenen ZIP-Leser, OOXML-Parser, Zeilenumbruch, TrueType-Subsetter und PDF-Schreiber mit; der Rechner braucht weder Office noch LibreOffice, Chromium, Skia oder Typst, und das Release-Binary bleibt unter 2 MB.

## Inhalt

- [Umfang](#umfang)
- [Build](#build)
- [Nutzung](#nutzung)
- [Schriften](#schriften)
- [Messungen](#messungen)
- [Seitenmodell](#seitenmodell)
- [Bekannte Abweichungen](#bekannte-abweichungen)
- [Repository-Aufbau](#repository-aufbau)
- [Übersetzungen](#übersetzungen)
- [Mitwirken](#mitwirken)
- [Lizenz](#lizenz)
- [Sternverlauf](#sternverlauf)
## Umfang

| Eingabe | Ausgabe |
|---|---|
| `.docx`-Pakete von Word, LibreOffice oder anderen OOXML-Werkzeugen | PDF 1.7, ein CID-Font je verwendeter Schrift, Glyphen-Teilmengen eingebettet |
| Dokumente bis zu mehreren hundert Seiten mit Abschnitten, Tabellen, Kopf- und Fußzeilen | Text, Rahmen, Schattierung, Inline-Bilder, Kopf- und Fußzeilen, Seitenzahlfelder |

Bewusst außerhalb des Umfangs: VBA, verschlüsselte Pakete, Überarbeitungsmarkierungen im Originalzustand, `OMML`-Formeln als Grafik, freie Formen und Textfluss um Objekte, EMF/WMF/GIF-Bilder.

Hyperlinks aus `w:hyperlink` werden zu Link-Anmerkungen über demselben Rechteck wie der Text. Links mit Anker (`w:anchor`) öffnen die Seite, auf der die Textmarke steht.

## Build

```
cargo build --release
```

Das Binary liegt unter `target/release/ream` (unter Windows `ream.exe`). Das Release-Profil setzt `opt-level="z"`, LTO, `codegen-units=1`, `strip` und `panic=abort`; die Größe beträgt 769.024 B.

Rust stable, edition 2021. `scripts/cargo.ps1` stellt den rustup-Pfad wieder her und reicht seine Argumente weiter, für Shells ohne geerbte Toolchain-Umgebung. Enthält der Projektpfad unter Windows Nicht-ASCII-Zeichen, muss `target-dir` auf einen ASCII-Pfad zeigen, sonst scheitert lld beim Linken; diese Einstellung gehört in eine lokale `.cargo/config.toml` und wird nicht versioniert.

## Nutzung

```
ream convert input.docx output.pdf
ream parse input.docx
ream --help
ream --version
```

`convert` akzeptiert:

| Option | Bedeutung |
|---|---|
| `--font <path>` | Schriftdatei (`.ttf`, `.ttc`, `.otf`). Standard sind die Plattform-Kandidaten, danach `REAM_FONT` |
| `--size <pt>` | Größe, wenn das Dokument keine angibt; 10,5 pt |
| `--single` | Eine Schrift für alle Zeichen, für den Glyphenvergleich mit Word |

`parse` meldet Strukturzahlen, ohne ein PDF zu schreiben. Beide Befehle geben eine Statistikzeile aus: Seiten, Zeilen, Glyphen, Tabellen, Bilder, Schriften, Bytes und Zeiten je Stufe.

## Schriften

Die Schriftnamen stammen aus dem Dokument: `rFonts` in `styles.xml`, danach `fontScheme` aus `theme1.xml` (`latin`, `ea`, `script="Hans"`, `"Hant"`, `"Jpan"`, `"Hang"`). Die Auflösung folgt der chinesischen Alias-Tabelle (SimSun, SimHei, KaiTi, FangSong, Microsoft YaHei, DengXian, Times, Arial, Calibri), dann einem bei Bedarf aufgebauten Verzeichnisindex, der beim Kaltstart etwa 6 ms kostet.

- CJK- und Latin-Zeichen eines Runs dürfen verschiedene Schriftschnitte nutzen: jedes Zeichen wird klassifiziert und belegt einen eigenen Platz, mit Rückfall auf die Zweitschrift und dann auf die Standardschrift, wenn ein Glyph fehlt.
- Zeichen, die keine gewählte Schrift zeichnen kann, fallen auf skriptspezifische Systemschriften zurück (Hangul, Thai, Devanagari, Hebräisch, Arabisch, Symbole), bei Bedarf geladen. Rechts-nach-links- und Kursivschriften behalten die Zeichenreihenfolge des Dokuments; umsortiert oder geformt wird nichts.
- Han-Text und lateinische Buchstaben oder Ziffern erhalten beidseitig ein Viertelgeviert Abstand nach `autoSpaceDE` und `autoSpaceDN`; Absätze können das abschalten.
- Ist `a:ea` im Design leer, wählt die ostasiatische Auflösung zuerst `<a:font script="...">` anhand von `w:themeFontLang` `w:eastAsia` (`ja` → `Jpan`, `ko` → `Hang`, `zh-TW`/`zh-HK`/`zh-MO` → `Hant`, `zh` → `Hans`); `script="Hans"` gilt nur als Rückfall für Chinesisch. Fehlt `MS Mincho`, wird auf `MS Gothic` mit gleichen Maßen und JIS-Abdeckung zurückgegriffen.
- Die `lineGap` der Schrift zählt nicht zur Zeilenhöhe: Word rechnet nur mit Ober- und Unterlänge, eine Schrift mit deklariertem Abstand (SimSun, Times) wird also nicht höher.
- Han-Text in einem Run, der nur eine lateinische Schrift nennt, wird mit der Han-Schrift der Plattform gezeichnet; deren Metriken bestimmen die Zeilenhöhe.
- Die Zeilenhöhe ist `(ascender - descender) / upem` der Schrift des ersten Zeichens, multipliziert mit der Word-Reservekonstante.
- CFF-Konturen (Noto CJK unter Linux, PingFang unter macOS) haben keine `glyf`-Tabelle. Der Subsetter wandelt kubische Kurven mit 1/500-em-Toleranz in quadratische um und gibt TrueType aus, sodass ein 72-pt-Glyph vergrößert glatt bleibt.
- Eine von mehreren Namen referenzierte Schriftdatei wird einmal geladen; jeder Schriftschnitt wird ein Type0-CID-Font mit eigenem Subset.

## Messungen

| Element | Ziel | Aktuell |
|---|---|---|
| Release-Binary | ≤ 2 MB | 769.024 B |
| 14 Seiten, 12.572 Glyphen, 3 Schriften | ≤ 60 ms | 49,0 ms |
| 1 Seite, 291 Glyphen, 5 Schriften | — | 34,5 ms |
| 1 Seite, zwei Bilder, 59 Glyphen | — | 28,6 ms |
| 2 Seiten mit Kopf- und Fußzeile, 1.110 Glyphen | — | 18,4 ms |
| 1 Seite, Logo in der Kopfzeile, 312 Glyphen | — | 16,4 ms |
| 1 Seite, Tabstopps, 344 Glyphen | — | 28,1 ms |
| Spitzen-Resident-Speicher | ≤ 30 MB | 23,5 MB |
| Ausgabe, 14 Seiten Chinesisch, ein Schriftschnitt | ≤ 5× Eingabe + 120 KB | 65.505 B aus 38.160 B |
| Seitenzahl gegen Word-Export (gleiche Schrift per `--font`) | ≥ 90 % Übereinstimmung | 18/18 Seitenzahlen stimmen; mittlere Zeichenüberlappung pro Seite 99,86 % (17/18 Dokumente bei 100,00 %) |
| Korpus, 128 öffentliche Dokumente | — | 115 konvertiert, 13 als fehlerhaft abgelehnt, 55,5 ms im Mittel |
| Korpus-Seitenzahl (15 Dokumente mit Word-Referenz-PDF) | — | 15/15 stimmen mit Word überein |

Gemessen mit `python scripts/paginate-compare.py samples/manual --ref samples/word-ref/manual --font C:\Windows\Fonts\msyh.ttc` (ohne `--single`), verglichen werden Zeichenmultimengen ohne Leerzeichen pro Seite (Sørensen–Dice). Ohne `--font` (eingebaute Schriftauflösung) fallen die Werte auf diesem Rechner identisch aus: 18/18 Seitenzahlen und 99,86 % mittlere Überlappung.

Die Zeiten umfassen Schriftladen, Parsen, Layout, Subsetting und Schreiben, ohne Prozesserzeugung. Der Kaltstart liegt auf dem Entwicklungsrechner bei 50–70 ms, dominiert von der Sicherheitssoftware beim Scannen des Binaries, und wird getrennt berichtet.

## Seitenmodell

Die Zeilenhöhe hängt nur von Schriftmetriken und `w:spacing` ab.

| Regel | Wert |
|---|---|
| Einfach | 1,1499 em für Times-Metriken, 1,298 × CJK-Metriken, multipliziert mit der Schriftgröße |
| Mehrfach (`auto`) | einfacher Zeilenabstand × Faktor |
| Mindestens (`atLeast`) | der größere Wert aus Punktzahl und einfachem Abstand |
| Exakt (`exact`) | die Punktzahl |

`docGrid` mit `type="lines"` rundet die Zeile auf das nächste ganze Vielfache von `linePitch` auf. Ein Mehrfachabstand liegt zwischen zwei Kandidaten, dem Raster mal Faktor und der skalierten Höhe aufgerundet, und Word nimmt den kleineren. Gegen Word gemessen: 11 pt SimSun in 18 pt rückt 18 pt vor, 27 pt bei 1,5 und 36 pt bei doppelt; 10,5 pt Microsoft YaHei in 15,55 pt belegt bei allen drei Faktoren zwei Raster. `exact` und `atLeast` heben das Raster auf.

Jede Zeile übernimmt die Höhe der größten Schrift, die sie enthält; eine rein lateinische Zeile ist daher niedriger als eine CJK-Zeile im selben Absatz. Hurenkind- und Schusterjungenkontrolle hält zwei Zeilen des Absatzes beiderseits eines Seitenumbruchs zusammen.

Benachbarte Absätze auf derselben Seite trennen sich durch max(nachher des ersten, vorher des zweiten) statt der Summe; der Abstand vor einem Absatz entfällt beim natürlichen Seitenumbruch.

Tabellenzeilen werden am Seitenende nach verbleibendem Platz geteilt; Zeilen mit `exact`-`trHeight` oder `cantSplit` wandern ganz, außer die Zeile ist höher als eine Seite.

Innerhalb von Tabellenzellen folgt der Zeilenabstand denselben `w:spacing`-Regeln. `tcBorders` setzt Rahmenbreiten je Kante einschließlich `nil`; der Text umbricht innerhalb der Innenflächen der linken und rechten Rahmen. Vertikale Verbünde über mehrere Zeilen (`w:vMerge`) teilen die Zeilenhöhen der Gruppe und lassen innere horizontale Linien zwischen den verbundenen Zeilen weg. Die Absatzformatierung des Tabellenstils (`pPr` aus `tblStyle` oder Standardtabellenstil) setzt ihren Zeilenabstand gegenüber `docDefaults` durch, sofern der Absatz oder sein Absatzstil `w:line` nicht selbst festlegt. Punktlinien (`w:leader="dot"`) folgen einem am Seitenursprung verankerten Raster mit dem auf Twips gerundeten Breitenmaß des Punkts; jeder Rasterplatz endet vor dem ausgerichteten Text. In Tabellenzellen zentriert die Basislinie jeder Zeile den Einfachzeilen-Kasten vertikal (`(font_lh + ascent - descent) / 2`) statt nur den Aufstieg des ersten Zeichens zu nutzen.

## Bekannte Abweichungen

| Bereich | Stand |
|---|---|
| `bug65649` (16 Abschnitte, 21 Tabellen) | Seitenzahl stimmt mit Word überein (177); die Überschrift von Abschnitt 6 steht auf Seite 87 statt auf Words Seite 88 |
| Fußnoten in Tabellen | Verweise in Tabellenzellen sind noch nicht dem Seitenfußnotenbereich zugeordnet; 5 von 6 Fußnoten in `bug65649` stehen auf Words Seiten |
| `cantSplit` | Zeilen bleiben ganz; der Korpus enthält 5 solche Zeilen |
| Tabellen-Vertikallage | Zeilenabstand in `zh-table` stimmt mit Word (18,49 vs 18,48 pt), Basislinie von `行1` liegt 2,64 pt über Word (288,53 vs 291,17); durch ca. 0,5 pt Zeilenhöhenunterschiede in früheren Zeilen rutscht Zeile 24 auf die nächste Seite (97,53 % Zeichenüberlappung pro Seite) |
| Spaltenbreiten von Tabellen | 1–10 pt neben Words aufgelösten Breiten |
| Kopfzeilen-Grundlinie | 0,2–2,6 pt unter der von Word |
| Wasserzeichen, Formen in Kopfzeilen | übersprungen |
| Bidirektionaler Text, komplexe Formung | Zeichen behalten die Reihenfolge des Dokuments; Arabisch und indische Schriften werden nicht verbunden oder umsortiert |

## Repository-Aufbau

| Pfad | Inhalt |
|---|---|
| `crates/ream-core` | ZIP-Container, OOXML-Parsing, Layout, Subsetting, PDF-Ausgabe |
| `crates/ream-cli` | Kommandozeilen-Frontend `ream` |
| `samples/manual` | Handgeschriebene Beispiele mit Word-Referenz-PDFs |
| `samples/corpus` | Öffentlicher Apache-POI-Korpus, geladen über `python scripts/fetch-corpus.py`, nicht versioniert |
| `scripts` | Regressions-, Vergleichs- und Diagnoseskripte |
| `docs` | Machbarkeitsbasis, Messungen je Runde, Entwurfsnotizen |
| `docs/i18n` | Übersetzungen von README und Richtlinien, eine Datei je Sprache |
| `docs/evidence` | Gerenderte Bilder, auf die die Messungen verweisen |

## Übersetzungen

[English](README.md) · [简体中文](docs/i18n/README.zh-CN.md) · [繁體中文](docs/i18n/README.zh-TW.md) · [日本語](docs/i18n/README.ja.md) · [한국어](docs/i18n/README.ko.md) · [Español](docs/i18n/README.es.md) · [Français](docs/i18n/README.fr.md) · [Deutsch](docs/i18n/README.de.md) · [Русский](docs/i18n/README.ru.md) · [Português (BR)](docs/i18n/README.pt-BR.md)

## Mitwirken

Siehe [CONTRIBUTING.md](../../CONTRIBUTING.md). Sicherheitsmeldungen folgen [SECURITY.md](../../SECURITY.md). Änderungen stehen in [CHANGELOG.md](../../CHANGELOG.md).

## Lizenz

MIT OR Apache-2.0, nach Wahl. Volltexte in `LICENSE-MIT` und `LICENSE-APACHE`.

## Sternverlauf

[![Sternverlauf](https://api.star-history.com/svg?repos=tanlei888/ream&type=Date)](https://star-history.com/#tanlei888/ream&Date)

