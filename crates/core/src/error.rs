use serde::{Serialize, Serializer};

pub type Result<T> = std::result::Result<T, Error>;

/// Messages are shown to players as they are, so they are written for them.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("{0}")]
    Message(String),
    #[error("Couldn't read or write a file: {0}")]
    Io(#[from] std::io::Error),
    #[error("Couldn't reach the server. Check your internet connection. ({0})")]
    Network(#[from] reqwest::Error),
    #[error("The server is busy. Wait a minute and try again.")]
    RateLimited,
    #[error("A data file couldn't be understood: {0}")]
    Json(#[from] serde_json::Error),
    #[error("This pack file is damaged or isn't a zip file: {0}")]
    Zip(#[from] zip::result::ZipError),
}

impl Error {
    pub fn msg(text: impl Into<String>) -> Self {
        Self::Message(text.into())
    }

    /// Whether the server answered that what was asked for doesn't exist.
    pub(crate) fn is_not_found(&self) -> bool {
        matches!(self, Self::Network(e) if e.status() == Some(reqwest::StatusCode::NOT_FOUND))
    }
}

impl Serialize for Error {
    fn serialize<S: Serializer>(&self, serializer: S) -> std::result::Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.to_string())
    }
}
