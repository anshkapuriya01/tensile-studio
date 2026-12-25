//! Running a prompt with an agent: CLI adapters (Claude Code stream-json, Codex exec --json, Grok Build, Gemini CLI,
//! OpenCode, Antigravity, custom), HTTP adapters with streaming (OpenAI-compatible SSE, Anthropic SSE, Ollama,
//! Gemini), Tensile's tool loop for chat models, and the tools. Ports of Adapters/*.swift, Agent/*.swift.
use crate::model::{AgentDescriptor, Backend, ChatTurn, ImagePart, PermissionMode, RunStatus};
use crate::recorder::RunRecorder;
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

pub mod tools;
pub mod agent_loop;
pub mod cli;
pub mod effort;
pub mod grok;
pub mod grok_bot;
pub mod http;
pub mod local_servers;
pub mod codex_live;
pub mod steer;

#[derive(Clone, Debug)]
pub struct RunRequest {
    pub agent: AgentDescriptor,
    pub prompt: String,
    pub system: Option<String>,
    pub workspace: PathBuf,
    pub permission: PermissionMode,
    /// Wall-clock cap for a CLI agent's process; 0 = none (the default: runs go as long as they need, Stop ends them).
    pub timeout_secs: f64,
    pub api_key: Option<String>,
    pub max_tokens: Option<u32>,
    pub extra_read_dirs: Vec<String>,
    pub allowed_tools: Vec<String>,
    pub images: Vec<ImagePart>,
    pub image_files: Vec<String>,
    pub resume_session_id: Option<String>,
    pub extra_env: BTreeMap<String, String>,
    pub history: Vec<ChatTurn>,
    pub use_tools: bool,
    pub optional_tools: BTreeSet<String>,
    /// The user's connectors; `execute` opens the enabled ones into `hub`.
    pub connectors: Vec<crate::mcp::Connector>,
    pub hub: Option<std::sync::Arc<crate::mcp::Hub>>,
    /// How hard the model should think, one of the agent's `efforts`; None leaves it to the model.
    pub effort: Option<String>,
    /// Notes the user sends while the run works; None = the run takes none.
    pub steer: Option<steer::Steer>,
}

impl RunRequest {
    pub fn new(agent: AgentDescriptor, prompt: String, system: Option<String>, workspace: PathBuf, permission: PermissionMode) -> Self {
        RunRequest { agent, prompt, system, workspace, permission, timeout_secs: 0.0, api_key: None, max_tokens: None,
            extra_read_dirs: vec![], allowed_tools: vec![], images: vec![], image_files: vec![], resume_session_id: None,
            extra_env: BTreeMap::new(), history: vec![], use_tools: true, optional_tools: BTreeSet::new(),
            connectors: vec![], hub: None, effort: None, steer: None }
    }
    /// System and user prompt in one string, for backends without a separate system field.
    pub fn combined_prompt(&self) -> String {
        match &self.system { Some(s) if !s.is_empty() => format!("{s}\n\n{}", self.prompt), _ => self.prompt.clone() }
    }
    pub(crate) fn ws(&self) -> String { self.workspace.to_string_lossy().to_string() }
}

/// Why a run failed.
#[derive(Debug, Clone)]
pub enum ExecError {
    Cancelled,
    Message(String),
    /// Non-2xx response with the server's error message.
    Http { status: u16, message: String },
    /// The request never got a response.
    Transport { connect: bool, timeout: bool, message: String },
}
impl std::fmt::Display for ExecError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ExecError::Cancelled => write!(f, "Stopped"),
            ExecError::Message(m) => write!(f, "{m}"),
            ExecError::Http { status, message } => write!(f, "HTTP {status}: {message}"),
            ExecError::Transport { message, .. } => write!(f, "{message}"),
        }
    }
}
impl std::error::Error for ExecError {}
impl From<reqwest::Error> for ExecError {
    fn from(e: reqwest::Error) -> Self {
        ExecError::Transport { connect: e.is_connect(), timeout: e.is_timeout(), message: e.to_string() }
    }
}
pub(crate) fn err(m: impl Into<String>) -> ExecError { ExecError::Message(m.into()) }
pub type ExecResult<T> = Result<T, ExecError>;

/// Marks the run cancelled when `execute`'s future is dropped before it finished.
struct CancelGuard(Option<RunRecorder>);
impl Drop for CancelGuard {
    fn drop(&mut self) { if let Some(r) = self.0.take() { r.finish_with(RunStatus::Cancelled, Some("Stopped")); } }
}

