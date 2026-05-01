pub mod app_detector;
pub mod audio;
pub mod llm;
pub mod output;
pub mod pipeline;
pub mod storage;
pub mod stt;

use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::Emitter;
use tauri::Manager;
use tauri_plugin_autostart::MacosLauncher;
use tauri_plugin_global_shortcut::{Code, GlobalShortcutExt, Modifiers, Shortcut, ShortcutState};
use tauri_plugin_store::StoreExt;
use tracing_subscriber::EnvFilter;

use std::sync::{Arc, Mutex};

/// Cached hotkey mode to avoid loading config from disk on every keypress.
/// Updated whenever config is saved.
struct HotkeyModeCache(Arc<Mutex<String>>);

/// Cached hotkey string for both global shortcuts and custom Windows key watchers.
struct HotkeyCache(Arc<Mutex<String>>);

/// Whether hotkey handling is temporarily paused while editing the hotkey.
struct HotkeyPausedCache(Arc<Mutex<bool>>);

/// Tracks whether a RightAlt hold-to-talk session is currently active.
struct RightAltSessionCache(Arc<Mutex<bool>>);

/// Cached close_to_tray setting to avoid blocking I/O in the window close handler.
struct CloseToTrayCache(Arc<Mutex<bool>>);

/// Managed tray icon handle for dynamic menu/tooltip updates.
pub struct TrayHandle {
    pub tray: Mutex<tauri::tray::TrayIcon>,
}

/// Persisted window position and size.
#[derive(serde::Serialize, serde::Deserialize, Clone)]
struct WindowState {
    x: i32,
    y: i32,
    width: u32,
    height: u32,
}

