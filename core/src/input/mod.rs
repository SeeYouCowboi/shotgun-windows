//! Input module for keyboard and mouse event capture
//!
//! Uses the `rdev` crate to capture keyboard and mouse events
//! for sending to Android devices.

use crate::{Error, Result};
use rdev::{listen, Event, EventType, Key};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use tokio::sync::mpsc;
use tracing::{debug, error, info, warn};

/// Input event types for Shotgun
#[derive(Debug, Clone)]
pub enum ShotgunInputEvent {
    /// Key pressed
    KeyDown { key_code: u32, modifiers: u32 },
    /// Key released
    KeyUp { key_code: u32, modifiers: u32 },
    /// Mouse moved
    MouseMove { x: i32, y: i32 },
    /// Mouse button pressed
    MouseDown { x: i32, y: i32, button: u32 },
    /// Mouse button released
    MouseUp { x: i32, y: i32, button: u32 },
    /// Mouse wheel scrolled
    MouseScroll { x: i32, y: i32, delta: i32 },
}

/// Modifier key flags
pub mod modifiers {
    pub const SHIFT: u32 = 1 << 0;
    pub const CTRL: u32 = 1 << 1;
    pub const ALT: u32 = 1 << 2;
    pub const META: u32 = 1 << 3; // Windows key
}

/// Input capture manager
pub struct InputCapture {
    running: Arc<AtomicBool>,
    capture_enabled: Arc<AtomicBool>,
    current_modifiers: Arc<std::sync::Mutex<u32>>,
    last_mouse_pos: Arc<std::sync::Mutex<(i32, i32)>>,
}

impl InputCapture {
    /// Create a new input capture manager
    pub fn new() -> Self {
        Self {
            running: Arc::new(AtomicBool::new(false)),
            capture_enabled: Arc::new(AtomicBool::new(false)),
            current_modifiers: Arc::new(std::sync::Mutex::new(0)),
            last_mouse_pos: Arc::new(std::sync::Mutex::new((0, 0))),
        }
    }

    /// Start capturing input events
    /// Returns a receiver that will receive input events
    pub fn start(&self) -> Result<mpsc::Receiver<ShotgunInputEvent>> {
        if self.running.load(Ordering::SeqCst) {
            return Err(Error::input("Input capture already running"));
        }

        let (tx, rx) = mpsc::channel(256);
        let running = self.running.clone();
        let capture_enabled = self.capture_enabled.clone();
        let current_modifiers = self.current_modifiers.clone();
        let last_mouse_pos = self.last_mouse_pos.clone();

        running.store(true, Ordering::SeqCst);

        // Spawn listener thread
        std::thread::spawn(move || {
            info!("Input capture started");

            let callback = move |event: Event| {
                if !capture_enabled.load(Ordering::SeqCst) {
                    return;
                }

                let input_event = match event.event_type {
                    EventType::KeyPress(key) => {
                        let key_code = key_to_code(&key);
                        update_modifiers(&current_modifiers, &key, true);
                        let mods = *current_modifiers.lock().unwrap();
                        Some(ShotgunInputEvent::KeyDown {
                            key_code,
                            modifiers: mods,
                        })
                    }
                    EventType::KeyRelease(key) => {
                        let key_code = key_to_code(&key);
                        update_modifiers(&current_modifiers, &key, false);
                        let mods = *current_modifiers.lock().unwrap();
                        Some(ShotgunInputEvent::KeyUp {
                            key_code,
                            modifiers: mods,
                        })
                    }
                    EventType::MouseMove { x, y } => {
                        let (ix, iy) = (x as i32, y as i32);
                        *last_mouse_pos.lock().unwrap() = (ix, iy);
                        Some(ShotgunInputEvent::MouseMove { x: ix, y: iy })
                    }
                    EventType::ButtonPress(button) => {
                        let (x, y) = *last_mouse_pos.lock().unwrap();
                        let button_code = button_to_code(&button);
                        Some(ShotgunInputEvent::MouseDown {
                            x,
                            y,
                            button: button_code,
                        })
                    }
                    EventType::ButtonRelease(button) => {
                        let (x, y) = *last_mouse_pos.lock().unwrap();
                        let button_code = button_to_code(&button);
                        Some(ShotgunInputEvent::MouseUp {
                            x,
                            y,
                            button: button_code,
                        })
                    }
                    EventType::Wheel { delta_x: _, delta_y } => {
                        let (x, y) = *last_mouse_pos.lock().unwrap();
                        Some(ShotgunInputEvent::MouseScroll {
                            x,
                            y,
                            delta: delta_y as i32,
                        })
                    }
                };

                if let Some(evt) = input_event {
                    debug!("Input event: {:?}", evt);
                    if tx.blocking_send(evt).is_err() {
                        warn!("Failed to send input event");
                    }
                }
            };

            if let Err(e) = listen(callback) {
                error!("Input capture error: {:?}", e);
            }

            info!("Input capture stopped");
        });

        Ok(rx)
    }

