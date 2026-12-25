//! Data model shared by the engine, the app and the CLI.
//!
//! JSON-compatible with the Swift Tensile Studio: run files (`<workspace>/.tensile/runs/*.json`), settings
//! (`~/Library/Application Support/TensileStudio/settings.json`) and agent descriptors load in both apps.
//! Swift's synthesized Codable needs every non-optional key present, so every field is always written; dates
//! are ISO 8601 without fractional seconds (Swift's `.iso8601` strategy rejects fractions).

use chrono::{DateTime, SecondsFormat, Utc};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

// MARK: - dates

pub mod iso_date {
    use super::*;
    use serde::{Deserializer, Serializer};
    pub fn serialize<S: Serializer>(d: &DateTime<Utc>, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&d.to_rfc3339_opts(SecondsFormat::Secs, true))
    }
    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<DateTime<Utc>, D::Error> {
        let s = String::deserialize(d)?;
        DateTime::parse_from_rfc3339(&s).map(|d| d.with_timezone(&Utc)).map_err(serde::de::Error::custom)
    }
}

pub mod iso_date_opt {
    use super::*;
    use serde::{Deserializer, Serializer};
    pub fn serialize<S: Serializer>(d: &Option<DateTime<Utc>>, s: S) -> Result<S::Ok, S::Error> {
        match d {
            Some(d) => s.serialize_str(&d.to_rfc3339_opts(SecondsFormat::Secs, true)),
            None => s.serialize_none(),
        }
    }
    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Option<DateTime<Utc>>, D::Error> {
        let s: Option<String> = Option::deserialize(d)?;
        match s {
            Some(s) => DateTime::parse_from_rfc3339(&s).map(|d| Some(d.with_timezone(&Utc))).map_err(serde::de::Error::custom),
            None => Ok(None),
        }
    }
}

// MARK: - agents

/// How an agent is reached. Every model on the Mac maps to exactly one backend.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Backend {
    #[serde(rename = "claudeCode")] ClaudeCode,
    #[serde(rename = "codex")] Codex,
    #[serde(rename = "antigravity")] Antigravity,
    #[serde(rename = "opencode")] Opencode,
    #[serde(rename = "geminiCLI")] GeminiCli,
    #[serde(rename = "grokBuild")] GrokBuild,
    #[serde(rename = "grokBot")] GrokBot,
    #[serde(rename = "customCLI")] CustomCli,
    #[serde(rename = "openAICompatible")] OpenAiCompatible,
    #[serde(rename = "ollama")] Ollama,
    #[serde(rename = "anthropic")] Anthropic,
    #[serde(rename = "gemini")] Gemini,
    #[serde(rename = "appleFoundation")] AppleFoundation,
    #[serde(rename = "airllm")] Airllm,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum AgentKind {
    #[serde(rename = "cliAgent")] CliAgent,
    #[serde(rename = "local")] Local,
    #[serde(rename = "onDevice")] OnDevice,
    #[serde(rename = "layerStreaming")] LayerStreaming,
    #[serde(rename = "cloud")] Cloud,
}

