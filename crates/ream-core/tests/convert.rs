//! 端到端冒烟：把仓库里的样例转成 PDF，检查输出是完整的 PDF 1.7 文件。

mod common;

use std::path::Path;

#[test]
fn converts_sample_to_pdf() {
    let Some(font) = common::font_path() else {
        return;
    };
    let sample = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../samples/manual/zh-10p.docx");
    let out = std::env::temp_dir().join("ream-smoke.pdf");

    let st = ream_core::convert(&sample, &out, &font, 10.5, true).expect("convert");
    assert!(st.pages > 0, "pages {}", st.pages);
    assert!(st.glyphs > 0, "glyphs {}", st.glyphs);

    let bytes = std::fs::read(&out).expect("read pdf");
    assert!(bytes.starts_with(b"%PDF-1.7"), "header {:?}", &bytes[..8]);
    assert!(
        bytes.ends_with(b"%%EOF\n"),
        "trailer {:?}",
        &bytes[bytes.len() - 8..]
    );
    let _ = std::fs::remove_file(&out);
}
