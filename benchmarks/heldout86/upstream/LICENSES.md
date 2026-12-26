# Licences

This dataset gathers documents from several sources, and each keeps its own licence. The PDFs and
page images beside a document were made from it with Microsoft Office. They reproduce the document,
so they are shared under the document's licence. Every source folder has a `NOTICE.md` with the
full attribution, and `index/documents.csv` gives the licence of every document.

| Folder | Source | Licence | What you must do |
| --- | --- | --- | --- |
| `documents/docx/napierone`, `documents/pptx/napierone`, `documents/xlsx/napierone` | [NapierOne](https://github.com/simonrdavies/NapierOne), Edinburgh Napier University; documents from gov.uk | Edinburgh Napier University License (MIT-style) **and** [Open Government Licence v3.0](https://www.nationalarchives.gov.uk/doc/open-government-licence/version/3/) | Keep the ENU copyright and permission notice, include "Contains public sector information licensed under the Open Government Licence v3.0.", and cite the NapierOne paper. |
| `documents/xlsx/spreadsheetbench-v1` | [SpreadsheetBench](https://github.com/RUCKBReasoning/SpreadsheetBench) | [CC BY-SA 4.0](licenses/CC-BY-SA-4.0.txt) | Credit SpreadsheetBench, and share adaptations under CC BY-SA 4.0. |
| `documents/xlsx/spreadsheetbench-v2` | [SpreadsheetBench 2](https://github.com/RUCKBReasoning/SpreadsheetBench-2) | [CC BY-SA 4.0](licenses/CC-BY-SA-4.0.txt) (its Hugging Face card says MIT, its paper CC BY-SA 4.0; the stricter one is used here) | As above. |
| `documents/pptx/zenodo10k` | Decks published on [Zenodo](https://zenodo.org), via [Forceless/Zenodo10K](https://huggingface.co/datasets/Forceless/Zenodo10K) | Per deck: 92 [CC BY 4.0](licenses/CC-BY-4.0.txt), 8 [CC0 1.0](licenses/CC0-1.0.txt) | Credit each CC BY deck's authors as its `manifest.json` entry lists them. |
| `documents/docx/minipdf`, `documents/pptx/minipdf`, `documents/xlsx/minipdf` | [MiniPdf](https://github.com/mini-software/MiniPdf) test files and generator output | [Apache-2.0](licenses/Apache-2.0-MiniPdf.txt) | Keep the licence and notices. |
| `documents/pptx/apache-poi` | [Apache POI](https://github.com/apache/poi) `test-data/slideshow` | Apache-2.0 (`LICENSE` and `NOTICE` in the folder) | Keep the licence and POI's NOTICE. |
| `documents/pptx/generated` | Made for this dataset | [CC BY 4.0](licenses/CC-BY-4.0.txt) | Credit this dataset. |
| `index/`, `scripts/`, the dataset card | This dataset | [CC BY 4.0](licenses/CC-BY-4.0.txt) | Credit this dataset. |

The page images in `images/<format>/<source>/`, Office text in `text/<format>/<source>/` and
Markdown in `markdown/<format>/<source>/` follow the licence of the corresponding source folder.

Microsoft, Word, Excel and PowerPoint are trademarks of Microsoft Corporation. This dataset is not
affiliated with or endorsed by Microsoft or by any of the sources above.

## Removal requests

Some documents may contain material whose rights holder did not license it to the original
publisher. If you hold rights in a document here and want it removed, contact
support@happen.software with the document's path or SHA-256 from `index/documents.csv`.
