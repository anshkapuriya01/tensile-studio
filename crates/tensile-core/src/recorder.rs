//! Live recording of a run, shared between the executing task and the UI (which polls snapshots). Port of
//! RunRecorder.swift incl. key redaction.
//!
//! Lifecycle: `set_status(Running)` (or `start()`) when the run begins; `finish()` = succeeded,
//! `mark_failed(e)` = failed, `mark_cancelled()` = cancelled. Each of these finalizes an active run once (closes open
//! tools and requests, estimates usage when the provider reported none, sets the duration). `mark_failed` on a run
//! that already finished turns it into a failure after the fact, like Swift's `markFailed`.
use crate::model::{ApiCall, FileChange, FileChangeKind, RawLine, Run, RunEvent, RunStatus, TokenUsage, ToolCall};
use chrono::Utc;
use parking_lot::Mutex;
use std::sync::Arc;
use std::time::Instant;

// MARK: - <think> splitter

/// Splits a text stream into answer and thinking when a model writes its reasoning inline as <think>…</think>.
/// Tags may be split across chunks; a partial tag at the end of a chunk is held back.
#[derive(Clone, Debug, Default)]
pub struct ThinkSplitter { pub in_think: bool, pending: String }

impl ThinkSplitter {
    const OPEN: &'static str = "<think>";
    const CLOSE: &'static str = "</think>";
    pub fn new() -> Self { Self::default() }

    /// Returns (answer, thinking) text that is safe to emit now.
    pub fn feed(&mut self, chunk: &str) -> (String, String) {
        let (mut text, mut thinking) = (String::new(), String::new());
        let mut s = std::mem::take(&mut self.pending) + chunk;
        while !s.is_empty() {
            let tag = if self.in_think { Self::CLOSE } else { Self::OPEN };
            if let Some(i) = s.find(tag) {
                if self.in_think { thinking.push_str(&s[..i]) } else { text.push_str(&s[..i]) }
                self.in_think = !self.in_think;
                s = s[i + tag.len()..].to_string();
            } else {
                // Hold back a suffix that could be the start of the tag (tags are ASCII, so byte offsets are safe
                // whenever the suffix matches).
                let mut hold = 0;
                for n in (1..tag.len().min(s.len() + 1)).rev() {
                    if n <= s.len() && s.is_char_boundary(s.len() - n) && tag.starts_with(&s[s.len() - n..]) { hold = n; break; }
                }
                let cut = s.len() - hold;
                let emit = &s[..cut];
                if self.in_think { thinking.push_str(emit) } else { text.push_str(emit) }
                self.pending = s[cut..].to_string();
                s.clear();
            }
        }
        (text, thinking)
    }

    pub fn flush(&mut self) -> (String, String) {
        let p = std::mem::take(&mut self.pending);
        if self.in_think { (String::new(), p) } else { (p, String::new()) }
    }
}

// MARK: - usage patch

/// Usage fields to set (or add); None leaves a field alone.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct UsagePatch {
    pub input: Option<i64>,
    pub output: Option<i64>,
    pub reasoning: Option<i64>,
    pub cache_read: Option<i64>,
    pub cache_write: Option<i64>,
}
impl UsagePatch {
    pub fn from_usage(u: &TokenUsage) -> Self {
        UsagePatch { input: Some(u.input), output: Some(u.output), reasoning: Some(u.reasoning), cache_read: Some(u.cache_read), cache_write: Some(u.cache_write) }
    }
}

// MARK: - JSON rendering like Swift's JSONSerialization (.prettyPrinted, .sortedKeys, .withoutEscapingSlashes)

