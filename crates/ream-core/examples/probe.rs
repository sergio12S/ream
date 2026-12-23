use std::path::Path;

use ream_core::font::FontSet;

fn main() {
    let mut set = FontSet::new(Path::new(r"C:\Windows\Fonts\Deng.ttf")).expect("default font");
    for name in ["宋体", "Cambria", "微软雅黑", "黑体", "不存在的字体"] {
        let slot = set.resolve(name);
        match set.face(slot) {
            Some(f) => {
                let gid = f.glyph_index('中').map(|g| g.0);
                let adv = gid.and_then(|g| f.glyph_hor_advance(ttf_parser::GlyphId(g)));
                println!(
                    "{name} -> slot {slot} upem={} asc={} gid={:?} adv={:?}",
                    f.units_per_em(),
                    f.ascender(),
                    gid,
                    adv
                );
            }
            None => println!("{name} -> slot {slot} FACE FAILED"),
        }
    }
    println!("slots={}", set.len());
}
