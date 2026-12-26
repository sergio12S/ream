#![allow(dead_code)]

use std::path::PathBuf;

/// Default font candidates, matching ream-cli order. CI installs fonts-noto-cjk, hitting the Linux entries.
pub const FONT_CANDIDATES: &[&str] = &[
    r"C:\Windows\Fonts\Deng.ttf",
    r"C:\Windows\Fonts\msyh.ttc",
    r"C:\Windows\Fonts\simsun.ttc",
    r"C:\Windows\Fonts\simhei.ttf",
    "/System/Library/Fonts/PingFang.ttc",
    "/System/Library/Fonts/Hiragino Sans GB.ttc",
    "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc",
    "/usr/share/fonts/noto-cjk/NotoSansCJK-Regular.ttc",
    "/usr/share/fonts/truetype/noto/NotoSansCJK-Regular.ttc",
    "/usr/share/fonts/truetype/wqy/wqy-microhei.ttc",
    "/usr/share/fonts/truetype/wqy/wqy-zenhei.ttc",
];

/// First existing candidate. A missing font makes the test skip rather than fail on machines without CJK fonts.
/// REAM_TEST_FONT pins one font file, used to exercise non-default outlines such as CFF.
pub fn font_path() -> Option<PathBuf> {
    if let Some(v) = std::env::var_os("REAM_TEST_FONT") {
        let p = PathBuf::from(v);
        return p.is_file().then_some(p);
    }
    FONT_CANDIDATES
        .iter()
        .map(PathBuf::from)
        .find(|p| p.is_file())
}

pub fn font_data() -> Option<Vec<u8>> {
    font_path().and_then(|p| std::fs::read(p).ok())
}

/// Geometry-only fixtures that measure visible cell frames must explicitly
/// request a grid; an unstyled Word table is borderless.
pub fn grid_styles() -> ream_core::styles::StyleTable {
    let parsed = ream_core::styles::parse_styles(
        r#"<w:styles xmlns:w="urn:w"><w:style w:type="table" w:styleId="FixtureGrid" w:default="1"><w:tblPr>
        <w:tblCellMar><w:left w:w="108"/><w:right w:w="108"/></w:tblCellMar>
        <w:tblBorders><w:top w:val="single" w:sz="4"/><w:left w:val="single" w:sz="4"/>
        <w:bottom w:val="single" w:sz="4"/><w:right w:val="single" w:sz="4"/>
        <w:insideH w:val="single" w:sz="4"/><w:insideV w:val="single" w:sz="4"/></w:tblBorders>
        </w:tblPr></w:style></w:styles>"#,
        &ream_core::theme::Theme::default(),
    );
    ream_core::styles::StyleTable {
        defs: parsed.defs,
        default_table: parsed.default_table,
        ..ream_core::styles::StyleTable::default()
    }
}
