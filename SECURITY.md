# Security Policy

## Reporting a vulnerability

Please do **not** open a public issue for an unpatched vulnerability.

Use either:

1. GitHub **Security → Report a vulnerability** (Private Vulnerability Reporting; available once enabled on the repository), or
2. Email **2517613727@qq.com** with a description, affected versions, reproduction steps and a minimal `.docx` sample (or instructions to synthesize one).

We aim to acknowledge a report within **7 days** and give an initial triage assessment within **14 days**. These are best-effort maintenance targets, not a commercial SLA. Please allow coordinated disclosure until a fix or mitigation is published.

## Supported versions

Security fixes are made on the latest `main` branch. Prebuilt releases are provided as a convenience; for production use, pin and build a reviewed commit.

## Threat model and input surface

Ream is a local command-line/library converter intended to run with the invoking user's permissions. Input surface includes:

- ZIP container structure, entry metadata and deflate streams inside `.docx` packages;
- WordprocessingML, relationships, styles, theme, numbering, glossary and header/footer XML;
- embedded PNG/JPEG/GIF, supported SVG/EMF/WMF vector subsets, DrawingML/VML shapes, charts, equations and revision/current-content parsing;
- font files supplied explicitly via `--font` or `REAM_FONT`, and system font files loaded from platform font directories during fallback.

Embedded font parts inside `.docx` packages are currently **not** parsed as font binaries; font names in the document select locally available fonts. VBA macros and ActiveX/OLE payloads are not executed. External resources and linked external images are not fetched. PDF URI annotations may preserve a document's external hyperlinks; this is not network retrieval by Ream.

### Resource limits and sandboxing

To reduce ZIP/XML and PNG memory-amplification attacks, Ream enforces internal budgets:

- XML/rels entries: **64 MiB** uncompressed per entry, read with an additional stream-length cap so forged ZIP header sizes cannot bypass it;
- binary package entries (such as images): **128 MiB** uncompressed per entry;
- total uncompressed bytes read from one package: **1 GiB** per document conversion;
- decoded PNG raster: **64 Mi pixels**, with IDAT inflation capped at the exact expected scanline byte count before decoding filters.

The separately bounded decoded XML preflight and vector/image limits add defense in depth; these budgets are not proof that hostile documents can be handled safely without OS controls. Strict conversion mode reports recognized omissions; it is not a security sandbox. A document with many large valid parts, extreme nesting or pathological layout can still consume substantial CPU and memory. Ream's release profile uses `panic = "abort"`; an internal panic terminates the whole process, so in-process thread panic isolation is not a security boundary.

For batch services, web upload endpoints or other processing of untrusted files, **run each conversion or bounded worker group in an external OS sandbox/container with memory, CPU-time, wall-time and process-count limits**, and treat Ream as untrusted-input code. Do not expose a long-lived host-privileged library process directly to untrusted uploads without isolation.

## Dependency advisories and font licensing

Dependency audit policy and code-path reachability notes are documented in [`docs/dependency-audit.md`](docs/dependency-audit.md). The security workflow runs `cargo audit` on configured push/PR or manual events. Weekly scheduling and automatic Dependabot version-update PRs are temporarily paused to conserve private CI quota. Repository settings for vulnerability alerts, security updates and private reporting must be verified before public release. See [release-readiness](docs/release-readiness.md).

Ream embeds glyph outlines from locally installed fonts into generated PDFs. Font embedding rights depend on each font's license and embedding flags; callers and distributors are responsible for complying with those licenses. The synthetic/manual `.docx` fixtures and tracked Word-exported reference PDFs in this repository were generated for compatibility testing, and their embedded font subsets have shown editable-embedding (`fsType = 8`) metadata. That metadata alone does not establish distribution or trademark rights.