struct SwiftPretty { indent: usize, has_value: bool }
impl serde_json::ser::Formatter for SwiftPretty {
    fn begin_array<W: ?Sized + std::io::Write>(&mut self, w: &mut W) -> std::io::Result<()> { self.indent += 1; self.has_value = false; w.write_all(b"[") }
    fn end_array<W: ?Sized + std::io::Write>(&mut self, w: &mut W) -> std::io::Result<()> {
        self.indent -= 1;
        if self.has_value { w.write_all(b"\n")?; for _ in 0..self.indent { w.write_all(b"  ")?; } }
        w.write_all(b"]")
    }
    fn begin_array_value<W: ?Sized + std::io::Write>(&mut self, w: &mut W, first: bool) -> std::io::Result<()> {
        w.write_all(if first { b"\n" } else { b",\n" })?;
        for _ in 0..self.indent { w.write_all(b"  ")?; }
        Ok(())
    }
    fn end_array_value<W: ?Sized + std::io::Write>(&mut self, _w: &mut W) -> std::io::Result<()> { self.has_value = true; Ok(()) }
    fn begin_object<W: ?Sized + std::io::Write>(&mut self, w: &mut W) -> std::io::Result<()> { self.indent += 1; self.has_value = false; w.write_all(b"{") }
    fn end_object<W: ?Sized + std::io::Write>(&mut self, w: &mut W) -> std::io::Result<()> {
        self.indent -= 1;
        if self.has_value { w.write_all(b"\n")?; for _ in 0..self.indent { w.write_all(b"  ")?; } }
        w.write_all(b"}")
    }
    fn begin_object_key<W: ?Sized + std::io::Write>(&mut self, w: &mut W, first: bool) -> std::io::Result<()> {
        w.write_all(if first { b"\n" } else { b",\n" })?;
        for _ in 0..self.indent { w.write_all(b"  ")?; }
        Ok(())
    }
    fn begin_object_value<W: ?Sized + std::io::Write>(&mut self, w: &mut W) -> std::io::Result<()> { w.write_all(b" : ") }
    fn end_object_value<W: ?Sized + std::io::Write>(&mut self, _w: &mut W) -> std::io::Result<()> { self.has_value = true; Ok(()) }
}

/// Strings as they are, null as "", anything else as pretty JSON with sorted keys (the run-log format of the Swift app).
pub fn render_json(v: &serde_json::Value) -> String {
    match v {
        serde_json::Value::String(s) => s.clone(),
        serde_json::Value::Null => String::new(),
        other => {
            let mut out = Vec::new();
            let mut ser = serde_json::Serializer::with_formatter(&mut out, SwiftPretty { indent: 0, has_value: false });
            use serde::Serialize;
            if other.serialize(&mut ser).is_err() { return other.to_string(); }
            String::from_utf8(out).unwrap_or_default()
        }
    }
}

// MARK: - recorder

struct State {
    run: Run,
    splitter: ThinkSplitter,
    next_event_id: i64,
    next_call_id: i64,
    thinking_start: Option<f64>,
    thinking_end: Option<f64>,
    raw_bytes: usize,
    version: u64,
    finished: bool,
}

struct Inner { state: Mutex<State>, secrets: Mutex<Vec<String>>, t0: Instant }

/// Collects everything that happens during a run. Cheap to clone; thread-safe; the UI reads snapshots.
#[derive(Clone)]
pub struct RunRecorder { inner: Arc<Inner> }

const RAW_BYTE_CAP: usize = 6_000_000;

impl RunRecorder {
    pub fn new(run: Run) -> RunRecorder {
        RunRecorder { inner: Arc::new(Inner {
            state: Mutex::new(State { run, splitter: ThinkSplitter::new(), next_event_id: 1, next_call_id: 1, thinking_start: None,
                                      thinking_end: None, raw_bytes: 0, version: 0, finished: false }),
            secrets: Mutex::new(vec![]), t0: Instant::now(),
        }) }
    }

    pub fn id(&self) -> String { self.inner.state.lock().run.id.clone() }
    /// Seconds since the recorder was created.
    pub fn rel(&self) -> f64 { self.inner.t0.elapsed().as_secs_f64() }

    fn mutate<R>(&self, f: impl FnOnce(&mut State) -> R) -> R {
        let mut g = self.inner.state.lock();
        let r = f(&mut g);
        g.version = g.version.wrapping_add(1);
        r
    }

    fn masked(&self, s: &str) -> String {
        let list = self.inner.secrets.lock();
        if list.is_empty() { return s.to_string(); }
        let mut out = s.to_string();
        for k in list.iter() { if out.contains(k.as_str()) { out = out.replace(k.as_str(), "[redacted]"); } }
        out
    }

    pub fn snapshot(&self) -> Run { self.inner.state.lock().run.clone() }
    /// The snapshot and its version, when it changed since `version`.
    pub fn snapshot_if_changed(&self, version: u64) -> Option<(Run, u64)> {
        let g = self.inner.state.lock();
        if g.version == version { None } else { Some((g.run.clone(), g.version)) }
    }
    pub fn version(&self) -> u64 { self.inner.state.lock().version }

