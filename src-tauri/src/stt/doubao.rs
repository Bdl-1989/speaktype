use anyhow::Result;
use async_trait::async_trait;
use flate2::{read::GzDecoder, write::GzEncoder, Compression};
use futures_util::{SinkExt, StreamExt};
use serde_json::json;
use std::io::{Read, Write};
use tokio_tungstenite::{connect_async, tungstenite::Message};
use uuid::Uuid;

use super::{SttConfig, SttProvider, TranscriptEvent};

type WsStream =
    tokio_tungstenite::WebSocketStream<tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>>;

const DOUBAO_WS_URL: &str = "wss://openspeech.bytedance.com/api/v3/sauc/bigmodel";
const DOUBAO_RESOURCE_ID: &str = "volc.bigasr.sauc.duration";

const PROTOCOL_VERSION: u8 = 0x1;
const HEADER_SIZE_WORDS: u8 = 0x1;
const FULL_CLIENT_REQUEST: u8 = 0x1;
const AUDIO_ONLY_REQUEST: u8 = 0x2;
const FULL_SERVER_RESPONSE: u8 = 0x9;
const SERVER_ERROR_RESPONSE: u8 = 0xF;
const POS_SEQUENCE: u8 = 0x1;
const NEG_SEQUENCE: u8 = 0x2;
const JSON_SERIALIZATION: u8 = 0x1;
const NO_SERIALIZATION: u8 = 0x0;
const GZIP_COMPRESSION: u8 = 0x1;
const FINAL_RESPONSE_SETTLE_MS: u64 = 3500;
const FINAL_RESPONSE_GRACE_MS: u64 = 3000;
const FINAL_RESPONSE_TIMEOUT_SECS: u64 = 30;

enum ParsedResponse {
    Partial(String),
    Final(String),
    Error(String),
}

pub struct DoubaoProvider {
    ws: Option<WsStream>,
    next_sequence: i32,
    final_text: Option<String>,
}

impl DoubaoProvider {
    fn merge_final_candidate(current: Option<&str>, candidate: &str) -> String {
        let candidate = candidate.trim();
        if candidate.is_empty() {
            return current.unwrap_or_default().trim().to_string();
        }

        let current = current.unwrap_or_default().trim();
        if current.is_empty() {
            return candidate.to_string();
        }

        if candidate == current {
            return candidate.to_string();
        }

        if candidate.starts_with(current) {
            return candidate.to_string();
        }

        if current.starts_with(candidate) {
            return current.to_string();
        }

        if candidate.chars().count() >= current.chars().count() {
            candidate.to_string()
        } else {
            current.to_string()
        }
    }

    pub fn new() -> Self {
        Self {
            ws: None,
            next_sequence: 2,
            final_text: None,
        }
    }

    pub fn with_client(_client: reqwest::Client) -> Self {
        Self::new()
    }

    pub async fn probe(app_id: &str, access_token: &str) -> Result<()> {
        let config = SttConfig {
            app_id: app_id.to_string(),
            access_token: access_token.to_string(),
            language: None,
            smart_format: true,
            sample_rate: 16000,
        };
        let mut provider = Self::new();
        provider.connect(&config).await?;
        let _ = provider.disconnect().await?;
        Ok(())
    }

    fn make_header(message_type: u8, flags: u8, serialization: u8, compression: u8) -> [u8; 4] {
        [
            (PROTOCOL_VERSION << 4) | HEADER_SIZE_WORDS,
            (message_type << 4) | flags,
            (serialization << 4) | compression,
            0,
        ]
    }

    fn gzip(data: &[u8]) -> Result<Vec<u8>> {
        let mut encoder = GzEncoder::new(Vec::new(), Compression::default());
        encoder.write_all(data)?;
        Ok(encoder.finish()?)
    }

    fn gunzip(data: &[u8]) -> Result<Vec<u8>> {
        let mut decoder = GzDecoder::new(data);
        let mut decoded = Vec::new();
        decoder.read_to_end(&mut decoded)?;
        Ok(decoded)
    }

