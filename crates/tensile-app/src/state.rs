//! App state and behaviour, a port of AppStore.swift (+Git, +Models). Everything slow runs on the tokio runtime
//! through `Bg`; results come back as jobs applied in `poll()` at the start of each frame.
use crate::bridge::{self, fallback, g, or, Bg, Job, SettingsIo};
use eframe::egui;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tensile_core as tc;
use tc::permissions::{ControlDecision, ControlKind, ControlPolicy, ControlRequest};
use tc::recorder::RunRecorder;
use tc::settings::StudioSettings;
use tc::skills::SkillCategory;
use tc::{AgentDescriptor, AgentKind, Attachment, AttachmentKind, Backend, ChatTurn, FileChangeKind, FollowUpKind, PermissionMode, PromptMode, Run, RunKind, RunStatus, Skill};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Section { Home, Changes, Pulls, Runs, Library, Connectors, Cloud, Video, Settings }
impl Section {
    pub const NAV: [Section; 8] = [Section::Home, Section::Changes, Section::Pulls, Section::Runs, Section::Library, Section::Connectors, Section::Cloud, Section::Video];
    pub fn title(self) -> &'static str {
        match self { Section::Home => "Home", Section::Changes => "Changes", Section::Pulls => "Pull requests", Section::Runs => "Runs", Section::Library => "Library", Section::Connectors => "Connectors", Section::Cloud => "Cloud connect", Section::Video => "Video Editing", Section::Settings => "Settings" }
    }
    pub fn glyph(self) -> &'static str {
        match self { Section::Home => "⌂", Section::Changes => "±", Section::Pulls => "⇄", Section::Runs => "≋", Section::Library => "▤", Section::Connectors => "⧉", Section::Cloud => "◎", Section::Video => "🎬", Section::Settings => "⚙" }
    }
    pub fn shortcut(self) -> &'static str {
        match self { Section::Home => "⌘1", Section::Changes => "⌘2", Section::Pulls => "⌘3", Section::Runs => "⌘4", Section::Library => "⌘5", Section::Connectors => "⌘6", Section::Cloud => "⌘7", Section::Video => "⌘8", Section::Settings => "⌘," }
    }
    pub fn needs_project(self) -> bool { matches!(self, Section::Changes | Section::Pulls | Section::Runs) }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum LibraryTab { Skills, Tools, Models, Usage }
impl LibraryTab { pub const ALL: [LibraryTab; 4] = [LibraryTab::Skills, LibraryTab::Tools, LibraryTab::Models, LibraryTab::Usage];
    pub fn title(self) -> &'static str { match self { LibraryTab::Skills => "Skills", LibraryTab::Tools => "Tools", LibraryTab::Models => "Models", LibraryTab::Usage => "Usage" } } }

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum RunTab { Overview, Output, Thinking, Timeline, Requests, Tools, Files, Prompt, Environment, Raw }
impl RunTab {
    pub const ALL: [RunTab; 10] = [RunTab::Overview, RunTab::Output, RunTab::Thinking, RunTab::Timeline, RunTab::Requests, RunTab::Tools, RunTab::Files, RunTab::Prompt, RunTab::Environment, RunTab::Raw];
    pub fn title(self) -> &'static str {
        match self { RunTab::Overview => "Overview", RunTab::Output => "Output", RunTab::Thinking => "Thinking", RunTab::Timeline => "Timeline", RunTab::Requests => "Requests",
            RunTab::Tools => "Tools", RunTab::Files => "Files", RunTab::Prompt => "Prompt", RunTab::Environment => "Environment", RunTab::Raw => "Raw" }
    }
}

/// One conversation: indices into `State::runs`, oldest first.
#[derive(Clone, Debug)]
pub struct ThreadInfo { pub id: String, pub runs: Vec<usize>, pub live: bool, pub pending: Option<String> }

#[derive(Clone, Debug)]
pub struct CorrectionContext {
    pub thread_id: String, pub kind: FollowUpKind, pub request: String, pub model_said: String,
    pub question: Option<String>, pub agent_name: String, pub text: String,
}

#[derive(Clone, Debug, PartialEq)]
pub enum DevPhase { Installing, Starting, Running, Failed(String), Stopped }
pub struct DevState { pub title: String, pub phase: DevPhase, pub url: Option<String>, pub logs: Vec<String>, pub opened: bool, stop: Option<std::sync::mpsc::Sender<()>> }
impl DevState { pub fn active(&self) -> bool { matches!(self.phase, DevPhase::Installing | DevPhase::Starting | DevPhase::Running) } }

pub struct Toast { pub text: String, pub error: bool, pub born: Instant, pub glyph: &'static str }

#[derive(Clone, Copy, PartialEq, Eq)]
enum Finish { Root, FollowUp, Probe, Compaction }

struct Launch {
    kind: RunKind, title: String, user_prompt: String, system: Option<String>, prompt: String, agent: AgentDescriptor,
    permission: PermissionMode, thread_id: Option<String>, follow_up: Option<FollowUpKind>, resume: Option<String>,
    skills_used: Vec<String>, ws: PathBuf, extra_read_dirs: Vec<String>, extra_env: BTreeMap<String, String>,
    apply_file_blocks: bool, history: Vec<ChatTurn>, use_tools: bool, attachments: Vec<Attachment>, optional_tools: BTreeSet<String>,
    finish: Finish,
    /// A compaction turn: its kind (native or summary) and the context size before it.
    compaction: Option<(&'static str, i64)>,
    /// The chat that started this one by finishing.
    started_after: Option<String>,
}

/// What a message carries besides its words, when it doesn't come from the box on screen.
pub(crate) type Carried = (Vec<Attachment>, PermissionMode);

/// What a tool costs to use.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Cost { Free, FreeTier, Paid }
impl Cost {
    pub fn label(self) -> &'static str { match self { Cost::Free => "Free", Cost::FreeTier => "Free tier", Cost::Paid => "Paid plan" } }
}
/// Whether its source code is open (with the licence) or closed.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Source { Open(&'static str), Closed }
impl Source {
    pub fn label(self) -> String { match self { Source::Open(l) => format!("Open source, {l}"), Source::Closed => "Closed source".into() } }
}

pub struct ToolInfo {
    pub id: &'static str, pub name: &'static str, pub blurb: &'static str, pub binary: &'static str, pub homepage: &'static str,
    pub group: &'static str, pub install: &'static [&'static str], pub sign_in: Option<&'static str>,
    pub cost: Cost, pub source: Source, pub price: &'static str,
}
pub const TOOL_GROUPS: [&str; 4] = ["Coding agents", "Local model apps", "Agent add-ons", "Helpers"];
pub const TOOLS: [ToolInfo; 14] = [
    ToolInfo { id: "claude", name: "Claude Code", blurb: "Anthropic's coding agent. Edits files, runs commands, uses your Claude plan.", binary: "claude", homepage: "https://docs.anthropic.com/en/docs/claude-code", group: "Coding agents", install: &["npm", "install", "-g", "@anthropic-ai/claude-code"], sign_in: Some("claude"),
        cost: Cost::Paid, source: Source::Closed, price: "Needs a Claude Pro or Max plan, or Anthropic API credits." },
    ToolInfo { id: "codex", name: "Codex CLI", blurb: "OpenAI's coding agent. Works with a ChatGPT plan or an API key.", binary: "codex", homepage: "https://github.com/openai/codex", group: "Coding agents", install: &["npm", "install", "-g", "@openai/codex"], sign_in: Some("codex login"),
        cost: Cost::Paid, source: Source::Open("Apache-2.0"), price: "The CLI is free and open source; using it needs a paid ChatGPT plan (Plus or higher) or OpenAI API credits." },
    ToolInfo { id: "gemini", name: "Gemini CLI", blurb: "Google's open-source agent with a free daily allowance.", binary: "gemini", homepage: "https://github.com/google-gemini/gemini-cli", group: "Coding agents", install: &["npm", "install", "-g", "@google/gemini-cli"], sign_in: Some("gemini"),
        cost: Cost::FreeTier, source: Source::Open("Apache-2.0"), price: "Free daily allowance with a personal Google account; paid Google plans and API keys raise the limits." },
    ToolInfo { id: "opencode", name: "OpenCode", blurb: "Open-source agent that talks to almost any model provider.", binary: "opencode", homepage: "https://opencode.ai", group: "Coding agents", install: &["npm", "install", "-g", "opencode-ai"], sign_in: Some("opencode auth login"),
        cost: Cost::Free, source: Source::Open("MIT"), price: "Free. Use its free models, local models, or your own provider keys and plans." },
    ToolInfo { id: "antigravity", name: "Antigravity CLI", blurb: "Google's agent CLI (agy) running the Gemini models; it updates itself.", binary: "agy", homepage: "https://antigravity.google", group: "Coding agents", install: &["bash", "-c", "curl -fsSL https://antigravity.google/cli/install.sh | bash"], sign_in: Some("agy"),
        cost: Cost::FreeTier, source: Source::Closed, price: "Sign in with a Google account; usage limits apply, and Google AI plans raise them." },
    ToolInfo { id: "grok", name: "Grok Build", blurb: "xAI's coding agent. Signed in with cursor.com it runs every model your Cursor plan offers (Grok, Composer, Claude, GPT, Gemini, Kimi, GLM...); it updates itself.", binary: "grok", homepage: "https://x.ai/cli", group: "Coding agents", install: &["bash", "-c", "curl -fsSL https://x.ai/cli/install.sh | bash"], sign_in: Some("grok login"),
        cost: Cost::Paid, source: Source::Closed, price: "Needs a SuperGrok or X Premium plan, a Cursor plan (sign in with cursor.com), or xAI API credits. Some models need extra credits." },
    ToolInfo { id: "ollama", name: "Ollama", blurb: "Runs open models locally with one command per model.", binary: "ollama", homepage: "https://ollama.com", group: "Local model apps", install: &["brew", "install", "ollama"], sign_in: None,
        cost: Cost::Free, source: Source::Open("MIT"), price: "Free. Models run on this Mac; its optional cloud models are paid." },
    ToolInfo { id: "lmstudio", name: "LM Studio", blurb: "Desktop app to download and serve local models.", binary: "lms", homepage: "https://lmstudio.ai", group: "Local model apps", install: &["brew", "install", "--cask", "lm-studio"], sign_in: None,
        cost: Cost::Free, source: Source::Closed, price: "Free for home and work use; the app itself is not open source." },
    ToolInfo { id: "markitdown", name: "MarkItDown", blurb: "Microsoft's converter from PDF, Word, PowerPoint, Excel, EPUB, HTML and YouTube links to Markdown. Tensile converts attached documents with it and every agent can call it. Installed by default into a private environment.", binary: "markitdown", homepage: tc::markdown::HOMEPAGE, group: "Agent add-ons", install: &["uv", "pip", "install", "markitdown[all]"], sign_in: None,
        cost: Cost::Free, source: Source::Open("MIT"), price: "Free. Runs on this Mac; YouTube transcripts need only the link." },
    ToolInfo { id: "obscura", name: "Obscura", blurb: "A headless browser built for AI agents: starts in milliseconds and uses a fraction of Chrome's memory. Agents browse, read, click and screenshot with it instead of Chrome (Settings > Browser engine). Installed by default.", binary: "obscura", homepage: tc::obscura::HOMEPAGE, group: "Agent add-ons", install: &[], sign_in: None,
        cost: Cost::Free, source: Source::Open("Apache-2.0"), price: "Free. Runs on this Mac; no account." },
    ToolInfo { id: "ponytail", name: "Ponytail", blurb: "Makes agents reuse what the project already has (helpers, components, the standard library) before writing new code, so the same code isn't written twice. Adds ponytail-review and ponytail-audit skills.", binary: "", homepage: tc::ponytail::HOMEPAGE, group: "Agent add-ons", install: &[], sign_in: None,
        cost: Cost::Free, source: Source::Open("MIT"), price: "Free. Prompts only; nothing runs in the background." },
    ToolInfo { id: "rust-anything", name: "Rust Anything", blurb: "Ports code to Rust and proves it behaves the same (record, diff, gate). Tensile's default porting tool; agents use it only when you call Rust Anything in your message.", binary: "rust-anything", homepage: "https://github.com/erkamyaman/rust-anything", group: "Agent add-ons", install: &["npm", "install", "-g", "rust-anything"], sign_in: None,
        cost: Cost::Free, source: Source::Open("MIT or Apache-2.0"), price: "Free." },
    ToolInfo { id: "gh", name: "GitHub CLI", blurb: "Needed for pull requests, cloning your repos and publishing projects.", binary: "gh", homepage: "https://cli.github.com", group: "Helpers", install: &["brew", "install", "gh"], sign_in: Some("gh auth login"),
        cost: Cost::Free, source: Source::Open("MIT"), price: "Free." },
    ToolInfo { id: "node", name: "Node.js", blurb: "Needed to install the agent CLIs above.", binary: "node", homepage: "https://nodejs.org", group: "Helpers", install: &["brew", "install", "node"], sign_in: None,
        cost: Cost::Free, source: Source::Open("MIT"), price: "Free." },
];

/// The install line shown for a tool.
pub fn install_line(t: &ToolInfo) -> String {
    match t.id {
        "rust-anything" => "npm install -g rust-anything (or cargo install)".into(),
        "markitdown" => format!("uv venv + uv pip install 'markitdown[all]' into {} (or python3 -m venv)", bridge::tilde(&tc::markdown::venv_dir().to_string_lossy())),
        "ponytail" => format!("downloads its skills from github.com/{} into {}", tc::ponytail::REPO, bridge::tilde(&tc::ponytail::group_dir().to_string_lossy())),
        "obscura" => format!("downloads the release for this Mac from github.com/{} (SHA-256 checked) into {}", tc::obscura::REPO, bridge::tilde(&tc::obscura::dir().to_string_lossy())),
        "antigravity" => t.install[2].into(),
        _ => t.install.join(" "),
    }
}

pub const IMAGE_MODELS: [(&str, &str); 5] = [
    ("gpt-image-2.5-flare", "GPT Image 2.5 Flare (fast, high quality)"), ("gpt-image-2.6-flare", "GPT Image 2.6 Flare (newest)"),
    ("gpt-image-2.5-sunburst", "GPT Image 2.5 Sunburst (precise)"), ("gpt-image-2", "GPT Image 2"), ("gpt-image-1-mini", "GPT Image 1 Mini (cheapest)"),
];

/// (keychain account, name, env key, hint) for the cloud providers, used until core's list is available.
pub const CLOUD_FALLBACK: [(&str, &str, &str, &str); 8] = [
    ("anthropic", "Anthropic", "ANTHROPIC_API_KEY", "sk-ant-…"), ("openai", "OpenAI", "OPENAI_API_KEY", "sk-…"), ("gemini", "Google Gemini", "GEMINI_API_KEY", "AIza…"),
    ("openrouter", "OpenRouter", "OPENROUTER_API_KEY", "sk-or-…"), ("groq", "Groq", "GROQ_API_KEY", "gsk_…"), ("deepseek", "DeepSeek", "DEEPSEEK_API_KEY", "sk-…"),
    ("mistral", "Mistral", "MISTRAL_API_KEY", ""), ("xai", "xAI", "XAI_API_KEY", "xai-…"),
];
/// (account, name, env key, hint, purpose, signup)
pub const SERVICE_FALLBACK: [(&str, &str, &str, &str, &str, &str); 9] = [
    ("search.tavily", "Tavily", "TAVILY_API_KEY", "tvly-…", "Web search", "https://app.tavily.com"),
    ("search.brave", "Brave Search", "BRAVE_SEARCH_API_KEY", "BSA…", "Web search", "https://api-dashboard.search.brave.com"),
    ("search.exa", "Exa", "EXA_API_KEY", "", "Web search", "https://dashboard.exa.ai"),
    ("search.serper", "Serper (Google)", "SERPER_API_KEY", "", "Web search", "https://serper.dev"),
    ("search.firecrawl", "Firecrawl", "FIRECRAWL_API_KEY", "fc-…", "Web search and page extraction", "https://firecrawl.dev"),
    ("search.jina", "Jina Reader", "JINA_API_KEY", "jina_…", "Page extraction (works without a key, faster with one)", "https://jina.ai/reader"),
    ("service.github", "GitHub token", "GITHUB_TOKEN", "ghp_… or github_pat_…", "GitHub API from scripts (gh uses its own login)", "https://github.com/settings/tokens"),
    ("service.replicate", "Replicate", "REPLICATE_API_TOKEN", "r8_…", "Image and video models", "https://replicate.com/account/api-tokens"),
    ("service.elevenlabs", "ElevenLabs", "ELEVENLABS_API_KEY", "", "Voice and audio", "https://elevenlabs.io"),
];

#[derive(Clone, Debug)]
pub struct KeyRowInfo { pub account: String, pub name: String, pub env_key: String, pub hint: String, pub purpose: String, pub signup: String }

pub struct State {
    pub bg: Bg,
    rx: Receiver<Job>,
    pub settings: StudioSettings,
    saved_settings: StudioSettings,
    pub section: Section,
    pub workspace: Option<PathBuf>,

