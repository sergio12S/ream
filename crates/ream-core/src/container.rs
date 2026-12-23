use std::fmt;
use std::path::Path;

pub enum Error {
    Io(std::io::Error),
    Zip(zip::result::ZipError),
    Missing(String),
    Xml(String),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Io(e) => write!(f, "io: {}", e),
            Error::Zip(e) => write!(f, "zip: {}", e),
            Error::Missing(n) => write!(f, "missing part: {}", n),
            Error::Xml(e) => write!(f, "xml: {}", e),
        }
    }
}

impl From<std::io::Error> for Error {
    fn from(e: std::io::Error) -> Self {
        Error::Io(e)
    }
}

impl From<zip::result::ZipError> for Error {
    fn from(e: zip::result::ZipError) -> Self {
        Error::Zip(e)
    }
}

pub struct Container {
    archive: zip::ZipArchive<std::fs::File>,
}

impl Container {
    pub fn open(path: &Path) -> Result<Self, Error> {
        let f = std::fs::File::open(path)?;
        let archive = zip::ZipArchive::new(f)?;
        Ok(Container { archive })
    }

    pub fn names(&mut self) -> Result<Vec<String>, Error> {
        let mut out = Vec::new();
        for i in 0..self.archive.len() {
            let name = self.archive.by_index(i)?.name().to_string();
            out.push(name);
        }
        Ok(out)
    }

    pub fn read(&mut self, name: &str) -> Option<Result<String, Error>> {
        let mut entry = self.archive.by_name(name).ok()?;
        let mut buf = String::new();
        match std::io::Read::read_to_string(&mut entry, &mut buf) {
            Ok(_) => Some(Ok(buf)),
            Err(e) => Some(Err(Error::Io(e))),
        }
    }

    pub fn read_bytes(&mut self, name: &str) -> Option<Vec<u8>> {
        let mut entry = self.archive.by_name(name).ok()?;
        let mut buf = Vec::new();
        match std::io::Read::read_to_end(&mut entry, &mut buf) {
            Ok(_) => Some(buf),
            Err(_) => None,
        }
    }
}
