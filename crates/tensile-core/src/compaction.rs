//! Context compaction, modelled on T3 Code: a thread's history is replaced by a summary when it grows large, either
//! by hand (`/compact` in the reply box, or the Compact button) or automatically before the next message once the
//! context passes a threshold (T3's "Compact" chip, which can be switched to "Keep" for one message).
//!
//! Claude Code compacts natively: Tensile resumes the session with `/compact` (as T3 does through Claude's own
//! command); the CLI writes the summary into the same session and Tensile records it. Every other agent writes the
//! summary itself (Codex resumes its session so the summary is written from the full context; chat models and
//! non-resuming CLIs get the transcript). Later turns then start from the summary instead of the whole history.
//!
//! Inside one run, Tensile's own tool loop also clears old tool outputs once the request grows past a budget
//! (`trim_tool_results_*`), so a 60-step run doesn't resend every file it ever read.
use crate::model::{AgentDescriptor, AgentKind, Backend, Run, RunStatus};
use serde_json::{json, Value};

/// `Run.environment` key that marks a compaction turn; the value is "native" or "summary".
pub const MARKER: &str = "tensile compaction";
pub const NATIVE: &str = "native";
pub const SUMMARY: &str = "summary";
/// What the user types to compact by hand.
pub const COMMAND: &str = "/compact";
/// Environment keys for the context size before and after (tokens).
pub const BEFORE: &str = "context before";
pub const AFTER: &str = "context after";

/// The instruction an agent gets when Tensile asks it for the summary.
pub const SUMMARY_INSTRUCTIONS: &str = "Compact this conversation. Write a summary that lets the work continue in a fresh session that will see \
ONLY your summary, not this conversation. Don't call tools, don't change files, don't ask questions: reply with the summary only, \
in Markdown, with these sections:\n\
1. Requests: everything the user asked for, in order, quoting their exact words for instructions that must be kept.\n\
2. Decisions and constraints: choices made, rules the user set, approaches that were rejected and why.\n\
3. Files: every file created, changed or deleted (path) and what changed in it; key code facts (names, signatures, ports, commands).\n\
4. Problems: errors hit, their causes and fixes; anything still failing.\n\
5. State: what works and is verified, what is unfinished.\n\
6. Next step: what the user expects next.\n\
Be complete but compact (under 1,500 words). Keep paths, names and numbers exact.";

pub fn is_compaction(r: &Run) -> bool { r.environment.contains_key(MARKER) }
pub fn is_native(r: &Run) -> bool { r.environment.get(MARKER).map(String::as_str) == Some(NATIVE) }

/// The summary text a compaction run produced.
pub fn summary_of(r: &Run) -> String { r.answer().trim().to_string() }

/// Claude Code compacts its own session (`/compact`).
pub fn supports_native(agent: &AgentDescriptor) -> bool { agent.backend == Backend::ClaudeCode }

/// The latest successful compaction in a thread (runs oldest first) and the turns after it.
pub fn since_last_compaction(runs: &[Run]) -> (Option<&Run>, Vec<&Run>) {
    let last = runs.iter().rposition(|r| is_compaction(r) && r.status == RunStatus::Succeeded && !summary_of(r).is_empty());
    match last {
        Some(i) => (Some(&runs[i]), runs[i + 1..].iter().filter(|r| !is_compaction(r)).collect()),
        None => (None, runs.iter().filter(|r| !is_compaction(r)).collect()),
    }
}

fn env_i64(r: &Run, k: &str) -> Option<i64> { r.environment.get(k).and_then(|v| v.trim().parse::<i64>().ok()) }