    pub agents: Vec<AgentDescriptor>,
    pub discovering: bool,
    /// When the agent and model list was last found: it is looked up again on focus after 30 minutes, so newly
    /// released models show up without a restart.
    pub agents_found_at: Option<Instant>,
    pub skills: Vec<Skill>,
    pub skill_cat: HashMap<String, SkillCategory>,

    pub runs: Vec<Run>,
    runs_version: u64,
    threads_cache: (u64, Vec<ThreadInfo>),
    recorders: HashMap<String, (RunRecorder, u64)>,
    cancels: HashMap<String, tokio::sync::oneshot::Sender<()>>,
    /// What you told each running agent while it works, by run id (only agents that can read it mid-turn).
    pub(crate) steers: HashMap<String, tc::exec::steer::Steer>,
    /// Links between chats and chats that wait for another, by project (see `flow`).
    pub(crate) boards: HashMap<PathBuf, tc::board::Board>,
    /// The new chat's prompt waits for this chat (or waiting chat) to finish.
    pub start_after: Option<String>,
    pub selected_run: Option<String>,
    pub selected_thread: Option<String>,
    pub correction: Option<CorrectionContext>,
    pub dev: HashMap<String, DevState>,

    pub composer: String,
    pub composer_attachments: Vec<PathBuf>,
    pub actor_id: Option<String>,
    pub composer_new_project: bool,
    pub follow_text: HashMap<String, String>,
    pub follow_agent: HashMap<String, String>,
    pub focus_composer: bool,

    pub git_status: Option<tc::git::GitStatus>,
    pub git_log: Vec<tc::git::GitCommit>,
    pub git_busy: Option<String>,
    pub selected_change: Option<String>,
    pub change_diff: Option<(String, String)>,
    pub commit_message: String,

    pub library_tab: LibraryTab,
    pub tool_busy: HashSet<String>,
    pub tool_logs: HashMap<String, Vec<String>>,
    pub tool_installed: HashMap<String, Option<String>>,
    /// Installed vs newest version of each agent CLI (Library > Tools), from the last check.
    pub cli_versions: HashMap<String, tc::cli_versions::CliVersion>,
    /// When the agent CLIs were last checked for updates (at launch, then every six hours).
    pub cli_checked: Option<Instant>,
    pub skill_filter: Option<SkillCategory>,
    pub selected_skill: Option<String>,
    pub skill_body: Option<(String, String)>,
    pub usage_today: Option<Vec<tc::usage::DayUsage>>,

    pub control_requests: Vec<ControlRequest>,
    pub toasts: Vec<Toast>,

    pub show_explorer: bool,
    pub preview: Option<(PathBuf, Option<String>)>,
    pub tree: HashMap<PathBuf, Vec<tc::workspace::TreeEntry>>,
    pub expanded: HashSet<PathBuf>,
    tree_loading: HashSet<PathBuf>,
    pub explorer_filter: String,
    pub all_files: Option<(PathBuf, Vec<String>)>,

    pub show_new_project: bool,
    pub new_project_name: String,
    pub new_project_git: bool,
    pub show_clone: bool,
    pub clone_spec: String,
    pub cloning: Option<String>,

    pub memory_text: Option<(String, String)>,
    pub memory_msg: Option<(String, bool)>,
    pub key_present: HashMap<String, bool>,
    pub key_input: HashMap<String, String>,
    pub cloud_keys: Vec<KeyRowInfo>,
    pub service_keys: Vec<KeyRowInfo>,
    pub search_provider: Option<String>,
    pub policies: Vec<(ControlKind, ControlPolicy)>,
    pub grant_count: usize,
    pub browser_app: Option<Option<String>>,
    pub cua_driver: Option<Option<String>>,

    pub run_tab: RunTab,
    pub runs_filter: usize,
    pub raw_filter: usize,
    pub fonts_loaded: usize,
    settings_loaded_for_view: bool,

    pub ov: crate::features::Overlays,
    pub pr: crate::features::PrState,
    pub sug: crate::features::SuggestState,
    pub quotas: Vec<tc::usage::CliQuota>,
    pub quotas_loading: bool,
    /// (mtime secs, size bytes) of the previewed file, for the highlight cache key and the size limit.
    pub preview_meta: Option<(u64, u64)>,
    pub assessments: Option<(Option<tc::advisor::MachineInfo>, HashMap<String, tc::advisor::ModelAssessment>)>,
    pub assessing: bool,

    /// Rename dialog: (root run id, text being edited).
    pub rename: Option<(String, String)>,
    /// A message waiting for its thread's compaction to finish: (kind, text, agent id, what it carries).
    pub(crate) pending_after_compact: HashMap<String, (FollowUpKind, String, Option<String>, Option<Carried>)>,
    /// Threads whose next message keeps the full history (the Compact chip switched to Keep).
    pub keep_full: HashSet<String>,
    pub upd: crate::updater::UpdateState,
    pub cloud: crate::cloud::CloudState,
    /// The Connectors screen.
    pub mcp: crate::views::connectors::Model,
    pub video: crate::video::Video,
    /// When a clipboard paste was last turned into attachments (so the key release doesn't attach it twice).
    pub paste_handled: Option<Instant>,
    /// The terminal drawer under the open screen (⌘J), and whether it should take keyboard focus this frame.
    pub terminal: crate::terminal::TerminalPanel,
    pub show_terminal: bool,
    pub terminal_focus: bool,
    /// Runs of projects other than the open one (keyed by canonical path): chats the iPhone works on while the Mac
    /// shows something else, and live runs of a project the Mac switched away from. Loaded from disk on demand.
    pub away: HashMap<PathBuf, Vec<Run>>,
    /// The attachment viewer (photos, video, audio, PDFs, documents) when one is open.
    pub viewer: Option<crate::views::viewer::Viewer>,
    /// Plan limits were asked of the CLIs themselves since launch (Claude Code, Codex, Grok Build).
    pub quotas_live_at: Option<Instant>,
    /// Usage chart range in Library > Usage, and the ledger entries it draws from (last ~13 months).
    pub usage_range: tc::usage::Granularity,
    pub usage_entries: Option<Vec<tc::usage::UsageEntry>>,
    /// Settings page shown (index into settings::PAGES).
    pub settings_page: usize,
    pub was_focused: bool,
}

impl State {
    pub fn new(ctx: &egui::Context) -> State {
        let rt = Arc::new(tokio::runtime::Builder::new_multi_thread().enable_all().worker_threads(4).thread_name("tensile-rt").build().expect("tokio runtime"));
        let (tx, rx) = channel::<Job>();
        let bg = Bg { rt, tx, ctx: ctx.clone() };
        let settings = StudioSettings::load_any();
        let mut s = State {
            bg, rx, saved_settings: settings.clone(), settings, section: Section::Home, workspace: None,
            agents: vec![], discovering: false, agents_found_at: None, skills: vec![], skill_cat: HashMap::new(),
            runs: vec![], runs_version: 1, threads_cache: (0, vec![]), recorders: HashMap::new(), cancels: HashMap::new(),
            steers: HashMap::new(), boards: HashMap::new(), start_after: None,
            selected_run: None, selected_thread: None, correction: None, dev: HashMap::new(),
            composer: String::new(), composer_attachments: vec![], actor_id: None, composer_new_project: false,
            follow_text: HashMap::new(), follow_agent: HashMap::new(), focus_composer: true,
            git_status: None, git_log: vec![], git_busy: None, selected_change: None, change_diff: None, commit_message: String::new(),
            library_tab: LibraryTab::Skills, tool_busy: HashSet::new(), tool_logs: HashMap::new(), tool_installed: HashMap::new(), cli_versions: HashMap::new(), cli_checked: None,
            skill_filter: None, selected_skill: None, skill_body: None, usage_today: None,
            control_requests: vec![], toasts: vec![], show_explorer: true, preview: None, tree: HashMap::new(), expanded: HashSet::new(),
            tree_loading: HashSet::new(), explorer_filter: String::new(), all_files: None,
            show_new_project: false, new_project_name: String::new(), new_project_git: true, show_clone: false, clone_spec: String::new(), cloning: None,
            memory_text: None, memory_msg: None, key_present: HashMap::new(), key_input: HashMap::new(), cloud_keys: vec![], service_keys: vec![],
            search_provider: None, policies: vec![], grant_count: 0, browser_app: None, cua_driver: None,
            run_tab: RunTab::Overview, runs_filter: 0, raw_filter: 0, fonts_loaded: 0, settings_loaded_for_view: false,
            ov: Default::default(), pr: Default::default(), sug: Default::default(), quotas: vec![], quotas_loading: false, preview_meta: None,
            assessments: None, assessing: false,
            rename: None, pending_after_compact: HashMap::new(), keep_full: HashSet::new(), upd: Default::default(), cloud: Default::default(), mcp: Default::default(), video: Default::default(), paste_handled: None,
            terminal: crate::terminal::TerminalPanel::new(), show_terminal: false, terminal_focus: false,
            away: HashMap::new(), viewer: None, quotas_live_at: None,
            usage_range: tc::usage::Granularity::Days, usage_entries: None, settings_page: 0, was_focused: true,
        };
        s.ov.first_run = !s.settings.first_run_done;
        // Seed ~/.tensile and load skills off the UI thread.
        s.bg.blocking(|| { let _ = g("home::prepare", tc::home::prepare); load_skills_with_categories() }, |s, r| {
            if let Some((skills, cats)) = r { s.skills = skills; s.skill_cat = cats; }
            // MarkItDown is part of Tensile by default: install it in the background the first time it is missing.
            if s.settings.auto_install_markitdown && !tc::markdown::installed() { s.install_addon("markitdown", true); }
            // Obscura too: the browser tool uses it when present.
            if s.settings.auto_install_obscura && s.settings.browser_engine != "chrome" && !tc::obscura::installed() { s.install_addon("obscura", true); }
        });
        if let Some(last) = s.settings.recent_workspaces.first().cloned() {
            if Path::new(&last).is_dir() { s.open_workspace(PathBuf::from(last)); }
        }
        s.refresh_agents();
        // Which tools are installed, and whether each agent CLI has a newer release (sidebar card, Library > Tools).
        s.refresh_tools();
        s.cloud_init();
        s.start_permission_poller();
        s.start_quota_poller();
        // Ask the CLIs for their limits every time the app opens.
        s.refresh_quotas_live();
        s.check_github();
        s.schedule_update_checks();
        s
    }

    // MARK: per frame

