pub mod doubao;
pub mod fireredasr2s;
pub mod fireredasr2s_streaming;
pub mod funasr;
pub mod sensevoice;
pub mod whisper;

use anyhow::Result;
use async_trait::async_trait;
use serde::{Deserialize, Serialize};

use doubao::DoubaoProvider;
use fireredasr2s::FireRedAsr2sProvider;
use fireredasr2s_streaming::FireRedAsr2sStreamingProvider;
use funasr::{FunasrOfflineTimestampProvider, FunasrProvider};
use sensevoice::SenseVoiceProvider;
use whisper::WhisperProvider;

pub const STT_PROVIDER_DOUBAO: &str = "doubao";
pub const STT_PROVIDER_FUNASR_LOCAL: &str = "funasr_local";
pub const STT_PROVIDER_FUNASR_OFFLINE_TIMESTAMP: &str = "funasr_offline_timestamp";
pub const STT_PROVIDER_SENSEVOICE_LOCAL_TIMESTAMP: &str = "sensevoice_local_timestamp";
pub const STT_PROVIDER_WHISPER_LOCAL: &str = "whisper_local";
pub const STT_PROVIDER_FIREREDASR2S_LOCAL_TIMESTAMP: &str = "fireredasr2s_local_timestamp";
pub const STT_PROVIDER_FIREREDASR2S_STREAMING: &str = "fireredasr2s_streaming";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SttConfig {
    pub provider: String,
    pub app_id: String,
    pub access_token: String,
    pub language: Option<String>,
    pub smart_format: bool,
    pub sample_rate: u32,
    pub funasr_ws_url: String,
    pub funasr_mode: String,
    pub funasr_use_itn: bool,
    pub funasr_chunk_size: [i32; 3],
    pub sensevoice_api_url: String,
    pub sensevoice_use_itn: bool,
    pub sensevoice_output_timestamp: bool,
    pub whisper_api_url: String,
    pub whisper_model: String,
    pub fireredasr2s_api_url: String,
    pub fireredasr2s_model: String,
    pub fireredasr2s_return_timestamp: bool,
    pub fireredasr2s_streaming_ws_url: String,
    pub fireredasr2s_streaming_model: String,
    pub hotwords: Vec<String>,
}

impl Default for SttConfig {
    fn default() -> Self {
        Self {
            provider: STT_PROVIDER_DOUBAO.to_string(),
            app_id: String::new(),
            access_token: String::new(),
            language: None,
            smart_format: true,
            sample_rate: 16000,
            funasr_ws_url: "ws://127.0.0.1:10096".to_string(),
            funasr_mode: "2pass".to_string(),
            funasr_use_itn: true,
            funasr_chunk_size: [5, 10, 5],
            sensevoice_api_url: "http://127.0.0.1:50000/api/v1/asr".to_string(),
            sensevoice_use_itn: true,
            sensevoice_output_timestamp: true,
            whisper_api_url: "http://127.0.0.1:8001/v1/audio/transcriptions".to_string(),
            whisper_model: "Systran/faster-whisper-large-v3-turbo".to_string(),
            fireredasr2s_api_url: "http://127.0.0.1:50001/api/v1/asr".to_string(),
            fireredasr2s_model: "aed".to_string(),
            fireredasr2s_return_timestamp: true,
            fireredasr2s_streaming_ws_url: "ws://127.0.0.1:50002/ws/asr".to_string(),
            fireredasr2s_streaming_model: "aed".to_string(),
            hotwords: Vec::new(),
        }
    }
}

