use quick_xml::events::Event;

use crate::xml::{attr, reader};

/// Theme font group. `ea` is usually empty; Chinese comes from `script="Hans"`.
#[derive(Debug, Clone, Default)]
pub struct FontGroup {
    pub latin: String,
    pub ea: String,
    pub hans: String,
}

#[derive(Debug, Clone, Default)]
pub struct Theme {
    pub major: FontGroup,
    pub minor: FontGroup,
    /// Whether the `script="Hans"` mapping applies. Word keys it to the run language, so a
    /// document whose East Asian language is not Chinese takes its default face instead.
    pub hans: bool,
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
        let pick = if g.ea.is_empty() && self.hans {
            &g.hans
        } else {
            &g.ea
        };
        (!pick.is_empty()).then(|| pick.clone())
    }
}

pub fn parse_theme(xml: &str) -> Theme {
    let mut t = Theme::default();
    let mut major = false;
    let mut minor = false;

    let mut r = reader(xml);
    while let Ok(ev) = r.read_event() {
        match ev {
            Event::Start(e) | Event::Empty(e) => {
                let name = e.local_name().as_ref().to_vec();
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
                    b"font"
                        if (major || minor) && attr(&e, b"script").as_deref() == Some("Hans") =>
                    {
                        let face = attr(&e, b"typeface").unwrap_or_default();
                        if major {
                            t.major.hans = face;
                        } else {
                            t.minor.hans = face;
                        }
                    }
                    _ => {}
                }
            }
            Event::End(e) => {
                let name = e.local_name().as_ref().to_vec();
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
