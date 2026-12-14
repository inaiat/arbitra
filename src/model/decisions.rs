use std::collections::BTreeMap;

use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::error::{ArbitraError, Result};
use crate::model::{DecisionAnswer, DecisionModel, DecisionQuestion, http_cache_id};

/// Client for System One / Decisions APIs (`OpenRouter` Decisions and `TypeSafe` AI Jev).
pub struct DecisionsApiClient {
    client: reqwest::Client,
    endpoint: String,
    model: String,
    cache_model_id: String,
}

impl DecisionsApiClient {
    pub(crate) fn openrouter_cache_id(base_url: &str, model: &str) -> String {
        let endpoint = Self::openrouter_endpoint(base_url);
        http_cache_id("openrouter-decisions", model, &endpoint, false)
    }

    pub(crate) fn typesafe_cache_id(base_url: &str, model: &str) -> String {
        let endpoint = Self::typesafe_endpoint(base_url);
        http_cache_id("typesafe", model, &endpoint, false)
    }

    fn openrouter_endpoint(base_url: &str) -> String {
        let trimmed = base_url.trim_end_matches('/');
        if trimmed.ends_with("/decisions") {
            trimmed.to_string()
        } else if let Some(prefix) = trimmed.strip_suffix("/v1") {
            format!("{prefix}/alpha/decisions")
        } else if trimmed.ends_with("/alpha") {
            format!("{trimmed}/decisions")
        } else {
            format!("{trimmed}/alpha/decisions")
        }
    }

    fn typesafe_endpoint(base_url: &str) -> String {
        let trimmed = base_url.trim_end_matches('/');
        if trimmed.ends_with("/systemone") {
            trimmed.to_string()
        } else if trimmed.ends_with("/v1") {
            format!("{trimmed}/systemone")
        } else {
            format!("{trimmed}/v1/systemone")
        }
    }

    /// Build a client targeting `OpenRouter`'s Decisions API (`POST /api/alpha/decisions`).
    pub fn openrouter(client: reqwest::Client, base_url: &str, model: String) -> Self {
        let endpoint = Self::openrouter_endpoint(base_url);
        let cache_model_id = http_cache_id("openrouter-decisions", &model, &endpoint, false);
        Self {
            client,
            endpoint,
            model,
            cache_model_id,
        }
    }

    /// Build a client targeting `TypeSafe` AI's native System One API (`POST /v1/systemone`, e.g. `jev-latest`).
    pub fn typesafe(client: reqwest::Client, base_url: &str, model: String) -> Self {
        let endpoint = Self::typesafe_endpoint(base_url);
        let cache_model_id = http_cache_id("typesafe", &model, &endpoint, false);
        Self {
            client,
            endpoint,
            model,
            cache_model_id,
        }
    }
}

#[derive(Serialize)]
struct DecisionsRequest<'a> {
    model: &'a str,
    state: &'a Value,
    questions: BTreeMap<&'a str, ChoiceQuestion<'a>>,
}

#[derive(Serialize)]
struct ChoiceQuestion<'a> {
    #[serde(rename = "type")]
    kind: &'static str,
    instructions: &'a str,
    criteria: &'a BTreeMap<String, String>,
}

#[derive(Deserialize)]
struct DecisionsResponse {
    answers: BTreeMap<String, RawAnswer>,
}

#[derive(Deserialize)]
struct RawAnswer {
    choice: String,
    #[serde(default)]
    probabilities: BTreeMap<String, f64>,
    rationale: Option<String>,
    evidence: Option<String>,
    #[serde(default, rename = "additionalEvidence")]
    additional_evidence: Vec<String>,
    suggestion: Option<String>,
}

#[async_trait]
impl DecisionModel for DecisionsApiClient {
    fn model_id(&self) -> &str {
        &self.cache_model_id
    }