    // MARK: lifecycle

    pub fn start(&self) {
        self.mutate(|s| { s.run.status = RunStatus::Running; s.run.started_at = Utc::now(); });
        self.event("status", "Started", None);
    }

    pub fn set_status(&self, st: RunStatus) {
        match st {
            RunStatus::Running => {
                let was_queued = self.inner.state.lock().run.status == RunStatus::Queued;
                if was_queued { self.start() } else { self.mutate(|s| s.run.status = st) }
            }
            RunStatus::Queued => self.mutate(|s| s.run.status = st),
            RunStatus::Succeeded => self.finish_with(RunStatus::Succeeded, None),
            RunStatus::Failed => self.finish_with(RunStatus::Failed, None),
            RunStatus::Cancelled => self.finish_with(RunStatus::Cancelled, Some("Stopped")),
        }
    }

    /// Finishes an active run as failed, or turns a finished run into a failure after the fact (e.g. a chat model
    /// wrote no files for a task).
    pub fn mark_failed(&self, error: &str) {
        if !self.is_finished() { return self.finish_with(RunStatus::Failed, Some(error)); }
        self.mutate(|s| { s.run.status = RunStatus::Failed; s.run.error = Some(error.to_string()); });
        self.event("error", "Marked failed", Some(error));
    }
    pub fn mark_cancelled(&self) { self.finish_with(RunStatus::Cancelled, Some("Stopped")) }
    /// Finishes the run as succeeded (no-op when it already finished).
    pub fn finish(&self) { self.finish_with(RunStatus::Succeeded, None) }
    pub fn is_finished(&self) -> bool { self.inner.state.lock().finished }

    pub fn finish_with(&self, status: RunStatus, error: Option<&str>) {
        {
            let mut g = self.inner.state.lock();
            if g.finished { return; }
            g.finished = true;
        }
        self.close_thinking_if_open();
        self.close_open_tools(if status == RunStatus::Cancelled { "cancelled" } else { "no result" });
        for id in self.open_call_ids() { self.api_end_inner(id, None, None, None, None); }
        let t = self.rel() * 1000.0;
        self.mutate(|s| {
            let r = &mut s.run;
            r.status = status;
            r.error = error.map(String::from);
            r.ended_at = Some(Utc::now());
            r.duration_ms = Some(t);
            if r.usage.output == 0 && r.usage.input == 0 && r.usage.prompt_total() == 0 {
                // Provider reported nothing: estimate from text length (about 4 characters per token).
                let think = r.thinking.chars().count() as i64;
                let out = (r.text.chars().count() as i64 + think) / 4;
                let inp = (r.full_prompt.chars().count() as i64 + r.system_prompt.as_ref().map(|s| s.chars().count() as i64).unwrap_or(0)) / 4;
                if out > 0 || inp > 0 { r.usage = TokenUsage { input: inp, output: out, reasoning: think / 4, cache_read: 0, cache_write: 0, estimated: true }; }
            }
            if r.generation_ms.is_none() { if let Some(ft) = r.first_token_ms { if t > ft { r.generation_ms = Some(t - ft); } } }
        });
        self.event("status", status.title(), error);
    }

    pub fn first_byte(&self) {
        let t = self.rel() * 1000.0;
        self.mutate(|s| { if s.run.first_byte_ms.is_none() { s.run.first_byte_ms = Some(t); } });
    }
    pub fn first_token(&self) {
        let t = self.rel() * 1000.0;
        self.mutate(|s| { if s.run.first_token_ms.is_none() { s.run.first_token_ms = Some(t); } });
    }

    // MARK: text

