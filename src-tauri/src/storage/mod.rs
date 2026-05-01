use anyhow::Result;
use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::Mutex;
use tauri_plugin_store::StoreExt;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct AppConfig {
    #[serde(default = "default_stt_provider")]
    pub stt_provider: String,
    #[serde(default)]
    pub stt_app_id: String,
    #[serde(default, alias = "stt_api_key")]
    pub stt_access_token: String,
    pub stt_language: String,
    #[serde(default = "default_funasr_ws_url")]
    pub funasr_ws_url: String,
    #[serde(default = "default_funasr_mode")]
    pub funasr_mode: String,
    #[serde(default = "default_funasr_use_itn")]
    pub funasr_use_itn: bool,
    #[serde(default = "default_funasr_chunk_size")]
    pub funasr_chunk_size: [i32; 3],
    #[serde(default = "default_sensevoice_api_url")]
    pub sensevoice_api_url: String,
    #[serde(default = "default_sensevoice_use_itn")]
    pub sensevoice_use_itn: bool,
    #[serde(default = "default_sensevoice_output_timestamp")]
    pub sensevoice_output_timestamp: bool,
    #[serde(default = "default_whisper_api_url")]
    pub whisper_api_url: String,
    #[serde(default = "default_whisper_model")]
    pub whisper_model: String,
    #[serde(default = "default_fireredasr2s_api_url")]
    pub fireredasr2s_api_url: String,
    #[serde(default = "default_fireredasr2s_model")]
    pub fireredasr2s_model: String,
    #[serde(default = "default_fireredasr2s_return_timestamp")]
    pub fireredasr2s_return_timestamp: bool,
    #[serde(default = "default_fireredasr2s_streaming_ws_url")]
    pub fireredasr2s_streaming_ws_url: String,
    #[serde(default = "default_fireredasr2s_streaming_model")]
    pub fireredasr2s_streaming_model: String,
    #[serde(default = "default_llm_provider")]
    pub llm_provider: String,
    pub llm_api_key: String,
    pub llm_endpoint_id: String,
    #[serde(default = "default_ollama_base_url")]
    pub ollama_base_url: String,
    #[serde(default = "default_ollama_model")]
    pub ollama_model: String,
    pub polish_enabled: bool,
    pub translate_enabled: bool,
    pub target_lang: String,
    pub hotkey: String,
    pub hotkey_mode: String,
    pub selected_text_enabled: bool,
    pub theme: String,
    pub auto_start: bool,
    pub close_to_tray: bool,
    pub start_minimized: bool,
    pub max_recording_seconds: u32,
    pub ui_language: String,
    pub capsule_auto_hide: bool,
}

fn default_stt_provider() -> String {
    "doubao".to_string()
}

fn default_funasr_ws_url() -> String {
    "ws://127.0.0.1:10096".to_string()
}

fn default_funasr_mode() -> String {
    "2pass".to_string()
}

fn default_funasr_use_itn() -> bool {
    true
}

fn default_funasr_chunk_size() -> [i32; 3] {
    [5, 10, 5]
}

fn default_sensevoice_api_url() -> String {
    "http://127.0.0.1:50000/api/v1/asr".to_string()
}

fn default_sensevoice_use_itn() -> bool {
    true
}

fn default_sensevoice_output_timestamp() -> bool {
    true
}

fn default_whisper_api_url() -> String {
    "http://127.0.0.1:8001/v1/audio/transcriptions".to_string()
}

fn default_whisper_model() -> String {
    "Systran/faster-whisper-large-v3-turbo".to_string()
}

fn default_fireredasr2s_api_url() -> String {
    "http://127.0.0.1:50001/api/v1/asr".to_string()
}

fn default_fireredasr2s_model() -> String {
    "aed".to_string()
}

fn default_fireredasr2s_return_timestamp() -> bool {
    true
}

fn default_fireredasr2s_streaming_ws_url() -> String {
    "ws://127.0.0.1:50002/ws/asr".to_string()
}

fn default_fireredasr2s_streaming_model() -> String {
    "aed".to_string()
}

fn default_llm_provider() -> String {
    crate::llm::LLM_PROVIDER_DOUBAO_ARK.to_string()
}

fn default_ollama_base_url() -> String {
    "http://127.0.0.1:11434".to_string()
}

