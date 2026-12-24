//! Streaming HTTP (one shared reqwest client, incremental line/SSE parsing) and the plain chat adapters:
//! OpenAI-compatible, Ollama, Anthropic and Gemini. Port of Adapters/HTTPAdapters.swift and JSONAndHTTP.swift.
use super::agent_loop::{self, AnStep, OaStep};
use super::{err, j, ExecError, ExecResult, RunRequest};
use crate::model::AgentKind;
use crate::recorder::{RunRecorder, UsagePatch};
use futures_util::StreamExt;
use once_cell::sync::Lazy;
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::time::Duration;

pub const ANTHROPIC_VERSION: &str = "2023-06-01";

/// One client for every request: connection pooling, HTTP/2 and TLS sessions are reused.
pub static CLIENT: Lazy<reqwest::Client> = Lazy::new(|| {
    reqwest::Client::builder()
        .connect_timeout(Duration::from_secs(10))
        // An idle timeout, not a total one: reqwest resets it after every successful read, so a stream that keeps
        // sending is never cut however long it runs. 15 minutes of silence covers a local server loading a model.
        // No `.timeout()` is set on streaming requests.
        .read_timeout(Duration::from_secs(900))
        .pool_idle_timeout(Duration::from_secs(90))
        .tcp_nodelay(true)
        .user_agent(concat!("TensileStudio/", env!("CARGO_PKG_VERSION")))
        .build()
        .expect("http client")
});

/// Splits a byte stream into lines (LF, CR stripped) without copying more than one partial line.
#[derive(Default)]
pub struct LineSplitter { buf: Vec<u8> }
impl LineSplitter {
    pub fn push(&mut self, chunk: &[u8], mut f: impl FnMut(&str) -> ExecResult<bool>) -> ExecResult<bool> {
        let mut start = 0;
        // Fast path: no buffered partial line, scan the chunk in place.
        let data: std::borrow::Cow<[u8]> = if self.buf.is_empty() { std::borrow::Cow::Borrowed(chunk) } else {
            self.buf.extend_from_slice(chunk);
            std::borrow::Cow::Owned(std::mem::take(&mut self.buf))
        };
        while let Some(pos) = data[start..].iter().position(|&b| b == b'\n') {
            let mut line = &data[start..start + pos];
            if line.last() == Some(&b'\r') { line = &line[..line.len() - 1]; }
            start += pos + 1;
            if !f(&String::from_utf8_lossy(line))? { return Ok(false); }
        }
        self.buf.extend_from_slice(&data[start..]);
        Ok(true)
    }
    pub fn finish(&mut self, mut f: impl FnMut(&str) -> ExecResult<bool>) -> ExecResult<bool> {
        if self.buf.is_empty() { return Ok(true); }
        let rest = std::mem::take(&mut self.buf);
        f(String::from_utf8_lossy(&rest).trim_end_matches('\r'))
    }
}

/// The payload of an SSE `data:` line.
pub fn sse_data(line: &str) -> Option<&str> { line.strip_prefix("data:").map(|d| d.trim()) }

pub fn error_message(text: &str) -> String {
    if let Ok(o) = serde_json::from_str::<Value>(text) {
        if let Some(m) = o.get("error").and_then(|e| e.get("message")).and_then(|m| m.as_str()) { return m.into(); }
        if let Some(m) = j::st(&o, "error") { return m; }
        if let Some(m) = j::st(&o, "message") { return m; }
    }
    text.chars().take(600).collect()
}

pub fn post_json(url: &str, body: &Value, headers: &BTreeMap<String, String>) -> reqwest::RequestBuilder {
    let mut r = CLIENT.post(url).header("content-type", "application/json").body(serde_json::to_vec(body).unwrap_or_default());
    for (k, v) in headers { r = r.header(k.as_str(), v.as_str()); }
    r
}

