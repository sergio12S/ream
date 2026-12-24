<div align="center">

<img src="../assets/logo.svg" width="112" alt="Ream logo">

# Ream

**Conversion déterministe de `.docx` en `.pdf` dans un seul binaire natif.**

Moteur de mise en page en Rust pur, sous-ensembleur TrueType/CFF et générateur PDF 1.7 — sans Office, LibreOffice ni navigateur.

[![CI](https://github.com/tanlei888/ream/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/tanlei888/ream/actions/workflows/ci.yml) [![License: MIT OR Apache-2.0](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue)](../../LICENSE-MIT) [![Binary size](https://img.shields.io/badge/binary-828.5%20KiB-blue)](#mesures) [![Rust](https://img.shields.io/badge/rust-stable%20%C2%B7%20edition%202021-orange?logo=rust)](https://www.rust-lang.org/) [![Unsafe code](https://img.shields.io/badge/unsafe-forbidden-success)](../../Cargo.toml)

[English](../../README.md) | [简体中文](README.zh-CN.md) | [繁體中文](README.zh-TW.md) | [日本語](README.ja.md) | [한국어](README.ko.md)<br>
[Español](README.es.md) | **Français** | [Deutsch](README.de.md) | [Русский](README.ru.md) | [Português (BR)](README.pt-BR.md)

[Fonctionnalités](#fonctionnalités) · [Architecture](#architecture) · [Démarrage rapide](#démarrage-rapide) · [Mesures](#mesures) · [Pagination](#modèle-de-pagination) · [Limites connues](#limites-connues)

</div>

---

Ream convertit `.docx` en PDF 1.7 à partir d'un unique binaire allégé de **848,384 o (828.5 Kio)**. Lecture du conteneur, cascade de styles, résolution des polices, mise en page, sous-ensemble et écriture PDF résident dans `ream-core`, qui lie **4 crates directs** (`zip` avec `deflate` seul, `quick-xml`, `ttf-parser` et `miniz_oxide` ; 16 crates externes dans l'arbre de dépendances normales). Avec `unsafe_code = "forbid"` sur tout le workspace et des parcours ordonnés (`BTreeSet`/`BTreeMap`), des conversions répétées de la même entrée avec les mêmes polices donnent des PDF identiques octet pour octet.

![Word vs Ream on page 1 of zh-10p](../assets/preview-word-vs-ream.png)

À gauche : PDF de référence exporté par Word (`ExportAsFixedFormat`). À droite : binaire de publication Ream avec la résolution de polices par défaut (sans `--font`). Les deux pages portent les mêmes caractères non blancs ; le nombre de pages concorde sur les 14 pages de `zh-10p`.

## Fonctionnalités

| Domaine | Prise en charge |
|---|---|
| Structure du document | Sections multiples avec taille de page, marges et orientation propres (`sectPr`) ; `docDefaults` et héritage des styles de paragraphe, caractère et tableau via `basedOn`. |
| Style des caractères | Taille, `w:color` (`auto` interrompt l'héritage de couleur du style), gras, italique, `w:caps`, soulignement et barré sur runs latins, CJK et multialphabet. La couleur s'applique au fond des glyphes, aux contours de gras synthétique et aux filets ; les vraies fontes grasses/italiques sont utilisées quand elles existent, sinon contour PDF et cisaillement. |
| Typographie et écritures | Sélection par caractère d'emplacements CJK/latin, `rFonts` et `fontScheme` de `theme1.xml` (polices de script `themeFontLang`), règles kinsoku de fin de ligne, espacement de 1/4 cadratin `autoSpaceDE`/`autoSpaceDN`. |
| Tableaux | Cascade d'espacement `pPr` du style de tableau, mise en forme de caractères conditionnelle et trame de fond de cellule de `tblStylePr` selon `tblLook` (`wholeTable`, bandes de lignes/colonnes, première/dernière ligne et colonne, cellules d'angle), `gridSpan`, `vMerge`, `tcBorders` par bord dont `nil`, `tcMar`/`tblCellMar`, `trHeight` (`atLeast`/`exact`), `cantSplit` et répétition d'en-tête `tblHeader`. Le placement de `tblInd` suit `compatibilityMode` de `settings.xml` (décalage de la bordure dès la version 15, du texte de la première cellule jusqu'à la version 14), avec alignement horizontal `w:tblPr/w:jc` (`left`, `center`, `right`). |
| Listes et numérotation | Niveaux `abstractNum`/`num` de `word/numbering.xml`, fusion `lvlOverride`, gabarits d'étiquette `w:numPr`, retraits et suffixes `suff` ; formats `decimal`, `decimalZero`, `Letter` majuscule/minuscule, `Roman` majuscule/minuscule et `ordinal`. |
| Espacement et sauts | `w:spacing` `auto`/`atLeast`/`exact`, alignement sur `docGrid` (`type="lines"`), contrôle des veuves et orphelines, pagination `w:keepNext` et `w:keepLines`, `max(after, before)` entre paragraphes adjacents, alignement gauche/centre/droite/justifié, tabulations et points de conduite. |
| En-têtes, pieds de page et champs | En-têtes et pieds de page par défaut, première page et pair/impair (`titlePg`, `evenAndOddHeaders`), notes de bas de page placées en bas de la page de référence, champs `PAGE`, `NUMPAGES` et `PAGEREF`. |
| Images | JPEG incorporé directement en DCTDecode sans ré-encodage ; PNG 8 bits non entrelacé (RVB/RGBA) décodé puis incorporé. |
| Sortie PDF | PDF 1.7 avec flux de contenu FlateDecode, un sous-ensemble Type0 CID par fonte dessinant des glyphes (contours `glyf` et CFF convertis en quadratiques TrueType) portant le nom `BaseFont` PostScript et un préfixe de sous-ensemble de 6 lettres, ainsi qu'annotations de liens URI ou internes. |

**Exclusions assumées :** macros VBA, packages chiffrés, rendu tel quel du suivi des modifications, composition mathématique OMML, formes flottantes et habillage du texte, images EMF/WMF/GIF, réordonnancement bidirectionnel et mise en forme complexe des écritures arabe et indiennes.

Les éléments `w:hyperlink` produisent des annotations de lien URI sur le rectangle du texte ; les liens d'ancrage (`w:anchor` et signets du sommaire) pointent vers la page contenant le signet.

## Architecture

La conversion suit un pipeline linéaire dans `ream-core/src` ; `lib.rs` orchestre le chargement des polices et la mise en page n'appelle aucune API graphique du système.

![Ream conversion pipeline](../assets/architecture.svg)

| Module | Responsabilité |
|---|---|
| `container.rs` · `xml.rs` | Lecture des entrées ZIP via `zip` (fonctionnalité deflate uniquement) et fonctions utilitaires XML bâties sur `quick-xml`. |
| `doc.rs` | Analyse du corps, des tableaux, des en-têtes/pieds de page et des notes en runs, paragraphes, lignes et sections. |
| `styles.rs` · `theme.rs` | Cascade de styles (chaînes `basedOn`, `docDefaults`, `pPr`/`rPr` de `tblStyle` et couches conditionnelles `tblStylePr`) et résolution du schéma de polices `theme1.xml` par écriture. |
| `model.rs` | Structures de document en mémoire partagées par l'analyseur, le moteur de mise en page et l'écrivain PDF. |
| `numbering.rs` | Numérotation des listes depuis `word/numbering.xml` : recherche de niveau, fusion `lvlOverride`, état des compteurs, gabarits d'étiquette, formats et retraits de paragraphe. |
| `font.rs` | Table d'alias, index paresseux du répertoire des polices, repli `rFonts`, recherche par `themeFontLang` et métriques par fonte (`em_height`, `ascent`, `descender`, `line_gap`). |
| `layout.rs` | Césure, kinsoku, accrochage à la grille, interlignage et justification, pagination, tableaux, notes, tabulations, conduites et position des lignes de base. |
| `subset.rs` | Sous-ensemble `glyf` TrueType et conversion de courbes cubiques CFF en quadratiques avec une tolérance de 1/500 em, émettant des contours TrueType. |
| `image.rs` · `pdf.rs` | Détection et décodage JPEG/PNG, graphe d'objets PDF 1.7, flux de contenu, incorporation Type0 CID et annotations de liens. |

### Invariants de conception

- **Double passe conditionnelle** : la première passe relève les pages des signets et la seconde ne s'exécute que lorsqu'il existe des références `PAGEREF`.
- **Ordre d'itération déterministe** : noms de polices, ensembles de caractères et identifiants de glyphes utilisés passent par `BTreeSet`/`BTreeMap` ; 18/18 échantillons manuels ont produit le même SHA-256 sur deux exécutions consécutives.
- **Surface de dépendances réduite et auditable** : 4 crates directs, `zip` avec `default-features = false` et `deflate` seul, `unsafe_code` interdit dans tout le workspace.

## Démarrage rapide

### Compilation

Nécessite Rust stable (edition 2021). À la racine du dépôt :

```sh
cargo build --release
# target/release/ream (.exe on Windows)
```

Le profil de publication active `opt-level="z"`, LTO, `codegen-units=1`, `strip` et `panic="abort"`. Sous Windows, un chemin de projet contenant des caractères non ASCII fait échouer l'édition de liens lld ; réglez `target-dir` vers un dossier ASCII dans un `.cargo/config.toml` non suivi par Git.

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

Les fichiers candidats de la plateforme sont vérifiés dans cet ordre : DengXian / Microsoft YaHei / SimSun / SimHei sous Windows, PingFang / Hiragino Sans GB / Arial Unicode sous macOS, Noto Sans CJK / WenQuanYi Micro Hei / WenQuanYi Zen Hei sous Linux. `parse` affiche les compteurs structurels (paragraphes, tableaux, runs, caractères, noms de polices, tailles, couleurs) sans écrire de PDF.

Exemple de sortie sur une seule exécution (chaque commande affiche une ligne avec les compteurs et durées par étape en ms ; coupée ci-dessous, les durées varient d'une exécution à l'autre et les médianes sont dans Mesures) :

```text
$ ream convert samples/manual/zh-10p.docx out.pdf
pages=14 lines=392 glyphs=12572 tables=0 skippedTables=0 images=0 skippedImages=0 fonts=10
  font=91444 bytes pdf=92223 bytes  load=181.2ms(scan=6.3,read=117.1) parse=9.9ms layout=41.7ms
  subset=4.2ms write=22.6ms total=265.5ms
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
| Binaire de publication dépouillé | 848,384 B (828.5 KiB) | `cargo build --release` sous Windows x86_64 (`opt-level="z"`, LTO, `strip`) |
| Crates normales directs / externes | 4 / 16 | `cargo tree -p ream-core --edges normal` (hors `ream-core` lui-même) |
| Pic de mémoire résidente (`zh-10p`) | 145.9 MB | Maximum de `PeakWorkingSetSize` sur 4 exécutions de préchauffage et 10 mesurées sur `zh-10p`, polices par défaut ; inclut les variantes gras/italique préchargées |
| Temps horloge du processus (18 échantillons manuels) | 195.3–264.5 ms | Temps réel médian par échantillon sur 10 exécutions après 4 de préchauffage, lancement et sortie du processus compris |
| Rapport d'octets `pdf` / `docx` (médiane / total) | 0.47 / 0.63 | Ratio d'octets `pdf/docx` sur les 115 fichiers valides du corpus (médiane et total) ; ratio maximal par fichier 4.80 |

### Temps par étape

| Échantillon | Pages / glyphes | Charg. (lect.), ms | Analyse, ms | Mise en p., ms | Sous-ens., ms | Écrit., ms | Total, ms |
|---|---|---|---|---|---|---|---|
| `zh-10p` | 14 / 12,572 | 173.8 (112.8) | 9.4 | 10.7 | 3 | 23.1 | **232.4** |
| `zh-toc` | 7 / 5,600 | 165.1 (17.2) | 3.2 | 3.3 | 0.7 | 5.3 | **184.3** |
| `zh-sections` | 5 / 2,349 | 175.5 (116.2) | 9.2 | 0.95 | 0.5 | 2.6 | **195.9** |
| `zh-table` | 2 / 1,067 | 170.8 (112.1) | 9.2 | 1 | 0.85 | 3.5 | **192.2** |
| `zh-sample` | 1 / 898 | 156.4 (10.0) | 0.6 | 0.45 | 2.95 | 9.8 | **174.9** |

Médiane de 10 exécutions mesurées après 4 exécutions de préchauffage sous Windows avec résolution par défaut des polices (sans `--font`). Le chargement des polices domine le coût : `load` inclut la lecture de l'index des polices et des fichiers de fonte, et les parenthèses indiquent le seul temps de lecture disque. La mise en page seule de `zh-10p` (14 pages) prend 10.7 ms. `total` est la durée totale du moteur et inclut aussi la couverture des polices et la résolution des emplacements de caractères non détaillés en colonnes.

### Fidélité à Word et corpus

| Jeu de test | Résultat |
|---|---|
| Suite manuelle (18 échantillons avec PDF de référence Word) | 18/18 nombres de pages identiques à Word ; chevauchement moyen par page des caractères non blancs **100.00%** (18/18 documents à 100.00 % sur chaque page) |
| Corpus public (128 fichiers Apache POI / ClusterFuzz) | **115** convertis en PDF valides (`pdf-fail=0`, zéro panic) ; **13** archives ClusterFuzz malformées rejetées à l'analyse EOCD/CDFH du ZIP ; **162.1 ms** de temps moteur moyen par fichier |
| Sous-ensemble du corpus avec PDF Word (15 documents) | **15/15** nombres de pages identiques à Word ; chevauchement moyen de caractères par document **99.08 %** (`55966` obtient 90.98 % en raison du rendu par l'interface de Word du second contrôle `w:showingPlcHdr` ; voir Known gaps) |
| `bug65649` (15 `sectPr`, 21 tableaux) | **177/177** pages ; `ЛОКАЛЬНАЯ СМЕТА № 1–5` commencent aux pages exactes de Word (22, 35, 53, 70, 78) et le n° 6 à la page 87 (Word : 88) ; recouvrement moyen par page **95.28 %** |
| Déterminisme de sortie (SHA-256 du PDF) | **18/18** avec le même SHA-256 sur deux exécutions consécutives en polices par défaut |

![Detail crops](../assets/detail-crops.png)

### Reproduire les chiffres

```sh
cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings
cargo test --release --all
cargo build --release
target/release/ream convert samples/manual/zh-10p.docx out.pdf
```

Compilez avec `cargo build --release` puis exécutez `target/release/ream` (`target/release/ream.exe` sous Windows). Le recouvrement de caractères est l'indice de Sørensen–Dice entre les multiensembles de caractères non blancs extraits de chaque page du PDF Ream et de la page correspondante des PDF Word de référence versionnés dans `samples/word-ref/manual/`. La parité du nombre de pages exige un nombre égal sur les 18 échantillons disposant d'une référence (`zh-scripts.docx` n'a pas de PDF de référence car la mise en forme complexe de l'arabe et des écritures indiennes est hors périmètre). Les durées sont les médianes de 10 exécutions après 4 de préchauffage du binaire de publication. Le corpus public non suivi est listé dans `samples/corpus.txt` (noms de `apache/poi` `test-data/document`, branche `trunk`, à télécharger dans `samples/corpus/`) ; les 15 PDF Word locaux de `samples/word-ref/corpus/` sont facultatifs. Le rôle de chaque échantillon est détaillé dans `samples/README.md`.

## Polices

Les polices sont résolues caractère par caractère, et non par document ou par run.

1. **Déclaration du document** : `w:rFonts` du run, hérité via la chaîne `rStyle`/`pStyle` et `docDefaults`, puis `fontScheme` de `theme1.xml` (`latin`, `ea` et `<a:font script="Hans|Hant|Jpan|Hang">`).
2. **Langue de script du thème** : quand `a:ea` est vide, `<a:font script="...">` est choisi d'après `w:themeFontLang` `w:eastAsia` (`ja` → `Jpan`, `ko` → `Hang`, `zh-TW`/`zh-HK`/`zh-MO` → `Hant`, `zh` → `Hans`) ; `Hans` ne sert de repli qu'au chinois.
3. **Du nom au fichier et aux variantes** : les alias chinois et latins (`宋体`, `微软雅黑`, `ＭＳ 明朝`, Times, Arial, Calibri…) correspondent d'abord à des racines de fichiers, puis un index de répertoire construit paresseusement parcourt les dossiers de polices système. Les fichiers gras, italique et gras-italique (noms `bd`/`b`/`bold`, `i`/`it`/`italic`, `bi`/`z`/`bolditalic`, vérifiés par les indicateurs OS/2 et head) sont préchargés avec les fontes de base.
4. **Couverture des glyphes et repli par écriture** : les caractères absents de la fonte choisie se replient sur la fonte secondaire, puis sur les fontes Han de la plateforme (Microsoft YaHei et SimSun sous Windows), puis sur des fontes par système d'écriture chargées à la demande (hangûl, thaï, devanagari, hébreu, arabe, symboles). Sans `msmincho.ttc`, `MS Mincho` utilise MS Gothic uniquement comme arbitre de couverture : les kanji couverts sont dessinés avec les contours serif de SimSun, tandis que les sinogrammes simplifiés absents du répertoire de MS Gothic passent directement à Microsoft YaHei.

- Les hanzi et les lettres/chiffres latins d'un même run peuvent utiliser des fontes différentes et apportent chacun leurs métriques ; un run de hanzi qui ne nomme qu'une fonte latine est dessiné avec la fonte han du système, dont les métriques fixent la hauteur de ligne.
- Un quart de cadratin est inséré de chaque côté entre hanzi et caractères latins selon `autoSpaceDE` et `autoSpaceDN` ; chaque paragraphe peut le désactiver.
- Le `lineGap` déclaré reste hors de l'interligne des fontes CJK (`base_lh = em_height × 1.298`) ; les fontes latines utilisent `em_height + line_gap` (environ `1.15` em pour Times).
- Les contours CFF (Noto CJK sous Linux, PingFang sous macOS) n'ont pas de table `glyf` ; le sous-ensemble convertit les cubiques en quadratiques à 1/500 em de tolérance afin que la fonte incorporée reste du TrueType pur, nette à fort grossissement.
- Les contours réels gras, italique et gras-italique avancent selon leurs propres métriques sans indicateur synthétique. Une fonte sans variante réelle retombe sur le remplissage plus contour PDF (`2 Tr`, épaisseur `size/35` pt) pour le gras et sur un cisaillement de matrice texte de 0.21 pour l'italique. Les dictionnaires de police ne sont produits que pour les fontes ayant dessiné des glyphes, avec nom `BaseFont` PostScript et préfixe de sous-ensemble déterministe de 6 lettres.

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
- **Sauts de page** : le contrôle des veuves et orphelines conserve au moins deux lignes de part et d'autre d'une coupure. `w:keepLines` déplace à la page suivante le paragraphe tenant sur une page ; `w:keepNext` attache la dernière ligne du paragraphe à la première du bloc suivant, avec prédiction de rupture de chaîne lorsque le paragraphe suivant, à cause de ses propres règles `keepNext` ou de veuves, ne placerait aucune ligne sur la page courante (contrôle par paires pour éviter de vider en cascade un document où presque chaque paragraphe porte `keepNext`). Sur une même page, deux paragraphes adjacents sont espacés de `max(prev.after, next.before)`.
- **Flux des tableaux** : hors `cantSplit` ou `trHeight` `exact`, les lignes se coupent en bas de page aux frontières de lignes entières dans l'espace restant après marges internes haut/bas des cellules (la ligne passe entière à la page suivante sauf si elle dépasse une page). Si le premier segment d'une ligne sur une page ne peut placer au moins une ligne dans chaque cellule ayant encore des lignes, le segment passe entier à la page suivante au lieu de couper la première bande ; si une ligne dépasse toute la zone de texte, une ligne par cellule non terminée est malgré tout avancée à chaque passe pour garantir la terminaison. Les premières lignes `tblHeader` se répètent sur chaque page. Le `before`/`after` et l'interligne du `pPr` du style de tableau remplacent `docDefaults` sauf si le paragraphe ou son `pStyle` déclare la même propriété, et l'`after` du dernier paragraphe d'une cellule s'ajoute à la hauteur de ligne.
- **Tabulations et lignes de base** : `w:leader="dot"` place des points sur une grille ancrée à l'origine de page `x=0` avec un pas de `round(advance × 20) / 20` pt, en retenant chaque point dont l'extrémité précède la cible. Hors `docGrid`, l'interlignage `auto` place la ligne de base à `ascent + (font_lh − ascent − descent) / 2` sous le haut de la boîte de ligne, l'excédent d'interlignage multiple s'ajoutant sous la ligne de base ; sous `docGrid` (`type="lines"`), la boîte em est centrée dans la hauteur de ligne alignée. Les lignes de base des cellules de tableau se situent à `max((font_lh + ascent − descent) / 2, ascent)` sous le haut de la boîte de ligne.

## Limites connues

| Domaine | État |
|---|---|
| Placement des sections de `bug65649` | Le nombre total de pages correspond à Word (177 pages) et les sections 1 à 5 commencent aux pages de Word (22, 35, 53, 70, 78), mais la section 6 (`ЛОКАЛЬНАЯ СМЕТА № 6`) commence page 87 au lieu de la page 88 de Word (recouvrement moyen par page 95.28 %). |
| Notes de bas de page dans les tableaux | Les appels de note de bas de page placés dans des cellules de tableau ne rejoignent pas la zone de notes de la page. |
| Contrôles de contenu à texte d'invite (`w:sdt`) | Les contrôles portant `w:showingPlcHdr` affichent leurs runs `sdtContent` enregistrés. Sur `55966`, l'export PDF de l'interface de Word répète le texte du premier contrôle dans le second (qui contient `<w:br/>` et ne possède pas le style `PlaceholderText`) et supprime le saut de ligne au lieu de dessiner la seconde ligne stockée (1/1 page identique, chevauchement de 90.98 %). |
| Largeur des colonnes | Sur les tableaux manuels à largeur fixe (`zh-table`, `zh-table2`), les bordures verticales restent à moins de 0.15 pt de Word ; le placement `tblInd` selon le mode de compatibilité et `w:jc` place les bordures de `bug65649` page 100 à 0.18–0.33 pt de Word et les bordures externes des tableaux centrés à moins de 0.12 pt. L'ajustement automatique au contenu (`tblLayout="auto"`) n'est pas modélisé : les colonnes proviennent de `tblGrid` et `tcW`, ou d'une répartition égale de `tblW` (ou de la largeur du corps) sans `tblGrid`. |
| Ligne de base du pied | Sur les spécimens de référence à en-tête et pied, les lignes de base des pieds s'écartent de Word de 0.64 à 0.83 pt (écart de y depuis le haut de page, Ream moins Word : `zh-header` +0.64 pt, `zh-sections` +0.81 pt, `zh-first-even` −0.78 pt) ; celles de `zh-toc` diffèrent de 0.08 à 0.16 pt. |
| Filigranes et formes dans les en-têtes | Ignorés au lieu d'être dessinés. |
| Texte bidirectionnel et mise en forme complexe | Les caractères gardent l'ordre du document ; l'arabe et les écritures indiennes ne sont ni liés ni réordonnés. |
| `vMerge` découpé entre deux pages | Les segments `vMerge` à cheval sur une page sont placés selon l'espace restant, sans mise en page dédiée de continuation. |
| Début du corps sous un en-tête bas | Lorsque `pgMar.top` d'une section se trouve dans l'étendue verticale de l'en-tête, Word repousse la première ligne du corps sous l'en-tête, alors que Ream démarre à `pgMar.top` (`zh-sections` page 3, `pgMar.top` 40 pt, ligne de base d'en-tête 49.20 pt : première ligne de base du corps Word 67.22 pt, Ream 53.18 pt). |

## Contribuer

La compilation, la régénération des échantillons, les règles de code (commentaires et sortie CLI en anglais, sans `unsafe`) et les contrôles CI sont dans [CONTRIBUTING.md](../../CONTRIBUTING.md).

Les signalements de sécurité suivent [SECURITY.md](../../SECURITY.md), les règles communautaires suivent [CODE_OF_CONDUCT.md](../../CODE_OF_CONDUCT.md) et les changements publiés ou en cours sont listés dans [CHANGELOG.md](../../CHANGELOG.md).

Le comportement isolé par chaque échantillon `.docx` manuel est répertorié dans [samples/README.md](../../samples/README.md).

## Licence

Double licence MIT ou Apache-2.0, au choix de l'utilisateur. Textes intégraux : [LICENSE-MIT](../../LICENSE-MIT) · [LICENSE-APACHE](../../LICENSE-APACHE)<br>
Copyright (c) 2026 Tan Lei

## Star history

<div align="center">

[![Star history](https://api.star-history.com/svg?repos=tanlei888/ream&type=Date)](https://github.com/tanlei888/ream/stargazers)

</div>
