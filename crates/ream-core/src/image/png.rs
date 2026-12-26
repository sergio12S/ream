//! Static PNG decode, including packed samples, transparency, 16-bit samples
//! reduced to 8-bit output and Adam7 passes. The IDAT default image of an APNG
//! is decoded as a static image; animation and colour-profile conversion are
//! not performed. See W3C PNG Third Edition (https://www.w3.org/TR/png-3/).
use super::{Decoded, Kind, MAX_IMAGE_PIXELS};
use miniz_oxide::inflate::decompress_to_vec_zlib_with_limit;

const MAX_INFLATED_BYTES: u64 = MAX_IMAGE_PIXELS * 5;

const fn crc_table() -> [u32; 256] {
    let mut out = [0; 256];
    let mut i = 0;
    while i < out.len() {
        let mut v = i as u32;
        let mut j = 0;
        while j < 8 {
            v = (v >> 1) ^ (0xedb8_8320 & 0u32.wrapping_sub(v & 1));
            j += 1;
        }
        out[i] = v;
        i += 1;
    }
    out
}
const CRC_TABLE: [u32; 256] = crc_table();
fn crc32(data: &[u8]) -> u32 {
    !data.iter().fold(!0u32, |crc, &b| {
        (crc >> 8) ^ CRC_TABLE[((crc as u8) ^ b) as usize]
    })
}

fn chunk<'a>(data: &'a [u8], pos: &mut usize) -> Option<(&'a [u8; 4], &'a [u8])> {
    let start = *pos;
    let len = u32::from_be_bytes(data.get(start..start.checked_add(4)?)?.try_into().ok()?) as usize;
    let type_start = start.checked_add(4)?;
    let body_start = type_start.checked_add(4)?;
    let body_end = body_start.checked_add(len)?;
    let end = body_end.checked_add(4)?;
    let name: &[u8; 4] = data.get(type_start..body_start)?.try_into().ok()?;
    let body = data.get(body_start..body_end)?;
    let crc = u32::from_be_bytes(data.get(body_end..end)?.try_into().ok()?);
    if crc32(data.get(type_start..body_end)?) != crc {
        return None;
    }
    *pos = end;
    Some((name, body))
}

#[derive(Clone, Copy)]
struct Header {
    w: usize,
    h: usize,
    depth: usize,
    kind: u8,
    samples: usize,
    interlaced: bool,
}
impl Header {
    fn parse(b: &[u8]) -> Option<Self> {
        if b.len() != 13 || b[10] != 0 || b[11] != 0 || b[12] > 1 {
            return None;
        }
        let w = u32::from_be_bytes(b[..4].try_into().ok()?) as usize;
        let h = u32::from_be_bytes(b[4..8].try_into().ok()?) as usize;
        if w == 0 || h == 0 || (w as u64).checked_mul(h as u64)? > MAX_IMAGE_PIXELS {
            return None;
        }
        let depth = b[8] as usize;
        let kind = b[9];
        let samples = match (kind, depth) {
            (0, 1 | 2 | 4 | 8 | 16) | (3, 1 | 2 | 4 | 8) => 1,
            (2, 8 | 16) => 3,
            (4, 8 | 16) => 2,
            (6, 8 | 16) => 4,
            _ => return None,
        };
        Some(Self {
            w,
            h,
            depth,
            kind,
            samples,
            interlaced: b[12] == 1,
        })
    }

    fn sample_max(self) -> u16 {
        ((1u32 << self.depth) - 1) as u16
    }
}

enum Transparency<'a> {
    None,
    Gray(u16),
    Rgb([u16; 3]),
    Palette(&'a [u8]),
}
fn transparency<'a>(h: Header, palette: &[u8], data: Option<&'a [u8]>) -> Option<Transparency<'a>> {
    let Some(data) = data else {
        return Some(Transparency::None);
    };
    let read = |i: usize| u16::from_be_bytes([data[i], data[i + 1]]);
    let max = h.sample_max();
    Some(match h.kind {
        0 if data.len() == 2 && read(0) <= max => Transparency::Gray(read(0)),
        2 if data.len() == 6 && [read(0), read(2), read(4)].iter().all(|&v| v <= max) => {
            Transparency::Rgb([read(0), read(2), read(4)])
        }
        3 if !data.is_empty() && data.len() <= palette.len() / 3 => Transparency::Palette(data),
        _ => return None,
    })
}