    /// Stop capturing input
    pub fn stop(&self) {
        self.running.store(false, Ordering::SeqCst);
        self.capture_enabled.store(false, Ordering::SeqCst);
    }

    /// Enable or disable capture (without stopping the listener)
    pub fn set_capture_enabled(&self, enabled: bool) {
        self.capture_enabled.store(enabled, Ordering::SeqCst);
        info!("Input capture {}", if enabled { "enabled" } else { "disabled" });
    }

    /// Check if capture is enabled
    pub fn is_capture_enabled(&self) -> bool {
        self.capture_enabled.load(Ordering::SeqCst)
    }

    /// Check if the listener is running
    pub fn is_running(&self) -> bool {
        self.running.load(Ordering::SeqCst)
    }
}

impl Default for InputCapture {
    fn default() -> Self {
        Self::new()
    }
}

/// Convert rdev key to a platform-independent key code
fn key_to_code(key: &Key) -> u32 {
    // Using Windows virtual key codes as the standard
    match key {
        Key::KeyA => 0x41,
        Key::KeyB => 0x42,
        Key::KeyC => 0x43,
        Key::KeyD => 0x44,
        Key::KeyE => 0x45,
        Key::KeyF => 0x46,
        Key::KeyG => 0x47,
        Key::KeyH => 0x48,
        Key::KeyI => 0x49,
        Key::KeyJ => 0x4A,
        Key::KeyK => 0x4B,
        Key::KeyL => 0x4C,
        Key::KeyM => 0x4D,
        Key::KeyN => 0x4E,
        Key::KeyO => 0x4F,
        Key::KeyP => 0x50,
        Key::KeyQ => 0x51,
        Key::KeyR => 0x52,
        Key::KeyS => 0x53,
        Key::KeyT => 0x54,
        Key::KeyU => 0x55,
        Key::KeyV => 0x56,
        Key::KeyW => 0x57,
        Key::KeyX => 0x58,
        Key::KeyY => 0x59,
        Key::KeyZ => 0x5A,
        Key::Num0 => 0x30,
        Key::Num1 => 0x31,
        Key::Num2 => 0x32,
        Key::Num3 => 0x33,
        Key::Num4 => 0x34,
        Key::Num5 => 0x35,
        Key::Num6 => 0x36,
        Key::Num7 => 0x37,
        Key::Num8 => 0x38,
        Key::Num9 => 0x39,
        Key::Escape => 0x1B,
        Key::Backspace => 0x08,
        Key::Tab => 0x09,
        Key::Return => 0x0D,
        Key::Space => 0x20,
        Key::ShiftLeft | Key::ShiftRight => 0x10,
        Key::ControlLeft | Key::ControlRight => 0x11,
        Key::Alt | Key::AltGr => 0x12,
        Key::MetaLeft | Key::MetaRight => 0x5B,
        Key::UpArrow => 0x26,
        Key::DownArrow => 0x28,
        Key::LeftArrow => 0x25,
        Key::RightArrow => 0x27,
        Key::Delete => 0x2E,
        Key::Home => 0x24,
        Key::End => 0x23,
        Key::PageUp => 0x21,
        Key::PageDown => 0x22,
        Key::Insert => 0x2D,
        Key::F1 => 0x70,
        Key::F2 => 0x71,
        Key::F3 => 0x72,
        Key::F4 => 0x73,
        Key::F5 => 0x74,
        Key::F6 => 0x75,
        Key::F7 => 0x76,
        Key::F8 => 0x77,
        Key::F9 => 0x78,
        Key::F10 => 0x79,
        Key::F11 => 0x7A,
        Key::F12 => 0x7B,
        _ => 0, // Unknown key
    }
}

