//! Clipboard module for Windows clipboard operations
//!
//! Handles bidirectional clipboard synchronization with Android devices.

use crate::{Error, Result};
use clipboard_win::{formats, get_clipboard, set_clipboard, Clipboard, Getter, Setter};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::mpsc;
use tracing::{debug, error, info, warn};

/// Clipboard manager for Windows
pub struct ClipboardManager {
    running: Arc<AtomicBool>,
    last_content: Arc<std::sync::Mutex<String>>,
}

impl ClipboardManager {
    /// Create a new clipboard manager
    pub fn new() -> Self {
        Self {
            running: Arc::new(AtomicBool::new(false)),
            last_content: Arc::new(std::sync::Mutex::new(String::new())),
        }
    }

    /// Get text from the clipboard
    pub fn get_text() -> Result<String> {
        get_clipboard(formats::Unicode)
            .map_err(|e| Error::clipboard(format!("Failed to get clipboard: {}", e)))
    }

    /// Set text to the clipboard
    pub fn set_text(text: &str) -> Result<()> {
        set_clipboard(formats::Unicode, text)
            .map_err(|e| Error::clipboard(format!("Failed to set clipboard: {}", e)))
    }

    /// Start monitoring the clipboard for changes
    /// Returns a receiver that will receive clipboard content when it changes
    pub fn start_monitoring(&self) -> Result<mpsc::Receiver<String>> {
        if self.running.load(Ordering::SeqCst) {
            return Err(Error::clipboard("Monitoring already started"));
        }

        let (tx, rx) = mpsc::channel(32);
        let running = self.running.clone();
        let last_content = self.last_content.clone();

        running.store(true, Ordering::SeqCst);

        // Spawn monitoring thread
        std::thread::spawn(move || {
            info!("Clipboard monitoring started");

            while running.load(Ordering::SeqCst) {
                std::thread::sleep(Duration::from_millis(500));

                match Self::get_text() {
                    Ok(current) => {
                        let mut last = last_content.lock().unwrap();
                        if *last != current && !current.is_empty() {
                            debug!("Clipboard changed: {} chars", current.len());
                            *last = current.clone();
                            if tx.blocking_send(current).is_err() {
                                warn!("Failed to send clipboard content");
                                break;
                            }
                        }
                    }
                    Err(e) => {
                        // Clipboard might be empty or locked, ignore
                        debug!("Clipboard read failed: {}", e);
                    }
                }
            }

            info!("Clipboard monitoring stopped");
        });

        Ok(rx)
    }

    /// Stop monitoring the clipboard
    pub fn stop_monitoring(&self) {
        self.running.store(false, Ordering::SeqCst);
    }

    /// Update clipboard from remote (without triggering change notification)
    pub fn set_from_remote(&self, text: &str) -> Result<()> {
        // Update last_content first to prevent echo
        {
            let mut last = self.last_content.lock().unwrap();
            *last = text.to_string();
        }

        Self::set_text(text)
    }

    /// Check if monitoring is active
    pub fn is_monitoring(&self) -> bool {
        self.running.load(Ordering::SeqCst)
    }
}

impl Default for ClipboardManager {
    fn default() -> Self {
        Self::new()
    }
}

impl Drop for ClipboardManager {
    fn drop(&mut self) {
        self.stop_monitoring();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_clipboard_roundtrip() {
        let test_text = "Shotgun clipboard test";

        // This might fail in CI without a display
        if ClipboardManager::set_text(test_text).is_ok() {
            let result = ClipboardManager::get_text();
            assert!(result.is_ok());
            assert_eq!(result.unwrap(), test_text);
        }
    }
}
