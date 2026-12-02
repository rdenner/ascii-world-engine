//! OpenAI-compatible chat-completions client: blocking HTTP, no provider SDKs.
//!
//! Wire format per the provider-interface spec: POST `<base_url>/chat/completions` with
//! `{model, messages, temperature}`, an optional `Authorization: Bearer` from `api_key` or
//! `api_key_env`, and `payload_extra` keys merged verbatim without overwriting core fields.

use anyhow::{bail, Context, Result};
use serde_json::{json, Value};
use std::time::Duration;

use crate::config::ProviderCfg;

/// Hard ceiling for one inference call so a hung provider cannot stall `run` forever
/// (design.md, risks: blocking HTTP). Empirically sized in task 2.2: reasoning-capable
/// models redrawing a full scene can exceed three minutes; ten is a safe ceiling.
const REQUEST_TIMEOUT: Duration = Duration::from_secs(600);

/// Per-call token usage as reported by the provider. Every field is optional: providers
/// differ in what they report (Ollama omits reasoning details; some report only a total).
/// Reasoning tokens are part of `completion_tokens` per the OpenAI convention — they are
/// broken out by the details object, never additive.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Usage {
    pub prompt_tokens: Option<u64>,
    pub completion_tokens: Option<u64>,
    pub reasoning_tokens: Option<u64>,
    pub total_tokens: Option<u64>,
}

#[derive(Debug)]
pub struct Completion {
    pub content: String,
    /// Usage when the provider reports any; `None` means no usage object at all.
    pub usage: Option<Usage>,
}

/// Anything that can run a chat completion; the seam that lets tick tests stub the provider.
pub trait ChatClient {
    fn chat(&self, system: &str, user: &str) -> Result<Completion>;
}

pub struct Provider {
    http: reqwest::blocking::Client,
    cfg: ProviderCfg,
}

impl Provider {
    pub fn new(cfg: &ProviderCfg) -> Result<Provider> {
        let http = reqwest::blocking::Client::builder()
            .timeout(REQUEST_TIMEOUT)
            .build()
            .context("building HTTP client")?;
        Ok(Provider {
            http,
            cfg: cfg.clone(),
        })
    }
}

impl ChatClient for Provider {
    fn chat(&self, system: &str, user: &str) -> Result<Completion> {
        let url = chat_completions_url(&self.cfg.base_url);
        let body = request_body(&self.cfg, system, user);

        let mut request = self.http.post(&url);
        if let Some(key) = resolve_api_key(&self.cfg)? {
            request = request.header("Authorization", format!("Bearer {key}"));
        }

        let response = request
            .json(&body)
            .send()
            .with_context(|| format!("request to {url} failed"))?;
        let status = response.status();
        let text = response
            .text()
            .with_context(|| format!("reading response body from {url} (status {status})"))?;
        if !status.is_success() {
            bail!("provider returned {status}: {}", snippet(&text));
        }
        let value: Value = serde_json::from_str(&text).with_context(|| {
            format!(
                "provider returned non-JSON response (status {status}): {}",
                snippet(&text)
            )
        })?;
        parse_completion(&value, &text)
    }
}

/// `<base_url>/chat/completions`, tolerating a trailing slash on the base URL.
pub fn chat_completions_url(base_url: &str) -> String {
    format!("{}/chat/completions", base_url.trim_end_matches('/'))
}

/// Key resolution: inline `api_key` wins, else `api_key_env` names an environment
/// variable, else no key is sent (keyless local providers such as Ollama).
pub fn resolve_api_key(cfg: &ProviderCfg) -> Result<Option<String>> {
    if let Some(key) = &cfg.api_key {
        return Ok(Some(key.clone()));
    }
    if let Some(env_name) = &cfg.api_key_env {
        let key = std::env::var(env_name).with_context(|| {
            format!("api_key_env points at environment variable \"{env_name}\", which is not set")
        })?;
        return Ok(Some(key));
    }
    Ok(None)
}

/// Merge `payload_extra` into the request body verbatim, never overwriting the core
/// fields already set (model, messages, temperature).
pub fn merge_payload_extra(body: &mut Value, extra: Option<&Value>) {
    let (Some(obj), Some(Value::Object(extra))) = (body.as_object_mut(), extra) else {
        return;
    };
    for (key, value) in extra {
        obj.entry(key.clone()).or_insert(value.clone());
    }
}