/// Tokens the conversation occupies after this turn: the last model request's prompt plus its output. For a compaction
/// turn, the size after compacting.
pub fn context_tokens(r: &Run) -> i64 {
    if is_compaction(r) {
        return env_i64(r, AFTER).unwrap_or_else(|| (summary_of(r).chars().count() / 4) as i64);
    }
    if let Some(u) = r.api_calls.iter().rev().filter_map(|c| c.usage.as_ref()).find(|u| u.prompt_total() > 0) {
        return u.prompt_total() + u.output;
    }
    // No per-request numbers: the run's total can't be used (it adds up every request of the turn, and a resumed
    // Claude session can report the whole session's total), so estimate from the text.
    ((r.full_prompt.chars().count() + r.system_prompt.as_deref().map(|s| s.chars().count()).unwrap_or(0) + r.answer().chars().count()) / 4) as i64
}

/// The context window Tensile assumes for an agent (tokens).
pub fn context_window(agent: &AgentDescriptor) -> i64 {
    let m = agent.model.to_lowercase();
    if m.contains("[1m]") || m.contains("-1m") { return 1_000_000; }
    match agent.backend {
        Backend::ClaudeCode | Backend::Anthropic => 200_000,
        Backend::Codex => 272_000,
        Backend::GeminiCli | Backend::Gemini => 1_000_000,
        // Grok Build runs many vendors' models (with a cursor.com login): go by the model's family.
        Backend::GrokBuild if m.starts_with("grok") => 256_000,
        Backend::GrokBuild if m.starts_with("claude") => 200_000,
        Backend::GrokBuild if m.starts_with("gemini") => 1_000_000,
        Backend::GrokBuild if m.starts_with("gpt") => 272_000,
        _ if agent.kind == AgentKind::Local || agent.kind == AgentKind::LayerStreaming => 32_768,
        _ => 128_000,
    }
}

/// Compaction never waits past this many tokens, however large the window: every message resends the whole
/// context, so a 1M-token window used to the full costs several times more per message than it needs to.
pub const MAX_BEFORE_COMPACT: i64 = 200_000;

/// The window to assume once a request has been seen: a request larger than the assumed window proves the model
/// has a bigger one (Claude models with 1M context don't say so in their name).
pub fn window_for(agent: &AgentDescriptor, observed: i64) -> i64 {
    let w = context_window(agent);
    if observed > w { 1_000_000.max(observed) } else { w }
}

/// The context size at which a thread is compacted before the next message: `percent` of the window, at most
/// `MAX_BEFORE_COMPACT`. `observed` is the thread's current context size.
pub fn threshold(agent: &AgentDescriptor, percent: i64, observed: i64) -> i64 {
    let p = percent.clamp(20, 95);
    (window_for(agent, observed) * p / 100).min(MAX_BEFORE_COMPACT).max(12_000)
}

/// Has request-level token numbers (so its context size is measured, not estimated).
fn measured(r: &Run) -> bool { r.api_calls.iter().any(|c| c.usage.as_ref().is_some_and(|u| u.prompt_total() > 0)) }

/// A thread's current context size: the newest turn with measured numbers (a stopped turn often has none), back to
/// the last compaction. `runs` oldest first.
pub fn thread_tokens<'a>(runs: impl DoubleEndedIterator<Item = &'a Run>) -> i64 {
    let mut newest: Option<&Run> = None;
    for r in runs.rev() {
        newest.get_or_insert(r);
        if is_compaction(r) && r.status == RunStatus::Succeeded { return context_tokens(r); }
        if measured(r) { return context_tokens(r); }
    }
    newest.map(context_tokens).unwrap_or(0)
}

/// Whether the next message in a thread should compact first (`runs` oldest first).
pub fn should_compact_thread<'a>(runs: impl DoubleEndedIterator<Item = &'a Run> + Clone, agent: &AgentDescriptor, enabled: bool, percent: i64) -> bool {
    let Some(last) = runs.clone().next_back() else { return false };
    let tokens = thread_tokens(runs);
    enabled && !is_compaction(last) && !last.status.is_active() && tokens >= threshold(agent, percent, tokens)
}