    /// Applies finished background work and live run snapshots. Cheap; called at the start of every frame.
    pub fn poll(&mut self, ctx: &egui::Context) {
        while let Ok(job) = self.rx.try_recv() { job(self); }
        if self.cli_checked.is_some_and(|t| t.elapsed() > Duration::from_secs(6 * 3600)) { self.refresh_tools(); }
        self.cloud_poll();
        if !self.recorders.is_empty() {
            let mut updates = vec![];
            for (id, (rec, v)) in self.recorders.iter_mut() {
                if let Some(Some((snap, nv))) = g("recorder::snapshot_if_changed", || rec.snapshot_if_changed(*v)) {
                    *v = nv;
                    updates.push((id.clone(), snap));
                }
            }
            for (id, snap) in updates { self.replace_run(&id, snap); }
            ctx.request_repaint_after(Duration::from_millis(100));
        }
        let now = Instant::now();
        self.toasts.retain(|t| now.duration_since(t.born) < Duration::from_millis(if t.error { 6000 } else { 3500 }));
        if !self.toasts.is_empty() { ctx.request_repaint_after(Duration::from_millis(250)); }
        if self.settings != self.saved_settings {
            self.saved_settings = self.settings.clone();
            let s = self.settings.clone();
            self.bg.blocking(move || s.save_any(), |_, _| {});
        }
    }

    pub fn shutdown(&mut self) {
        self.install_update_on_quit();
        self.terminal.shutdown();
        self.video.quit();
        tc::mcp::shutdown();
        for (_, c) in self.cancels.drain() { let _ = c.send(()); }
        for d in self.dev.values_mut() { if let Some(s) = d.stop.take() { let _ = s.send(()); } }
        let _ = g("permissions::app_stopped", tc::permissions::app_stopped);
        if self.settings != self.saved_settings { self.settings.save_any(); }
    }

    pub(crate) fn bump(&mut self) { self.runs_version += 1; }
    pub fn runs_version(&self) -> u64 { self.runs_version }

    fn replace_run(&mut self, id: &str, run: Run) {
        if let Some(r) = self.runs.iter_mut().find(|r| r.id == id) { *r = run; self.bump(); return; }
        for list in self.away.values_mut() { if let Some(r) = list.iter_mut().find(|r| r.id == id) { *r = run; self.bump(); return; } }
    }

    /// Whether `ws` is the project open on the Mac.
    pub fn is_open(&self, ws: &Path) -> bool {
        self.workspace.as_deref().is_some_and(|w| w == ws || matches!((w.canonicalize(), ws.canonicalize()), (Ok(a), Ok(b)) if a == b))
    }

    /// Every run this app holds: the open project's, then other projects' (`away`).
    pub fn all_runs(&self) -> impl Iterator<Item = &Run> { self.runs.iter().chain(self.away.values().flatten()) }

    // MARK: toasts

    pub fn toast(&mut self, text: impl Into<String>, error: bool) {
        let text = text.into();
        let glyph = if error { "✕" } else if text.starts_with("Pushed") || text.contains("and pushed") { "↑" }
            else if text.starts_with("Pulled") || text.starts_with("Already up to date") || text.starts_with("Cloned") { "↓" } else { "✓" };
        self.toasts.push(Toast { text, error, born: Instant::now(), glyph });
        if self.toasts.len() > 5 { self.toasts.remove(0); }
    }

    // MARK: workspace

    pub fn choose_workspace(&mut self) {
        if let Some(dir) = rfd::FileDialog::new().set_title("Choose the folder Tensile Studio should work in").pick_folder() { self.open_workspace(dir); }
    }

    // Views draw from index lists into `runs` (ThreadInfo.runs) taken at the start of the frame. Anything a view does
    // that removes runs is therefore queued to the start of the next frame (`poll`) with `later`, never applied mid-draw:
    // deleting a chat from the sidebar used to shift the indices under the rows still being drawn and crash the app.
    pub fn later(&self, f: impl FnOnce(&mut State) + Send + 'static) { self.bg.send(Box::new(f)); }

    pub fn open_workspace(&mut self, dir: PathBuf) {
        let dir = dir.canonicalize().unwrap_or(dir);
        let path = dir.to_string_lossy().to_string();
        // Live runs of the project being left keep going (and stay reachable from the iPhone) under `away`.
        if let Some(old) = self.workspace.clone().filter(|o| *o != dir) {
            if self.runs.iter().any(|r| r.status.is_active()) { let runs = std::mem::take(&mut self.runs); self.away.insert(old, runs); }
        }
        let taken = self.away.remove(&dir).unwrap_or_default();
        self.workspace = Some(dir.clone());
        self.preview = None;
        let mut recents: Vec<String> = self.settings.recent_workspaces.iter().filter(|p| **p != path).cloned().collect();
        recents.insert(0, path);
        recents.truncate(12);
        self.settings.recent_workspaces = recents;
        self.runs.clear();
        // Runs the iPhone started in this project while it was not open: the live ones come along now.
        self.runs.extend(taken.into_iter().filter(|r| r.status.is_active()));
        self.bump();
        self.selected_thread = None;
        self.selected_run = None;
        self.section = Section::Home;
        self.git_status = None; self.git_log.clear(); self.selected_change = None; self.change_diff = None; self.commit_message.clear();
        self.tree.clear(); self.expanded.clear(); self.all_files = None;
        self.start_after = None;
        let first_time = !self.boards.contains_key(&dir);
        self.board_of(&dir);
        let ws = dir.clone();
        self.bg.blocking(move || {
            if g("workspace::prepare", || tc::workspace::prepare(&ws)).is_none() { fallback::prepare_ws(&ws); }
            or("workspace::load_runs", || tc::workspace::load_runs(&ws), || fallback::load_runs(&ws))
        }, move |s, r| {
            if s.workspace.as_deref() != Some(dir.as_path()) { return; }
            let mut runs = r.unwrap_or_default();
            // Live runs started meanwhile stay.
            for live in s.runs.drain(..) { if !runs.iter().any(|x| x.id == live.id) { runs.insert(0, live); } }
            tidy_titles(&mut runs);
            s.runs = runs;
            s.bump();
            if first_time { s.board_reopened(&dir); }
            s.selected_run = s.runs.first().map(|r| r.id.clone());
        });
        self.refresh_workspace_info();
    }

    pub fn close_workspace(&mut self) {
        self.workspace = None;
        self.runs.retain(|r| r.status.is_active());
        self.bump();
        self.selected_thread = None;
        self.git_status = None; self.git_log.clear(); self.tree.clear();
        if self.section.needs_project() { self.section = Section::Home; }
    }

    pub fn refresh_workspace_info(&mut self) {
        self.tree.clear();
        self.tree_loading.clear();
        self.all_files = None;
        self.refresh_git();
    }

    // MARK: explorer

    pub fn children(&mut self, dir: &Path) -> Option<&Vec<tc::workspace::TreeEntry>> {
        if !self.tree.contains_key(dir) && !self.tree_loading.contains(dir) {
            self.tree_loading.insert(dir.to_path_buf());
            let d = dir.to_path_buf();
            self.bg.blocking(move || or("workspace::list_dir", || tc::workspace::list_dir(&d), || fallback::list_dir(&d)), {
                let d = dir.to_path_buf();
                move |s, r| { s.tree_loading.remove(&d); s.tree.insert(d, r.unwrap_or_default()); }
            });
        }
        self.tree.get(dir)
    }

    pub fn ensure_all_files(&mut self) {
        let Some(ws) = self.workspace.clone() else { return };
        if self.all_files.as_ref().is_some_and(|(w, _)| *w == ws) { return; }
        self.all_files = Some((ws.clone(), vec![]));
        let w2 = ws.clone();
        self.bg.blocking(move || fallback::walk(&w2, 8000), move |s, r| { if s.workspace.as_ref() == Some(&ws) { s.all_files = Some((ws, r.unwrap_or_default())); } });
    }

    pub fn open_preview(&mut self, p: PathBuf) {
        // Pictures, video, audio, PDFs and office files open in the viewer; text and code in the side preview.
        if !matches!(tc::attachments::kind(&p), AttachmentKind::Text | AttachmentKind::Other) && p.is_file() {
            self.viewer = Some(crate::views::viewer::Viewer::new(vec![p], 0));
            return;
        }
        self.preview = Some((p.clone(), None));
        self.preview_meta = None;
        self.bg.blocking({ let p = p.clone(); move || {
                let meta = std::fs::metadata(&p).ok().map(|m| (m.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_secs()).unwrap_or(0), m.len()));
                (or("workspace::read_text", || tc::workspace::read_text(&p, 400_000), || fallback::read_text(&p, 400_000)), meta)
            } },
            move |s, r| {
                if s.preview.as_ref().is_some_and(|x| x.0 == p) {
                    let (text, meta) = r.unwrap_or((None, None));
                    s.preview_meta = meta;
                    s.preview = Some((p, Some(text.unwrap_or_else(|| "(binary or unreadable file)".into()))));
                }
            });
    }

    // MARK: agents

    pub fn available_agents(&self) -> impl Iterator<Item = &AgentDescriptor> { self.agents.iter().filter(|a| a.available) }
    pub fn agent(&self, id: Option<&str>) -> Option<&AgentDescriptor> { let id = id?; self.agents.iter().find(|a| a.id == id) }

    pub fn fallback_agent(&self) -> Option<&AgentDescriptor> {
        for id in ["claude-code:default", "codex:default", "opencode:default", "antigravity:default", "gemini-cli:default", "grok-build:default"] {
            if let Some(a) = self.agent(Some(id)) { if a.available { return Some(a); } }
        }
        self.available_agents().next()
    }

    /// The agent that runs prompts: picked in the composer, else the default, else the first agent CLI.
    pub fn actor(&self) -> Option<&AgentDescriptor> {
        if let Some(a) = self.agent(self.actor_id.as_deref()).or_else(|| self.agent(self.settings.default_agent_id.as_deref())) {
            if a.available { return Some(a); }
        }
        self.fallback_agent()
    }

    /// The suggested agent for a prompt and why (a simplified ModelAdvisor: the default agent, else the first
    /// installed coding agent).
    pub fn suggestion(&self, prompt: &str) -> Option<(String, String)> {
        if prompt.trim().is_empty() { return None; }
        if let Some(a) = self.agent(self.settings.default_agent_id.as_deref()).filter(|a| a.available) {
            return Some((a.id.clone(), format!("Your default agent: {}{}.", a.short_name(), if a.edits_files_natively() { ", edits files itself" } else { "" })));
        }
        let a = self.fallback_agent()?;
        Some((a.id.clone(), format!("{} is the first coding agent installed on this Mac.", a.short_name())))
    }

    pub fn refresh_agents(&mut self) {
        if self.discovering { return; }
        self.discovering = true;
        let settings = self.settings.clone();
        self.bg.future(move || async move {
            let _ = g("shell::reset_cache", tc::shell::reset_cache);
            let _ = g("discovery::reset_cache", tc::discovery::reset_cache);
            tc::discovery::discover_all(&settings).await
        }, |s, r| {
            s.discovering = false;
            s.agents_found_at = Some(Instant::now());
            match r { Some(a) => { s.agents = a; s.assessments = None; s.sug.invalidate(); } None => s.toast("Agent discovery isn't available yet (tensile-core discovery).", true) }
        });
    }

    // MARK: threads

    pub fn threads(&mut self) -> Vec<ThreadInfo> {
        if self.threads_cache.0 != self.runs_version {
            let mut by: HashMap<String, Vec<usize>> = HashMap::new();
            for (i, r) in self.runs.iter().enumerate() { if r.kind == RunKind::Task { by.entry(r.thread().to_string()).or_default().push(i); } }
            let mut out: Vec<ThreadInfo> = by.into_iter().map(|(id, mut idx)| {
                idx.sort_by(|a, b| self.runs[*a].started_at.cmp(&self.runs[*b].started_at));
                let live = idx.iter().any(|i| self.runs[*i].status.is_active());
                let last = &self.runs[*idx.last().unwrap()];
                let pending = if last.status == RunStatus::Succeeded && !tc::compaction::is_compaction(last) { bridge::needs_input(last.answer()) } else { None };
                ThreadInfo { id, runs: idx, live, pending }
            }).collect();
            out.sort_by(|a, b| self.runs[*b.runs.last().unwrap()].started_at.cmp(&self.runs[*a.runs.last().unwrap()].started_at));
            self.threads_cache = (self.runs_version, out);
        }
        self.threads_cache.1.clone()
    }

    pub fn thread(&mut self, id: Option<&str>) -> Option<ThreadInfo> { let id = id?; self.threads().into_iter().find(|t| t.id == id) }
    /// Live runs in every project (the open one and `away`).
    pub fn live_runs(&self) -> usize { self.all_runs().filter(|r| r.status.is_active()).count() }
    pub fn live_thread_count(&self) -> usize {
        self.all_runs().filter(|r| r.kind == RunKind::Task && r.status.is_active()).map(|r| r.thread().to_string()).collect::<HashSet<_>>().len()
    }

    /// A chat's turns (oldest first) and whether one is running, in the open project or one in `away`.
    pub(crate) fn thread_runs(&mut self, ws: &Path, thread_id: &str) -> Option<(Vec<Run>, bool)> {
        if self.is_open(ws) {
            let t = self.thread(Some(thread_id))?;
            return Some((t.runs.iter().map(|i| self.runs[*i].clone()).collect(), t.live));
        }
        let key = ws.canonicalize().unwrap_or_else(|_| ws.to_path_buf());
        let mut rs: Vec<Run> = self.away.get(&key)?.iter().filter(|r| r.kind == RunKind::Task && r.thread() == thread_id).cloned().collect();
        if rs.is_empty() { return None; }
        rs.sort_by(|a, b| a.started_at.cmp(&b.started_at));
        let live = rs.iter().any(|r| r.status.is_active());
        Some((rs, live))
    }