/// Sends a request and calls `on_line` for every line of the response body as it streams in; `on_line` returns
/// false to stop. Non-2xx responses become `ExecError::Http` with the server's message.
pub async fn stream_lines(req: reqwest::RequestBuilder, on_response: impl FnOnce(&reqwest::Response),
                          mut on_line: impl FnMut(&str) -> ExecResult<bool>) -> ExecResult<()> {
    let resp = req.send().await?;
    on_response(&resp);
    let status = resp.status();
    if !status.is_success() {
        let mut body = Vec::new();
        let mut s = resp.bytes_stream();
        while let Some(chunk) = s.next().await {
            let Ok(c) = chunk else { break };
            body.extend_from_slice(&c);
            if body.len() > 16_000 { break; }
        }
        return Err(ExecError::Http { status: status.as_u16(), message: error_message(&String::from_utf8_lossy(&body)) });
    }
    let mut stream = resp.bytes_stream();
    let mut lines = LineSplitter::default();
    while let Some(chunk) = stream.next().await {
        let chunk = chunk?;
        if !lines.push(&chunk, &mut on_line)? { return Ok(()); }
    }
    lines.finish(&mut on_line)?;
    Ok(())
}

pub async fn get_json(url: &str, headers: &[(&str, &str)], timeout_secs: f64) -> ExecResult<Value> {
    let mut r = CLIENT.get(url).timeout(Duration::from_secs_f64(timeout_secs));
    for (k, v) in headers { r = r.header(*k, *v); }
    let resp = r.send().await?;
    let status = resp.status();
    let bytes = resp.bytes().await?;
    if !status.is_success() { return Err(ExecError::Http { status: status.as_u16(), message: error_message(&String::from_utf8_lossy(&bytes)) }); }
    serde_json::from_slice(&bytes).map_err(|e| err(format!("Invalid JSON from {url}: {e}")))
}

/// True when the server answers below 500.
pub async fn reachable(url: &str, timeout_secs: f64) -> bool {
    match CLIENT.get(url).timeout(Duration::from_secs_f64(timeout_secs)).send().await {
        Ok(r) => r.status().as_u16() < 500,
        Err(_) => false,
    }
}

fn trim_slash(s: &str) -> String { s.trim_end_matches('/').to_string() }
fn bearer(key: &Option<String>) -> BTreeMap<String, String> {
    let mut h = BTreeMap::new();
    if let Some(k) = key.as_ref().filter(|k| !k.is_empty()) { h.insert("authorization".into(), format!("Bearer {k}")); }
    h
}

pub(crate) fn user_message_openai(req: &RunRequest) -> Value {
    if req.images.is_empty() { return json!({"role": "user", "content": req.prompt}); }
    let mut parts = vec![json!({"type": "text", "text": req.prompt})];
    for i in &req.images { parts.push(json!({"type": "image_url", "image_url": {"url": format!("data:{};base64,{}", i.mime, super::b64(&i.data))}})); }
    json!({"role": "user", "content": parts})
}

pub(crate) fn openai_messages(req: &RunRequest) -> Vec<Value> {
    let mut m = vec![];
    if let Some(s) = req.system.as_ref().filter(|s| !s.is_empty()) { m.push(json!({"role": "system", "content": s})); }
    for t in &req.history { m.push(json!({"role": t.role, "content": t.text})); }
    m.push(user_message_openai(req));
    m
}

pub(crate) fn openai_usage(u: &Value) -> crate::model::TokenUsage {
    let details = j::obj(u, "prompt_tokens_details");
    let cached = j::i(details, "cached_tokens").or_else(|| j::i(u, "prompt_cache_hit_tokens")).unwrap_or(0);
    let reasoning = j::i(j::obj(u, "completion_tokens_details"), "reasoning_tokens").unwrap_or(0);
    crate::model::TokenUsage { input: (j::i(u, "prompt_tokens").unwrap_or(0) - cached).max(0), output: j::i(u, "completion_tokens").unwrap_or(0),
        reasoning, cache_read: cached, cache_write: j::i(details, "cache_write_tokens").unwrap_or(0), estimated: false }
}

