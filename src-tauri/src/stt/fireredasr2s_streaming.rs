use anyhow::Result;
use async_trait::async_trait;
use futures_util::{SinkExt, StreamExt};
use serde_json::json;
use tokio_tungstenite::{connect_async, tungstenite::Message};

use super::{SttConfig, SttProvider, TranscriptEvent};

type WsStream =
    tokio_tungstenite::WebSocketStream<tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>>;

const FINAL_RESPONSE_TIMEOUT_MS: u64 = 10_000;

#[derive(Debug, Clone, PartialEq)]
enum FireRedAsr2sStreamingEvent {
    SpeechStart,
    SpeechEnd,
    Partial(String),
    Final(String),
    Error(String),
    None,
}

pub struct FireRedAsr2sStreamingProvider {
    ws: Option<WsStream>,
    final_text: Option<String>,
    emitted_final_text: Option<String>,
}

impl FireRedAsr2sStreamingProvider {
    pub fn new() -> Self {
        Self {
            ws: None,
            final_text: None,
            emitted_final_text: None,
        }
    }

    pub async fn probe(ws_url: &str, model: &str) -> Result<()> {
        let config = SttConfig {
            fireredasr2s_streaming_ws_url: ws_url.to_string(),
            fireredasr2s_streaming_model: model.to_string(),
            ..SttConfig::default()
        };
        let mut provider = Self::new();
        provider.connect(&config).await?;
        if let Some(ws) = provider.ws.as_mut() {
            let _ = ws.close(None).await;
        }
        provider.ws = None;
        Ok(())
    }

    fn build_init_message(config: &SttConfig) -> serde_json::Value {
        json!({
            "sample_rate": config.sample_rate,
            "model": config.fireredasr2s_streaming_model,
            "return_timestamp": config.fireredasr2s_return_timestamp,
        })
    }

    fn build_end_message() -> serde_json::Value {
        json!({ "type": "end" })
    }

    fn parse_server_message(text: &str) -> FireRedAsr2sStreamingEvent {
        let value = match serde_json::from_str::<serde_json::Value>(text) {
            Ok(value) => value,
            Err(_) => return FireRedAsr2sStreamingEvent::Error(text.to_string()),
        };

        let event_type = value
            .get("type")
            .and_then(|v| v.as_str())
            .unwrap_or_default();
        match event_type {
            "speech_start" => FireRedAsr2sStreamingEvent::SpeechStart,
            "speech_end" => FireRedAsr2sStreamingEvent::SpeechEnd,
            "partial" => {
                let text = value
                    .get("text")
                    .and_then(|v| v.as_str())
                    .unwrap_or_default()
                    .trim()
                    .to_string();
                if text.is_empty() {
                    FireRedAsr2sStreamingEvent::None
                } else {
                    FireRedAsr2sStreamingEvent::Partial(text)
                }
            }
            "final" => {
                Self::log_timestamp_fields(&value);
                let text = value
                    .get("text")
                    .and_then(|v| v.as_str())
                    .unwrap_or_default()
                    .trim()
                    .to_string();
                if text.is_empty() {
                    FireRedAsr2sStreamingEvent::None
                } else {
                    FireRedAsr2sStreamingEvent::Final(text)
                }
            }
            "error" => {
                let message = value
                    .get("message")
                    .and_then(|v| v.as_str())
                    .unwrap_or("FireRedASR2S streaming error")
                    .to_string();
                FireRedAsr2sStreamingEvent::Error(message)
            }
            _ => FireRedAsr2sStreamingEvent::None,
        }
    }

    fn log_timestamp_fields(value: &serde_json::Value) {
        let Some(object) = value.as_object() else {
            return;
        };
        let mut fields = serde_json::Map::new();
        for key in [
            "timestamp",
            "timestamps",
            "sentences",
            "words",
            "sentence_info",
        ] {
            if let Some(value) = object.get(key) {
                fields.insert(key.to_string(), value.clone());
            }
        }
        if fields.is_empty() {
            return;
        }

        let field_names = fields.keys().cloned().collect::<Vec<_>>();
        tracing::info!(
            timestamp_field_names = ?field_names,
            timestamp_fields = %serde_json::Value::Object(fields),
            "FireRedASR2S streaming timestamp fields"
        );
    }

    async fn recv_event(&mut self) -> Result<Option<FireRedAsr2sStreamingEvent>> {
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
            Some(Err(e)) => Ok(Some(FireRedAsr2sStreamingEvent::Error(e.to_string()))),
            _ => Ok(Some(FireRedAsr2sStreamingEvent::None)),
        }
    }
}

impl Default for FireRedAsr2sStreamingProvider {
    fn default() -> Self {
        Self::new()
    }
}