fn default_ollama_model() -> String {
    "gemma4:e4b".to_string()
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            stt_provider: default_stt_provider(),
            stt_app_id: String::new(),
            stt_access_token: String::new(),
            stt_language: "multi".to_string(),
            funasr_ws_url: default_funasr_ws_url(),
            funasr_mode: default_funasr_mode(),
            funasr_use_itn: default_funasr_use_itn(),
            funasr_chunk_size: default_funasr_chunk_size(),
            sensevoice_api_url: default_sensevoice_api_url(),
            sensevoice_use_itn: default_sensevoice_use_itn(),
            sensevoice_output_timestamp: default_sensevoice_output_timestamp(),
            whisper_api_url: default_whisper_api_url(),
            whisper_model: default_whisper_model(),
            fireredasr2s_api_url: default_fireredasr2s_api_url(),
            fireredasr2s_model: default_fireredasr2s_model(),
            fireredasr2s_return_timestamp: default_fireredasr2s_return_timestamp(),
            fireredasr2s_streaming_ws_url: default_fireredasr2s_streaming_ws_url(),
            fireredasr2s_streaming_model: default_fireredasr2s_streaming_model(),
            llm_provider: default_llm_provider(),
            llm_api_key: String::new(),
            llm_endpoint_id: String::new(),
            ollama_base_url: default_ollama_base_url(),
            ollama_model: default_ollama_model(),
            polish_enabled: true,
            translate_enabled: false,
            target_lang: "en".to_string(),
            #[cfg(target_os = "macos")]
            hotkey: "Alt+/".to_string(),
            #[cfg(not(target_os = "macos"))]
            hotkey: "Ctrl+/".to_string(),
            hotkey_mode: "hold".to_string(),
            selected_text_enabled: false,
            theme: "system".to_string(),
            auto_start: false,
            close_to_tray: true,
            start_minimized: false,
            max_recording_seconds: 30,
            ui_language: "en".to_string(),
            capsule_auto_hide: false,
        }
    }
}

// ─── ConfigManager (tauri-plugin-store backed) ───

pub struct ConfigManager {
    app_handle: tauri::AppHandle,
    cache: Mutex<Option<AppConfig>>,
}

impl ConfigManager {
    pub fn new(app_handle: tauri::AppHandle) -> Self {
        Self {
            app_handle,
            cache: Mutex::new(None),
        }
    }

    pub async fn load(&self) -> Result<AppConfig> {
        if let Some(config) = self.cache.lock().unwrap_or_else(|e| e.into_inner()).clone() {
            return Ok(config);
        }

        let config = match self.app_handle.store("settings.json") {
            Ok(store) => match store.get("app_config") {
                Some(val) => serde_json::from_value::<AppConfig>(val.clone()).unwrap_or_default(),
                None => AppConfig::default(),
            },
            Err(_) => AppConfig::default(),
        };

        *self.cache.lock().unwrap_or_else(|e| e.into_inner()) = Some(config.clone());
        Ok(config)
    }

    pub async fn save(&self, config: &AppConfig) -> Result<()> {
        *self.cache.lock().unwrap_or_else(|e| e.into_inner()) = Some(config.clone());

        let store = self
            .app_handle
            .store("settings.json")
            .map_err(|e| anyhow::anyhow!("Failed to open store: {}", e))?;
        let val = serde_json::to_value(config)?;
        store.set("app_config", val);
        store.save().map_err(|e| anyhow::anyhow!("{}", e))?;

        Ok(())
    }
}

// ─── HistoryStore (SQLite backed) ───

/// Maximum number of history entries to retain. Older entries are pruned on insert.
const MAX_HISTORY_ENTRIES: u32 = 5000;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HistoryEntry {
    pub id: i64,
    pub created_at: String,
    pub app_name: String,
    pub app_type: String,
    pub raw_text: String,
    pub polished_text: String,
    pub language: Option<String>,
    pub duration_ms: Option<i64>,
}

pub struct HistoryStore {
    conn: Mutex<Connection>,
}

impl HistoryStore {
    pub fn new(db_path: PathBuf) -> Result<Self> {
        let conn = Connection::open(&db_path)?;
        conn.execute_batch("PRAGMA journal_mode=WAL;")?;
        conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS history (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                created_at TEXT NOT NULL,
                app_name TEXT NOT NULL DEFAULT '',
                app_type TEXT NOT NULL DEFAULT '',
                raw_text TEXT NOT NULL DEFAULT '',
                polished_text TEXT NOT NULL DEFAULT '',
                language TEXT,
                duration_ms INTEGER
            );",
        )?;
        Ok(Self {
            conn: Mutex::new(conn),
        })
    }

    pub async fn add(&self, entry: HistoryEntry) -> Result<()> {
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        conn.execute(
            "INSERT INTO history (created_at, app_name, app_type, raw_text, polished_text, language, duration_ms)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            rusqlite::params![
                entry.created_at,
                entry.app_name,
                entry.app_type,
                entry.raw_text,
                entry.polished_text,
                entry.language,
                entry.duration_ms,
            ],
        )?;

        // Prune old entries beyond the retention limit
        conn.execute(
            "DELETE FROM history WHERE id NOT IN (SELECT id FROM history ORDER BY id DESC LIMIT ?1)",
            rusqlite::params![MAX_HISTORY_ENTRIES],
        )?;

        Ok(())
    }

    pub async fn list(&self, limit: u32, offset: u32) -> Result<Vec<HistoryEntry>> {
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        let mut stmt = conn.prepare(
            "SELECT id, created_at, app_name, app_type, raw_text, polished_text, language, duration_ms
             FROM history ORDER BY id DESC LIMIT ?1 OFFSET ?2"
        )?;
        let rows = stmt.query_map(rusqlite::params![limit, offset], |row| {
            Ok(HistoryEntry {
                id: row.get(0)?,
                created_at: row.get(1)?,
                app_name: row.get(2)?,
                app_type: row.get(3)?,
                raw_text: row.get(4)?,
                polished_text: row.get(5)?,
                language: row.get(6)?,
                duration_ms: row.get(7)?,
            })
        })?;
        let mut entries = Vec::new();
        for row in rows {
            entries.push(row?);
        }
        Ok(entries)
    }

    pub async fn clear(&self) -> Result<()> {
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        conn.execute("DELETE FROM history", [])?;
        Ok(())
    }
}

