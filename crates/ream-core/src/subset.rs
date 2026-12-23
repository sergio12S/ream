use std::collections::BTreeMap;
use std::collections::BTreeSet;

use ttf_parser::{Face, GlyphId, OutlineBuilder};

#[derive(Clone, Copy)]
struct Pt {
    x: f32,
    y: f32,
    on: bool,
}

struct Builder {
    contours: Vec<Vec<Pt>>,
    cur: Vec<Pt>,
    cubics: bool,
}

impl Builder {
    fn new() -> Self {
        Builder {
            contours: Vec::new(),
            cur: Vec::new(),
            cubics: false,
        }
    }

    // 最后一个轮廓在 close 之后仍需落表，否则丢失。
    fn flush(&mut self) {
        if !self.cur.is_empty() {
            self.contours.push(std::mem::take(&mut self.cur));
        }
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
    fn curve_to(&mut self, _: f32, _: f32, _: f32, _: f32, _: f32, _: f32) {
        self.cubics = true;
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

/// 生成只含所需字形的 TrueType 字体。返回字体字节与旧 gid 到新 gid 的映射。
pub fn subset(
    face: &Face<'_>,
    upem: u16,
    used: &BTreeSet<u16>,
) -> Option<(Vec<u8>, BTreeMap<u16, u16>)> {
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

    // gid 0：空字形
    let adv0 = face.glyph_hor_advance(GlyphId(0)).unwrap_or(0);
    hmtx.extend_from_slice(&be16(adv0));
    hmtx.extend_from_slice(&be16s(0));
    adv_max = adv_max.max(adv0);
    loca.extend_from_slice(&be32(0));

    for g in &old_gids {
        let mut b = Builder::new();
        // 无轮廓字形（空格等）返回 None，按空字形处理。
        face.outline_glyph(GlyphId(*g), &mut b);
        b.flush();
        if b.cubics {
            return None;
        }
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

    Some((out, map))
}