    pub fn append_text(&self, s: &str) {
        if s.is_empty() { return; }
        let t = self.rel() * 1000.0;
        self.mutate(|st| {
            if st.run.first_token_ms.is_none() { st.run.first_token_ms = Some(t); }
            st.run.text.push_str(s);
        });
        self.close_thinking_if_open();
    }
    /// Length of the text so far, and a way back to it (a model that drops a half-written message starts over).
    pub fn text_len(&self) -> usize { self.inner.state.lock().run.text.len() }
    pub fn truncate_text(&self, len: usize) { self.mutate(|st| if st.run.text.is_char_boundary(len.min(st.run.text.len())) { st.run.text.truncate(len) }); }
    pub fn append_thinking(&self, s: &str) {
        if s.is_empty() { return; }
        let t = self.rel();
        self.mutate(|st| {
            if st.run.first_token_ms.is_none() { st.run.first_token_ms = Some(t * 1000.0); }
            st.run.thinking.push_str(s);
            if st.thinking_start.is_none() { st.thinking_start = Some(t); }
            st.thinking_end = Some(t);
        });
    }
    /// Text that may contain inline <think> tags.
    pub fn mixed_delta(&self, s: &str) {
        let (text, thinking) = self.inner.state.lock().splitter.feed(s);
        self.append_thinking(&thinking);
        self.append_text(&text);
    }
    pub fn flush_mixed(&self) {
        let (text, thinking) = self.inner.state.lock().splitter.flush();
        self.append_thinking(&thinking);
        self.append_text(&text);
    }
    /// Marks thinking activity when the provider hides the thinking text.
    pub fn mark_thinking(&self) {
        let t = self.rel();
        let mut g = self.inner.state.lock();
        if g.thinking_start.is_none() { g.thinking_start = Some(t); }
        g.thinking_end = Some(t);
    }
    fn close_thinking_if_open(&self) {
        let mut g = self.inner.state.lock();
        if let (Some(s), Some(e)) = (g.thinking_start, g.thinking_end) { g.run.thinking_ms = Some(((e - s) * 1000.0).max(0.0)); }
    }
    pub fn set_final_answer(&self, s: &str) { let s = s.to_string(); self.mutate(|st| st.run.final_answer = Some(s)); }

    // MARK: requests

    /// Starts an API call record; returns its id.
    pub fn api_start(&self, label: &str, method: &str, url: &str, model: Option<&str>) -> i64 { self.api_start_full(label, method, url, model, false) }
    pub fn api_start_full(&self, label: &str, method: &str, url: &str, model: Option<&str>, inferred: bool) -> i64 {
        let t = self.rel();
        self.mutate(|s| {
            let id = s.next_call_id;
            s.next_call_id += 1;
            s.run.api_calls.push(ApiCall { id, label: label.into(), method: method.into(), url: url.into(), model: model.map(String::from), t_start: t,
                t_first_byte: None, t_first_token: None, t_end: None, status: None, usage: None, stop_reason: None, inferred, error: None });
            id
        })
    }
    fn with_call(&self, id: i64, f: impl FnOnce(&mut ApiCall)) {
        self.mutate(|s| { if let Some(c) = s.run.api_calls.iter_mut().find(|c| c.id == id) { f(c) } });
    }
    pub fn api_first_byte(&self, id: i64) { let t = self.rel(); self.with_call(id, |c| { if c.t_first_byte.is_none() { c.t_first_byte = Some(t) } }); }
    /// First generated token of a request. Also the run's first token if none yet.
    pub fn api_first_token(&self, id: i64) {
        let t = self.rel();
        self.mutate(|s| {
            if let Some(c) = s.run.api_calls.iter_mut().find(|c| c.id == id) { if c.t_first_token.is_none() { c.t_first_token = Some(t) } }
            if s.run.first_token_ms.is_none() { s.run.first_token_ms = Some(t * 1000.0) }
        });
    }
    /// Ends a request; `status` None keeps the earlier status (Swift's default is 200, pass Some(200)).
    pub fn api_end(&self, id: i64, status: Option<i64>, usage: Option<TokenUsage>, stop: Option<&str>, error: Option<&str>) {
        self.api_end_inner(id, status, usage, stop, error)
    }
    fn api_end_inner(&self, id: i64, status: Option<i64>, usage: Option<TokenUsage>, stop: Option<&str>, error: Option<&str>) {
        let t = self.rel();
        self.with_call(id, |c| {
            if c.t_end.is_some() { return; }
            c.t_end = Some(t);
            if status.is_some() { c.status = status; }
            if let Some(u) = usage { c.usage = Some(u); }
            if let Some(s) = stop { c.stop_reason = Some(s.into()); }
            if let Some(e) = error { c.error = Some(e.into()); }
        });
    }
    pub fn api_set_model(&self, id: i64, model: Option<&str>) {
        if let Some(m) = model.filter(|m| !m.is_empty()) { let m = m.to_string(); self.with_call(id, |c| c.model = Some(m)); }
    }
    pub fn api_set_usage(&self, id: i64, u: TokenUsage) { self.with_call(id, |c| c.usage = Some(u)); }
    pub fn open_call_ids(&self) -> Vec<i64> {
        self.inner.state.lock().run.api_calls.iter().filter(|c| c.t_end.is_none()).map(|c| c.id).collect()
    }

