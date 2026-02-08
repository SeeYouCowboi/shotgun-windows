//! ADB Device representation

use serde::{Deserialize, Serialize};

/// State of an ADB device
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DeviceState {
    /// Device is online and ready
    Online,
    /// Device is offline
    Offline,
    /// Device requires USB debugging authorization
    Unauthorized,
    /// Unknown state
    Unknown,
}

impl std::fmt::Display for DeviceState {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            DeviceState::Online => write!(f, "Online"),
            DeviceState::Offline => write!(f, "Offline"),
            DeviceState::Unauthorized => write!(f, "Unauthorized"),
            DeviceState::Unknown => write!(f, "Unknown"),
        }
    }
}

/// Represents a connected Android device
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AdbDevice {
    /// Device serial number
    pub serial: String,
    /// Current device state
    pub state: DeviceState,
    /// Device model (if available)
    pub model: Option<String>,
    /// Device product name (if available)
    pub product: Option<String>,
}

impl AdbDevice {
    /// Check if the device is ready for communication
    pub fn is_ready(&self) -> bool {
        self.state == DeviceState::Online
    }

    /// Get a display name for the device
    pub fn display_name(&self) -> String {
        if let Some(model) = &self.model {
            format!("{} ({})", model.replace('_', " "), self.serial)
        } else {
            self.serial.clone()
        }
    }
}