impl AgentKind {
    pub const ALL: [AgentKind; 5] = [AgentKind::CliAgent, AgentKind::Local, AgentKind::OnDevice, AgentKind::LayerStreaming, AgentKind::Cloud];
    pub fn title(self) -> &'static str {
        match self {
            AgentKind::CliAgent => "Agent CLIs",
            AgentKind::Local => "Local models",
            AgentKind::OnDevice => "On-device",
            AgentKind::LayerStreaming => "Layer streaming",
            AgentKind::Cloud => "Cloud APIs",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentDescriptor {
    pub id: String,
    pub name: String,
    pub family: String,
    pub kind: AgentKind,
    pub backend: Backend,
    pub model: String,
    #[serde(rename = "providerID")]
    pub provider_id: String,
    #[serde(rename = "baseURL", default, skip_serializing_if = "Option::is_none")]
    pub base_url: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub binary: Option<String>,
    #[serde(default = "yes")]
    pub available: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub status_note: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub command_template: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model_path: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub size_bytes: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub params: Option<String>,
    /// The reasoning efforts it accepts, least to most (see `exec::effort`); empty when there is nothing to choose.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub efforts: Vec<String>,
}

fn yes() -> bool { true }

impl AgentDescriptor {
    pub fn new(id: &str, name: &str, family: &str, kind: AgentKind, backend: Backend, model: &str, provider_id: &str) -> Self {
        AgentDescriptor {
            id: id.into(), name: name.into(), family: family.into(), kind, backend, model: model.into(),
            provider_id: provider_id.into(), base_url: None, binary: None, available: true, status_note: None, detail: None,
            command_template: None, model_path: None, size_bytes: None, params: None, efforts: vec![],
        }
    }
    /// CLI agents read and write files on their own; other models use tools or file blocks.
    pub fn edits_files_natively(&self) -> bool { self.kind == AgentKind::CliAgent }
    pub fn short_name(&self) -> String { if self.model == "default" { self.family.clone() } else { self.name.clone() } }
    /// Chat APIs that support tool calling run in Tensile's agent loop.
    pub fn supports_tools(&self) -> bool {
        matches!(self.backend, Backend::OpenAiCompatible | Backend::Ollama | Backend::Anthropic | Backend::Gemini)
    }
    pub fn prompt_mode(&self) -> PromptMode {
        if self.kind == AgentKind::CliAgent { PromptMode::Cli } else if self.supports_tools() { PromptMode::Tools } else { PromptMode::Plain }
    }
}

/// How an agent works, which decides what its system prompt explains.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PromptMode {
    Tools,
    Cli,
    Plain,
}

impl PromptMode {
    pub fn raw(self) -> &'static str { match self { PromptMode::Tools => "tools", PromptMode::Cli => "cli", PromptMode::Plain => "plain" } }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
pub enum PermissionMode {
    #[serde(rename = "readOnly")] ReadOnly,
    #[default]
    #[serde(rename = "workspaceWrite")] WorkspaceWrite,
    #[serde(rename = "fullAuto")] FullAuto,
}

impl PermissionMode {
    pub const ALL: [PermissionMode; 3] = [PermissionMode::ReadOnly, PermissionMode::WorkspaceWrite, PermissionMode::FullAuto];
    /// The more careful of the two.
    pub fn least(self, other: PermissionMode) -> PermissionMode { Self::ALL.into_iter().find(|m| *m == self || *m == other).unwrap_or(self) }
    pub fn title(self) -> &'static str {
        match self { PermissionMode::ReadOnly => "Read only", PermissionMode::WorkspaceWrite => "Edit workspace", PermissionMode::FullAuto => "Full auto" }
    }
    pub fn explanation(self) -> &'static str {
        match self {
            PermissionMode::ReadOnly => "Agents can read files but not change anything.",
            PermissionMode::WorkspaceWrite => "Agents edit files and run development commands without asking: install, build, test, git, web lookups and dev servers.",
            PermissionMode::FullAuto => "Agents edit files and run any command without asking. Use on folders you can restore.",
        }
    }
}