    // MARK: tools

    pub fn tool_start(&self, id: &str, name: &str, kind: &str, input: &str) {
        let t = self.rel();
        let input = self.masked(input);
        let added = self.mutate(|s| {
            if s.run.tool_calls.iter().any(|c| c.id == id) { return false; }
            s.run.tool_calls.push(ToolCall { id: id.into(), name: name.into(), kind: kind.into(), input: input.clone(), output: None, is_error: false, t_start: t, t_end: None });
            true
        });
        let _ = added;
        let body = if input.chars().count() > 400 { input.chars().take(400).collect::<String>() + "…" } else { input };
        self.event("tool", name, Some(&body));
    }
    pub fn tool_start_json(&self, id: &str, name: &str, kind: &str, input: &serde_json::Value) { self.tool_start(id, name, kind, &render_json(input)) }

    pub fn tool_end(&self, id: &str, output: &str, is_error: bool) {
        let t = self.rel();
        let out = self.masked(output);
        let out = if out.chars().count() > 40_000 { out.chars().take(40_000).collect::<String>() + "\n… (truncated)" } else { out };
        self.mutate(|s| {
            if let Some(c) = s.run.tool_calls.iter_mut().find(|c| c.id == id) {
                if c.t_end.is_some() { return; }
                c.t_end = Some(t);
                c.output = Some(out);
                c.is_error = is_error;
            }
        });
    }
    pub fn tool_end_json(&self, id: &str, output: &serde_json::Value, is_error: bool) { self.tool_end(id, &render_json(output), is_error) }

    pub fn close_open_tools(&self, reason: &str) {
        let ids: Vec<String> = self.inner.state.lock().run.tool_calls.iter().filter(|c| c.t_end.is_none()).map(|c| c.id.clone()).collect();
        for id in ids { self.tool_end(&id, reason, true); }
    }

    // MARK: files

    pub fn file(&self, path: &str, kind: FileChangeKind) { self.file_with_source(path, kind, "agent") }
    /// One entry per path: a write supersedes a read, a file created and then edited stays "created", a delete wins.
    pub fn file_with_source(&self, path: &str, kind: FileChangeKind, source: &str) {
        if path.is_empty() { return; }
        use FileChangeKind::*;
        self.mutate(|s| {
            let Some(f) = s.run.files.iter_mut().find(|f| f.path == path) else {
                s.run.files.push(FileChange { path: path.into(), kind, bytes_before: None, bytes_after: None, diff: None, source: source.into() });
                return;
            };
            match (f.kind, kind) {
                (Read, Read) | (Created, Modified) | (Created, Created) | (Modified, Modified) | (Deleted, Deleted) => {}
                (_, Read) => {}
                _ => f.kind = kind,
            }
        });
    }
    pub fn merge_file_changes(&self, changes: Vec<FileChange>) {
        self.mutate(|s| {
            for c in changes {
                if let Some(i) = s.run.files.iter().position(|f| f.path == c.path) {
                    let old = s.run.files[i].clone();
                    let mut merged = c.clone();
                    merged.source = if old.source == c.source { c.source.clone() } else { format!("{}+{}", old.source, c.source) };
                    if old.kind == FileChangeKind::Created && c.kind == FileChangeKind::Modified { merged.kind = FileChangeKind::Created; }
                    if merged.diff.is_none() { merged.diff = old.diff; }
                    s.run.files[i] = merged;
                    let mut idx = 0;
                    s.run.files.retain(|f| { let keep = f.path != c.path || idx == i; idx += 1; keep });
                } else {
                    s.run.files.push(c);
                }
            }
        });
    }

    // MARK: usage, cost, metadata

