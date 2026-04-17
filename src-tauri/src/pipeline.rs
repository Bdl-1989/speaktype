use anyhow::Result;
use enigo::{Direction, Enigo, Key, Keyboard, Settings as EnigoSettings};
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::sync::{Arc, Mutex};
use tauri::Emitter;
use tauri::Manager;
use tokio::sync::Notify;

use crate::app_detector;
use crate::audio::{AudioCaptureHandle, AudioConfig};
use crate::llm::{self, LlmConfig, PolishRequest};
use crate::output::{self, OutputMode};
use crate::storage;
use crate::stt::{self, SttConfig, TranscriptEvent};

// ─── Timing constants ───

/// On macOS, verify whether the process has been granted Accessibility (Assistive Access)
/// permission. enigo uses CGEventPost under the hood, which requires this permission;
/// without it all synthesised key events are silently dropped by the OS.
/// Returns true on all non-macOS platforms (no permission needed).
fn is_accessibility_trusted() -> bool {
    #[cfg(target_os = "macos")]
    {
        #[link(name = "ApplicationServices", kind = "framework")]
        extern "C" {
            fn AXIsProcessTrusted() -> u8;
        }
        unsafe { AXIsProcessTrusted() != 0 }
    }
    #[cfg(not(target_os = "macos"))]
    {
        true
    }
}

/// Delay before capturing selected text to ensure hotkey modifiers are released.
const SELECTED_TEXT_CAPTURE_DELAY_MS: u64 = 60;
/// Delay after simulating Ctrl+C to let the clipboard update.
const CLIPBOARD_COPY_SETTLE_MS: u64 = 100;
/// Interval for polling audio volume during recording.
const VOLUME_POLL_INTERVAL_MS: u64 = 50;
/// Timeout for STT early snapshot after recording stops.
const STT_EARLY_TIMEOUT_SECS: u64 = 10;
/// Timeout for STT drain completion after early snapshot.
const STT_DRAIN_TIMEOUT_SECS: u64 = 5;
/// Delay before taking early STT snapshot (seconds).
const STT_EARLY_SNAPSHOT_DELAY_SECS: u64 = 2;

#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum PipelineState {
    Idle,
    Recording,
    Transcribing,
    Polishing,
    Outputting,
}

impl PipelineState {
    fn as_u8(self) -> u8 {
        match self {
            Self::Idle => 0,
            Self::Recording => 1,
            Self::Transcribing => 2,
            Self::Polishing => 3,
            Self::Outputting => 4,
        }
    }

    fn from_u8(v: u8) -> Self {
        match v {
            1 => Self::Recording,
            2 => Self::Transcribing,
            3 => Self::Polishing,
            4 => Self::Outputting,
            _ => Self::Idle,
        }
    }
}

pub struct PipelineHandle {
    app_handle: tauri::AppHandle,
    state: Arc<AtomicU8>,
    audio_handle: Arc<Mutex<Option<AudioCaptureHandle>>>,
    audio_volume: Arc<Mutex<f32>>,
    accumulated_text: Arc<Mutex<String>>,
    latest_partial: Arc<Mutex<String>>,
    stt_early_ready: Mutex<Arc<Notify>>,
    stt_drain_done: Mutex<Arc<Notify>>,
    early_snapshot_text: Arc<Mutex<Option<String>>>,
    abort_flag: Arc<AtomicBool>,
    preloaded_config: Arc<Mutex<Option<storage::AppConfig>>>,
    preloaded_app_ctx: Arc<Mutex<Option<app_detector::AppContext>>>,
    preloaded_dictionary: Arc<Mutex<Option<Vec<String>>>>,
    preloaded_selected_text: Arc<Mutex<Option<String>>>,
    recording_start: Arc<Mutex<Option<std::time::Instant>>>,
    shared_client: reqwest::Client,
}

