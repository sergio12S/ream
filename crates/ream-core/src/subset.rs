use std::collections::BTreeMap;
use std::collections::BTreeSet;

use ttf_parser::{Face, GlyphId, OutlineBuilder, Tag};

#[derive(Clone, Copy)]
struct Pt {
    x: f32,
    y: f32,
    on: bool,
}

struct Builder {
    contours: Vec<Vec<Pt>>,
    cur: Vec<Pt>,
    /// Tolerance for converting cubics to quadratics, in font units.
    tol: f32,
}

impl Builder {
    fn new(tol: f32) -> Self {
        Builder {
            contours: Vec::new(),
            cur: Vec::new(),
            tol,
        }
    }

    // The final contour must be recorded after close, or it is lost.
    fn flush(&mut self) {
        if !self.cur.is_empty() {
            self.contours.push(std::mem::take(&mut self.cur));
        }
    }

    fn last_on(&self) -> Option<(f32, f32)> {
        self.cur.iter().rev().find(|p| p.on).map(|p| (p.x, p.y))
    }

    /// Subdivide a cubic at 0.5 and fit one quadratic per piece; record it once the error is within tolerance.
    /// CFF outlines are cubic only while TrueType glyf stores quadratics, so this step is required.
    fn cubic(&mut self, p0: (f32, f32), c1: (f32, f32), c2: (f32, f32), p3: (f32, f32), depth: u8) {
        let mid = (
            (p0.0 + 3.0 * c1.0 + 3.0 * c2.0 + p3.0) / 8.0,
            (p0.1 + 3.0 * c1.1 + 3.0 * c2.1 + p3.1) / 8.0,
        );
        let q = (
            2.0 * mid.0 - 0.5 * (p0.0 + p3.0),
            2.0 * mid.1 - 0.5 * (p0.1 + p3.1),
        );

        if depth >= 5 || self.flat_enough(p0, c1, c2, p3, q) {
            self.cur.push(Pt {
                x: q.0,
                y: q.1,
                on: false,
            });
            return;
        }

        let a = ((p0.0 + c1.0) / 2.0, (p0.1 + c1.1) / 2.0);
        let b = ((c1.0 + c2.0) / 2.0, (c1.1 + c2.1) / 2.0);
        let cc = ((c2.0 + p3.0) / 2.0, (c2.1 + p3.1) / 2.0);
        let d = ((a.0 + b.0) / 2.0, (a.1 + b.1) / 2.0);
        let e = ((b.0 + cc.0) / 2.0, (b.1 + cc.1) / 2.0);
        let f = ((d.0 + e.0) / 2.0, (d.1 + e.1) / 2.0);
        self.cubic(p0, a, d, f, depth + 1);
        self.cubic(f, e, cc, p3, depth + 1);
    }

    /// Compare the cubic with the fitted quadratic at t=1/4 and t=3/4.
    fn flat_enough(
        &self,
        p0: (f32, f32),
        c1: (f32, f32),
        c2: (f32, f32),
        p3: (f32, f32),
        q: (f32, f32),
    ) -> bool {
        for t in [0.25f32, 0.75] {
            let u = 1.0 - t;
            let cx = u * u * u * p0.0
                + 3.0 * u * u * t * c1.0
                + 3.0 * u * t * t * c2.0
                + t * t * t * p3.0;
            let cy = u * u * u * p0.1
                + 3.0 * u * u * t * c1.1
                + 3.0 * u * t * t * c2.1
                + t * t * t * p3.1;
            let qx = u * u * p0.0 + 2.0 * u * t * q.0 + t * t * p3.0;
            let qy = u * u * p0.1 + 2.0 * u * t * q.1 + t * t * p3.1;
            if (cx - qx).abs() > self.tol || (cy - qy).abs() > self.tol {
                return false;
            }
        }
        true
    }
}