    async fn decide(
        &self,
        state: &Value,
        questions: &BTreeMap<String, DecisionQuestion>,
    ) -> Result<BTreeMap<String, DecisionAnswer>> {
        let payload = DecisionsRequest {
            model: &self.model,
            state,
            questions: questions
                .iter()
                .map(|(k, q)| {
                    (
                        k.as_str(),
                        ChoiceQuestion {
                            kind: "choice",
                            instructions: &q.instructions,
                            criteria: &q.criteria,
                        },
                    )
                })
                .collect(),
        };

        let resp = self
            .client
            .post(&self.endpoint)
            .json(&payload)
            .send()
            .await
            .map_err(|err| ArbitraError::Model(format!("decisions request failed: {err}")))?;

        let status = resp.status();
        let body = resp.text().await.map_err(|err| {
            ArbitraError::Model(format!("failed to read decisions response: {err}"))
        })?;

        if !status.is_success() {
            return Err(ArbitraError::Model(format!(
                "decisions endpoint returned HTTP {status}: {body}"
            )));
        }

        let parsed: DecisionsResponse = serde_json::from_str(&body).map_err(|err| {
            ArbitraError::Model(format!(
                "failed to parse decisions JSON response: {err}; body: {body}"
            ))
        })?;

        let mut answers = BTreeMap::new();
        for (key, question) in questions {
            let raw = parsed.answers.get(key).ok_or_else(|| {
                ArbitraError::Model(format!("decisions response omitted question '{key}'"))
            })?;
            if !question.criteria.contains_key(&raw.choice) {
                return Err(ArbitraError::Model(format!(
                    "decisions model returned invalid choice '{}' for question '{key}'",
                    raw.choice
                )));
            }
            let mut probs = BTreeMap::new();
            for label in question.criteria.keys() {
                let p = raw
                    .probabilities
                    .get(label)
                    .copied()
                    .unwrap_or(if label == &raw.choice { 1.0 } else { 0.0 })
                    .clamp(0.0, 1.0);
                probs.insert(label.clone(), p);
            }
            answers.insert(
                key.clone(),
                DecisionAnswer {
                    choice: raw.choice.clone(),
                    probabilities: probs,
                    rationale: raw.rationale.clone(),
                    evidence: raw.evidence.clone(),
                    additional_evidence: raw.additional_evidence.clone(),
                    suggestion: raw.suggestion.clone(),
                },
            );
        }

        Ok(answers)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_openrouter_decisions_endpoint_variants() {
        let client = reqwest::Client::new();
        assert_eq!(
            DecisionsApiClient::openrouter(
                client.clone(),
                "https://openrouter.ai/api",
                "~typesafe/jev-latest".to_string()
            )
            .endpoint,
            "https://openrouter.ai/api/alpha/decisions"
        );
        assert_eq!(
            DecisionsApiClient::openrouter(
                client.clone(),
                "https://openrouter.ai/api/v1",
                "~typesafe/jev-latest".to_string()
            )
            .endpoint,
            "https://openrouter.ai/api/alpha/decisions"
        );
        assert_eq!(
            DecisionsApiClient::openrouter(
                client,
                "https://proxy.internal/api/alpha/decisions",
                "~typesafe/jev-latest".to_string()
            )
            .endpoint,
            "https://proxy.internal/api/alpha/decisions"
        );
    }

    #[test]
    fn separates_gateways_with_the_same_model() {
        let client = reqwest::Client::new();
        let build = |url| DecisionsApiClient::openrouter(client.clone(), url, "same".into());
        let main = build("https://gateway.test/api");
        let equivalent = build("https://user:secret@gateway.test:443/api/v1/");
        assert_eq!(main.model_id(), equivalent.model_id());
        assert!(!equivalent.model_id().contains("secret"));
        assert_ne!(
            main.model_id(),
            build("https://gateway.test/alt").model_id()
        );
        assert_ne!(main.model_id(), build("https://other.test/api").model_id());
        assert_ne!(
            main.model_id(),
            build("https://gateway.test:444/api").model_id()
        );
    }

    #[test]
    fn resolves_typesafe_systemone_endpoint_variants() {
        let client = reqwest::Client::new();
        let c1 = DecisionsApiClient::typesafe(
            client.clone(),
            "https://api.typesafe.ai",
            "jev-latest".to_string(),
        );
        assert_eq!(c1.endpoint, "https://api.typesafe.ai/v1/systemone");
        let same = DecisionsApiClient::typesafe(
            client.clone(),
            "https://api.typesafe.ai/v1/",
            "jev-latest".into(),
        );
        let other = DecisionsApiClient::typesafe(
            client.clone(),
            "https://api.typesafe.ai/alt/v1",
            "jev-latest".into(),
        );
        assert_eq!(c1.model_id(), same.model_id());
        assert_ne!(c1.model_id(), other.model_id());

        assert_eq!(
            DecisionsApiClient::typesafe(
                client.clone(),
                "https://api.typesafe.ai/v1",
                "jev-1.14.0".to_string()
            )
            .endpoint,
            "https://api.typesafe.ai/v1/systemone"
        );
        assert_eq!(
            DecisionsApiClient::typesafe(
                client,
                "https://gateway.internal/typesafe/v1/systemone",
                "jev-latest".to_string()
            )
            .endpoint,
            "https://gateway.internal/typesafe/v1/systemone"
        );
    }
}
