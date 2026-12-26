# Font embedding permissions

Ream currently emits subsetted outline font programs in PDFs. Before creating
or replacing an output file, it checks the OpenType OS/2 embedding metadata of
each font face actually used by the layout. A rejected face is not quietly
replaced with another font.

The technical rules follow the
[OpenType OS/2 fsType specification](https://learn.microsoft.com/en-us/typography/opentype/spec/os2#fstype),
including the different interpretation of older OS/2 versions. The permission
metadata is checked, not changed in the source font. Nonzero permitted metadata
is retained in the embedded subset. Installable fonts with zero permission
flags retain Ream's existing minimal PDF CID font program. This does not make
the program a general-purpose standalone OpenType font.

Examples of errors and how to proceed:

- "restricted font embedding (OS/2 v3, fsType=0x0002)": choose an alternative
  font whose owner permits the intended outline embedding and subset operation.
- "font disallows subsetting; whole-font embedding is not supported (OS/2 v3,
  fsType=0x0104)": use a font that permits subsetting, or wait for a separately
  implemented whole-font embedding path.
- "font allows bitmap-only embedding; outline embedding is not supported
  (OS/2 v3, fsType=0x0208)": use a font that permits embedded outlines.
- "missing OS/2 font embedding metadata" or an error for malformed or unsupported
  metadata: use a font with verifiable embedding metadata. This is a
  conservative limitation of Ream, **not** a finding that a font is illegal or
  that its actual license prohibits embedding.

The OpenType specification requires an OS/2 table for normal OpenType fonts
with TrueType or CFF outlines. However,
[Apple's legacy TrueType format](https://developer.apple.com/fonts/TrueType-Reference-Manual/RM06/Chap6.html)
does not require it for every font. Some legitimate older fonts may thus be
rejected by this policy. Ream recognizes the documented shorter legacy OS/2
version 0 table, and respects the permission-bit rules for old versions.

These errors are fatal even when the strict option is not supplied; no knowingly
noncompliant font program is emitted. A font loaded but never used is not
embedded. Ream does not alter the input font, grant any font license, or
determine whether a particular commercial or redistribution use is authorized.
The font owner's license remains applicable, including preview/print usage
restrictions. Font embedding permission does not authorize distributing the
original font with an application.
