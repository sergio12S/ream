use std::collections::BTreeMap;

use quick_xml::events::Event;

use crate::xml::{attr, reader};

/// Theme font group. `ea` is usually empty; Chinese comes from `script="Hans"`.
#[derive(Debug, Clone, Default)]
pub struct FontGroup {
    pub latin: String,
    pub ea: String,
    pub hans: String,
    pub hant: String,
    pub jpan: String,
    pub hang: String,
}

#[derive(Debug, Clone, Default)]
pub struct Theme {
    pub major: FontGroup,
    pub minor: FontGroup,
    /// Whether the `script="Hans"` mapping applies. Word keys it to the run language, so a
    /// document whose East Asian language is not Chinese takes its default face instead.
    pub hans: bool,
    /// East Asian language tag (`w:themeFontLang` / `w:lang`), used to pick script theme fonts.
    pub lang_ea: Option<String>,
    /// DrawingML colour scheme slots (`dk1`, `lt1`, `accent1`, ...) as `0xRRGGBB`.
    pub clr_scheme: BTreeMap<String, u32>,
}

impl Theme {
    fn group(&self, key: &str) -> &FontGroup {
        if key.starts_with("major") {
            &self.major
        } else {
            &self.minor
        }
    }

    /// Latin font behind `w:asciiTheme` / `w:hAnsiTheme`.
    pub fn latin_for(&self, key: &str) -> Option<String> {
        let g = self.group(key);
        (!g.latin.is_empty()).then(|| g.latin.clone())
    }

    /// East Asian font behind `w:eastAsiaTheme`.
    pub fn east_asian_for(&self, key: &str) -> Option<String> {
        let g = self.group(key);
        if !g.ea.is_empty() {
            return Some(g.ea.clone());
        }
        if let Some(l) = self.lang_ea.as_deref().map(|s| s.to_ascii_lowercase()) {
            let script = if l.starts_with("ja") {
                Some(&g.jpan)
            } else if l.starts_with("ko") {
                Some(&g.hang)
            } else if l.starts_with("zh-tw")
                || l.starts_with("zh-hk")
                || l.starts_with("zh-mo")
                || l.starts_with("zh-hant")
            {
                Some(&g.hant)
            } else if l.starts_with("zh") {
                Some(&g.hans)
            } else {
                None
            };
            if let Some(face) = script.filter(|s| !s.is_empty()) {
                return Some(face.clone());
            }
        }
        let pick = if self.hans { &g.hans } else { &g.ea };
        (!pick.is_empty()).then(|| pick.clone())
    }

    /// Resolve a DrawingML `schemeClr` name through the document theme. `tx1`/`bg1`/`tx2`/`bg2`
    /// alias `dk1`/`lt1`/`dk2`/`lt2`. Themes without a colour scheme fall back to Office defaults.
    pub fn scheme_color(&self, key: &str) -> Option<u32> {
        let slot = match key {
            "tx1" => "dk1",
            "bg1" => "lt1",
            "tx2" => "dk2",
            "bg2" => "lt2",
            other => other,
        };
        if let Some(c) = self.clr_scheme.get(slot) {
            return Some(*c);
        }
        if !self.clr_scheme.is_empty() {
            return None;
        }
        match slot {
            "dk1" => Some(0x000000),
            "lt1" => Some(0xFFFFFF),
            "dk2" => Some(0x44546A),
            "lt2" => Some(0xE7E6E6),
            "accent1" => Some(0x4472C4),
            "accent2" => Some(0xED7D31),
            "accent3" => Some(0xA5A5A5),
            "accent4" => Some(0xFFC000),
            "accent5" => Some(0x5B9BD5),
            "accent6" => Some(0x70AD47),
            "hlink" => Some(0x0563C1),
            "folHlink" => Some(0x954F72),
            _ => None,
        }
    }
}

fn parse_hex_rgb(s: &str) -> Option<u32> {
    let s = s.trim();
    (s.len() == 6)
        .then(|| u32::from_str_radix(s, 16).ok())
        .flatten()
}

fn g_mut(t: &mut Theme, major: bool) -> &mut FontGroup {
    if major {
        &mut t.major
    } else {
        &mut t.minor
    }
}