    fn build_frame(
        message_type: u8,
        flags: u8,
        serialization: u8,
        payload: &[u8],
        sequence: i32,
    ) -> Result<Vec<u8>> {
        let compressed_payload = Self::gzip(payload)?;
        let mut frame = Vec::with_capacity(12 + compressed_payload.len());
        frame.extend_from_slice(&Self::make_header(
            message_type,
            flags,
            serialization,
            GZIP_COMPRESSION,
        ));
        frame.extend_from_slice(&sequence.to_be_bytes());
        frame.extend_from_slice(&(compressed_payload.len() as u32).to_be_bytes());
        frame.extend_from_slice(&compressed_payload);
        Ok(frame)
    }

    fn build_full_client_request(config: &SttConfig) -> Result<Vec<u8>> {
        let payload = json!({
            "user": {
                "uid": format!("opentypeless-{}", Uuid::new_v4()),
                "appid": config.app_id
            },
            "audio": {
                "format": "pcm",
                "codec": "raw",
                "rate": config.sample_rate,
                "bits": 16,
                "channel": 1
            },
            "request": {
                "model_name": "bigmodel",
                "enable_punc": true,
                "enable_itn": true
            }
        });
        Self::build_frame(
            FULL_CLIENT_REQUEST,
            POS_SEQUENCE,
            JSON_SERIALIZATION,
            payload.to_string().as_bytes(),
            1,
        )
    }

    fn build_audio_frame(chunk: &[u8], sequence: i32, is_final: bool) -> Result<Vec<u8>> {
        let compressed_payload = Self::gzip(chunk)?;
        let mut frame =
            Vec::with_capacity(if is_final { 8 } else { 12 } + compressed_payload.len());
        frame.extend_from_slice(&Self::make_header(
            AUDIO_ONLY_REQUEST,
            if is_final { NEG_SEQUENCE } else { POS_SEQUENCE },
            NO_SERIALIZATION,
            GZIP_COMPRESSION,
        ));
        if !is_final {
            frame.extend_from_slice(&sequence.to_be_bytes());
        }
        frame.extend_from_slice(&(compressed_payload.len() as u32).to_be_bytes());
        frame.extend_from_slice(&compressed_payload);
        Ok(frame)
    }

    fn parse_response(data: &[u8]) -> Result<Option<ParsedResponse>> {
        if data.len() < 4 {
            return Ok(None);
        }

        let message_type = data[1] >> 4;
        let compression = data[2] & 0x0f;
        let mut offset = ((data[0] & 0x0f) as usize) * 4;

        if data.len() < offset + 8 {
            return Ok(None);
        }

        let sequence = i32::from_be_bytes(data[offset..offset + 4].try_into()?);
        offset += 4;
        let payload_size = u32::from_be_bytes(data[offset..offset + 4].try_into()?) as usize;
        offset += 4;

        if data.len() < offset + payload_size {
            return Ok(None);
        }

        let payload = &data[offset..offset + payload_size];
        let payload = if compression == GZIP_COMPRESSION {
            Self::gunzip(payload)?
        } else {
            payload.to_vec()
        };

        if message_type == SERVER_ERROR_RESPONSE {
            let message = String::from_utf8_lossy(&payload).to_string();
            return Ok(Some(ParsedResponse::Error(message)));
        }

        if message_type != FULL_SERVER_RESPONSE {
            return Ok(None);
        }

        let value: serde_json::Value = serde_json::from_slice(&payload)?;
        let text = value["result"]["text"]
            .as_str()
            .or_else(|| value["text"].as_str())
            .unwrap_or_default()
            .trim()
            .to_string();
        let is_final = sequence < 0
            || value["is_final"].as_bool().unwrap_or(false)
            || value["result"]["is_final"].as_bool().unwrap_or(false)
            || value["result"]["final"].as_bool().unwrap_or(false)
            || value["final"].as_bool().unwrap_or(false);

        if text.is_empty() {
            Ok(None)
        } else if is_final {
            Ok(Some(ParsedResponse::Final(text)))
        } else {
            Ok(Some(ParsedResponse::Partial(text)))
        }
    }
}

impl Default for DoubaoProvider {
    fn default() -> Self {
        Self::new()
    }
}

