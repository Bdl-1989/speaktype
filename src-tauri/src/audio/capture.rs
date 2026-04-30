use anyhow::Result;
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use std::collections::VecDeque;
use std::sync::{Arc, Mutex};
use tokio::sync::mpsc;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum CaptureState {
    Idle,
    Recording,
}

#[derive(Debug, Clone)]
pub struct AudioConfig {
    pub sample_rate: u32,
    pub channels: u16,
    pub chunk_duration_ms: u32,
}

impl Default for AudioConfig {
    fn default() -> Self {
        Self {
            sample_rate: 16000,
            channels: 1,
            chunk_duration_ms: 20,
        }
    }
}

/// Maximum audio buffer size in samples before we stop accumulating.
/// ~24 MB of i16 samples ≈ 12.5 min at 16kHz mono, matching the STT provider limits.
const MAX_BUFFER_SAMPLES: usize = 12 * 1024 * 1024;
const VAD_RMS_THRESHOLD: f32 = 0.006;
const VAD_END_SILENCE_MS: u32 = 600;
const VAD_PREFIX_BUFFER_MS: u32 = 200;
pub const MIN_EFFECTIVE_SPEECH_MS: u64 = 250;

#[derive(Debug, Clone, Copy, Default)]
pub struct VadStats {
    pub effective_speech_ms: u64,
    pub dropped_silence_ms: u64,
    pub sent_audio_ms: u64,
}

#[derive(Debug)]
struct VadGate {
    chunk_duration_ms: u32,
    prefix_chunk_count: usize,
    trailing_silence_chunk_limit: usize,
    prefix_buffer: VecDeque<Vec<u8>>,
    pending_speech: Vec<Vec<u8>>,
    pending_silence: Vec<Vec<u8>>,
    speech_started: bool,
    pending_speech_ms: u64,
    effective_speech_ms: u64,
    dropped_silence_ms: u64,
    sent_audio_ms: u64,
}

impl VadGate {
    fn new(chunk_duration_ms: u32) -> Self {
        let prefix_chunk_count = (VAD_PREFIX_BUFFER_MS / chunk_duration_ms).max(1) as usize;
        let trailing_silence_chunk_limit = (VAD_END_SILENCE_MS / chunk_duration_ms).max(1) as usize;
        Self {
            chunk_duration_ms,
            prefix_chunk_count,
            trailing_silence_chunk_limit,
            prefix_buffer: VecDeque::with_capacity(prefix_chunk_count),
            pending_speech: Vec::new(),
            pending_silence: Vec::with_capacity(trailing_silence_chunk_limit),
            speech_started: false,
            pending_speech_ms: 0,
            effective_speech_ms: 0,
            dropped_silence_ms: 0,
            sent_audio_ms: 0,
        }
    }

    fn process_chunk(&mut self, chunk: Vec<u8>, rms: f32) -> Vec<Vec<u8>> {
        if rms >= VAD_RMS_THRESHOLD {
            let mut output = Vec::new();

            if !self.speech_started {
                self.pending_speech.push(chunk);
                self.pending_speech_ms += self.chunk_duration_ms as u64;
                if self.pending_speech_ms >= MIN_EFFECTIVE_SPEECH_MS {
                    self.speech_started = true;
                    self.effective_speech_ms += self.pending_speech_ms;
                    self.pending_speech_ms = 0;
                    while let Some(prefix) = self.prefix_buffer.pop_front() {
                        self.sent_audio_ms += self.chunk_duration_ms as u64;
                        output.push(prefix);
                    }
                    for pending in self.pending_speech.drain(..) {
                        self.sent_audio_ms += self.chunk_duration_ms as u64;
                        output.push(pending);
                    }
                }
                return output;
            }

            self.effective_speech_ms += self.chunk_duration_ms as u64;
            for silence in self.pending_silence.drain(..) {
                self.sent_audio_ms += self.chunk_duration_ms as u64;
                output.push(silence);
            }

            self.sent_audio_ms += self.chunk_duration_ms as u64;
            output.push(chunk);
            return output;
        }

        if self.speech_started {
            self.pending_silence.push(chunk);
            if self.pending_silence.len() > self.trailing_silence_chunk_limit {
                self.pending_silence.remove(0);
                self.dropped_silence_ms += self.chunk_duration_ms as u64;
            }
        } else if !self.pending_speech.is_empty() {
            self.pending_speech.push(chunk);
            let retained_chunk_limit = self.prefix_chunk_count + self.trailing_silence_chunk_limit;
            if self.pending_speech.len() > retained_chunk_limit {
                self.pending_speech.clear();
                self.prefix_buffer.clear();
                self.pending_speech_ms = 0;
                self.dropped_silence_ms +=
                    retained_chunk_limit as u64 * self.chunk_duration_ms as u64;
            }
        } else {
            if self.prefix_buffer.len() == self.prefix_chunk_count {
                self.prefix_buffer.pop_front();
                self.dropped_silence_ms += self.chunk_duration_ms as u64;
            }
            self.prefix_buffer.push_back(chunk);
        }

        Vec::new()
    }