pub fn request_body(cfg: &ProviderCfg, system: &str, user: &str) -> Value {
    let mut body = json!({
        "model": cfg.model,
        "messages": [
            { "role": "system", "content": system },
            { "role": "user", "content": user },
        ],
        "temperature": cfg.temperature,
    });
    merge_payload_extra(&mut body, cfg.payload_extra.as_ref());
    body
}

/// Extract `choices[0].message.content` and optional usage from a provider response.
/// `raw` is the untouched body: a 2xx response without a message (transient upstream
/// errors, truncation at `max_tokens`) quotes its snippet into the error so the
/// failure is diagnosable from the log alone.
pub fn parse_completion(value: &Value, raw: &str) -> Result<Completion> {
    let content = value
        .pointer("/choices/0/message/content")
        .and_then(Value::as_str)
        .with_context(|| {
            format!(
                "provider response has no choices[0].message.content; body: {}",
                snippet(raw)
            )
        })?
        .to_string();
    Ok(Completion {
        content,
        usage: parse_usage(value),
    })
}

/// Read the usage object leniently: each field optional, a total derived from the parts
/// when the provider reports the split but no total, and `None` when nothing is reported.
fn parse_usage(value: &Value) -> Option<Usage> {
    let prompt = value
        .pointer("/usage/prompt_tokens")
        .and_then(Value::as_u64);
    let completion = value
        .pointer("/usage/completion_tokens")
        .and_then(Value::as_u64);
    let reasoning = value
        .pointer("/usage/completion_tokens_details/reasoning_tokens")
        .and_then(Value::as_u64);
    let total = value.pointer("/usage/total_tokens").and_then(Value::as_u64);
    if prompt.is_none() && completion.is_none() && reasoning.is_none() && total.is_none() {
        return None;
    }
    let total = total.or(match (prompt, completion) {
        (Some(p), Some(c)) => Some(p + c),
        _ => None,
    });
    Some(Usage {
        prompt_tokens: prompt,
        completion_tokens: completion,
        reasoning_tokens: reasoning,
        total_tokens: total,
    })
}