    pub(crate) fn room_for_another_thread(&mut self) -> bool {
        let n = self.live_thread_count();
        if n >= self.settings.concurrency.max(1) as usize {
            self.toast(format!("{n} threads are already running. Wait for one, or raise the limit in Settings."), true);
            return false;
        }
        true
    }

    pub(crate) fn stage_attachments(&mut self, ws: &Path) -> Option<Vec<Attachment>> {
        if self.composer_attachments.is_empty() { return Some(vec![]); }
        let files = self.composer_attachments.clone();
        match g("attachments::stage", || tc::attachments::stage(&files, ws)) {
            Some(Ok(a)) => { self.composer_attachments.clear(); Some(a) }
            Some(Err(e)) => { self.toast(format!("Could not attach files: {e}"), true); None }
            None => { self.toast("Attachments aren't available yet (tensile-core attachments).", true); None }
        }
    }

    /// Adds files to the next message (picker, drag and drop, paste). Archives, packages and unsupported types are
    /// refused with a toast; documents start converting to Markdown in the background so they're ready on send.
    pub fn add_attachments(&mut self, files: Vec<PathBuf>) {
        let mut refused: Vec<String> = vec![];
        let mut added: Vec<PathBuf> = vec![];
        for f in files {
            if self.composer_attachments.contains(&f) { continue; }
            match tc::attachments::check(&f) {
                Ok(()) => { self.composer_attachments.push(f.clone()); added.push(f); }
                Err(e) => refused.push(e),
            }
        }
        for e in refused.iter().take(3) { self.toast(e.clone(), true); }
        if refused.len() > 3 { self.toast(format!("{} more files were refused.", refused.len() - 3), true); }
        // Speech in audio (and in videos) is transcribed in the background when a speech-to-text tool or key exists.
        let sound: Vec<PathBuf> = added.iter().filter(|f| matches!(tc::attachments::kind(f), AttachmentKind::Audio | AttachmentKind::Video)).cloned().collect();
        if !sound.is_empty() && tc::transcribe::engine().is_some() {
            self.bg.blocking(move || { for f in sound { let _ = tc::transcribe::transcribe_cached(&f); } }, |_, _| {});
        }
        let docs: Vec<PathBuf> = added.into_iter().filter(|f| tc::markdown::convertible(f)).collect();
        if !docs.is_empty() && tc::markdown::installed() {
            self.bg.blocking(move || { for d in docs { let _ = tc::markdown::convert_cached(&d); } }, |_, _| {});
        }
    }
    pub fn pick_attachments(&mut self) {
        if let Some(files) = rfd::FileDialog::new().set_title("Photos, videos, audio, PDFs, documents, spreadsheets, presentations, text or code")
            .add_filter("Supported files", tc::attachments::ALLOWED_EXTENSIONS).pick_files() { self.add_attachments(files); }
    }

    /// Keys and helpers every agent and tool gets in its environment.
    fn tool_environment(&self) -> BTreeMap<String, String> {
        let model = self.settings.image_generation.then(|| self.settings.image_model.clone());
        let mut env = g("service_keys::environment", || tc::service_keys::environment(model.as_deref())).unwrap_or_default();
        if self.settings.browser_headed { env.insert("TENSILE_BROWSER_HEADED".into(), "1".into()); }
        env.insert("TENSILE_BROWSER_ENGINE".into(), self.settings.browser_engine.clone());
        env
    }

    fn readable_dirs(agent: &AgentDescriptor) -> Vec<String> {
        if agent.edits_files_natively() { vec![bridge::skills_dir().to_string_lossy().to_string()] } else { vec![] }
    }

    /// Composer submit: the prompt goes to the agent exactly as typed and starts a new thread.
    pub fn start_direct(&mut self) {
        let goal = self.composer.trim().to_string();
        if goal.is_empty() { self.toast("Type what you want first.", true); return; }
        let ws = match (&self.workspace, self.composer_new_project) { (Some(w), false) => w.clone(), _ => { self.start_new_project_from_goal(goal); return; } };
        // "Run it on localhost" needs no model.
        if self.composer_attachments.is_empty() && g("devserver::is_run_request", || tc::devserver::is_run_request(&goal)).unwrap_or(false)
            && g("devserver::detect", || tc::devserver::detect(&ws)).flatten().is_some() {
            self.composer.clear();
            self.start_dev_server();
            return;
        }
        let Some(agent) = self.agent_for(self.actor_id.clone(), &goal) else { self.toast("No agent is available. Install one in Library.", true); return };
        if let Some(after) = self.start_after.clone() {
            if self.queue(&after, &goal, false, Some(agent.id)) { self.composer.clear(); self.actor_id = None; self.start_after = None; }
            return;
        }
        if !self.room_for_another_thread() { return; }
        let Some(atts) = self.stage_attachments(&ws) else { return };
        if let Some(id) = self.launch_direct(ws.clone(), goal, agent, (atts, self.settings.permission), None) {
            self.composer.clear();
            self.actor_id = None;
            self.selected_thread = Some(id);
        }
    }

    /// The picked agent if it is available, else the one suggested for `goal`, else the default.
    pub(crate) fn agent_for(&self, picked: Option<String>, goal: &str) -> Option<AgentDescriptor> {
        self.agent(picked.as_deref()).filter(|a| a.available).cloned()
            .or_else(|| self.suggested_for(goal).and_then(|sg| self.agent(Some(&sg.agent_id)).cloned()))
            .or_else(|| self.actor().cloned())
    }

    /// Starts a new chat in `ws` with `goal` exactly as typed; returns the run (and thread) id. `after` is the chat that
    /// started it by finishing, and what the agent is told about that chat.
    pub(crate) fn launch_direct(&mut self, ws: PathBuf, goal: String, agent: AgentDescriptor, (atts, permission): Carried, after: Option<(String, String)>) -> Option<String> {
        let Some((ctx, used)) = g("prompts::context_for", || tc::prompts::context_for(&goal, &agent, &ws, atts.clone(), &self.settings, &self.skills)) else {
            self.toast("The engine can't build prompts yet (tensile-core prompts::context_for).", true); return None
        };
        let Some(p) = g("prompts::direct", || tc::prompts::direct(&goal, &ctx)) else { self.toast("The engine can't build prompts yet (tensile-core prompts::direct).", true); return None };
        let optional = if ctx.rust_anything { [tc::rust_anything::TOOL_NAME.to_string()].into() } else { BTreeSet::new() };
        let (started_after, told) = after.unzip();
        let referenced = self.references(&ws, &goal, &agent);
        let launch = Launch {
            kind: RunKind::Task, title: bridge::run_title(&goal), user_prompt: goal.clone(), system: Some(p.system), prompt: p.prompt + told.as_deref().unwrap_or_default() + &referenced, agent: agent.clone(),
            permission, thread_id: None, follow_up: None, resume: None, skills_used: used, ws,
            extra_read_dirs: Self::readable_dirs(&agent), extra_env: self.tool_environment(), apply_file_blocks: true, history: p.history,
            use_tools: true, attachments: atts, optional_tools: optional, finish: Finish::Root, compaction: None, started_after,
        };
        self.launch(launch)
    }

    /// A new chat from the iPhone (Tensile Cloud) in any project, open on the Mac or not. Leaves the Mac's screen,
    /// open project, composer and attachments as they are. Returns the new run id, or why it couldn't start.
    pub fn start_remote(&mut self, ws: &Path, goal: String, agent_id: Option<String>) -> Result<String, String> {
        let ws = ws.canonicalize().unwrap_or_else(|_| ws.to_path_buf());
        let agent = self.agent_for(agent_id, &goal).ok_or("No agent is available on the Mac.")?;
        let n = self.live_thread_count();
        if n >= self.settings.concurrency.max(1) as usize { return Err(format!("{n} chats are already running on the Mac. Wait for one, or raise the limit in Settings.")); }
        self.launch_direct(ws, goal, agent, (vec![], self.settings.permission), None).ok_or_else(|| "Tensile Studio couldn't start that run. Check the Mac for a message.".into())
    }

    /// Continues a thread with the user's own words (follow-up, correction or answer). `/compact` compacts the thread
    /// instead. When the thread's context is past the threshold it is compacted first and the message is sent right
    /// after (T3 Code's "Compact" chip; `keep_full` sends this one message with the full history instead).
    pub fn send_follow_up(&mut self, thread_id: &str, kind: FollowUpKind, message: &str, agent_id: Option<String>) -> bool {
        let Some(ws) = self.workspace.clone() else { return false };
        self.send_follow_up_in(&ws, thread_id, kind, message, agent_id)
    }

    /// `send_follow_up` for a chat in `ws`, which may be a project that isn't open on the Mac (the iPhone's chats).
    pub fn send_follow_up_in(&mut self, ws: &Path, thread_id: &str, kind: FollowUpKind, message: &str, agent_id: Option<String>) -> bool {
        self.follow_up(ws, thread_id, kind, message, agent_id, None)
    }

    /// Without `carried` the message takes the files attached to the box on screen, and the permission set now.
    pub(crate) fn follow_up(&mut self, ws: &Path, thread_id: &str, kind: FollowUpKind, message: &str, agent_id: Option<String>, carried: Option<Carried>) -> bool {
        let text = message.trim().to_string();
        if text.is_empty() { self.toast("Type your message first.", true); return false; }
        if text.eq_ignore_ascii_case(tc::compaction::COMMAND) { return self.compact_thread_in(ws, thread_id, agent_id); }
        let ws = ws.to_path_buf();
        let Some((runs, live)) = self.thread_runs(&ws, thread_id) else { return false };
        if live { self.toast("This thread is still working. Stop it or wait for it to finish.", true); return false; }
        let last = runs.last().unwrap().clone();
        // The last real turn (compaction turns are bookkeeping) decides which agent continues by default.
        let prev = runs.iter().rev().find(|r| !tc::compaction::is_compaction(r)).cloned().unwrap_or_else(|| last.clone());
        let Some(agent) = self.agent(Some(agent_id.as_deref().unwrap_or(&prev.agent.id))).filter(|a| a.available).cloned() else {
            self.toast(format!("{} is not available right now. Pick another agent for this thread.", prev.agent.short_name()), true); return false
        };
        let keep = self.keep_full.remove(thread_id);
        if !keep && tc::compaction::should_compact_thread(runs.iter(), &prev.agent, self.settings.auto_compact, self.settings.compact_percent) {
            let tokens = tc::compaction::thread_tokens(runs.iter());
            let compactor = Some(prev.agent.id.clone()).filter(|id| self.agent(Some(id)).is_some_and(|a| a.available)).or(Some(agent.id.clone()));
            if self.compact_thread_in(&ws, thread_id, compactor) {
                self.pending_after_compact.insert(thread_id.to_string(), (kind, text, agent_id, carried));
                self.toast(format!("This chat holds {} tokens. Compacting it first, then sending your message.", bridge::fmt_tokens(tokens)), false);
                return true;
            }
        }
        let (comp, after) = tc::compaction::since_last_compaction(&runs);
        let resumable = matches!(agent.backend, Backend::ClaudeCode | Backend::Codex | Backend::GrokBuild);
        let compacted_last = comp.is_some() && after.is_empty();
        let session = if !resumable { None }
            else if compacted_last {
                // A native compaction keeps the agent's own session (now short); after a written summary the next turn
                // starts a fresh session that gets the summary.
                comp.filter(|c| tc::compaction::is_native(c) && c.agent.id == agent.id).and_then(|c| c.resumable_session())
            } else if prev.agent.id == agent.id { prev.resumable_session() } else { None };
        let summary = comp.filter(|c| !(tc::compaction::is_native(c) && session.is_some())).map(tc::compaction::summary_of);
        let (atts, permission) = match carried { Some(c) => c, None => match self.stage_attachments(&ws) { Some(a) => (a, self.settings.permission), None => return false } };
        let Some((mut ctx, used)) = g("prompts::context_for", || tc::prompts::context_for(&text, &agent, &ws, atts.clone(), &self.settings, &self.skills)) else {
            self.toast("The engine can't build prompts yet (tensile-core prompts::context_for).", true); return false
        };
        ctx.summary = summary;
        let history: Vec<tc::prompts::Turn> = after.iter().map(|r| tc::prompts::Turn { request: r.request(), report: r.answer().to_string() }).collect();
        let Some(p) = g("prompts::follow_up", || tc::prompts::follow_up(&text, &history, session.is_some(), &ctx)) else {
            self.toast("The engine can't build prompts yet (tensile-core prompts::follow_up).", true); return false
        };
        let optional = if ctx.rust_anything { [tc::rust_anything::TOOL_NAME.to_string()].into() } else { BTreeSet::new() };
        // A fork merged back into this chat goes along with this message.
        let merged = self.board_of(&ws).merge_into(thread_id).map(|m| m.context.clone());
        let prompt = p.prompt + merged.as_deref().unwrap_or_default() + &self.references(&ws, &text, &agent);
        let launch = Launch {
            kind: RunKind::Task, title: bridge::run_title(&text), user_prompt: text, system: Some(p.system), prompt, agent: agent.clone(),
            permission, thread_id: Some(thread_id.to_string()), follow_up: Some(kind), resume: session, skills_used: used, ws,
            extra_read_dirs: Self::readable_dirs(&agent), extra_env: self.tool_environment(), apply_file_blocks: true, history: p.history,
            use_tools: true, attachments: atts, optional_tools: optional, finish: Finish::FollowUp, compaction: None, started_after: None,
        };
        let (open, thread_ws) = (self.is_open(&launch.ws), launch.ws.clone());
        let id = self.launch(launch);
        // Kept on the run, so later turns are still told about it.
        if let (Some(id), Some(context)) = (&id, merged) {
            if let Some((rec, _)) = self.recorders.get(id) { rec.set_env(tc::board::MERGED_CONTEXT, &context); }
            self.change_board(Path::new(&thread_ws), |b| b.merges.retain(|m| m.into != thread_id));
        }
        let ok = id.is_some();
        if ok && open { self.correction = None; }
        ok
    }

