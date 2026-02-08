//! WASAPI Audio Player
//!
//! Uses the `cpal` crate to play audio received from Android devices.

use crate::{Error, Result};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{Device, SampleFormat, Stream, StreamConfig};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use tokio::sync::mpsc;
use tracing::{debug, error, info, warn};

/// Audio sample format (16-bit PCM)
pub type AudioSample = i16;

/// Audio player configuration
#[derive(Debug, Clone)]
pub struct AudioConfig {
    /// Sample rate in Hz
    pub sample_rate: u32,
    /// Number of channels (1 = mono, 2 = stereo)
    pub channels: u16,
    /// Buffer size in frames
    pub buffer_size: u32,
}

impl Default for AudioConfig {
    fn default() -> Self {
        Self {
            sample_rate: 48000,
            channels: 2,
            buffer_size: 960, // 20ms at 48kHz
        }
    }
}

/// Audio player for Windows WASAPI
pub struct AudioPlayer {
    device: Device,
    config: AudioConfig,
    stream: Option<Stream>,
    running: Arc<AtomicBool>,
    sample_tx: Option<mpsc::Sender<Vec<AudioSample>>>,
}

impl AudioPlayer {
    /// Create a new audio player with default output device
    pub fn new(config: AudioConfig) -> Result<Self> {
        let host = cpal::default_host();
        let device = host
            .default_output_device()
            .ok_or_else(|| Error::audio("No output device found"))?;

        let device_name = device.name().unwrap_or_else(|_| "Unknown".to_string());
        info!("Using audio output device: {}", device_name);

        Ok(Self {
            device,
            config,
            stream: None,
            running: Arc::new(AtomicBool::new(false)),
            sample_tx: None,
        })
    }

    /// List available output devices
    pub fn list_devices() -> Result<Vec<String>> {
        let host = cpal::default_host();
        let devices: Vec<String> = host
            .output_devices()
            .map_err(|e| Error::audio(format!("Failed to enumerate devices: {}", e)))?
            .filter_map(|d| d.name().ok())
            .collect();
        Ok(devices)
    }

    /// Start the audio player
    pub fn start(&mut self) -> Result<mpsc::Sender<Vec<AudioSample>>> {
        if self.running.load(Ordering::SeqCst) {
            return Err(Error::audio("Player already running"));
        }

        let stream_config = StreamConfig {
            channels: self.config.channels,
            sample_rate: cpal::SampleRate(self.config.sample_rate),
            buffer_size: cpal::BufferSize::Fixed(self.config.buffer_size),
        };

        // Create channel for receiving samples
        let (tx, mut rx) = mpsc::channel::<Vec<AudioSample>>(64);
        self.sample_tx = Some(tx.clone());

        // Buffer for samples
        let sample_buffer = Arc::new(std::sync::Mutex::new(Vec::with_capacity(4096)));
        let buffer_clone = sample_buffer.clone();
        let running = self.running.clone();

        // Spawn a task to receive samples into buffer
        let running_clone = running.clone();
        std::thread::spawn(move || {
            while running_clone.load(Ordering::SeqCst) {
                match rx.blocking_recv() {
                    Some(samples) => {
                        let mut buffer = buffer_clone.lock().unwrap();
                        buffer.extend(samples);
                        // Limit buffer size to prevent memory issues
                        if buffer.len() > 96000 {
                            // ~1 second at 48kHz stereo
                            let drain_count = buffer.len() - 48000;
                            buffer.drain(0..drain_count);
                            warn!("Audio buffer overflow, dropped {} samples", drain_count);
                        }
                    }
                    None => break,
                }
            }
        });

        // Create the audio stream
        let sample_buffer_stream = sample_buffer.clone();
        let stream = self
            .device
            .build_output_stream(
                &stream_config,
                move |data: &mut [AudioSample], _: &cpal::OutputCallbackInfo| {
                    let mut buffer = sample_buffer_stream.lock().unwrap();
                    let samples_needed = data.len();

                    if buffer.len() >= samples_needed {
                        // Copy samples from buffer
                        data.copy_from_slice(&buffer[..samples_needed]);
                        buffer.drain(0..samples_needed);
                    } else {
                        // Not enough samples, output silence and what we have
                        let available = buffer.len();
                        if available > 0 {
                            data[..available].copy_from_slice(&buffer[..]);
                            buffer.clear();
                        }
                        // Fill rest with silence
                        for sample in &mut data[available..] {
                            *sample = 0;
                        }
                    }
                },
                move |err| {
                    error!("Audio stream error: {}", err);
                },
                None,
            )
            .map_err(|e| Error::audio(format!("Failed to create stream: {}", e)))?;

        stream
            .play()
            .map_err(|e| Error::audio(format!("Failed to start stream: {}", e)))?;

        self.stream = Some(stream);
        self.running.store(true, Ordering::SeqCst);
        info!(
            "Audio player started: {}Hz, {} channels",
            self.config.sample_rate, self.config.channels
        );

        Ok(tx)
    }

    /// Stop the audio player
    pub fn stop(&mut self) {
        self.running.store(false, Ordering::SeqCst);
        if let Some(stream) = self.stream.take() {
            let _ = stream.pause();
        }
        self.sample_tx = None;
        info!("Audio player stopped");
    }

    /// Check if the player is running
    pub fn is_running(&self) -> bool {
        self.running.load(Ordering::SeqCst)
    }

    /// Get the current configuration
    pub fn config(&self) -> &AudioConfig {
        &self.config
    }
}

impl Drop for AudioPlayer {
    fn drop(&mut self) {
        self.stop();
    }
}

/// Decode PCM audio data to samples
pub fn decode_pcm_i16(data: &[u8]) -> Vec<AudioSample> {
    data.chunks_exact(2)
        .map(|chunk| i16::from_le_bytes([chunk[0], chunk[1]]))
        .collect()
}

/// Encode samples to PCM audio data
pub fn encode_pcm_i16(samples: &[AudioSample]) -> Vec<u8> {
    samples
        .iter()
        .flat_map(|&s| s.to_le_bytes())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_pcm_roundtrip() {
        let samples: Vec<AudioSample> = vec![0, 100, -100, i16::MAX, i16::MIN];
        let encoded = encode_pcm_i16(&samples);
        let decoded = decode_pcm_i16(&encoded);
        assert_eq!(samples, decoded);
    }

    #[test]
    fn test_list_devices() {
        let devices = AudioPlayer::list_devices();
        // This might fail in CI environments without audio hardware
        if let Ok(devices) = devices {
            println!("Found {} audio devices", devices.len());
        }
    }
}