struct Pass {
    x: usize,
    y: usize,
    dx: usize,
    dy: usize,
    w: usize,
    h: usize,
    stride: usize,
}
impl Pass {
    fn new(h: Header, (x, y, dx, dy): (usize, usize, usize, usize)) -> Option<Self> {
        let w = h.w.saturating_sub(x).div_ceil(dx);
        let height = h.h.saturating_sub(y).div_ceil(dy);
        if w == 0 || height == 0 {
            return None;
        }
        let stride = w.checked_mul(h.samples)?.checked_mul(h.depth)?.div_ceil(8);
        Some(Self {
            x,
            y,
            dx,
            dy,
            w,
            h: height,
            stride,
        })
    }
    fn bytes(&self) -> Option<usize> {
        self.stride.checked_add(1)?.checked_mul(self.h)
    }
}

fn paeth(a: u8, b: u8, c: u8) -> u8 {
    let (a, b, c) = (i32::from(a), i32::from(b), i32::from(c));
    let p = a + b - c;
    let (pa, pb, pc) = ((p - a).abs(), (p - b).abs(), (p - c).abs());
    if pa <= pb && pa <= pc {
        a as u8
    } else if pb <= pc {
        b as u8
    } else {
        c as u8
    }
}

fn unfilter(row: &mut [u8], previous: &[u8], bpp: usize, filter: u8) -> Option<()> {
    if filter > 4 {
        return None;
    }
    if filter == 0 {
        return Some(());
    }
    for x in 0..row.len() {
        let a = x.checked_sub(bpp).map(|i| row[i]).unwrap_or(0);
        let b = previous.get(x).copied().unwrap_or(0);
        let c = x
            .checked_sub(bpp)
            .and_then(|i| previous.get(i))
            .copied()
            .unwrap_or(0);
        let pred = match filter {
            1 => a,
            2 => b,
            3 => ((u16::from(a) + u16::from(b)) / 2) as u8,
            4 => paeth(a, b, c),
            _ => return None,
        };
        row[x] = row[x].wrapping_add(pred);
    }
    Some(())
}

fn sample(row: &[u8], index: usize, depth: usize) -> u16 {
    match depth {
        16 => u16::from_be_bytes([row[index * 2], row[index * 2 + 1]]),
        8 => u16::from(row[index]),
        _ => {
            let bit = index * depth;
            u16::from((row[bit / 8] >> (8 - depth - bit % 8)) & ((1u8 << depth) - 1))
        }
    }
}

fn pixel(
    row: &[u8],
    x: usize,
    h: Header,
    palette: &[u8],
    trns: &Transparency<'_>,
    out: &mut [u8],
) -> Option<()> {
    let get = |i: usize| sample(row, x * h.samples + i, h.depth);
    let max = u32::from(h.sample_max());
    let scale = |v: u16| ((u32::from(v) * 255 + max / 2) / max) as u8;
    let mut alpha = 255;
    let rgb = match h.kind {
        0 | 4 => {
            let g = get(0);
            if h.kind == 4 {
                alpha = scale(get(1))
            } else if matches!(trns,Transparency::Gray(v) if *v==g) {
                alpha = 0
            }
            [scale(g); 3]
        }
        2 | 6 => {
            let rgb = [get(0), get(1), get(2)];
            if h.kind == 6 {
                alpha = scale(get(3))
            } else if matches!(trns,Transparency::Rgb(v) if *v==rgb) {
                alpha = 0
            }
            rgb.map(scale)
        }
        3 => {
            let index = get(0) as usize;
            let start = index.checked_mul(3)?;
            let rgb: [u8; 3] = palette.get(start..start.checked_add(3)?)?.try_into().ok()?;
            if let Transparency::Palette(a) = trns {
                alpha = a.get(index).copied().unwrap_or(255)
            }
            rgb
        }
        _ => return None,
    };
    out[..3].copy_from_slice(&rgb);
    if out.len() == 4 {
        out[3] = alpha
    }
    Some(())
}