/// Build (or rebuild) the system tray menu based on current state.
fn build_tray_menu(
    app: &tauri::AppHandle,
    is_recording: bool,
    window_visible: bool,
) -> Result<Menu<tauri::Wry>, Box<dyn std::error::Error>> {
    let show_hide = MenuItem::with_id(
        app,
        "show_hide",
        if window_visible {
            "Hide Window"
        } else {
            "Show Window"
        },
        true,
        None::<&str>,
    )?;
    let sep1 = PredefinedMenuItem::separator(app)?;
    let record = MenuItem::with_id(
        app,
        "record",
        if is_recording {
            "Stop Recording"
        } else {
            "Start Recording"
        },
        true,
        None::<&str>,
    )?;
    let sep2 = PredefinedMenuItem::separator(app)?;
    let settings = MenuItem::with_id(app, "settings", "Settings", true, None::<&str>)?;
    let history = MenuItem::with_id(app, "history", "History", true, None::<&str>)?;
    let account = MenuItem::with_id(app, "account", "Account", true, None::<&str>)?;
    let sep3 = PredefinedMenuItem::separator(app)?;
    let about = MenuItem::with_id(app, "about", "About OpenTypeless", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;

    let menu = Menu::with_items(
        app,
        &[
            &show_hide, &sep1, &record, &sep2, &settings, &history, &account, &sep3, &about, &quit,
        ],
    )?;
    Ok(menu)
}

/// Rebuild the tray menu and update tooltip based on pipeline state.
pub fn refresh_tray(app: &tauri::AppHandle) {
    let is_recording = app
        .try_state::<pipeline::PipelineHandle>()
        .map(|p| p.current_state() == pipeline::PipelineState::Recording)
        .unwrap_or(false);
    let window_visible = app
        .get_webview_window("main")
        .and_then(|w| w.is_visible().ok())
        .unwrap_or(false);

    if let Some(tray_handle) = app.try_state::<TrayHandle>() {
        if let Ok(tray) = tray_handle.tray.lock() {
            if let Ok(menu) = build_tray_menu(app, is_recording, window_visible) {
                let _ = tray.set_menu(Some(menu));
            }
        }
    }
}

#[tauri::command]
async fn start_recording(state: tauri::State<'_, pipeline::PipelineHandle>) -> Result<(), String> {
    state.start().await.map_err(|e| e.to_string())
}

#[tauri::command]
async fn stop_recording(state: tauri::State<'_, pipeline::PipelineHandle>) -> Result<(), String> {
    state.stop().await.map_err(|e| e.to_string())
}

#[tauri::command]
fn abort_recording(state: tauri::State<'_, pipeline::PipelineHandle>) -> Result<(), String> {
    state.abort();
    Ok(())
}

#[tauri::command]
async fn get_config(
    state: tauri::State<'_, storage::ConfigManager>,
) -> Result<storage::AppConfig, String> {
    state.load().await.map_err(|e| e.to_string())
}

#[tauri::command]
async fn update_config(
    state: tauri::State<'_, storage::ConfigManager>,
    cache: tauri::State<'_, HotkeyModeCache>,
    hotkey_cache: tauri::State<'_, HotkeyCache>,
    close_tray_cache: tauri::State<'_, CloseToTrayCache>,
    config: storage::AppConfig,
) -> Result<(), String> {
    *cache.0.lock().unwrap_or_else(|e| e.into_inner()) = config.hotkey_mode.clone();
    *hotkey_cache.0.lock().unwrap_or_else(|e| e.into_inner()) = config.hotkey.clone();
    *close_tray_cache.0.lock().unwrap_or_else(|e| e.into_inner()) = config.close_to_tray;
    state.save(&config).await.map_err(|e| e.to_string())
}

#[tauri::command]
async fn test_stt_connection(
    app_id: String,
    access_token: String,
    provider: String,
    funasr_ws_url: Option<String>,
    funasr_mode: Option<String>,
    funasr_use_itn: Option<bool>,
    funasr_chunk_size: Option<[i32; 3]>,
    sensevoice_api_url: Option<String>,
    whisper_api_url: Option<String>,
    fireredasr2s_api_url: Option<String>,
    fireredasr2s_streaming_ws_url: Option<String>,
) -> Result<bool, String> {
    if provider == stt::STT_PROVIDER_FUNASR_LOCAL
        || provider == stt::STT_PROVIDER_FUNASR_OFFLINE_TIMESTAMP
    {
        let ws_url = funasr_ws_url.unwrap_or_else(|| "ws://127.0.0.1:10096".to_string());
        let mode = funasr_mode.unwrap_or_else(|| "2pass".to_string());
        let use_itn = funasr_use_itn.unwrap_or(true);
        let chunk_size = funasr_chunk_size.unwrap_or([5, 10, 5]);
        if provider == stt::STT_PROVIDER_FUNASR_OFFLINE_TIMESTAMP {
            return Ok(
                stt::funasr::FunasrOfflineTimestampProvider::probe(&ws_url, use_itn)
                    .await
                    .is_ok(),
            );
        }
        return Ok(
            stt::funasr::FunasrProvider::probe(&ws_url, &mode, use_itn, chunk_size)
                .await
                .is_ok(),
        );
    }

    if provider == stt::STT_PROVIDER_SENSEVOICE_LOCAL_TIMESTAMP {
        let api_url =
            sensevoice_api_url.unwrap_or_else(|| "http://127.0.0.1:50000/api/v1/asr".to_string());
        return Ok(stt::sensevoice::SenseVoiceProvider::probe(&api_url)
            .await
            .is_ok());
    }

    if provider == stt::STT_PROVIDER_WHISPER_LOCAL {
        let api_url = whisper_api_url
            .unwrap_or_else(|| "http://127.0.0.1:8001/v1/audio/transcriptions".to_string());
        return Ok(stt::whisper::WhisperProvider::probe(&api_url).await.is_ok());
    }

    if provider == stt::STT_PROVIDER_FIREREDASR2S_LOCAL_TIMESTAMP {
        let api_url =
            fireredasr2s_api_url.unwrap_or_else(|| "http://127.0.0.1:50001/api/v1/asr".to_string());
        return Ok(stt::fireredasr2s::FireRedAsr2sProvider::probe(&api_url)
            .await
            .is_ok());
    }

    if provider == stt::STT_PROVIDER_FIREREDASR2S_STREAMING {
        let ws_url = fireredasr2s_streaming_ws_url
            .unwrap_or_else(|| "ws://127.0.0.1:50002/ws/asr".to_string());
        return Ok(
            stt::fireredasr2s_streaming::FireRedAsr2sStreamingProvider::probe(&ws_url, "aed")
                .await
                .is_ok(),
        );
    }

    if app_id.is_empty() || access_token.is_empty() {
        return Ok(false);
    }

    Ok(stt::doubao::DoubaoProvider::probe(&app_id, &access_token)
        .await
        .is_ok())
}

#[tauri::command]
async fn test_llm_connection(
    api_key: String,
    _provider: String,
    _base_url: String,
    model: String,
) -> Result<bool, String> {
    if api_key.is_empty() || model.is_empty() {
        return Ok(false);
    }

    let client = reqwest::Client::new();
    let url = "https://ark.cn-beijing.volces.com/api/v3/chat/completions";
    let body = serde_json::json!({
        "model": model,
        "messages": [{"role": "user", "content": "hi"}],
        "max_tokens": 1
    });

    let resp = client
        .post(url)
        .header("Authorization", format!("Bearer {}", api_key))
        .header("Content-Type", "application/json")
        .json(&body)
        .timeout(std::time::Duration::from_secs(15))
        .send()
        .await
        .map_err(|e| e.to_string())?;

    Ok(resp.status().is_success())
}

#[tauri::command]
async fn fetch_llm_models(api_key: String, base_url: String) -> Result<Vec<String>, String> {
    if base_url.is_empty() {
        return Ok(vec![]);
    }

    // Validate base_url is a proper HTTP(S) URL
    let parsed = url::Url::parse(&base_url).map_err(|e| format!("Invalid base URL: {e}"))?;
    if parsed.scheme() != "https" && parsed.scheme() != "http" {
        return Err("Base URL must use http or https scheme".to_string());
    }

    let client = reqwest::Client::new();
    let url = format!("{}/models", base_url.trim_end_matches('/'));

    let resp = client
        .get(&url)
        .header("Authorization", format!("Bearer {}", api_key))
        .timeout(std::time::Duration::from_secs(10))
        .send()
        .await
        .map_err(|e| e.to_string())?;

    if !resp.status().is_success() {
        return Ok(vec![]);
    }

    let body: serde_json::Value = resp.json().await.map_err(|e| e.to_string())?;

    // OpenAI-compatible: { data: [{ id: "model-name" }] }
    // Ollama-compatible: { models: [{ name: "model-name" }] }
    let mut models: Vec<String> = Vec::new();

    if let Some(data) = body.get("data").and_then(|d| d.as_array()) {
        for item in data {
            if let Some(id) = item.get("id").and_then(|v| v.as_str()) {
                models.push(id.to_string());
            }
        }
    } else if let Some(data) = body.get("models").and_then(|d| d.as_array()) {
        for item in data {
            if let Some(name) = item.get("name").and_then(|v| v.as_str()) {
                models.push(name.to_string());
            }
        }
    }

    models.sort();
    Ok(models)
}

#[tauri::command]
async fn bench_stt_connection(
    app_id: String,
    access_token: String,
    provider: String,
    funasr_ws_url: Option<String>,
    funasr_mode: Option<String>,
    funasr_use_itn: Option<bool>,
    funasr_chunk_size: Option<[i32; 3]>,
    sensevoice_api_url: Option<String>,
    whisper_api_url: Option<String>,
    fireredasr2s_api_url: Option<String>,
    fireredasr2s_streaming_ws_url: Option<String>,
) -> Result<u32, String> {
    if provider == stt::STT_PROVIDER_FUNASR_LOCAL
        || provider == stt::STT_PROVIDER_FUNASR_OFFLINE_TIMESTAMP
    {
        let ws_url = funasr_ws_url.unwrap_or_else(|| "ws://127.0.0.1:10096".to_string());
        let mode = funasr_mode.unwrap_or_else(|| "2pass".to_string());
        let use_itn = funasr_use_itn.unwrap_or(true);
        let chunk_size = funasr_chunk_size.unwrap_or([5, 10, 5]);
        let t0 = std::time::Instant::now();
        if provider == stt::STT_PROVIDER_FUNASR_OFFLINE_TIMESTAMP {
            stt::funasr::FunasrOfflineTimestampProvider::probe(&ws_url, use_itn)
                .await
                .map_err(|e| e.to_string())?;
            return Ok(t0.elapsed().as_millis() as u32);
        }
        stt::funasr::FunasrProvider::probe(&ws_url, &mode, use_itn, chunk_size)
            .await
            .map_err(|e| e.to_string())?;
        return Ok(t0.elapsed().as_millis() as u32);
    }

    if provider == stt::STT_PROVIDER_SENSEVOICE_LOCAL_TIMESTAMP {
        let api_url =
            sensevoice_api_url.unwrap_or_else(|| "http://127.0.0.1:50000/api/v1/asr".to_string());
        let t0 = std::time::Instant::now();
        stt::sensevoice::SenseVoiceProvider::probe(&api_url)
            .await
            .map_err(|e| e.to_string())?;
        return Ok(t0.elapsed().as_millis() as u32);
    }

    if provider == stt::STT_PROVIDER_WHISPER_LOCAL {
        let api_url = whisper_api_url
            .unwrap_or_else(|| "http://127.0.0.1:8001/v1/audio/transcriptions".to_string());
        let t0 = std::time::Instant::now();
        stt::whisper::WhisperProvider::probe(&api_url)
            .await
            .map_err(|e| e.to_string())?;
        return Ok(t0.elapsed().as_millis() as u32);
    }

    if provider == stt::STT_PROVIDER_FIREREDASR2S_LOCAL_TIMESTAMP {
        let api_url =
            fireredasr2s_api_url.unwrap_or_else(|| "http://127.0.0.1:50001/api/v1/asr".to_string());
        let t0 = std::time::Instant::now();
        stt::fireredasr2s::FireRedAsr2sProvider::probe(&api_url)
            .await
            .map_err(|e| e.to_string())?;
        return Ok(t0.elapsed().as_millis() as u32);
    }

    if provider == stt::STT_PROVIDER_FIREREDASR2S_STREAMING {
        let ws_url = fireredasr2s_streaming_ws_url
            .unwrap_or_else(|| "ws://127.0.0.1:50002/ws/asr".to_string());
        let t0 = std::time::Instant::now();
        stt::fireredasr2s_streaming::FireRedAsr2sStreamingProvider::probe(&ws_url, "aed")
            .await
            .map_err(|e| e.to_string())?;
        return Ok(t0.elapsed().as_millis() as u32);
    }

    if app_id.is_empty() || access_token.is_empty() {
        return Err("App ID or Access Token is empty".to_string());
    }

    let t0 = std::time::Instant::now();
    stt::doubao::DoubaoProvider::probe(&app_id, &access_token)
        .await
        .map_err(|e| e.to_string())?;
    let elapsed = t0.elapsed().as_millis() as u32;
    Ok(elapsed)
}

#[tauri::command]
async fn bench_llm_connection(
    api_key: String,
    _provider: String,
    _base_url: String,
    model: String,
) -> Result<u32, String> {
    if api_key.is_empty() || model.is_empty() {
        return Err("API key or endpoint ID is empty".to_string());
    }

    let client = reqwest::Client::new();
    let url = "https://ark.cn-beijing.volces.com/api/v3/chat/completions";
    let body = serde_json::json!({
        "model": model,
        "messages": [{"role": "user", "content": "hi"}],
        "max_tokens": 1
    });

    let t0 = std::time::Instant::now();
    let resp = client
        .post(url)
        .header("Authorization", format!("Bearer {}", api_key))
        .header("Content-Type", "application/json")
        .json(&body)
        .timeout(std::time::Duration::from_secs(15))
        .send()
        .await
        .map_err(|e| e.to_string())?;
    let elapsed = t0.elapsed().as_millis() as u32;

    if !resp.status().is_success() {
        return Err(format!("HTTP {}", resp.status()));
    }

    Ok(elapsed)
}

#[tauri::command]
async fn get_history(
    state: tauri::State<'_, storage::HistoryStore>,
    limit: u32,
    offset: u32,
) -> Result<Vec<storage::HistoryEntry>, String> {
    state.list(limit, offset).await.map_err(|e| e.to_string())
}

#[tauri::command]
async fn clear_history(state: tauri::State<'_, storage::HistoryStore>) -> Result<(), String> {
    state.clear().await.map_err(|e| e.to_string())
}

#[tauri::command]
async fn get_dictionary(
    state: tauri::State<'_, storage::DictionaryStore>,
) -> Result<Vec<storage::DictionaryEntry>, String> {
    state.list().await.map_err(|e| e.to_string())
}

#[tauri::command]
async fn add_dictionary_entry(
    state: tauri::State<'_, storage::DictionaryStore>,
    word: String,
) -> Result<(), String> {
    let word = word.trim().to_string();
    if word.is_empty() {
        return Err("Word cannot be empty".to_string());
    }
    if word.len() > 100 {
        return Err("Word is too long (max 100 characters)".to_string());
    }
    state.add(&word).await.map_err(|e| e.to_string())
}

#[tauri::command]
async fn remove_dictionary_entry(
    state: tauri::State<'_, storage::DictionaryStore>,
    id: i64,
) -> Result<(), String> {
    state.remove(id).await.map_err(|e| e.to_string())
}

#[tauri::command]
async fn set_auto_start(
    app: tauri::AppHandle,
    config_state: tauri::State<'_, storage::ConfigManager>,
    enabled: bool,
) -> Result<(), String> {
    use tauri_plugin_autostart::ManagerExt;
    let autolaunch = app.autolaunch();
    if enabled {
        autolaunch.enable().map_err(|e| e.to_string())?;
    } else {
        autolaunch.disable().map_err(|e| e.to_string())?;
    }
    let mut config = config_state.load().await.map_err(|e| e.to_string())?;
    config.auto_start = enabled;
    config_state
        .save(&config)
        .await
        .map_err(|e| e.to_string())?;
    Ok(())
}

#[tauri::command]
async fn update_hotkey(
    app: tauri::AppHandle,
    config_state: tauri::State<'_, storage::ConfigManager>,
    hotkey_cache: tauri::State<'_, HotkeyCache>,
    paused_cache: tauri::State<'_, HotkeyPausedCache>,
    hotkey: String,
) -> Result<(), String> {
    let is_right_alt = is_right_alt_hotkey(&hotkey);
    let new_shortcut = if is_right_alt {
        None
    } else {
        Some(parse_hotkey(&hotkey).ok_or_else(|| format!("Invalid hotkey: {}", hotkey))?)
    };

    // Unregister all existing shortcuts, then register the new one
    // (the global handler from with_handler is still active)
    app.global_shortcut()
        .unregister_all()
        .map_err(|e| e.to_string())?;
    if let Some(shortcut) = new_shortcut {
        app.global_shortcut()
            .register(shortcut)
            .map_err(|e| e.to_string())?;
    }

    // Save updated hotkey to config
    let mut config = config_state.load().await.map_err(|e| e.to_string())?;
    config.hotkey = hotkey;
    config_state
        .save(&config)
        .await
        .map_err(|e| e.to_string())?;
    *hotkey_cache.0.lock().unwrap_or_else(|e| e.into_inner()) = config.hotkey.clone();
    *paused_cache.0.lock().unwrap_or_else(|e| e.into_inner()) = false;

    Ok(())
}

/// Temporarily unregister all global shortcuts so the webview can capture key events.
#[tauri::command]
fn pause_hotkey(app: tauri::AppHandle) -> Result<(), String> {
    if let Some(paused_cache) = app.try_state::<HotkeyPausedCache>() {
        *paused_cache.0.lock().unwrap_or_else(|e| e.into_inner()) = true;
    }
    app.global_shortcut()
        .unregister_all()
        .map_err(|e| e.to_string())
}

/// Re-register the current hotkey from config after recording is done.
#[tauri::command]
async fn resume_hotkey(
    app: tauri::AppHandle,
    config_state: tauri::State<'_, storage::ConfigManager>,
    hotkey_cache: tauri::State<'_, HotkeyCache>,
    paused_cache: tauri::State<'_, HotkeyPausedCache>,
) -> Result<(), String> {
    let config = config_state.load().await.map_err(|e| e.to_string())?;
    *hotkey_cache.0.lock().unwrap_or_else(|e| e.into_inner()) = config.hotkey.clone();
    *paused_cache.0.lock().unwrap_or_else(|e| e.into_inner()) = false;
    if is_right_alt_hotkey(&config.hotkey) {
        let _ = app.global_shortcut().unregister_all();
        return Ok(());
    }
    let shortcut = parse_hotkey(&config.hotkey).unwrap_or_else(default_shortcut);
    // Ensure clean state, then register
    let _ = app.global_shortcut().unregister_all();
    app.global_shortcut()
        .register(shortcut)
        .map_err(|e| e.to_string())
}

// ─── Hotkey parsing ───

fn default_shortcut() -> Shortcut {
    let default_hotkey = storage::AppConfig::default().hotkey;
    let fallback = {
        #[cfg(target_os = "macos")]
        {
            Shortcut::new(Some(Modifiers::ALT), Code::Slash)
        }
        #[cfg(not(target_os = "macos"))]
        {
            Shortcut::new(Some(Modifiers::CONTROL), Code::Slash)
        }
    };
    parse_hotkey(&default_hotkey).unwrap_or(fallback)
}

fn is_right_alt_hotkey(s: &str) -> bool {
    matches!(
        s.trim().to_lowercase().as_str(),
        "rightalt" | "right alt" | "ralt"
    )
}

fn trigger_hotkey_pressed(handle: tauri::AppHandle) {
    let hotkey_mode = handle
        .state::<HotkeyModeCache>()
        .0
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone();
    tauri::async_runtime::spawn(async move {
        let pipeline = handle.state::<pipeline::PipelineHandle>();
        let state = pipeline.current_state();

        if hotkey_mode == "toggle" {
            if state == pipeline::PipelineState::Idle {
                if let Err(e) = pipeline.start().await {
                    tracing::error!("Failed to start recording: {}", e);
                    let _ = handle.emit("pipeline:error", e.to_string());
                }
            } else if state == pipeline::PipelineState::Recording {
                if let Err(e) = pipeline.stop().await {
                    tracing::error!("Failed to stop recording: {}", e);
                    let _ = handle.emit("pipeline:error", e.to_string());
                }
            } else {
                tracing::debug!("Ignoring hotkey press while pipeline busy: {:?}", state);
            }
        } else if state == pipeline::PipelineState::Idle {
            if let Some(session_cache) = handle.try_state::<RightAltSessionCache>() {
                *session_cache.0.lock().unwrap_or_else(|e| e.into_inner()) = true;
            }
            if let Err(e) = pipeline.start().await {
                tracing::error!("Failed to stop recording: {}", e);
                let _ = handle.emit("pipeline:error", e.to_string());
                if let Some(session_cache) = handle.try_state::<RightAltSessionCache>() {
                    *session_cache.0.lock().unwrap_or_else(|e| e.into_inner()) = false;
                }
            }
        } else {
            tracing::debug!(
                "Ignoring hold hotkey press while pipeline busy: {:?}",
                state
            );
        }
    });
}

fn trigger_hotkey_released(handle: tauri::AppHandle) {
    let hotkey_mode = handle
        .state::<HotkeyModeCache>()
        .0
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone();
    if hotkey_mode != "toggle" {
        tauri::async_runtime::spawn(async move {
            #[cfg(target_os = "windows")]
            {
                let hotkey = handle
                    .state::<HotkeyCache>()
                    .0
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .clone();
                tokio::time::sleep(std::time::Duration::from_millis(20)).await;
                if hotkey_still_pressed(&hotkey) {
                    tracing::debug!(
                        "Ignoring hotkey release event because key is still physically pressed: {}",
                        hotkey
                    );
                    return;
                }
            }

            let session_active = handle
                .try_state::<RightAltSessionCache>()
                .map(|cache| *cache.0.lock().unwrap_or_else(|e| e.into_inner()))
                .unwrap_or(false);
            if !session_active {
                return;
            }
            if let Some(session_cache) = handle.try_state::<RightAltSessionCache>() {
                *session_cache.0.lock().unwrap_or_else(|e| e.into_inner()) = false;
            }
            let pipeline = handle.state::<pipeline::PipelineHandle>();
            if pipeline.current_state() == pipeline::PipelineState::Recording {
                if let Err(e) = pipeline.stop().await {
                    tracing::error!("Failed to stop recording: {}", e);
                    let _ = handle.emit("pipeline:error", e.to_string());
                }
            }
        });
    }
}

#[cfg(target_os = "windows")]
fn hotkey_still_pressed(hotkey: &str) -> bool {
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
        GetAsyncKeyState, VK_BACK, VK_CONTROL, VK_DELETE, VK_DOWN, VK_END, VK_ESCAPE, VK_F1,
        VK_F10, VK_F11, VK_F12, VK_F2, VK_F3, VK_F4, VK_F5, VK_F6, VK_F7, VK_F8, VK_F9, VK_HOME,
        VK_INSERT, VK_LEFT, VK_LWIN, VK_MENU, VK_NEXT, VK_OEM_1, VK_OEM_2, VK_OEM_3, VK_OEM_4,
        VK_OEM_5, VK_OEM_6, VK_OEM_7, VK_OEM_COMMA, VK_OEM_MINUS, VK_OEM_PERIOD, VK_OEM_PLUS,
        VK_PRIOR, VK_RIGHT, VK_RWIN, VK_SHIFT, VK_SPACE, VK_TAB, VK_UP,
    };

    fn key_down(vk: i32) -> bool {
        unsafe { (GetAsyncKeyState(vk) as u16 & 0x8000) != 0 }
    }

    fn token_down(token: &str) -> Option<bool> {
        let normalized = token.trim().to_lowercase();
        let vk = match normalized.as_str() {
            "alt" => return Some(key_down(VK_MENU as i32)),
            "ctrl" | "control" => return Some(key_down(VK_CONTROL as i32)),
            "shift" => return Some(key_down(VK_SHIFT as i32)),
            "meta" | "super" | "win" | "cmd" => {
                return Some(key_down(VK_LWIN as i32) || key_down(VK_RWIN as i32))
            }
            "space" => VK_SPACE,
            "tab" => VK_TAB,
            "enter" | "return" => 0x0D,
            "backspace" => VK_BACK,
            "escape" | "esc" => VK_ESCAPE,
            "delete" => VK_DELETE,
            "insert" => VK_INSERT,
            "home" => VK_HOME,
            "end" => VK_END,
            "pageup" => VK_PRIOR,
            "pagedown" => VK_NEXT,
            "arrowup" | "up" => VK_UP,
            "arrowdown" | "down" => VK_DOWN,
            "arrowleft" | "left" => VK_LEFT,
            "arrowright" | "right" => VK_RIGHT,
            "f1" => VK_F1,
            "f2" => VK_F2,
            "f3" => VK_F3,
            "f4" => VK_F4,
            "f5" => VK_F5,
            "f6" => VK_F6,
            "f7" => VK_F7,
            "f8" => VK_F8,
            "f9" => VK_F9,
            "f10" => VK_F10,
            "f11" => VK_F11,
            "f12" => VK_F12,
            "a" => 0x41,
            "b" => 0x42,
            "c" => 0x43,
            "d" => 0x44,
            "e" => 0x45,
            "f" => 0x46,
            "g" => 0x47,
            "h" => 0x48,
            "i" => 0x49,
            "j" => 0x4A,
            "k" => 0x4B,
            "l" => 0x4C,
            "m" => 0x4D,
            "n" => 0x4E,
            "o" => 0x4F,
            "p" => 0x50,
            "q" => 0x51,
            "r" => 0x52,
            "s" => 0x53,
            "t" => 0x54,
            "u" => 0x55,
            "v" => 0x56,
            "w" => 0x57,
            "x" => 0x58,
            "y" => 0x59,
            "z" => 0x5A,
            "0" => 0x30,
            "1" => 0x31,
            "2" => 0x32,
            "3" => 0x33,
            "4" => 0x34,
            "5" => 0x35,
            "6" => 0x36,
            "7" => 0x37,
            "8" => 0x38,
            "9" => 0x39,
            "/" | "slash" => VK_OEM_2,
            "\\" | "backslash" => VK_OEM_5,
            "." | "period" => VK_OEM_PERIOD,
            "," | "comma" => VK_OEM_COMMA,
            ";" | "semicolon" => VK_OEM_1,
            "'" | "quote" => VK_OEM_7,
            "`" | "backquote" => VK_OEM_3,
            "-" | "minus" => VK_OEM_MINUS,
            "=" | "equal" => VK_OEM_PLUS,
            "[" | "bracketleft" => VK_OEM_4,
            "]" | "bracketright" => VK_OEM_6,
            _ => return None,
        };
        Some(key_down(vk as i32))
    }

    let parts: Vec<&str> = hotkey.split('+').map(|p| p.trim()).collect();
    if parts.is_empty() {
        return false;
    }

    parts
        .into_iter()
        .all(|part| token_down(part).unwrap_or(false))
}