    fn finish(&mut self) -> Vec<Vec<u8>> {
        if self.speech_started && self.effective_speech_ms >= MIN_EFFECTIVE_SPEECH_MS {
            let mut output = Vec::new();
            for silence in self.pending_silence.drain(..) {
                self.sent_audio_ms += self.chunk_duration_ms as u64;
                output.push(silence);
            }
            output
        } else {
            let pending =
                self.pending_silence.len() + self.prefix_buffer.len() + self.pending_speech.len();
            self.dropped_silence_ms += pending as u64 * self.chunk_duration_ms as u64;
            self.pending_silence.clear();
            self.prefix_buffer.clear();
            self.pending_speech.clear();
            self.pending_speech_ms = 0;
            Vec::new()
        }
    }

    fn stats(&self) -> VadStats {
        VadStats {
            effective_speech_ms: self.effective_speech_ms,
            dropped_silence_ms: self.dropped_silence_ms,
            sent_audio_ms: self.sent_audio_ms,
        }
    }
}

/// Handle to control audio capture running on a dedicated thread.
/// This is Send + Sync safe because it only holds channels and atomic state.
pub struct AudioCaptureHandle {
    stop_tx: Option<std::sync::mpsc::Sender<()>>,
    volume: Arc<Mutex<f32>>,
    state: Arc<Mutex<CaptureState>>,
    vad_stats: Arc<Mutex<VadStats>>,
    sent_audio: Arc<Mutex<Vec<u8>>>,
}

impl AudioCaptureHandle {
    /// Start audio capture on a dedicated thread. Returns a handle and a receiver for audio chunks.
    pub fn start(config: AudioConfig) -> Result<(Self, mpsc::Receiver<Vec<u8>>)> {
        let (audio_tx, audio_rx) = mpsc::channel::<Vec<u8>>(200);
        let (stop_tx, stop_rx) = std::sync::mpsc::channel::<()>();
        let volume = Arc::new(Mutex::new(0.0f32));
        let state = Arc::new(Mutex::new(CaptureState::Recording));
        let vad_stats = Arc::new(Mutex::new(VadStats::default()));
        let sent_audio = Arc::new(Mutex::new(Vec::new()));

        let vol_clone = volume.clone();
        let state_clone = state.clone();
        let stats_clone = vad_stats.clone();
        let sent_audio_clone = sent_audio.clone();

        // Audio capture must run on a dedicated OS thread because cpal::Stream is !Send
        std::thread::spawn(move || {
            if let Err(e) = run_capture(
                config,
                audio_tx,
                stop_rx,
                vol_clone,
                state_clone,
                stats_clone,
                sent_audio_clone,
            ) {
                tracing::error!("Audio capture thread error: {}", e);
            }
        });

        Ok((
            Self {
                stop_tx: Some(stop_tx),
                volume,
                state,
                vad_stats,
                sent_audio,
            },
            audio_rx,
        ))
    }

    pub fn stop(&mut self) {
        // Signal the capture thread to stop
        self.stop_tx = None;
        *self.volume.lock().unwrap_or_else(|e| e.into_inner()) = 0.0;
        *self.state.lock().unwrap_or_else(|e| e.into_inner()) = CaptureState::Idle;
    }

