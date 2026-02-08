//! Audio module for WASAPI audio playback
//!
//! This module handles receiving audio from Android and playing it on Windows.

mod player;

pub use player::AudioPlayer;