    pub fn set_usage(&self, p: &UsagePatch, add: bool) {
        self.mutate(|s| {
            let u = &mut s.run.usage;
            let ap = |cur: &mut i64, v: Option<i64>| { if let Some(v) = v { *cur = if add { *cur + v } else { v } } };
            ap(&mut u.input, p.input); ap(&mut u.output, p.output); ap(&mut u.reasoning, p.reasoning);
            ap(&mut u.cache_read, p.cache_read); ap(&mut u.cache_write, p.cache_write);
            u.estimated = false;
        });
    }
    pub fn add_usage(&self, u: &TokenUsage) { self.set_usage(&UsagePatch::from_usage(u), true) }
    pub fn set_cost(&self, usd: f64, source: &str) { let src = source.to_string(); self.mutate(|s| { s.run.cost_usd = Some(usd); s.run.cost_source = Some(src); }); }
    /// Adds the cost of one more request (agent loops make several).
    pub fn add_cost(&self, usd: f64, source: &str) {
        let src = source.to_string();
        self.mutate(|s| { s.run.cost_usd = Some(s.run.cost_usd.unwrap_or(0.0) + usd); s.run.cost_source = Some(src); });
    }
    pub fn set_env(&self, key: &str, value: &str) {
        if value.is_empty() { return; }
        let v = self.masked(value);
        let k = key.to_string();
        self.mutate(|s| { s.run.environment.insert(k, v); });
    }
    pub fn set_env_opt(&self, key: &str, value: Option<&str>) { if let Some(v) = value { self.set_env(key, v) } }
    pub fn set_env_list(&self, key: &str, values: &[String]) { self.set_env(key, &values.join(", ")) }
    pub fn set_command(&self, cmd: &str) { let c = cmd.to_string(); self.mutate(|s| s.run.command = Some(c)); }
    pub fn set_exit_code(&self, code: i32) { self.mutate(|s| s.run.exit_code = Some(code)); }
    pub fn set_stop_reason(&self, r: Option<&str>) { if let Some(r) = r { let r = r.to_string(); self.mutate(|s| s.run.stop_reason = Some(r)); } }
    pub fn set_generation_ms(&self, ms: f64) { if ms > 0.0 { self.mutate(|s| s.run.generation_ms = Some(ms)); } }
    pub fn set_reported_tps(&self, v: f64) { if v > 0.0 { self.mutate(|s| s.run.reported_tokens_per_second = Some(v)); } }
    pub fn set_thinking_ms(&self, ms: f64) { if ms > 0.0 { self.mutate(|s| s.run.thinking_ms = Some(ms)); } }
    pub fn set_skills_used(&self, v: Vec<String>) { self.mutate(|s| s.run.skills_used = v); }

    pub fn event(&self, kind: &str, title: &str, body: Option<&str>) {
        let t = self.rel();
        let body = body.map(|b| self.masked(b));
        self.mutate(|s| {
            let id = s.next_event_id;
            s.next_event_id += 1;
            s.run.events.push(RunEvent { id, t, kind: kind.into(), title: title.into(), body });
        });
    }

    pub fn raw(&self, stream: &str, text: &str) {
        let t = self.rel();
        let text = self.masked(text);
        self.mutate(|s| {
            if s.raw_bytes >= RAW_BYTE_CAP { s.run.raw_truncated = true; return; }
            s.raw_bytes += text.len();
            s.run.raw_lines.push(RawLine { t, stream: stream.into(), text });
        });
    }