/// Convert rdev button to button code (0=left, 1=right, 2=middle)
fn button_to_code(button: &rdev::Button) -> u32 {
    match button {
        rdev::Button::Left => 0,
        rdev::Button::Right => 1,
        rdev::Button::Middle => 2,
        rdev::Button::Unknown(n) => *n as u32,
    }
}

/// Update modifier state based on key press/release
fn update_modifiers(modifiers: &std::sync::Mutex<u32>, key: &Key, pressed: bool) {
    let mut mods = modifiers.lock().unwrap();
    let flag = match key {
        Key::ShiftLeft | Key::ShiftRight => modifiers::SHIFT,
        Key::ControlLeft | Key::ControlRight => modifiers::CTRL,
        Key::Alt | Key::AltGr => modifiers::ALT,
        Key::MetaLeft | Key::MetaRight => modifiers::META,
        _ => return,
    };

    if pressed {
        *mods |= flag;
    } else {
        *mods &= !flag;
    }
}

/// Convert key code to ADB input command arguments
pub fn key_code_to_adb_args(key_code: u32, is_down: bool) -> Vec<String> {
    // ADB uses Android KeyEvent codes
    let android_code = windows_vk_to_android(key_code);
    if is_down {
        vec!["keyevent".to_string(), android_code.to_string()]
    } else {
        // ADB keyevent doesn't distinguish down/up, it's a full press
        // We'll only send on key down
        vec![]
    }
}

/// Convert Windows virtual key code to Android KeyEvent code
fn windows_vk_to_android(vk: u32) -> u32 {
    match vk {
        0x08 => 67,  // KEYCODE_DEL (backspace)
        0x09 => 61,  // KEYCODE_TAB
        0x0D => 66,  // KEYCODE_ENTER
        0x1B => 111, // KEYCODE_ESCAPE
        0x20 => 62,  // KEYCODE_SPACE
        0x21 => 92,  // KEYCODE_PAGE_UP
        0x22 => 93,  // KEYCODE_PAGE_DOWN
        0x23 => 123, // KEYCODE_MOVE_END
        0x24 => 122, // KEYCODE_MOVE_HOME
        0x25 => 21,  // KEYCODE_DPAD_LEFT
        0x26 => 19,  // KEYCODE_DPAD_UP
        0x27 => 22,  // KEYCODE_DPAD_RIGHT
        0x28 => 20,  // KEYCODE_DPAD_DOWN
        0x2D => 124, // KEYCODE_INSERT
        0x2E => 112, // KEYCODE_FORWARD_DEL
        0x30..=0x39 => vk - 0x30 + 7,   // 0-9 -> KEYCODE_0 - KEYCODE_9
        0x41..=0x5A => vk - 0x41 + 29,  // A-Z -> KEYCODE_A - KEYCODE_Z
        0x70..=0x7B => vk - 0x70 + 131, // F1-F12 -> KEYCODE_F1 - KEYCODE_F12
        _ => 0,
    }
}