// MARK: - OpenAI-compatible Chat Completions

/// Adds the chosen effort the way the provider spells it.
pub(crate) fn openai_effort(req: &RunRequest, body: &mut Value) {
    let Some(e) = &req.effort else { return };
    if req.agent.provider_id == "openrouter" { body["reasoning"] = json!({"effort": e}); } else { body["reasoning_effort"] = json!(e); }
}

pub async fn openai_compatible(req: &RunRequest, rec: &RunRecorder) -> ExecResult<()> {
    let ep = super::local_servers::endpoint(&req.agent, Some(rec)).await?;
    let mut r = req.clone();
    if let Some(m) = ep.model.filter(|m| !m.is_empty()) { r.agent.model = m; }
    if r.use_tools {
        let model = r.agent.model.clone();
        if agent_loop::openai(&r, rec, &ep.base, &model, bearer(&r.api_key)).await? { return Ok(()); }
        r = super::without_tools(&r, rec);
    }
    openai_stream(&r, rec, &ep.base).await
}

async fn openai_stream(req: &RunRequest, rec: &RunRecorder, base: &str) -> ExecResult<()> {
    let url = format!("{}/chat/completions", trim_slash(base));
    let mut body = json!({"model": req.agent.model, "messages": openai_messages(req), "stream": true, "stream_options": {"include_usage": true}});
    if let Some(m) = req.max_tokens { body["max_tokens"] = json!(m); }
    openai_effort(req, &mut body);
    let mut headers = bearer(&req.api_key);
    if req.agent.provider_id == "openrouter" { body["usage"] = json!({"include": true}); headers.insert("X-Title".into(), "Tensile Studio".into()); }
    rec.set_command(&format!("POST {url}  model={}", req.agent.model));
    rec.set_env("endpoint", &url);
    let call = rec.api_start("POST /chat/completions", "POST", &url, Some(&req.agent.model));
    let mut step = OaStep::new(call, true);
    let res = stream_lines(post_json(&url, &body, &headers), |resp| {
        rec.first_byte(); rec.api_first_byte(call);
        if let Some(rid) = resp.headers().get("x-request-id").and_then(|v| v.to_str().ok()) { rec.set_env("request id", rid); }
    }, |line| {
        let Some(data) = sse_data(line) else { return Ok(true) };
        rec.raw("sse", data);
        step.on_data(data, rec)
    }).await;
    if let Err(ExecError::Http { status, message }) = &res {
        rec.api_end(call, Some(*status as i64), None, None, Some(message));
        return Err(err(format!("{} {status}: {message}", req.agent.family)));
    }
    res?;
    rec.flush_mixed();
    if let Some(u) = &step.usage {
        rec.set_usage(&UsagePatch::from_usage(&openai_usage(u)).with_reasoning_if_positive(), false);
        if let Some(c) = j::f(u, "cost") { rec.set_cost(c, "provider"); }
    }
    if req.agent.kind == AgentKind::Local { rec.set_cost(0.0, "local"); }
    rec.set_stop_reason(step.finish.as_deref());
    let usage = rec.snapshot().usage;
    rec.api_end(call, Some(200), Some(usage), step.finish.as_deref(), None);
    Ok(())
}

impl UsagePatch {
    /// Leaves reasoning untouched when the provider reported none (Swift passes nil for 0).
    pub(crate) fn with_reasoning_if_positive(mut self) -> Self { if self.reasoning == Some(0) { self.reasoning = None; } self }
}

// MARK: - Ollama native API