    /// Values (API keys) masked as [redacted] in everything recorded from now on. Values shorter than 8 characters
    /// are ignored (they would mask ordinary words).
    pub fn register_secrets(&self, values: Vec<String>) {
        let mut v: Vec<String> = values.into_iter().filter(|s| s.chars().count() >= 8).collect();
        v.sort_by(|a, b| b.len().cmp(&a.len()).then_with(|| a.cmp(b)));
        v.dedup();
        *self.inner.secrets.lock() = v;
    }
    /// Adds values to the masked set (keeps the ones registered before).
    pub fn add_secrets(&self, values: Vec<String>) {
        let mut all = self.inner.secrets.lock().clone();
        all.extend(values);
        self.register_secrets(all);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::*;

    pub(crate) fn rec() -> RunRecorder {
        let agent = AgentDescriptor::new("a", "a", "f", AgentKind::Local, Backend::OpenAiCompatible, "m", "x");
        RunRecorder::new(Run::new(RunKind::Task, "t", "p", "p", None, agent, "/w", None, None, PermissionMode::WorkspaceWrite))
    }

    #[test]
    fn splits_tags_across_chunks() {
        let mut s = ThinkSplitter::new();
        let (mut text, mut thinking) = (String::new(), String::new());
        for c in ["Hi <thi", "nk>plan ", "steps</th", "ink> answer", " done"] { let (a, b) = s.feed(c); text += &a; thinking += &b; }
        let (a, b) = s.flush(); text += &a; thinking += &b;
        assert_eq!(text, "Hi  answer done");
        assert_eq!(thinking, "plan steps");
        let mut s = ThinkSplitter::new();
        let (a, _) = s.feed("a < b and c");
        let (f, _) = s.flush();
        assert_eq!(a + &f, "a < b and c");
        let mut s = ThinkSplitter::new();
        let (a, _) = s.feed("héllo <");
        assert_eq!(a, "héllo ");
    }

    #[test]
    fn run_logs_mask_keys() {
        let r = rec();
        r.register_secrets(vec!["tvly-SECRETKEY123456".into(), "".into(), "abc".into()]);
        r.raw("stdout", "TAVILY_API_KEY=tvly-SECRETKEY123456");
        r.tool_start_json("1", "terminal", "command", &serde_json::json!({"command": "echo tvly-SECRETKEY123456"}));
        r.tool_end("1", "tvly-SECRETKEY123456\n", false);
        r.event("note", "n", Some("key tvly-SECRETKEY123456"));
        r.set_env("key", "tvly-SECRETKEY123456");
        let run = r.snapshot();
        let all = run.raw_lines.iter().map(|l| l.text.clone()).collect::<String>()
            + &run.tool_calls.iter().map(|c| c.input.clone() + c.output.as_deref().unwrap_or("")).collect::<String>()
            + &run.events.iter().filter_map(|e| e.body.clone()).collect::<String>()
            + &run.environment.values().cloned().collect::<String>();
        assert!(!all.contains("SECRETKEY"), "{all}");
        assert!(all.contains("[redacted]"));
        assert!(run.raw_lines[0].text.starts_with("TAVILY_API_KEY="));
    }

    #[test]
    fn files_merge_and_lifecycle() {
        let r = rec();
        r.set_status(RunStatus::Running);
        r.file("a.txt", FileChangeKind::Read);
        r.file("a.txt", FileChangeKind::Created);
        r.file("a.txt", FileChangeKind::Modified);
        r.file("a.txt", FileChangeKind::Read);
        assert_eq!(r.snapshot().files[0].kind, FileChangeKind::Created);
        r.merge_file_changes(vec![FileChange { path: "a.txt".into(), kind: FileChangeKind::Modified, bytes_before: None, bytes_after: Some(3), diff: Some("d".into()), source: "snapshot".into() }]);
        let f = &r.snapshot().files[0];
        assert_eq!((f.kind, f.source.as_str()), (FileChangeKind::Created, "agent+snapshot"));
        let c = r.api_start("POST", "POST", "u", Some("m"));
        r.tool_start("t1", "terminal", "command", "{}");
        r.append_text("hello world, this is text");
        let v = r.version();
        assert!(r.snapshot_if_changed(v).is_none());
        r.finish();
        let run = r.snapshot();
        assert!(r.snapshot_if_changed(v).is_some());
        assert_eq!(run.status, RunStatus::Succeeded);
        assert!(run.api_calls.iter().find(|x| x.id == c).unwrap().t_end.is_some());
        assert_eq!(run.tool_calls[0].output.as_deref(), Some("no result"));
        assert!(run.usage.estimated && run.usage.output > 0);
        r.mark_failed("no files");
        assert_eq!(r.snapshot().status, RunStatus::Failed);
    }

    #[test]
    fn renders_json_like_swift() {
        let v = serde_json::json!({"b": 1, "a": {"x": [1, "s/t"]}, "e": {}});
        assert_eq!(render_json(&v), "{\n  \"a\" : {\n    \"x\" : [\n      1,\n      \"s/t\"\n    ]\n  },\n  \"b\" : 1,\n  \"e\" : {}\n}");
    }
}