/// Whether the next message in a thread should compact first.
pub fn should_compact(last: &Run, agent: &AgentDescriptor, enabled: bool, percent: i64) -> bool {
    let tokens = context_tokens(last);
    enabled && !is_compaction(last) && !last.status.is_active() && tokens >= threshold(agent, percent, tokens)
}

/// System prompt for a summary written from a transcript (agents that can't resume the session).
pub fn transcript_system(previous: Option<&str>, turns: &[(String, String)]) -> String {
    let mut s = String::from("You are Tensile's conversation compactor. You turn a coding conversation into a faithful working summary.\n");
    if let Some(p) = previous.filter(|p| !p.trim().is_empty()) {
        s += &format!("\n# Summary of the conversation before these turns\n{}\n", p.trim());
    }
    s += "\n# Conversation\n";
    let start = turns.len().saturating_sub(24);
    for (req, rep) in &turns[start..] {
        s += &format!("User:\n{}\n\nAssistant:\n{}\n\n", req.trim(), suffix(rep.trim(), 8_000));
    }
    s
}

fn suffix(s: &str, n: usize) -> String {
    let c = s.chars().count();
    if c <= n { s.to_string() } else { format!("[…]\n{}", s.chars().skip(c - n).collect::<String>()) }
}

/// The section later turns get in their system prompt.
pub fn prompt_section(summary: &str) -> String {
    format!("# Summary of the earlier conversation\nOlder turns of this chat were compacted to save context. This summary replaces them; \
treat it as what happened so far.\n\n{}", summary.trim())
}

// MARK: - clearing old tool output inside one run

pub const CLEARED: &str = "[Older tool output cleared by Tensile to save context. Run the tool again if you need it.]";
/// How many of the most recent tool results always stay.
pub const KEEP_RECENT: usize = 6;

/// Rough token count of a request (4 characters per token).
pub fn approx_tokens(messages: &[Value], system: Option<&str>) -> usize {
    serde_json::to_string(messages).map(|s| s.len()).unwrap_or(0) / 4 + system.map(|s| s.len() / 4).unwrap_or(0)
}

/// Budget for one request inside the tool loop before old tool output is cleared.
pub fn loop_budget(agent: &AgentDescriptor) -> usize { (context_window(agent) as usize * 55 / 100).max(16_000) }

/// OpenAI-format messages: replaces the content of all but the newest `keep` tool results (and drops screenshots sent
/// with them) with a short note. Returns how many were cleared.
pub fn trim_tool_results_openai(messages: &mut [Value], keep: usize) -> usize {
    let tool_idx: Vec<usize> = messages.iter().enumerate().filter(|(_, m)| m["role"] == "tool").map(|(i, _)| i).collect();
    let old = tool_idx.len().saturating_sub(keep);
    let cutoff = tool_idx.get(old).copied().unwrap_or(usize::MAX);
    let mut n = 0;
    for &i in &tool_idx[..old] {
        let m = &mut messages[i];
        if m["content"].as_str().is_some_and(|c| c != CLEARED && c.len() > 240) { m["content"] = json!(CLEARED); n += 1; }
    }
    // Screenshot messages (user role, array content with image parts) older than the kept results.
    for (i, m) in messages.iter_mut().enumerate() {
        if i >= cutoff || m["role"] != "user" { continue; }
        if let Some(parts) = m["content"].as_array() {
            if parts.iter().any(|p| p["type"] == "image_url") && parts.iter().all(|p| p["type"] == "image_url" || p["type"] == "text") && i > 0 {
                m["content"] = json!("[Older screenshots cleared by Tensile to save context.]");
                n += 1;
            }
        }
    }
    n
}