impl PipelineHandle {
    pub fn new(app_handle: tauri::AppHandle) -> Self {
        Self {
            app_handle,
            state: Arc::new(AtomicU8::new(PipelineState::Idle.as_u8())),
            audio_handle: Arc::new(Mutex::new(None)),
            audio_volume: Arc::new(Mutex::new(0.0)),
            accumulated_text: Arc::new(Mutex::new(String::new())),
            latest_partial: Arc::new(Mutex::new(String::new())),
            stt_early_ready: Mutex::new(Arc::new(Notify::new())),
            stt_drain_done: Mutex::new(Arc::new(Notify::new())),
            early_snapshot_text: Arc::new(Mutex::new(None)),
            abort_flag: Arc::new(AtomicBool::new(false)),
            preloaded_config: Arc::new(Mutex::new(None)),
            preloaded_app_ctx: Arc::new(Mutex::new(None)),
            preloaded_dictionary: Arc::new(Mutex::new(None)),
            preloaded_selected_text: Arc::new(Mutex::new(None)),
            recording_start: Arc::new(Mutex::new(None)),
            shared_client: reqwest::Client::new(),
        }
    }

    fn set_state(&self, new_state: PipelineState) {
        self.state.store(new_state.as_u8(), Ordering::SeqCst);
        let _ = self.app_handle.emit("pipeline:state", new_state);

        // Update tray tooltip + menu to reflect pipeline state
        if let Some(tray_handle) = self.app_handle.try_state::<crate::TrayHandle>() {
            let tooltip = match new_state {
                PipelineState::Recording => "OpenTypeless - Recording...",
                PipelineState::Transcribing => "OpenTypeless - Transcribing...",
                PipelineState::Polishing => "OpenTypeless - Polishing...",
                PipelineState::Outputting => "OpenTypeless - Outputting...",
                PipelineState::Idle => "OpenTypeless",
            };
            if let Ok(t) = tray_handle.tray.lock() {
                let _ = t.set_tooltip(Some(tooltip));
            }
        }
        crate::refresh_tray(&self.app_handle);
    }

    pub fn current_state(&self) -> PipelineState {
        PipelineState::from_u8(self.state.load(Ordering::SeqCst))
    }

    /// Immediately abort the pipeline regardless of current state.
    /// Stops audio capture, forces state to Idle, and signals any
    /// ongoing stop() to exit early via abort_flag.
    pub fn abort(&self) {
        tracing::info!(
            "Pipeline abort requested (current state: {:?})",
            self.current_state()
        );

        // Set abort flag so any running stop() exits early
        self.abort_flag.store(true, Ordering::SeqCst);

        // Stop audio capture (closes channel → STT task terminates naturally)
        {
            let mut handle = self.audio_handle.lock().unwrap_or_else(|e| e.into_inner());
            if let Some(ref mut h) = *handle {
                h.stop();
            }
            *handle = None;
        }

        // Unblock stop() if it's waiting on stt signals
        self.stt_early_ready.lock().unwrap_or_else(|e| e.into_inner()).notify_one();
        self.stt_drain_done.lock().unwrap_or_else(|e| e.into_inner()).notify_one();

        // Clear accumulated text
        self.accumulated_text
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clear();

        // Force state to Idle — emits pipeline:state event to sync frontend
        self.set_state(PipelineState::Idle);
    }

    /// Capture selected text from the foreground app by simulating Ctrl+C / Cmd+C.
    /// Must be called when no hotkey modifier keys are physically held down.
    /// Called from async context via block_in_place, so std::thread::sleep is acceptable.
    fn capture_selected_text(&self) -> Option<String> {
        let mut clipboard = arboard::Clipboard::new().ok()?;
        let backup = clipboard.get_text().ok();

        if let Ok(mut enigo) = Enigo::new(&EnigoSettings::default()) {
            #[cfg(target_os = "macos")]
            let modifier = Key::Meta;
            #[cfg(not(target_os = "macos"))]
            let modifier = Key::Control;

            let pressed = enigo.key(modifier, Direction::Press).is_ok();
            if pressed {
                let _ = enigo.key(Key::Unicode('c'), Direction::Click);
                let _ = enigo.key(modifier, Direction::Release);
            }
        }

        std::thread::sleep(std::time::Duration::from_millis(CLIPBOARD_COPY_SETTLE_MS));

        let selected = clipboard.get_text().ok();

        // Always restore clipboard
        if let Some(ref b) = backup {
            let _ = clipboard.set_text(b);
        }

        tracing::info!(
            "Selected text capture: backup_len={}, selected_len={}",
            backup.as_deref().map(|s| s.len()).unwrap_or(0),
            selected.as_deref().map(|s| s.len()).unwrap_or(0)
        );

        // On macOS, if Cmd+C had no effect (e.g., no Accessibility permission),
        // the clipboard is unchanged, so selected == backup — return None to avoid
        // passing stale clipboard content to the LLM as if it were selected text.
        match &selected {
            Some(s) if !s.trim().is_empty() => {
                if backup.as_deref() == Some(s.as_str()) {
                    tracing::debug!(
                        "Selected text equals clipboard backup — Cmd+C had no effect, ignoring"
                    );
                    None
                } else {
                    Some(s.clone())
                }
            }
            _ => None,
        }
    }