pub async fn ollama(req: &RunRequest, rec: &RunRecorder) -> ExecResult<()> {
    let base = req.agent.base_url.clone().unwrap_or_else(|| "http://127.0.0.1:11434".into()).trim_matches('/').to_string();
    let mut req = req.clone();
    if req.use_tools {
        // Ollama's OpenAI-compatible endpoint supports tool calling.
        let model = req.agent.model.clone();
        if agent_loop::openai(&req, rec, &format!("{base}/v1"), &model, BTreeMap::new()).await? { rec.set_cost(0.0, "local"); return Ok(()); }
        req = super::without_tools(&req, rec);
    }
    let url = format!("{base}/api/chat");
    let mut messages = vec![];
    if let Some(s) = req.system.as_ref().filter(|s| !s.is_empty()) { messages.push(json!({"role": "system", "content": s})); }
    for t in &req.history { messages.push(json!({"role": t.role, "content": t.text})); }
    let mut user = json!({"role": "user", "content": req.prompt});
    if !req.images.is_empty() { user["images"] = json!(req.images.iter().map(|i| super::b64(&i.data)).collect::<Vec<_>>()); }
    messages.push(user);
    let mut options = json!({});
    if let Some(m) = req.max_tokens { options["num_predict"] = json!(m); }
    let mut body = json!({"model": req.agent.model, "messages": messages, "stream": true, "options": options});
    if let Some(e) = &req.effort { body["think"] = json!(e); }
    rec.set_command(&format!("POST {url}  model={}", req.agent.model));
    let call = rec.api_start("POST /api/chat", "POST", &url, Some(&req.agent.model));
    let mut last: Option<Value> = None;
    let res = stream_lines(post_json(&url, &body, &BTreeMap::new()), |_| { rec.first_byte(); rec.api_first_byte(call); }, |line| {
        rec.raw("ndjson", line);
        let Ok(ev) = serde_json::from_str::<Value>(line) else { return Ok(true) };
        if let Some(e) = j::s(&ev, "error") { return Err(err(format!("Ollama: {e}"))); }
        let msg = j::obj(&ev, "message");
        if let Some(t) = j::s(msg, "thinking").filter(|t| !t.is_empty()) { rec.api_first_token(call); rec.append_thinking(t); }
        if let Some(c) = j::s(msg, "content").filter(|t| !t.is_empty()) { rec.api_first_token(call); rec.mixed_delta(c); }
        if j::b(&ev, "done") == Some(true) { last = Some(ev); }
        Ok(true)
    }).await;
    if let Err(ExecError::Http { status, message }) = &res {
        rec.api_end(call, Some(*status as i64), None, None, Some(message));
        return Err(err(format!("Ollama {status}: {message}")));
    }
    res?;
    rec.flush_mixed();
    if let Some(l) = last {
        let eval_count = j::i(&l, "eval_count").unwrap_or(0);
        let eval_ns = j::f(&l, "eval_duration").unwrap_or(0.0);
        rec.set_usage(&UsagePatch { input: Some(j::i(&l, "prompt_eval_count").unwrap_or(0)), output: Some(eval_count), reasoning: None, cache_read: Some(0), cache_write: Some(0) }, false);
        if eval_ns > 0.0 { rec.set_generation_ms(eval_ns / 1e6); rec.set_reported_tps(eval_count as f64 / (eval_ns / 1e9)); }
        if let Some(load) = j::f(&l, "load_duration") { rec.set_env("model load", &format!("{:.0} ms", load / 1e6)); }
        rec.set_stop_reason(j::s(&l, "done_reason"));
    }
    rec.set_cost(0.0, "local");
    let usage = rec.snapshot().usage;
    rec.api_end(call, Some(200), Some(usage), None, None);
    Ok(())
}

// MARK: - Anthropic Messages API

/// Plain text, or image blocks followed by the text when images are attached.
pub(crate) fn anthropic_content(req: &RunRequest) -> Value {
    if req.images.is_empty() { return json!(req.prompt); }
    let mut v: Vec<Value> = req.images.iter().map(|i| json!({"type": "image", "source": {"type": "base64", "media_type": i.mime, "data": super::b64(&i.data)}})).collect();
    v.push(json!({"type": "text", "text": req.prompt}));
    Value::Array(v)
}