/// Anthropic-format messages: the same for `tool_result` blocks (images inside them go too).
pub fn trim_tool_results_anthropic(messages: &mut [Value], keep: usize) -> usize {
    let mut blocks: Vec<(usize, usize)> = vec![];
    for (i, m) in messages.iter().enumerate() {
        if m["role"] != "user" { continue; }
        if let Some(arr) = m["content"].as_array() {
            for (j, b) in arr.iter().enumerate() { if b["type"] == "tool_result" { blocks.push((i, j)); } }
        }
    }
    let old = blocks.len().saturating_sub(keep);
    let mut n = 0;
    for &(i, j) in &blocks[..old] {
        let b = &mut messages[i]["content"][j];
        let big = match &b["content"] { Value::String(s) => s != CLEARED && s.len() > 240, Value::Array(_) => true, _ => false };
        if big { b["content"] = json!(CLEARED); n += 1; }
    }
    n
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::*;

    fn agent(backend: Backend, kind: AgentKind, model: &str) -> AgentDescriptor { AgentDescriptor::new("a:b", "A", "Fam", kind, backend, model, "p") }
    fn run(prompt: &str, answer: &str) -> Run {
        let mut r = Run::new(RunKind::Task, "t", prompt, prompt, None, agent(Backend::ClaudeCode, AgentKind::CliAgent, "default"), "/w", None, None, PermissionMode::WorkspaceWrite);
        r.final_answer = Some(answer.into());
        r.status = RunStatus::Succeeded;
        r
    }

    #[test]
    fn history_starts_at_the_latest_compaction() {
        let mut c = run(COMMAND, "## Summary\nBuilt the hero.");
        c.environment.insert(MARKER.into(), SUMMARY.into());
        let runs = vec![run("a", "1"), run("b", "2"), c, run("c", "3")];
        let (comp, after) = since_last_compaction(&runs);
        assert_eq!(summary_of(comp.unwrap()), "## Summary\nBuilt the hero.");
        assert_eq!(after.iter().map(|r| r.prompt.as_str()).collect::<Vec<_>>(), vec!["c"]);
        // A failed or empty compaction doesn't cut the history.
        let mut bad = run(COMMAND, "");
        bad.environment.insert(MARKER.into(), NATIVE.into());
        let runs = vec![run("a", "1"), bad, run("b", "2")];
        let (comp, after) = since_last_compaction(&runs);
        assert!(comp.is_none());
        assert_eq!(after.len(), 2, "compaction turns themselves are never history");
    }

    #[test]
    fn context_size_and_threshold() {
        let mut r = run("x", "y");
        r.api_calls.push(ApiCall { id: 1, label: "l".into(), method: "POST".into(), url: "u".into(), model: None, t_start: 0.0, t_first_byte: None,
            t_first_token: None, t_end: None, status: None, usage: Some(TokenUsage { input: 10, cache_read: 150_000, cache_write: 2_000, output: 900, ..Default::default() }),
            stop_reason: None, inferred: false, error: None });
        assert_eq!(context_tokens(&r), 152_910);
        let claude = agent(Backend::ClaudeCode, AgentKind::CliAgent, "default");
        assert_eq!(context_window(&claude), 200_000);
        assert_eq!(threshold(&claude, 60, 0), 120_000);
        assert!(should_compact(&r, &claude, true, 60));
        assert!(!should_compact(&r, &claude, false, 60), "off switch");
        assert!(!should_compact(&r, &claude, true, 80));
        // A 514k-token request proves a 1M window (Claude Opus 5.5); compaction still starts by 200k.
        assert_eq!(window_for(&claude, 514_000), 1_000_000);
        assert_eq!(threshold(&claude, 60, 514_000), MAX_BEFORE_COMPACT);
        let mut big = run("x", "y");
        big.api_calls.push(ApiCall { id: 1, label: "l".into(), method: "POST".into(), url: "u".into(), model: None, t_start: 0.0, t_first_byte: None,
            t_first_token: None, t_end: None, status: None, usage: Some(TokenUsage { input: 2, cache_read: 504_917, cache_write: 8_955, output: 5, ..Default::default() }),
            stop_reason: None, inferred: false, error: None });
        assert_eq!(context_tokens(&big), 513_879);
        assert!(should_compact(&big, &claude, true, 95));
        // A stopped turn with no request numbers (and a session-wide total) must not hide or inflate the size.
        let mut stopped = run("z", "");
        stopped.status = RunStatus::Cancelled;
        stopped.usage = TokenUsage { input: 368, cache_read: 56_831_267, ..Default::default() };
        let thread = [r.clone(), big.clone(), stopped];
        assert_eq!(thread_tokens(thread.iter()), 513_879);
        assert!(should_compact_thread(thread.iter(), &claude, true, 60));
        assert!(context_tokens(&thread[2]) < 1_000, "the run total is never used as context");
        let mut c = run(COMMAND, "summary");
        c.environment.insert(MARKER.into(), NATIVE.into());
        c.environment.insert(AFTER.into(), "9681".into());
        assert_eq!(context_tokens(&c), 9681);
        assert!(!should_compact(&c, &claude, true, 20), "never compacts twice in a row");
        assert_eq!(context_window(&agent(Backend::OpenAiCompatible, AgentKind::Local, "qwen")), 32_768);
        assert_eq!(context_window(&agent(Backend::ClaudeCode, AgentKind::CliAgent, "claude-opus-5-5[1m]")), 1_000_000);
        assert_eq!(threshold(&agent(Backend::OpenAiCompatible, AgentKind::Local, "q"), 5, 0), 12_000, "floor and clamp");
    }

    #[test]
    fn old_tool_output_is_cleared_but_recent_stays() {
        let big = "x".repeat(1000);
        let mut m = vec![json!({"role": "system", "content": "s"}), json!({"role": "user", "content": "task"})];
        for i in 0..10 {
            m.push(json!({"role": "assistant", "content": null, "tool_calls": [{"id": format!("c{i}")}]}));
            m.push(json!({"role": "tool", "tool_call_id": format!("c{i}"), "content": big}));
        }
        m.insert(5, json!({"role": "user", "content": [{"type": "text", "text": "Screenshot"}, {"type": "image_url", "image_url": {"url": "data:x"}}]}));
        let before = approx_tokens(&m, None);
        let n = trim_tool_results_openai(&mut m, KEEP_RECENT);
        assert_eq!(n, 4 + 1, "4 old results and one screenshot");
        assert!(approx_tokens(&m, None) < before * 3 / 4);
        let contents: Vec<&str> = m.iter().filter(|x| x["role"] == "tool").map(|x| x["content"].as_str().unwrap()).collect();
        assert!(contents[..4].iter().all(|c| *c == CLEARED) && contents[4..].iter().all(|c| c.len() == 1000));
        assert_eq!(m[1]["content"], "task", "the user's message is never touched");
        assert_eq!(trim_tool_results_openai(&mut m, KEEP_RECENT), 0, "idempotent");

        let mut a = vec![json!({"role": "user", "content": "task"})];
        for i in 0..8 {
            a.push(json!({"role": "assistant", "content": [{"type": "tool_use", "id": format!("t{i}"), "name": "read_file", "input": {}}]}));
            a.push(json!({"role": "user", "content": [{"type": "tool_result", "tool_use_id": format!("t{i}"), "content": big}]}));
        }
        assert_eq!(trim_tool_results_anthropic(&mut a, KEEP_RECENT), 2);
        assert_eq!(a[2]["content"][0]["content"], CLEARED);
        assert_eq!(a[2]["content"][0]["tool_use_id"], "t0", "ids stay so the API still pairs them");
        assert_eq!(a[16]["content"][0]["content"].as_str().unwrap().len(), 1000);
    }

    #[test]
    fn transcript_and_section_text() {
        let s = transcript_system(Some("Earlier summary"), &[("Build it".into(), "Done".into())]);
        assert!(s.contains("Earlier summary") && s.contains("User:\nBuild it\n\nAssistant:\nDone"));
        assert!(prompt_section("S").starts_with("# Summary of the earlier conversation\n"));
        assert!(SUMMARY_INSTRUCTIONS.contains("Don't call tools"));
    }
}