#[derive(Debug, Clone)]
pub enum TranscriptEvent {
    Partial { text: String },
    Final { text: String, confidence: f32 },
    SpeechStarted,
    SpeechEnded,
    Error { message: String },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SttInputMode {
    Streaming,
    Buffered,
}

#[async_trait]
pub trait SttProvider: Send + Sync {
    fn input_mode(&self) -> SttInputMode {
        SttInputMode::Streaming
    }
    async fn connect(&mut self, config: &SttConfig) -> Result<()>;
    async fn send_audio(&mut self, chunk: &[u8]) -> Result<()>;
    async fn recv_transcript(&mut self) -> Result<Option<TranscriptEvent>>;
    /// Send final frame to signal end of audio stream (for streaming providers).
    /// Default implementation is no-op for providers that don't need this.
    async fn send_final_frame(&mut self) -> Result<()> {
        Ok(())
    }
    /// Disconnect and optionally return a final transcript (for file-based providers).
    async fn disconnect(&mut self) -> Result<Option<String>>;
    fn name(&self) -> &str;
}

pub fn create_provider(provider: &str, client: Option<reqwest::Client>) -> Box<dyn SttProvider> {
    match provider {
        STT_PROVIDER_FUNASR_LOCAL => Box::new(FunasrProvider::new()),
        STT_PROVIDER_FUNASR_OFFLINE_TIMESTAMP => Box::new(FunasrOfflineTimestampProvider::new()),
        STT_PROVIDER_SENSEVOICE_LOCAL_TIMESTAMP => {
            let client = client.unwrap_or_else(reqwest::Client::new);
            Box::new(SenseVoiceProvider::with_client(client))
        }
        STT_PROVIDER_WHISPER_LOCAL => {
            let client = client.unwrap_or_else(reqwest::Client::new);
            Box::new(WhisperProvider::with_client(client))
        }
        STT_PROVIDER_FIREREDASR2S_LOCAL_TIMESTAMP => {
            let client = client.unwrap_or_else(reqwest::Client::new);
            Box::new(FireRedAsr2sProvider::with_client(client))
        }
        STT_PROVIDER_FIREREDASR2S_STREAMING => Box::new(FireRedAsr2sStreamingProvider::new()),
        _ => match client {
            Some(c) => Box::new(DoubaoProvider::with_client(c)),
            None => Box::new(DoubaoProvider::new()),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::{
        create_provider, SttInputMode, STT_PROVIDER_DOUBAO,
        STT_PROVIDER_FIREREDASR2S_LOCAL_TIMESTAMP, STT_PROVIDER_FIREREDASR2S_STREAMING,
        STT_PROVIDER_FUNASR_LOCAL, STT_PROVIDER_FUNASR_OFFLINE_TIMESTAMP,
        STT_PROVIDER_SENSEVOICE_LOCAL_TIMESTAMP, STT_PROVIDER_WHISPER_LOCAL,
    };

    #[test]
    fn creates_streaming_providers_by_default() {
        assert_eq!(
            create_provider(STT_PROVIDER_DOUBAO, None).input_mode(),
            SttInputMode::Streaming
        );
        assert_eq!(
            create_provider(STT_PROVIDER_FUNASR_LOCAL, None).input_mode(),
            SttInputMode::Streaming
        );
        assert_eq!(
            create_provider(STT_PROVIDER_FIREREDASR2S_STREAMING, None).input_mode(),
            SttInputMode::Streaming
        );
    }

    #[test]
    fn creates_buffered_offline_timestamp_provider() {
        assert_eq!(
            create_provider(STT_PROVIDER_FUNASR_OFFLINE_TIMESTAMP, None).input_mode(),
            SttInputMode::Buffered
        );
        assert_eq!(
            create_provider(STT_PROVIDER_SENSEVOICE_LOCAL_TIMESTAMP, None).input_mode(),
            SttInputMode::Buffered
        );
        assert_eq!(
            create_provider(STT_PROVIDER_WHISPER_LOCAL, None).input_mode(),
            SttInputMode::Buffered
        );
        assert_eq!(
            create_provider(STT_PROVIDER_FIREREDASR2S_LOCAL_TIMESTAMP, None).input_mode(),
            SttInputMode::Buffered
        );
    }
}
