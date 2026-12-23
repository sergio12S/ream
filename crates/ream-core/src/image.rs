//! Image size probing and PNG decoding. Output is always 8-bit RGB or RGBA pixels.

use miniz_oxide::inflate::decompress_to_vec_zlib;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Kind {
    Jpeg,
    Png,
}

impl Kind {
    pub fn detect(data: &[u8]) -> Option<Kind> {
        if data.len() > 3 && data[0] == 0xFF && data[1] == 0xD8 {
            Some(Kind::Jpeg)
        } else if data.len() > 8 && &data[..8] == b"\x89PNG\r\n\x1a\n" {
            Some(Kind::Png)
        } else {
            None
        }
    }
}

/// JPEG width, height and component count (1 grayscale, 3 colour).
pub fn jpeg_info(data: &[u8]) -> Option<(u32, u32, u8)> {
    let mut i = 2;
    while i + 9 < data.len() {
        if data[i] != 0xFF {
            i += 1;
            continue;
        }
        let m = data[i + 1];
        if m == 0xD8 || m == 0x01 || (0xD0..=0xD7).contains(&m) {
            i += 2;
            continue;
        }
        let len = ((data[i + 2] as usize) << 8) | data[i + 3] as usize;
        let is_sof = (0xC0..=0xCF).contains(&m) && !matches!(m, 0xC4 | 0xC8 | 0xCC);
        if is_sof && i + 9 < data.len() {
            let h = ((data[i + 5] as u32) << 8) | data[i + 6] as u32;
            let w = ((data[i + 7] as u32) << 8) | data[i + 8] as u32;
            return Some((w, h, data[i + 9]));
        }
        if len < 2 {
            return None;
        }
        i += 2 + len;
    }
    None
}

pub struct Media {
    pub kind: Kind,
    pub bytes: Vec<u8>,
}

pub struct Decoded {
    pub w: u32,
    pub h: u32,
    /// 3 for RGB, 4 for RGBA.
    pub channels: u8,
    pub pixels: Vec<u8>,
}

fn be32(b: &[u8], off: usize) -> u32 {
    u32::from_be_bytes([b[off], b[off + 1], b[off + 2], b[off + 3]])
}

/// Accepts 8-bit non-interlaced PNG only; anything else reports `None` and the caller skips the image.
pub fn png_decode(data: &[u8]) -> Option<Decoded> {
    if Kind::detect(data) != Some(Kind::Png) {
        return None;
    }
    let mut w = 0u32;
    let mut h = 0u32;
    let mut depth = 8u8;
    let mut ctype = 0u8;
    let mut interlace = 0u8;
    let mut plte: Vec<u8> = Vec::new();
    let mut idat: Vec<u8> = Vec::new();

    let mut i = 8;
    while i + 8 <= data.len() {
        let len = be32(data, i) as usize;
        let end = (i + 8 + len).min(data.len());
        let body = &data[i + 8..end];
        match &data[i + 4..i + 8] {
            b"IHDR" if body.len() >= 13 => {
                w = be32(body, 0);
                h = be32(body, 4);
                depth = body[8];
                ctype = body[9];
                interlace = body[12];
            }
            b"PLTE" => plte = body.to_vec(),
            b"IDAT" => idat.extend_from_slice(body),
            b"IEND" => break,
            _ => {}
        }
        if len > data.len() {
            break;
        }
        i += 12 + len;
    }

    if depth != 8 || interlace != 0 || w == 0 || h == 0 {
        return None;
    }
    let ch: usize = match ctype {
        0 => 1,
        2 => 3,
        3 => 1,
        4 => 2,
        6 => 4,
        _ => return None,
    };
    let raw = decompress_to_vec_zlib(&idat).ok()?;
    let stride = w as usize * ch;
    if raw.len() < (stride + 1) * h as usize {
        return None;
    }

    let mut out = vec![0u8; stride * h as usize];
    for y in 0..h as usize {
        let filter = raw[y * (stride + 1)] as usize;
        let src = y * (stride + 1) + 1;
        for x in 0..stride {
            let a = if x >= ch { out[y * stride + x - ch] } else { 0 };
            let b = if y > 0 { out[(y - 1) * stride + x] } else { 0 };
            let c = if y > 0 && x >= ch {
                out[(y - 1) * stride + x - ch]
            } else {
                0
            };
            let v = raw[src + x] as i32;
            let pred = match filter {
                0 => 0,
                1 => a as i32,
                2 => b as i32,
                3 => (a as i32 + b as i32) / 2,
                4 => {
                    let p = a as i32 + b as i32 - c as i32;
                    let pa = (p - a as i32).abs();
                    let pb = (p - b as i32).abs();
                    let pc = (p - c as i32).abs();
                    if pa <= pb && pa <= pc {
                        a as i32
                    } else if pb <= pc {
                        b as i32
                    } else {
                        c as i32
                    }
                }
                _ => return None,
            };
            out[y * stride + x] = (v + pred) as u8;
        }
    }

    let pixels = match ctype {
        0 => out.iter().flat_map(|&g| [g, g, g]).collect(),
        2 => out,
        3 => {
            if plte.len() < 3 {
                return None;
            }
            out.iter()
                .flat_map(|&idx| {
                    let o = idx as usize * 3;

                    if o + 2 < plte.len() {
                        [plte[o], plte[o + 1], plte[o + 2]]
                    } else {
                        [0, 0, 0]
                    }
                })
                .collect()
        }
        4 => out.iter().flat_map(|&v| [v, v, v, v]).collect::<Vec<u8>>(),
        _ => out,
    };

    let channels = if ctype == 4 || ctype == 6 { 4 } else { 3 };
    Some(Decoded {
        w,
        h,
        channels,
        pixels,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_unknown() {
        assert!(Kind::detect(b"GIF89a").is_none());
    }

    #[test]
    fn jpeg_sof_is_parsed() {
        // SOI + empty APP0 + SOF0 declaring 100x50 with 3 components
        let mut d = vec![0xFF, 0xD8];
        d.extend_from_slice(&[0xFF, 0xE0, 0x00, 0x02]);
        d.extend_from_slice(&[0xFF, 0xC0, 0x00, 0x11, 0x08, 0x00, 0x32, 0x00, 0x64, 0x03]);
        assert_eq!(jpeg_info(&d), Some((100, 50, 3)));
    }
}