pub fn parse_theme(xml: &str) -> Theme {
    let mut t = Theme::default();
    let mut major = false;
    let mut minor = false;
    let mut in_clr_scheme = false;
    let mut clr_slot: Option<String> = None;

    let mut r = reader(xml);
    while let Ok(ev) = r.read_event() {
        match ev {
            Event::Start(e) | Event::Empty(e) => {
                let name = e.local_name().as_ref().to_vec();
                if name == b"clrScheme" {
                    in_clr_scheme = true;
                    clr_slot = None;
                } else if in_clr_scheme {
                    match name.as_slice() {
                        b"dk1" | b"lt1" | b"dk2" | b"lt2" | b"accent1" | b"accent2"
                        | b"accent3" | b"accent4" | b"accent5" | b"accent6" | b"hlink"
                        | b"folHlink" => {
                            clr_slot = Some(String::from_utf8_lossy(&name).into_owned());
                        }
                        b"srgbClr" | b"sysClr" => {
                            let val = if name == b"srgbClr" {
                                attr(&e, b"val")
                            } else {
                                attr(&e, b"lastClr").or_else(|| match attr(&e, b"val").as_deref() {
                                    Some("windowText") => Some("000000".to_string()),
                                    Some("window") => Some("FFFFFF".to_string()),
                                    _ => None,
                                })
                            };
                            if let (Some(slot), Some(rgb)) =
                                (clr_slot.as_deref(), val.as_deref().and_then(parse_hex_rgb))
                            {
                                t.clr_scheme.insert(slot.to_string(), rgb);
                            }
                        }
                        _ => {}
                    }
                }
                match name.as_slice() {
                    b"majorFont" => {
                        major = true;
                        minor = false;
                    }
                    b"minorFont" => {
                        minor = true;
                        major = false;
                    }
                    b"latin" if major => {
                        t.major.latin = attr(&e, b"typeface").unwrap_or_default();
                    }
                    b"latin" if minor => {
                        t.minor.latin = attr(&e, b"typeface").unwrap_or_default();
                    }
                    b"ea" if major => t.major.ea = attr(&e, b"typeface").unwrap_or_default(),
                    b"ea" if minor => t.minor.ea = attr(&e, b"typeface").unwrap_or_default(),
                    b"font" if major || minor => {
                        let face = attr(&e, b"typeface").unwrap_or_default();
                        let slot = match attr(&e, b"script").as_deref() {
                            Some("Hans") => &mut g_mut(&mut t, major).hans,
                            Some("Hant") => &mut g_mut(&mut t, major).hant,
                            Some("Jpan") => &mut g_mut(&mut t, major).jpan,
                            Some("Hang") => &mut g_mut(&mut t, major).hang,
                            _ => continue,
                        };
                        *slot = face;
                    }
                    _ => {}
                }
            }
            Event::End(e) => {
                let name = e.local_name().as_ref().to_vec();
                if name == b"clrScheme" {
                    in_clr_scheme = false;
                    clr_slot = None;
                }
                match name.as_slice() {
                    b"majorFont" => major = false,
                    b"minorFont" => minor = false,
                    _ => {}
                }
            }
            Event::Eof => break,
            _ => {}
        }
    }
    t
}

#[cfg(test)]
mod tests {
    use super::*;

    const THEME_XML: &str = r#"<a:theme xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main">
        <a:themeElements><a:fontScheme name="t">
            <a:majorFont><a:latin typeface="Cambria"/><a:ea typeface="MajorEa"/>
                <a:font script="Hans" typeface="SimSun"/><a:font script="Jpan" typeface="MS Mincho"/></a:majorFont>
            <a:minorFont><a:latin typeface="Calibri"/><a:ea typeface=""/>
                <a:font script="Hans" typeface="DengXian"/><a:font script="Hant" typeface="PMingLiU"/>
                <a:font script="Jpan" typeface="MS Mincho"/><a:font script="Hang" typeface="Malgun Gothic"/></a:minorFont>
        </a:fontScheme></a:themeElements></a:theme>"#;

    #[test]
    fn minor_ea_follows_theme_font_lang_script() {
        let mut t = parse_theme(THEME_XML);
        t.hans = false;
        t.lang_ea = Some("ja-JP".to_string());
        assert_eq!(
            t.east_asian_for("minorEastAsia").as_deref(),
            Some("MS Mincho")
        );

        t.lang_ea = Some("ko-KR".to_string());
        assert_eq!(
            t.east_asian_for("minorEastAsia").as_deref(),
            Some("Malgun Gothic")
        );

        t.lang_ea = Some("zh-TW".to_string());
        assert_eq!(
            t.east_asian_for("minorEastAsia").as_deref(),
            Some("PMingLiU")
        );

        t.lang_ea = Some("zh-CN".to_string());
        assert_eq!(
            t.east_asian_for("minorEastAsia").as_deref(),
            Some("DengXian")
        );

        t.lang_ea = Some("ja-JP".to_string());
        assert_eq!(
            t.east_asian_for("majorEastAsia").as_deref(),
            Some("MajorEa")
        );
    }

    #[test]
    fn non_script_language_keeps_existing_fallback() {
        let mut t = parse_theme(THEME_XML);
        t.hans = false;
        t.lang_ea = Some("en-US".to_string());
        assert_eq!(t.east_asian_for("minorEastAsia"), None);

        t.hans = true;
        assert_eq!(
            t.east_asian_for("minorEastAsia").as_deref(),
            Some("DengXian")
        );
    }

    #[test]
    fn parses_color_scheme_and_scheme_aliases() {
        let xml = r#"<a:theme xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main">
            <a:themeElements><a:clrScheme name="Office">
                <a:dk1><a:sysClr val="windowText" lastClr="102030"/></a:dk1>
                <a:lt1><a:sysClr val="window" lastClr="FAFBFD"/></a:lt1>
                <a:accent1><a:srgbClr val="4472C4"/></a:accent1>
                <a:accent2><a:sysClr val="window"/></a:accent2>
            </a:clrScheme></a:themeElements></a:theme>"#;
        let t = parse_theme(xml);
        assert_eq!(t.scheme_color("dk1"), Some(0x102030));
        assert_eq!(t.scheme_color("tx1"), Some(0x102030));
        assert_eq!(t.scheme_color("bg1"), Some(0xFAFBFD));
        assert_eq!(t.scheme_color("accent1"), Some(0x4472C4));
        assert_eq!(t.scheme_color("accent2"), Some(0xFFFFFF));
        assert_eq!(t.scheme_color("accent6"), None);

        // A theme without a colour scheme resolves through the Office default palette.
        let fallback = Theme::default();
        assert_eq!(fallback.scheme_color("accent1"), Some(0x4472C4));
    }
}