    async fn load_config(&self) -> storage::AppConfig {
        self.app_handle
            .state::<storage::ConfigManager>()
            .load()
            .await
            .unwrap_or_default()
    }

    pub async fn start(&self) -> Result<()> {
        // Reset abort flag for new recording
        self.abort_flag.store(false, Ordering::SeqCst);

        // Atomic CAS: only one caller can transition Idle → Recording
        if self
            .state
            .compare_exchange(
                PipelineState::Idle.as_u8(),
                PipelineState::Recording.as_u8(),
                Ordering::SeqCst,
                Ordering::SeqCst,
            )
            .is_err()
        {
            return Ok(());
        }
        let _ = self
            .app_handle
            .emit("pipeline:state", PipelineState::Recording);
        // Update tray for recording state
        if let Some(tray_handle) = self.app_handle.try_state::<crate::TrayHandle>() {
            if let Ok(t) = tray_handle.tray.lock() {
                let _ = t.set_tooltip(Some("OpenTypeless - Recording..."));
            }
        }
        crate::refresh_tray(&self.app_handle);

        // Clear accumulated text and create fresh Notify instances
        self.accumulated_text
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clear();
        self.latest_partial
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clear();
        *self
            .early_snapshot_text
            .lock()
            .unwrap_or_else(|e| e.into_inner()) = None;
        *self.stt_early_ready.lock().unwrap_or_else(|e| e.into_inner()) = Arc::new(Notify::new());
        *self.stt_drain_done.lock().unwrap_or_else(|e| e.into_inner()) = Arc::new(Notify::new());

        // P0-2: Load config BEFORE starting audio capture — fail fast on missing API key
        let config_data = self.load_config().await;
        *self
            .preloaded_config
            .lock()
            .unwrap_or_else(|e| e.into_inner()) = Some(config_data.clone());
        *self
            .preloaded_app_ctx
            .lock()
            .unwrap_or_else(|e| e.into_inner()) = Some(app_detector::detect_current_app());
        let dict_words = self
            .app_handle
            .state::<storage::DictionaryStore>()
            .words()
            .await;
        *self
            .preloaded_dictionary
            .lock()
            .unwrap_or_else(|e| e.into_inner()) = Some(dict_words);

        tracing::debug!(
            "Pipeline using fixed STT provider, stt_app_id_len={}, stt_token_len={}, stt_lang={}",
            config_data.stt_app_id.len(),
            config_data.stt_access_token.len(),
            config_data.stt_language
        );

        if config_data.stt_app_id.is_empty() || config_data.stt_access_token.is_empty() {
            let _ = self.app_handle.emit(
                "pipeline:error",
                "Doubao App ID or Access Token is not configured. Please set it in Settings → Speech Recognition.",
            );
            *self
                .preloaded_config
                .lock()
                .unwrap_or_else(|e| e.into_inner()) = None;
            *self
                .preloaded_app_ctx
                .lock()
                .unwrap_or_else(|e| e.into_inner()) = None;
            *self
                .preloaded_dictionary
                .lock()
                .unwrap_or_else(|e| e.into_inner()) = None;
            self.set_state(PipelineState::Idle);
            return Ok(());
        }

        // P0-3: Pre-connect STT provider before spawning task
        let stt_config = SttConfig {
            app_id: config_data.stt_app_id.clone(),
            access_token: config_data.stt_access_token.clone(),
            language: if config_data.stt_language == "multi" {
                None
            } else {
                Some(config_data.stt_language.clone())
            },
            smart_format: true,
            sample_rate: 16000,
        };

        let mut provider = stt::create_provider(Some(self.shared_client.clone()));
        if let Err(e) = provider.connect(&stt_config).await {
            tracing::error!("STT connect failed: {}", e);
            let _ = self
                .app_handle
                .emit("pipeline:error", format!("STT connection failed: {e}"));
            *self
                .preloaded_config
                .lock()
                .unwrap_or_else(|e| e.into_inner()) = None;
            *self
                .preloaded_app_ctx
                .lock()
                .unwrap_or_else(|e| e.into_inner()) = None;
            *self
                .preloaded_dictionary
                .lock()
                .unwrap_or_else(|e| e.into_inner()) = None;
            self.set_state(PipelineState::Idle);
            return Ok(());
        }

        // Start audio capture on dedicated thread
        let config = AudioConfig::default();
        let (handle, mut audio_rx) = AudioCaptureHandle::start(config)?;

        // Store the audio handle's volume reference
        let audio_vol = handle.get_volume();
        *self.audio_volume.lock().unwrap_or_else(|e| e.into_inner()) = audio_vol;
        *self.audio_handle.lock().unwrap_or_else(|e| e.into_inner()) = Some(handle);

        *self
            .recording_start
            .lock()
            .unwrap_or_else(|e| e.into_inner()) = Some(std::time::Instant::now());

        // Volume monitoring task
        let app_handle = self.app_handle.clone();
        let audio_handle_ref = self.audio_handle.clone();
        let state_ref = self.state.clone();
        tokio::spawn(async move {
            loop {
                tokio::time::sleep(std::time::Duration::from_millis(VOLUME_POLL_INTERVAL_MS)).await;
                let current = PipelineState::from_u8(state_ref.load(Ordering::SeqCst));
                if current != PipelineState::Recording {
                    break;
                }
                let vol = audio_handle_ref
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .as_ref()
                    .map(|h| h.get_volume())
                    .unwrap_or(0.0);
                let _ = app_handle.emit("audio:volume", vol);
            }
        });

        // Selected text will be captured in stop() after hotkey is released,
        // so Ctrl+C simulation won't conflict with held keys.
        *self
            .preloaded_selected_text
            .lock()
            .unwrap_or_else(|e| e.into_inner()) = None;

        // STT streaming task — provider is already connected
        let app_handle = self.app_handle.clone();
        let accumulated = self.accumulated_text.clone();
        let latest_partial = self.latest_partial.clone();
        let stt_early_ready = self.stt_early_ready.lock().unwrap_or_else(|e| e.into_inner()).clone();
        let stt_drain_done = self.stt_drain_done.lock().unwrap_or_else(|e| e.into_inner()).clone();
        let early_snapshot = self.early_snapshot_text.clone();

        tokio::spawn(async move {
            // Phase 1: Forward audio to STT and receive transcripts while recording
            loop {
                tokio::select! {
                    chunk = audio_rx.recv() => {
                        match chunk {
                            Some(data) => {
                                let _ = provider.send_audio(&data).await;
                            }
                            None => {
                                break;
                            }
                        }
                    }
                    transcript = provider.recv_transcript() => {
                        match transcript {
                            Ok(Some(TranscriptEvent::Partial { text })) => {
                                *latest_partial.lock().unwrap_or_else(|e| e.into_inner()) = text.clone();
                                let _ = app_handle.emit("stt:partial", &text);
                            }
                            Ok(Some(TranscriptEvent::Final { text, .. })) => {
                                latest_partial.lock().unwrap_or_else(|e| e.into_inner()).clear();
                                let mut acc = accumulated.lock().unwrap_or_else(|e| e.into_inner());
                                acc.push_str(&text);
                                acc.push(' ');
                                let current = acc.clone();
                                drop(acc);
                                let _ = app_handle.emit("stt:final", &current);
                            }
                            Ok(Some(TranscriptEvent::Error { message })) => {
                                tracing::error!("STT error: {}", message);
                                let _ = app_handle.emit("pipeline:error", format!("STT error: {message}"));
                            }
                            Err(e) => {
                                tracing::error!("STT recv error: {}", e);
                                break;
                            }
                            _ => {}
                        }
                    }
                }
            }

            // Phase 2: Send final frame and drain with early snapshot
            if let Err(e) = provider.send_final_frame().await {
                tracing::error!("STT send_final_frame error: {}", e);
            }

            let early_timer = tokio::time::sleep(std::time::Duration::from_secs(STT_EARLY_SNAPSHOT_DELAY_SECS));
            tokio::pin!(early_timer);
            let mut early_signaled = false;

            let drain_deadline = tokio::time::Instant::now()
                + std::time::Duration::from_secs(STT_EARLY_SNAPSHOT_DELAY_SECS + 3);

            fn take_snapshot(accumulated: &Mutex<String>, latest_partial: &Mutex<String>) -> String {
                let acc = accumulated.lock().unwrap_or_else(|e| e.into_inner());
                let partial = latest_partial.lock().unwrap_or_else(|e| e.into_inner());
                let mut snapshot = acc.clone();
                if !partial.is_empty() {
                    snapshot.push_str(&partial);
                }
                snapshot
            }

            loop {
                tokio::select! {
                    _ = &mut early_timer, if !early_signaled => {
                        let snapshot = take_snapshot(&accumulated, &latest_partial);
                        tracing::info!("[Pipeline] Early snapshot taken (chars={})", snapshot.chars().count());
                        *early_snapshot.lock().unwrap_or_else(|e| e.into_inner()) = Some(snapshot);
                        stt_early_ready.notify_one();
                        early_signaled = true;
                    }
                    _ = tokio::time::sleep_until(drain_deadline) => {
                        tracing::warn!("[Pipeline] STT drain hit hard timeout");
                        break;
                    }
                    transcript = provider.recv_transcript() => {
                        match transcript {
                            Ok(Some(TranscriptEvent::Partial { text })) => {
                                *latest_partial.lock().unwrap_or_else(|e| e.into_inner()) = text.clone();
                                let _ = app_handle.emit("stt:partial", &text);
                            }
                            Ok(Some(TranscriptEvent::Final { text, .. })) => {
                                latest_partial.lock().unwrap_or_else(|e| e.into_inner()).clear();
                                let mut acc = accumulated.lock().unwrap_or_else(|e| e.into_inner());
                                acc.push_str(&text);
                                acc.push(' ');
                                let current = acc.clone();
                                drop(acc);
                                let _ = app_handle.emit("stt:final", &current);

                                if !early_signaled {
                                    let snapshot = take_snapshot(&accumulated, &latest_partial);
                                    tracing::info!("[Pipeline] Early snapshot taken on Final (chars={})", snapshot.chars().count());
                                    *early_snapshot.lock().unwrap_or_else(|e| e.into_inner()) = Some(snapshot);
                                    stt_early_ready.notify_one();
                                    early_signaled = true;
                                }
                            }
                            Ok(Some(TranscriptEvent::Error { message })) => {
                                tracing::error!("STT drain error: {}", message);
                                break;
                            }
                            Ok(None) | Err(_) => {
                                tracing::debug!("[Pipeline] STT drain: WebSocket closed or recv error");
                                break;
                            }
                            _ => {}
                        }
                    }
                }
            }

            // Ensure early snapshot is signaled even if drain ended before timer
            if !early_signaled {
                let snapshot = take_snapshot(&accumulated, &latest_partial);
                *early_snapshot.lock().unwrap_or_else(|e| e.into_inner()) = Some(snapshot);
                stt_early_ready.notify_one();
            }

            // Capture any remaining text from disconnect
            match provider.disconnect().await {
                Ok(Some(text)) => {
                    let mut acc = accumulated.lock().unwrap_or_else(|e| e.into_inner());
                    if !text.is_empty() && !acc.contains(&text) {
                        acc.push_str(&text);
                        let current = acc.clone();
                        drop(acc);
                        let _ = app_handle.emit("stt:final", &current);
                    }
                }
                Ok(None) => {}
                Err(e) => {
                    tracing::error!("STT disconnect error: {}", e);
                }
            }

            stt_drain_done.notify_one();
        });

        Ok(())
    }

