use std::collections::BTreeMap;

use async_trait::async_trait;
use serde::Deserialize;
use serde_json::{Value, json};

use crate::error::{ArbitraError, Result};
use crate::model::{
    DecisionAnswer, DecisionModel, DecisionQuestion, LanguageModel,
    build_structured_decision_request, http_cache_id, parse_structured_decision_response,
    strip_code_fences,
};

/// Universal `OpenAI`-compatible Chat Completions client supporting strict JSON Schema outputs.
///
/// Works with `OpenAI`, `OpenRouter` chat models, Gemini `OpenAI`-compatible endpoints,
/// Ollama (`http://localhost:11434/v1`), and internal corporate LLM gateways.
pub struct OpenAiCompatibleClient {
    client: reqwest::Client,
    endpoint: String,
    model: String,
    cache_model_id: String,
    strict_json_schema: bool,
}

impl OpenAiCompatibleClient {
    pub(crate) fn cache_id(base_url: &str, model: &str, strict_json_schema: bool) -> String {
        let trimmed = base_url.trim_end_matches('/');
        let endpoint = if trimmed.ends_with("/chat/completions") {
            trimmed.to_string()
        } else {
            format!("{trimmed}/chat/completions")
        };
        http_cache_id("openai-compatible", model, &endpoint, strict_json_schema)
    }

    pub fn new(
        client: reqwest::Client,
        base_url: &str,
        model: String,
        strict_json_schema: bool,
    ) -> Self {
        let trimmed = base_url.trim_end_matches('/');
        let endpoint = if trimmed.ends_with("/chat/completions") {
            trimmed.to_string()
        } else {
            format!("{trimmed}/chat/completions")
        };
        let cache_model_id =
            http_cache_id("openai-compatible", &model, &endpoint, strict_json_schema);
        Self {
            client,
            endpoint,
            model,
            cache_model_id,
            strict_json_schema,
        }
    }

    async fn chat_json(
        &self,
        system_prompt: &str,
        user_prompt: &str,
        schema_name: &str,
        schema: &Value,
    ) -> Result<Value> {
        let response_format = if self.strict_json_schema {
            json!({
                "type": "json_schema",
                "json_schema": {
                    "name": schema_name,
                    "strict": true,
                    "schema": schema
                }
            })
        } else {
            json!({ "type": "json_object" })
        };

        let body = json!({
            "model": self.model,
            "temperature": 0.0,
            "messages": [
                { "role": "system", "content": system_prompt },
                { "role": "user", "content": user_prompt }
            ],
            "response_format": response_format
        });

        let resp = self
            .client
            .post(&self.endpoint)
            .json(&body)
            .send()
            .await
            .map_err(|err| {
                ArbitraError::Model(format!("chat completions request failed: {err}"))
            })?;

        let status = resp.status();
        let raw_text = resp
            .text()
            .await
            .map_err(|err| ArbitraError::Model(format!("failed to read chat response: {err}")))?;

        if !status.is_success() {
            return Err(ArbitraError::Model(format!(
                "chat endpoint returned HTTP {status}: {raw_text}"
            )));
        }

        let parsed: ChatResponse = serde_json::from_str(&raw_text).map_err(|err| {
            ArbitraError::Model(format!(
                "failed to decode chat response envelope: {err}; body: {raw_text}"
            ))
        })?;

        let content = parsed
            .choices
            .into_iter()
            .next()
            .and_then(|c| c.message.content)
            .ok_or_else(|| {
                ArbitraError::Model("chat completion contained no message content".to_string())
            })?;

        let cleaned = strip_code_fences(&content);
        serde_json::from_str(cleaned).map_err(|err| {
            ArbitraError::Model(format!(
                "model returned non-JSON structured output: {err}; content: {content}"
            ))
        })
    }
}

#[derive(Deserialize)]
struct ChatResponse {
    choices: Vec<ChatChoice>,
}

#[derive(Deserialize)]
struct ChatChoice {
    message: ChatMessage,
}

#[derive(Deserialize)]
struct ChatMessage {
    content: Option<String>,
}

#[async_trait]
impl DecisionModel for OpenAiCompatibleClient {
    fn model_id(&self) -> &str {
        &self.cache_model_id
    }

    async fn decide(
        &self,
        state: &Value,
        questions: &BTreeMap<String, DecisionQuestion>,
    ) -> Result<BTreeMap<String, DecisionAnswer>> {
        let (system_prompt, user_prompt, schema) =
            build_structured_decision_request(state, questions)?;
        let value = self
            .chat_json(&system_prompt, &user_prompt, "arbitra_decisions", &schema)
            .await?;
        parse_structured_decision_response(&value, questions)
    }
}

#[async_trait]
impl LanguageModel for OpenAiCompatibleClient {
    fn model_id(&self) -> &str {
        &self.cache_model_id
    }

    async fn generate_json(
        &self,
        system_prompt: &str,
        user_prompt: &str,
        schema_name: &str,
        schema: &Value,
    ) -> Result<Value> {
        self.chat_json(system_prompt, user_prompt, schema_name, schema)
            .await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cache_distinguishes_endpoints_and_output_formats() {
        let client = reqwest::Client::new();
        let id = |url, strict| {
            let model = OpenAiCompatibleClient::new(client.clone(), url, "same".into(), strict);
            DecisionModel::model_id(&model).to_owned()
        };
        let main = id("https://gateway.test/v1", true);
        assert_eq!(main, id("https://gateway.test/v1/chat/completions/", true));
        assert_ne!(main, id("https://gateway.test/other", true));
        assert_ne!(main, id("https://gateway.test/v1", false));

        let model =
            OpenAiCompatibleClient::new(client, "https://gateway.test/v1", "same".into(), true);
        assert_eq!(
            DecisionModel::model_id(&model),
            LanguageModel::model_id(&model)
        );
    }

    #[test]
    fn strips_markdown_json_fences() {
        assert_eq!(strip_code_fences("```json\n{\"a\":1}\n```"), "{\"a\":1}");
        assert_eq!(strip_code_fences("{\"a\":1}"), "{\"a\":1}");
    }
}