    /// Compacts a thread: Claude Code compacts its own session with `/compact`; other agents write a summary (Codex
    /// from its resumed session, the rest from the transcript). Later turns start from the summary.
    pub fn compact_thread(&mut self, thread_id: &str, agent_id: Option<String>) -> bool {
        let Some(ws) = self.workspace.clone() else { return false };
        self.compact_thread_in(&ws, thread_id, agent_id)
    }

    pub fn compact_thread_in(&mut self, ws: &Path, thread_id: &str, agent_id: Option<String>) -> bool {
        use tc::compaction as cp;
        let ws = ws.to_path_buf();
        let Some((runs, live)) = self.thread_runs(&ws, thread_id) else { return false };
        if live { self.toast("This thread is still working. Stop it or wait for it to finish.", true); return false; }
        let (comp, after) = cp::since_last_compaction(&runs);
        if after.is_empty() { self.toast("Nothing new to compact since the last summary.", false); return false; }
        let prev = (*after.last().unwrap()).clone();
        let Some(agent) = self.agent(Some(agent_id.as_deref().unwrap_or(&prev.agent.id))).filter(|a| a.available).cloned() else {
            self.toast(format!("{} is not available right now, so the chat can't be compacted.", prev.agent.short_name()), true); return false
        };
        if !self.room_for_another_thread() { return false; }
        let session = if agent.id == prev.agent.id && matches!(agent.backend, Backend::ClaudeCode | Backend::Codex | Backend::GrokBuild) { prev.resumable_session() } else { None };
        let before = cp::thread_tokens(runs.iter());
        let (kind, prompt, system) = if cp::supports_native(&agent) && session.is_some() {
            (cp::NATIVE, cp::COMMAND.to_string(), None)
        } else if session.is_some() {
            (cp::SUMMARY, cp::SUMMARY_INSTRUCTIONS.to_string(), None)
        } else {
            let turns: Vec<(String, String)> = after.iter().map(|r| (r.request(), r.answer().to_string())).collect();
            let previous = comp.map(cp::summary_of);
            (cp::SUMMARY, cp::SUMMARY_INSTRUCTIONS.to_string(), Some(cp::transcript_system(previous.as_deref(), &turns)))
        };
        let launch = Launch {
            kind: RunKind::Task, title: "Compacted the conversation".into(), user_prompt: cp::COMMAND.into(), system, prompt, agent: agent.clone(),
            permission: PermissionMode::ReadOnly, thread_id: Some(thread_id.to_string()), follow_up: Some(FollowUpKind::FollowUp), resume: session,
            skills_used: vec![], ws, extra_read_dirs: vec![], extra_env: BTreeMap::new(), apply_file_blocks: false, history: vec![], use_tools: false,
            attachments: vec![], optional_tools: BTreeSet::new(), finish: Finish::Compaction, compaction: Some((kind, before)), started_after: None,
        };
        self.launch(launch).is_some()
    }

    fn compaction_finished(&mut self, run: &Run) {
        let tid = run.thread().to_string();
        let pending = self.pending_after_compact.remove(&tid);
        let ok = run.status == RunStatus::Succeeded && !tc::compaction::summary_of(run).is_empty();
        if ok {
            let before = run.environment.get(tc::compaction::BEFORE).and_then(|v| v.parse::<i64>().ok()).unwrap_or(0);
            self.toast(format!("Compacted the chat: {} → {} tokens.", bridge::fmt_tokens(before), bridge::fmt_tokens(tc::compaction::context_tokens(run))), false);
        } else if run.status == RunStatus::Cancelled {
            if let Some((_, text, ..)) = pending {
                self.give_back(&tid, text);
                self.toast("Compaction stopped. Your message is back in the reply box.", false);
            }
            return;
        } else {
            self.toast(format!("Compaction failed: {}", run.error.clone().unwrap_or_else(|| "no summary came back".into())), true);
        }
        if let Some((kind, text, agent, carried)) = pending {
            // Never loop: after a failed compaction this one message goes with the full history.
            if !ok { self.keep_full.insert(tid.clone()); }
            let ws = PathBuf::from(&run.workspace_path);
            self.follow_up(&ws, &tid, kind, &text, agent, carried);
        }
    }

    pub fn open_correction(&mut self, thread_id: &str, kind: FollowUpKind) {
        let Some(t) = self.thread(Some(thread_id)) else { return };
        let last = &self.runs[*t.runs.last().unwrap()];
        let q = bridge::needs_input(last.answer());
        let model_said = if kind == FollowUpKind::Answer { q.clone().unwrap_or_else(|| last.answer().to_string()) }
            else if last.answer().is_empty() { last.error.clone().unwrap_or_default() } else { last.answer().to_string() };
        self.correction = Some(CorrectionContext {
            thread_id: thread_id.to_string(), kind, request: last.prompt.clone(), model_said,
            question: if kind == FollowUpKind::Answer { q } else { None }, agent_name: last.agent.short_name(), text: String::new(),
        });
    }

    pub fn cancel_run(&mut self, id: &str) { if let Some(c) = self.cancels.remove(id) { let _ = c.send(()); } }
    pub fn stop_thread(&mut self, id: &str) {
        let ids: Vec<String> = self.runs.iter().filter(|r| r.thread() == id && r.status.is_active()).map(|r| r.id.clone()).collect();
        for r in ids { self.cancel_run(&r); }
    }

    pub fn delete_run(&mut self, id: &str) { let id = id.to_string(); self.bg.send(Box::new(move |s: &mut State| s.delete_run_now(&id))); }

    fn delete_run_now(&mut self, id: &str) {
        let Some(ws) = self.workspace.clone() else { return };
        if self.runs.iter().any(|r| r.id == id && r.status.is_active()) { return; }
        let i = id.to_string();
        self.bg.blocking(move || { if g("workspace::delete_run", || tc::workspace::delete_run(&ws, &i)).is_none() { fallback::delete_run(&ws, &i); } }, |_, _| {});
        self.runs.retain(|r| r.id != id);
        self.bump();
        if self.selected_run.as_deref() == Some(id) { self.selected_run = self.runs.first().map(|r| r.id.clone()); }
    }

    pub fn delete_thread(&mut self, id: &str) { let id = id.to_string(); self.bg.send(Box::new(move |s: &mut State| s.delete_thread_now(&id))); }

    fn delete_thread_now(&mut self, id: &str) {
        if self.thread(Some(id)).is_some_and(|t| t.live) { return; }
        let ids: Vec<String> = self.runs.iter().filter(|r| r.thread() == id && r.kind == RunKind::Task).map(|r| r.id.clone()).collect();
        for r in ids { self.delete_run_now(&r); }
        if self.selected_thread.as_deref() == Some(id) { self.selected_thread = None; }
        if self.start_after.as_deref() == Some(id) { self.start_after = None; }
        if let Some(ws) = self.workspace.clone() { self.change_board(&ws, |b| b.forget(id)); }
    }

    pub fn probe(&mut self, agent: &AgentDescriptor) {
        let ws = self.workspace.clone().unwrap_or_else(bridge::app_support);
        let p = "Reply with exactly: ready".to_string();
        self.launch(Launch {
            kind: RunKind::Probe, title: format!("Probe · {}", agent.short_name()), user_prompt: p.clone(), system: None, prompt: p, agent: agent.clone(),
            permission: PermissionMode::ReadOnly, thread_id: None, follow_up: None, resume: None, skills_used: vec![], ws, extra_read_dirs: vec![],
            extra_env: BTreeMap::new(), apply_file_blocks: false, history: vec![], use_tools: false, attachments: vec![], optional_tools: BTreeSet::new(),
            finish: Finish::Probe, compaction: None, started_after: None,
        });
    }

    /// Starts a run on a worker thread; returns its id.
    fn launch(&mut self, l: Launch) -> Option<String> {
        let mut run = Run::new(l.kind, &l.title, &l.user_prompt, &l.prompt, l.system.clone(), l.agent.clone(), &l.ws.to_string_lossy(),
                               l.thread_id.clone(), l.follow_up, l.permission);
        run.skills_used = l.skills_used.clone();
        run.attachments = (!l.attachments.is_empty()).then(|| l.attachments.clone());
        let Some(rec) = g("recorder::new", || RunRecorder::new(run.clone())) else {
            self.toast("The engine can't run agents yet (tensile-core recorder is not implemented).", true);
            return None;
        };
        let _ = g("recorder::set_skills_used", || rec.set_skills_used(l.skills_used.clone()));
        if let Some((kind, before)) = l.compaction {
            rec.set_env(tc::compaction::MARKER, kind);
            rec.set_env(tc::compaction::BEFORE, &before.to_string());
        }
        if let Some(c) = &l.started_after { rec.set_env(tc::board::STARTED_AFTER, c); }
        let id = run.id.clone();
        let agent = l.agent.clone();
        let mut req = tc::exec::RunRequest::new(agent.clone(), l.prompt.clone(), l.system.clone(), l.ws.clone(), l.permission);
        req.api_key = g("service_keys::api_key", || tc::service_keys::api_key(&agent.provider_id)).flatten();
        req.max_tokens = if agent.kind == AgentKind::CliAgent { None } else { Some(16_000) };
        req.extra_read_dirs = l.extra_read_dirs.clone();
        // Probes and compactions don't need more thinking than the model's own default.
        if l.kind == RunKind::Task && l.compaction.is_none() { req.effort = self.settings.effort_for(&agent); }
        // The limit covers thinking too, so high effort needs more room for the answer.
        if matches!(req.effort.as_deref(), Some("high" | "xhigh" | "max")) { req.max_tokens = req.max_tokens.map(|_| 32_000); }
        if agent.edits_files_natively() { req.allowed_tools = g("attachments::agent_tools", || tc::attachments::agent_tools(&l.attachments)).unwrap_or_default(); }
        if l.optional_tools.contains(tc::rust_anything::TOOL_NAME) {
            req.allowed_tools.push("Bash(rust-anything:*)".into());
            if let Some(Some(b)) = g("rust_anything::binary", tc::rust_anything::binary) { req.allowed_tools.push(format!("Bash({b}:*)")); }
        }
        if agent.backend == Backend::Codex { req.image_files = l.attachments.iter().filter(|a| a.kind == AttachmentKind::Image).map(|a| a.path.clone()).collect(); }
        req.resume_session_id = l.resume.clone();
        let mut env = l.extra_env.clone();
        let thread = l.thread_id.clone().unwrap_or_else(|| id.clone());
        // Proves to the permission gate that a command request comes from this live run of this chat.
        let run_token = g("permissions::new_run_token", || tc::permissions::new_run_token(&thread));
        env.insert("TENSILE_RUN_ID".into(), id.clone());
        env.insert("TENSILE_THREAD".into(), thread);
        env.insert("TENSILE_AGENT".into(), agent.short_name());
        if let Some(t) = &run_token { env.insert("TENSILE_RUN_TOKEN".into(), t.clone()); }
        let mut secrets: Vec<String> = req.api_key.iter().cloned().collect();
        for (k, v) in &env { let up = k.to_uppercase(); if ["KEY", "TOKEN", "SECRET", "PASSWORD"].iter().any(|w| up.contains(w)) { secrets.push(v.clone()); } }
        let _ = g("recorder::register_secrets", || rec.register_secrets(secrets));
        req.extra_env = env;
        req.history = l.history.clone();
        req.use_tools = l.use_tools;
        req.connectors = self.settings.connectors.clone();
        req.optional_tools = l.optional_tools.clone();
        if l.kind == RunKind::Task && l.compaction.is_none() && tc::exec::steer::Steer::live(&agent) {
            let notes = tc::exec::steer::Steer::new();
            req.steer = Some(notes.clone());
            self.steers.insert(id.clone(), notes);
        }
        if let Some(sid) = &l.resume { let _ = g("recorder::event", || rec.event("note", "Continuing the agent's session", Some(sid))); }

        if self.is_open(&l.ws) { self.runs.insert(0, run); } else {
            let key = l.ws.canonicalize().unwrap_or_else(|_| l.ws.clone());
            self.away.entry(key).or_default().insert(0, run);
        }
        self.bump();
        let (cancel_tx, cancel_rx) = tokio::sync::oneshot::channel::<()>();
        self.cancels.insert(id.clone(), cancel_tx);
        self.recorders.insert(id.clone(), (rec.clone(), 0));

        let handle = self.bg.rt.handle().clone();
        let bg = self.bg.clone();
        let run_id = id.clone();
        let (kind, ws, permission, apply, atts, finish) = (l.kind, l.ws.clone(), l.permission, l.apply_file_blocks, l.attachments.clone(), l.finish);
        std::thread::Builder::new().name(format!("run-{id}")).spawn(move || {
            let watch = kind == RunKind::Task;
            let before = if watch { g("workspace::snapshot", || tc::workspace::snapshot(&ws)) } else { None };
            let mut req = req;
            if !agent.edits_files_natively() && atts.iter().any(|a| matches!(a.kind, AttachmentKind::Image | AttachmentKind::Video)) {
                let _ = g("recorder::event", || rec.event("note", "Preparing attachments", Some("Photos and video frames are sent with the prompt")));
                req.images = g("attachments::image_parts", || tc::attachments::image_parts(&atts)).unwrap_or_default();
            }
            let rec2 = rec.clone();
            let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| handle.block_on(async move {
                let exec = tc::exec::execute(req, rec2);
                tokio::pin!(exec);
                tokio::select! {
                    _ = &mut exec => false,
                    r = cancel_rx => { if r.is_ok() { true } else { exec.await; false } }
                }
            })));
            match outcome {
                Ok(true) => { let _ = g("recorder::mark_cancelled", || rec.mark_cancelled()); }
                Ok(false) => {}
                Err(_) => { let _ = g("recorder::mark_failed", || rec.mark_failed("tensile-core exec::execute is not implemented yet.")); }
            }
            if let Some(t) = &run_token { let _ = g("permissions::forget_run_token", || tc::permissions::forget_run_token(t)); }
            if apply && !agent.edits_files_natively() {
                if let Some(snap) = g("recorder::snapshot", || rec.snapshot()) {
                    let plain = agent.prompt_mode() == PromptMode::Plain || snap.environment.get("tools").is_some_and(|t| t == "off");
                    let blocks = if plain { g("file_blocks::parse", || tc::file_blocks::parse(&snap.text)).unwrap_or_default() } else { vec![] };
                    // Much of what Grok Bot does isn't about files, so an answer without any is a normal one.
                    if snap.status == RunStatus::Succeeded && plain && !(blocks.is_empty() && agent.backend == Backend::GrokBot) {
                        if let Some(out) = g("file_blocks::apply", || tc::file_blocks::apply(&blocks, &ws, permission)) {
                            let n = out.changes.len();
                            let list = out.changes.iter().map(|c| format!("{:?} {}", c.kind, c.path).to_lowercase()).collect::<Vec<_>>().join("\n");
                            let _ = g("recorder::merge_file_changes", || rec.merge_file_changes(out.changes));
                            if !blocks.is_empty() { let _ = g("recorder::event", || rec.event("file", &format!("Applied {n} file block(s)"), Some(&list))); }
                            for (p, why) in &out.rejected { let _ = g("recorder::event", || rec.event("error", "Rejected file block", Some(&format!("{p}: {why}")))); }
                            if n == 0 {
                                let msg = if blocks.is_empty() { format!("{} answered without any <tensile:file> blocks, so nothing was written. Small models often ignore the file format; try a larger model or a CLI agent.", agent.short_name()) }
                                    else { "Every file block was rejected, so nothing was written.".to_string() };
                                let _ = g("recorder::mark_failed", || rec.mark_failed(&msg));
                            }
                        }
                    }
                }
            }
            if let Some(before) = before {
                if let Some(after) = g("workspace::snapshot", || tc::workspace::snapshot(&ws)) {
                    if let Some(ch) = g("workspace::diff", || tc::workspace::diff(&before, &after, &ws)) { let _ = g("recorder::merge_file_changes", || rec.merge_file_changes(ch)); }
                }
            }
            let fin = g("recorder::snapshot", || rec.snapshot());
            bg.send(Box::new(move |s: &mut State| s.run_finished(&run_id, fin, finish, watch)));
        }).ok()?;
        Some(id)
    }

