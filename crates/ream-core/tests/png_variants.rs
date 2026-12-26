use ream_core::image::png_decode;

fn crc32(data: &[u8]) -> u32 {
    let mut crc = !0u32;
    for &b in data {
        crc ^= u32::from(b);
        for _ in 0..8 {
            crc = (crc >> 1) ^ (0xedb8_8320_u32 & 0u32.wrapping_sub(crc & 1));
        }
    }
    !crc
}
fn chunk(out: &mut Vec<u8>, name: &[u8; 4], data: &[u8]) {
    out.extend_from_slice(&(data.len() as u32).to_be_bytes());
    let start = out.len();
    out.extend_from_slice(name);
    out.extend_from_slice(data);
    let crc = crc32(&out[start..]);
    out.extend_from_slice(&crc.to_be_bytes());
}
#[allow(clippy::too_many_arguments)]
fn png(
    w: u32,
    h: u32,
    depth: u8,
    ctype: u8,
    interlace: u8,
    palette: &[u8],
    transparency: &[u8],
    raw: &[u8],
) -> Vec<u8> {
    let mut bytes = b"\x89PNG\r\n\x1a\n".to_vec();
    let ihdr = [
        w.to_be_bytes().as_slice(),
        h.to_be_bytes().as_slice(),
        &[depth, ctype, 0, 0, interlace],
    ]
    .concat();
    chunk(&mut bytes, b"IHDR", &ihdr);
    if !palette.is_empty() {
        chunk(&mut bytes, b"PLTE", palette)
    }
    if !transparency.is_empty() {
        chunk(&mut bytes, b"tRNS", transparency)
    }
    chunk(
        &mut bytes,
        b"IDAT",
        &miniz_oxide::deflate::compress_to_vec_zlib(raw, 6),
    );
    chunk(&mut bytes, b"IEND", &[]);
    bytes
}
#[test]
fn indexed_4_bit_odd_width_with_sub_filter_and_partial_alpha() {
    // Packed indices 1, 2, 3; last nibble is padding. Sub predicts bytes,
    // not palette pixels, so the second filter byte is 0x30 - 0x12.
    let palette = [0, 0, 0, 255, 10, 20, 30, 255, 40, 50, 60, 255];
    let b = png(
        3,
        1,
        4,
        3,
        0,
        &palette,
        &[0, 128, 255, 64],
        &[1, 0x12, 0x1e],
    );
    let d = png_decode(&b).expect("4-bit indexed PNG");
    assert_eq!((d.w, d.h, d.channels), (3, 1, 4));
    assert_eq!(
        d.pixels,
        [255, 10, 20, 128, 30, 255, 40, 255, 50, 60, 255, 64]
    );
}
#[test]
fn grayscale_1_bit_odd_width_and_up_filter() {
    let b = png(5, 2, 1, 0, 0, &[], &[], &[0, 0xa8, 2, 0xa8]);
    let d = png_decode(&b).expect("1-bit grayscale PNG");
    let expected: Vec<u8> = [255, 0, 255, 0, 255, 0, 255, 0, 255, 0]
        .into_iter()
        .flat_map(|v| [v, v, v])
        .collect();
    assert_eq!((d.w, d.h, d.channels), (5, 2, 3));
    assert_eq!(d.pixels, expected);
}
#[test]
fn grayscale_2_bit_transparency_is_based_on_raw_sample() {
    let b = png(4, 1, 2, 0, 0, &[], &[0, 2], &[0, 0x1b]);
    let d = png_decode(&b).expect("2-bit grayscale with transparency");
    assert_eq!(d.channels, 4);
    assert_eq!(
        d.pixels,
        [0, 0, 0, 255, 85, 85, 85, 255, 170, 170, 170, 0, 255, 255, 255, 255]
    );
}
#[test]
fn truecolor_16_bit_transparency_compares_both_bytes() {
    // These red samples are both close to 128 in 8-bit conversion,
    // but only the exact 0x8080 sample is transparent.
    let b = png(
        2,
        1,
        16,
        2,
        0,
        &[],
        &[0x80, 0x80, 0, 0, 0xff, 0xff],
        &[
            0, 0x80, 0x80, 0, 0, 0xff, 0xff, 0x80, 0x81, 0, 0, 0xff, 0xff,
        ],
    );
    let d = png_decode(&b).expect("16-bit RGB tRNS");
    assert_eq!(d.channels, 4);
    assert_eq!(d.pixels, [128, 0, 255, 0, 128, 0, 255, 255]);
}
#[test]
fn rgba_16_bit_rescales_samples_and_alpha() {
    let b = png(
        1,
        1,
        16,
        6,
        0,
        &[],
        &[],
        &[0, 0, 0, 0x80, 0, 0xff, 0xff, 0x12, 0x12],
    );
    let d = png_decode(&b).expect("16-bit RGBA");
    assert_eq!(d.channels, 4);
    assert_eq!(d.pixels, [0, 128, 255, 18]);
}
#[test]
fn adam7_small_grayscale_passes_scatter_in_raster_order() {
    // 3x3 pixels, pass 2 and 3 empty. The explicit pass rows are
    // (0); (2); (6,8); (1),(7); (3,4,5).
    let raw = [0, 0, 0, 20, 0, 60, 80, 0, 10, 0, 70, 0, 30, 40, 50];
    let b = png(3, 3, 8, 0, 1, &[], &[], &raw);
    let d = png_decode(&b).expect("Adam7 grayscale PNG");
    let expected: Vec<u8> = (0..9).flat_map(|v| [v * 10; 3]).collect();
    assert_eq!(d.pixels, expected);
}
#[test]
fn invalid_palette_index_is_rejected() {
    let b = png(1, 1, 8, 3, 0, &[32, 64, 128], &[], &[0, 1]);
    assert!(png_decode(&b).is_none());
}
#[test]
fn reject_crc_mismatch_and_missing_iend() {
    let b = png(1, 1, 8, 2, 0, &[], &[], &[0, 1, 2, 3]);
    let mut bad = b.clone();
    // Flip only the IEND CRC; IDAT is still perfectly decodable.
    *bad.last_mut().unwrap() ^= 1;
    assert!(png_decode(&bad).is_none());
    assert!(png_decode(&b[..b.len() - 12]).is_none());
}
