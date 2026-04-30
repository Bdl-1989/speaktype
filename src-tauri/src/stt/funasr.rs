use anyhow::Result;
use async_trait::async_trait;
use futures_util::{SinkExt, StreamExt};
use serde_json::json;
use std::collections::{BTreeMap, BTreeSet};
use tokio_tungstenite::{connect_async, tungstenite::Message};

use super::{SttConfig, SttProvider, TranscriptEvent};

type WsStream =
    tokio_tungstenite::WebSocketStream<tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>>;

const FINAL_RESPONSE_TIMEOUT_MS: u64 = 1500;
const HOTWORD_WEIGHT: i32 = 20;

#[derive(Debug, Clone, PartialEq)]
enum FunasrEvent {
    Partial(String),
    Final(String),
    Error(String),
    None,
}

pub struct FunasrProvider {
    ws: Option<WsStream>,
    final_text: Option<String>,
    emitted_final_text: Option<String>,
    config: Option<SttConfig>,
}

impl FunasrProvider {
    pub fn new() -> Self {
        Self {
            ws: None,
            final_text: None,
            emitted_final_text: None,
            config: None,
        }
    }

    pub async fn probe(
        ws_url: &str,
        mode: &str,
        use_itn: bool,
        chunk_size: [i32; 3],
    ) -> Result<()> {
        let config = SttConfig {
            funasr_ws_url: ws_url.to_string(),
            funasr_mode: mode.to_string(),
            funasr_use_itn: use_itn,
            funasr_chunk_size: chunk_size,
            ..SttConfig::default()
        };
        let mut provider = Self::new();
        provider.connect(&config).await?;
        let _ = provider.disconnect().await?;
        Ok(())
    }

    fn build_init_message(config: &SttConfig) -> serde_json::Value {
        let mut message = json!({
            "mode": config.funasr_mode,
            "wav_name": "opentypeless-session",
            "is_speaking": true,
            "wav_format": "pcm",
            "audio_fs": config.sample_rate,
            "chunk_size": config.funasr_chunk_size,
            "itn": config.funasr_use_itn,
        });

        if let Some(hotwords) = Self::build_hotwords_payload(&config.hotwords) {
            message["hotwords"] = serde_json::Value::String(hotwords);
        }

        message
    }

    fn build_hotwords_payload(hotwords: &[String]) -> Option<String> {
        let mut seen = BTreeSet::new();
        let mut weighted = BTreeMap::new();

        for word in hotwords.iter().map(|word| word.trim()).filter(|word| !word.is_empty()) {
            if seen.insert(word.to_string()) {
                weighted.insert(word.to_string(), HOTWORD_WEIGHT);
            }
        }

        if weighted.is_empty() {
            None
        } else {
            serde_json::to_string(&weighted).ok()
        }
    }

    fn parse_server_message(text: &str) -> FunasrEvent {
        let value = match serde_json::from_str::<serde_json::Value>(text) {
            Ok(value) => value,
            Err(_) => return FunasrEvent::Error(text.to_string()),
        };

        if let Some(error) = value
            .get("error")
            .and_then(|v| v.as_str())
            .or_else(|| value.get("message").and_then(|v| v.as_str()))
        {
            if !error.trim().is_empty() && value.get("text").is_none() {
                return FunasrEvent::Error(error.to_string());
            }
        }

        let transcript = value
            .get("text")
            .and_then(|v| v.as_str())
            .unwrap_or_default()
            .trim()
            .to_string();
        if transcript.is_empty() {
            return FunasrEvent::None;
        }

        let mode = value
            .get("mode")
            .and_then(|v| v.as_str())
            .unwrap_or_default();
        let is_final = value
            .get("is_final")
            .and_then(|v| v.as_bool())
            .unwrap_or(false);

        if mode == "2pass-offline" || mode == "offline" || is_final {
            FunasrEvent::Final(transcript)
        } else {
            FunasrEvent::Partial(transcript)
        }
    }

    async fn recv_event(&mut self) -> Result<Option<FunasrEvent>> {
        let ws = match &mut self.ws {
            Some(ws) => ws,
            None => return Ok(None),
        };

        match ws.next().await {
            Some(Ok(Message::Text(text))) => Ok(Some(Self::parse_server_message(&text))),
            Some(Ok(Message::Binary(data))) => {
                let text = String::from_utf8_lossy(&data).to_string();
                Ok(Some(Self::parse_server_message(&text)))
            }
            Some(Ok(Message::Close(_))) | None => Ok(None),
            Some(Err(e)) => Ok(Some(FunasrEvent::Error(e.to_string()))),
            _ => Ok(Some(FunasrEvent::None)),
        }
    }
}

impl Default for FunasrProvider {
    fn default() -> Self {
        Self::new()
    }
}

#[async_trait]
impl SttProvider for FunasrProvider {
    async fn connect(&mut self, config: &SttConfig) -> Result<()> {
        if config.funasr_ws_url.trim().is_empty() {
            anyhow::bail!("FunASR WebSocket URL is empty");
        }

        let (mut ws, _) = connect_async(config.funasr_ws_url.as_str()).await?;
        ws.send(Message::Text(Self::build_init_message(config).to_string()))
            .await?;

        self.ws = Some(ws);
        self.final_text = None;
        self.emitted_final_text = None;
        self.config = Some(config.clone());
        tracing::info!(
            "FunASR local streaming connected (url={}, mode={})",
            config.funasr_ws_url,
            config.funasr_mode
        );
        Ok(())
    }

