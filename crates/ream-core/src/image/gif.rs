//! GIF87a/GIF89a static rendering. Decode the first image on the logical screen.
//! Variable-length LZW and interlacing follow the GIF89a specification.

use super::{Decoded, MAX_IMAGE_PIXELS};

struct Reader<'a> {
    data: &'a [u8],
    pos: usize,
}

impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Option<&'a [u8]> {
        let end = self.pos.checked_add(n)?;
        let bytes = self.data.get(self.pos..end)?;
        self.pos = end;
        Some(bytes)
    }

    fn byte(&mut self) -> Option<u8> {
        Some(self.take(1)?[0])
    }

    fn u16(&mut self) -> Option<usize> {
        let b = self.take(2)?;
        Some(usize::from(u16::from_le_bytes([b[0], b[1]])))
    }

    fn palette(&mut self, packed: u8) -> Option<&'a [u8]> {
        self.take(3 * (2usize << (packed & 7)))
    }

    fn subblocks(&mut self, mut out: Option<&mut Vec<u8>>) -> Option<()> {
        loop {
            let n = usize::from(self.byte()?);
            if n == 0 {
                return Some(());
            }
            let block = self.take(n)?;
            if let Some(buf) = out.as_deref_mut() {
                buf.extend_from_slice(block);
            }
        }
    }
}

fn color_index(palette: &[u8], idx: u8) -> Option<[u8; 4]> {
    let i = usize::from(idx) * 3;
    let color = palette.get(i..i + 3)?;
    Some([color[0], color[1], color[2], 255])
}

// Decode only the advertised number of pixels; neither the LZW dictionary nor expansion is unbounded.
fn lzw(data: &[u8], min_bits: u8, expected: usize) -> Option<Vec<u8>> {
    if !(2..=8).contains(&min_bits) {
        return None;
    }
    let clear = 1usize << min_bits;
    let end = clear + 1;
    let mut next = end + 1;
    let mut width = min_bits + 1;
    let mut prefix = [0u16; 4096];
    let mut suffix = [0u8; 4096];
    let mut stack = [0u8; 4096];
    let mut prev: Option<usize> = None;
    let mut out = Vec::with_capacity(expected.min(8 * 1024 * 1024));
    let mut bits = 0u32;
    let mut available = 0u8;
    let mut src = data.iter().copied();

    loop {
        while available < width {
            bits |= u32::from(src.next()?) << available;
            available += 8;
        }
        let code = (bits & ((1u32 << width) - 1)) as usize;
        bits >>= width;
        available -= width;

        if code == clear {
            next = end + 1;
            width = min_bits + 1;
            prev = None;
            continue;
        }
        if code == end {
            return (out.len() == expected).then_some(out);
        }
        let special = code == next && prev.is_some() && next < 4096;
        if code >= next && !special {
            return None;
        }

        let mut cur = if special { prev? } else { code };
        let mut len = 0usize;
        while cur >= clear {
            if cur <= end || cur >= next || len == stack.len() - 1 {
                return None;
            }
            stack[len] = suffix[cur];
            len += 1;
            cur = usize::from(prefix[cur]);
        }
        let first = u8::try_from(cur).ok()?;
        stack[len] = first;
        len += 1;
        let extra = usize::from(special);
        if out.len().checked_add(len)?.checked_add(extra)? > expected {
            return None;
        }
        out.extend(stack[..len].iter().rev().copied());
        if special {
            out.push(first);
        }

        if let Some(previous) = prev {
            if next < 4096 {
                prefix[next] = u16::try_from(previous).ok()?;
                suffix[next] = first;
                next += 1;
                if width < 12 && next == (1usize << width) {
                    width += 1;
                }
            }
        } else if code >= clear {
            return None;
        }
        prev = Some(code);
    }
}

