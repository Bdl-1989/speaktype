use anyhow::Result;
use async_trait::async_trait;
use reqwest::multipart;

use super::{SttConfig, SttInputMode, SttProvider, TranscriptEvent};

const DEFAULT_TIMEOUT_SECS: u64 = 120;

#[derive(Debug, Clone, PartialEq)]
struct WhisperResponse {
    text: String,
}

pub struct WhisperProvider {
    client: reqwest::Client,
    config: Option<SttConfig>,
    audio: Vec<u8>,
}

impl WhisperProvider {
    pub fn new() -> Self {
        Self {
            client: reqwest::Client::new(),
            config: None,
            audio: Vec::new(),
        }
    }

    pub fn with_client(client: reqwest::Client) -> Self {
        Self {
            client,
            config: None,
            audio: Vec::new(),
        }
    }

    pub async fn probe(api_url: &str) -> Result<()> {
        if api_url.trim().is_empty() {
            anyhow::bail!("Whisper API URL is empty");
        }

        let client = reqwest::Client::new();
        let resp = client
            .get(api_url)
            .timeout(std::time::Duration::from_secs(5))
            .send()
            .await?;

        if resp.status().is_server_error() {
            anyhow::bail!("Whisper API returned HTTP {}", resp.status());
        }

        Ok(())
    }

    fn map_language(language: Option<&str>) -> Option<String> {
        match language.unwrap_or("multi").trim().to_lowercase().as_str() {
            "multi" | "auto" | "" => None,
            lang => Some(lang.to_string()),
        }
    }

    fn parse_response(value: &serde_json::Value) -> WhisperResponse {
        let text = value
            .get("text")
            .and_then(|value| value.as_str())
            .unwrap_or_default()
            .trim()
            .to_string();

        WhisperResponse { text }
    }

    fn pcm_to_wav(pcm: &[u8], sample_rate: u32) -> Vec<u8> {
        let data_len = pcm.len() as u32;
        let mut wav = Vec::with_capacity(44 + pcm.len());
        wav.extend_from_slice(b"RIFF");
        wav.extend_from_slice(&(36 + data_len).to_le_bytes());
        wav.extend_from_slice(b"WAVE");
        wav.extend_from_slice(b"fmt ");
        wav.extend_from_slice(&16u32.to_le_bytes());
        wav.extend_from_slice(&1u16.to_le_bytes());
        wav.extend_from_slice(&1u16.to_le_bytes());
        wav.extend_from_slice(&sample_rate.to_le_bytes());
        wav.extend_from_slice(&(sample_rate * 2).to_le_bytes());
        wav.extend_from_slice(&2u16.to_le_bytes());
        wav.extend_from_slice(&16u16.to_le_bytes());
        wav.extend_from_slice(b"data");
        wav.extend_from_slice(&data_len.to_le_bytes());
        wav.extend_from_slice(pcm);
        wav
    }
}

impl Default for WhisperProvider {
    fn default() -> Self {
        Self::new()
    }
}

#[async_trait]
impl SttProvider for WhisperProvider {
    fn input_mode(&self) -> SttInputMode {
        SttInputMode::Buffered
    }

    async fn connect(&mut self, config: &SttConfig) -> Result<()> {
        if config.whisper_api_url.trim().is_empty() {
            anyhow::bail!("Whisper API URL is empty");
        }
        if config.whisper_model.trim().is_empty() {
            anyhow::bail!("Whisper model is empty");
        }

        self.config = Some(config.clone());
        self.audio.clear();
        tracing::info!(
            "Whisper local prepared (url={}, model={})",
            config.whisper_api_url,
            config.whisper_model
        );
        Ok(())
    }

    async fn send_audio(&mut self, chunk: &[u8]) -> Result<()> {
        self.audio.extend_from_slice(chunk);
        Ok(())
    }

    async fn recv_transcript(&mut self) -> Result<Option<TranscriptEvent>> {
        Ok(None)
    }

    async fn disconnect(&mut self) -> Result<Option<String>> {
        let config = self
            .config
            .clone()
            .ok_or_else(|| anyhow::anyhow!("Whisper provider is not connected"))?;
        if self.audio.is_empty() {
            return Ok(None);
        }

        let wav = Self::pcm_to_wav(&self.audio, config.sample_rate);
        let file_part = multipart::Part::bytes(wav)
            .file_name("opentypeless-session.wav")
            .mime_str("audio/wav")?;
        let mut form = multipart::Form::new()
            .part("file", file_part)
            .text("model", config.whisper_model)
            .text("response_format", "json");

        if let Some(language) = Self::map_language(config.language.as_deref()) {
            form = form.text("language", language);
        }

        let resp = self
            .client
            .post(config.whisper_api_url)
            .multipart(form)
            .timeout(std::time::Duration::from_secs(DEFAULT_TIMEOUT_SECS))
            .send()
            .await?;

        if !resp.status().is_success() {
            anyhow::bail!("Whisper API returned HTTP {}", resp.status());
        }

        let value = resp.json::<serde_json::Value>().await?;
        let parsed = Self::parse_response(&value);

        if parsed.text.is_empty() {
            Ok(None)
        } else {
            tracing::info!(text = %parsed.text, "Whisper final transcript");
            Ok(Some(parsed.text))
        }
    }

    fn name(&self) -> &str {
        "Whisper Local"
    }
}

#[cfg(test)]
mod tests {
    use super::WhisperProvider;
    use crate::stt::{SttConfig, SttInputMode, SttProvider};

    #[test]
    fn maps_multi_language_to_auto_detection() {
        assert_eq!(WhisperProvider::map_language(Some("multi")), None);
        assert_eq!(WhisperProvider::map_language(Some("auto")), None);
        assert_eq!(WhisperProvider::map_language(None), None);
        assert_eq!(
            WhisperProvider::map_language(Some("EN")),
            Some("en".to_string())
        );
    }

    #[test]
    fn parses_openai_text_response() {
        let parsed = WhisperProvider::parse_response(&serde_json::json!({
            "text": "hello world"
        }));

        assert_eq!(parsed.text, "hello world");
    }

    #[test]
    fn provider_is_buffered() {
        let provider = WhisperProvider::new();

        assert_eq!(provider.input_mode(), SttInputMode::Buffered);
    }

    #[test]
    fn encodes_pcm_as_wav() {
        let wav = WhisperProvider::pcm_to_wav(&[1, 0, 2, 0], 16000);

        assert_eq!(&wav[0..4], b"RIFF");
        assert_eq!(&wav[8..12], b"WAVE");
        assert_eq!(&wav[36..40], b"data");
        assert_eq!(&wav[40..44], &4u32.to_le_bytes());
    }

    #[test]
    fn default_config_contains_whisper_fields() {
        let config = SttConfig::default();

        assert_eq!(
            config.whisper_api_url,
            "http://127.0.0.1:8001/v1/audio/transcriptions"
        );
        assert_eq!(
            config.whisper_model,
            "Systran/faster-whisper-large-v3-turbo"
        );
    }
}