impl OutlineBuilder for Builder {
    fn move_to(&mut self, x: f32, y: f32) {
        if !self.cur.is_empty() {
            self.contours.push(std::mem::take(&mut self.cur));
        }
        self.cur.push(Pt { x, y, on: true });
    }
    fn line_to(&mut self, x: f32, y: f32) {
        self.cur.push(Pt { x, y, on: true });
    }
    fn quad_to(&mut self, x1: f32, y1: f32, x: f32, y: f32) {
        self.cur.push(Pt {
            x: x1,
            y: y1,
            on: false,
        });
        self.cur.push(Pt { x, y, on: true });
    }
    fn curve_to(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) {
        let Some(p0) = self.last_on() else {
            self.cur.push(Pt { x, y, on: true });
            return;
        };
        self.cubic(p0, (x1, y1), (x2, y2), (x, y), 0);
        self.cur.push(Pt { x, y, on: true });
    }
    fn close(&mut self) {}
}

fn be16(v: u16) -> [u8; 2] {
    v.to_be_bytes()
}
fn be32(v: u32) -> [u8; 4] {
    v.to_be_bytes()
}
fn be16s(v: i16) -> [u8; 2] {
    v.to_be_bytes()
}

fn checksum(data: &[u8]) -> u32 {
    let mut sum = 0u32;
    let mut i = 0;
    while i < data.len() {
        let mut w = [0u8; 4];
        for k in 0..4 {
            if i + k < data.len() {
                w[k] = data[i + k];
            }
        }
        sum = sum.wrapping_add(u32::from_be_bytes(w));
        i += 4;
    }
    sum
}

struct Table {
    tag: [u8; 4],
    data: Vec<u8>,
}

fn build_glyph(contours: &[Vec<Pt>]) -> (Vec<u8>, i16, i16, i16, i16, u16, u16) {
    let mut pts: Vec<(i16, i16, bool)> = Vec::new();
    let mut ends: Vec<u16> = Vec::new();

    for c in contours {
        let mut contour: Vec<Pt> = c.clone();
        if contour.len() >= 2 {
            let first = contour[0];
            let last = contour[contour.len() - 1];
            if last.on
                && first.on
                && (last.x - first.x).abs() < 0.5
                && (last.y - first.y).abs() < 0.5
            {
                contour.pop();
            }
        }
        if contour.is_empty() {
            continue;
        }
        for p in &contour {
            pts.push((p.x.round() as i16, p.y.round() as i16, p.on));
        }
        ends.push((pts.len() - 1) as u16);
    }

    if pts.is_empty() || ends.is_empty() {
        return (Vec::new(), 0, 0, 0, 0, 0, 0);
    }

    let mut xmin = i16::MAX;
    let mut ymin = i16::MAX;
    let mut xmax = i16::MIN;
    let mut ymax = i16::MIN;
    for (x, y, _) in &pts {
        xmin = xmin.min(*x);
        ymin = ymin.min(*y);
        xmax = xmax.max(*x);
        ymax = ymax.max(*y);
    }

    let mut out = Vec::new();
    out.extend_from_slice(&be16s(ends.len() as i16));
    out.extend_from_slice(&be16s(xmin));
    out.extend_from_slice(&be16s(ymin));
    out.extend_from_slice(&be16s(xmax));
    out.extend_from_slice(&be16s(ymax));
    for e in &ends {
        out.extend_from_slice(&be16(*e));
    }
    out.extend_from_slice(&be16(0));

    let mut flags = Vec::with_capacity(pts.len());
    let mut xs = Vec::new();
    let mut ys = Vec::new();
    let (mut px, mut py) = (0i16, 0i16);
    for (x, y, on) in &pts {
        flags.push(if *on { 1u8 } else { 0u8 });
        xs.extend_from_slice(&be16s(x - px));
        ys.extend_from_slice(&be16s(y - py));
        px = *x;
        py = *y;
    }
    out.extend_from_slice(&flags);
    out.extend_from_slice(&xs);
    out.extend_from_slice(&ys);

    (
        out,
        xmin,
        ymin,
        xmax,
        ymax,
        (ends.len()) as u16,
        pts.len() as u16,
    )
}

