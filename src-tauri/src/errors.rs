use serde::Serialize;
use thiserror::Error;

#[derive(Debug, Error, Serialize)]
#[serde(tag = "code", content = "details")]
pub enum TagDeckError {
    #[error("Access denied: path '{0}' is not in the active session allowlist")]
    PathNotAllowed(String),

    #[error("File not found: {0}")]
    FileNotFound(String),

    #[error("File is read-only: {0}")]
    FileReadOnly(String),

    #[error("File is locked or in use by another process: {0}")]
    FileLocked(String),

    #[error("File was modified externally on disk since it was loaded: {0}")]
    ExternalModification(String),

    #[error("Unsupported audio format: {0}")]
    UnsupportedFormat(String),

    #[error("Corrupted or unreadable audio file '{path}': {message}")]
    CorruptedFile { path: String, message: String },

    #[error("Validation error: {0}")]
    Validation(String),

    #[error("Protected DJ or binary frame cannot be modified without explicit confirmation: {0}")]
    ProtectedFrame(String),

    #[error("Post-write verification failed for '{path}': {message}")]
    VerificationFailed { path: String, message: String },

    #[error("Image processing error: {0}")]
    ImageError(String),

    #[error("Audio playback error: {0}")]
    PlaybackError(String),

    #[error("Backup error: {0}")]
    BackupError(String),

    #[error("I/O error: {0}")]
    Io(String),
}

impl From<std::io::Error> for TagDeckError {
    fn from(err: std::io::Error) -> Self {
        match err.kind() {
            std::io::ErrorKind::NotFound => TagDeckError::FileNotFound(err.to_string()),
            std::io::ErrorKind::PermissionDenied => TagDeckError::FileReadOnly(err.to_string()),
            _ => TagDeckError::Io(err.to_string()),
        }
    }
}

pub type AppResult<T> = Result<T, TagDeckError>;