    fn run_finished(&mut self, id: &str, fin: Option<Run>, finish: Finish, watch: bool) {
        self.recorders.remove(id);
        self.cancels.remove(id);
        let unread = self.steers.remove(id).map(|n| n.finish()).unwrap_or_default();
        let Some(mut fin) = fin else { return };
        // The chat is named from the first report's `Title:` line. Set it before the one save below, so a second save
        // racing the first can never put the provisional title back.
        if finish == Finish::Root {
            if let Some(t) = bridge::title_from_answer(fin.answer()).filter(|t| !t.trim().is_empty()) { fin.title = t; }
        }
        self.replace_run(id, fin.clone());
        self.drop_cards_of_ended_runs();
        let save = fin.clone();
        self.bg.blocking(move || {
            if g("workspace::save_run", || tc::workspace::save_run(&save)).is_none() { fallback::save_run(&save); }
            let _ = g("usage::append", || tc::usage::append(&save));
        }, |s, _| { s.usage_today = None; });
        if fin.agent.kind == AgentKind::CliAgent { self.refresh_quotas(); }
        match finish {
            Finish::Probe => {
                if fin.status == RunStatus::Succeeded { self.toast(format!("{} answered in {}.", fin.agent.short_name(), bridge::fmt_ms(fin.duration_ms)), false); }
                else { self.toast(format!("{}: {}", fin.agent.short_name(), fin.error.clone().unwrap_or_else(|| "failed".into())), true); }
            }
            Finish::Compaction => self.compaction_finished(&fin),
            _ => self.turn_finished(&fin),
        }
        if finish == Finish::Probe { self.start_due(); } else { self.go_on(&fin, unread); }
        if watch && self.is_open(Path::new(&fin.workspace_path)) { self.refresh_workspace_info(); }
    }

    fn turn_finished(&mut self, run: &Run) {
        // A chat in a project that isn't open here (the iPhone's): say which project.
        let wh = if self.is_open(Path::new(&run.workspace_path)) { String::new() } else {
            format!(" in {}", Path::new(&run.workspace_path).file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default())
        };
        match run.status {
            RunStatus::Succeeded => {
                if bridge::needs_input(run.answer()).is_some() { self.toast(format!("{}{wh} needs your input to continue.", run.agent.short_name()), false); }
                else {
                    let n = run.files.iter().filter(|f| f.kind != FileChangeKind::Read).count();
                    self.toast(format!("{} finished{wh}: {n} file{} changed.", run.agent.short_name(), if n == 1 { "" } else { "s" }), false);
                }
            }
            RunStatus::Failed => self.toast(format!("{} failed{wh}: {}", run.agent.short_name(), run.error.clone().unwrap_or_else(|| "error".into())), true),
            _ => {}
        }
    }

    /// Renames a chat (its first run). Titles are kept to 60 characters so they survive the tidy-up on load.
    pub fn retitle(&mut self, id: &str, title: String) {
        let title: String = title.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(60).collect::<String>().trim().to_string();
        let Some(r) = self.runs.iter_mut().find(|r| r.id == id) else { return };
        if title.is_empty() || r.title == title { return; }
        r.title = title;
        let save = r.clone();
        self.bump();
        self.bg.blocking(move || { if g("workspace::save_run", || tc::workspace::save_run(&save)).is_none() { fallback::save_run(&save); } }, |_, _| {});
    }

    // MARK: dev server

    pub fn dev_state(&self) -> Option<&DevState> { self.dev.get(&self.workspace.as_ref()?.to_string_lossy().to_string()) }

