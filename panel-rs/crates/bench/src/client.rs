//! Minimal OpenAI-compatible streaming (SSE) chat client.

use anyhow::{bail, Context, Result};
use futures_util::StreamExt;
use serde_json::{json, Value};
use std::time::Instant;

#[derive(Default)]
pub struct Outcome {
    /// llama-server `timings` object from the final chunk (same fields the
    /// panel gateway stores in run/jobs-*.jsonl), if the server sends it.
    pub timings: Option<Value>,
    pub usage: Option<Value>,
    pub output: String,
    pub ttft_ms: Option<f64>,
    pub total_ms: f64,
    pub self_predicted_n: u64,
    pub self_predicted_tok_s: Option<f64>,
    pub self_prompt_n: Option<u64>,
    pub self_prompt_tok_s: Option<f64>,
}

pub async fn first_model(http: &reqwest::Client, base: &str) -> Result<String> {
    let url = format!("{base}/v1/models");
    let v: Value = http
        .get(&url)
        .timeout(std::time::Duration::from_secs(10))
        .send()
        .await
        .with_context(|| format!("GET {url}"))?
        .error_for_status()?
        .json()
        .await?;
    v.pointer("/data/0/id")
        .and_then(|s| s.as_str())
        .map(|s| s.to_string())
        .with_context(|| format!("no model id in {url}"))
}

pub async fn chat_sse(
    http: &reqwest::Client,
    base: &str,
    model: &str,
    prompt: &str,
    max_tokens: u32,
    temperature: Option<f64>,
) -> Result<Outcome> {
    let url = format!("{base}/v1/chat/completions");
    let mut body = json!({
        "model": model,
        "messages": [{"role": "user", "content": prompt}],
        "max_tokens": max_tokens,
        "stream": true,
        "stream_options": {"include_usage": true},
    });
    if let Some(t) = temperature {
        body["temperature"] = json!(t);
        body["top_k"] = json!(1);
        body["seed"] = json!(42);
    }

    let t0 = Instant::now();
    let resp = http
        .post(&url)
        .json(&body)
        .send()
        .await
        .with_context(|| format!("POST {url}"))?;
    let status = resp.status();
    if !status.is_success() {
        let text = resp.text().await.unwrap_or_default();
        bail!("{url} -> HTTP {status}: {}", text.chars().take(400).collect::<String>());
    }

    let mut out = Outcome::default();
    let mut stream = resp.bytes_stream();
    let mut buf = String::new();

    while let Some(chunk) = stream.next().await {
        let bytes = chunk.context("reading SSE stream")?;
        buf.push_str(&String::from_utf8_lossy(&bytes));

        // SSE events are separated by a blank line
        while let Some(pos) = buf.find("\n\n") {
            let event = buf[..pos].to_string();
            buf.drain(..pos + 2);
            for line in event.lines() {
                let Some(data) = line.strip_prefix("data:") else {
                    continue;
                };
                let data = data.trim();
                if data.is_empty() || data == "[DONE]" {
                    continue;
                }
                let Ok(v) = serde_json::from_str::<Value>(data) else {
                    continue;
                };
                if let Some(t) = v.get("timings").filter(|t| !t.is_null()) {
                    out.timings = Some(t.clone());
                }
                if let Some(u) = v.get("usage").filter(|u| !u.is_null()) {
                    out.usage = Some(u.clone());
                }
                if let Some(content) = v
                    .pointer("/choices/0/delta/content")
                    .and_then(|c| c.as_str())
                    .filter(|s| !s.is_empty())
                {
                    if out.ttft_ms.is_none() {
                        out.ttft_ms = Some(t0.elapsed().as_secs_f64() * 1000.0);
                    }
                    out.output.push_str(content);
                    out.self_predicted_n += 1;
                }
            }
        }
    }

    out.total_ms = t0.elapsed().as_secs_f64() * 1000.0;

    // Self-measured fallbacks when the server does not return `timings`
    if let Some(usage) = &out.usage {
        out.self_prompt_n = usage.get("prompt_tokens").and_then(|v| v.as_u64());
        if out.self_predicted_n == 0 {
            if let Some(c) = usage.get("completion_tokens").and_then(|v| v.as_u64()) {
                out.self_predicted_n = c;
            }
        }
    }
    let decode_ms = match out.ttft_ms {
        Some(ttft) => (out.total_ms - ttft).max(1.0),
        None => out.total_ms.max(1.0),
    };
    if out.self_predicted_n > 0 {
        out.self_predicted_tok_s = Some(out.self_predicted_n as f64 / (decode_ms / 1000.0));
    }
    if let (Some(pn), Some(ttft)) = (out.self_prompt_n, out.ttft_ms) {
        if ttft > 0.0 {
            out.self_prompt_tok_s = Some(pn as f64 / (ttft / 1000.0));
        }
    }
    Ok(out)
}
