//! ADB (Android Debug Bridge) communication module
//!
//! This module handles communication with Android devices via ADB.
//! It supports device discovery, connection management, and data transfer
//! through ADB reverse port forwarding.

mod device;
mod transport;

pub use device::{AdbDevice, DeviceState};
pub use transport::AdbTransport;

use crate::{Error, Result};
use std::process::Command;
use std::sync::Arc;
use tokio::sync::RwLock;
use tracing::{debug, error, info, warn};

/// Default port for Shotgun communication
pub const DEFAULT_PORT: u16 = 27183;

/// ADB Manager handles ADB operations and device management
pub struct AdbManager {
    adb_path: String,
    devices: Arc<RwLock<Vec<AdbDevice>>>,
    transport: Option<Arc<AdbTransport>>,
}

impl AdbManager {
    /// Create a new ADB manager with default adb path
    pub fn new() -> Self {
        Self::with_adb_path("adb".to_string())
    }

    /// Create a new ADB manager with a custom adb path
    pub fn with_adb_path(adb_path: String) -> Self {
        Self {
            adb_path,
            devices: Arc::new(RwLock::new(Vec::new())),
            transport: None,
        }
    }

    /// Check if ADB is available
    pub fn is_available(&self) -> bool {
        Command::new(&self.adb_path)
            .arg("version")
            .output()
            .map(|output| output.status.success())
            .unwrap_or(false)
    }

    /// Get ADB version string
    pub fn version(&self) -> Result<String> {
        let output = Command::new(&self.adb_path)
            .arg("version")
            .output()
            .map_err(|e| Error::adb(format!("Failed to run adb: {}", e)))?;

        if output.status.success() {
            String::from_utf8(output.stdout)
                .map(|s| s.lines().next().unwrap_or("").to_string())
                .map_err(|e| Error::adb(format!("Invalid UTF-8: {}", e)))
        } else {
            Err(Error::adb("ADB command failed"))
        }
    }

    /// Refresh the list of connected devices
    pub async fn refresh_devices(&self) -> Result<Vec<AdbDevice>> {
        let output = Command::new(&self.adb_path)
            .arg("devices")
            .arg("-l")
            .output()
            .map_err(|e| Error::adb(format!("Failed to run adb devices: {}", e)))?;

        if !output.status.success() {
            return Err(Error::adb("ADB devices command failed"));
        }

        let stdout = String::from_utf8(output.stdout)?;
        let devices = Self::parse_devices_output(&stdout);

        let mut device_lock = self.devices.write().await;
        *device_lock = devices.clone();

        info!("Found {} device(s)", devices.len());
        for device in &devices {
            debug!("  {} - {:?}", device.serial, device.state);
        }

        Ok(devices)
    }

    /// Parse the output of `adb devices -l`
    fn parse_devices_output(output: &str) -> Vec<AdbDevice> {
        output
            .lines()
            .skip(1) // Skip "List of devices attached" header
            .filter_map(|line| {
                let line = line.trim();
                if line.is_empty() {
                    return None;
                }

                let parts: Vec<&str> = line.split_whitespace().collect();
                if parts.len() < 2 {
                    return None;
                }

                let serial = parts[0].to_string();
                let state = match parts[1] {
                    "device" => DeviceState::Online,
                    "offline" => DeviceState::Offline,
                    "unauthorized" => DeviceState::Unauthorized,
                    _ => DeviceState::Unknown,
                };

                // Parse additional properties
                let mut model = None;
                let mut product = None;
                for part in &parts[2..] {
                    if let Some((key, value)) = part.split_once(':') {
                        match key {
                            "model" => model = Some(value.to_string()),
                            "product" => product = Some(value.to_string()),
                            _ => {}
                        }
                    }
                }

                Some(AdbDevice {
                    serial,
                    state,
                    model,
                    product,
                })
            })
            .collect()
    }

    /// Get currently known devices
    pub async fn devices(&self) -> Vec<AdbDevice> {
        self.devices.read().await.clone()
    }