/// This engine emits subsetted TrueType outline programs, not whole-font or
/// bitmap-only embedding. Refuse a face whose metadata does not permit this
/// operation; never silently choose another face after layout.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EmbeddingError {
    MissingOs2,
    MalformedOs2,
    UnsupportedVersion(u16),
    InvalidPermission { version: u16, fs_type: u16 },
    Restricted { version: u16, fs_type: u16 },
    NoSubsetting { version: u16, fs_type: u16 },
    BitmapOnly { version: u16, fs_type: u16 },
}

impl std::fmt::Display for EmbeddingError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match *self {
            Self::MissingOs2 => f.write_str("missing OS/2 font embedding metadata"),
            Self::MalformedOs2 => f.write_str("truncated OS/2 font embedding metadata"),
            Self::UnsupportedVersion(v) => write!(f,"unsupported OS/2 table version {v}"),
            Self::InvalidPermission {version,fs_type} => write!(f,"invalid embedding permission (OS/2 v{version}, fsType=0x{fs_type:04X})"),
            Self::Restricted {version,fs_type} => write!(f,"restricted font embedding (OS/2 v{version}, fsType=0x{fs_type:04X})"),
            Self::NoSubsetting {version,fs_type} => write!(f,"font disallows subsetting; whole-font embedding is not supported (OS/2 v{version}, fsType=0x{fs_type:04X})"),
            Self::BitmapOnly {version,fs_type} => write!(f,"font allows bitmap-only embedding; outline embedding is not supported (OS/2 v{version}, fsType=0x{fs_type:04X})"),
        }
    }
}
impl std::error::Error for EmbeddingError {}