/// Runs the request to completion, recording everything; sets the final status. Cancel by dropping/aborting the
/// task (the child process is killed and the run is marked cancelled).
pub async fn execute(mut req: RunRequest, rec: RunRecorder) {
    rec.start();
    // Keys never land in the run log.
    let mut secrets: Vec<String> = req.api_key.iter().cloned().collect();
    for (k, v) in &req.extra_env {
        let k = k.to_uppercase();
        if k.ends_with("_KEY") || k.ends_with("TOKEN") || k.ends_with("SECRET") { secrets.push(v.clone()); }
    }
    if !secrets.is_empty() { rec.add_secrets(secrets); }
    if let Some(e) = &req.effort { rec.set_env("effort", e); }
    let mut guard = CancelGuard(Some(rec.clone()));
    // Lives as long as the run: dropping it closes the agent's way to the connectors.
    let _gateway = open_connectors(&mut req, &rec).await;
    let result = dispatch(&req, &rec).await;
    guard.0 = None;
    match result {
        Ok(()) => rec.finish(),
        Err(ExecError::Cancelled) => rec.finish_with(RunStatus::Cancelled, Some("Stopped")),
        Err(e) => rec.finish_with(RunStatus::Failed, Some(&friendly(&e, &req.agent))),
    }
}

/// Connects the run to the user's connectors: `req.hub` for the built-in tool loop, a gateway for agent CLIs. A
/// connector that can't be reached is noted in the run and left out.
async fn open_connectors(req: &mut RunRequest, rec: &RunRecorder) -> Option<crate::mcp::gateway::Gateway> {
    use crate::mcp::{gateway, Hub, Secrets};
    let on: Vec<_> = req.connectors.iter().filter(|c| c.enabled).cloned().collect();
    let cli = req.agent.kind == crate::model::AgentKind::CliAgent;
    if on.is_empty() || !req.use_tools || !(cli || req.agent.supports_tools()) { return None; }
    rec.event("status", "Connecting connectors", Some(&on.iter().map(|c| c.name.as_str()).collect::<Vec<_>>().join(", ")));
    let hub = Hub::open(&on, &req.workspace, req.permission, &req.extra_env).await;
    rec.add_secrets(on.iter().flat_map(|c| Secrets::load(&c.id).values()).collect());
    for (name, why) in &hub.problems { rec.event("error", &format!("{name} isn't available for this run"), Some(why)); }
    if let Some(note) = crate::mcp::prompt_note(&on, &hub, &req.agent) {
        req.system = Some(match req.system.take() { Some(s) => format!("{s}\n\n{note}"), None => note });
    }
    if hub.is_empty() { return None; }
    rec.set_env_list("connectors", &hub.summary().iter().map(|(n, k)| format!("{n} ({k} tools)")).collect::<Vec<_>>());
    let hub = std::sync::Arc::new(hub);
    req.hub = Some(hub.clone());
    if !cli { return None; }
    match gateway::start(hub).await {
        Ok(g) => {
            rec.add_secrets(vec![g.token.clone()]);
            req.extra_env.insert(gateway::URL_VAR.into(), g.url.clone());
            req.extra_env.insert(gateway::TOKEN_VAR.into(), g.token.clone());
            Some(g)
        }
        Err(e) => { rec.event("error", "Connectors aren't available for this run", Some(&e.to_string())); None }
    }
}

async fn dispatch(req: &RunRequest, rec: &RunRecorder) -> ExecResult<()> {
    match req.agent.backend {
        Backend::ClaudeCode => cli::claude_code(req, rec).await,
        Backend::Codex => cli::codex(req, rec).await,
        Backend::Antigravity => cli::antigravity(req, rec).await,
        Backend::Opencode => cli::opencode(req, rec).await,
        Backend::GeminiCli => cli::gemini_cli(req, rec).await,
        Backend::GrokBuild => grok::grok_build(req, rec).await,
        Backend::GrokBot => grok_bot::grok_bot(req, rec).await,
        Backend::CustomCli => cli::custom(req, rec).await,
        Backend::Airllm => cli::airllm(req, rec).await,
        Backend::OpenAiCompatible => http::openai_compatible(req, rec).await,
        Backend::Ollama => http::ollama(req, rec).await,
        Backend::Anthropic => http::anthropic(req, rec).await,
        Backend::Gemini => http::gemini(req, rec).await,
        // Apple's Foundation Models framework is Swift-only; the Rust build lists the model as unavailable.
        Backend::AppleFoundation => Err(err(APPLE_UNAVAILABLE)),
    }
}