    async fn send_audio(&mut self, chunk: &[u8]) -> Result<()> {
        if chunk.is_empty() {
            return Ok(());
        }
        if let Some(ws) = &mut self.ws {
            ws.send(Message::Binary(chunk.to_vec())).await?;
        }
        Ok(())
    }

    async fn recv_transcript(&mut self) -> Result<Option<TranscriptEvent>> {
        match self.recv_event().await? {
            Some(FunasrEvent::Partial(text)) => Ok(Some(TranscriptEvent::Partial { text })),
            Some(FunasrEvent::Final(text)) => {
                self.final_text = Some(text.clone());
                self.emitted_final_text = Some(text.clone());
                Ok(Some(TranscriptEvent::Final {
                    text,
                    confidence: 1.0,
                }))
            }
            Some(FunasrEvent::Error(message)) => Ok(Some(TranscriptEvent::Error { message })),
            _ => Ok(None),
        }
    }

    async fn disconnect(&mut self) -> Result<Option<String>> {
        if let Some(ws) = self.ws.as_mut() {
            let _ = ws
                .send(Message::Text(json!({ "is_speaking": false }).to_string()))
                .await;
        }

        if self.ws.is_some() {
            let deadline = tokio::time::Instant::now()
                + std::time::Duration::from_millis(FINAL_RESPONSE_TIMEOUT_MS);
            loop {
                let timeout = tokio::time::sleep_until(deadline);
                tokio::pin!(timeout);
                tokio::select! {
                    _ = &mut timeout => break,
                    event = self.recv_event() => {
                        match event? {
                            Some(FunasrEvent::Final(text)) => {
                                self.final_text = Some(text);
                                break;
                            }
                            Some(FunasrEvent::Partial(text)) => {
                                if self.final_text.is_none() {
                                    self.final_text = Some(text);
                                }
                            }
                            Some(FunasrEvent::Error(message)) => anyhow::bail!("FunASR error: {message}"),
                            Some(FunasrEvent::None) => {}
                            None => break,
                        }
                    }
                }
            }
        }

        if let Some(ws) = self.ws.as_mut() {
            let _ = ws.close(None).await;
        }
        self.ws = None;

        let final_text = self.final_text.take();
        if final_text.as_deref() == self.emitted_final_text.as_deref() {
            Ok(None)
        } else {
            Ok(final_text)
        }
    }

    fn name(&self) -> &str {
        "FunASR Local"
    }
}

#[cfg(test)]
mod tests {
    use super::{FunasrEvent, FunasrProvider};
    use crate::stt::SttConfig;

    #[test]
    fn builds_init_message() {
        let config = SttConfig {
            provider: "funasr_local".to_string(),
            funasr_ws_url: "ws://127.0.0.1:10096".to_string(),
            funasr_mode: "2pass".to_string(),
            funasr_use_itn: true,
            funasr_chunk_size: [5, 10, 5],
            ..SttConfig::default()
        };
        let value = FunasrProvider::build_init_message(&config);
        assert_eq!(value["mode"], "2pass");
        assert_eq!(value["audio_fs"], 16000);
        assert_eq!(value["chunk_size"][0], 5);
        assert_eq!(value["itn"], true);
        assert!(value.get("hotwords").is_none());
    }

    #[test]
    fn builds_init_message_with_hotwords() {
        let config = SttConfig {
            provider: "funasr_local".to_string(),
            hotwords: vec!["OpenTypeless".to_string(), "Kubernetes".to_string()],
            ..SttConfig::default()
        };
        let value = FunasrProvider::build_init_message(&config);
        let hotwords = value["hotwords"].as_str().unwrap();
        let parsed: serde_json::Value = serde_json::from_str(hotwords).unwrap();

        assert_eq!(parsed["OpenTypeless"], 20);
        assert_eq!(parsed["Kubernetes"], 20);
    }

    #[test]
    fn builds_init_message_filters_blank_and_duplicate_hotwords() {
        let config = SttConfig {
            provider: "funasr_local".to_string(),
            hotwords: vec![
                " OpenTypeless ".to_string(),
                "".to_string(),
                "OpenTypeless".to_string(),
                "   ".to_string(),
                "Kubernetes".to_string(),
            ],
            ..SttConfig::default()
        };
        let value = FunasrProvider::build_init_message(&config);
        let hotwords = value["hotwords"].as_str().unwrap();
        let parsed: serde_json::Map<String, serde_json::Value> =
            serde_json::from_str(hotwords).unwrap();

        assert_eq!(parsed.len(), 2);
        assert_eq!(parsed["OpenTypeless"], 20);
        assert_eq!(parsed["Kubernetes"], 20);
    }

    #[test]
    fn parses_2pass_online_as_partial() {
        let event = FunasrProvider::parse_server_message(
            r#"{"mode":"2pass-online","text":"hello","is_final":false}"#,
        );
        assert_eq!(event, FunasrEvent::Partial("hello".to_string()));
    }

    #[test]
    fn parses_2pass_offline_as_final() {
        let event = FunasrProvider::parse_server_message(
            r#"{"mode":"2pass-offline","text":"hello world"}"#,
        );
        assert_eq!(event, FunasrEvent::Final("hello world".to_string()));
    }

    #[test]
    fn parses_is_final_as_final() {
        let event = FunasrProvider::parse_server_message(
            r#"{"mode":"online","text":"done","is_final":true}"#,
        );
        assert_eq!(event, FunasrEvent::Final("done".to_string()));
    }
}
