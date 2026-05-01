use anyhow::Result;
use async_trait::async_trait;
use futures_util::StreamExt;
use reqwest::Client;

use super::{prompt, ChunkCallback, LlmConfig, LlmProvider, PolishRequest, PolishResponse};

const OLLAMA_REQUEST_TIMEOUT_SECS: u64 = 180;

pub struct OllamaProvider {
    client: Client,
}

impl Default for OllamaProvider {
    fn default() -> Self {
        Self::new()
    }
}

impl OllamaProvider {
    pub fn new() -> Self {
        Self {
            client: Client::new(),
        }
    }

    pub fn with_client(client: Client) -> Self {
        Self { client }
    }

    fn extract_content(value: &serde_json::Value) -> Option<&str> {
        value["message"]["content"].as_str()
    }

    fn is_done(value: &serde_json::Value) -> bool {
        value["done"].as_bool().unwrap_or(false)
    }

    fn handle_json_line(line: &str, full_text: &mut String, callback: &ChunkCallback) -> bool {
        let Ok(value) = serde_json::from_str::<serde_json::Value>(line) else {
            tracing::warn!("Ollama stream package is not valid JSON: {}", line);
            return false;
        };

        if let Some(content) = Self::extract_content(&value) {
            if !content.is_empty() {
                full_text.push_str(content);
                callback(content);
            }
        }

        Self::is_done(&value)
    }
}

#[async_trait]
impl LlmProvider for OllamaProvider {
    async fn polish(
        &self,
        config: &LlmConfig,
        req: &PolishRequest,
        on_chunk: Option<&ChunkCallback>,
    ) -> Result<PolishResponse> {
        let has_selected_text = req
            .selected_text
            .as_ref()
            .is_some_and(|s| !s.trim().is_empty());

        let system_prompt = prompt::build_system_prompt(
            req.app_type,
            &req.dictionary,
            req.translate_enabled,
            &req.target_lang,
            has_selected_text,
        );

        let mut messages = vec![serde_json::json!({ "role": "system", "content": system_prompt })];
        if has_selected_text {
            messages.push(serde_json::json!({
                "role": "user",
                "content": format!("<selected_text>\n{}\n</selected_text>", req.selected_text.as_ref().unwrap())
            }));
        }
        messages.push(serde_json::json!({
            "role": "user",
            "content": format!("<transcription>\n{}\n</transcription>", req.raw_text)
        }));

        let body = serde_json::json!({
            "model": config.model,
            "messages": messages,
            "stream": on_chunk.is_some(),
            "options": {
                "temperature": config.temperature,
                "num_predict": config.max_tokens
            }
        });

        let base_url = config.base_url.trim_end_matches('/');
        let response = self
            .client
            .post(format!("{base_url}/api/chat"))
            .header("Content-Type", "application/json")
            .json(&body)
            .timeout(std::time::Duration::from_secs(OLLAMA_REQUEST_TIMEOUT_SECS))
            .send()
            .await?;

        tracing::info!(
            "LLM request sent: provider={}, model={}, stream={}",
            self.name(),
            config.model,
            on_chunk.is_some()
        );

        if !response.status().is_success() {
            let status = response.status();
            let text = response.text().await.unwrap_or_default();
            let truncate_at = text
                .char_indices()
                .take_while(|&(i, _)| i < 200)
                .last()
                .map(|(i, c)| i + c.len_utf8())
                .unwrap_or(text.len());
            let sanitized = &text[..truncate_at];
            anyhow::bail!("Ollama API error {}: {}", status, sanitized);
        }

        if let Some(callback) = on_chunk {
            let mut full_text = String::new();
            let mut stream = response.bytes_stream();
            let mut buffer = String::new();
            let mut done = false;

            while let Some(chunk) = stream.next().await {
                let chunk = chunk.map_err(|e| {
                    if e.is_timeout() {
                        anyhow::anyhow!(
                            "Ollama stream timed out after {}s while waiting for model output",
                            OLLAMA_REQUEST_TIMEOUT_SECS
                        )
                    } else if e.is_decode() {
                        anyhow::anyhow!("Ollama stream decode failed: {e}")
                    } else {
                        anyhow::anyhow!("Ollama stream failed: {e}")
                    }
                })?;
                buffer.push_str(&String::from_utf8_lossy(&chunk));

                while let Some(line_end) = buffer.find('\n') {
                    let line = buffer[..line_end].trim().to_string();
                    buffer = buffer[line_end + 1..].to_string();

                    if !line.is_empty() && Self::handle_json_line(&line, &mut full_text, callback) {
                        done = true;
                        break;
                    }
                }

                if done {
                    break;
                }
            }

            let tail = buffer.trim();
            if !done && !tail.is_empty() {
                let _ = Self::handle_json_line(tail, &mut full_text, callback);
            }

            Ok(PolishResponse {
                polished_text: full_text,
            })
        } else {
            let value: serde_json::Value = response.json().await.map_err(|e| {
                if e.is_timeout() {
                    anyhow::anyhow!(
                        "Ollama response timed out after {}s while waiting for model output",
                        OLLAMA_REQUEST_TIMEOUT_SECS
                    )
                } else if e.is_decode() {
                    anyhow::anyhow!("Ollama response decode failed: {e}")
                } else {
                    anyhow::anyhow!("Ollama response failed: {e}")
                }
            })?;
            let text = Self::extract_content(&value).unwrap_or("").to_string();

            if text.is_empty() {
                tracing::warn!("Ollama non-streaming returned empty content");
            }

            Ok(PolishResponse {
                polished_text: text,
            })
        }
    }

    fn name(&self) -> &str {
        "Ollama"
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Arc, Mutex};

    #[test]
    fn handle_json_line_appends_content() {
        let chunks = Arc::new(Mutex::new(Vec::new()));
        let chunks_for_callback = chunks.clone();
        let callback: ChunkCallback = Box::new(move |chunk| {
            chunks_for_callback.lock().unwrap().push(chunk.to_string());
        });
        let mut full_text = String::new();

        let done = OllamaProvider::handle_json_line(
            r#"{"message":{"content":"你好"},"done":false}"#,
            &mut full_text,
            &callback,
        );

        assert!(!done);
        assert_eq!(full_text, "你好");
        assert_eq!(chunks.lock().unwrap().as_slice(), ["你好"]);
    }

    #[test]
    fn handle_json_line_ignores_empty_content() {
        let callback: ChunkCallback = Box::new(|_| panic!("empty content should not emit chunk"));
        let mut full_text = String::new();

        let done = OllamaProvider::handle_json_line(
            r#"{"message":{"content":""},"done":false}"#,
            &mut full_text,
            &callback,
        );

        assert!(!done);
        assert!(full_text.is_empty());
    }

    #[test]
    fn handle_json_line_reports_done() {
        let callback: ChunkCallback = Box::new(|_| panic!("done package should not emit chunk"));
        let mut full_text = String::new();

        let done = OllamaProvider::handle_json_line(r#"{"done":true}"#, &mut full_text, &callback);

        assert!(done);
        assert!(full_text.is_empty());
    }
}