pub const APPLE_UNAVAILABLE: &str = "Apple's on-device model needs the Foundation Models framework, which only the Swift app can use. Pick another model.";

pub(crate) fn friendly(e: &ExecError, agent: &AgentDescriptor) -> String {
    match e {
        ExecError::Transport { connect: true, .. } =>
            format!("Nothing answered at {}. Start {} and try again.", agent.base_url.as_deref().unwrap_or("the server"), agent.family),
        ExecError::Transport { timeout: true, .. } => "The model server did not answer in time.".into(),
        other => other.to_string(),
    }
}

/// The server rejected tool calling: answer in plain chat and let Tensile write the returned file blocks.
pub(crate) fn without_tools(req: &RunRequest, rec: &RunRecorder) -> RunRequest {
    let mut r = req.clone();
    rec.event("note", "This model has no tool calling", Some("Answering without tools; Tensile writes the files it returns."));
    rec.set_env("tools", "off");
    r.system = Some(format!("{}\n\n{}", r.system.clone().unwrap_or_default(), plain_delivery(&r.workspace)));
    r.use_tools = false;
    r
}

/// TaskPrompt.plainDelivery: the workspace listing and the file-block format.
pub(crate) fn plain_delivery(ws: &std::path::Path) -> String {
    format!("# Workspace\n{}\n\n# How to deliver files\nTensile writes files for you only from blocks in this exact format:\n<tensile:file path=\"relative/path/from/workspace/root.ext\">\n…the entire new content of the file…\n</tensile:file>\nTo delete a file output <tensile:delete path=\"relative/path.ext\"/>. Write whole files, never diffs; paths are relative to the workspace root; don't wrap the blocks in code fences. After the files, add a short report.",
            workspace_context(ws, 200, 6000))
}

/// WorkspaceScanner.context: the file list plus key files, within a character budget.
fn workspace_context(root: &std::path::Path, max_tree: usize, max_chars: usize) -> String {
    let mut files: Vec<String> = vec![];
    let truncated = crate::workspace::walk(root, 5000, |rel, _, _, _| files.push(rel.to_string()));
    files.sort();
    let mut out = format!("Workspace root: {}\n", root.display());
    if files.is_empty() { out.push_str("The folder is empty. Start the project from scratch here.\n"); return out; }
    out.push_str(&format!("Files ({}{}):\n", files.len(), if truncated { "+" } else { "" }));
    for f in files.iter().take(max_tree) { out.push_str(&format!("  {f}\n")); }
    if files.len() > max_tree { out.push_str(&format!("  … {} more\n", files.len() - max_tree)); }
    let keys = ["README.md", "package.json", "Package.swift", "pyproject.toml", "requirements.txt", "Cargo.toml", "go.mod", "tsconfig.json",
                "vite.config.ts", "next.config.js", "Dockerfile", "AGENTS.md", "CLAUDE.md", ".env.example"];
    let mut budget = max_chars as i64 - out.chars().count() as i64;
    for f in files.iter().filter(|f| !f.contains('/') && keys.contains(&f.as_str())) {
        if budget <= 400 { break; }
        let Some(text) = crate::workspace::read_text(&root.join(f), 12_000) else { continue };
        let clipped: String = text.chars().take((budget - 200).min(6000) as usize).collect();
        out.push_str(&format!("\n--- {f} ---\n{clipped}\n"));
        budget -= (clipped.chars().count() + f.len() + 12) as i64;
    }
    out
}

// MARK: - Commands agents may run without asking