    pub fn start_dev_server(&mut self) {
        let Some(ws) = self.workspace.clone() else { return };
        let key = ws.to_string_lossy().to_string();
        if let Some(s) = self.dev.get(&key) { if s.active() { if let Some(u) = &s.url { let _ = open::that(u); } return; } }
        let Some(launch) = g("devserver::detect", || tc::devserver::detect(&ws)).flatten() else {
            self.toast("Tensile can't tell how to start this project (no dev script, index.html or manage.py). Ask the agent to add one.", true);
            return;
        };
        let installing = launch.install.is_some();
        let (stop_tx, stop_rx) = std::sync::mpsc::channel::<()>();
        self.dev.insert(key.clone(), DevState { title: launch.title.clone(), phase: if installing { DevPhase::Installing } else { DevPhase::Starting }, url: launch.url_hint.clone().filter(|_| false), logs: vec![format!("$ {}", launch.title)], opened: false, stop: Some(stop_tx) });
        self.toast(if installing { format!("Installing dependencies, then starting {}.", launch.title) } else { format!("Starting {}.", launch.title) }, false);
        let bg = self.bg.clone();
        std::thread::spawn(move || {
            let k = key.clone();
            let b2 = bg.clone();
            let on_event: Box<dyn Fn(tc::devserver::DevEvent) + Send + Sync> = Box::new(move |e| {
                let k = k.clone();
                match e {
                    tc::devserver::DevEvent::Log(l) => b2.send(Box::new(move |s: &mut State| s.dev_log(&k, l))),
                    tc::devserver::DevEvent::Phase(p) => b2.send(Box::new(move |s: &mut State| {
                        if let Some(d) = s.dev.get_mut(&k) {
                            let pl = p.to_lowercase();
                            if pl.contains("install") { d.phase = DevPhase::Installing } else if pl.contains("start") { d.phase = DevPhase::Starting }
                            d.logs.push(format!("▸ {p}"));
                        }
                    })),
                    tc::devserver::DevEvent::Url(u) => b2.send(Box::new(move |s: &mut State| s.dev_found_url(&k, u))),
                    tc::devserver::DevEvent::Exited(code) => b2.send(Box::new(move |s: &mut State| {
                        let mut msg = None;
                        if let Some(d) = s.dev.get_mut(&k) { if d.phase != DevPhase::Stopped { let why = format!("The server stopped (exit {code}). See the log."); d.phase = DevPhase::Failed(why.clone()); msg = Some(why); } }
                        if let Some(m) = msg { s.toast(m, true); }
                    })),
                }
            });
            let started = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| tc::devserver::start(&ws, launch, on_event)));
            match started {
                Ok(Ok(mut h)) => { let _ = stop_rx.recv(); h.stop(); }
                Ok(Err(e)) => { let why = e.to_string(); bg.send(Box::new(move |s: &mut State| { if let Some(d) = s.dev.get_mut(&key) { d.phase = DevPhase::Failed(why.clone()); } s.toast(why, true); })); }
                Err(_) => bg.send(Box::new(move |s: &mut State| { if let Some(d) = s.dev.get_mut(&key) { d.phase = DevPhase::Failed("tensile-core devserver::start is not implemented yet".into()); } })),
            }
        });
    }

    fn dev_log(&mut self, key: &str, line: String) {
        if let Some(d) = self.dev.get_mut(key) { d.logs.push(line); if d.logs.len() > 1500 { let n = d.logs.len() - 1500; d.logs.drain(..n); } }
    }
    fn dev_found_url(&mut self, key: &str, url: String) {
        let Some(d) = self.dev.get_mut(key) else { return };
        if !d.active() { return; }
        d.url = Some(url.clone());
        d.phase = DevPhase::Running;
        let first = !d.opened;
        d.opened = true;
        self.toast(format!("Running at {url}"), false);
        if first { let _ = open::that(&url); }
    }
    pub fn stop_dev_server(&mut self) {
        let Some(ws) = &self.workspace else { return };
        if let Some(d) = self.dev.get_mut(&ws.to_string_lossy().to_string()) { d.phase = DevPhase::Stopped; if let Some(s) = d.stop.take() { let _ = s.send(()); } }
    }

    // MARK: browser / computer permission

    fn start_permission_poller(&mut self) {
        let bg = self.bg.clone();
        std::thread::Builder::new().name("permissions".into()).spawn(move || {
            let _ = g("permissions::heartbeat", tc::permissions::heartbeat);
            let mut n = 0u64;
            let mut last: Vec<ControlRequest> = vec![];
            loop {
                std::thread::sleep(Duration::from_millis(500));
                n += 1;
                if n % 6 == 0 { let _ = g("permissions::heartbeat", tc::permissions::heartbeat); }   // every 3 s
                if let Some(p) = g("permissions::pending", tc::permissions::pending) {
                    if p != last { last = p.clone(); bg.send(Box::new(move |s: &mut State| s.set_control_requests(p))); }
                } else if n % 6 == 0 && bridge::missing_list().contains(&"permissions::heartbeat") { std::thread::sleep(Duration::from_secs(5)); }
            }
        }).ok();
    }

    fn set_control_requests(&mut self, p: Vec<ControlRequest>) {
        let new = p.iter().any(|r| !self.control_requests.contains(r));
        self.control_requests = p;
        self.drop_cards_of_ended_runs();
        if new && !self.control_requests.is_empty() && self.bg.ctx.input(|i| i.viewport().focused) == Some(false) {
            self.bg.ctx.send_viewport_cmd(egui::ViewportCommand::RequestUserAttention(egui::UserAttentionType::Critical));
        }
    }

    /// A permission card whose run has ended (stopped, failed) can't help anyone: deny it so its script stops waiting.
    fn drop_cards_of_ended_runs(&mut self) {
        let ended: Vec<ControlRequest> = self.control_requests.iter().filter(|r| r.run.as_deref().is_some_and(|id| {
            !self.recorders.contains_key(id) && self.runs.iter().any(|x| x.id == id && !x.status.is_active())
        })).cloned().collect();
        if ended.is_empty() { return; }
        self.control_requests.retain(|r| !ended.contains(r));
        self.bg.blocking(move || { for r in &ended { let _ = g("permissions::answer", || tc::permissions::answer(r, ControlDecision::Deny)); } }, |_, _| {});
    }

    pub fn answer_control(&mut self, r: &ControlRequest, d: ControlDecision) {
        let req = r.clone();
        self.control_requests.retain(|x| x.id != r.id);
        self.bg.blocking(move || {
            let _ = g("permissions::answer", || tc::permissions::answer(&req, d));
            let _ = g("permissions::answer_siblings", || tc::permissions::answer_siblings(&req, d));
            g("permissions::pending", tc::permissions::pending)
        }, |s, p| { if let Some(Some(p)) = p { s.control_requests = p; } });
        let kind = ctl_title(r.kind);
        match d {
            ControlDecision::Deny => self.toast(format!("Denied {} for {}.", kind.to_lowercase(), r.agent.clone().unwrap_or_else(|| "the agent".into())), true),
            ControlDecision::Always => self.toast(format!("{kind} is now always allowed. Change it in Settings > Agent tools."), false),
            ControlDecision::Thread => self.toast(format!("{kind} allowed for this chat."), false),
            ControlDecision::Once => {}
        }
        self.load_policies();
    }

    pub fn thread_title(&mut self, id: Option<&str>) -> Option<String> {
        let id = id?;
        let r = self.runs.iter().find(|r| r.id == id || r.thread() == id)?.clone();
        Some(self.thread(Some(r.thread())).map(|t| self.runs[t.runs[0]].title.clone()).unwrap_or(r.title))
    }

    // MARK: git

    pub fn refresh_git(&mut self) {
        let Some(ws) = self.workspace.clone() else { return };
        let w = ws.clone();
        self.bg.future(move || async move {
            let s = tc::git::status(&w).await;
            let log = if s.is_repo { tc::git::log(&w, 25).await } else { vec![] };
            (s, log)
        }, move |st, r| {
            if st.workspace.as_ref() != Some(&ws) { return; }
            let Some((s, log)) = r else { return };
            let keep = st.selected_change.as_ref().is_some_and(|p| s.files.iter().any(|f| &f.path == p));
            st.git_status = Some(s);
            st.git_log = log;
            if !keep { let first = st.git_status.as_ref().and_then(|s| s.files.first()).map(|f| f.path.clone()); st.select_change(first); }
            else if let Some(p) = st.selected_change.clone() { st.select_change(Some(p)); }
        });
    }

    pub fn select_change(&mut self, path: Option<String>) {
        self.selected_change = path.clone();
        let (Some(p), Some(ws), Some(gs)) = (path, self.workspace.clone(), self.git_status.as_ref()) else { self.change_diff = None; return };
        let Some(file) = gs.files.iter().find(|f| f.path == p).cloned() else { return };
        self.bg.future(move || async move { tc::git::diff(&ws, &file).await }, move |s, r| {
            if s.selected_change.as_deref() == Some(p.as_str()) { s.change_diff = Some((p, r.unwrap_or_else(|| "(diff unavailable: tensile-core git::diff)".into()))); }
        });
    }

    fn git_action(&mut self, label: &str, f: impl FnOnce(PathBuf) -> std::pin::Pin<Box<dyn std::future::Future<Output = Result<String, String>>>> + Send + 'static) {
        let Some(ws) = self.workspace.clone() else { return };
        if self.git_busy.is_some() { return; }
        self.git_busy = Some(label.to_string());
        self.bg.future(move || f(ws), |s, r| {
            s.git_busy = None;
            match r { Some(Ok(m)) => { if !m.is_empty() { s.toast(m, false) } } Some(Err(e)) => s.toast(e, true), None => s.toast("git isn't available yet (tensile-core git).", true) }
            s.refresh_git();
            s.tree.clear();
        });
    }

    pub fn toggle_stage(&mut self, f: &tc::git::GitFile) {
        let (p, unstage) = (vec![f.path.clone()], f.staged && !f.unstaged);
        self.git_action(if unstage { "Unstaging" } else { "Staging" }, move |ws| Box::pin(async move {
            if unstage { tc::git::unstage(&ws, &p).await } else { tc::git::stage(&ws, &p).await }.map(|_| String::new())
        }));
    }

    pub fn stage_all(&mut self, on: bool) {
        let Some(s) = &self.git_status else { return };
        let paths: Vec<String> = s.files.iter().filter(|f| if on { true } else { f.staged }).map(|f| f.path.clone()).collect();
        self.git_action("Staging", move |ws| Box::pin(async move {
            if on { tc::git::stage(&ws, &paths).await } else { tc::git::unstage(&ws, &paths).await }.map(|_| String::new())
        }));
    }

    pub fn commit(&mut self, push: bool) {
        let message = self.commit_message.trim().to_string();
        if message.is_empty() { self.toast("Write a commit message first.", true); return; }
        let Some(s) = self.git_status.clone() else { return };
        if s.files.is_empty() { return; }
        let all: Vec<String> = if s.files.iter().any(|f| f.staged) { vec![] } else { s.files.iter().map(|f| f.path.clone()).collect() };
        self.commit_message.clear();
        self.git_action(if push { "Committing and pushing" } else { "Committing" }, move |ws| Box::pin(async move {
            if !all.is_empty() { tc::git::stage(&ws, &all).await?; }
            let hash = tc::git::commit(&ws, &message).await?;
            if push {
                if s.remote_url.is_none() { return Ok(format!("Committed {hash}. This project has no remote yet; publish it to GitHub to push.")); }
                tc::git::push(&ws).await?;
                return Ok(format!("Committed {hash} and pushed to {}.", s.branch));
            }
            Ok(format!("Committed {hash}."))
        }));
    }

    pub fn push(&mut self) {
        let b = self.git_status.as_ref().map(|s| s.branch.clone()).unwrap_or_default();
        self.git_action("Pushing", move |ws| Box::pin(async move { tc::git::push(&ws).await.map(|_| format!("Pushed {b}.")) }));
    }
    pub fn pull(&mut self) {
        self.git_action("Pulling", |ws| Box::pin(async move {
            tc::git::pull(&ws).await.map(|o| if o.contains("Already up to date") { "Already up to date.".into() } else { "Pulled the latest changes.".into() })
        }));
    }
    pub fn git_init(&mut self) { self.git_action("Initialising", |ws| Box::pin(async move { tc::git::init(&ws).await.map(|_| "Initialised a git repository.".into()) })); }

    // MARK: projects

    pub fn create_project(&mut self, name: &str, git_init: bool, goal: Option<String>) {
        let parent = self.settings.projects_any();
        let name = name.trim();
        if name.is_empty() { return; }
        let dir = bridge::free_folder(&parent, name);
        if let Err(e) = std::fs::create_dir_all(&dir) { self.toast(format!("Could not create the folder: {e}"), true); return; }
        self.show_new_project = false;
        let d = dir.clone();
        let finish = move |s: &mut State| {
            s.open_workspace(d.clone());
            s.toast(format!("Created {} in {}.", d.file_name().unwrap_or_default().to_string_lossy(), bridge::tilde(&d.parent().unwrap_or(&d).to_string_lossy())), false);
            if let Some(goal) = goal { s.composer = goal; s.start_direct(); }
        };
        if git_init {
            let d2 = dir.clone();
            self.bg.future(move || async move { tc::git::init(&d2).await }, move |s, _| finish(s));
        } else { finish(self); }
    }

    fn start_new_project_from_goal(&mut self, goal: String) {
        let parent = self.settings.projects_any();
        let name = bridge::free_folder(&parent, &bridge::slug(&bridge::run_title(&goal))).file_name().unwrap_or_default().to_string_lossy().to_string();
        self.composer_new_project = false;
        self.composer.clear();
        self.create_project(&name, true, Some(goal));
    }

    pub fn clone_repo(&mut self) {
        let spec = self.clone_spec.trim().to_string();
        if spec.is_empty() || self.cloning.is_some() { return; }
        let mut name = spec.trim_end_matches('/').rsplit('/').next().unwrap_or("repo").to_string();
        if let Some(n) = name.strip_suffix(".git") { name = n.to_string(); }
        let url = if spec.contains("://") || spec.starts_with("git@") { spec.clone() } else { format!("https://github.com/{spec}.git") };
        let parent = self.settings.projects_any();
        let dest = bridge::free_folder(&parent, &name);
        self.cloning = Some(spec);
        self.bg.future(move || async move { let _ = std::fs::create_dir_all(&parent); tc::git::clone(&url, &dest).await }, move |s, r| {
            s.cloning = None;
            match r {
                Some(Ok(p)) => { s.show_clone = false; s.clone_spec.clear(); s.open_workspace(p); s.toast(format!("Cloned {name}."), false); }
                Some(Err(e)) => s.toast(e, true),
                None => s.toast("Cloning isn't available yet (tensile-core git::clone).", true),
            }
        });
    }

    // MARK: library

    pub fn which(name: &str) -> Option<String> { or("shell::which", || tc::shell::which(name), || fallback::which(name)) }

    pub fn refresh_tools(&mut self) {
        self.bg.blocking(|| {
            TOOLS.iter().map(|t| (t.id.to_string(), match t.id {
                "rust-anything" => or("rust_anything::binary", tc::rust_anything::binary, || State::which("rust-anything")),
                "markitdown" => tc::markdown::binary(),
                "ponytail" => tc::ponytail::installed().then(|| tc::ponytail::group_dir().to_string_lossy().to_string()),
                "obscura" => tc::obscura::binary(),
                _ => State::which(t.binary),
            })).collect::<HashMap<_, _>>()
        }, |s, r| { if let Some(m) = r { s.tool_installed = m; } });
        self.check_cli_versions();
    }

    /// Compares each installed agent CLI with its newest release (an old CLI ships an old model list).
    pub fn check_cli_versions(&mut self) {
        self.cli_checked = Some(Instant::now());
        self.bg.future(|| async { tc::cli_versions::check_all().await }, |s, r| {
            if let Some(v) = r { s.cli_versions = v.into_iter().map(|c| (c.id.clone(), c)).collect(); }
        });
    }

    /// Installed agent CLIs with a newer release: (index into TOOLS, installed, newest).
    pub fn outdated_clis(&self) -> Vec<(usize, String, String)> {
        TOOLS.iter().enumerate().filter(|(_, t)| matches!(self.tool_installed.get(t.id), Some(Some(_))))
            .filter_map(|(i, t)| self.cli_versions.get(t.id).filter(|v| v.update_available())
                .map(|v| (i, v.installed.clone().unwrap_or_default(), v.latest.clone().unwrap_or_default()))).collect()
    }

    /// Updates an installed agent CLI with the command that matches how it was installed, then rediscovers its models.
    pub fn update_tool(&mut self, i: usize) {
        let t = &TOOLS[i];
        let Some(Some(bin)) = self.tool_installed.get(t.id).cloned() else { return };
        let Some((prog, args)) = tc::cli_versions::update_command(t.id, &bin) else {
            self.toast(format!("Tensile doesn't know how to update {} here. Update it the way you installed it.", t.name), true);
            return;
        };
        // Afterwards run_tool_command refreshes the tools, which checks the versions again and clears the button.
        self.run_tool_command(t.id, t.name, prog, args, "updated");
    }

    /// Installs MarkItDown, Ponytail or Obscura (Tensile's own add-ons) with a live log. `quiet` (the automatic first-run
    /// install) only reports success.
    pub fn install_addon(&mut self, id: &'static str, quiet: bool) {
        if self.tool_busy.contains(id) { return; }
        self.tool_busy.insert(id.to_string());
        self.tool_logs.insert(id.to_string(), vec![]);
        let b = self.bg.clone();
        let log: Arc<dyn Fn(&str) + Send + Sync> = Arc::new(move |l: &str| {
            let l = l.to_string();
            b.send(Box::new(move |s: &mut State| { let v = s.tool_logs.entry(id.to_string()).or_default(); v.push(l); if v.len() > 2000 { v.drain(..500); } }));
        });
        self.bg.future(move || async move {
            match id { "markitdown" => tc::markdown::install(log).await, "obscura" => tc::obscura::install(log).await, _ => tc::ponytail::install(log).await }
        }, move |s, r| {
            s.tool_busy.remove(id);
            match r {
                Some(Ok(m)) => { s.tool_logs.entry(id.to_string()).or_default().push(m.clone()); s.toast(m, false); if id == "ponytail" { s.reload_skills(); } }
                Some(Err(e)) => { s.tool_logs.entry(id.to_string()).or_default().push(e.clone()); if !quiet { s.toast(e, true); } }
                None => { if !quiet { s.toast("The install stopped unexpectedly. See the log in Library > Tools.", true); } }
            }
            s.refresh_tools();
        });
    }

    pub fn install_tool(&mut self, i: usize) {
        let t = &TOOLS[i];
        if matches!(t.id, "markitdown" | "ponytail" | "obscura") { self.install_addon(t.id, false); return; }
        let cmd = if t.id == "rust-anything" { g("rust_anything::install_command", tc::rust_anything::install_command).flatten() }
            else { State::which(t.install[0]).map(|exe| (exe, t.install[1..].iter().map(|s| s.to_string()).collect())) };
        let Some((prog, args)) = cmd else {
            let need = match t.install[0] { "npm" => "Node.js", "cargo" => "Rust (rustup.rs) or Node.js", _ => "Homebrew (brew.sh)" };
            self.toast(format!("{} is missing. Install {need} first.", t.install[0]), true);
            return;
        };
        self.run_tool_command(t.id, t.name, prog, args, "installed");
    }

    /// Runs an install or update command for a tool with a live log, then refreshes tools and agents.
    fn run_tool_command(&mut self, id: &str, name: &str, prog: String, args: Vec<String>, done: &'static str) {
        if self.tool_busy.contains(id) { return; }
        let (id, name) = (id.to_string(), name.to_string());
        self.tool_busy.insert(id.clone());
        self.tool_logs.insert(id.clone(), vec![format!("$ {} {}", prog, args.join(" "))]);
        let (b1, b2) = (self.bg.clone(), self.bg.clone());
        let (i1, i2) = (id.clone(), id.clone());
        self.bg.future(move || async move {
            let on_out: Box<dyn FnMut(&str) + Send> = Box::new(move |l: &str| { let (l, i) = (l.to_string(), i1.clone()); b1.send(Box::new(move |s: &mut State| s.tool_logs.entry(i).or_default().push(l))) });
            let on_err: Box<dyn FnMut(&str) + Send> = Box::new(move |l: &str| { let (l, i) = (l.to_string(), i2.clone()); b2.send(Box::new(move |s: &mut State| s.tool_logs.entry(i).or_default().push(l))) });
            let r = tc::shell::run(&prog, &args, tc::shell::RunOptions { timeout_secs: Some(900.0), ..Default::default() }, Some(on_out), Some(on_err)).await;
            r.succeeded()
        }, move |s, ok| {
            s.tool_busy.remove(&id);
            let _ = g("shell::reset_cache", tc::shell::reset_cache);
            if ok == Some(true) { s.toast(format!("{name} {done}."), false); s.refresh_agents(); }
            else { s.toast(format!("{name} was not {done}. See the log in Library > Tools."), true); }
            s.refresh_tools();
        });
    }

    pub fn reload_skills(&mut self) {
        self.bg.blocking(load_skills_with_categories, |s, r| { if let Some((sk, c)) = r { s.skills = sk; s.skill_cat = c; } });
    }

    /// Installs skills dropped or picked from Finder: folders (containing SKILL.md, possibly nested) are copied in
    /// as-is; a `.zip` is extracted first (via macOS's own `unzip`, no new dependency) and then installed the same
    /// way. One toast at the end names everything that actually got added; a path with no SKILL.md anywhere in it
    /// is silently skipped rather than erroring the whole drop, so one bad file in a multi-drop doesn't block the rest.
    pub fn install_skill_paths(&mut self, paths: Vec<PathBuf>) {
        if paths.is_empty() { return; }
        self.bg.blocking(move || {
            let mut installed: Vec<String> = vec![];
            let mut errors: Vec<String> = vec![];
            for p in paths {
                let label = p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
                let is_zip = p.extension().map(|e| e.eq_ignore_ascii_case("zip")).unwrap_or(false);
                if is_zip {
                    let dir = std::env::temp_dir().join(format!("tensile-skill-zip-{}", uuid::Uuid::new_v4()));
                    let _ = std::fs::create_dir_all(&dir);
                    let ok = std::process::Command::new("/usr/bin/unzip").arg("-qq").arg(&p).arg("-d").arg(&dir)
                        .stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null())
                        .status().map(|s| s.success()).unwrap_or(false);
                    if ok {
                        match tensile_core::skills::install_from(&dir, Some(p.file_stem().unwrap_or_default().to_string_lossy().as_ref())) {
                            Ok(names) => installed.extend(names),
                            Err(e) => errors.push(format!("{label}: {e}")),
                        }
                    } else { errors.push(format!("{label}: couldn't unzip it")); }
                    let _ = std::fs::remove_dir_all(&dir);
                } else if p.is_dir() {
                    match tensile_core::skills::install_from(&p, None) {
                        Ok(names) => installed.extend(names),
                        Err(e) => errors.push(format!("{label}: {e}")),
                    }
                } else {
                    errors.push(format!("{label}: not a skill folder or a .zip of one"));
                }
            }
            (installed, errors)
        }, |s, r| {
            let Some((installed, errors)) = r else { s.toast("Couldn't add that skill.", true); return };
            if !installed.is_empty() { s.reload_skills(); }
            match (installed.len(), errors.len()) {
                (0, 0) => {}
                (n, 0) => s.toast(if n == 1 { format!("Added {}.", installed[0]) } else { format!("Added {n} skills: {}.", installed.join(", ")) }, false),
                (0, _) => s.toast(errors.join("; "), true),
                (n, _) => s.toast(format!("Added {n}; {}", errors.join("; ")), true),
            }
        });
    }

    pub fn skill_category(&self, s: &Skill) -> SkillCategory { self.skill_cat.get(&s.id()).copied().unwrap_or(SkillCategory::General) }

    pub fn toggle_skill(&mut self, s: &Skill) {
        let id = s.id();
        if let Some(i) = self.settings.disabled_skills.iter().position(|x| *x == id) { self.settings.disabled_skills.remove(i); } else { self.settings.disabled_skills.push(id); }
    }

    pub fn load_skill_body(&mut self, s: &Skill) {
        let (id, path) = (s.id(), PathBuf::from(&s.path).join("SKILL.md"));
        if self.skill_body.as_ref().is_some_and(|b| b.0 == id) { return; }
        self.skill_body = Some((id.clone(), String::new()));
        self.bg.blocking(move || fallback::skill_body(&std::fs::read_to_string(path).unwrap_or_default()), move |s, r| {
            if s.skill_body.as_ref().is_some_and(|b| b.0 == id) { s.skill_body = Some((id, r.unwrap_or_default())); }
        });
    }

    pub fn load_usage(&mut self) {
        if self.usage_today.is_some() { return; }
        self.usage_today = Some(vec![]);
        self.bg.blocking(tc::usage::today, |s, r| { s.usage_today = Some(r.unwrap_or_default()); });
    }

    // MARK: settings

    /// Loads what the Settings page shows (keys present, policies, memory, tool status) once per visit.
    pub fn settings_appeared(&mut self, visible: bool) {
        if !visible { self.settings_loaded_for_view = false; return; }
        if self.settings_loaded_for_view { return; }
        self.settings_loaded_for_view = true;
        self.cloud_keys = g("service_keys::cloud_providers", tc::service_keys::cloud_providers).map(|v| v.into_iter().map(|p| KeyRowInfo {
            account: p.keychain_account.into(), name: p.name.into(), env_key: p.env_key.into(), hint: String::new(), purpose: String::new(), signup: String::new() }).collect())
            .unwrap_or_else(|| CLOUD_FALLBACK.iter().map(|(a, n, e, h)| KeyRowInfo { account: (*a).into(), name: (*n).into(), env_key: (*e).into(), hint: (*h).into(), purpose: String::new(), signup: String::new() }).collect());
        for k in self.cloud_keys.iter_mut() { if let Some(f) = CLOUD_FALLBACK.iter().find(|f| f.0 == k.account) { if k.hint.is_empty() { k.hint = f.3.into(); } } }
        self.service_keys = g("service_keys::all", tc::service_keys::all).map(|v| v.into_iter().map(|k| KeyRowInfo {
            account: k.id.into(), name: k.name.into(), env_key: k.env_key.into(), hint: k.hint.into(), purpose: k.purpose.into(), signup: k.signup_url.into() }).collect())
            .unwrap_or_else(|| SERVICE_FALLBACK.iter().map(|(a, n, e, h, p, s)| KeyRowInfo { account: (*a).into(), name: (*n).into(), env_key: (*e).into(), hint: (*h).into(), purpose: (*p).into(), signup: (*s).into() }).collect());
        let accounts: Vec<String> = self.cloud_keys.iter().chain(self.service_keys.iter()).map(|k| k.account.clone()).collect();
        self.bg.blocking(move || {
            let present: HashMap<String, bool> = accounts.into_iter().map(|a| { let p = g("keychain::exists", || tc::keychain::exists(&a)).unwrap_or(false); (a, p) }).collect();
            let search = g("service_keys::active_search_provider", tc::service_keys::active_search_provider);
            let browser = g("home::browser_app", tc::home::browser_app);
            let cua = g("home::cua_driver", tc::home::cua_driver);
            (present, search, browser, cua)
        }, |s, r| { if let Some((p, sp, b, c)) = r { s.key_present = p; s.search_provider = sp; s.browser_app = b; s.cua_driver = c; } });
        self.load_policies();
        self.load_memory();
    }

    pub fn save_key(&mut self, account: &str, value: Option<String>) {
        let a = account.to_string();
        self.key_input.remove(account);
        self.bg.blocking(move || { let ok = g("keychain::set", || tc::keychain::set(&a, value.as_deref())); (a.clone(), value.is_some() && !value.as_deref().unwrap_or("").is_empty(), ok) },
            |s, r| {
                let Some((a, present, ok)) = r else { return };
                match ok {
                    Some(true) => { s.key_present.insert(a, present); s.toast(if present { "Saved to the Keychain." } else { "Removed from the Keychain." }, false); s.refresh_agents(); }
                    Some(false) => s.toast("The Keychain refused the change.", true),
                    None => s.toast("The Keychain isn't available yet (tensile-core keychain).", true),
                }
                s.search_provider = g("service_keys::active_search_provider", tc::service_keys::active_search_provider);
            });
    }

    pub fn load_policies(&mut self) {
        self.policies = ControlKind::ALL.iter().map(|k| (*k, g("permissions::policy", || tc::permissions::policy(*k)).unwrap_or(ControlPolicy::Ask))).collect();
        self.grant_count = g("permissions::grants", tc::permissions::grants).map(|g| g.len()).unwrap_or(0);
    }
    pub fn set_policy(&mut self, k: ControlKind, p: ControlPolicy) {
        if g("permissions::set_policy", || tc::permissions::set_policy(k, p)).is_none() { self.toast("Permissions aren't available yet (tensile-core permissions).", true); }
        self.load_policies();
    }
    pub fn clear_grants(&mut self) { let _ = g("permissions::clear_grants", tc::permissions::clear_grants); self.load_policies(); }

    pub fn load_memory(&mut self) {
        self.bg.blocking(|| {
            use tc::memory::{MemoryTarget, SEPARATOR};
            let m = or("memory::entries", || tc::memory::entries(MemoryTarget::Memory), || fallback::memory_entries(false)).join(SEPARATOR);
            let u = or("memory::entries", || tc::memory::entries(MemoryTarget::User), || fallback::memory_entries(true)).join(SEPARATOR);
            (m, u)
        }, |s, r| { s.memory_text = r; });
    }

    pub fn memory_limit(user: bool) -> usize {
        use tc::memory::MemoryTarget;
        or("memory::limit", || if user { MemoryTarget::User.limit() } else { MemoryTarget::Memory.limit() }, || if user { 1375 } else { 2200 })
    }

    pub fn save_memory(&mut self) {
        use tc::memory::MemoryTarget;
        let Some((m, u)) = self.memory_text.clone() else { return };
        let split = |s: &str| s.split('§').map(|x| x.trim().to_string()).filter(|x| !x.is_empty()).collect::<Vec<_>>();
        let (me, ue) = (split(&m), split(&u));
        for (user, e) in [(false, &me), (true, &ue)] {
            let size = e.iter().map(|x| x.chars().count()).sum::<usize>() + e.len().saturating_sub(1) * 3;
            if size > Self::memory_limit(user) { self.memory_msg = Some((format!("{} is over its {} character limit.", if user { "USER.md" } else { "MEMORY.md" }, Self::memory_limit(user)), true)); return; }
        }
        let r1 = or("memory::save_entries", || tc::memory::save_entries(MemoryTarget::Memory, &me), || fallback::save_memory(false, &me));
        let r2 = or("memory::save_entries", || tc::memory::save_entries(MemoryTarget::User, &ue), || fallback::save_memory(true, &ue));
        self.memory_msg = Some(match r1.and(r2) { Ok(_) => ("Saved.".into(), false), Err(e) => (e.to_string(), true) });
    }
}