/// Decode the first GIF image as RGB(A), with the logical-screen offset and transparency.
/// Subsequent animation frames are deliberately not composited into this static PDF image.
pub fn gif_decode(data: &[u8]) -> Option<Decoded> {
    let mut r = Reader { data, pos: 0 };
    if !matches!(r.take(6)?, b"GIF87a" | b"GIF89a") {
        return None;
    }
    let width = r.u16()?;
    let height = r.u16()?;
    let pixels = width.checked_mul(height)?;
    if pixels == 0 || u64::try_from(pixels).ok()? > MAX_IMAGE_PIXELS {
        return None;
    }
    let packed = r.byte()?;
    let background_idx = r.byte()?;
    r.byte()?; // pixel aspect ratio; document drawing supplies its own geometry
    let global = if packed & 0x80 != 0 {
        Some(r.palette(packed)?)
    } else {
        None
    };
    let mut transparent = None;
    loop {
        match r.byte()? {
            0x21 => {
                let label = r.byte()?;
                if label == 0xf9 {
                    if r.byte()? != 4 {
                        return None;
                    }
                    let b = r.take(4)?;
                    transparent = (b[0] & 1 != 0).then_some(b[3]);
                    if r.byte()? != 0 {
                        return None;
                    }
                } else {
                    r.subblocks(None)?;
                    // A plain-text block is a graphic rendering block and consumes the GCE.
                    if label == 0x01 {
                        transparent = None;
                    }
                }
            }
            0x2c => {
                let left = r.u16()?;
                let top = r.u16()?;
                let w = r.u16()?;
                let h = r.u16()?;
                if w == 0 || h == 0 || left.checked_add(w)? > width || top.checked_add(h)? > height
                {
                    return None;
                }
                let flags = r.byte()?;
                let palette = if flags & 0x80 != 0 {
                    r.palette(flags)?
                } else {
                    global?
                };
                let min_bits = r.byte()?;
                let mut compressed = Vec::new();
                r.subblocks(Some(&mut compressed))?;
                let indices = lzw(&compressed, min_bits, w.checked_mul(h)?)?;
                let background = if transparent.is_some() {
                    [0, 0, 0, 0]
                } else {
                    global
                        .and_then(|p| color_index(p, background_idx))
                        .unwrap_or([0, 0, 0, 0])
                };
                let alpha = transparent.is_some() || background[3] == 0;
                let channels = if alpha { 4 } else { 3 };
                let n = pixels.checked_mul(usize::from(channels))?;
                let mut canvas = vec![0u8; n];
                for px in canvas.chunks_mut(usize::from(channels)) {
                    px.copy_from_slice(&background[..usize::from(channels)]);
                }
                let mut row_index = 0usize;
                let mut copy_row = |y: usize| -> Option<()> {
                    let start = row_index.checked_mul(w)?;
                    let row = indices.get(start..start.checked_add(w)?)?;
                    row_index += 1;
                    for (x, &i) in row.iter().enumerate() {
                        let rgba = color_index(palette, i)?;
                        if transparent == Some(i) {
                            continue;
                        }
                        let dst = ((top + y) * width + left + x) * usize::from(channels);
                        canvas[dst..dst + usize::from(channels)]
                            .copy_from_slice(&rgba[..usize::from(channels)]);
                    }
                    Some(())
                };
                if flags & 0x40 != 0 {
                    for (start, step) in [(0, 8), (4, 8), (2, 4), (1, 2)] {
                        for y in (start..h).step_by(step) {
                            copy_row(y)?;
                        }
                    }
                } else {
                    for y in 0..h {
                        copy_row(y)?;
                    }
                }
                return Some(Decoded {
                    w: u32::try_from(width).ok()?,
                    h: u32::try_from(height).ok()?,
                    channels,
                    pixels: canvas,
                });
            }
            _ => return None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Literal-only stream with a clear before each index: independent of dictionary construction.
    fn literal_gif(indices: &[u8], height: u16, flags: u8, transparency: bool) -> Vec<u8> {
        let mut gif = b"GIF89a".to_vec();
        gif.extend_from_slice(&2u16.to_le_bytes());
        gif.extend_from_slice(&height.to_le_bytes());
        gif.extend_from_slice(&[0x81, 0, 0]); // four colors
        gif.extend_from_slice(&[0, 0, 0, 255, 0, 0, 0, 255, 0, 0, 0, 255]);
        if transparency {
            gif.extend_from_slice(&[0x21, 0xf9, 4, 1, 0, 0, 0, 0]);
        }
        gif.extend_from_slice(&[0x2c, 0, 0, 0, 0, 2, 0]);
        gif.extend_from_slice(&height.to_le_bytes());
        gif.extend_from_slice(&[flags, 2]);
        let mut bits = 0u32;
        let mut n = 0;
        let mut data = Vec::new();
        for code in indices.iter().flat_map(|&v| [4, v]).chain([5]) {
            bits |= u32::from(code) << n;
            n += 3;
            if n >= 8 {
                data.push(bits as u8);
                bits >>= 8;
                n -= 8;
            }
        }
        if n > 0 {
            data.push(bits as u8);
        }
        gif.push(data.len() as u8);
        gif.extend_from_slice(&data);
        gif.extend_from_slice(&[0, 0x3b]);
        gif
    }

    #[test]
    fn gif_rgb_and_transparency() {
        let d = gif_decode(&literal_gif(&[1, 2, 3, 0], 2, 0, true)).unwrap();
        assert_eq!((d.w, d.h, d.channels), (2, 2, 4));
        assert_eq!(
            d.pixels,
            [255, 0, 0, 255, 0, 255, 0, 255, 0, 0, 255, 255, 0, 0, 0, 0]
        );
        let opaque = gif_decode(&literal_gif(&[1, 2], 1, 0, false)).unwrap();
        assert_eq!(opaque.pixels, [255, 0, 0, 0, 255, 0]);
    }

    #[test]
    fn gif_interlace_order() {
        // Rows 0, 2, 1, 3 are supplied by the four-pass encoder.
        let d = gif_decode(&literal_gif(&[1, 1, 3, 3, 2, 2, 0, 0], 4, 0x40, false)).unwrap();
        let rows: Vec<[u8; 3]> = d
            .pixels
            .as_chunks::<6>()
            .0
            .iter()
            .map(|r| [r[0], r[1], r[2]])
            .collect();
        assert_eq!(rows, [[255, 0, 0], [0, 255, 0], [0, 0, 255], [0, 0, 0]]);
    }

    #[test]
    fn gif_lzw_dictionary_and_limits() {
        // Clear, 1, 6 (= "11", KwKwK), 7 (= "111", after width increases), end.
        let mut bits = 0u32;
        let mut n = 0u32;
        for (code, width) in [(4, 3), (1, 3), (6, 3), (7, 3), (5, 4)] {
            bits |= code << n;
            n += width;
        }
        let packed = bits.to_le_bytes();
        assert_eq!(lzw(&packed, 2, 6).unwrap(), vec![1; 6]);
        assert!(lzw(&packed, 2, 5).is_none());
        assert!(gif_decode(&literal_gif(&[1], 2, 0, false)).is_none());
        let mut huge = literal_gif(&[1, 2], 1, 0, false);
        huge[6..10].copy_from_slice(&[255, 255, 255, 255]);
        assert!(gif_decode(&huge).is_none());
    }
}