#[async_trait]
impl SttProvider for DoubaoProvider {
    async fn connect(&mut self, config: &SttConfig) -> Result<()> {
        if config.app_id.trim().is_empty() {
            anyhow::bail!("Doubao App ID is empty");
        }
        if config.access_token.trim().is_empty() {
            anyhow::bail!("Doubao Access Token is empty");
        }

        let request = http::Request::builder()
            .uri(DOUBAO_WS_URL)
            .header("Host", "openspeech.bytedance.com")
            .header("Connection", "Upgrade")
            .header("Upgrade", "websocket")
            .header("Sec-WebSocket-Version", "13")
            .header(
                "Sec-WebSocket-Key",
                tokio_tungstenite::tungstenite::handshake::client::generate_key(),
            )
            .header("X-Api-App-Key", &config.app_id)
            .header("X-Api-Access-Key", &config.access_token)
            .header("X-Api-Resource-Id", DOUBAO_RESOURCE_ID)
            .header("X-Api-Connect-Id", Uuid::new_v4().to_string())
            .body(())?;

        let (mut ws, _) = connect_async(request).await?;
        ws.send(Message::Binary(Self::build_full_client_request(config)?))
            .await?;

        self.ws = Some(ws);
        self.next_sequence = 2;
        self.final_text = None;
        tracing::info!(
            "Doubao streaming ASR connected (resource_id={})",
            DOUBAO_RESOURCE_ID
        );
        Ok(())
    }

    async fn send_audio(&mut self, chunk: &[u8]) -> Result<()> {
        let ws = match &mut self.ws {
            Some(ws) => ws,
            None => return Ok(()),
        };

        if chunk.is_empty() {
            return Ok(());
        }

        let sequence = self.next_sequence;
        self.next_sequence += 1;
        ws.send(Message::Binary(Self::build_audio_frame(
            chunk, sequence, false,
        )?))
        .await?;
        Ok(())
    }

    async fn recv_transcript(&mut self) -> Result<Option<TranscriptEvent>> {
        let ws = match &mut self.ws {
            Some(ws) => ws,
            None => return Ok(None),
        };

        match ws.next().await {
            Some(Ok(Message::Binary(data))) => {
                let event = match Self::parse_response(&data)? {
                    Some(ParsedResponse::Partial(text)) => {
                        self.final_text = Some(text.clone());
                        Some(TranscriptEvent::Partial { text })
                    }
                    Some(ParsedResponse::Final(text)) => {
                        self.final_text = Some(text.clone());
                        Some(TranscriptEvent::Final {
                            text,
                            confidence: 1.0,
                        })
                    }
                    Some(ParsedResponse::Error(message)) => {
                        Some(TranscriptEvent::Error { message })
                    }
                    None => None,
                };
                if let Some(TranscriptEvent::Final { text, .. }) = &event {
                    self.final_text = Some(text.clone());
                }
                Ok(event)
            }
            Some(Ok(Message::Text(text))) => Ok(Some(TranscriptEvent::Error {
                message: text.to_string(),
            })),
            Some(Ok(Message::Close(_))) | None => Ok(None),
            Some(Err(e)) => Ok(Some(TranscriptEvent::Error {
                message: e.to_string(),
            })),
            _ => Ok(None),
        }
    }

