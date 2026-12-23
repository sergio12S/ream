<div align="center">

[English](../../README.md) | [简体中文](README.zh-CN.md) | [繁體中文](README.zh-TW.md) | [日本語](README.ja.md) | [한국어](README.ko.md) | [Español](README.es.md) | [Français](README.fr.md) | [Deutsch](README.de.md) | [Русский](README.ru.md) | **Português (BR)**

# Ream

**Conversão determinística de `.docx` para `.pdf` em um único binário.**

Sem Office. Sem LibreOffice. Sem Chromium. Sem Skia. Sem Typst.

[![CI](https://github.com/tanlei888/ream/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/tanlei888/ream/actions/workflows/ci.yml)
[![License](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue.svg)](#licença)
[![Rust](https://img.shields.io/badge/rust-stable%20%C2%B7%20edition%202021-dea584.svg)](https://doc.rust-lang.org/edition-guide/rust-2021/)
[![Platforms](https://img.shields.io/badge/platforms-Windows%20%7C%20macOS%20%7C%20Linux-lightgrey.svg)](#compilação)
[![Runtime dependencies](https://img.shields.io/badge/runtime%20dependencies-none-brightgreen.svg)](#compilação)
[![Binary](https://img.shields.io/badge/binary-751%20KB-success.svg)](#medições)
[![Translations](https://img.shields.io/badge/translations-10-blueviolet.svg)](#traduções)

[Sumário](#sumário) · [Compilação](#compilação) · [Uso](#uso) · [Fontes](#fontes) · [Medições](#medições) · [Diferenças conhecidas](#diferenças-conhecidas) · [Contribuição](#contribuição)

</div>

---

O Ream renderiza `.docx` em PDF a partir de um único binário estático. Ele carrega leitor de ZIP, analisador OOXML, quebra de linhas, subsetter TrueType e escritor de PDF próprios, então a máquina não precisa de Office, LibreOffice, Chromium, Skia ou Typst, e o binário de release fica abaixo de 2 MB.

## Sumário

- [Escopo](#escopo)
- [Compilação](#compilação)
- [Uso](#uso)
- [Fontes](#fontes)
- [Medições](#medições)
- [Modelo de paginação](#modelo-de-paginação)
- [Diferenças conhecidas](#diferenças-conhecidas)
- [Estrutura do repositório](#estrutura-do-repositório)
- [Traduções](#traduções)
- [Contribuição](#contribuição)
- [Licença](#licença)
- [Histórico de estrelas](#histórico-de-estrelas)
## Escopo

| Entrada | Saída |
|---|---|
| Pacotes `.docx` escritos pelo Word, LibreOffice ou outras ferramentas OOXML | PDF 1.7, uma fonte CID por face usada, subconjuntos de glifos embutidos |
| Documentos de até centenas de páginas com seções, tabelas, cabeçalhos e rodapés | Texto, bordas, sombreamento, imagens em linha, cabeçalhos e rodapés, campos de número de página |

Fora de escopo por decisão: VBA, pacotes criptografados, marcas de revisão como estão, fórmulas `OMML` como gráfico, formas flutuantes e quebra de texto ao redor, imagens EMF/WMF/GIF.

Hiperlinks de `w:hyperlink` saem como anotações de link sobre o mesmo retângulo que o texto. Links com âncora (`w:anchor`) abrem a página onde está o marcador.

## Compilação

```
cargo build --release
```

O binário fica em `target/release/ream` (`ream.exe` no Windows). O perfil de release usa `opt-level="z"`, LTO, `codegen-units=1`, `strip` e `panic=abort`; o tamanho resultante é 769.024 B.

Rust stable, edition 2021. `scripts/cargo.ps1` restaura o local do rustup e repassa seus argumentos, para shells que não herdam o ambiente do toolchain. No Windows, se o caminho do projeto tiver caracteres não ASCII, é preciso apontar `target-dir` para um caminho ASCII, senão o lld falha ao ligar; esse ajuste fica em um `.cargo/config.toml` local e não é versionado.

## Uso

```
ream convert input.docx output.pdf
ream parse input.docx
ream --help
ream --version
```

`convert` aceita:

| Opção | Significado |
|---|---|
| `--font <path>` | Arquivo de fonte (`.ttf`, `.ttc`, `.otf`). Por padrão usa os candidatos da plataforma e depois `REAM_FONT` |
| `--size <pt>` | Tamanho usado quando o documento não declara nenhum; 10,5 pt |
| `--single` | Uma fonte para todos os caracteres, para comparação glifo a glifo com o Word |

`parse` informa contagens de estrutura sem gravar PDF. Os dois comandos imprimem uma linha de estatísticas: páginas, linhas, glifos, tabelas, imagens, fontes, bytes e tempos por etapa.

## Fontes

Os nomes de fonte vêm do documento: `rFonts` em `styles.xml` e depois o `fontScheme` de `theme1.xml` (`latin`, `ea`, `script="Hans"`, `"Hant"`, `"Jpan"`, `"Hang"`). A ordem de resolução é a tabela de apelidos chineses (SimSun, SimHei, KaiTi, FangSong, Microsoft YaHei, DengXian, Times, Arial, Calibri) e, em seguida, um índice de diretório criado sob demanda, que custa cerca de 6 ms na partida a frio.

- Caracteres CJK e latinos de um mesmo run podem usar faces diferentes: cada caractere é classificado e ocupa seu próprio espaço, caindo para a fonte secundária e depois para a padrão quando falta um glifo.
- Caracteres que nenhuma fonte escolhida desenha passam a famílias do sistema por escrita (hangul, tailandês, devanagari, hebraico, árabe, símbolos), carregadas sob demanda. Escritas da direita para a esquerda e cursivas mantêm a ordem dos caracteres do documento: nada é reordenado nem modelado.
- Texto han e letras ou dígitos latinos ficam separados por um quarto de em de cada lado, conforme `autoSpaceDE` e `autoSpaceDN`; cada parágrafo pode desativar isso.
- Quando `a:ea` do tema está vazio, a resolução do Leste Asiático escolhe primeiro `<a:font script="...">` conforme `w:themeFontLang` `w:eastAsia` (`ja` → `Jpan`, `ko` → `Hang`, `zh-TW`/`zh-HK`/`zh-MO` → `Hant`, `zh` → `Hans`); `script="Hans"` serve apenas de reserva para chinês. Sem `MS Mincho`, recua para `MS Gothic`, com as mesmas métricas e cobertura JIS.
- O `lineGap` da fonte não entra na altura: o Word usa apenas ascendente e descendente, então uma fonte que declara folga (SimSun, Times) não cresce.
- Texto han em um run que nomeia só uma fonte latina é desenhado com a fonte han da plataforma, e suas métricas definem a altura.
- A altura de linha é `(ascender - descender) / upem` da fonte do primeiro caractere, multiplicada pela constante de folga do Word.
- Contornos CFF (Noto CJK no Linux, PingFang no macOS) não têm tabela `glyf`. O subsetter converte curvas cúbicas em quadráticas com tolerância de 1/500 em e emite TrueType, então um glifo de 72 pt continua suave ao ser ampliado.
- Um arquivo de fonte referenciado por vários nomes é carregado uma vez; cada face vira uma fonte CID Type0 com seu próprio subconjunto.

## Medições

| Item | Meta | Atual |
|---|---|---|
| Binário de release | ≤ 2 MB | 769.024 B |
| 14 páginas, 12.572 glifos, 3 fontes | ≤ 60 ms | 49,0 ms |
| 1 página, 291 glifos, 5 fontes | — | 34,5 ms |
| 1 página, duas imagens, 59 glifos | — | 28,6 ms |
| 2 páginas com cabeçalho e rodapé, 1.110 glifos | — | 18,4 ms |
| 1 página, logo no cabeçalho, 312 glifos | — | 16,4 ms |
| 1 página, tabulações, 344 glifos | — | 28,1 ms |
| Memória residente de pico | ≤ 30 MB | 23,5 MB |
| Saída, 14 páginas em chinês, uma face | ≤ 5× a entrada + 120 KB | 65.505 B de 38.160 B |
| Contagem de páginas contra exportação do Word (mesma fonte via `--font`) | ≥ 90 % de concordância | 18/18 páginas iguais; sobreposição média de caracteres por página de 99,86 % (17/18 em 100,00 %) |
| Corpus, 128 documentos públicos | — | 115 convertidos, 13 rejeitados por malformação, 55,5 ms em média |
| Contagem de páginas do corpus (15 documentos com PDF de referência do Word) | — | 15/15 coincidem com o Word |

Medido com `python scripts/paginate-compare.py samples/manual --ref samples/word-ref/manual --font C:\Windows\Fonts\msyh.ttc` (sem `--single`), comparando multiconjuntos de caracteres não brancos página a página (Sørensen–Dice). Sem `--font` (resolução de fontes embutida) os resultados nesta máquina são idênticos: 18/18 páginas e 99,86 % de sobreposição média.

Os tempos cobrem carregamento de fontes, análise, composição, subsetting e escrita, sem criação de processo. A partida a frio mede 50–70 ms na máquina de desenvolvimento, dominada pela varredura antivírus do binário, e é reportada à parte.

## Modelo de paginação

A altura de linha depende apenas das métricas da fonte e de `w:spacing`.

| Regra | Valor |
|---|---|
| Simples | 1,1499 em para métricas tipo Times, 1,298 × métricas CJK, multiplicado pelo tamanho da fonte |
| Múltiplo (`auto`) | espaçamento simples × fator |
| Mínimo (`atLeast`) | o maior entre o valor em pontos e o espaçamento simples |
| Exato (`exact`) | o valor em pontos |

`docGrid` com `type="lines"` arredonda a linha para o próximo múltiplo inteiro de `linePitch`. Um espaçamento múltiplo fica entre dois candidatos, a grade multiplicada pelo fator e a altura escalada arredondada para cima, e o Word fica com o menor. Medido contra o Word: 11 pt de SimSun em 18 pt avança 18 pt, 27 pt em 1,5 e 36 pt em dobro; 10,5 pt de Microsoft YaHei em 15,55 pt ocupa duas grades com qualquer dos três fatores. `exact` e `atLeast` anulam a grade.

Cada linha usa a altura da maior fonte que contém, então uma linha só com latim é mais baixa que uma linha CJK do mesmo parágrafo. O controle de viúvas e órfãs mantém duas linhas do parágrafo de cada lado da quebra de página.

Parágrafos adjacentes na mesma página se separam por max(after do anterior, before do seguinte) em vez da soma; o espaço anterior é descartado quando o parágrafo passa naturalmente para uma nova página.

Linhas de tabela se dividem no pé da página conforme o espaço restante; linhas com `trHeight` `exact` ou `cantSplit` passam inteiras, a menos que a linha seja mais alta que uma página.

Dentro das células de tabela, o espaçamento entre linhas segue as mesmas regras de `w:spacing`. `tcBorders` define larguras por borda, incluindo `nil`, e o texto quebra dentro das faces internas das bordas esquerda e direita. Mesclagens verticais de várias linhas (`w:vMerge`) compartilham as alturas de linha do grupo e omitem as linhas horizontais internas entre as linhas mescladas. O `pPr` do estilo de tabela (`tblStyle` ou estilo de tabela padrão) sobrepõe seu espaçamento ao do `docDefaults`, salvo quando o parágrafo ou seu estilo de parágrafo define `w:line`. Líderes de pontos (`w:leader="dot"`) seguem uma grade ancorada na origem da página com passo igual ao avanço do ponto arredondado a twips; cada casela termina antes do texto alinhado. Nas células de tabela, a linha de base de cada linha centraliza verticalmente a caixa da fonte em espaçamento simples (`(font_lh + ascent - descent) / 2`) em vez de usar o ascendente do primeiro caractere.

## Diferenças conhecidas

| Área | Estado |
|---|---|
| `bug65649` (16 seções, 21 tabelas) | a contagem de páginas coincide com o Word (177); o título da seção 6 cai na página 87 em vez da página 88 do Word |
| Notas de rodapé em tabelas | referências de nota de rodapé em células ainda não são ligadas à área de notas da página; 5 de 6 notas em `bug65649` caem nas mesmas páginas do Word |
| `cantSplit` | as linhas permanecem inteiras; o corpus tem 5 linhas assim |
| Posição vertical da tabela | O passo de linha em `zh-table` coincide com o Word (18,49 contra 18,48 pt) e a linha de base de `行1` fica 2,64 pt acima do Word (288,53 contra 291,17), mas diferenças de cerca de 0,5 pt de altura nas linhas anteriores empurram a linha 24 para a página seguinte (97,53 % de sobreposição por página) |
| Largura das colunas de tabela | 1–10 pt de diferença das larguras resolvidas pelo Word |
| Linha de base do cabeçalho | 0,2–2,6 pt abaixo da do Word |
| Marcas d'água e formas em cabeçalhos | ignoradas |
| Texto bidirecional, modelagem complexa | os caracteres mantêm a ordem do documento; árabe e escritas índicas não são ligados nem reordenados |

## Estrutura do repositório

| Caminho | Conteúdo |
|---|---|
| `crates/ream-core` | Contêiner ZIP, análise OOXML, composição, subsetting, escrita de PDF |
| `crates/ream-cli` | Front-end de linha de comando `ream` |
| `samples/manual` | Amostras escritas à mão com PDF de referência do Word |
| `samples/corpus` | Corpus público do Apache POI, obtido com `python scripts/fetch-corpus.py`, não versionado |
| `scripts` | Scripts de regressão, comparação e diagnóstico |
| `docs` | Linha de base de viabilidade, medições por rodada, notas de projeto |
| `docs/i18n` | Traduções do README e dos documentos de política, um arquivo por idioma |
| `docs/evidence` | Imagens renderizadas referenciadas pelas medições |

## Traduções

[English](README.md) · [简体中文](docs/i18n/README.zh-CN.md) · [繁體中文](docs/i18n/README.zh-TW.md) · [日本語](docs/i18n/README.ja.md) · [한국어](docs/i18n/README.ko.md) · [Español](docs/i18n/README.es.md) · [Français](docs/i18n/README.fr.md) · [Deutsch](docs/i18n/README.de.md) · [Русский](docs/i18n/README.ru.md) · [Português (BR)](docs/i18n/README.pt-BR.md)

## Contribuição

Veja [CONTRIBUTING.md](../../CONTRIBUTING.md). Relatos de segurança seguem [SECURITY.md](../../SECURITY.md). As mudanças estão em [CHANGELOG.md](../../CHANGELOG.md).

## Licença

MIT OR Apache-2.0, à escolha. Textos completos em `LICENSE-MIT` e `LICENSE-APACHE`.

## Histórico de estrelas

[![Histórico de estrelas](https://api.star-history.com/svg?repos=tanlei888/ream&type=Date)](https://star-history.com/#tanlei888/ream&Date)