pub async fn anthropic(req: &RunRequest, rec: &RunRecorder) -> ExecResult<()> {
    let Some(key) = req.api_key.clone().filter(|k| !k.is_empty()) else { return Err(err("Add an Anthropic API key in Settings.")) };
    if req.use_tools { return agent_loop::anthropic(req, rec, &key).await; }
    let base = req.agent.base_url.clone().unwrap_or_else(|| "https://api.anthropic.com".into()).trim_matches('/').to_string();
    let url = format!("{base}/v1/messages");
    let mut messages: Vec<Value> = req.history.iter().map(|t| json!({"role": t.role, "content": t.text})).collect();
    messages.push(json!({"role": "user", "content": anthropic_content(req)}));
    let mut body = json!({"model": req.agent.model, "max_tokens": req.max_tokens.unwrap_or(32000), "stream": true, "messages": messages});
    if let Some(s) = req.system.as_ref().filter(|s| !s.is_empty()) { body["system"] = json!(s); }
    if let Some(e) = &req.effort { body["output_config"] = json!({"effort": e}); }
    let headers: BTreeMap<String, String> = [("x-api-key".to_string(), key), ("anthropic-version".to_string(), ANTHROPIC_VERSION.to_string())].into();
    rec.set_command(&format!("POST {url}  model={}", req.agent.model));
    let call = rec.api_start("POST /v1/messages", "POST", &url, Some(&req.agent.model));
    let mut step = AnStep::new(call, true);
    let res = stream_lines(post_json(&url, &body, &headers), |resp| {
        rec.first_byte(); rec.api_first_byte(call);
        if let Some(rid) = resp.headers().get("request-id").and_then(|v| v.to_str().ok()) { rec.set_env("request id", rid); }
    }, |line| {
        let Some(data) = sse_data(line) else { return Ok(true) };
        rec.raw("sse", data);
        step.on_data(data, rec)
    }).await;
    if let Err(ExecError::Http { status, message }) = &res {
        rec.api_end(call, Some(*status as i64), None, None, Some(message));
        return Err(err(format!("Anthropic {status}: {message}")));
    }
    res?;
    rec.set_stop_reason(step.stop.as_deref());
    let usage = rec.snapshot().usage;
    rec.api_end(call, Some(200), Some(usage), step.stop.as_deref(), None);
    Ok(())
}

// MARK: - Google Gemini API