    pub async fn stop(&self) -> Result<()> {
        if self
            .state
            .compare_exchange(
                PipelineState::Recording.as_u8(),
                PipelineState::Transcribing.as_u8(),
                Ordering::SeqCst,
                Ordering::SeqCst,
            )
            .is_err()
        {
            return Ok(());
        }
        let _ = self
            .app_handle
            .emit("pipeline:state", PipelineState::Transcribing);
        if let Some(tray_handle) = self.app_handle.try_state::<crate::TrayHandle>() {
            if let Ok(t) = tray_handle.tray.lock() {
                let _ = t.set_tooltip(Some("OpenTypeless - Transcribing..."));
            }
        }
        crate::refresh_tray(&self.app_handle);

        let stop_start = std::time::Instant::now();

        let config_data = self
            .preloaded_config
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
            .unwrap_or_default();
        let selected_text = if config_data.selected_text_enabled {
            tokio::time::sleep(std::time::Duration::from_millis(
                SELECTED_TEXT_CAPTURE_DELAY_MS,
            ))
            .await;
            tokio::task::block_in_place(|| self.capture_selected_text())
        } else {
            None
        };
        tracing::info!(
            "Selected text result: len={}",
            selected_text.as_deref().map(|s| s.len()).unwrap_or(0)
        );
        *self
            .preloaded_selected_text
            .lock()
            .unwrap_or_else(|e| e.into_inner()) = selected_text;

        {
            let mut handle = self.audio_handle.lock().unwrap_or_else(|e| e.into_inner());
            if let Some(ref mut h) = *handle {
                h.stop();
            }
            *handle = None;
        }

        let preloaded_config = self
            .preloaded_config
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .take();
        let config = match preloaded_config {
            Some(c) => c,
            None => self.load_config().await,
        };
        let app_ctx = self
            .preloaded_app_ctx
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .take()
            .unwrap_or_else(app_detector::detect_current_app);
        let dictionary_words = self
            .preloaded_dictionary
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .take()
            .unwrap_or_default();
        let selected_text = self
            .preloaded_selected_text
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .take();

        let llm_config = if config.polish_enabled
            && !config.llm_api_key.is_empty()
            && !config.llm_endpoint_id.is_empty()
        {
            Some(LlmConfig {
                api_key: config.llm_api_key.clone(),
                model: config.llm_endpoint_id.clone(),
                base_url: "https://ark.cn-beijing.volces.com/api/v3".to_string(),
                max_tokens: 4096,
                temperature: 0.3,
            })
        } else {
            None
        };

        let first_raw_text;
        let final_raw_text;
        let mut final_text = String::new();
        let mut llm_elapsed = std::time::Duration::ZERO;

        let stt_early_ready = self.stt_early_ready.lock().unwrap_or_else(|e| e.into_inner()).clone();
        tokio::select! {
            _ = stt_early_ready.notified() => {
                tracing::debug!("STT early snapshot ready");
            }
            _ = tokio::time::sleep(std::time::Duration::from_secs(STT_EARLY_TIMEOUT_SECS)) => {
                tracing::warn!("STT early snapshot timed out after {}s", STT_EARLY_TIMEOUT_SECS);
            }
        }

        let stt_elapsed = stop_start.elapsed();

        if self.abort_flag.load(Ordering::SeqCst) {
            tracing::info!("Pipeline aborted after early STT wait, skipping LLM and output");
            return Ok(());
        }

        first_raw_text = self
            .early_snapshot_text
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
            .unwrap_or_default()
            .trim()
            .to_string();

        if !first_raw_text.is_empty() {
            tracing::info!("STT early raw_text: {}", first_raw_text);

            if let Some(llm_config) = &llm_config {
                self.set_state(PipelineState::Polishing);
                let llm_start = std::time::Instant::now();
                let provider = llm::create_provider("doubao-ark", Some(self.shared_client.clone()));
                let app_handle = self.app_handle.clone();
                let on_chunk: llm::ChunkCallback = Box::new(move |chunk: &str| {
                    let _ = app_handle.emit("llm:chunk", chunk);
                });
                let req = PolishRequest {
                    raw_text: first_raw_text.clone(),
                    app_type: app_ctx.app_type,
                    dictionary: dictionary_words.clone(),
                    translate_enabled: config.translate_enabled,
                    target_lang: config.target_lang.clone(),
                    selected_text: selected_text.clone(),
                };

                match provider.polish(llm_config, &req, Some(&on_chunk)).await {
                    Ok(response) => {
                        if self.abort_flag.load(Ordering::SeqCst) {
                            tracing::info!("Pipeline aborted after first LLM polish, skipping output");
                            return Ok(());
                        }
                        final_text = response.polished_text;
                        llm_elapsed += llm_start.elapsed();
                        if let Err(e) = self.output_text(&final_text, &app_ctx.app_name, &config).await {
                            tracing::error!("First output failed: {}", e);
                            let _ = self.app_handle.emit("pipeline:error", format!("Output failed: {e}"));
                        }
                    }
                    Err(e) => {
                        if self.abort_flag.load(Ordering::SeqCst) {
                            tracing::info!("Pipeline aborted after first LLM error, skipping output");
                            return Ok(());
                        }
                        tracing::error!("First LLM polish failed: {}, outputting raw text", e);
                        final_text = first_raw_text.clone();
                        llm_elapsed += llm_start.elapsed();
                        let _ = self.app_handle.emit("pipeline:error", format!("LLM polishing failed: {e}"));
                        if let Err(e) = self.output_text(&final_text, &app_ctx.app_name, &config).await {
                            tracing::error!("First output failed: {}", e);
                            let _ = self.app_handle.emit("pipeline:error", format!("Output failed: {e}"));
                        }
                    }
                }
            } else {
                final_text = first_raw_text.clone();
                if let Err(e) = self.output_text(&final_text, &app_ctx.app_name, &config).await {
                    tracing::error!("First output failed: {}", e);
                    let _ = self.app_handle.emit("pipeline:error", format!("Output failed: {e}"));
                }
            }
        }

        let stt_drain_done = self.stt_drain_done.lock().unwrap_or_else(|e| e.into_inner()).clone();
        tokio::select! {
            _ = stt_drain_done.notified() => {
                tracing::debug!("STT drain completed");
            }
            _ = tokio::time::sleep(std::time::Duration::from_secs(STT_DRAIN_TIMEOUT_SECS)) => {
                tracing::warn!("STT drain timed out after {}s", STT_DRAIN_TIMEOUT_SECS);
            }
        }

        if self.abort_flag.load(Ordering::SeqCst) {
            tracing::info!("Pipeline aborted after STT drain wait");
            return Ok(());
        }

        final_raw_text = self
            .accumulated_text
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .trim()
            .to_string();

        if final_raw_text.is_empty() {
            let _ = self
                .app_handle
                .emit("pipeline:error", "No speech detected. Please try again.");
            self.set_state(PipelineState::Idle);
            return Ok(());
        }

        if final_raw_text != first_raw_text {
            tracing::info!("STT final raw_text differs from early snapshot, replacing output");
            if let Some(llm_config) = &llm_config {
                self.set_state(PipelineState::Polishing);
                let llm_start = std::time::Instant::now();
                let provider = llm::create_provider("doubao-ark", Some(self.shared_client.clone()));
                let app_handle = self.app_handle.clone();
                let on_chunk: llm::ChunkCallback = Box::new(move |chunk: &str| {
                    let _ = app_handle.emit("llm:chunk", chunk);
                });
                let req = PolishRequest {
                    raw_text: final_raw_text.clone(),
                    app_type: app_ctx.app_type,
                    dictionary: dictionary_words.clone(),
                    translate_enabled: config.translate_enabled,
                    target_lang: config.target_lang.clone(),
                    selected_text,
                };

                match provider.polish(llm_config, &req, Some(&on_chunk)).await {
                    Ok(response) => {
                        if self.abort_flag.load(Ordering::SeqCst) {
                            tracing::info!("Pipeline aborted after final LLM polish, keeping first output");
                            return Ok(());
                        }
                        final_text = response.polished_text;
                        llm_elapsed += llm_start.elapsed();
                        if let Err(e) = self.replace_output_text(&final_text, &app_ctx.app_name, &config).await {
                            tracing::error!("Final replace output failed: {}", e);
                            let _ = self.app_handle.emit("pipeline:error", format!("Output failed: {e}"));
                        }
                    }
                    Err(e) => {
                        if self.abort_flag.load(Ordering::SeqCst) {
                            tracing::info!("Pipeline aborted after final LLM error, keeping first output");
                            return Ok(());
                        }
                        tracing::error!("Final LLM polish failed: {}, replacing with raw text", e);
                        final_text = final_raw_text.clone();
                        llm_elapsed += llm_start.elapsed();
                        let _ = self.app_handle.emit("pipeline:error", format!("LLM polishing failed: {e}"));
                        if let Err(e) = self.replace_output_text(&final_text, &app_ctx.app_name, &config).await {
                            tracing::error!("Final replace output failed: {}", e);
                            let _ = self.app_handle.emit("pipeline:error", format!("Output failed: {e}"));
                        }
                    }
                }
            } else {
                final_text = final_raw_text.clone();
                if !first_raw_text.is_empty() {
                    if let Err(e) = self.replace_output_text(&final_text, &app_ctx.app_name, &config).await {
                        tracing::error!("Final replace output failed: {}", e);
                        let _ = self.app_handle.emit("pipeline:error", format!("Output failed: {e}"));
                    }
                } else if let Err(e) = self.output_text(&final_text, &app_ctx.app_name, &config).await {
                    tracing::error!("Final output failed: {}", e);
                    let _ = self.app_handle.emit("pipeline:error", format!("Output failed: {e}"));
                }
            }
        } else if final_text.is_empty() {
            final_text = final_raw_text.clone();
        }

        let total_elapsed = stop_start.elapsed();
        let duration_ms = self
            .recording_start
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .take()
            .map(|start| start.elapsed().as_millis() as i64);

        tracing::info!(
            "[Pipeline Timing] Total stop(): {}ms (STT early: {}ms, LLM: {}ms, Output+Save: {}ms)",
            total_elapsed.as_millis(),
            stt_elapsed.as_millis(),
            llm_elapsed.as_millis(),
            total_elapsed.as_millis().saturating_sub(stt_elapsed.as_millis()).saturating_sub(llm_elapsed.as_millis()),
        );

        let _ = self.app_handle.emit(
            "pipeline:timing",
            serde_json::json!({
                "stt_ms": stt_elapsed.as_millis() as u64,
                "llm_ms": llm_elapsed.as_millis() as u64,
                "total_ms": total_elapsed.as_millis() as u64,
                "recording_ms": duration_ms,
            }),
        );

        let now = chrono::Local::now().format("%Y-%m-%dT%H:%M:%S").to_string();
        let entry = storage::HistoryEntry {
            id: 0,
            created_at: now,
            app_name: app_ctx.app_name,
            app_type: format!("{:?}", app_ctx.app_type),
            raw_text: final_raw_text,
            polished_text: final_text,
            language: None,
            duration_ms,
        };
        if let Err(e) = self
            .app_handle
            .state::<storage::HistoryStore>()
            .add(entry)
            .await
        {
            tracing::error!("Failed to save history: {}", e);
        }

        self.set_state(PipelineState::Idle);
        Ok(())
    }

