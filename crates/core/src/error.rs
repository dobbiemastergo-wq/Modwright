use reqwest::StatusCode;
use serde::{Serialize, Serializer};

pub type Result<T> = std::result::Result<T, Error>;

/// Messages are shown to players as they are, so they are written for them.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("{0}")]
    Message(String),
    #[error("This was cancelled")]
    Stopped,
    #[error("Couldn't read or write a file: {0}")]
    Io(#[from] std::io::Error),
    #[error("{} ({})", explain(.0), .0)]
    Network(#[from] reqwest::Error),
    #[error("The server sent something that couldn't be understood. Try again later. ({0})")]
    BadReply(serde_json::Error),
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
        matches!(self, Self::Network(e) if e.status() == Some(StatusCode::NOT_FOUND))
    }

    /// Whether the connection was lost after the server had begun to answer.
    pub(crate) fn is_cut_off(&self) -> bool {
        matches!(self, Self::Network(e) if cut_off(e))
    }
}

fn cut_off(error: &reqwest::Error) -> bool {
    error.is_body() || error.is_decode()
}

/// Only blames the internet connection when that can be the cause.
fn explain(error: &reqwest::Error) -> &'static str {
    match error.status() {
        Some(StatusCode::NOT_FOUND | StatusCode::GONE) => {
            "The server doesn't have this. It may have been removed."
        }
        Some(status) if status.is_server_error() => {
            "The server has a problem of its own. Try again later."
        }
        Some(_) => "The server refused the request.",
        None if cut_off(error) => {
            "The connection was lost halfway. Check your internet connection and try again."
        }
        None => "Couldn't reach the server. Check your internet connection.",
    }
}

impl Serialize for Error {
    fn serialize<S: Serializer>(&self, serializer: S) -> std::result::Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.to_string())
    }
}