pub fn ctl_title(k: ControlKind) -> String { g("permissions::ControlKind::title", || k.title().to_string()).unwrap_or_else(|| match k { ControlKind::Browser => "Browser".into(), ControlKind::Computer => "Computer use".into(), ControlKind::Command => "Command access".into(), ControlKind::Connector => "Connector access".into() }) }
pub fn ctl_detail(k: ControlKind) -> String {
    g("permissions::ControlKind::detail", || k.detail().to_string()).unwrap_or_else(|| match k {
        ControlKind::Browser => "It wants to open and control a real Chrome window: visit pages, click, type and read what is on screen.".into(),
        ControlKind::Computer => "It wants to control your Mac: see the screen, move the mouse, click and type in other apps.".into(),
        ControlKind::Command => "It wants to run a command that isn't pre-approved, or work outside the project.".into(),
        ControlKind::Connector => "It wants to use one of your connectors for something that may change data there.".into(),
    })
}
pub fn policy_title(p: ControlPolicy) -> String { g("permissions::ControlPolicy::title", || p.title().to_string()).unwrap_or_else(|| match p { ControlPolicy::Ask => "Ask me".into(), ControlPolicy::Allow => "Always allow".into(), ControlPolicy::Deny => "Never".into() }) }

pub fn cat_title(c: SkillCategory) -> String {
    g("skills::SkillCategory::title", || c.title().to_string()).unwrap_or_else(|| format!("{c:?}"))
}
pub fn cat_raw(c: SkillCategory) -> String { g("skills::SkillCategory::raw", || c.raw().to_string()).unwrap_or_else(|| format!("{c:?}").to_lowercase()) }

fn fallback_category(s: &Skill) -> SkillCategory {
    let hay = format!("{} {} {} {}", s.declared_category.clone().unwrap_or_default(), s.group.clone().unwrap_or_default(), s.tags.join(" "), s.name).to_lowercase();
    let rules: [(&[&str], SkillCategory); 10] = [
        (&["front", "design", " ui", "css", "web", "creative"], SkillCategory::Frontend), (&["secur"], SkillCategory::Security), (&["test", "tdd"], SkillCategory::Testing),
        (&["debug", "bug"], SkillCategory::Bugfix), (&["review"], SkillCategory::Review), (&["plan"], SkillCategory::Planning),
        (&["devops", "deploy", "docker", "ci"], SkillCategory::Devops), (&["doc", "writing", "note"], SkillCategory::Docs),
        (&["backend", "api", "server", "database"], SkillCategory::Backend), (&["prod", "monitor"], SkillCategory::Production),
    ];
    for (keys, c) in rules { if keys.iter().any(|k| hay.contains(k)) { return c; } }
    SkillCategory::General
}

fn load_skills_with_categories() -> (Vec<Skill>, HashMap<String, SkillCategory>) {
    let skills = or("skills::load_all", tc::skills::load_all, fallback::load_skills);
    let cats = skills.iter().map(|s| (s.id(), or("skills::SkillCategory::of", || SkillCategory::of(s), || fallback_category(s)))).collect();
    (skills, cats)
}

/// Older runs were titled with the whole prompt: give them a short one (tidyTitles).
fn tidy_titles(runs: &mut [Run]) {
    for r in runs.iter_mut() {
        if r.kind == RunKind::Task && (r.title == r.prompt || r.title.chars().count() > 60) {
            r.title = bridge::title_from_answer(r.answer()).unwrap_or_else(|| bridge::run_title(&r.prompt));
        } else if r.kind == RunKind::Task && r.title.contains(" · ") {
            r.title = r.title.replacen(" · ", ": ", 1);
        }
    }
}
