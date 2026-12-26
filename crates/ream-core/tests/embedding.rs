use ream_core::subset::{subset, EmbeddingError};
use std::collections::BTreeSet;
use std::fs;
use std::io::Write;
use std::time::{SystemTime, UNIX_EPOCH};
use ttf_parser::{Face, GlyphId, Tag};

fn put16(b: &mut [u8], off: usize, v: u16) {
    b[off..off + 2].copy_from_slice(&v.to_be_bytes());
}
fn put32(b: &mut [u8], off: usize, v: u32) {
    b[off..off + 4].copy_from_slice(&v.to_be_bytes());
}
fn checksum(b: &[u8]) -> u32 {
    b.chunks(4).fold(0u32, |n, c| {
        let mut w = [0; 4];
        w[..c.len()].copy_from_slice(c);
        n.wrapping_add(u32::from_be_bytes(w))
    })
}

// Entirely generated triangle glyph, space and .notdef. No system font bytes.
fn synthetic_font(version: u16, fs_type: u16, os2_len: Option<usize>) -> Vec<u8> {
    let mut head = vec![0; 54];
    put32(&mut head, 0, 0x00010000);
    put32(&mut head, 12, 0x5f0f3cf5);
    put16(&mut head, 18, 1000);
    put16(&mut head, 40, 500);
    put16(&mut head, 42, 700);
    put16(&mut head, 46, 8);
    put16(&mut head, 50, 1);
    let mut hhea = vec![0; 36];
    put32(&mut hhea, 0, 0x00010000);
    put16(&mut hhea, 4, 800);
    put16(&mut hhea, 6, (-200i16) as u16);
    put16(&mut hhea, 10, 600);
    put16(&mut hhea, 18, 1);
    put16(&mut hhea, 34, 3);
    let mut maxp = vec![0; 32];
    put32(&mut maxp, 0, 0x00010000);
    put16(&mut maxp, 4, 3);
    put16(&mut maxp, 6, 3);
    put16(&mut maxp, 8, 1);
    let mut hmtx = vec![0; 12];
    put16(&mut hmtx, 0, 600);
    put16(&mut hmtx, 4, 600);
    put16(&mut hmtx, 8, 300);
    let mut glyf = Vec::new();
    for x in [1i16, 0, 0, 500, 700, 2, 0] {
        glyf.extend_from_slice(&x.to_be_bytes());
    }
    glyf.extend([1, 1, 1]);
    for x in [0i16, 250, 250, 0, 700, -700] {
        glyf.extend_from_slice(&x.to_be_bytes());
    }
    while glyf.len() % 4 != 0 {
        glyf.push(0);
    }
    let mut loca = vec![0; 16];
    put32(&mut loca, 8, glyf.len() as u32);
    put32(&mut loca, 12, glyf.len() as u32);
    // Format 12 cmap: U+0020 -> gid 2 and U+0041 -> gid 1.
    let mut cmap = vec![0; 52];
    put16(&mut cmap, 2, 1);
    put16(&mut cmap, 4, 3);
    put16(&mut cmap, 6, 10);
    put32(&mut cmap, 8, 12);
    put16(&mut cmap, 12, 12);
    put32(&mut cmap, 16, 40);
    put32(&mut cmap, 24, 2);
    put32(&mut cmap, 28, 32);
    put32(&mut cmap, 32, 32);
    put32(&mut cmap, 36, 2);
    put32(&mut cmap, 40, 65);
    put32(&mut cmap, 44, 65);
    put32(&mut cmap, 48, 1);
    let name_chars: Vec<u8> = "ReamSyntheticFixture"
        .encode_utf16()
        .flat_map(u16::to_be_bytes)
        .collect();
    let mut name = vec![0; 18];
    put16(&mut name, 2, 1);
    put16(&mut name, 4, 18);
    put16(&mut name, 6, 3);
    put16(&mut name, 8, 1);
    put16(&mut name, 10, 0x409);
    put16(&mut name, 12, 6);
    put16(&mut name, 14, name_chars.len() as u16);
    name.extend(name_chars);
    let mut tables = vec![
        (*b"head", head),
        (*b"hhea", hhea),
        (*b"maxp", maxp),
        (*b"hmtx", hmtx),
        (*b"glyf", glyf),
        (*b"loca", loca),
        (*b"cmap", cmap),
        (*b"name", name),
    ];
    if let Some(len) = os2_len {
        let mut os2 = vec![0; 100];
        put16(&mut os2, 0, version);
        put16(&mut os2, 2, 500);
        put16(&mut os2, 4, 400);
        put16(&mut os2, 6, 5);
        put16(&mut os2, 8, fs_type);
        put16(&mut os2, 62, 0x40);
        put16(&mut os2, 64, 32);
        put16(&mut os2, 66, 65);
        put16(&mut os2, 68, 800);
        put16(&mut os2, 70, (-200i16) as u16);
        put16(&mut os2, 74, 800);
        put16(&mut os2, 76, 200);
        put16(&mut os2, 86, 500);
        put16(&mut os2, 88, 700);
        os2.truncate(len);
        tables.push((*b"OS/2", os2));
    }
    tables.sort_by_key(|t| t.0);
    let n = tables.len();
    let mut out = vec![0; 12 + n * 16];
    put32(&mut out, 0, 0x00010000);
    put16(&mut out, 4, n as u16);
    let pow = 1usize << (usize::BITS - 1 - n.leading_zeros());
    put16(&mut out, 6, (pow * 16) as u16);
    put16(&mut out, 8, pow.trailing_zeros() as u16);
    put16(&mut out, 10, ((n - pow) * 16) as u16);
    let mut head_off = 0;
    for (i, (tag, b)) in tables.into_iter().enumerate() {
        let off = out.len();
        let r = 12 + i * 16;
        out[r..r + 4].copy_from_slice(&tag);
        put32(&mut out, r + 4, checksum(&b));
        put32(&mut out, r + 8, off as u32);
        put32(&mut out, r + 12, b.len() as u32);
        if tag == *b"head" {
            head_off = off;
        }
        out.extend(b);
        while !out.len().is_multiple_of(4) {
            out.push(0);
        }
    }
    let adjust = 0xb1b0afba_u32.wrapping_sub(checksum(&out));
    put32(&mut out, head_off + 8, adjust);
    out
}

