//! Error types for Shotgun

use thiserror::Error;

/// Result type alias for Shotgun operations
pub type Result<T> = std::result::Result<T, Error>;

/// Main error type for Shotgun
#[derive(Error, Debug)]
pub enum Error {
    /// ADB-related errors
    #[error("ADB error: {0}")]
    Adb(String),

    /// Protocol errors
    #[error("Protocol error: {0}")]
    Protocol(String),

    /// Audio errors
    #[error("Audio error: {0}")]
    Audio(String),

    /// Clipboard errors
    #[error("Clipboard error: {0}")]
    Clipboard(String),

    /// Input handling errors
    #[error("Input error: {0}")]
    Input(String),

    /// Runtime errors
    #[error("Runtime error: {0}")]
    Runtime(String),

    /// I/O errors
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),

    /// UTF-8 encoding errors
    #[error("UTF-8 error: {0}")]
    Utf8(#[from] std::string::FromUtf8Error),

    /// Device not found
    #[error("Device not found: {0}")]
    DeviceNotFound(String),

    /// Connection failed
    #[error("Connection failed: {0}")]
    ConnectionFailed(String),

    /// Encoding/Decoding errors
    #[error("Encoding error: {0}")]
    Encoding(String),
}

impl Error {
    /// Create an ADB error
    pub fn adb<S: Into<String>>(msg: S) -> Self {
        Error::Adb(msg.into())
    }

    /// Create a protocol error
    pub fn protocol<S: Into<String>>(msg: S) -> Self {
        Error::Protocol(msg.into())
    }

    /// Create an audio error
    pub fn audio<S: Into<String>>(msg: S) -> Self {
        Error::Audio(msg.into())
    }

    /// Create a clipboard error
    pub fn clipboard<S: Into<String>>(msg: S) -> Self {
        Error::Clipboard(msg.into())
    }

    /// Create an input error
    pub fn input<S: Into<String>>(msg: S) -> Self {
        Error::Input(msg.into())
    }
}
