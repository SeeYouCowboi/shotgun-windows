//! Shotgun Core Library
//!
//! This library provides the core functionality for the Shotgun USB display/collaboration system.
//! It handles ADB communication, protocol processing, audio playback, clipboard sharing,
//! and input event handling.

pub mod adb;
pub mod audio;
pub mod clipboard;
pub mod error;
pub mod ffi;
pub mod input;
pub mod protocol;

// Re-export commonly used types
pub use error::{Error, Result};
pub use protocol::proto;

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

/// Global runtime state
pub struct ShotgunRuntime {
    running: Arc<AtomicBool>,
    tokio_runtime: tokio::runtime::Runtime,
}

impl ShotgunRuntime {
    /// Create a new Shotgun runtime
    pub fn new() -> Result<Self> {
        let tokio_runtime = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(4)
            .enable_all()
            .build()
            .map_err(|e| Error::Runtime(format!("Failed to create tokio runtime: {}", e)))?;

        Ok(Self {
            running: Arc::new(AtomicBool::new(true)),
            tokio_runtime,
        })
    }

    /// Check if the runtime is running
    pub fn is_running(&self) -> bool {
        self.running.load(Ordering::SeqCst)
    }

    /// Stop the runtime
    pub fn stop(&self) {
        self.running.store(false, Ordering::SeqCst);
    }

    /// Get a reference to the tokio runtime
    pub fn tokio(&self) -> &tokio::runtime::Runtime {
        &self.tokio_runtime
    }

    /// Get the running flag
    pub fn running_flag(&self) -> Arc<AtomicBool> {
        self.running.clone()
    }
}

impl Default for ShotgunRuntime {
    fn default() -> Self {
        Self::new().expect("Failed to create default runtime")
    }
}

/// Initialize logging with tracing
pub fn init_logging() {
    use tracing_subscriber::{fmt, prelude::*, EnvFilter};

    let filter = EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| EnvFilter::new("info"));

    tracing_subscriber::registry()
        .with(fmt::layer())
        .with(filter)
        .init();
}