fn flags(data: &[u8]) -> Option<(u16, u16)> {
    let face = Face::parse(data, 0).unwrap();
    let t = face.raw_face().table(Tag::from_bytes(b"OS/2"))?;
    Some((
        u16::from_be_bytes([t[0], t[1]]),
        u16::from_be_bytes([t[8], t[9]]),
    ))
}
fn run_subset(
    data: &[u8],
) -> Result<(Vec<u8>, std::collections::BTreeMap<u16, u16>), EmbeddingError> {
    let face = Face::parse(data, 0).unwrap();
    assert_eq!(face.glyph_index('A'), Some(GlyphId(1)));
    subset(&face, face.units_per_em(), &BTreeSet::from([1]))
}
#[test]
fn preserves_permitted_fs_type_and_subset_glyph_metrics() {
    for (v, f, len) in [
        (3, 0, 96),
        (3, 4, 96),
        (3, 8, 96),
        (2, 0x000e, 96),
        (1, 0x0304, 86),
        (0, 4, 68),
    ] {
        let data = synthetic_font(v, f, Some(len));
        let src = Face::parse(&data, 0).unwrap();
        let (b, map) = run_subset(&data).unwrap();
        let dst = Face::parse(&b, 0).unwrap();
        assert_eq!(flags(&b), if f == 0 { None } else { Some((v, f)) });
        assert_eq!(
            dst.glyph_hor_advance(GlyphId(map[&1])),
            src.glyph_hor_advance(GlyphId(1))
        );
        assert_eq!(
            dst.glyph_bounding_box(GlyphId(map[&1])),
            src.glyph_bounding_box(GlyphId(1))
        );
        assert_eq!(checksum(&b), 0xb1b0afba);
        if f != 0 {
            let original = src.raw_face().table(Tag::from_bytes(b"OS/2")).unwrap();
            let embedded = dst.raw_face().table(Tag::from_bytes(b"OS/2")).unwrap();
            assert_eq!(embedded, original);
        }
    }
}
#[test]
fn rejects_forbidden_or_unverifiable_permissions() {
    for (f, error) in [
        (
            2,
            EmbeddingError::Restricted {
                version: 3,
                fs_type: 2,
            },
        ),
        (
            0x104,
            EmbeddingError::NoSubsetting {
                version: 3,
                fs_type: 0x104,
            },
        ),
        (
            0x208,
            EmbeddingError::BitmapOnly {
                version: 3,
                fs_type: 0x208,
            },
        ),
        (
            0xc,
            EmbeddingError::InvalidPermission {
                version: 3,
                fs_type: 0xc,
            },
        ),
        (
            0x404,
            EmbeddingError::InvalidPermission {
                version: 3,
                fs_type: 0x404,
            },
        ),
    ] {
        assert_eq!(
            run_subset(&synthetic_font(3, f, Some(96))).unwrap_err(),
            error
        );
    }
    assert_eq!(
        run_subset(&synthetic_font(3, 0, None)).unwrap_err(),
        EmbeddingError::MissingOs2
    );
    assert_eq!(
        run_subset(&synthetic_font(3, 0, Some(9))).unwrap_err(),
        EmbeddingError::MalformedOs2
    );
    assert_eq!(
        run_subset(&synthetic_font(6, 0, Some(100))).unwrap_err(),
        EmbeddingError::UnsupportedVersion(6)
    );
}
fn fixture_docx(path: &std::path::Path, text: &str) {
    let f = fs::File::create(path).unwrap();
    let mut z = zip::ZipWriter::new(f);
    z.start_file(
        "word/document.xml",
        zip::write::SimpleFileOptions::default(),
    )
    .unwrap();
    write!(z,"<w:document xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\"><w:body><w:p><w:r><w:t>{text}</w:t></w:r></w:p></w:body></w:document>").unwrap();
    z.finish().unwrap();
}
#[test]
fn actual_conversion_fails_before_replacing_output_and_permits_preview() {
    let p = std::env::temp_dir().join(format!(
        "ream-fstype-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir(&p).unwrap();
    let doc = p.join("test.docx");
    fixture_docx(&doc, "A A");
    let out = p.join("test.pdf");
    let font = p.join("synthetic.ttf");
    fs::write(&font, synthetic_font(3, 2, Some(96))).unwrap();
    fs::write(&out, b"sentinel").unwrap();
    let err = ream_core::convert(&doc, &out, &font, 12., true).unwrap_err();
    assert!(
        err.contains("restricted font embedding") && err.contains("0x0002"),
        "{err}"
    );
    assert_eq!(fs::read(&out).unwrap(), b"sentinel");
    // Font cache keys may persist within a process: use a distinct test file.
    let permitted = p.join("preview.ttf");
    fs::write(&permitted, synthetic_font(3, 4, Some(96))).unwrap();
    assert!(ream_core::convert(&doc, &out, &permitted, 12., true).is_ok());
    assert!(fs::read(&out).unwrap().starts_with(b"%PDF-"));
    // A protected but genuinely unused face is never embedded.
    let blank = p.join("blank.docx");
    let blank_pdf = p.join("blank.pdf");
    fixture_docx(&blank, "");
    assert!(ream_core::convert(&blank, &blank_pdf, &font, 12., true).is_ok());
    assert!(!fs::read(&blank_pdf)
        .unwrap()
        .windows(10)
        .any(|w| w == b"/FontFile2"));
    for f in [doc, out, font, permitted, blank, blank_pdf] {
        fs::remove_file(f).unwrap();
    }
    fs::remove_dir(p).unwrap();
}