// MARK: - runs

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum RunKind {
    #[serde(rename = "plan")] Plan,
    #[serde(rename = "task")] Task,
    #[serde(rename = "probe")] Probe,
    #[serde(rename = "importSkills")] ImportSkills,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
pub enum RunStatus {
    #[default]
    #[serde(rename = "queued")] Queued,
    #[serde(rename = "running")] Running,
    #[serde(rename = "succeeded")] Succeeded,
    #[serde(rename = "failed")] Failed,
    #[serde(rename = "cancelled")] Cancelled,
}

impl RunStatus {
    pub fn is_active(self) -> bool { matches!(self, RunStatus::Queued | RunStatus::Running) }
    pub fn title(self) -> &'static str {
        match self { RunStatus::Queued => "Queued", RunStatus::Running => "Running", RunStatus::Succeeded => "Succeeded", RunStatus::Failed => "Failed", RunStatus::Cancelled => "Cancelled" }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum FollowUpKind {
    #[serde(rename = "followUp")] FollowUp,
    #[serde(rename = "correction")] Correction,
    #[serde(rename = "answer")] Answer,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct TokenUsage {
    pub input: i64,
    pub output: i64,
    pub reasoning: i64,
    pub cache_read: i64,
    pub cache_write: i64,
    pub estimated: bool,
}

impl TokenUsage {
    pub fn prompt_total(&self) -> i64 { self.input + self.cache_read + self.cache_write }
    pub fn total(&self) -> i64 { self.prompt_total() + self.output }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ToolCall {
    pub id: String,
    pub name: String,
    pub kind: String,
    pub input: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub output: Option<String>,
    #[serde(default)]
    pub is_error: bool,
    pub t_start: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub t_end: Option<f64>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ApiCall {
    pub id: i64,
    pub label: String,
    pub method: String,
    pub url: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    pub t_start: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub t_first_byte: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub t_first_token: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub t_end: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub status: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub usage: Option<TokenUsage>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stop_reason: Option<String>,
    #[serde(default)]
    pub inferred: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum FileChangeKind { Created, Modified, Deleted, Read }

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FileChange {
    pub path: String,
    pub kind: FileChangeKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bytes_before: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bytes_after: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub diff: Option<String>,
    /// "agent", "snapshot", "file-block"
    pub source: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RunEvent {
    pub id: i64,
    pub t: f64,
    /// status, tool, request, file, error, note, stderr
    pub kind: String,
    pub title: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub body: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RawLine {
    pub t: f64,
    /// stdout, stderr, sse, ndjson
    pub stream: String,
    pub text: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AttachmentKind { Image, Video, Audio, Pdf, Document, Spreadsheet, Presentation, Text, Other }

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Attachment {
    pub name: String,
    pub path: String,
    pub kind: AttachmentKind,
    pub bytes: i64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Run {
    pub id: String,
    pub kind: RunKind,
    pub title: String,
    pub prompt: String,
    pub full_prompt: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub system_prompt: Option<String>,
    pub agent: AgentDescriptor,
    pub workspace_path: String,
    #[serde(rename = "threadID", default, skip_serializing_if = "Option::is_none")]
    pub thread_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub follow_up: Option<FollowUpKind>,
    pub permission: PermissionMode,
    #[serde(default)]
    pub status: RunStatus,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    #[serde(with = "iso_date")]
    pub started_at: DateTime<Utc>,
    #[serde(with = "iso_date_opt", default, skip_serializing_if = "Option::is_none")]
    pub ended_at: Option<DateTime<Utc>>,
    #[serde(default)]
    pub text: String,
    #[serde(default)]
    pub thinking: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub final_answer: Option<String>,
    #[serde(default)]
    pub tool_calls: Vec<ToolCall>,
    #[serde(default)]
    pub api_calls: Vec<ApiCall>,
    #[serde(default)]
    pub events: Vec<RunEvent>,
    #[serde(default)]
    pub raw_lines: Vec<RawLine>,
    #[serde(default)]
    pub raw_truncated: bool,
    #[serde(default)]
    pub files: Vec<FileChange>,
    #[serde(default)]
    pub usage: TokenUsage,
    #[serde(rename = "costUSD", default, skip_serializing_if = "Option::is_none")]
    pub cost_usd: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cost_source: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub command: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub exit_code: Option<i32>,
    #[serde(default)]
    pub environment: BTreeMap<String, String>,
    #[serde(default)]
    pub skills_used: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub attachments: Option<Vec<Attachment>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stop_reason: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub first_byte_ms: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub first_token_ms: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thinking_ms: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub generation_ms: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reported_tokens_per_second: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub duration_ms: Option<f64>,
}

impl Run {
    #[allow(clippy::too_many_arguments)]
    pub fn new(kind: RunKind, title: &str, prompt: &str, full_prompt: &str, system_prompt: Option<String>, agent: AgentDescriptor,
               workspace_path: &str, thread_id: Option<String>, follow_up: Option<FollowUpKind>, permission: PermissionMode) -> Run {
        Run {
            id: Run::new_id(), kind, title: title.into(), prompt: prompt.into(), full_prompt: full_prompt.into(), system_prompt, agent,
            workspace_path: workspace_path.into(), thread_id, follow_up, permission, status: RunStatus::Queued, error: None,
            started_at: Utc::now(), ended_at: None, text: String::new(), thinking: String::new(), final_answer: None,
            tool_calls: vec![], api_calls: vec![], events: vec![], raw_lines: vec![], raw_truncated: false, files: vec![],
            usage: TokenUsage::default(), cost_usd: None, cost_source: None, command: None, exit_code: None,
            environment: BTreeMap::new(), skills_used: vec![], attachments: None, stop_reason: None, first_byte_ms: None,
            first_token_ms: None, thinking_ms: None, generation_ms: None, reported_tokens_per_second: None, duration_ms: None,
        }
    }
    /// `yyyyMMdd-HHmmss-xxxxxx`, like the Swift app.
    pub fn new_id() -> String {
        let now = chrono::Local::now().format("%Y%m%d-%H%M%S");
        let u = uuid::Uuid::new_v4().simple().to_string();
        format!("{now}-{}", &u[..6])
    }
    /// The conversation this run belongs to.
    pub fn thread(&self) -> &str { self.thread_id.as_deref().unwrap_or(&self.id) }
    /// The agent's session to resume (Claude Code and Grok Build session id, Codex thread id).
    pub fn resumable_session(&self) -> Option<String> {
        self.environment.get("session id").or_else(|| self.environment.get("thread id")).cloned()
    }
    /// The answer to show: the final message when the agent reported one, else everything it wrote.
    pub fn answer(&self) -> &str {
        match &self.final_answer { Some(f) if !f.trim().is_empty() => f, _ => &self.text }
    }
    /// What the user added while the run worked, as the model read it.
    pub fn notes(&self) -> impl Iterator<Item = &str> { self.events.iter().filter(|e| e.kind == crate::exec::steer::EVENT).filter_map(|e| e.body.as_deref()) }
    /// Everything the user said in this turn: the prompt and the notes (later turns are told this).
    pub fn request(&self) -> String {
        let said = std::iter::once(self.prompt.as_str()).chain(self.notes()).collect::<Vec<_>>().join("\n\n");
        said + self.environment.get(crate::board::MERGED_CONTEXT).map_or("", String::as_str)
    }
    pub fn tokens_per_second(&self) -> Option<f64> {
        if let Some(r) = self.reported_tokens_per_second { if r > 0.0 { return Some(r); } }
        if self.usage.output <= 0 { return None; }
        if let Some(g) = self.generation_ms { if g > 50.0 { return Some(self.usage.output as f64 / (g / 1000.0)); } }
        if let (Some(d), Some(f)) = (self.duration_ms, self.first_token_ms) { if d - f > 50.0 { return Some(self.usage.output as f64 / ((d - f) / 1000.0)); } }
        None
    }
}

// MARK: - skills

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SkillOrigin { Core, Installed, Imported }

impl SkillOrigin {
    pub fn raw(self) -> &'static str { match self { SkillOrigin::Core => "core", SkillOrigin::Installed => "installed", SkillOrigin::Imported => "imported" } }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Skill {
    pub name: String,
    pub folder: String,
    pub description: String,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default)]
    pub always: bool,
    pub origin: SkillOrigin,
    /// Absolute path of the skill folder.
    pub path: String,
    #[serde(default)]
    pub files: Vec<String>,
    #[serde(default)]
    pub imported_from: Option<String>,
    #[serde(default)]
    pub declared_category: Option<String>,
    #[serde(default)]
    pub source_ref: Option<String>,
    #[serde(default)]
    pub priority: Option<bool>,
    /// The category folder the skill sits in (`creative`), None for top-level skills.
    #[serde(default)]
    pub group: Option<String>,
    /// Path relative to the skills folder, e.g. `creative/anti-slop-web-design`.
    #[serde(default)]
    pub relative_path: Option<String>,
}

impl Skill {
    pub fn id(&self) -> String { format!("{}/{}", self.origin.raw(), self.folder) }
}

/// One earlier message of a thread, for models that keep no session of their own.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ChatTurn {
    /// "user" or "assistant"
    pub role: String,
    pub text: String,
}

/// An image sent inline to a chat model.
#[derive(Clone, Debug, PartialEq)]
pub struct ImagePart {
    pub data: Vec<u8>,
    pub mime: String,
    pub label: String,
}
