use std::fmt;

#[derive(Debug)]
pub enum Error {
    Prefs(&'static str),
    Io(std::io::Error),
    Plist(String),
    Database(String),
    Wallpaper(String),
    Inject(String),
    Unsupported(&'static str),
}

pub type Result<T> = std::result::Result<T, Error>;

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Prefs(s) => write!(f, "preferences: {s}"),
            Self::Io(e) => write!(f, "{e}"),
            Self::Plist(s) | Self::Database(s) | Self::Wallpaper(s) | Self::Inject(s) => {
                write!(f, "{s}")
            }
            Self::Unsupported(s) => write!(f, "unsupported: {s}"),
        }
    }
}

impl std::error::Error for Error {}

impl From<std::io::Error> for Error {
    fn from(e: std::io::Error) -> Self {
        Self::Io(e)
    }
}