    async fn output_text(
        &self,
        text: &str,
        app_name: &str,
        _config: &storage::AppConfig,
    ) -> Result<()> {
        self.set_state(PipelineState::Outputting);

        let mode = OutputMode::Keyboard;

        // On macOS, keyboard output uses CGEventPost via enigo which requires
        // Accessibility permission. Clipboard mode uses osascript which does not.
        if mode == OutputMode::Keyboard && !is_accessibility_trusted() {
            anyhow::bail!(
                "Accessibility permission is required for keyboard output. \
                 Please go to System Settings → Privacy & Security → Accessibility \
                 and enable OpenTypeless."
            );
        }

        let output = output::create_output(mode);
        output.type_text(text).await?;

        let _ = self.app_handle.emit("pipeline:target_app", app_name);

        Ok(())
    }

    async fn replace_output_text(
        &self,
        text: &str,
        app_name: &str,
        _config: &storage::AppConfig,
    ) -> Result<()> {
        self.set_state(PipelineState::Outputting);

        let mode = OutputMode::Keyboard;

        if mode == OutputMode::Keyboard && !is_accessibility_trusted() {
            anyhow::bail!(
                "Accessibility permission is required for keyboard output. \
                 Please go to System Settings → Privacy & Security → Accessibility \
                 and enable OpenTypeless."
            );
        }

        let output = output::create_output(mode);
        output.replace_text(text).await?;

        let _ = self.app_handle.emit("pipeline:target_app", app_name);

        Ok(())
    }

    /// P1-2: Pre-warm HTTP connection pool by issuing a HEAD request to the STT endpoint.
    /// Call once after app startup to avoid cold-start TLS handshake on first recording.
    pub async fn pre_warm(&self) {
        let config = self.load_config().await;

        let stt_endpoint = "https://openspeech.bytedance.com/api/v3/sauc/bigmodel".to_string();
        tracing::debug!("Pre-warming HTTP connection to {}", stt_endpoint);
        let _ = self
            .shared_client
            .head(&stt_endpoint)
            .timeout(std::time::Duration::from_secs(5))
            .send()
            .await;
        tracing::debug!("STT connection pre-warm complete");

        // Pre-warm LLM endpoint if polish is enabled
        if config.polish_enabled {
            let llm_url = "https://ark.cn-beijing.volces.com/api/v3".to_string();
            tracing::debug!("Pre-warming LLM connection to {}", llm_url);
            let _ = self
                .shared_client
                .head(&llm_url)
                .timeout(std::time::Duration::from_secs(5))
                .send()
                .await;
            tracing::debug!("LLM connection pre-warm complete");
        }
    }
}