    /// Set up reverse port forwarding for a device
    pub fn setup_reverse(&self, serial: &str, remote_port: u16, local_port: u16) -> Result<()> {
        let output = Command::new(&self.adb_path)
            .args([
                "-s",
                serial,
                "reverse",
                &format!("tcp:{}", remote_port),
                &format!("tcp:{}", local_port),
            ])
            .output()
            .map_err(|e| Error::adb(format!("Failed to setup reverse: {}", e)))?;

        if output.status.success() {
            info!(
                "Set up reverse port forwarding: remote {} -> local {}",
                remote_port, local_port
            );
            Ok(())
        } else {
            let stderr = String::from_utf8_lossy(&output.stderr);
            Err(Error::adb(format!("Reverse setup failed: {}", stderr)))
        }
    }

    /// Remove reverse port forwarding
    pub fn remove_reverse(&self, serial: &str, remote_port: u16) -> Result<()> {
        let output = Command::new(&self.adb_path)
            .args([
                "-s",
                serial,
                "reverse",
                "--remove",
                &format!("tcp:{}", remote_port),
            ])
            .output()
            .map_err(|e| Error::adb(format!("Failed to remove reverse: {}", e)))?;

        if output.status.success() {
            info!("Removed reverse port forwarding for port {}", remote_port);
            Ok(())
        } else {
            warn!("Failed to remove reverse (may not exist)");
            Ok(()) // Not a fatal error
        }
    }

    /// Start the Shotgun app on the Android device
    pub fn start_app(&self, serial: &str, package: &str, activity: &str) -> Result<()> {
        let component = format!("{}/{}", package, activity);
        let output = Command::new(&self.adb_path)
            .args(["-s", serial, "shell", "am", "start", "-n", &component])
            .output()
            .map_err(|e| Error::adb(format!("Failed to start app: {}", e)))?;

        if output.status.success() {
            info!("Started app: {}", component);
            Ok(())
        } else {
            let stderr = String::from_utf8_lossy(&output.stderr);
            Err(Error::adb(format!("Failed to start app: {}", stderr)))
        }
    }

    /// Execute a shell command on the device
    pub fn shell_command(&self, serial: &str, command: &[&str]) -> Result<String> {
        let mut args = vec!["-s", serial, "shell"];
        args.extend(command);

        let output = Command::new(&self.adb_path)
            .args(&args)
            .output()
            .map_err(|e| Error::adb(format!("Shell command failed: {}", e)))?;

        if output.status.success() {
            String::from_utf8(output.stdout).map_err(Error::from)
        } else {
            let stderr = String::from_utf8_lossy(&output.stderr);
            Err(Error::adb(format!("Shell command failed: {}", stderr)))
        }
    }

    /// Inject an input event via ADB
    pub fn inject_input(&self, serial: &str, event_type: &str, args: &[&str]) -> Result<()> {
        let mut cmd_args = vec!["-s", serial, "shell", "input", event_type];
        cmd_args.extend(args);

        let output = Command::new(&self.adb_path)
            .args(&cmd_args)
            .output()
            .map_err(|e| Error::adb(format!("Input injection failed: {}", e)))?;

        if output.status.success() {
            Ok(())
        } else {
            let stderr = String::from_utf8_lossy(&output.stderr);
            Err(Error::adb(format!("Input injection failed: {}", stderr)))
        }
    }

    /// Connect to a device and set up transport
    pub async fn connect(&mut self, serial: &str, port: u16) -> Result<Arc<AdbTransport>> {
        // First, set up reverse port forwarding
        self.setup_reverse(serial, port, port)?;

        // Create the transport
        let transport = AdbTransport::new(port).await?;
        let transport = Arc::new(transport);
        self.transport = Some(transport.clone());

        Ok(transport)
    }

    /// Get the current transport
    pub fn transport(&self) -> Option<Arc<AdbTransport>> {
        self.transport.clone()
    }
}

impl Default for AdbManager {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_devices_output() {
        let output = r#"List of devices attached
ABC123	device usb:1-2 product:blueline model:Pixel_3 device:blueline transport_id:1
XYZ789	unauthorized usb:1-3 transport_id:2
"#;

        let devices = AdbManager::parse_devices_output(output);
        assert_eq!(devices.len(), 2);

        assert_eq!(devices[0].serial, "ABC123");
        assert_eq!(devices[0].state, DeviceState::Online);
        assert_eq!(devices[0].model, Some("Pixel_3".to_string()));

        assert_eq!(devices[1].serial, "XYZ789");
        assert_eq!(devices[1].state, DeviceState::Unauthorized);
    }
}
