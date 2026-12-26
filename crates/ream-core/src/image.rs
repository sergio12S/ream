//! Image size probing and raster decoding. Output is always 8-bit RGB or RGBA pixels.

mod emf;
mod gif;
mod png;
mod svg;
pub(crate) use emf::{form as emf_form, wmf_form};
pub use gif::gif_decode;
pub use png::png_decode;
pub(crate) use svg::form as svg_form;

// Bound decoded pixels before inflating IDAT so a tiny compressed stream cannot expand into gigabytes.
const MAX_IMAGE_PIXELS: u64 = 64 * 1024 * 1024;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Kind {
    Jpeg,
    Png,
    Gif,
    /// Static SVG compiled into a native PDF Form XObject.
    Svg,
    /// Static bounded Enhanced Metafile compiled into a native Form XObject.
    Emf,
    /// Static bounded placeable Windows Metafile compiled to a Form XObject.
    Wmf,
    /// An internal DrawingML chart XML part, never decoded as a raster image.
    Chart,
    /// Native inline shape slot: consumed by layout, never raster decoded.
    Shape,
}

impl Kind {
    pub fn detect(data: &[u8]) -> Option<Kind> {
        if data.len() > 3 && data[0] == 0xFF && data[1] == 0xD8 {
            Some(Kind::Jpeg)
        } else if data.len() > 8 && &data[..8] == b"\x89PNG\r\n\x1a\n" {
            Some(Kind::Png)
        } else if data.len() >= 13 && matches!(&data[..6], b"GIF87a" | b"GIF89a") {
            Some(Kind::Gif)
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

    fn crc32(data: &[u8]) -> u32 {
        let mut crc = 0xffff_ffffu32;
        for &b in data {
            crc ^= b as u32;
            for _ in 0..8 {
                crc = (crc >> 1) ^ (0xedb8_8320u32 & 0u32.wrapping_sub(crc & 1));
            }
        }
        !crc
    }

    fn chunk(kind: &[u8; 4], data: &[u8]) -> Vec<u8> {
        let mut out = Vec::new();
        out.extend_from_slice(&(data.len() as u32).to_be_bytes());
        out.extend_from_slice(kind);
        out.extend_from_slice(data);
        let mut crc_in = kind.to_vec();
        crc_in.extend_from_slice(data);
        out.extend_from_slice(&crc32(&crc_in).to_be_bytes());
        out
    }

    fn make_png(w: u32, h: u32, ctype: u8, inflated: &[u8]) -> Vec<u8> {
        let mut png = b"\x89PNG\r\n\x1a\n".to_vec();
        let mut ihdr = Vec::new();
        ihdr.extend_from_slice(&w.to_be_bytes());
        ihdr.extend_from_slice(&h.to_be_bytes());
        ihdr.extend_from_slice(&[8, ctype, 0, 0, 0]);
        png.extend_from_slice(&chunk(b"IHDR", &ihdr));
        png.extend_from_slice(&chunk(
            b"IDAT",
            &miniz_oxide::deflate::compress_to_vec_zlib(inflated, 6),
        ));
        png.extend_from_slice(&chunk(b"IEND", &[]));
        png
    }

    #[test]
    fn valid_rgb_png_decodes_with_expected_rgba() {
        let inflated = [0u8, 255, 0, 0, 0, 255, 0];
        let png = make_png(2, 1, 2, &inflated);
        let decoded = png_decode(&png).unwrap();
        assert_eq!((decoded.w, decoded.h, decoded.channels), (2, 1, 3));
        assert_eq!(decoded.pixels, [255, 0, 0, 0, 255, 0]);
    }

    #[test]
    fn grayscale_alpha_png_preserves_alpha_and_gray() {
        let png = make_png(2, 1, 4, &[0, 70, 128, 200, 255]);
        let decoded = png_decode(&png).expect("grayscale alpha PNG");
        assert_eq!((decoded.w, decoded.h, decoded.channels), (2, 1, 4));
        assert_eq!(decoded.pixels, [70, 70, 70, 128, 200, 200, 200, 255]);
    }

    #[test]
    fn png_zlib_bomb_and_extreme_dimensions_are_bounded() {
        // IHDR promises 100x100 RGB (30,100 inflated bytes), while IDAT inflates to >5 MiB.
        // With the IDAT limit in place, inflation stops after ~30 KiB rather than reading 5 MiB.
        let big_zeros = vec![0u8; 5 * 1024 * 1024];
        let bomb = make_png(100, 100, 2, &big_zeros);
        assert!(png_decode(&bomb).is_none());

        let huge_dims = make_png(100_000, 100_000, 6, &[0]);
        assert!(png_decode(&huge_dims).is_none());

        let mut truncated = b"\x89PNG\r\n\x1a\n".to_vec();
        truncated.extend_from_slice(&u32::MAX.to_be_bytes());
        truncated.extend_from_slice(b"IDAT");
        assert!(png_decode(&truncated).is_none());
    }
}