pub async fn gemini(req: &RunRequest, rec: &RunRecorder) -> ExecResult<()> {
    let Some(key) = req.api_key.clone().filter(|k| !k.is_empty()) else { return Err(err("Add a Gemini API key in Settings.")) };
    let base = req.agent.base_url.clone().unwrap_or_else(|| "https://generativelanguage.googleapis.com/v1beta".into()).trim_matches('/').to_string();
    let model = req.agent.model.replace("models/", "");
    let mut req = req.clone();
    if req.use_tools {
        // Gemini's OpenAI-compatible endpoint supports tool calling.
        let h: BTreeMap<String, String> = [("authorization".to_string(), format!("Bearer {key}"))].into();
        if agent_loop::openai(&req, rec, &format!("{base}/openai"), &model, h).await? { return Ok(()); }
        req = super::without_tools(&req, rec);
    }
    let url = format!("{base}/models/{model}:streamGenerateContent?alt=sse");
    let mut parts = vec![json!({"text": req.prompt})];
    for i in &req.images { parts.push(json!({"inline_data": {"mime_type": i.mime, "data": super::b64(&i.data)}})); }
    let mut contents: Vec<Value> = req.history.iter().map(|t| json!({"role": if t.role == "assistant" { "model" } else { "user" }, "parts": [{"text": t.text}]})).collect();
    contents.push(json!({"role": "user", "parts": parts}));
    let mut body = json!({"contents": contents});
    if let Some(s) = req.system.as_ref().filter(|s| !s.is_empty()) { body["systemInstruction"] = json!({"parts": [{"text": s}]}); }
    let thinking_model = regex::Regex::new(r"gemini-(2\.5|[3-9])").unwrap().is_match(&model);
    if thinking_model {
        let mut gen = json!({"thinkingConfig": {"includeThoughts": true}});
        if let Some(m) = req.max_tokens { gen["maxOutputTokens"] = json!(m); }
        body["generationConfig"] = gen;
    } else if let Some(m) = req.max_tokens { body["generationConfig"] = json!({"maxOutputTokens": m}); }
    rec.set_command(&format!("POST …/models/{model}:streamGenerateContent"));
    let call = rec.api_start("POST :streamGenerateContent", "POST", &url, Some(&model));
    let headers: BTreeMap<String, String> = [("x-goog-api-key".to_string(), key)].into();
    let (mut usage, mut finish): (Option<Value>, Option<String>) = (None, None);
    let res = stream_lines(post_json(&url, &body, &headers), |_| { rec.first_byte(); rec.api_first_byte(call); }, |line| {
        let Some(data) = sse_data(line) else { return Ok(true) };
        rec.raw("sse", data);
        let Ok(ev) = serde_json::from_str::<Value>(data) else { return Ok(true) };
        let cand = j::arr(&ev, "candidates").first().cloned().unwrap_or(Value::Null);
        for p in j::arr(j::obj(&cand, "content"), "parts") {
            let Some(t) = j::s(p, "text").filter(|t| !t.is_empty()) else { continue };
            rec.api_first_token(call);
            if j::b(p, "thought") == Some(true) { rec.append_thinking(t) } else { rec.append_text(t) }
        }
        if let Some(f) = j::s(&cand, "finishReason") { finish = Some(f.into()); }
        if ev.get("usageMetadata").map(|u| u.is_object()).unwrap_or(false) { usage = ev.get("usageMetadata").cloned(); }
        Ok(true)
    }).await;
    if let Err(ExecError::Http { status, message }) = &res {
        rec.api_end(call, Some(*status as i64), None, None, Some(message));
        return Err(err(format!("Gemini {status}: {message}")));
    }
    res?;
    if let Some(u) = usage {
        let cached = j::i(&u, "cachedContentTokenCount").unwrap_or(0);
        let thoughts = j::i(&u, "thoughtsTokenCount").unwrap_or(0);
        rec.set_usage(&UsagePatch { input: Some((j::i(&u, "promptTokenCount").unwrap_or(0) - cached).max(0)),
            output: Some(j::i(&u, "candidatesTokenCount").unwrap_or(0) + thoughts), reasoning: Some(thoughts), cache_read: Some(cached), cache_write: Some(0) }, false);
    }
    rec.set_stop_reason(finish.as_deref());
    let u = rec.snapshot().usage;
    rec.api_end(call, Some(200), Some(u), finish.as_deref(), None);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn line_splitter_handles_any_chunking() {
        let input = b"data: a\r\n\r\ndata: {\"x\":\"\xc3\xa9\"}\ndata: tail";
        for size in 1..input.len() {
            let mut sp = LineSplitter::default();
            let mut got = vec![];
            for c in input.chunks(size) { sp.push(c, |l| { got.push(l.to_string()); Ok(true) }).unwrap(); }
            sp.finish(|l| { got.push(l.to_string()); Ok(true) }).unwrap();
            assert_eq!(got, vec!["data: a", "", "data: {\"x\":\"é\"}", "data: tail"], "chunk size {size}");
        }
    }

    #[test]
    fn error_messages() {
        assert_eq!(error_message(r#"{"error":{"message":"bad tools"}}"#), "bad tools");
        assert_eq!(error_message(r#"{"error":"nope"}"#), "nope");
        assert_eq!(error_message("plain"), "plain");
    }
}