pub fn png_decode(data: &[u8]) -> Option<Decoded> {
    if Kind::detect(data) != Some(Kind::Png) {
        return None;
    }
    let mut pos = 8;
    let (name, body) = chunk(data, &mut pos)?;
    if name != b"IHDR" {
        return None;
    }
    let h = Header::parse(body)?;
    let mut palette = None;
    let mut trns = None;
    let mut idat = Vec::new();
    let mut saw_idat = false;
    let mut closed_idat = false;
    let mut ended = false;
    while pos < data.len() {
        let (name, body) = chunk(data, &mut pos)?;
        if saw_idat && name != b"IDAT" {
            closed_idat = true
        }
        match name {
            b"IHDR" => return None,
            b"PLTE"
                if !saw_idat
                    && palette.is_none()
                    && !matches!(h.kind, 0 | 4)
                    && !body.is_empty()
                    && body.len() % 3 == 0
                    && body.len() <= 768 =>
            {
                if h.kind == 3 && body.len() / 3 > 1usize << h.depth {
                    return None;
                }
                palette = Some(body);
            }
            b"tRNS" if !saw_idat && trns.is_none() && (h.kind != 3 || palette.is_some()) => {
                trns = Some(body)
            }
            b"IDAT" if !closed_idat => {
                saw_idat = true;
                idat.try_reserve(body.len()).ok()?;
                idat.extend_from_slice(body);
            }
            b"IEND" if saw_idat && body.is_empty() => {
                ended = true;
                break;
            }
            b"PLTE" | b"tRNS" | b"IDAT" | b"IEND" => return None,
            // An unknown critical chunk changes decoding semantics.
            _ if name[0] & 0x20 == 0 => return None,
            _ => {}
        }
    }
    if !ended || idat.is_empty() || h.kind == 3 && palette.is_none() {
        return None;
    }
    let palette = palette.unwrap_or(&[]);
    let trns = transparency(h, palette, trns)?;
    let channels = if matches!(h.kind, 4 | 6) || !matches!(trns, Transparency::None) {
        4usize
    } else {
        3
    };
    const ADAM7: [(usize, usize, usize, usize); 7] = [
        (0, 0, 8, 8),
        (4, 0, 8, 8),
        (0, 4, 4, 8),
        (2, 0, 4, 4),
        (0, 2, 2, 4),
        (1, 0, 2, 2),
        (0, 1, 1, 2),
    ];
    const NORMAL: [(usize, usize, usize, usize); 1] = [(0, 0, 1, 1)];
    let geometry = if h.interlaced {
        ADAM7.as_slice()
    } else {
        NORMAL.as_slice()
    };
    let passes: Vec<Pass> = geometry.iter().filter_map(|&g| Pass::new(h, g)).collect();
    let raw_len = passes
        .iter()
        .try_fold(0usize, |n, p| n.checked_add(p.bytes()?))?;
    if raw_len as u64 > MAX_INFLATED_BYTES {
        return None;
    }
    let mut raw = decompress_to_vec_zlib_with_limit(&idat, raw_len).ok()?;
    if raw.len() != raw_len {
        return None;
    }
    drop(idat);
    let len = h.w.checked_mul(h.h)?.checked_mul(channels)?;
    let mut pixels = Vec::new();
    pixels.try_reserve_exact(len).ok()?;
    pixels.resize(len, 0);
    let bpp = (h.samples * h.depth).div_ceil(8);
    let mut offset = 0;
    for pass in passes {
        for y in 0..pass.h {
            let (done, remaining) = raw.split_at_mut(offset);
            let filter = remaining[0];
            let row = &mut remaining[1..1 + pass.stride];
            let prev = if y == 0 {
                &[][..]
            } else {
                &done[done.len() - pass.stride..]
            };
            unfilter(row, prev, bpp, filter)?;
            let dst_y = pass.y + y * pass.dy;
            // Fast path preserves raw 8-bit RGB and RGBA without conversion.
            if pass.dx == 1
                && h.depth == 8
                && matches!(h.kind, 2 | 6)
                && matches!(trns, Transparency::None)
            {
                let start = (dst_y * h.w + pass.x) * channels;
                pixels[start..start + row.len()].copy_from_slice(row);
            } else {
                for x in 0..pass.w {
                    let start = (dst_y * h.w + pass.x + x * pass.dx) * channels;
                    pixel(
                        row,
                        x,
                        h,
                        palette,
                        &trns,
                        &mut pixels[start..start + channels],
                    )?;
                }
            }
            offset += pass.stride + 1;
        }
    }
    Some(Decoded {
        w: h.w as u32,
        h: h.h as u32,
        channels: channels as u8,
        pixels,
    })
}
