use anyhow::{anyhow, Result};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::Stream;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use tokio::sync::mpsc;

pub struct AudioCapture {
    stream: Option<Stream>,
    running: Arc<AtomicBool>,
}

pub type AudioFrame = Vec<f32>; // Mono f32 samples at target sample rate

impl AudioCapture {
    pub fn new() -> Self {
        Self {
            stream: None,
            running: Arc::new(AtomicBool::new(false)),
        }
    }

    /// Start capturing from the specified input device.
    /// Returns a tokio receiver that yields audio frames.
    /// Uses an unbounded channel because cpal's audio callback is real-time
    /// and must never block.
    pub fn start(
        &mut self,
        device_name: &str,
        sample_rate: u32,
    ) -> Result<mpsc::UnboundedReceiver<AudioFrame>> {
        let host = cpal::default_host();

        let device = if device_name == "default" {
            host.default_input_device()
                .ok_or_else(|| anyhow!("no default input device"))?
        } else {
            host.input_devices()?
                .find(|d| {
                    d.description()
                        .map(|desc| desc.name() == device_name)
                        .unwrap_or(false)
                })
                .ok_or_else(|| anyhow!("input device '{}' not found", device_name))?
        };

        let device_desc = device.description().map(|d| d.name().to_string()).unwrap_or_default();
        tracing::info!(device = %device_desc, "using input device");

        let config = cpal::StreamConfig {
            channels: 1,
            sample_rate,
            buffer_size: cpal::BufferSize::Default,
        };

        let (tx, rx) = mpsc::unbounded_channel::<AudioFrame>();
        self.running.store(true, Ordering::SeqCst);
        let running = self.running.clone();

        let stream = device.build_input_stream(
            &config,
            move |data: &[f32], _info| {
                if running.load(Ordering::SeqCst) {
                    // send() on UnboundedSender never blocks — safe in audio callback
                    let _ = tx.send(data.to_vec());
                }
            },
            |err| {
                tracing::error!(%err, "audio capture error");
            },
            None,
        )?;

        stream.play()?;
        self.stream = Some(stream);

        Ok(rx)
    }

    pub fn stop(&mut self) {
        self.running.store(false, Ordering::SeqCst);
        self.stream = None;
    }

    pub fn is_running(&self) -> bool {
        self.running.load(Ordering::SeqCst)
    }
}

/// List available input devices.
pub fn list_input_devices() -> Result<Vec<String>> {
    let host = cpal::default_host();
    let devices: Vec<String> = host
        .input_devices()?
        .filter_map(|d| d.description().ok().map(|desc| desc.name().to_string()))
        .collect();
    Ok(devices)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_capture_not_running() {
        let capture = AudioCapture::new();
        assert!(!capture.is_running());
    }

    #[test]
    fn stop_on_idle_is_noop() {
        let mut capture = AudioCapture::new();
        capture.stop(); // should not panic
        assert!(!capture.is_running());
    }

    #[test]
    fn start_with_nonexistent_device_returns_error() {
        let mut capture = AudioCapture::new();
        let result = capture.start("__nonexistent_device_12345__", 16000);
        assert!(result.is_err());
        assert!(!capture.is_running());
    }

    #[test]
    fn list_input_devices_returns_ok() {
        // Should not error even if no devices are available (returns empty vec)
        let result = list_input_devices();
        assert!(result.is_ok());
    }
}
