#![allow(dead_code)]

use std::path::PathBuf;

/// 缺省字体候选，与 ream-cli 的查找顺序一致。CI 装 fonts-noto-cjk 后命中 Linux 条目。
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

/// 第一个存在的候选字体。缺失时测试自行跳过，避免在无中文字体的机器上误报失败。
/// 设 REAM_TEST_FONT 可指定字体文件，用来验证 CFF 等非默认轮廓。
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