/// "Edit workspace" has to let agents do a developer's normal work: install dependencies, build, test, run the
/// app to check it, use git and look things up on the web.
pub const DEV_COMMANDS: &[&str] = &[
    // look around
    "ls", "cat", "head", "tail", "wc", "find", "grep", "rg", "which", "pwd", "echo", "printf", "test", "file", "stat",
    "du", "tree", "sort", "uniq", "diff", "cut", "tr", "sed", "awk", "jq", "date", "env", "basename", "dirname", "realpath", "cd",
    // files
    "mkdir", "touch", "cp", "mv", "rm", "chmod", "ln", "tar", "unzip", "zip",
    // JavaScript
    "npm", "npx", "pnpm", "yarn", "bun", "bunx", "node", "deno", "corepack", "tsc", "vite", "next", "astro", "nuxt",
    "eslint", "prettier", "jest", "vitest", "playwright",
    // other stacks
    "python", "python3", "/usr/bin/python3", "pip", "pip3", "uv", "uvx", "poetry", "pytest", "ruff", "go", "cargo", "rustc", "swift",
    "xcodebuild", "make", "cmake", "bundle", "ruby", "rails", "php", "composer", "java", "gradle", "mvn", "dotnet",
    "docker", "docker-compose", "brew",
    // run and check the app
    "curl", "wget", "lsof", "ps", "kill", "pkill", "sleep", "open", "git", "gh",
    // images and video
    "ffmpeg", "ffprobe", "sips", "cwebp", "avifenc", "magick", "convert",
];

/// `Bash(<cmd>:*)` for every development command (Claude Code and Grok Build read the same rule syntax).
pub fn dev_tools_allowed_bash() -> Vec<String> { DEV_COMMANDS.iter().map(|c| format!("Bash({c}:*)")).collect() }

/// Claude Code allow-list for "Edit workspace" (DevTools.claudeAllowed).
pub fn dev_tools_allowed() -> Vec<String> {
    ["Read", "Write", "Edit", "MultiEdit", "NotebookEdit", "Glob", "Grep", "LS", "TodoWrite", "Task", "WebFetch", "WebSearch", "Skill"]
        .iter().map(|s| s.to_string())
        .chain(dev_tools_allowed_bash())
        .collect()
}

// MARK: - loose JSON helpers (JSON.string/int/double/bool of the Swift app)

pub(crate) mod j {
    use serde_json::Value;
    pub fn s<'a>(v: &'a Value, k: &str) -> Option<&'a str> { v.get(k).and_then(|x| x.as_str()) }
    /// String, or a number rendered as text (like NSNumber.stringValue).
    pub fn st(v: &Value, k: &str) -> Option<String> {
        match v.get(k)? { Value::String(s) => Some(s.clone()), Value::Number(n) => Some(n.to_string()), Value::Bool(b) => Some(b.to_string()), _ => None }
    }
    pub fn i(v: &Value, k: &str) -> Option<i64> { int(v.get(k)?) }
    pub fn int(v: &Value) -> Option<i64> {
        match v { Value::Number(n) => n.as_i64().or_else(|| n.as_f64().map(|f| f as i64)), Value::String(s) => s.trim().parse().ok(), Value::Bool(b) => Some(*b as i64), _ => None }
    }
    pub fn f(v: &Value, k: &str) -> Option<f64> {
        match v.get(k)? { Value::Number(n) => n.as_f64(), Value::String(s) => s.trim().parse().ok(), _ => None }
    }
    pub fn b(v: &Value, k: &str) -> Option<bool> {
        match v.get(k)? { Value::Bool(b) => Some(*b), Value::Number(n) => n.as_f64().map(|x| x != 0.0), _ => None }
    }
    pub fn arr<'a>(v: &'a Value, k: &str) -> &'a [Value] { v.get(k).and_then(|x| x.as_array()).map(|a| a.as_slice()).unwrap_or(&[]) }
    pub fn strs(v: &Value, k: &str) -> Vec<String> { arr(v, k).iter().filter_map(|x| x.as_str().map(String::from)).collect() }
    pub fn obj<'a>(v: &'a Value, k: &str) -> &'a Value { v.get(k).filter(|x| x.is_object()).unwrap_or(&Value::Null) }
    pub fn present(v: &Value, k: &str) -> bool { v.get(k).map(|x| !x.is_null()).unwrap_or(false) }
}

pub(crate) fn b64(data: &[u8]) -> String {
    use base64::Engine;
    base64::engine::general_purpose::STANDARD.encode(data)
}

pub(crate) fn short_uuid() -> String { uuid::Uuid::new_v4().to_string() }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn edit_workspace_allows_development_commands_and_web() {
        let a = dev_tools_allowed();
        for t in ["Bash(npm:*)", "Bash(npx:*)", "Bash(python3:*)", "Bash(git:*)", "Bash(ls:*)", "Bash(lsof:*)", "WebFetch", "WebSearch"] {
            assert!(a.contains(&t.to_string()), "{t}");
        }
    }
}