/// Return the original OS/2 permission metadata to preserve, when required.
/// References: OpenType OS/2 fsType, including its documented legacy semantics
/// https://learn.microsoft.com/en-us/typography/opentype/spec/os2#fstype
/// This is a technical permission guard, not a determination of wider license rights.
pub(crate) fn embedding_metadata<'a>(face: &Face<'a>) -> Result<Option<&'a [u8]>, EmbeddingError> {
    let raw = face.raw_face();
    let tag = Tag::from_bytes(b"OS/2");
    let count = raw
        .table_records
        .into_iter()
        .filter(|r| r.tag == tag)
        .count();
    if count == 0 {
        return Err(EmbeddingError::MissingOs2);
    }
    if count != 1 {
        return Err(EmbeddingError::MalformedOs2);
    }
    let table = raw.table(tag).ok_or(EmbeddingError::MalformedOs2)?;
    let version = u16::from_be_bytes(
        table
            .get(..2)
            .and_then(|s| s.try_into().ok())
            .ok_or(EmbeddingError::MalformedOs2)?,
    );
    // Version 0 can legitimately omit its last five fields (Apple legacy
    // TrueType layout). All versions have the same fsType offset.
    let (min, canonical) = match version {
        0 => (68, 78),
        1 => (86, 86),
        2..=4 => (96, 96),
        5 => (100, 100),
        v => return Err(EmbeddingError::UnsupportedVersion(v)),
    };
    if table.len() < min {
        return Err(EmbeddingError::MalformedOs2);
    }
    let fs_type = u16::from_be_bytes([table[8], table[9]]);
    if version >= 2 && fs_type & 0xfcf0 != 0 {
        return Err(EmbeddingError::InvalidPermission { version, fs_type });
    }
    let level = fs_type & 0x000f;
    let allowed = if version <= 2 {
        // Older versions permit least-restrictive semantics for combined
        // preview/print and editable bits, even with restricted also set.
        level == 0 || level & 0x000c != 0
    } else {
        matches!(level, 0 | 4 | 8)
    };
    if !allowed {
        if level == 2 || (version <= 2 && level & 2 != 0) {
            return Err(EmbeddingError::Restricted { version, fs_type });
        }
        return Err(EmbeddingError::InvalidPermission { version, fs_type });
    }
    // Bits 4 through 15 were reserved and ignored in OS/2 versions 0 and 1.
    if version >= 2 {
        if fs_type & 0x0200 != 0 {
            return Err(EmbeddingError::BitmapOnly { version, fs_type });
        }
        if fs_type & 0x0100 != 0 {
            return Err(EmbeddingError::NoSubsetting { version, fs_type });
        }
    }
    // Preserve nonzero permission metadata verbatim in the subset; omit only
    // canonical installable (zero) flags, retaining previous compatible output.
    // Declared table padding is not part of the known OS/2 version.
    Ok((fs_type != 0).then_some(&table[..table.len().min(canonical)]))
}
/// Build a TrueType font holding only the needed glyphs. Returns the bytes and the old-to-new gid map.
/// Cubic CFF outlines become quadratics here, so output is always TrueType.
pub fn subset(
    face: &Face<'_>,
    upem: u16,
    used: &BTreeSet<u16>,
) -> Result<(Vec<u8>, BTreeMap<u16, u16>), EmbeddingError> {
    let metadata = embedding_metadata(face)?;
    let old_gids: Vec<u16> = {
        let mut v: Vec<u16> = used.iter().copied().filter(|g| *g != 0).collect();
        v.sort_unstable();
        v
    };

    let mut map = BTreeMap::new();
    map.insert(0u16, 0u16);
    for (i, g) in old_gids.iter().enumerate() {
        map.insert(*g, (i + 1) as u16);
    }

    let mut glyf = Vec::new();
    let mut loca: Vec<u8> = Vec::new();
    let mut hmtx = Vec::new();
    let mut max_points = 0u16;
    let mut max_contours = 0u16;
    let mut xmin_all = i16::MAX;
    let mut ymin_all = i16::MAX;
    let mut xmax_all = i16::MIN;
    let mut ymax_all = i16::MIN;
    let mut adv_max = 0u16;

    loca.extend_from_slice(&be32(0));

    // gid 0: empty glyph
    let adv0 = face.glyph_hor_advance(GlyphId(0)).unwrap_or(0);
    hmtx.extend_from_slice(&be16(adv0));
    hmtx.extend_from_slice(&be16s(0));
    adv_max = adv_max.max(adv0);
    loca.extend_from_slice(&be32(0));

    for g in &old_gids {
        let mut b = Builder::new(upem as f32 * 0.002);
        // Outline-less glyphs (spaces and similar) report nothing and become empty glyphs.
        face.outline_glyph(GlyphId(*g), &mut b);
        b.flush();
        let (data, xmin, ymin, xmax, ymax, contours, points) = build_glyph(&b.contours);

        if !data.is_empty() {
            xmin_all = xmin_all.min(xmin);
            ymin_all = ymin_all.min(ymin);
            xmax_all = xmax_all.max(xmax);
            ymax_all = ymax_all.max(ymax);
        }

        let adv = face.glyph_hor_advance(GlyphId(*g)).unwrap_or(0);
        adv_max = adv_max.max(adv);
        hmtx.extend_from_slice(&be16(adv));
        hmtx.extend_from_slice(&be16s(if data.is_empty() { 0 } else { xmin }));

        glyf.extend_from_slice(&data);
        while glyf.len() % 4 != 0 {
            glyf.push(0);
        }
        loca.extend_from_slice(&be32(glyf.len() as u32));

        max_points = max_points.max(points);
        max_contours = max_contours.max(contours);
    }

    if glyf.is_empty() {
        glyf.push(0);
        glyf.push(0);
        glyf.push(0);
        glyf.push(0);
    }
    if xmin_all == i16::MAX {
        xmin_all = 0;
        ymin_all = 0;
        xmax_all = 0;
        ymax_all = 0;
    }

    let num_glyphs = (old_gids.len() + 1) as u16;

    let mut head = Vec::new();
    head.extend_from_slice(&be32(0x0001_0000));
    head.extend_from_slice(&be32(0x0001_0000));
    head.extend_from_slice(&be32(0));
    head.extend_from_slice(&be32(0x5F0F_3CF5));
    head.extend_from_slice(&be16(0));
    head.extend_from_slice(&be16(upem));
    head.extend_from_slice(&[0u8; 8]);
    head.extend_from_slice(&[0u8; 8]);
    head.extend_from_slice(&be16s(xmin_all));
    head.extend_from_slice(&be16s(ymin_all));
    head.extend_from_slice(&be16s(xmax_all));
    head.extend_from_slice(&be16s(ymax_all));
    head.extend_from_slice(&be16(0));
    head.extend_from_slice(&be16(8));
    head.extend_from_slice(&be16s(2));
    head.extend_from_slice(&be16s(1));
    head.extend_from_slice(&be16s(0));

    let mut hhea = Vec::new();
    hhea.extend_from_slice(&be32(0x0001_0000));
    hhea.extend_from_slice(&be16s(face.ascender()));
    hhea.extend_from_slice(&be16s(face.descender()));
    hhea.extend_from_slice(&be16s(face.line_gap()));
    hhea.extend_from_slice(&be16(adv_max));
    hhea.extend_from_slice(&be16s(0));
    hhea.extend_from_slice(&be16s(0));
    hhea.extend_from_slice(&be16s(xmax_all - xmin_all));
    hhea.extend_from_slice(&be16s(1));
    hhea.extend_from_slice(&be16s(0));
    hhea.extend_from_slice(&be16s(0));
    hhea.extend_from_slice(&[0u8; 8]);
    hhea.extend_from_slice(&be16s(0));
    hhea.extend_from_slice(&be16(num_glyphs));

    let mut maxp = Vec::new();
    maxp.extend_from_slice(&be32(0x0001_0000));
    maxp.extend_from_slice(&be16(num_glyphs));
    maxp.extend_from_slice(&be16(max_points));
    maxp.extend_from_slice(&be16(max_contours));
    maxp.extend_from_slice(&be16(0));
    maxp.extend_from_slice(&be16(0));
    maxp.extend_from_slice(&be16(2));
    maxp.extend_from_slice(&be16(0));
    maxp.extend_from_slice(&be16(0));
    maxp.extend_from_slice(&be16(0));
    maxp.extend_from_slice(&be16(0));
    maxp.extend_from_slice(&be16(0));
    maxp.extend_from_slice(&be16(0));
    maxp.extend_from_slice(&be16(0));
    maxp.extend_from_slice(&be16(0));

    let mut tables = vec![
        Table {
            tag: *b"glyf",
            data: glyf,
        },
        Table {
            tag: *b"head",
            data: head,
        },
        Table {
            tag: *b"hhea",
            data: hhea,
        },
        Table {
            tag: *b"hmtx",
            data: hmtx,
        },
        Table {
            tag: *b"loca",
            data: loca,
        },
        Table {
            tag: *b"maxp",
            data: maxp,
        },
    ];
    if let Some(raw) = metadata {
        tables.push(Table {
            tag: *b"OS/2",
            data: raw.to_vec(),
        });
    }
    tables.sort_by_key(|a| a.tag);

    let num_tables = tables.len() as u16;
    let mut out = Vec::new();
    out.extend_from_slice(&be32(0x0001_0000));
    out.extend_from_slice(&be16(num_tables));
    let mut search = 1u16;
    let mut entry = 0u16;
    while search * 2 <= num_tables {
        search *= 2;
        entry += 1;
    }
    out.extend_from_slice(&be16(search * 16));
    out.extend_from_slice(&be16(entry));
    out.extend_from_slice(&be16(num_tables * 16 - search * 16));

    let mut offsets = Vec::new();
    let mut cursor = 12 + 16 * tables.len();
    for t in &tables {
        let len = t.data.len();
        offsets.push(cursor);
        out.extend_from_slice(&t.tag);
        out.extend_from_slice(&be32(checksum(&t.data)));
        out.extend_from_slice(&be32(cursor as u32));
        out.extend_from_slice(&be32(len as u32));
        cursor += len;
        while cursor % 4 != 0 {
            cursor += 1;
        }
    }

    let mut head_off = 0usize;
    let mut head_len = 0usize;
    for (i, t) in tables.iter().enumerate() {
        if &t.tag == b"head" {
            head_off = offsets[i];
            head_len = t.data.len();
        }
        out.extend_from_slice(&t.data);
        while out.len() % 4 != 0 {
            out.push(0);
        }
    }

    let total = checksum(&out);
    let adjust = 0xB1B0_AFBAu32.wrapping_sub(total);
    if head_off != 0 && head_len >= 12 {
        out[head_off + 8..head_off + 12].copy_from_slice(&be32(adjust));
    }

    Ok((out, map))
}