    async fn disconnect(&mut self) -> Result<Option<String>> {
        if let Some(ws) = &mut self.ws {
            let sequence = self.next_sequence;
            self.next_sequence += 1;
            let final_frame = Self::build_audio_frame(&[], sequence, true)?;
            let _ = ws.send(Message::Binary(final_frame)).await;

            let hard_deadline = tokio::time::Instant::now()
                + std::time::Duration::from_secs(FINAL_RESPONSE_TIMEOUT_SECS);
            let initial_grace_deadline = tokio::time::Instant::now()
                + std::time::Duration::from_millis(FINAL_RESPONSE_GRACE_MS);
            let mut settle_deadline = tokio::time::Instant::now()
                + std::time::Duration::from_millis(FINAL_RESPONSE_SETTLE_MS);
            let mut saw_post_final_update = false;
            let mut post_final_update_count = 0usize;
            let mut last_logged_text = self.final_text.clone().unwrap_or_default();

            tracing::debug!(
                "Doubao final frame sent, waiting for cloud STT completion (grace={}ms, settle={}ms, timeout={}s)",
                FINAL_RESPONSE_GRACE_MS,
                FINAL_RESPONSE_SETTLE_MS,
                FINAL_RESPONSE_TIMEOUT_SECS
            );

            loop {
                let now = tokio::time::Instant::now();
                if now >= hard_deadline {
                    tracing::debug!("Doubao final wait hit hard timeout");
                    break;
                }
                if saw_post_final_update && now >= settle_deadline {
                    tracing::debug!("Doubao final wait settled after last transcript update");
                    break;
                }
                if !saw_post_final_update && now >= initial_grace_deadline {
                    tracing::debug!("Doubao final wait grace elapsed without post-final updates");
                    break;
                }

                let sleep_until = if saw_post_final_update {
                    settle_deadline.min(hard_deadline)
                } else {
                    initial_grace_deadline.min(hard_deadline)
                };
                let wait = tokio::time::sleep_until(sleep_until);
                tokio::pin!(wait);

                tokio::select! {
                    _ = &mut wait => {
                        if tokio::time::Instant::now() >= hard_deadline {
                            tracing::warn!("Doubao final wait hit hard timeout");
                        } else if saw_post_final_update {
                            tracing::debug!("Doubao final wait settled by inactivity");
                        } else {
                            tracing::debug!("Doubao final wait ended without post-final updates");
                        }
                        break;
                    }
                    message = ws.next() => {
                        match message {
                            Some(Ok(Message::Binary(data))) => {
                                match Self::parse_response(&data)? {
                                    Some(ParsedResponse::Partial(text)) => {
                                        let is_changed = text != last_logged_text;
                                        if is_changed {
                                            post_final_update_count += 1;
                                            tracing::debug!(
                                                "Doubao post-final transcript update #{} (chars={}): {}",
                                                post_final_update_count,
                                                text.chars().count(),
                                                text
                                            );
                                            last_logged_text = text.clone();
                                            settle_deadline = tokio::time::Instant::now()
                                                + std::time::Duration::from_millis(FINAL_RESPONSE_SETTLE_MS);
                                        }
                                        let merged = Self::merge_final_candidate(
                                            self.final_text.as_deref(),
                                            &text,
                                        );
                                        if merged != text {
                                            tracing::debug!(
                                                "Doubao ignored regressive post-final transcript update (chars={} -> {})",
                                                text.chars().count(),
                                                merged.chars().count()
                                            );
                                        }
                                        self.final_text = Some(merged);
                                        saw_post_final_update = true;
                                    }
                                    Some(ParsedResponse::Final(text)) => {
                                        if text != last_logged_text {
                                            post_final_update_count += 1;
                                            tracing::debug!(
                                                "Doubao final transcript update #{} (chars={}): {}",
                                                post_final_update_count,
                                                text.chars().count(),
                                                text
                                            );
                                        }
                                        self.final_text = Some(Self::merge_final_candidate(
                                            self.final_text.as_deref(),
                                            &text,
                                        ));
                                        tracing::debug!("Doubao received explicit final response");
                                        break;
                                    }
                                    Some(ParsedResponse::Error(message)) => {
                                        anyhow::bail!("Doubao streaming ASR error: {message}");
                                    }
                                    _ => {}
                                }
                            }
                            Some(Ok(Message::Close(_))) | None => {
                                tracing::debug!("Doubao WebSocket closed during final wait");
                                break;
                            }
                            Some(Err(e)) => {
                                anyhow::bail!("Doubao streaming ASR WebSocket error: {e}");
                            }
                            _ => {}
                        }
                    }
                }
            }

            let _ = ws.close(None).await;
        }
        self.ws = None;
        tracing::info!(
            "Doubao final transcript selected (chars={}): {}",
            self.final_text
                .as_deref()
                .map(|s| s.chars().count())
                .unwrap_or(0),
            self.final_text.as_deref().unwrap_or_default()
        );
        Ok(self.final_text.take())
    }

    fn name(&self) -> &str {
        "Doubao Streaming ASR 2.0"
    }
}

#[cfg(test)]
mod tests {
    use super::DoubaoProvider;

    #[test]
    fn keeps_longer_post_final_prefix_when_later_update_regresses() {
        let current = "OK，周末的时间啊，这个借助于这个开源项目，错了一个语音输入助手，这个助手呢？除了呃音转文以外，嗯，还能还";
        let candidate = "OK，周末的时间啊，这个借助于这个开源项目，错了一个语音输入助手，这个助手呢？";
        assert_eq!(
            DoubaoProvider::merge_final_candidate(Some(current), candidate),
            current
        );
    }

    #[test]
    fn accepts_longer_extension() {
        let current = "hello world";
        let candidate = "hello world again";
        assert_eq!(
            DoubaoProvider::merge_final_candidate(Some(current), candidate),
            candidate
        );
    }
}