fn snippet(text: &str) -> String {
    let s: String = text.trim().chars().take(300).collect();
    if text.trim().chars().count() > 300 {
        format!("{s}…")
    } else {
        s
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::ProviderCfg;
    use serde_json::json;

    fn cfg(base_url: &str, api_key: Option<&str>, api_key_env: Option<&str>) -> ProviderCfg {
        ProviderCfg {
            base_url: base_url.to_string(),
            model: "test-model".to_string(),
            api_key: api_key.map(str::to_string),
            api_key_env: api_key_env.map(str::to_string),
            temperature: 0.7,
            payload_extra: None,
            cost_per_mtok_input: None,
            cost_per_mtok_output: None,
        }
    }

    #[test]
    fn url_join_tolerates_trailing_slash() {
        assert_eq!(
            chat_completions_url("https://api.inceptron.io/v1"),
            "https://api.inceptron.io/v1/chat/completions"
        );
        assert_eq!(
            chat_completions_url("https://api.inceptron.io/v1/"),
            "https://api.inceptron.io/v1/chat/completions"
        );
        assert_eq!(
            chat_completions_url("http://localhost:11434/v1"),
            "http://localhost:11434/v1/chat/completions"
        );
    }

    #[test]
    fn inline_key_wins_over_env() {
        let var = "ASCII_WE_TEST_KEY_INLINE";
        std::env::set_var(var, "from-env");
        let cfg = cfg("https://x/v1", Some("inline-key"), Some(var));
        assert_eq!(
            resolve_api_key(&cfg).unwrap(),
            Some("inline-key".to_string())
        );
        std::env::remove_var(var);
    }

    #[test]
    fn env_key_used_when_no_inline_key() {
        let var = "ASCII_WE_TEST_KEY_ENV";
        std::env::set_var(var, "from-env");
        let cfg = cfg("https://x/v1", None, Some(var));
        assert_eq!(resolve_api_key(&cfg).unwrap(), Some("from-env".to_string()));
        std::env::remove_var(var);
    }

    #[test]
    fn missing_env_key_is_a_clear_error() {
        let var = "ASCII_WE_TEST_KEY_UNSET";
        std::env::remove_var(var);
        let cfg = cfg("https://x/v1", None, Some(var));
        let err = resolve_api_key(&cfg).expect_err("unset env var must fail");
        assert!(format!("{err:#}").contains(var));
        assert!(format!("{err:#}").contains("api_key_env"));
    }

    #[test]
    fn keyless_config_sends_no_key() {
        let cfg = cfg("http://localhost:11434/v1", None, None);
        assert_eq!(resolve_api_key(&cfg).unwrap(), None);
    }

    #[test]
    fn payload_extra_never_overwrites_core_fields() {
        let mut cfg = cfg("https://x/v1", None, None);
        cfg.payload_extra = Some(json!({
            "model": "hostile-override",
            "messages": "hostile-override",
            "temperature": 3.0,
            "reasoning_effort": "low",
        }));
        let body = request_body(&cfg, "sys", "usr");
        assert_eq!(body["model"], "test-model");
        let temperature = body["temperature"].as_f64().unwrap();
        assert!(
            (temperature - 0.7).abs() < 1e-5,
            "temperature preserved: {temperature}"
        );
        assert_eq!(body["messages"][0]["role"], "system");
        assert_eq!(body["messages"][1]["content"], "usr");
        assert_eq!(body["reasoning_effort"], "low");
    }

    #[test]
    fn parse_completion_extracts_content_and_usage() {
        let value = json!({
            "choices": [ { "message": { "content": "# Hello\nworld" } } ],
            "usage": { "total_tokens": 4242 }
        });
        let completion = parse_completion(&value, "{}").unwrap();
        assert_eq!(completion.content, "# Hello\nworld");
        assert_eq!(
            completion.usage,
            Some(Usage {
                prompt_tokens: None,
                completion_tokens: None,
                reasoning_tokens: None,
                total_tokens: Some(4242),
            })
        );
    }

    #[test]
    fn parse_usage_reads_the_full_split() {
        let value = json!({
            "choices": [ { "message": { "content": "x" } } ],
            "usage": {
                "prompt_tokens": 1016,
                "completion_tokens": 4586,
                "total_tokens": 5602,
                "completion_tokens_details": { "reasoning_tokens": 3859 }
            }
        });
        assert_eq!(
            parse_usage(&value),
            Some(Usage {
                prompt_tokens: Some(1016),
                completion_tokens: Some(4586),
                reasoning_tokens: Some(3859),
                total_tokens: Some(5602),
            })
        );
    }

    #[test]
    fn parse_usage_derives_total_from_parts() {
        let value = json!({
            "choices": [ { "message": { "content": "x" } } ],
            "usage": { "prompt_tokens": 100, "completion_tokens": 42 }
        });
        let usage = parse_usage(&value).expect("parts-only usage is captured");
        assert_eq!(usage.total_tokens, Some(142));
        assert_eq!(usage.reasoning_tokens, None);
    }

    #[test]
    fn parse_usage_absent_object_is_none() {
        let value = json!({ "choices": [ { "message": { "content": "x" } } ] });
        assert_eq!(parse_usage(&value), None);
        assert_eq!(parse_usage(&json!({ "usage": {} })), None);
        let empty_no_content = json!({ "usage": { "prompt_tokens": 7 } });
        let completion = parse_completion(&empty_no_content, "{}");
        assert!(completion.is_err(), "usage alone does not make a response");
    }

    #[test]
    fn parse_completion_reports_missing_content_with_body_snippet() {
        let raw = r#"{"id":"x","choices":[],"error":{"message":"upstream overloaded"}}"#;
        let value: Value = serde_json::from_str(raw).unwrap();
        let err = parse_completion(&value, raw).expect_err("missing content must fail");
        let shown = format!("{err:#}");
        assert!(shown.contains("choices[0].message.content"));
        assert!(
            shown.contains("upstream overloaded"),
            "error must quote the body so 2xx-without-message stays diagnosable: {shown}"
        );
    }
}