// ─── DictionaryStore (SQLite backed) ───

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DictionaryEntry {
    pub id: i64,
    pub word: String,
}

pub struct DictionaryStore {
    conn: Mutex<Connection>,
}

impl DictionaryStore {
    pub fn new(db_path: PathBuf) -> Result<Self> {
        let conn = Connection::open(&db_path)?;
        conn.execute_batch("PRAGMA journal_mode=WAL;")?;
        conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS dictionary (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                word TEXT NOT NULL,
                pronunciation TEXT
            );",
        )?;
        Ok(Self {
            conn: Mutex::new(conn),
        })
    }

    pub async fn add(&self, word: &str) -> Result<()> {
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        conn.execute(
            "INSERT INTO dictionary (word, pronunciation) VALUES (?1, NULL)",
            rusqlite::params![word],
        )?;
        Ok(())
    }

    pub async fn remove(&self, id: i64) -> Result<()> {
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        conn.execute(
            "DELETE FROM dictionary WHERE id = ?1",
            rusqlite::params![id],
        )?;
        Ok(())
    }

    pub async fn list(&self) -> Result<Vec<DictionaryEntry>> {
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        let mut stmt = conn.prepare("SELECT id, word FROM dictionary")?;
        let rows = stmt.query_map([], |row| {
            Ok(DictionaryEntry {
                id: row.get(0)?,
                word: row.get(1)?,
            })
        })?;
        let mut entries = Vec::new();
        for row in rows {
            entries.push(row?);
        }
        Ok(entries)
    }

    pub async fn words(&self) -> Vec<String> {
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        let mut stmt = match conn.prepare("SELECT word FROM dictionary") {
            Ok(s) => s,
            Err(_) => return Vec::new(),
        };
        let rows = match stmt.query_map([], |row| row.get::<_, String>(0)) {
            Ok(r) => r,
            Err(_) => return Vec::new(),
        };
        rows.filter_map(|r| r.ok()).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::AppConfig;

    #[test]
    fn app_config_defaults_to_doubao_for_legacy_settings() {
        let config: AppConfig = serde_json::from_value(serde_json::json!({
            "stt_app_id": "app",
            "stt_access_token": "token",
            "stt_language": "multi"
        }))
        .unwrap();

        assert_eq!(config.stt_provider, "doubao");
        assert_eq!(config.funasr_ws_url, "ws://127.0.0.1:10096");
        assert_eq!(config.funasr_mode, "2pass");
        assert!(config.funasr_use_itn);
        assert_eq!(config.funasr_chunk_size, [5, 10, 5]);
        assert_eq!(
            config.sensevoice_api_url,
            "http://127.0.0.1:50000/api/v1/asr"
        );
        assert!(config.sensevoice_use_itn);
        assert!(config.sensevoice_output_timestamp);
        assert_eq!(
            config.whisper_api_url,
            "http://127.0.0.1:8001/v1/audio/transcriptions"
        );
        assert_eq!(
            config.whisper_model,
            "Systran/faster-whisper-large-v3-turbo"
        );
        assert_eq!(
            config.fireredasr2s_api_url,
            "http://127.0.0.1:50001/api/v1/asr"
        );
        assert_eq!(config.fireredasr2s_model, "aed");
        assert!(config.fireredasr2s_return_timestamp);
        assert_eq!(
            config.fireredasr2s_streaming_ws_url,
            "ws://127.0.0.1:50002/ws/asr"
        );
        assert_eq!(config.fireredasr2s_streaming_model, "aed");
        assert_eq!(config.llm_provider, "doubao_ark");
        assert_eq!(config.ollama_base_url, "http://127.0.0.1:11434");
        assert_eq!(config.ollama_model, "gemma4:e4b");
    }
}
