use anyhow::Result;
use async_trait::async_trait;
use reqwest::multipart;

use super::{SttConfig, SttInputMode, SttProvider, TranscriptEvent};

const DEFAULT_TIMEOUT_SECS: u64 = 60;

#[derive(Debug, Clone, PartialEq)]
struct SenseVoiceResponse {
    text: String,
    timestamp_fields: serde_json::Map<String, serde_json::Value>,
}

pub struct SenseVoiceProvider {
    client: reqwest::Client,
    config: Option<SttConfig>,
    audio: Vec<u8>,
}

impl SenseVoiceProvider {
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
            anyhow::bail!("SenseVoice API URL is empty");
        }

        let client = reqwest::Client::new();
        let resp = client
            .get(api_url)
            .timeout(std::time::Duration::from_secs(5))
            .send()
            .await?;

        if resp.status().is_server_error() {
            anyhow::bail!("SenseVoice API returned HTTP {}", resp.status());
        }

        Ok(())
    }

    fn map_language(language: Option<&str>) -> String {
        match language.unwrap_or("auto").trim().to_lowercase().as_str() {
            "zh" | "en" | "ja" | "ko" => language.unwrap().trim().to_lowercase(),
            "multi" | "auto" | "" => "auto".to_string(),
            _ => "auto".to_string(),
        }
    }

    fn parse_response(value: &serde_json::Value) -> SenseVoiceResponse {
        let object = value
            .get("result")
            .and_then(|result| result.as_array())
            .and_then(|items| items.first())
            .and_then(|item| item.as_object())
            .cloned()
            .or_else(|| {
                value
                    .as_array()
                    .and_then(|items| items.first())
                    .and_then(|item| item.as_object())
                    .cloned()
            })
            .or_else(|| value.as_object().cloned())
            .unwrap_or_default();

        let text = ["text", "clean_text", "raw_text"]
            .iter()
            .filter_map(|key| object.get(*key).and_then(|value| value.as_str()))
            .map(str::trim)
            .find(|text| !text.is_empty())
            .unwrap_or_default()
            .to_string();
        let text = Self::strip_leading_control_tokens(&text);

        let mut timestamp_fields = serde_json::Map::new();
        for key in [
            "timestamp",
            "timestamps",
            "time_stamp",
            "time_stamps",
            "stamp_sents",
            "stamp_words",
            "sentence_info",
        ] {
            if let Some(value) = object.get(key) {
                timestamp_fields.insert(key.to_string(), value.clone());
            }
        }

        SenseVoiceResponse {
            text,
            timestamp_fields,
        }
    }

    fn strip_leading_control_tokens(text: &str) -> String {
        let mut rest = text.trim_start();

        loop {
            let Some(after_open) = rest.strip_prefix("<|") else {
                break;
            };
            let Some(end_index) = after_open.find("|>") else {
                break;
            };
            rest = after_open[end_index + 2..].trim_start();
        }

        rest.to_string()
    }

    fn log_timestamp_fields(response: &SenseVoiceResponse) {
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
            "SenseVoice timestamp fields"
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

impl Default for SenseVoiceProvider {
    fn default() -> Self {
        Self::new()
    }
}

#[async_trait]
impl SttProvider for SenseVoiceProvider {
    fn input_mode(&self) -> SttInputMode {
        SttInputMode::Buffered
    }

    async fn connect(&mut self, config: &SttConfig) -> Result<()> {
        if config.sensevoice_api_url.trim().is_empty() {
            anyhow::bail!("SenseVoice API URL is empty");
        }

        self.config = Some(config.clone());
        self.audio.clear();
        tracing::info!(
            "SenseVoice local timestamp prepared (url={})",
            config.sensevoice_api_url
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
            .ok_or_else(|| anyhow::anyhow!("SenseVoice provider is not connected"))?;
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
            .text("lang", lang)
            .text("use_itn", config.sensevoice_use_itn.to_string())
            .text(
                "output_timestamp",
                config.sensevoice_output_timestamp.to_string(),
            );

        let resp = self
            .client
            .post(config.sensevoice_api_url)
            .multipart(form)
            .timeout(std::time::Duration::from_secs(DEFAULT_TIMEOUT_SECS))
            .send()
            .await?;

        if !resp.status().is_success() {
            anyhow::bail!("SenseVoice API returned HTTP {}", resp.status());
        }

        let value = resp.json::<serde_json::Value>().await?;
        let parsed = Self::parse_response(&value);
        Self::log_timestamp_fields(&parsed);

        if parsed.text.is_empty() {
            Ok(None)
        } else {
            tracing::info!(text = %parsed.text, "SenseVoice final transcript");
            Ok(Some(parsed.text))
        }
    }

    fn name(&self) -> &str {
        "SenseVoice Local Timestamp"
    }
}

#[cfg(test)]
mod tests {
    use super::SenseVoiceProvider;
    use crate::stt::{SttConfig, SttInputMode, SttProvider};

    #[test]
    fn maps_languages_to_sensevoice_values() {
        assert_eq!(SenseVoiceProvider::map_language(Some("multi")), "auto");
        assert_eq!(SenseVoiceProvider::map_language(Some("zh")), "zh");
        assert_eq!(SenseVoiceProvider::map_language(Some("EN")), "en");
        assert_eq!(SenseVoiceProvider::map_language(Some("fr")), "auto");
        assert_eq!(SenseVoiceProvider::map_language(None), "auto");
    }

    #[test]
    fn parses_text_and_timestamp_fields() {
        let parsed = SenseVoiceProvider::parse_response(&serde_json::json!({
            "text": "hello",
            "timestamp": [[0, 100]],
            "ignored": true
        }));

        assert_eq!(parsed.text, "hello");
        assert_eq!(parsed.timestamp_fields.len(), 1);
        assert!(parsed.timestamp_fields.contains_key("timestamp"));
    }

    #[test]
    fn strips_leading_control_tokens_from_text() {
        let parsed = SenseVoiceProvider::parse_response(&serde_json::json!({
            "text": "<|zh|><|NEUTRAL|><|Speech|><|withitn|>你好你好，hello hello。",
            "timestamp": [[0, 100]],
        }));

        assert_eq!(parsed.text, "你好你好，hello hello。");
    }

    #[test]
    fn keeps_control_token_like_text_after_speech_starts() {
        let parsed = SenseVoiceProvider::parse_response(&serde_json::json!({
            "text": "说出 <|zh|> 这个字符串",
        }));

        assert_eq!(parsed.text, "说出 <|zh|> 这个字符串");
    }

    #[test]
    fn parses_official_result_array_shape() {
        let parsed = SenseVoiceProvider::parse_response(&serde_json::json!({
            "result": [{
                "clean_text": "你好",
                "timestamp": [[0, 200]]
            }]
        }));

        assert_eq!(parsed.text, "你好");
        assert!(parsed.timestamp_fields.contains_key("timestamp"));
    }

    #[test]
    fn parses_top_level_array_shape() {
        let parsed = SenseVoiceProvider::parse_response(&serde_json::json!([{
            "text": "array text",
            "timestamp": [[0, 200]]
        }]));

        assert_eq!(parsed.text, "array text");
        assert!(parsed.timestamp_fields.contains_key("timestamp"));
    }

    #[test]
    fn provider_is_buffered() {
        let provider = SenseVoiceProvider::new();

        assert_eq!(provider.input_mode(), SttInputMode::Buffered);
    }

    #[test]
    fn encodes_pcm_as_wav() {
        let wav = SenseVoiceProvider::pcm_to_wav(&[1, 0, 2, 0], 16000);

        assert_eq!(&wav[0..4], b"RIFF");
        assert_eq!(&wav[8..12], b"WAVE");
        assert_eq!(&wav[36..40], b"data");
        assert_eq!(&wav[40..44], &4u32.to_le_bytes());
    }

    #[test]
    fn default_config_contains_sensevoice_fields() {
        let config = SttConfig::default();

        assert_eq!(
            config.sensevoice_api_url,
            "http://127.0.0.1:50000/api/v1/asr"
        );
        assert!(config.sensevoice_use_itn);
        assert!(config.sensevoice_output_timestamp);
    }
}
