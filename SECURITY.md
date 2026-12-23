# Security policy

**English** | [简体中文](docs/i18n/SECURITY.zh-CN.md)

## Reporting

The parser consumes untrusted `.docx` input. Crashes, out-of-bounds access, non-terminating loops and memory amplification all count as security issues.

- Report through a private GitHub Security Advisory on this repository, or email the maintainer at `2517613727@qq.com`.
- Attach a minimal reproducing package and the command line used. The sample only needs to demonstrate the defect; real document content is unnecessary.
- A public issue should describe the symptom only, without a package that can be exploited as-is.

## Scope

- Input: any part inside a `.docx` package — ZIP, XML, images, font files.
- Concerned with: panics, out-of-memory, unbounded loops, and ZIP entry names used as filesystem paths.
- Out of scope: differences from Word output and unimplemented format features, which are documented in the Known gaps section of `README.md`.