#[cfg(target_os = "windows")]
fn start_right_alt_watcher(app_handle: tauri::AppHandle) {
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_RMENU};

    const RIGHT_ALT_POLL_MS: u64 = 15;
    const RIGHT_ALT_DEBOUNCE_POLLS: u8 = 4;

    tauri::async_runtime::spawn(async move {
        let mut stable_down = false;
        let mut last_observed_down = false;
        let mut unchanged_polls: u8 = 0;
        loop {
            tokio::time::sleep(std::time::Duration::from_millis(RIGHT_ALT_POLL_MS)).await;

            let paused = *app_handle
                .state::<HotkeyPausedCache>()
                .0
                .lock()
                .unwrap_or_else(|e| e.into_inner());
            if paused {
                stable_down = false;
                last_observed_down = false;
                unchanged_polls = 0;
                if let Some(session_cache) = app_handle.try_state::<RightAltSessionCache>() {
                    *session_cache.0.lock().unwrap_or_else(|e| e.into_inner()) = false;
                }
                continue;
            }

            let hotkey = app_handle
                .state::<HotkeyCache>()
                .0
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .clone();
            if !is_right_alt_hotkey(&hotkey) {
                stable_down = false;
                last_observed_down = false;
                unchanged_polls = 0;
                if let Some(session_cache) = app_handle.try_state::<RightAltSessionCache>() {
                    *session_cache.0.lock().unwrap_or_else(|e| e.into_inner()) = false;
                }
                continue;
            }

            let observed_down = unsafe { (GetAsyncKeyState(VK_RMENU as i32) as u16 & 0x8000) != 0 };

            if observed_down == last_observed_down {
                unchanged_polls = unchanged_polls.saturating_add(1);
            } else {
                last_observed_down = observed_down;
                unchanged_polls = 1;
            }

            if unchanged_polls < RIGHT_ALT_DEBOUNCE_POLLS || observed_down == stable_down {
                continue;
            }

            stable_down = observed_down;
            if stable_down {
                trigger_hotkey_pressed(app_handle.clone());
            } else {
                trigger_hotkey_released(app_handle.clone());
            }
        }
    });
}