    pub fn get_volume(&self) -> f32 {
        *self.volume.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn state(&self) -> CaptureState {
        *self.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn vad_stats(&self) -> VadStats {
        *self.vad_stats.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn sent_audio_bytes(&self) -> Vec<u8> {
        self.sent_audio
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }
}

/// Downsample audio from `from_rate` to `to_rate` (simple linear interpolation, mono).
fn downsample(samples: &[f32], from_rate: u32, to_rate: u32) -> Vec<f32> {
    if from_rate == to_rate {
        return samples.to_vec();
    }
    let ratio = from_rate as f64 / to_rate as f64;
    let out_len = (samples.len() as f64 / ratio) as usize;
    let mut out = Vec::with_capacity(out_len);
    for i in 0..out_len {
        let src_idx = i as f64 * ratio;
        let idx = src_idx as usize;
        let frac = src_idx - idx as f64;
        let s = if idx + 1 < samples.len() {
            samples[idx] as f64 * (1.0 - frac) + samples[idx + 1] as f64 * frac
        } else {
            samples[idx.min(samples.len() - 1)] as f64
        };
        out.push(s as f32);
    }
    out
}

/// Mix multi-channel audio down to mono by averaging channels.
fn to_mono(samples: &[f32], channels: u16) -> Vec<f32> {
    if channels <= 1 {
        return samples.to_vec();
    }
    let ch = channels as usize;
    samples
        .chunks(ch)
        .map(|frame| frame.iter().sum::<f32>() / ch as f32)
        .collect()
}

fn run_capture(
    config: AudioConfig,
    sender: mpsc::Sender<Vec<u8>>,
    stop_rx: std::sync::mpsc::Receiver<()>,
    volume: Arc<Mutex<f32>>,
    state: Arc<Mutex<CaptureState>>,
    vad_stats: Arc<Mutex<VadStats>>,
    sent_audio: Arc<Mutex<Vec<u8>>>,
) -> Result<()> {
    let host = cpal::default_host();
    let device = host
        .default_input_device()
        .ok_or_else(|| anyhow::anyhow!("No input device available"))?;

    tracing::info!("Using input device: {:?}", device.name());

    // Use the device's default config instead of forcing 16kHz mono
    let default_config = device.default_input_config()?;
    let device_sample_rate = default_config.sample_rate().0;
    let device_channels = default_config.channels();

    tracing::info!(
        "Device default config: {}Hz, {} channels, format: {:?}",
        device_sample_rate,
        device_channels,
        default_config.sample_format()
    );

    let stream_config = cpal::StreamConfig {
        channels: device_channels,
        sample_rate: cpal::SampleRate(device_sample_rate),
        buffer_size: cpal::BufferSize::Default,
    };

    let target_rate = config.sample_rate;
    let target_channels = config.channels;
    let samples_per_chunk = (target_rate * config.chunk_duration_ms / 1000) as usize;
    let buffer: Arc<Mutex<Vec<i16>>> = Arc::new(Mutex::new(Vec::with_capacity(samples_per_chunk)));
    let callback_buffer = buffer.clone();
    let callback_sender = sender.clone();
    let callback_vad_stats = vad_stats.clone();
    let callback_sent_audio = sent_audio.clone();
    let vad_gate = Arc::new(Mutex::new(VadGate::new(config.chunk_duration_ms)));
    let callback_vad_gate = vad_gate.clone();

    let stream = device.build_input_stream(
        &stream_config,
        move |data: &[f32], _: &cpal::InputCallbackInfo| {
            // Calculate RMS volume from raw data
            let rms = (data.iter().map(|s| s * s).sum::<f32>() / data.len() as f32).sqrt();
            if let Ok(mut v) = volume.lock() {
                *v = rms.min(1.0);
            }

            // Convert to mono if needed
            let mono = if device_channels > target_channels {
                to_mono(data, device_channels)
            } else {
                data.to_vec()
            };

            // Downsample to target rate if needed
            let resampled = if device_sample_rate != target_rate {
                downsample(&mono, device_sample_rate, target_rate)
            } else {
                mono
            };

            // Convert f32 to i16 PCM and buffer
            let mut buf = callback_buffer.lock().unwrap_or_else(|e| e.into_inner());
            for &sample in &resampled {
                if buf.len() >= MAX_BUFFER_SAMPLES {
                    break;
                }
                let s = (sample * 32767.0).clamp(-32768.0, 32767.0) as i16;
                buf.push(s);
            }

            // Send complete chunks
            while buf.len() >= samples_per_chunk {
                let chunk: Vec<i16> = buf.drain(..samples_per_chunk).collect();
                let chunk_rms = samples_rms_i16(&chunk);
                let bytes: Vec<u8> = chunk.iter().flat_map(|s| s.to_le_bytes()).collect();
                let mut gate = callback_vad_gate.lock().unwrap_or_else(|e| e.into_inner());
                let output_chunks = gate.process_chunk(bytes, chunk_rms);
                if let Ok(mut stats) = callback_vad_stats.lock() {
                    *stats = gate.stats();
                }
                drop(gate);
                for output in output_chunks {
                    if let Ok(mut sent) = callback_sent_audio.lock() {
                        sent.extend_from_slice(&output);
                    }
                    let _ = callback_sender.try_send(output);
                }
            }
        },
        |err| {
            tracing::error!("Audio capture error: {}", err);
        },
        None,
    )?;

    stream.play()?;
    *state.lock().unwrap_or_else(|e| e.into_inner()) = CaptureState::Recording;
    tracing::info!(
        "Audio capture started (device: {}Hz {}ch -> target: {}Hz {}ch)",
        device_sample_rate,
        device_channels,
        target_rate,
        target_channels
    );

    // Block until stop signal (sender dropped)
    let _ = stop_rx.recv();

    // Stream is dropped here, stopping capture
    drop(stream);

    let trailing_chunk = {
        let mut buf = buffer.lock().unwrap_or_else(|e| e.into_inner());
        if buf.is_empty() {
            None
        } else {
            let chunk: Vec<i16> = buf.drain(..).collect();
            let rms = samples_rms_i16(&chunk);
            Some((
                chunk
                    .iter()
                    .flat_map(|s| s.to_le_bytes())
                    .collect::<Vec<u8>>(),
                rms,
            ))
        }
    };
    if let Some((bytes, rms)) = trailing_chunk {
        tracing::debug!(
            "Audio capture flushed trailing chunk ({} bytes)",
            bytes.len()
        );
        let mut gate = vad_gate.lock().unwrap_or_else(|e| e.into_inner());
        for output in gate.process_chunk(bytes, rms) {
            sent_audio
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .extend_from_slice(&output);
            let _ = sender.blocking_send(output);
        }
    }

    {
        let mut gate = vad_gate.lock().unwrap_or_else(|e| e.into_inner());
        for output in gate.finish() {
            sent_audio
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .extend_from_slice(&output);
            let _ = sender.blocking_send(output);
        }
        *vad_stats.lock().unwrap_or_else(|e| e.into_inner()) = gate.stats();
    }

    *state.lock().unwrap_or_else(|e| e.into_inner()) = CaptureState::Idle;
    tracing::info!("Audio capture stopped");
    Ok(())
}

fn samples_rms_i16(samples: &[i16]) -> f32 {
    if samples.is_empty() {
        return 0.0;
    }
    let sum = samples
        .iter()
        .map(|sample| {
            let normalized = *sample as f32 / 32768.0;
            normalized * normalized
        })
        .sum::<f32>();
    (sum / samples.len() as f32).sqrt()
}

#[cfg(test)]
mod tests {
    use super::{VadGate, VAD_END_SILENCE_MS};

    fn chunk(value: u8) -> Vec<u8> {
        vec![value; 640]
    }

    #[test]
    fn all_silence_outputs_nothing() {
        let mut gate = VadGate::new(20);
        let mut output = Vec::new();
        for _ in 0..50 {
            output.extend(gate.process_chunk(chunk(0), 0.0));
        }
        output.extend(gate.finish());
        assert!(output.is_empty());
        assert_eq!(gate.stats().effective_speech_ms, 0);
    }

    #[test]
    fn short_noise_outputs_nothing() {
        let mut gate = VadGate::new(20);
        let mut output = Vec::new();
        for _ in 0..10 {
            output.extend(gate.process_chunk(chunk(1), 0.01));
        }
        output.extend(gate.finish());
        assert!(output.is_empty());
        assert_eq!(gate.stats().effective_speech_ms, 0);
    }

    #[test]
    fn speech_preserves_prefix_buffer() {
        let mut gate = VadGate::new(20);
        let mut output = Vec::new();
        for _ in 0..10 {
            output.extend(gate.process_chunk(chunk(0), 0.0));
        }
        for _ in 0..13 {
            output.extend(gate.process_chunk(chunk(2), 0.01));
        }
        output.extend(gate.finish());
        assert!(output.len() >= 23);
        assert_eq!(gate.stats().effective_speech_ms, 260);
    }

    #[test]
    fn trailing_silence_is_trimmed_after_window() {
        let mut gate = VadGate::new(20);
        let mut output = Vec::new();
        for _ in 0..13 {
            output.extend(gate.process_chunk(chunk(2), 0.01));
        }
        for _ in 0..60 {
            output.extend(gate.process_chunk(chunk(0), 0.0));
        }
        output.extend(gate.finish());
        let trailing_limit = (VAD_END_SILENCE_MS / 20) as usize;
        assert_eq!(output.len(), 13 + trailing_limit);
        assert!(gate.stats().dropped_silence_ms >= 600);
    }
}
