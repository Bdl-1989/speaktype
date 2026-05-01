use anyhow::Result;
use async_trait::async_trait;
use reqwest::multipart;

use super::{SttConfig, SttInputMode, SttProvider, TranscriptEvent};

const DEFAULT_TIMEOUT_SECS: u64 = 120;
const TIMESTAMP_FIELD_NAMES: &[&str] = &[
    "timestamp",
    "timestamps",
    "time_stamp",
    "time_stamps",
    "sentences",
    "words",
    "sentence_info",
];

#[derive(Debug, Clone, PartialEq)]
struct FireRedAsr2sResponse {
    text: String,
    timestamp_fields: serde_json::Map<String, serde_json::Value>,
}

pub struct FireRedAsr2sProvider {
    client: reqwest::Client,
    config: Option<SttConfig>,
    audio: Vec<u8>,
}

impl FireRedAsr2sProvider {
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
            anyhow::bail!("FireRedASR2S API URL is empty");
        }

        let client = reqwest::Client::new();
        let resp = client
            .get(api_url)
            .timeout(std::time::Duration::from_secs(5))
            .send()
            .await?;

        if resp.status().is_server_error() {
            anyhow::bail!("FireRedASR2S API returned HTTP {}", resp.status());
        }

        Ok(())
    }

    fn map_language(language: Option<&str>) -> String {
        match language.unwrap_or("auto").trim().to_lowercase().as_str() {
            "multi" | "auto" | "" => "auto".to_string(),
            lang => lang.to_string(),
        }
    }

    fn parse_response(value: &serde_json::Value) -> FireRedAsr2sResponse {
        let object = value.as_object().cloned().unwrap_or_default();
        let text = value
            .get("text")
            .and_then(|value| value.as_str())
            .or_else(|| {
                value
                    .get("result")
                    .and_then(|result| result.get("text"))
                    .and_then(|value| value.as_str())
            })
            .map(str::trim)
            .filter(|text| !text.is_empty())
            .map(ToString::to_string)
            .unwrap_or_else(|| Self::text_from_sentences(value));

        let mut timestamp_fields = serde_json::Map::new();
        for key in TIMESTAMP_FIELD_NAMES {
            if let Some(value) = object.get(*key) {
                timestamp_fields.insert((*key).to_string(), value.clone());
            }
        }

        if let Some(result) = value.get("result").and_then(|result| result.as_object()) {
            for key in TIMESTAMP_FIELD_NAMES {
                if let Some(value) = result.get(*key) {
                    timestamp_fields.insert(format!("result.{key}"), value.clone());
                }
            }
        }

        FireRedAsr2sResponse {
            text,
            timestamp_fields,
        }
    }

    fn text_from_sentences(value: &serde_json::Value) -> String {
        value
            .get("sentences")
            .or_else(|| {
                value
                    .get("result")
                    .and_then(|result| result.get("sentences"))
            })
            .and_then(|sentences| sentences.as_array())
            .map(|sentences| {
                sentences
                    .iter()
                    .filter_map(|sentence| sentence.get("text").and_then(|text| text.as_str()))
                    .map(str::trim)
                    .filter(|text| !text.is_empty())
                    .collect::<Vec<_>>()
                    .join("")
            })
            .unwrap_or_default()
    }

    fn log_timestamp_fields(response: &FireRedAsr2sResponse) {
        if response.timestamp_fields.is_empty() {
            return;
        }

        let field_names = response
            .timestamp_fields
            .keys()
            .cloned()
            .collect::<Vec<_>>();
        tracing::info!(
            text = %response.text,
            timestamp_field_names = ?field_names,
            timestamp_fields = %serde_json::Value::Object(response.timestamp_fields.clone()),
            "FireRedASR2S timestamp fields"
        );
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

impl Default for FireRedAsr2sProvider {
    fn default() -> Self {
        Self::new()
    }
}

#[async_trait]
impl SttProvider for FireRedAsr2sProvider {
    fn input_mode(&self) -> SttInputMode {
        SttInputMode::Buffered
    }

    async fn connect(&mut self, config: &SttConfig) -> Result<()> {
        if config.fireredasr2s_api_url.trim().is_empty() {
            anyhow::bail!("FireRedASR2S API URL is empty");
        }
        if config.fireredasr2s_model.trim().is_empty() {
            anyhow::bail!("FireRedASR2S model is empty");
        }

        self.config = Some(config.clone());
        self.audio.clear();
        tracing::info!(
            "FireRedASR2S local timestamp prepared (url={}, model={})",
            config.fireredasr2s_api_url,
            config.fireredasr2s_model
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
            .ok_or_else(|| anyhow::anyhow!("FireRedASR2S provider is not connected"))?;
        if self.audio.is_empty() {
            return Ok(None);
        }

        let wav = Self::pcm_to_wav(&self.audio, config.sample_rate);
        let lang = Self::map_language(config.language.as_deref());
        let file_part = multipart::Part::bytes(wav)
            .file_name("opentypeless-session.wav")
            .mime_str("audio/wav")?;
        let form = multipart::Form::new()
            .part("file", file_part)
            .text("language", lang)
            .text("model", config.fireredasr2s_model)
            .text(
                "return_timestamp",
                config.fireredasr2s_return_timestamp.to_string(),
            );

        let resp = self
            .client
            .post(config.fireredasr2s_api_url)
            .multipart(form)
            .timeout(std::time::Duration::from_secs(DEFAULT_TIMEOUT_SECS))
            .send()
            .await?;

        if !resp.status().is_success() {
            anyhow::bail!("FireRedASR2S API returned HTTP {}", resp.status());
        }

        let value = resp.json::<serde_json::Value>().await?;
        let parsed = Self::parse_response(&value);
        Self::log_timestamp_fields(&parsed);

        if parsed.text.is_empty() {
            Ok(None)
        } else {
            tracing::info!(text = %parsed.text, "FireRedASR2S final transcript");
            Ok(Some(parsed.text))
        }
    }

    fn name(&self) -> &str {
        "FireRedASR2S Local Timestamp"
    }
}

#[cfg(test)]
mod tests {
    use super::FireRedAsr2sProvider;
    use crate::stt::{SttConfig, SttInputMode, SttProvider};

    #[test]
    fn maps_multi_language_to_auto() {
        assert_eq!(FireRedAsr2sProvider::map_language(Some("multi")), "auto");
        assert_eq!(FireRedAsr2sProvider::map_language(Some("auto")), "auto");
        assert_eq!(FireRedAsr2sProvider::map_language(None), "auto");
        assert_eq!(FireRedAsr2sProvider::map_language(Some("ZH")), "zh");
    }

    #[test]
    fn parses_top_level_text_response() {
        let parsed = FireRedAsr2sProvider::parse_response(&serde_json::json!({
            "text": "hello world",
            "words": [{"text": "hello", "start_ms": 0, "end_ms": 500}]
        }));

        assert_eq!(parsed.text, "hello world");
        assert!(parsed.timestamp_fields.contains_key("words"));
    }

    #[test]
    fn parses_result_text_response() {
        let parsed = FireRedAsr2sProvider::parse_response(&serde_json::json!({
            "result": {
                "text": "result text",
                "sentences": [{"text": "result text", "start_ms": 0, "end_ms": 500}]
            }
        }));

        assert_eq!(parsed.text, "result text");
        assert!(parsed.timestamp_fields.contains_key("result.sentences"));
    }

    #[test]
    fn parses_sentences_when_text_is_absent() {
        let parsed = FireRedAsr2sProvider::parse_response(&serde_json::json!({
            "sentences": [
                {"text": "你好", "start_ms": 0, "end_ms": 300},
                {"text": "世界", "start_ms": 300, "end_ms": 600}
            ]
        }));

        assert_eq!(parsed.text, "你好世界");
        assert!(parsed.timestamp_fields.contains_key("sentences"));
    }

    #[test]
    fn provider_is_buffered() {
        let provider = FireRedAsr2sProvider::new();

        assert_eq!(provider.input_mode(), SttInputMode::Buffered);
    }

    #[test]
    fn encodes_pcm_as_wav() {
        let wav = FireRedAsr2sProvider::pcm_to_wav(&[1, 0, 2, 0], 16000);

        assert_eq!(&wav[0..4], b"RIFF");
        assert_eq!(&wav[8..12], b"WAVE");
        assert_eq!(&wav[36..40], b"data");
        assert_eq!(&wav[40..44], &4u32.to_le_bytes());
    }

    #[test]
    fn default_config_contains_fireredasr2s_fields() {
        let config = SttConfig::default();

        assert_eq!(
            config.fireredasr2s_api_url,
            "http://127.0.0.1:50001/api/v1/asr"
        );
        assert_eq!(config.fireredasr2s_model, "aed");
        assert!(config.fireredasr2s_return_timestamp);
    }
}
