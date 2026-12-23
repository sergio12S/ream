<div align="center">

<img src="../assets/logo.svg" width="112" alt="Ream logo">

# Ream

**Conversion déterministe de `.docx` en `.pdf` dans un seul binaire natif.**

Moteur de mise en page en Rust pur, sous-ensembleur TrueType/CFF et générateur PDF 1.7 — sans Office, LibreOffice ni navigateur.

[![CI](https://github.com/tanlei888/ream/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/tanlei888/ream/actions/workflows/ci.yml) [![License: MIT OR Apache-2.0](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue)](../../LICENSE-MIT) [![Binary size](https://img.shields.io/badge/binary-751%20KiB-blue)](#mesures) [![Rust](https://img.shields.io/badge/rust-stable%20%C2%B7%20edition%202021-orange?logo=rust)](https://www.rust-lang.org/) [![Unsafe code](https://img.shields.io/badge/unsafe-forbidden-success)](../../Cargo.toml)

[English](../../README.md) | [简体中文](README.zh-CN.md) | [繁體中文](README.zh-TW.md) | [日本語](README.ja.md) | [한국어](README.ko.md)<br>
[Español](README.es.md) | **Français** | [Deutsch](README.de.md) | [Русский](README.ru.md) | [Português (BR)](README.pt-BR.md)

[Fonctionnalités](#fonctionnalités) · [Architecture](#architecture) · [Démarrage rapide](#démarrage-rapide) · [Mesures](#mesures) · [Pagination](#modèle-de-pagination) · [Limites connues](#limites-connues)

</div>

---

Ream convertit `.docx` en PDF 1.7 à partir d'un binaire de publication dépouillé de **769,024 B (751 KiB)**. Mise en page, césure, résolution des polices, sous-ensemblage et écriture PDF résident dans `ream-core`, qui ne lie que **4 crates directs** (`zip` avec deflate uniquement, `quick-xml`, `ttf-parser`, `miniz_oxide`) et `16` crates au total dans son arbre de dépendances normal. L'espace de travail impose `unsafe_code = "forbid"`, et des conversions répétées du même fichier avec les mêmes polices produisent des PDF identiques au octet près.

![Word vs Ream on page 1 of zh-10p](../assets/preview-word-vs-ream.png)

À gauche : PDF de référence exporté par Word (`ExportAsFixedFormat`). À droite : binaire de publication Ream avec la résolution de polices par défaut (sans `--font`). Les deux pages portent les mêmes caractères non blancs ; le nombre de pages concorde sur les 14 pages de `zh-10p`.

## Fonctionnalités

| Domaine | Prise en charge |
|---|---|
| Structure du document | Sections multiples avec taille de page, marges et orientation propres (`sectPr`) ; `docDefaults` et héritage des styles de paragraphe, caractère et tableau via `basedOn`. |
| Style des caractères | Taille, couleur, gras, italique, soulignement et barré pour les textes latins, CJK et multilingues. |
| Typographie et écritures | Sélection par caractère d'emplacements CJK/latin, `rFonts` et `fontScheme` de `theme1.xml` (polices de script `themeFontLang`), règles kinsoku de fin de ligne, espacement de 1/4 cadratin `autoSpaceDE`/`autoSpaceDN`. |
| Tableaux | Héritage de `tblStyle` et du style de tableau par défaut, `gridSpan`, `vMerge`, `tcBorders` par bord (dont `nil`), `tcMar`/`tblCellMar`, trame de fond de cellule, `trHeight` (`atLeast`/`exact`), `cantSplit` et répétition des lignes `tblHeader`. |
| Espacement et sauts | `w:spacing` `auto`/`atLeast`/`exact`, accrochage à la grille `docGrid` (`type="lines"`), contrôle des lignes veuves et orphelines, espacement `max(after, before)` entre paragraphes, alignements gauche/centre/droite/justifié, tabulations et points de conduite. |
| En-têtes, pieds de page et champs | En-têtes et pieds de page par défaut, première page et pair/impair (`titlePg`, `evenAndOddHeaders`), notes de bas de page placées en bas de la page de référence, champs `PAGE`, `NUMPAGES` et `PAGEREF`. |
| Images | JPEG incorporé directement en DCTDecode sans ré-encodage ; PNG 8 bits non entrelacé (RVB/RGBA) décodé puis incorporé. |
| Sortie PDF | PDF 1.7, une police Type0 CID par fonte incorporée avec sous-ensemble `glyf` (contours CFF convertis en quadratiques TrueType), flux FlateDecode. |

**Exclusions assumées :** macros VBA, packages chiffrés, rendu tel quel du suivi des modifications, composition mathématique OMML, formes flottantes et habillage du texte, images EMF/WMF/GIF, réordonnancement bidirectionnel et mise en forme complexe des écritures arabe et indiennes.

Les éléments `w:hyperlink` produisent des annotations de lien URI sur le rectangle du texte ; les liens d'ancrage (`w:anchor` et signets du sommaire) pointent vers la page contenant le signet.

## Architecture

La conversion suit un pipeline linéaire dans `ream-core/src` ; `lib.rs` orchestre le chargement des polices et la mise en page n'appelle aucune API graphique du système.

![Ream conversion pipeline](../assets/architecture.svg)

| Module | Responsabilité |
|---|---|
| `container.rs` · `xml.rs` | Lecture des entrées ZIP via `zip` (fonctionnalité deflate uniquement) et fonctions utilitaires XML bâties sur `quick-xml`. |
| `doc.rs` | Analyse du corps, des tableaux, des en-têtes/pieds de page et des notes en runs, paragraphes, lignes et sections. |
| `styles.rs` · `theme.rs` | Cascade de styles (chaînes `basedOn`, `docDefaults`, `tblStyle`) et résolution du `fontScheme` de `theme1.xml` par script. |
| `model.rs` | Structures de document en mémoire partagées par l'analyseur, le moteur de mise en page et l'écrivain PDF. |
| `font.rs` | Table d'alias, index paresseux du répertoire des polices, repli `rFonts`, recherche par `themeFontLang` et métriques par fonte (`em_height`, `ascent`, `descender`, `line_gap`). |
| `layout.rs` | Césure, kinsoku, accrochage à la grille, interlignage et justification, pagination, tableaux, notes, tabulations, conduites et position des lignes de base. |
| `subset.rs` | Sous-ensemble `glyf` TrueType et conversion de courbes cubiques CFF en quadratiques avec une tolérance de 1/500 em, émettant des contours TrueType. |
| `image.rs` · `pdf.rs` | Détection et décodage JPEG/PNG, graphe d'objets PDF 1.7, flux de contenu, incorporation Type0 CID et annotations de liens. |

### Invariants de conception

- **Double passe conditionnelle** : la première passe relève les pages des signets et la seconde ne s'exécute que lorsqu'il existe des références `PAGEREF`.
- **Ordre d'itération déterministe** : noms de polices, ensembles de caractères et identifiants de glyphes utilisés passent par `BTreeSet`/`BTreeMap` ; 18/18 échantillons manuels ont produit le même SHA-256 sur deux exécutions consécutives.
- **Surface de dépendances réduite** : 4 crates directs ; `zip` avec `default-features = false` et seulement `deflate` activé ; `unsafe_code` interdit dans tout le workspace.

## Démarrage rapide

### Compilation

Nécessite Rust stable (edition 2021). À la racine du dépôt :

```sh
cargo build --release
# target/release/ream (.exe on Windows)
```

Le profil de publication utilise `opt-level="z"`, LTO, `codegen-units=1`, `strip` et `panic="abort"` et donne 769,024 B. `scripts/cargo.ps1` rétablit l'environnement rustup et transmet les arguments pour les shells qui n'héritent pas de `RUSTUP_HOME`. Sous Windows, un chemin de projet contenant des caractères non ASCII fait échouer l'édition de liens lld ; placez `target-dir` vers un dossier ASCII dans un `.cargo/config.toml` non suivi.

### CLI

```sh
ream convert input.docx output.pdf
ream parse input.docx
ream --help
ream --version
```

| Option | Rôle |
|---|---|
| `--font <path>` | Fichier de police de base (`.ttf`, `.ttc`, `.otf`). Priorité : `--font` > variable d'environnement `REAM_FONT` > liste des candidats de la plateforme. |
| `--size <pt>` | Corps utilisé lorsque le document n'en précise aucun ; par défaut `10.5` pt. |
| `--single` | Utilise une seule police pour tous les caractères, pour comparer glyphe par glyphe avec Word. |

Les candidats de plateforme sont essayés dans l'ordre : DengXian / Microsoft YaHei / SimSun / SimHei sous Windows, PingFang / Hiragino Sans GB sous macOS, Noto Sans CJK / WenQuanYi sous Linux. `parse` affiche les compteurs de structure (paragraphes, tableaux, runs, caractères, noms de polices, corps, couleurs) sans écrire de PDF.

Les deux sous-commandes impriment une ligne de statistiques avec les volumes produits et le temps de chaque étape en millisecondes  (une exécution réelle ; la ligne unique de statistiques est coupée ici pour la lisibilité, médianes dans Mesures) :

```text
$ ream convert samples/manual/zh-10p.docx out.pdf
pages=14 lines=392 glyphs=12572 tables=0 skippedTables=0 images=0 skippedImages=0 fonts=4
  font=69660 bytes pdf=85554 bytes  load=105.3ms(scan=6.1,read=99.2) parse=14.4ms layout=7.4ms
  subset=2.2ms write=22.5ms total=154.5ms
```

### Utilisation en bibliothèque

`ream-core` expose directement `convert` et `parse_file`. Fournissez à `font_path` le chemin d'un fichier `.ttf`, `.ttc` ou `.otf` valide ; les autres polices sont résolues depuis le document et les répertoires système.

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

## Mesures

### Binaire, mémoire et taille de sortie

| Indicateur | Mesuré | Méthode |
|---|---|---|
| Binaire de publication dépouillé | 769,024 B (751.0 KiB) | Profil standard `opt-level="z"` (`cargo build --release`) |
| Crates de dépendances normales (directs / total) | 4 / 16 | Comptage issu de `cargo tree -p ream-core --edges normal` |
| Pic de mémoire résidente (`zh-10p`) | 53.4 MB | Maximum `PeakWorkingSetSize` via `GetProcessMemoryInfo` sur 14 exécutions, polices par défaut |
| Temps horloge du processus (18 échantillons manuels) | 57.8–184.4 ms | Médiane sur 10 exécutions par échantillon, création et sortie du processus comprises |
| Rapport d'octets `pdf` / `docx` (médiane / total) | 0.48 / 0.60 | 115 documents du corpus convertis (rapport maximal par fichier : 4.80) |

### Temps par étape

| Échantillon | Pages / glyphes | Charg. (lect.), ms | Analyse, ms | Mise en p., ms | Sous-ens., ms | Écrit., ms | Total, ms |
|---|---|---|---|---|---|---|---|
| `zh-10p` | 14 / 12,572 | 106.8 (100.2) | 12.9 | 6.55 | 2.4 | 22.2 | **156.1** |
| `zh-toc` | 7 / 5,600 | 22.9 (16.9) | 3.1 | 2.8 | 0.7 | 5.5 | **39.2** |
| `zh-sections` | 5 / 2,349 | 113.2 (106.3) | 14.3 | 0.95 | 0.4 | 3.4 | **134.7** |
| `zh-table` | 2 / 1,067 | 108.8 (102.5) | 12.6 | 0.9 | 0.8 | 3.6 | **129.5** |
| `zh-sample` | 1 / 898 | 17.1 (10.6) | 0.6 | 0.3 | 2.9 | 9.2 | **33.2** |

Médiane de 10 exécutions après 4 échauffements sous Windows, résolution de polices par défaut (sans `--font`). Le chargement des polices est dominé par la lecture disque des collections TTF/TTC (entre parenthèses le temps de lecture pur) ; la mise en page seule des 14 pages de `zh-10p` prend 6.55 ms.

### Fidélité à Word et corpus

| Jeu de test | Résultat |
|---|---|
| Suite manuelle (18 échantillons avec PDF de référence Word) | Nombre de pages identique pour **18/18** ; recouvrement moyen par page des multiensembles de caractères non blancs **99.86%** (17/18 à 100.00 %, `zh-table` à 97.53 %) |
| Corpus public (128 fichiers Apache POI / ClusterFuzz) | **115** convertis en PDF valides (`pdf-fail=0`) ; **13** archives ZIP corrompues rejetées à l'analyse EOCD/CDFH ; **0** panic ; temps interne moyen de **51.8 ms** (médiane de 3 exécutions à chaud) |
| Sous-ensemble du corpus avec PDF Word (15 documents) | **15/15** nombres de pages identiques à Word |
| `bug65649` (16 sections, 21 tableaux) | **177** pages, comme Word ; le titre de la section 6 tombe page 87 (Word : 88) |
| Déterminisme de sortie (SHA-256 du PDF) | **18/18** identiques à l'octet sur deux exécutions consécutives |

![Detail crops](../assets/detail-crops.png)

### Reproduire les chiffres

```sh
cargo build --release
python scripts/paginate-compare.py samples/manual --ref samples/word-ref/manual
cargo test --release
cargo clippy --release --all-targets -- -D warnings
```

`paginate-compare.py` compare page par page les multiensembles de caractères non blancs (Sørensen–Dice) avec les PDF suivis dans `samples/word-ref/manual/` et cherche le binaire dans `target/release/ream` sauf si `REAM_EXE` est défini. Sur cette machine, la résolution par défaut donne les mêmes chiffres que `--font C:\Windows\Fonts\msyh.ttc` (18/18 pages, 99.86% de recouvrement moyen). Le corpus n'est pas suivi : téléchargez-le avec `python scripts/fetch-corpus.py` puis lancez `python scripts/corpus-convert.py` (qui lit aussi `REAM_EXE`) pour reproduire les lignes du corpus. Le rôle de chaque échantillon est décrit dans `samples/README.md`.

## Polices

Les polices sont résolues caractère par caractère, et non par document ou par run.

1. **Déclaration du document** : `w:rFonts` du run, hérité via la chaîne `rStyle`/`pStyle` et `docDefaults`, puis `fontScheme` de `theme1.xml` (`latin`, `ea` et `<a:font script="Hans|Hant|Jpan|Hang">`).
2. **Langue de script du thème** : quand `a:ea` est vide, `<a:font script="...">` est choisi d'après `w:themeFontLang` `w:eastAsia` (`ja` → `Jpan`, `ko` → `Hang`, `zh-TW`/`zh-HK`/`zh-MO` → `Hant`, `zh` → `Hans`) ; `Hans` ne sert de repli qu'au chinois.
3. **Du nom au fichier** : la table d'alias chinois/latins (`宋体`, `微软雅黑`, `ＭＳ 明朝`, Times, Arial, Calibri…) est consultée en premier, suivie d'un index paresseux des répertoires système (~6 ms au premier balayage).
4. **Repli par couverture des glyphes** : les glyphes manquants vont à la police secondaire, puis à Microsoft YaHei et SimSun pour les hanzi (`MS Mincho` recourt à `MS Gothic` si absente), puis à des fontes chargées à la demande pour les autres écritures (hangûl, thaï, devanâgarî, hébreu, arabe, symboles).

- Les hanzi et les lettres/chiffres latins d'un même run peuvent utiliser des fontes différentes et apportent chacun leurs métriques ; un run de hanzi qui ne nomme qu'une fonte latine est dessiné avec la fonte han du système, dont les métriques fixent la hauteur de ligne.
- Un quart de cadratin est inséré de chaque côté entre hanzi et caractères latins selon `autoSpaceDE` et `autoSpaceDN` ; chaque paragraphe peut le désactiver.
- Le `lineGap` déclaré reste hors de l'interligne des fontes CJK (`base_lh = em_height × 1.298`) ; les fontes latines utilisent `em_height + line_gap` (environ `1.15` em pour Times).
- Les contours CFF (Noto CJK sous Linux, PingFang sous macOS) n'ont pas de table `glyf` ; le sous-ensemble convertit les cubiques en quadratiques à 1/500 em de tolérance afin que la fonte incorporée reste du TrueType pur, nette à fort grossissement.
- Un fichier de police cité sous plusieurs noms n'est chargé qu'une fois ; chaque fonte chargée est incorporée comme une Type0 CID ne contenant que ses glyphes utilisés.

## Modèle de pagination

La hauteur de ligne dépend uniquement des métriques de police et de `w:spacing`, sans surface graphique.

| Règle | Formule |
|---|---|
| Simple (`auto` à 1.0) | `base_lh` de chaque fonte : faces CJK `1.298 × (ascender − descender) / upem`, faces latines `(ascender − descender + lineGap) / upem` |
| Multiple (`auto` facteur `m`) | `min(snap(f) × m, snap(f × m))` avec `f = base_lh × size` (se réduit à `f × m` sans `docGrid`) |
| Au moins (`atLeast`) | `max(points, interligne simple)` en pt ; l'emporte sur `docGrid` |
| Exact (`exact`) | `points` en pt ; l'emporte sur `docGrid` |

- **Fonte la plus haute de la ligne** : la hauteur naturelle d'une ligne prend le plus grand `size × base_lh` parmi ses glyphes ; une ligne uniquement latine dans un paragraphe CJK est donc plus basse. Un paragraphe vide prend sa taille de la marque de paragraphe (`w:pPr/w:rPr`).
- **`docGrid` (`type="lines"`)** : `snap` arrondit au `linePitch` entier supérieur. Avec une grille de 18 pt et SimSun 11 pt, simple, 1.5× et double font avancer de 18, 27 et 36 pt ; Microsoft YaHei 10.5 pt dans une grille de 15.55 pt prend deux pas (31.1 pt) pour les trois facteurs. Un `docGrid` avec `linePitch` mais sans `w:type` n'accroche pas.
- **Césure de page** : le contrôle veuves/orphelines garde au moins deux lignes de part et d'autre du saut. Entre paragraphes voisins sur la même page, l'écart vaut `max(prev.after, next.before)` ; `before` est ignoré quand le paragraphe passe naturellement sur une nouvelle page et l'`after` différé est remis à zéro au saut.
- **Flux des tableaux** : les lignes se coupent selon l'espace restant en bas de page sauf `cantSplit` ou `exact` `trHeight` (déplacées entières sauf si elles dépassent une page). Les lignes initiales `tblHeader` se répètent sur chaque page. L'interlignage du `pPr` de `tblStyle` écrase `docDefaults`, sauf si le paragraphe ou son `pStyle` définit `w:line`.
- **Conduites et lignes de base** : `w:leader="dot"` avance sur une grille ancrée à l'origine de la page `x=0` avec un pas de `round(advance × 20) / 20` pt, chaque point devant finir avant la cible. Dans les cellules, la ligne de base de chaque ligne se place à `max((font_lh + ascent − descent) / 2, ascent)` sous le haut de la boîte de ligne.

## Limites connues

| Domaine | État |
|---|---|
| Placement des sections de `bug65649` | Le total de pages concorde avec Word (177), mais le titre de la section 6 arrive page 87 au lieu de la page 88 de Word. |
| Notes de bas de page dans les tableaux | Les appels de note situés dans des cellules ne sont pas rattachés à la zone de notes de la page ; 5 notes sur 6 dans `bug65649` tombent sur les pages de Word. |
| Position verticale des tableaux (`zh-table`) | Le pas de ligne est proche de Word (18.49 contre 18.48 pt) et la page 1 concorde à 98.09 %, mais des écarts cumulés d'environ 0.5 pt poussent la ligne étiquetée `行24` sur la page suivante (moyenne de 97.53 % sur le document). |
| Largeur des colonnes | Certaines largeurs résolues diffèrent de Word de 1 à 10 pt. |
| Ligne de base des en-têtes | Les lignes de base des en-têtes sont 0.2 à 2.6 pt plus basses que chez Word. |
| Filigranes et formes dans les en-têtes | Ignorés au lieu d'être dessinés. |
| Texte bidirectionnel et mise en forme complexe | Les caractères gardent l'ordre du document ; l'arabe et les écritures indiennes ne sont ni liés ni réordonnés. |
| `vMerge` découpé entre deux pages | Les segments `vMerge` à cheval sur une page sont placés selon l'espace restant, sans mise en page dédiée de continuation. |

## Structure du dépôt

| Chemin | Contenu |
|---|---|
| `crates/ream-core` | Moteur de conversion : lecture ZIP/XML, modèle de styles et thème, polices, mise en page, sous-ensemble et écriture PDF. |
| `crates/ream-cli` | Interface CLI `ream` (`convert`, `parse`). |
| `samples/manual` | Échantillons `.docx` manuels (racine et `latin/`), avec la source XML de `zh-sample` dans `src/`. |
| `samples/word-ref/manual` | PDF de référence Word pour les échantillons (versionnés pour comparer sans Word). |
| `samples/README.md` | Index des échantillons, comportements testés et composition du corpus. |
| `samples/corpus` | Corpus public Apache POI (non versionné ; téléchargé par `python scripts/fetch-corpus.py` depuis `samples/corpus.txt`). |
| `scripts` | Téléchargement et vérification du corpus, comparaison de chevauchement, export PDF Word et wrapper `cargo`. |
| `docs/assets` | Schémas SVG et rendus comparatifs avec Word intégrés au README. |
| `docs/i18n` | Traductions du README et versions en chinois simplifié des politiques et du changelog. |
| `.github/workflows` | `ci.yml` : formatage, Clippy, tests release, compilation et contrôle de la taille binaire sous 2 Mo. |

## Contribuer

Lisez [CONTRIBUTING.md](../../CONTRIBUTING.md) pour la compilation, l'ajout d'échantillons manuels, les règles de code (commentaires et CLI en anglais, sans `unsafe`) et la CI.

Les signalements de sécurité suivent [SECURITY.md](../../SECURITY.md), les règles communautaires suivent [CODE_OF_CONDUCT.md](../../CODE_OF_CONDUCT.md) et les changements publiés ou en cours sont listés dans [CHANGELOG.md](../../CHANGELOG.md).

Le comportement isolé par chaque échantillon manuel est détaillé dans [samples/README.md](../../samples/README.md).

## Licence

Double licence MIT ou Apache-2.0, au choix de l'utilisateur. Textes intégraux : [LICENSE-MIT](../../LICENSE-MIT) · [LICENSE-APACHE](../../LICENSE-APACHE)<br>
Copyright (c) 2026 Tan Lei

## Star history

<div align="center">

[![Star history](https://api.star-history.com/svg?repos=tanlei888/ream&type=Date)](https://github.com/tanlei888/ream/stargazers)

</div>
