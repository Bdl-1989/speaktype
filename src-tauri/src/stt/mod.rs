pub mod doubao;

use anyhow::Result;
use async_trait::async_trait;
use serde::{Deserialize, Serialize};

use doubao::DoubaoProvider;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SttConfig {
    pub app_id: String,
    pub access_token: String,
    pub language: Option<String>,
    pub smart_format: bool,
    pub sample_rate: u32,
}

impl Default for SttConfig {
    fn default() -> Self {
        Self {
            app_id: String::new(),
            access_token: String::new(),
            language: None,
            smart_format: true,
            sample_rate: 16000,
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

#[async_trait]
pub trait SttProvider: Send + Sync {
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

pub fn create_provider(client: Option<reqwest::Client>) -> Box<dyn SttProvider> {
    match client {
        Some(c) => Box::new(DoubaoProvider::with_client(c)),
        None => Box::new(DoubaoProvider::new()),
    }
}
