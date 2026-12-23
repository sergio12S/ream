<div align="center">

[English](../../README.md) | [简体中文](README.zh-CN.md) | [繁體中文](README.zh-TW.md) | [日本語](README.ja.md) | [한국어](README.ko.md) | [Español](README.es.md) | **Français** | [Deutsch](README.de.md) | [Русский](README.ru.md) | [Português (BR)](README.pt-BR.md)

# Ream

**Conversion déterministe de `.docx` en `.pdf` dans un seul binaire.**

Sans Office. Sans LibreOffice. Sans Chromium. Sans Skia. Sans Typst.

[![CI](https://github.com/tanlei888/ream/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/tanlei888/ream/actions/workflows/ci.yml)
[![License](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue.svg)](#licence)
[![Rust](https://img.shields.io/badge/rust-stable%20%C2%B7%20edition%202021-dea584.svg)](https://doc.rust-lang.org/edition-guide/rust-2021/)
[![Platforms](https://img.shields.io/badge/platforms-Windows%20%7C%20macOS%20%7C%20Linux-lightgrey.svg)](#compilation)
[![Runtime dependencies](https://img.shields.io/badge/runtime%20dependencies-none-brightgreen.svg)](#compilation)
[![Binary](https://img.shields.io/badge/binary-751%20KB-success.svg)](#mesures)
[![Translations](https://img.shields.io/badge/translations-10-blueviolet.svg)](#traductions)

[Sommaire](#sommaire) · [Compilation](#compilation) · [Utilisation](#utilisation) · [Polices](#polices) · [Mesures](#mesures) · [Écarts connus](#écarts-connus) · [Contribution](#contribution)

</div>

---

Ream rend un `.docx` en PDF depuis un unique binaire statique. Il embarque son propre lecteur ZIP, son analyseur OOXML, son découpeur de lignes, son sous-ensembleur TrueType et son écriture PDF : la machine n'a besoin ni d'Office, ni de LibreOffice, ni de Chromium, ni de Skia, ni de Typst, et le binaire de publication reste sous 2 Mo.

## Sommaire

- [Périmètre](#périmètre)
- [Compilation](#compilation)
- [Utilisation](#utilisation)
- [Polices](#polices)
- [Mesures](#mesures)
- [Modèle de pagination](#modèle-de-pagination)
- [Écarts connus](#écarts-connus)
- [Structure du dépôt](#structure-du-dépôt)
- [Traductions](#traductions)
- [Contribution](#contribution)
- [Licence](#licence)
- [Historique des étoiles](#historique-des-étoiles)
## Périmètre

| Entrée | Sortie |
|---|---|
| Paquets `.docx` produits par Word, LibreOffice ou d'autres outils OOXML | PDF 1.7, une police CID par fonte utilisée, sous-ensembles de glyphes incorporés |
| Documents allant jusqu'à plusieurs centaines de pages avec sections, tableaux, en-têtes et pieds | Texte, bordures, trames, images en ligne, en-têtes et pieds, champs de numéro de page |

Hors périmètre par choix : VBA, paquets chiffrés, marques de révision telles quelles, formules `OMML` en image, formes flottantes et habillage du texte, images EMF/WMF/GIF.

Les hyperliens de `w:hyperlink` deviennent des annotations de lien sur le même rectangle que le texte. Les liens à ancre (`w:anchor`) ouvrent la page où se trouve le signet.

## Compilation

```
cargo build --release
```

Le binaire apparaît dans `target/release/ream` (`ream.exe` sous Windows). Le profil release applique `opt-level="z"`, LTO, `codegen-units=1`, `strip` et `panic=abort` ; la taille obtenue est de 769 024 o.

Rust stable, edition 2021. `scripts/cargo.ps1` rétablit l'emplacement de rustup et transmet ses arguments, pour les shells qui n'héritent pas de l'environnement de la chaîne d'outils. Sous Windows, si le chemin du projet contient des caractères non ASCII, il faut rediriger `target-dir` vers un chemin ASCII, sinon lld échoue à l'édition de liens ; ce réglage vit dans un `.cargo/config.toml` local et n'est pas suivi.

## Utilisation

```
ream convert input.docx output.pdf
ream parse input.docx
ream --help
ream --version
```

`convert` accepte :

| Option | Signification |
|---|---|
| `--font <path>` | Fichier de police (`.ttf`, `.ttc`, `.otf`). Par défaut les candidats de la plateforme, puis `REAM_FONT` |
| `--size <pt>` | Taille utilisée quand le document n'en déclare aucune ; 10,5 pt |
| `--single` | Une seule police pour tous les caractères, pour comparer glyphe par glyphe avec Word |

`parse` rapporte les comptes de structure sans écrire de PDF. Les deux commandes impriment une ligne de statistiques : pages, lignes, glyphes, tableaux, images, polices, octets et durées par étape.

## Polices

Les noms de police viennent du document : `rFonts` dans `styles.xml`, puis le `fontScheme` de `theme1.xml` (`latin`, `ea`, `script="Hans"`, `"Hant"`, `"Jpan"`, `"Hang"`). L'ordre de résolution est la table d'alias chinois (SimSun, SimHei, KaiTi, FangSong, Microsoft YaHei, DengXian, Times, Arial, Calibri), puis un index de répertoire construit à la demande, environ 6 ms à froid.

- Les caractères CJK et latins d'un même run peuvent utiliser des fontes distinctes : chaque caractère est classé et occupe son propre emplacement, avec repli sur la police secondaire puis la police par défaut quand un glyphe manque.
- Les caractères qu'aucune police choisie ne peut dessiner passent à des familles système par écriture (hangul, thaï, devanagari, hébreu, arabe, symboles), chargées à la demande. Les écritures de droite à gauche et cursives conservent l'ordre des caractères du document : rien n'est réordonné ni façonné.
- Le texte han et les lettres ou chiffres latins sont séparés d'un quart de cadratin de chaque côté, selon `autoSpaceDE` et `autoSpaceDN` ; chaque paragraphe peut le désactiver.
- Quand `a:ea` du thème est vide, la résolution Asie de l'Est choisit d'abord `<a:font script="...">` selon `w:themeFontLang` `w:eastAsia` (`ja` → `Jpan`, `ko` → `Hang`, `zh-TW`/`zh-HK`/`zh-MO` → `Hant`, `zh` → `Hans`) ; `script="Hans"` ne reste qu'un repli pour le chinois. Si `MS Mincho` est absent, `MS Gothic` le remplace avec les mêmes métriques et la même couverture JIS.
- Le `lineGap` de la police n'entre pas dans la hauteur : Word ne compte que l'ascendante et la descendante, donc une police qui déclare un gap (SimSun, Times) ne grandit pas.
- Le texte han d'un run qui ne nomme qu'une police latine est tracé avec la police han de la plateforme, dont les métriques fixent la hauteur.
- La hauteur de ligne vaut `(ascender - descender) / upem` de la police du premier caractère, multipliée par la constante de marge de Word.
- Les contours CFF (Noto CJK sous Linux, PingFang sous macOS) n'ont pas de table `glyf`. Le sous-ensembleur convertit les courbes cubiques en quadratiques avec une tolérance de 1/500 em et émet du TrueType : un glyphe de 72 pt reste lisse à l'agrandissement.
- Un fichier de police référencé par plusieurs noms n'est chargé qu'une fois ; chaque fonte devient une police CID Type0 avec son propre sous-ensemble.

## Mesures

| Élément | Cible | Actuel |
|---|---|---|
| Binaire de publication | ≤ 2 Mo | 769 024 o |
| 14 pages, 12 572 glyphes, 3 polices | ≤ 60 ms | 49,0 ms |
| 1 page, 291 glyphes, 5 polices | — | 34,5 ms |
| 1 page, deux images, 59 glyphes | — | 28,6 ms |
| 2 pages avec en-tête et pied, 1 110 glyphes | — | 18,4 ms |
| 1 page, logo en en-tête, 312 glyphes | — | 16,4 ms |
| 1 page, tabulations, 344 glyphes | — | 28,1 ms |
| Mémoire résidente maximale | ≤ 30 Mo | 23,5 Mo |
| Sortie, 14 pages en chinois, une fonte | ≤ 5× l'entrée + 120 Ko | 65 505 o pour 38 160 o |
| Nombre de pages face à Word (même police via `--font`) | ≥ 90 % de concordance | 18/18 pages identiques ; chevauchement moyen des caractères par page de 99,86 % (17/18 à 100,00 %) |
| Corpus, 128 documents publics | — | 115 convertis, 13 rejetés comme malformés, 55,5 ms en moyenne |
| Pagination du corpus (15 documents avec PDF de référence Word) | — | 15/15 identiques à Word |

Mesuré avec `python scripts/paginate-compare.py samples/manual --ref samples/word-ref/manual --font C:\Windows\Fonts\msyh.ttc` (sans `--single`), comparant page par page les multiensembles de caractères non blancs (Sørensen–Dice). Sans `--font` (résolution intégrée des polices), les résultats sur cette machine sont identiques : 18/18 pages et 99,86 % de chevauchement moyen.

Les durées couvrent le chargement des polices, l'analyse, la composition, le sous-ensemble et l'écriture, sans création de processus. Le démarrage à froid mesure 50–70 ms sur la machine de développement, dominé par l'analyse antivirus du binaire, et est rapporté à part.

## Modèle de pagination

La hauteur de ligne ne dépend que des métriques de police et de `w:spacing`.

| Règle | Valeur |
|---|---|
| Simple | 1,1499 em pour les métriques de type Times, 1,298 × métriques CJK, multiplié par la taille de police |
| Multiple (`auto`) | interligne simple × facteur |
| Au moins (`atLeast`) | la plus grande valeur entre les points et l'interligne simple |
| Exact (`exact`) | la valeur en points |

`docGrid` avec `type="lines"` arrondit la ligne au multiple entier suivant de `linePitch`. Un interligne multiple se situe entre deux candidats, la grille multipliée par le facteur et la hauteur mise à l'échelle puis arrondie au pas supérieur, et Word retient le plus petit. Mesuré face à Word : 11 pt de SimSun dans 18 pt avance de 18 pt, 27 pt à 1,5 et 36 pt au double ; 10,5 pt de Microsoft YaHei dans 15,55 pt occupe deux pas quel que soit le facteur. `exact` et `atLeast` neutralisent la grille.

Chaque ligne prend la hauteur de la police la plus grande qu'elle contient : une ligne purement latine est donc plus basse qu'une ligne CJK du même paragraphe. Le contrôle des veuves et orphelines conserve deux lignes du paragraphe de part et d'autre d'un saut de page.

Deux paragraphes adjacents sur la même page s'écartent de max(after du premier, before du second) et non de leur somme ; l'espace avant est écarté lorsqu'un paragraphe passe naturellement à une nouvelle page.

Les lignes de tableau se découpent en bas de page selon l'espace restant ; les lignes avec `trHeight` `exact` ou `cantSplit` passent entières, sauf si la ligne dépasse une page.

Dans les cellules de tableau, l'interligne suit les mêmes règles `w:spacing`. `tcBorders` définit l'épaisseur de chaque bord, y compris `nil`, et le texte s'enroule à l'intérieur des faces internes des bordures gauche et droite. Les fusions verticales sur plusieurs lignes (`w:vMerge`) partagent les hauteurs de lignes du groupe et n'affichent pas les filets horizontaux internes entre les lignes fusionnées. Le `pPr` du style de tableau (`tblStyle` ou style de tableau par défaut) impose son interligne au lieu de `docDefaults`, sauf si le paragraphe ou son style de paragraphe fixe `w:line`. Les points de suite (`w:leader="dot"`) suivent une grille ancrée à l'origine de page, d'un pas égal à l'avance du point arrondie aux twips ; chaque case se termine avant le texte aligné. Dans les cellules de tableau, la ligne de base de chaque ligne centre verticalement la boîte de police à interligne simple (`(font_lh + ascent - descent) / 2`) au lieu de prendre l'ascendante du premier caractère.

## Écarts connus

| Domaine | État |
|---|---|
| `bug65649` (16 sections, 21 tableaux) | le nombre de pages correspond à Word (177) ; le titre de la section 6 tombe page 87 au lieu de la page 88 de Word |
| Notes de bas de page dans les tableaux | les appels de notes dans les cellules ne sont pas encore rattachés à la zone de notes de la page ; 5 des 6 notes de `bug65649` tombent sur les mêmes pages que dans Word |
| `cantSplit` | les lignes restent entières ; le corpus en contient 5 |
| Position verticale du tableau | Le pas de ligne dans `zh-table` correspond à Word (18,49 contre 18,48 pt) et la ligne de base de `行1` est 2,64 pt au-dessus de Word (288,53 contre 291,17), mais des écarts de hauteur d'environ 0,5 pt sur les lignes précédentes repoussent la ligne 24 à la page suivante (97,53 % de chevauchement par page) |
| Largeur des colonnes de tableau | 1–10 pt d'écart avec les largeurs résolues par Word |
| Ligne de base des en-têtes | 0,2–2,6 pt sous celle de Word |
| Filigranes et formes dans les en-têtes | ignorés |
| Texte bidirectionnel, façonnage complexe | les caractères gardent l'ordre du document ; l'arabe et les écritures indiennes ne sont ni liés ni réordonnés |

## Structure du dépôt

| Chemin | Contenu |
|---|---|
| `crates/ream-core` | Conteneur ZIP, analyse OOXML, composition, sous-ensemble, écriture PDF |
| `crates/ream-cli` | Façade en ligne de commande `ream` |
| `samples/manual` | Échantillons écrits à la main avec PDF de référence Word |
| `samples/corpus` | Corpus public Apache POI, récupéré par `python scripts/fetch-corpus.py`, non suivi |
| `scripts` | Scripts de régression, de comparaison et de diagnostic |
| `docs` | Base de faisabilité, mesures par tour, notes de conception |
| `docs/i18n` | Traductions du README et des documents de politique, un fichier par langue |
| `docs/evidence` | Images rendues citées par les mesures |

## Traductions

[English](README.md) · [简体中文](docs/i18n/README.zh-CN.md) · [繁體中文](docs/i18n/README.zh-TW.md) · [日本語](docs/i18n/README.ja.md) · [한국어](docs/i18n/README.ko.md) · [Español](docs/i18n/README.es.md) · [Français](docs/i18n/README.fr.md) · [Deutsch](docs/i18n/README.de.md) · [Русский](docs/i18n/README.ru.md) · [Português (BR)](docs/i18n/README.pt-BR.md)

## Contribution

Voir [CONTRIBUTING.md](../../CONTRIBUTING.md). Les signalements de sécurité suivent [SECURITY.md](../../SECURITY.md). Les changements sont listés dans [CHANGELOG.md](../../CHANGELOG.md).

## Licence

MIT OR Apache-2.0, au choix. Textes intégraux dans `LICENSE-MIT` et `LICENSE-APACHE`.

## Historique des étoiles

[![Historique des étoiles](https://api.star-history.com/svg?repos=tanlei888/ream&type=Date)](https://star-history.com/#tanlei888/ream&Date)