fn build_shortcut_handler(
    app_handle: tauri::AppHandle,
) -> impl Fn(&tauri::AppHandle, &Shortcut, tauri_plugin_global_shortcut::ShortcutEvent)
       + Send
       + Sync
       + 'static {
    move |_app, _shortcut, event| match event.state {
        ShortcutState::Pressed => trigger_hotkey_pressed(app_handle.clone()),
        ShortcutState::Released => trigger_hotkey_released(app_handle.clone()),
    }
}

fn parse_hotkey(s: &str) -> Option<Shortcut> {
    let parts: Vec<&str> = s.split('+').map(|p| p.trim()).collect();
    if parts.is_empty() {
        return None;
    }

    let mut modifiers = Modifiers::empty();
    let key_str = parts.last()?;

    for &part in &parts[..parts.len() - 1] {
        match part.to_lowercase().as_str() {
            "alt" => modifiers |= Modifiers::ALT,
            "ctrl" | "control" => modifiers |= Modifiers::CONTROL,
            "shift" => modifiers |= Modifiers::SHIFT,
            "meta" | "super" | "win" | "cmd" => modifiers |= Modifiers::META,
            _ => return None,
        }
    }

    let code = match key_str.to_lowercase().as_str() {
        "space" => Code::Space,
        "tab" => Code::Tab,
        "enter" | "return" => Code::Enter,
        "backspace" => Code::Backspace,
        "escape" | "esc" => Code::Escape,
        "delete" => Code::Delete,
        "insert" => Code::Insert,
        "home" => Code::Home,
        "end" => Code::End,
        "pageup" => Code::PageUp,
        "pagedown" => Code::PageDown,
        "arrowup" | "up" => Code::ArrowUp,
        "arrowdown" | "down" => Code::ArrowDown,
        "arrowleft" | "left" => Code::ArrowLeft,
        "arrowright" | "right" => Code::ArrowRight,
        "f1" => Code::F1,
        "f2" => Code::F2,
        "f3" => Code::F3,
        "f4" => Code::F4,
        "f5" => Code::F5,
        "f6" => Code::F6,
        "f7" => Code::F7,
        "f8" => Code::F8,
        "f9" => Code::F9,
        "f10" => Code::F10,
        "f11" => Code::F11,
        "f12" => Code::F12,
        "a" => Code::KeyA,
        "b" => Code::KeyB,
        "c" => Code::KeyC,
        "d" => Code::KeyD,
        "e" => Code::KeyE,
        "f" => Code::KeyF,
        "g" => Code::KeyG,
        "h" => Code::KeyH,
        "i" => Code::KeyI,
        "j" => Code::KeyJ,
        "k" => Code::KeyK,
        "l" => Code::KeyL,
        "m" => Code::KeyM,
        "n" => Code::KeyN,
        "o" => Code::KeyO,
        "p" => Code::KeyP,
        "q" => Code::KeyQ,
        "r" => Code::KeyR,
        "s" => Code::KeyS,
        "t" => Code::KeyT,
        "u" => Code::KeyU,
        "v" => Code::KeyV,
        "w" => Code::KeyW,
        "x" => Code::KeyX,
        "y" => Code::KeyY,
        "z" => Code::KeyZ,
        "0" => Code::Digit0,
        "1" => Code::Digit1,
        "2" => Code::Digit2,
        "3" => Code::Digit3,
        "4" => Code::Digit4,
        "5" => Code::Digit5,
        "6" => Code::Digit6,
        "7" => Code::Digit7,
        "8" => Code::Digit8,
        "9" => Code::Digit9,
        "/" | "slash" => Code::Slash,
        "\\" | "backslash" => Code::Backslash,
        "." | "period" => Code::Period,
        "," | "comma" => Code::Comma,
        ";" | "semicolon" => Code::Semicolon,
        "'" | "quote" => Code::Quote,
        "`" | "backquote" => Code::Backquote,
        "-" | "minus" => Code::Minus,
        "=" | "equal" => Code::Equal,
        "[" | "bracketleft" => Code::BracketLeft,
        "]" | "bracketright" => Code::BracketRight,
        _ => return None,
    };

    let mods = if modifiers.is_empty() {
        None
    } else {
        Some(modifiers)
    };
    Some(Shortcut::new(mods, code))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_hotkey_ctrl_slash() {
        let s = parse_hotkey("Ctrl+/");
        assert!(s.is_some());
        let s = s.unwrap();
        assert_eq!(s.mods, Modifiers::CONTROL);
        assert_eq!(s.key, Code::Slash);
    }

    #[test]
    fn test_parse_hotkey_ctrl_shift_a() {
        let s = parse_hotkey("Ctrl+Shift+A");
        assert!(s.is_some());
        let s = s.unwrap();
        assert_eq!(s.mods, Modifiers::CONTROL | Modifiers::SHIFT);
        assert_eq!(s.key, Code::KeyA);
    }

    #[test]
    fn test_parse_hotkey_case_insensitive() {
        let s = parse_hotkey("cTrL+/");
        assert!(s.is_some());
        let s = s.unwrap();
        assert_eq!(s.mods, Modifiers::CONTROL);
        assert_eq!(s.key, Code::Slash);
    }

    #[test]
    fn test_parse_hotkey_f_keys() {
        for (key, expected) in [("F1", Code::F1), ("F12", Code::F12)] {
            let s = parse_hotkey(&format!("Ctrl+{}", key));
            assert!(s.is_some(), "Failed to parse Ctrl+{}", key);
            assert_eq!(s.unwrap().key, expected);
        }
    }

    #[test]
    fn test_parse_hotkey_meta_modifier() {
        for name in ["Meta", "Super", "Win", "Cmd"] {
            let s = parse_hotkey(&format!("{}+A", name));
            assert!(s.is_some(), "Failed to parse {}+A", name);
            assert_eq!(s.unwrap().mods, Modifiers::SUPER);
        }
    }

    #[test]
    fn test_parse_hotkey_no_modifier() {
        let s = parse_hotkey("A");
        assert!(s.is_some());
        assert_eq!(s.unwrap().mods, Modifiers::empty());
    }

    #[test]
    fn test_parse_hotkey_invalid_key() {
        let s = parse_hotkey("Alt+InvalidKey");
        assert!(s.is_none());
    }

    #[test]
    fn test_parse_hotkey_empty_string() {
        let s = parse_hotkey("");
        assert!(s.is_none());
    }

    #[test]
    fn test_parse_hotkey_digits() {
        let s = parse_hotkey("Ctrl+0");
        assert!(s.is_some());
        assert_eq!(s.unwrap().key, Code::Digit0);

        let s = parse_hotkey("Ctrl+9");
        assert!(s.is_some());
        assert_eq!(s.unwrap().key, Code::Digit9);
    }

    #[test]
    fn test_parse_hotkey_navigation_keys() {
        for (key, expected) in [
            ("Enter", Code::Enter),
            ("Tab", Code::Tab),
            ("Escape", Code::Escape),
            ("Backspace", Code::Backspace),
            ("Delete", Code::Delete),
            ("Up", Code::ArrowUp),
            ("Down", Code::ArrowDown),
        ] {
            let s = parse_hotkey(&format!("Alt+{}", key));
            assert!(s.is_some(), "Failed to parse Alt+{}", key);
            assert_eq!(s.unwrap().key, expected);
        }
    }

    #[test]
    fn test_is_right_alt_hotkey() {
        assert!(is_right_alt_hotkey("RightAlt"));
        assert!(is_right_alt_hotkey("right alt"));
        assert!(is_right_alt_hotkey("ralt"));
        assert!(!is_right_alt_hotkey("Alt"));
    }
}
pub fn run() {
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::from_default_env().add_directive(
                "opentypeless=debug"
                    .parse()
                    .expect("static directive is valid"),
            ),
        )
        .init();

    tauri::Builder::default()
        .plugin(tauri_plugin_sql::Builder::default().build())
        .plugin(tauri_plugin_store::Builder::default().build())
        .plugin(tauri_plugin_clipboard_manager::init())
        .plugin(tauri_plugin_autostart::init(
            MacosLauncher::LaunchAgent,
            None,
        ))
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            // Deep-link URL forwarding is handled automatically by the
            // "deep-link" feature of single-instance plugin.
            // Just focus the main window so the user sees the result.
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.show();
                let _ = window.set_focus();
            }
        }))
        .plugin(tauri_plugin_deep_link::init())
        .setup(|app| {
            // Open devtools only when the "devtools" feature is explicitly enabled
            #[cfg(feature = "devtools")]
            {
                if let Some(window) = app.get_webview_window("main") {
                    window.open_devtools();
                }
                if let Some(window) = app.get_webview_window("capsule") {
                    window.open_devtools();
                }
            }

            let app_handle = app.handle().clone();

            // Initialize data directory and database
            let data_dir = app.path().app_data_dir()?;
            std::fs::create_dir_all(&data_dir)?;
            let db_path = data_dir.join("opentypeless.db");

            // Initialize stores
            let config_manager = storage::ConfigManager::new(app_handle.clone());
            let history_store = storage::HistoryStore::new(db_path.clone())
                .map_err(|e| anyhow::anyhow!("Failed to init history store: {}", e))?;
            let dictionary_store = storage::DictionaryStore::new(db_path)
                .map_err(|e| anyhow::anyhow!("Failed to init dictionary store: {}", e))?;
            let pipeline_handle = pipeline::PipelineHandle::new(app_handle.clone());

            // Load initial config to get hotkey
            let initial_config =
                tauri::async_runtime::block_on(config_manager.load()).unwrap_or_default();
            let shortcut = parse_hotkey(&initial_config.hotkey).unwrap_or_else(default_shortcut);

            app.manage(config_manager);
            app.manage(history_store);
            app.manage(dictionary_store);
            app.manage(pipeline_handle);
            app.manage(HotkeyModeCache(Arc::new(Mutex::new(
                initial_config.hotkey_mode.clone(),
            ))));
            app.manage(HotkeyCache(Arc::new(Mutex::new(
                initial_config.hotkey.clone(),
            ))));
            app.manage(HotkeyPausedCache(Arc::new(Mutex::new(false))));
            app.manage(RightAltSessionCache(Arc::new(Mutex::new(false))));
            app.manage(CloseToTrayCache(Arc::new(Mutex::new(
                initial_config.close_to_tray,
            ))));

            // Sync auto-start state with system
            {
                use tauri_plugin_autostart::ManagerExt;
                let autolaunch = app.handle().autolaunch();
                let is_enabled = autolaunch.is_enabled().unwrap_or(false);
                if initial_config.auto_start && !is_enabled {
                    let _ = autolaunch.enable();
                } else if !initial_config.auto_start && is_enabled {
                    let _ = autolaunch.disable();
                }
            }

            // Register global shortcut from config
            let handler = build_shortcut_handler(app_handle.clone());
            app.handle().plugin(
                tauri_plugin_global_shortcut::Builder::new()
                    .with_handler(handler)
                    .build(),
            )?;
            if !is_right_alt_hotkey(&initial_config.hotkey) {
                if let Err(e) = app.global_shortcut().register(shortcut) {
                    tracing::warn!(
                        "Failed to register shortcut '{}' (may be occupied): {e}",
                        initial_config.hotkey
                    );
                }
            }
            #[cfg(target_os = "windows")]
            start_right_alt_watcher(app_handle.clone());

            // System tray
            let tray_menu = build_tray_menu(&app_handle, false, true)
                .map_err(|e| anyhow::anyhow!("Failed to build tray menu: {}", e))?;

            let tray = TrayIconBuilder::new()
                .icon(
                    app.default_window_icon()
                        .expect("default window icon missing")
                        .clone(),
                )
                .menu(&tray_menu)
                .tooltip("OpenTypeless")
                .on_menu_event(move |app, event| match event.id.as_ref() {
                    "quit" => {
                        app.exit(0);
                    }
                    "show_hide" => {
                        if let Some(window) = app.get_webview_window("main") {
                            let visible = window.is_visible().unwrap_or(false);
                            if visible {
                                let _ = window.hide();
                            } else {
                                let _ = window.show();
                                let _ = window.set_focus();
                            }
                            refresh_tray(app);
                        }
                    }
                    "record" => {
                        let handle = app.clone();
                        tauri::async_runtime::spawn(async move {
                            let pipeline = handle.state::<pipeline::PipelineHandle>();
                            if pipeline.current_state() == pipeline::PipelineState::Idle {
                                if let Err(e) = pipeline.start().await {
                                    tracing::error!("Tray start recording failed: {}", e);
                                }
                            } else if pipeline.current_state() == pipeline::PipelineState::Recording
                            {
                                if let Err(e) = pipeline.stop().await {
                                    tracing::error!("Tray stop recording failed: {}", e);
                                }
                            }
                        });
                    }
                    "settings" => {
                        if let Some(window) = app.get_webview_window("main") {
                            let _ = window.emit("tray:settings", ());
                            let _ = window.show();
                            let _ = window.set_focus();
                            refresh_tray(app);
                        }
                    }
                    "history" => {
                        if let Some(window) = app.get_webview_window("main") {
                            let _ = window.emit("tray:history", ());
                            let _ = window.show();
                            let _ = window.set_focus();
                            refresh_tray(app);
                        }
                    }
                    "account" => {
                        if let Some(window) = app.get_webview_window("main") {
                            let _ = window.emit("navigate", "#/account");
                            let _ = window.show();
                            let _ = window.set_focus();
                            refresh_tray(app);
                        }
                    }
                    "about" => {
                        if let Some(window) = app.get_webview_window("main") {
                            let _ = window.emit("tray:about", ());
                            let _ = window.show();
                            let _ = window.set_focus();
                            refresh_tray(app);
                        }
                    }
                    _ => {}
                })
                .on_tray_icon_event(|tray, event| {
                    let should_show = matches!(
                        event,
                        TrayIconEvent::Click {
                            button: MouseButton::Left,
                            button_state: MouseButtonState::Up,
                            ..
                        } | TrayIconEvent::DoubleClick {
                            button: MouseButton::Left,
                            ..
                        }
                    );
                    if should_show {
                        let app = tray.app_handle();
                        if let Some(window) = app.get_webview_window("main") {
                            let _ = window.show();
                            let _ = window.set_focus();
                            refresh_tray(app);
                        }
                    }
                })
                .build(app)?;

            app.manage(TrayHandle {
                tray: Mutex::new(tray),
            });

            // Close-to-tray: intercept window close
            if let Some(main_window) = app.get_webview_window("main") {
                let handle = app.handle().clone();
                main_window.on_window_event(move |event| {
                    if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                        let close_to_tray = *handle
                            .state::<CloseToTrayCache>()
                            .0
                            .lock()
                            .unwrap_or_else(|e| e.into_inner());
                        if close_to_tray {
                            api.prevent_close();
                            // Save window state before hiding (skip if minimized)
                            if let Some(w) = handle.get_webview_window("main") {
                                if let (Ok(pos), Ok(size)) = (w.outer_position(), w.outer_size()) {
                                    if pos.x > -1000
                                        && pos.y > -1000
                                        && size.width >= 720
                                        && size.height >= 480
                                    {
                                        let ws = WindowState {
                                            x: pos.x,
                                            y: pos.y,
                                            width: size.width,
                                            height: size.height,
                                        };
                                        if let Ok(store) = handle.store("settings.json") {
                                            if let Ok(val) = serde_json::to_value(&ws) {
                                                store.set("window_state", val);
                                                let _ = store.save();
                                            }
                                        }
                                    }
                                }
                                let _ = w.hide();
                            }
                            refresh_tray(&handle);
                        }
                    }
                });
            }

            // Restore window state from previous session
            if let Ok(store) = app.handle().store("settings.json") {
                if let Some(val) = store.get("window_state") {
                    if let Ok(ws) = serde_json::from_value::<WindowState>(val.clone()) {
                        // Validate: skip if coordinates are off-screen (e.g. -32000 from minimized state)
                        if ws.x > -1000 && ws.y > -1000 && ws.width >= 720 && ws.height >= 480 {
                            if let Some(window) = app.get_webview_window("main") {
                                let _ = window.set_position(tauri::Position::Physical(
                                    tauri::PhysicalPosition::new(ws.x, ws.y),
                                ));
                                let _ = window.set_size(tauri::Size::Physical(
                                    tauri::PhysicalSize::new(ws.width, ws.height),
                                ));
                            }
                        }
                    }
                }
            }

            // Start minimized: only show window if not configured to start minimized
            if !initial_config.start_minimized {
                if let Some(window) = app.get_webview_window("main") {
                    let _ = window.show();
                    let _ = window.set_focus();
                }
            }

            tracing::info!("OpenTypeless started");

            // P1-2: Pre-warm HTTP connection pool in background
            let warm_handle = app_handle.clone();
            tauri::async_runtime::spawn(async move {
                let pipeline = warm_handle.state::<pipeline::PipelineHandle>();
                pipeline.pre_warm().await;
            });

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            start_recording,
            stop_recording,
            abort_recording,
            get_config,
            update_config,
            test_stt_connection,
            test_llm_connection,
            bench_stt_connection,
            bench_llm_connection,
            fetch_llm_models,
            get_history,
            clear_history,
            get_dictionary,
            add_dictionary_entry,
            remove_dictionary_entry,
            update_hotkey,
            pause_hotkey,
            resume_hotkey,
            set_auto_start,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