#[async_trait]
impl SttProvider for FireRedAsr2sStreamingProvider {
    async fn connect(&mut self, config: &SttConfig) -> Result<()> {
        if config.fireredasr2s_streaming_ws_url.trim().is_empty() {
            anyhow::bail!("FireRedASR2S streaming WebSocket URL is empty");
        }
        if config.fireredasr2s_streaming_model.trim().is_empty() {
            anyhow::bail!("FireRedASR2S streaming model is empty");
        }

        let (mut ws, _) = connect_async(config.fireredasr2s_streaming_ws_url.as_str()).await?;
        ws.send(Message::Text(Self::build_init_message(config).to_string()))
            .await?;

        self.ws = Some(ws);
        self.final_text = None;
        self.emitted_final_text = None;
        tracing::info!(
            "FireRedASR2S streaming connected (url={}, model={})",
            config.fireredasr2s_streaming_ws_url,
            config.fireredasr2s_streaming_model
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
            Some(FireRedAsr2sStreamingEvent::SpeechStart) => {
                Ok(Some(TranscriptEvent::SpeechStarted))
            }
            Some(FireRedAsr2sStreamingEvent::SpeechEnd) => Ok(Some(TranscriptEvent::SpeechEnded)),
            Some(FireRedAsr2sStreamingEvent::Partial(text)) => {
                Ok(Some(TranscriptEvent::Partial { text }))
            }
            Some(FireRedAsr2sStreamingEvent::Final(text)) => {
                self.final_text = Some(text.clone());
                self.emitted_final_text = Some(text.clone());
                Ok(Some(TranscriptEvent::Final {
                    text,
                    confidence: 1.0,
                }))
            }
            Some(FireRedAsr2sStreamingEvent::Error(message)) => {
                Ok(Some(TranscriptEvent::Error { message }))
            }
            _ => Ok(None),
        }
    }

    async fn disconnect(&mut self) -> Result<Option<String>> {
        if let Some(ws) = self.ws.as_mut() {
            let _ = ws
                .send(Message::Text(Self::build_end_message().to_string()))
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
                            Some(FireRedAsr2sStreamingEvent::Final(text)) => {
                                self.final_text = Some(text);
                                break;
                            }
                            Some(FireRedAsr2sStreamingEvent::Error(message)) => {
                                anyhow::bail!("FireRedASR2S streaming error: {message}");
                            }
                            Some(FireRedAsr2sStreamingEvent::SpeechStart)
                            | Some(FireRedAsr2sStreamingEvent::SpeechEnd)
                            | Some(FireRedAsr2sStreamingEvent::Partial(_))
                            | Some(FireRedAsr2sStreamingEvent::None) => {}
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
        "FireRedASR2S Streaming"
    }
}

#[cfg(test)]
mod tests {
    use super::{FireRedAsr2sStreamingEvent, FireRedAsr2sStreamingProvider};
    use crate::stt::SttConfig;

    #[test]
    fn builds_init_message() {
        let config = SttConfig {
            fireredasr2s_streaming_model: "aed".to_string(),
            fireredasr2s_return_timestamp: true,
            sample_rate: 16000,
            ..SttConfig::default()
        };

        let value = FireRedAsr2sStreamingProvider::build_init_message(&config);

        assert_eq!(value["sample_rate"], 16000);
        assert_eq!(value["model"], "aed");
        assert_eq!(value["return_timestamp"], true);
    }

    #[test]
    fn builds_end_message() {
        let value = FireRedAsr2sStreamingProvider::build_end_message();

        assert_eq!(value["type"], "end");
    }

    #[test]
    fn parses_streaming_events() {
        assert_eq!(
            FireRedAsr2sStreamingProvider::parse_server_message(r#"{"type":"speech_start"}"#),
            FireRedAsr2sStreamingEvent::SpeechStart
        );
        assert_eq!(
            FireRedAsr2sStreamingProvider::parse_server_message(
                r#"{"type":"partial","text":"hello"}"#
            ),
            FireRedAsr2sStreamingEvent::Partial("hello".to_string())
        );
        assert_eq!(
            FireRedAsr2sStreamingProvider::parse_server_message(
                r#"{"type":"final","text":"done","words":[{"text":"done"}]}"#
            ),
            FireRedAsr2sStreamingEvent::Final("done".to_string())
        );
        assert_eq!(
            FireRedAsr2sStreamingProvider::parse_server_message(
                r#"{"type":"error","message":"bad"}"#
            ),
            FireRedAsr2sStreamingEvent::Error("bad".to_string())
        );
    }

    #[test]
    fn ignores_empty_and_unknown_events() {
        assert_eq!(
            FireRedAsr2sStreamingProvider::parse_server_message(r#"{"type":"unknown"}"#),
            FireRedAsr2sStreamingEvent::None
        );
        assert_eq!(
            FireRedAsr2sStreamingProvider::parse_server_message(r#"{"type":"final","text":" "}"#),
            FireRedAsr2sStreamingEvent::None
        );
    }
}
