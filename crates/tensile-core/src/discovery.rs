//! Every agent and model on this Mac: agent CLIs on PATH, LM Studio / Ollama / llama.cpp / MLX servers, Colibri,
//! AirLLM, cloud APIs with keys, custom CLIs. Port of Discovery.swift. Probes run in parallel with short timeouts.
//! Apple's on-device model needs the Swift-only Foundation Models framework, so it is listed unavailable.
use crate::exec::{effort, j, local_servers};
use crate::model::{AgentDescriptor, AgentKind, Backend};
use crate::service_keys::CloudProvider;
use crate::settings::StudioSettings;
use crate::shell;
use futures_util::future::{join_all, BoxFuture, FutureExt};
use once_cell::sync::Lazy;
use parking_lot::Mutex;
use regex::Regex;
use serde_json::Value;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

pub struct CliDef { pub id: &'static str, pub family: &'static str, pub binary: &'static str, pub backend: Backend, pub install: &'static str }

pub const CLIS: [CliDef; 6] = [
    CliDef { id: "claude-code", family: "Claude Code", binary: "claude", backend: Backend::ClaudeCode, install: "npm install -g @anthropic-ai/claude-code" },
    CliDef { id: "codex", family: "Codex CLI", binary: "codex", backend: Backend::Codex, install: "npm install -g @openai/codex" },
    CliDef { id: "antigravity", family: "Antigravity CLI", binary: "agy", backend: Backend::Antigravity, install: "curl -fsSL https://antigravity.google/cli/install.sh | bash" },
    CliDef { id: "opencode", family: "OpenCode", binary: "opencode", backend: Backend::Opencode, install: "npm install -g opencode-ai" },
    CliDef { id: "gemini-cli", family: "Gemini CLI", binary: "gemini", backend: Backend::GeminiCli, install: "npm install -g @google/gemini-cli" },
    CliDef { id: "grok-build", family: "Grok Build", binary: "grok", backend: Backend::GrokBuild, install: "curl -fsSL https://x.ai/cli/install.sh | bash" },
];

/// Claude Code's `--model` aliases for the latest model of each family (alias, family name).
pub const CLAUDE_CODE_ALIASES: [(&str, &str); 4] = [("fable", "Fable"), ("opus", "Opus"), ("sonnet", "Sonnet"), ("haiku", "Haiku")];

pub const LM_STUDIO_BASE: &str = "http://127.0.0.1:1234/v1";
pub const OLLAMA_BASE: &str = "http://127.0.0.1:11434";

fn kind_order(k: AgentKind) -> usize { AgentKind::ALL.iter().position(|x| *x == k).unwrap_or(9) }

/// Finder-like name order: digit runs compare as numbers ("model 9" before "model 10").
fn natural_cmp(a: &str, b: &str) -> std::cmp::Ordering {
    static PARTS: Lazy<Regex> = Lazy::new(|| Regex::new(r"\d+|\D+").unwrap());
    let (a, b) = (a.to_lowercase(), b.to_lowercase());
    let pa: Vec<&str> = PARTS.find_iter(&a).map(|m| m.as_str()).collect();
    let pb: Vec<&str> = PARTS.find_iter(&b).map(|m| m.as_str()).collect();
    for (x, y) in pa.iter().zip(pb.iter()) {
        let o = match (x.parse::<u128>(), y.parse::<u128>()) { (Ok(m), Ok(n)) => m.cmp(&n), _ => x.cmp(y) };
        if o != std::cmp::Ordering::Equal { return o; }
    }
    pa.len().cmp(&pb.len())
}

pub async fn discover_all(settings: &StudioSettings) -> Vec<AgentDescriptor> {
    let s = settings.clone();
    let mut probes: Vec<BoxFuture<'static, Vec<AgentDescriptor>>> = vec![];
    for (i, _) in CLIS.iter().enumerate() { probes.push(async move { cli_agents(&CLIS[i]).await }.boxed()); }
    probes.push(async { apple_model() }.boxed());
    probes.push(lm_studio().boxed());
    probes.push(ollama().boxed());
    { let s = s.clone(); probes.push(async move { tokio::task::spawn_blocking(move || scan_model_files(&s)).await.unwrap_or_default() }.boxed()); }
    { let dir = s.colibri_path(); probes.push(async move { colibri(&dir).await }.boxed()); }
    { let s = s.clone(); probes.push(async move { airllm(&s) }.boxed()); }
    { let s = s.clone(); probes.push(async move { custom_clis(&s) }.boxed()); }
    for p in crate::service_keys::cloud_providers() { probes.push(async move { cloud(&p).await }.boxed()); }
    // Probes that hang (a broken CLI) don't hold up the list for more than a minute.
    let batches = tokio::time::timeout(std::time::Duration::from_secs(60), join_all(probes)).await.unwrap_or_default();
    let mut seen = HashSet::new();
    let mut all: Vec<AgentDescriptor> = batches.into_iter().flatten().filter(|a| seen.insert(a.id.clone())).collect();
    for a in all.iter_mut().filter(|a| a.kind == AgentKind::Local) { a.efforts = effort::documented(&a.provider_id, &a.model); }
    // Looked up last: it may have been connected or removed while the slow probes ran.
    all.extend(tokio::task::spawn_blocking(grok_bot).await.unwrap_or_default());
    all.sort_by(|a, b| {
        kind_order(a.kind).cmp(&kind_order(b.kind))
            .then_with(|| a.family.cmp(&b.family))
            .then_with(|| match (a.model == "default", b.model == "default") { (true, false) => std::cmp::Ordering::Less, (false, true) => std::cmp::Ordering::Greater, _ => natural_cmp(&a.name, &b.name) })
    });
    all
}

/// Forget cached probe results (the login PATH, MLX health) so a fresh install is found.
pub fn reset_cache() {
    shell::reset_cache();
    *MLX_HEALTH.lock() = None;
}

fn first_line(s: &str) -> Option<String> {
    s.split('\n').map(str::trim).find(|l| !l.is_empty()).map(|l| l.chars().take(80).collect())
}

// MARK: CLI agents

pub async fn cli_agents(def: &CliDef) -> Vec<AgentDescriptor> {
    let Some(bin) = shell::which(def.binary) else {
        let mut a = AgentDescriptor::new(&format!("{}:default", def.id), def.family, def.family, AgentKind::CliAgent, def.backend, "default", def.id);
        a.available = false;
        a.status_note = Some(format!("Not installed · {}", def.install));
        return vec![a];
    };
    let v = shell::capture(&bin, &["--version"], None, 10.0).await;
    let version = first_line(if v.stdout.trim().is_empty() { &v.stderr } else { &v.stdout });
    // (row key, the model passed to the CLI, display name). The key is the row id after "<cli>:" and is what settings
    // remember; for most CLIs it is the model itself.
    let same = |(m, n): (String, String)| (m.clone(), m, n);
    let mut efforts: HashMap<String, Vec<String>> = HashMap::new();
    let mut models: Vec<(String, String, String)> = vec![("default".into(), "default".into(), format!("{} (default model)", def.family))];
    match def.backend {
        Backend::ClaudeCode => {
            models.extend(claude_code_models().await);
            // From the list just fetched (or the last one); a model it says nothing about gets what the CLI takes.
            let list: Vec<ClaudeModel> = read_json(&claude_cache()).and_then(|v| serde_json::from_value(v).ok()).unwrap_or_default();
            for (_, m, _) in &models { efforts.insert(m.clone(), list.iter().find(|x| x.id == *m).and_then(|x| x.efforts.clone()).unwrap_or_else(effort::claude_cli)); }
        }
        Backend::Codex => {
            models.extend(tokio::task::spawn_blocking(codex_models_live).await.unwrap_or_default().into_iter().map(same));
            efforts = read_json(&crate::paths::home().join(".codex/models_cache.json")).map(|v| effort::of_codex(&v)).unwrap_or_default();
            let common = effort::shared(models.iter().filter_map(|m| efforts.get(&m.1)));
            efforts.insert("default".into(), common);
        }
        Backend::Antigravity => {
            let r = shell::capture(&bin, &["models"], None, 20.0).await;
            models.extend(parse_agy_models(&r.stdout).into_iter().map(same));
            // Its other rows have the level in the model name.
            efforts.insert("default".into(), ["low", "medium", "high", "xhigh"].map(String::from).into());
        }
        Backend::Opencode => {
            static ID: Lazy<Regex> = Lazy::new(|| Regex::new(r"^[\w.-]+/[\w.:@-]+$").unwrap());
            let r = shell::capture(&bin, &["models", "--verbose"], None, 20.0).await;
            efforts = effort::of_opencode(&r.stdout);
            models.extend(r.stdout.lines().map(str::trim).filter(|l| ID.is_match(l)).take(40).map(|l| (l.to_string(), l.to_string(), l.to_string())));
        }
        Backend::GeminiCli => {
            let r = shell::capture(&bin, &["models", "-o", "json"], None, 30.0).await;
            models.extend(parse_gemini_cli_models(&r.stdout).into_iter().map(same));
        }
        Backend::GrokBuild => {
            // Every model the signed-in account offers, uncapped: with a cursor.com login that is Cursor's catalogue.
            let r = shell::capture(&bin, &["models"], None, 30.0).await;
            let list = crate::exec::grok::parse_models(&r.stdout);
            // `grok models` has just refreshed this cache. Without it (a plain xAI account), what xAI documents.
            let cache = read_json(&crate::paths::home().join(".grok/agent-host/models_cache.json")).map(|v| effort::of_grok(&v)).unwrap_or_default();
            for (m, name) in &list {
                let e = cache.get(m).cloned().unwrap_or_else(|| effort::documented(def.id, m));
                if name.ends_with("(default)") { efforts.insert("default".into(), e.clone()); }
                efforts.insert(m.clone(), e);
            }
            models.extend(list.into_iter().map(same));
        }
        _ => {}
    }
    let mut seen = HashSet::new();
    models.into_iter().filter(|m| seen.insert(m.0.clone())).map(|(key, model, name)| {
        let mut a = AgentDescriptor::new(&format!("{}:{key}", def.id), &name, def.family, AgentKind::CliAgent, def.backend, &model, def.id);
        a.binary = Some(bin.clone());
        a.status_note = version.clone();
        a.efforts = efforts.get(&model).cloned().unwrap_or_default();
        a
    }).collect()
}

// MARK: model lists (live, so new releases show up without a Tensile update)

/// Claude Code's rows: the newest model of each Claude family (Fable, Opus, Sonnet, Haiku, and any family Anthropic
/// adds), with its real version ("Claude Opus 5.6"). Asked live from Anthropic's model list with Claude Code's own
/// sign-in, else the Anthropic key saved in Tensile; the last list is cached for offline launches. Rows are keyed by the
/// family alias (`claude-code:opus`), so a saved choice moves to the next version when it comes out. With no list at
/// all, the aliases run as they are (Claude Code resolves them).
pub async fn claude_code_models() -> Vec<(String, String, String)> {
    let cache = claude_cache();
    let live = fetch_claude_models().await;
    let list = match live {
        Some(l) if !l.is_empty() => {
            if let Ok(data) = serde_json::to_vec_pretty(&l) { let _ = std::fs::create_dir_all(crate::paths::cache_dir()); let _ = std::fs::write(&cache, data); }
            l
        }
        _ => std::fs::read(&cache).ok().and_then(|d| serde_json::from_slice::<Vec<ClaudeModel>>(&d).ok()).unwrap_or_default(),
    };
    let rows = latest_claude_per_family(&list);
    if !rows.is_empty() { return rows; }
    CLAUDE_CODE_ALIASES.iter().map(|(a, b)| (a.to_string(), a.to_string(), format!("Claude {b} (newest)"))).collect()
}

/// One entry of Anthropic's `/v1/models` list.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct ClaudeModel { pub id: String, #[serde(default)] pub display_name: String, #[serde(default)] pub created_at: String,
    #[serde(default)] pub efforts: Option<Vec<String>> }
fn claude_cache() -> std::path::PathBuf { crate::paths::cache_dir().join("claude-models.json") }

async fn fetch_claude_models() -> Option<Vec<ClaudeModel>> {
    let url = "https://api.anthropic.com/v1/models?limit=100";
    let version = crate::exec::http::ANTHROPIC_VERSION;
    let token = tokio::task::spawn_blocking(crate::usage::claude_oauth_token).await.ok().flatten();
    let res = match token {
        Some((t, _)) => {
            let bearer = format!("Bearer {t}");
            crate::exec::http::get_json(url, &[("authorization", &bearer), ("anthropic-beta", "oauth-2025-04-20"), ("anthropic-version", version)], 8.0).await
        }
        None => {
            let key = tokio::task::spawn_blocking(|| crate::service_keys::api_key("anthropic")).await.ok().flatten()?;
            crate::exec::http::get_json(url, &[("x-api-key", &key), ("anthropic-version", version)], 8.0).await
        }
    };
    let v = res.ok()?;
    Some(j::arr(&v, "data").iter().filter_map(|m| {
        let id = j::s(m, "id")?.to_string();
        Some(ClaudeModel { display_name: j::s(m, "display_name").unwrap_or(&id).to_string(), created_at: j::s(m, "created_at").unwrap_or("").to_string(), efforts: effort::of_claude(m), id })
    }).collect())
}

/// (family alias, model id, display name) for the newest model of each family, families in Claude Code's alias order
/// first, then any new ones. Newest = latest `created_at`, then the higher version in the id.
pub fn latest_claude_per_family(list: &[ClaudeModel]) -> Vec<(String, String, String)> {
    let mut best: std::collections::BTreeMap<String, &ClaudeModel> = Default::default();
    for m in list {
        let mut parts = m.id.split('-');
        if parts.next() != Some("claude") { continue; }
        let Some(family) = parts.next().filter(|f| f.chars().all(|c| c.is_ascii_lowercase()) && !f.is_empty()) else { continue };
        let newer = |old: &ClaudeModel| m.created_at.cmp(&old.created_at).then_with(|| natural_cmp(&m.id, &old.id)) == std::cmp::Ordering::Greater;
        match best.get(family) { Some(old) if !newer(old) => {} _ => { best.insert(family.to_string(), m); } }
    }
    let rank = |f: &str| CLAUDE_CODE_ALIASES.iter().position(|(a, _)| *a == f).unwrap_or(usize::MAX);
    let mut rows: Vec<(String, String, String)> = best.into_iter().map(|(f, m)| {
        let name = if m.display_name.trim().is_empty() { m.id.clone() } else { m.display_name.clone() };
        (f, m.id.clone(), name)
    }).collect();
    rows.sort_by(|a, b| rank(&a.0).cmp(&rank(&b.0)).then_with(|| a.0.cmp(&b.0)));
    rows
}

/// (slug, display name) of the models Codex offers this account right now (`codex app-server` → `model/list`), else
/// from the catalogue Codex caches in ~/.codex. Blocking.
pub fn codex_models_live() -> Vec<(String, String)> {
    let live: Vec<(String, String)> = crate::usage::codex_rpc("model/list", serde_json::json!({}), 15.0)
        .and_then(|r| r.get("result").cloned())
        .map(|r| j::arr(&r, "data").iter().filter(|m| j::b(m, "hidden") != Some(true)).filter_map(|m| {
            let slug = j::s(m, "model").or_else(|| j::s(m, "id"))?;
            Some((slug.to_string(), j::s(m, "displayName").unwrap_or(slug).to_string()))
        }).collect())
        .unwrap_or_default();
    if live.is_empty() { codex_models() } else { live }
}

/// `agy models`: `<id>\t<display name>` lines after "Fetching available models...". The display name drops the
/// version in the id ("gemini-4-hydrogen-high" → "Gemini Hydrogen (High)"), so it is put back: "Gemini 4 Hydrogen (High)".
pub fn parse_agy_models(out: &str) -> Vec<(String, String)> {
    static ID: Lazy<Regex> = Lazy::new(|| Regex::new(r"(?i)^[a-z0-9][a-z0-9._-]*[a-z0-9]$").unwrap());
    out.lines().filter_map(|line| {
        let mut cols = line.trim().splitn(2, '\t');
        let id = cols.next()?.trim();
        if !ID.is_match(id) || !(id.contains('-') || id.contains('.')) { return None; }
        let name = cols.next().map(str::trim).filter(|n| !n.is_empty()).map(|n| with_version(n, id)).unwrap_or_else(|| id.to_string());
        Some((id.to_string(), name))
    }).collect()
}

/// `name` with the version numbers of `id` inserted after its first word when the name leaves them out.
pub fn with_version(name: &str, id: &str) -> String {
    let nums: Vec<&str> = id.split(['-', '_']).filter(|p| !p.is_empty() && p.chars().all(|c| c.is_ascii_digit() || c == '.')).collect();
    if nums.is_empty() || nums.iter().all(|n| name.contains(n)) { return name.to_string(); }
    match name.split_once(' ') {
        Some((first, rest)) => format!("{first} {} {rest}", nums.join(".")),
        None => format!("{name} {}", nums.join(".")),
    }
}

/// `gemini models -o json`: `[{"id", "displayName", "description"}]`. Ids get readable names with their version
/// ("gemini-3.5-flash" → "Gemini 3.5 Flash"); "auto" names the models it picks between.
pub fn parse_gemini_cli_models(out: &str) -> Vec<(String, String)> {
    let start = out.find('[').unwrap_or(0);
    let Ok(Value::Array(arr)) = serde_json::from_str::<Value>(&out[start..]) else { return vec![] };
    arr.iter().filter_map(|m| {
        let id = j::s(m, "id").or_else(|| j::s(m, "modelId"))?.to_string();
        let shown = j::s(m, "displayName").unwrap_or(&id);
        let name = if id == "auto" {
            let picks = j::s(m, "description").and_then(|d| d.split_once(':')).map(|(_, l)| l.split(',').map(|x| pretty_model_id(x.trim())).collect::<Vec<_>>().join(" / "));
            match picks { Some(p) if !p.is_empty() => format!("Gemini Auto ({p})"), _ => "Gemini Auto".into() }
        } else if shown == id { pretty_model_id(&id) } else { shown.to_string() };
        Some((id, name))
    }).collect()
}

/// "gemini-3.1-flash-lite" → "Gemini 3.1 Flash Lite".
pub fn pretty_model_id(id: &str) -> String {
    id.split('-').filter(|p| !p.is_empty()).map(|p| {
        let mut c = p.chars();
        match c.next() { Some(f) if f.is_ascii_alphabetic() => f.to_ascii_uppercase().to_string() + c.as_str(), _ => p.to_string() }
    }).collect::<Vec<_>>().join(" ")
}

/// (slug, display name) of the models Codex offers this account, from the catalogue it caches in ~/.codex.
pub fn codex_models() -> Vec<(String, String)> {
    let cache = crate::paths::home().join(".codex/models_cache.json");
    let Some(v) = std::fs::read(&cache).ok().and_then(|d| serde_json::from_slice::<Value>(&d).ok()) else { return vec![] };
    j::arr(&v, "models").iter().filter(|m| j::s(m, "visibility") != Some("hide"))
        .filter_map(|m| { let slug = j::s(m, "slug")?; Some((slug.to_string(), j::s(m, "display_name").unwrap_or(slug).to_string())) }).collect()
}

pub fn custom_clis(s: &StudioSettings) -> Vec<AgentDescriptor> {
    s.custom_clis.iter().map(|c| {
        let bin = c.template.split(' ').next().unwrap_or("").to_string();
        let ok = !bin.is_empty() && shell::which(&bin).is_some();
        let mut a = AgentDescriptor::new(&format!("custom:{}", c.id), &c.name, &c.name, AgentKind::CliAgent, Backend::CustomCli, "default", "custom");
        a.available = ok;
        a.status_note = Some(if ok { c.template.clone() } else { format!("{bin} not found") });
        a.command_template = Some(c.template.clone());
        a
    }).collect()
}

// MARK: local

pub fn apple_model() -> Vec<AgentDescriptor> {
    let mut a = AgentDescriptor::new("apple:system", "Apple on-device model", "Apple Intelligence", AgentKind::OnDevice, Backend::AppleFoundation, "system", "apple");
    a.available = false;
    a.status_note = Some("Needs the Swift app (Foundation Models framework)".into());
    vec![a]
}

fn gb(bytes: f64) -> String { format!("{:.1} GB", bytes / 1e9) }

/// LM Studio's downloaded LLMs (`lms ls --json`; the server starts on first use), or the models a running server
/// lists when the lms CLI is missing.
pub async fn lm_studio() -> Vec<AgentDescriptor> {
    if let Some(lms) = shell::which("lms") {
        let r = shell::capture(&lms, &["ls", "--json"], None, 15.0).await;
        if let Ok(Value::Array(arr)) = serde_json::from_str::<Value>(&r.stdout) {
            let out: Vec<AgentDescriptor> = arr.iter().filter_map(|m| {
                if j::s(m, "type") != Some("llm") { return None; }
                let key = j::s(m, "modelKey")?;
                let size = j::f(m, "sizeBytes");
                let detail = [j::s(m, "paramsString").map(String::from), j::s(m, "format").map(|f| f.to_uppercase()),
                              j::s(j::obj(m, "quantization"), "name").map(String::from), size.map(gb)].into_iter().flatten().collect::<Vec<_>>().join(" · ");
                let mut a = AgentDescriptor::new(&format!("lmstudio:{key}"), j::s(m, "displayName").unwrap_or(key), "LM Studio", AgentKind::Local, Backend::OpenAiCompatible, key, "lmstudio");
                a.base_url = Some(LM_STUDIO_BASE.into());
                a.status_note = Some("Loads on first use".into());
                a.detail = Some(detail);
                a.size_bytes = size;
                a.params = j::s(m, "paramsString").map(String::from);
                Some(a)
            }).collect();
            if !out.is_empty() { return out; }
        }
    }
    let Ok(v) = crate::exec::http::get_json(&format!("{LM_STUDIO_BASE}/models"), &[], 2.0).await else { return vec![] };
    j::arr(&v, "data").iter().filter_map(|m| j::s(m, "id")).filter(|id| !id.contains("embed")).map(|id| {
        let mut a = AgentDescriptor::new(&format!("lmstudio:{id}"), id, "LM Studio", AgentKind::Local, Backend::OpenAiCompatible, id, "lmstudio");
        a.base_url = Some(LM_STUDIO_BASE.into());
        a.status_note = Some("Serving".into());
        a
    }).collect()
}

pub async fn ollama() -> Vec<AgentDescriptor> {
    if let Ok(v) = crate::exec::http::get_json(&format!("{OLLAMA_BASE}/api/tags"), &[], 2.0).await {
        return j::arr(&v, "models").iter().filter_map(|o| {
            let name = j::s(o, "name")?;
            let d = j::obj(o, "details");
            let size = j::f(o, "size");
            let mut a = AgentDescriptor::new(&format!("ollama:{name}"), name, "Ollama", AgentKind::Local, Backend::Ollama, name, "ollama");
            a.base_url = Some(OLLAMA_BASE.into());
            a.status_note = Some("Serving".into());
            a.detail = Some([j::s(d, "parameter_size").map(String::from), j::s(d, "quantization_level").map(String::from), size.map(gb)].into_iter().flatten().collect::<Vec<_>>().join(" · "));
            a.size_bytes = size;
            a.params = j::s(d, "parameter_size").map(String::from);
            Some(a)
        }).collect();
    }
    let Some(bin) = shell::which("ollama") else { return vec![] };
    let r = shell::capture(&bin, &["list"], None, 10.0).await;
    r.stdout.lines().skip(1).filter_map(|line| {
        let name = line.split_whitespace().next()?;
        let mut a = AgentDescriptor::new(&format!("ollama:{name}"), name, "Ollama", AgentKind::Local, Backend::Ollama, name, "ollama");
        a.base_url = Some(OLLAMA_BASE.into());
        a.available = false;
        a.status_note = Some("Ollama server is stopped. Start it in Runtimes.".into());
        Some(a)
    }).collect()
}

pub async fn colibri(dir: &Path) -> Vec<AgentDescriptor> {
    let Some(s) = local_servers::colibri_status(dir).await else { return vec![] };
    if !s.configured { return vec![]; }
    let model = s.model_id.clone().unwrap_or_else(|| "colibri".into());
    let ready = s.server_state.as_deref() == Some("ready");
    let mut a = AgentDescriptor::new(&format!("colibri:{model}"), &model, "Colibri", AgentKind::Local, Backend::OpenAiCompatible, &model, "colibri");
    a.base_url = s.openai_base.clone();
    a.status_note = Some(if ready { "Serving · experts stream from SSD" } else { "Starts on first use" }.into());
    a.detail = Some("Mixture-of-experts · SSD streaming".into());
    vec![a]
}

pub fn airllm(s: &StudioSettings) -> Vec<AgentDescriptor> {
    let ok = crate::exec::cli::airllm_venv().join(".tensile-ok").exists();
    s.airllm_models.iter().map(|m| {
        let problem = airllm_problem(m);
        let name = Path::new(m).file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| m.clone());
        let mut a = AgentDescriptor::new(&format!("airllm:{m}"), &name, "AirLLM", AgentKind::LayerStreaming, Backend::Airllm, m, "airllm");
        a.available = ok && problem.is_none();
        a.status_note = Some(problem.unwrap_or_else(|| if ok { "Loads one layer at a time · slow, low memory".into() } else { "Install AirLLM in Runtimes".into() }));
        a.detail = Some(m.clone());
        a.model_path = Some(m.clone());
        a
    }).collect()
}

fn expand_tilde(p: &str) -> String {
    if p == "~" || p.starts_with("~/") { format!("{}{}", crate::paths::home().to_string_lossy(), &p[1..]) } else { p.to_string() }
}
fn names_in(dir: &Path) -> Vec<String> {
    std::fs::read_dir(dir).map(|it| it.flatten().map(|e| e.file_name().to_string_lossy().to_string()).collect()).unwrap_or_default()
}
fn read_json(p: &Path) -> Option<Value> { std::fs::read(p).ok().and_then(|d| serde_json::from_slice(&d).ok()) }

/// Why AirLLM can't load this model, or None when it can. AirLLM reads Hugging Face weights (config.json plus
/// .safetensors or .bin) from a local folder or downloads them by repo id; it cannot read GGUF or MLX-quantised models.
pub fn airllm_problem(model: &str) -> Option<String> {
    let m = expand_tilde(model);
    let path = Path::new(&m);
    let looks_like_path = m.starts_with('/') || m.starts_with('.');
    if !path.exists() {
        if looks_like_path { return Some(format!("Folder not found: {model}")); }
        return if m.split('/').filter(|s| !s.is_empty()).count() == 2 { None } else { Some("Use a Hugging Face repo id (owner/name) or a local model folder.".into()) };
    }
    if !path.is_dir() {
        return Some(if m.to_lowercase().ends_with(".gguf") {
            "This is a GGUF file. AirLLM needs Hugging Face weights (config.json + .safetensors); run GGUF models through LM Studio or llama.cpp.".into()
        } else { "Pick the model folder, not a file.".into() });
    }
    let names = names_in(path);
    if names.iter().any(|n| n == "snapshots") {
        if let Some(snap) = names_in(&path.join("snapshots")).first() { return airllm_problem(&format!("{m}/snapshots/{snap}")); }
    }
    let has_weights = names.iter().any(|n| n.ends_with(".safetensors") || (n.starts_with("pytorch_model") && n.ends_with(".bin")));
    if !names.iter().any(|n| n == "config.json") || !has_weights {
        return Some(if names.iter().any(|n| n.to_lowercase().ends_with(".gguf")) {
            "This folder holds a GGUF model. AirLLM needs Hugging Face weights (config.json + .safetensors); run GGUF models through LM Studio or llama.cpp.".into()
        } else { "No config.json and .safetensors weights here, so AirLLM can't load it.".into() });
    }
    if read_json(&path.join("config.json")).map(|c| c.get("quantization").is_some()).unwrap_or(false) {
        return Some("This model is quantised for MLX. Run it with MLX-LM; AirLLM needs the original weights.".into());
    }
    None
}

fn file_size(p: &Path) -> Option<f64> { std::fs::metadata(p).ok().map(|m| m.len() as f64) }
fn mod_time(p: &Path) -> std::time::SystemTime { std::fs::metadata(p).and_then(|m| m.modified()).unwrap_or(std::time::UNIX_EPOCH) }

/// GGUF files and MLX folders outside LM Studio (Hugging Face cache, ~/models).
pub fn scan_model_files(_settings: &StudioSettings) -> Vec<AgentDescriptor> {
    let home = crate::paths::home();
    let mut out = vec![];
    let hub = home.join(".cache/huggingface/hub");
    for repo in names_in(&hub).into_iter().filter(|n| n.starts_with("models--")) {
        let repo_id = repo["models--".len()..].replace("--", "/");
        let snaps_dir = hub.join(&repo).join("snapshots");
        let Some(snap) = names_in(&snaps_dir).into_iter().map(|n| snaps_dir.join(n)).max_by_key(|p| mod_time(p)) else { continue };
        out.extend(classify(&snap, &repo_id, "HF cache"));
    }
    for root in ["models", "Models", "llm-models"] {
        let root = home.join(root);
        let source = shell::tilde(&root.to_string_lossy());
        for name in names_in(&root) {
            let item = root.join(&name);
            if item.is_dir() { out.extend(classify(&item, &name, &source)); }
            else if name.to_lowercase().ends_with(".gguf") { out.push(gguf(&item, &source)); }
        }
    }
    out
}

fn gguf(file: &Path, source: &str) -> AgentDescriptor {
    let has_server = shell::which("llama-server").is_some();
    let bytes = std::fs::canonicalize(file).ok().and_then(|p| file_size(&p));
    let stem = file.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
    let path = file.to_string_lossy().to_string();
    let mut a = AgentDescriptor::new(&format!("gguf:{path}"), &stem, "llama.cpp", AgentKind::Local, Backend::OpenAiCompatible, &stem, "gguf");
    a.available = has_server;
    a.status_note = Some(if has_server { "GGUF · starts llama-server on demand" } else { "Install llama.cpp in Runtimes to run this GGUF" }.into());
    a.detail = Some([Some(source.to_string()), bytes.map(gb)].into_iter().flatten().collect::<Vec<_>>().join(" · "));
    a.model_path = Some(path);
    a.size_bytes = bytes;
    a
}

fn classify(folder: &Path, display_id: &str, source: &str) -> Vec<AgentDescriptor> {
    let names = names_in(folder);
    let mut out: Vec<AgentDescriptor> = names.iter().filter(|n| { let l = n.to_lowercase(); l.ends_with(".gguf") && !l.contains("mmproj") })
        .map(|n| gguf(&folder.join(n), source)).collect();
    if !names.iter().any(|n| n == "config.json") || !names.iter().any(|n| n.ends_with(".safetensors")) { return out; }
    let Some(cfg) = read_json(&folder.join("config.json")) else { return out };
    let archs: Vec<&str> = j::arr(&cfg, "architectures").iter().filter_map(|a| a.as_str()).collect();
    if !archs.iter().any(|a| a.ends_with("ForCausalLM") || a.ends_with("ForConditionalGeneration"))
        || archs.iter().any(|a| a.to_lowercase().contains("whisper")) || !names.iter().any(|n| n.starts_with("tokenizer")) { return out; }
    let is_mlx = cfg.get("quantization").is_some() || display_id.to_lowercase().contains("mlx");
    if is_mlx {
        let ok = mlx_healthy();
        let path = folder.to_string_lossy().to_string();
        let name = display_id.rsplit('/').next().unwrap_or(display_id);
        let mut a = AgentDescriptor::new(&format!("mlx:{path}"), name, "MLX-LM", AgentKind::Local, Backend::OpenAiCompatible, &path, "mlx");
        a.available = ok;
        a.status_note = Some(if ok { "MLX · starts mlx_lm.server on demand" } else { "MLX-LM is missing or broken · install it in Runtimes" }.into());
        a.detail = Some(format!("{display_id} · {source}"));
        a.model_path = Some(path);
        a.size_bytes = Some(names.iter().filter(|n| n.ends_with(".safetensors")).filter_map(|n| std::fs::canonicalize(folder.join(n)).ok().and_then(|p| file_size(&p))).sum());
        out.push(a);
    }
    out
}

static MLX_HEALTH: Mutex<Option<bool>> = Mutex::new(None);

/// mlx_lm.server exists and starts (an incompatible transformers install can break it). Checked once per process.
pub fn mlx_healthy() -> bool {
    let mut g = MLX_HEALTH.lock();
    if let Some(h) = *g { return h; }
    let ok = local_servers::mlx_server_binary().map(|bin| {
        let Ok(mut child) = std::process::Command::new(bin).arg("--help").env_clear().envs(shell::child_env(&Default::default()))
            .stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).spawn() else { return false };
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(30);
        loop {
            match child.try_wait() {
                Ok(Some(st)) => return st.success(),
                Ok(None) if std::time::Instant::now() < deadline => std::thread::sleep(std::time::Duration::from_millis(50)),
                _ => { let _ = child.kill(); let _ = child.wait(); return false; }
            }
        }
    }).unwrap_or(false);
    *g = Some(ok);
    ok
}

/// Hugging Face models AirLLM can stream layer by layer (Llama/Mistral architectures, not quantised for MLX).
pub fn airllm_candidates() -> Vec<String> {
    let hub: PathBuf = crate::paths::home().join(".cache/huggingface/hub");
    let mut out: Vec<String> = names_in(&hub).into_iter().filter(|n| n.starts_with("models--")).filter_map(|repo| {
        let snaps = hub.join(&repo).join("snapshots");
        let snap = names_in(&snaps).into_iter().next()?;
        let cfg = read_json(&snaps.join(snap).join("config.json"))?;
        if cfg.get("quantization").is_some() { return None; }
        let archs: Vec<&str> = j::arr(&cfg, "architectures").iter().filter_map(|a| a.as_str()).collect();
        (archs.contains(&"LlamaForCausalLM") || archs.contains(&"MistralForCausalLM")).then(|| repo["models--".len()..].replace("--", "/"))
    }).collect();
    out.sort();
    out
}

// MARK: cloud

pub fn grok_bot_agent() -> AgentDescriptor {
    use crate::exec::grok_bot::{ACCOUNT, AGENT_ID, FAMILY};
    let mut a = AgentDescriptor::new(AGENT_ID, FAMILY, FAMILY, AgentKind::Cloud, Backend::GrokBot, "default", ACCOUNT);
    a.status_note = Some("Works on its own computer in the cloud".into());
    a
}

/// Listed once its webhook is saved (only looks whether the entry exists, so macOS never asks).
fn grok_bot() -> Vec<AgentDescriptor> { if crate::keychain::exists(crate::exec::grok_bot::ACCOUNT) { vec![grok_bot_agent()] } else { vec![] } }

static SKIP_MODELS: Lazy<Regex> = Lazy::new(|| Regex::new("(?i)embed|whisper|tts|dall-e|image|moderation|rerank|guard|transcribe|audio|realtime|search").unwrap());

pub async fn cloud(p: &CloudProvider) -> Vec<AgentDescriptor> {
    let Some(key) = crate::service_keys::api_key(p.id) else { return vec![] };
    // (model id, display name): the provider's own names where it gives them ("Claude Opus 5.6"), else the id.
    let named = |v: &Value, list: &str, id_key: &str, name_key: &str| -> Vec<(String, String)> {
        j::arr(v, list).iter().filter_map(|m| { let id = j::s(m, id_key)?; Some((id.to_string(), j::s(m, name_key).unwrap_or(id).to_string())) }).collect()
    };
    // The efforts the list itself gives, by model; the rest come from the provider's documentation.
    let mut efforts: HashMap<String, Vec<String>> = HashMap::new();
    let res = match p.backend {
        Backend::Anthropic => crate::exec::http::get_json(&format!("{}/v1/models?limit=100", p.base_url),
            &[("x-api-key", &key), ("anthropic-version", crate::exec::http::ANTHROPIC_VERSION)], 6.0).await
            .map(|v| { efforts = j::arr(&v, "data").iter().filter_map(|m| Some((j::s(m, "id")?.to_string(), effort::of_claude(m)?))).collect(); named(&v, "data", "id", "display_name") }),
        Backend::Gemini => crate::exec::http::get_json(&format!("{}/models?pageSize=200", p.base_url), &[("x-goog-api-key", &key)], 6.0).await
            .map(|v| j::arr(&v, "models").iter().filter(|m| j::strs(m, "supportedGenerationMethods").iter().any(|s| s == "generateContent"))
                .filter_map(|m| { let id = j::s(m, "name")?.replace("models/", ""); Some((id.clone(), j::s(m, "displayName").map(String::from).unwrap_or(id))) })
                .filter(|(n, _)| n.contains("gemini") || n.contains("gemma")).collect()),
        _ => crate::exec::http::get_json(&format!("{}/models", p.base_url), &[("authorization", &format!("Bearer {key}"))], 6.0).await
            .map(|v| {
                if p.id == "openrouter" { efforts = j::arr(&v, "data").iter().filter_map(|m| Some((j::s(m, "id")?.to_string(), effort::of_openrouter(m)))).collect(); }
                j::arr(&v, "data").iter().filter_map(|m| j::s(m, "id").map(|id| (id.to_string(), id.to_string()))).filter(|(id, _)| !SKIP_MODELS.is_match(id)).collect()
            }),
    };
    let mut ids = res.unwrap_or_default();
    if ids.is_empty() { ids = p.default_models.iter().map(|s| (s.to_string(), s.to_string())).collect(); }
    ids.into_iter().take(200).map(|(m, name)| {
        let mut a = AgentDescriptor::new(&format!("{}:{m}", p.id), &name, p.name, AgentKind::Cloud, p.backend, &m, p.id);
        a.base_url = Some(p.base_url.into());
        a.status_note = Some("Your API key".into());
        a.efforts = efforts.get(&m).cloned().unwrap_or_else(|| effort::documented(p.id, &m));
        a
    }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn newest_claude_of_each_family_with_its_version() {
        let m = |id: &str, name: &str, at: &str| ClaudeModel { id: id.into(), display_name: name.into(), created_at: at.into(), efforts: None };
        // Anthropic's list as it was on 22 Dec 2026, plus a made-up future family and a dated id.
        let list = vec![
            m("claude-sonnet-5-6", "Claude Sonnet 5.6", "2026-12-21T00:00:00Z"), m("claude-opus-5-6", "Claude Opus 5.6", "2026-12-21T00:00:00Z"),
            m("claude-fable-5-2", "Claude Fable 5.2", "2026-11-09T18:30:00Z"), m("claude-haiku-5-5", "Claude Haiku 5.5", "2026-10-07T18:00:00Z"),
            m("claude-sonnet-5-5", "Claude Sonnet 5.5", "2026-09-28T00:00:00Z"), m("claude-opus-5-5", "Claude Opus 5.5", "2026-09-21T16:24:00Z"),
            m("claude-opus-4-5-20251101", "Claude Opus 4.5", "2025-11-24T00:00:00Z"), m("claude-haiku-4-5-20251001", "Claude Haiku 4.5", "2025-10-15T00:00:00Z"),
            m("claude-lyric-1", "Claude Lyric 1", "2026-12-01T00:00:00Z"), m("not-a-claude", "x", "2027-01-01T00:00:00Z"),
        ];
        let rows = latest_claude_per_family(&list);
        assert_eq!(rows, vec![
            ("fable".to_string(), "claude-fable-5-2".to_string(), "Claude Fable 5.2".to_string()),
            ("opus".into(), "claude-opus-5-6".into(), "Claude Opus 5.6".into()),
            ("sonnet".into(), "claude-sonnet-5-6".into(), "Claude Sonnet 5.6".into()),
            ("haiku".into(), "claude-haiku-5-5".into(), "Claude Haiku 5.5".into()),
            ("lyric".into(), "claude-lyric-1".into(), "Claude Lyric 1".into()),
        ]);
        // A newer release replaces the row's model and name; the row key (what settings remember) stays.
        let mut next = list.clone();
        next.push(m("claude-opus-5-7", "Claude Opus 5.7", "2027-02-01T00:00:00Z"));
        let opus = latest_claude_per_family(&next).into_iter().find(|r| r.0 == "opus").unwrap();
        assert_eq!((opus.1.as_str(), opus.2.as_str()), ("claude-opus-5-7", "Claude Opus 5.7"));
        // Same day: the higher version wins whatever the list order.
        let same_day = vec![m("claude-opus-5-10", "Claude Opus 5.10", "2027-01-01"), m("claude-opus-5-9", "Claude Opus 5.9", "2027-01-01")];
        assert_eq!(latest_claude_per_family(&same_day)[0].1, "claude-opus-5-10");
    }

    #[test]
    fn agy_gemini_cli_and_names_keep_their_versions() {
        let agy = "Fetching available models...\ngemini-helium-high\tGemini Helium (High)\ngemini-4-hydrogen-low\tGemini Hydrogen (Low)\n\n";
        assert_eq!(parse_agy_models(agy), vec![("gemini-helium-high".to_string(), "Gemini Helium (High)".to_string()),
                                               ("gemini-4-hydrogen-low".into(), "Gemini 4 Hydrogen (Low)".into())]);
        assert_eq!(with_version("GPT-6-Luna", "gpt-6-luna"), "GPT-6-Luna");
        let gem = r#"Loaded cached credentials.
[{"modelId":"auto","id":"auto","displayName":"Auto","description":"Let Gemini CLI decide the best model for the task: gemini-2.5-pro, gemini-3.5-flash"},
 {"id":"gemini-3.5-flash","displayName":"gemini-3.5-flash","description":""},{"id":"gemini-3.1-flash-lite","displayName":"gemini-3.1-flash-lite"}]"#;
        assert_eq!(parse_gemini_cli_models(gem), vec![
            ("auto".to_string(), "Gemini Auto (Gemini 2.5 Pro / Gemini 3.5 Flash)".to_string()),
            ("gemini-3.5-flash".into(), "Gemini 3.5 Flash".into()), ("gemini-3.1-flash-lite".into(), "Gemini 3.1 Flash Lite".into())]);
        assert!(parse_gemini_cli_models("not json").is_empty());
    }

    #[test]
    fn natural_order() {
        let mut v = vec!["model 10", "Model 9", "alpha", "model 9b"];
        v.sort_by(|a, b| natural_cmp(a, b));
        assert_eq!(v, ["alpha", "Model 9", "model 9b", "model 10"]);
    }

    #[test]
    fn airllm_problems() {
        assert!(airllm_problem("meta-llama/Llama-3.1-8B").is_none());
        assert!(airllm_problem("/nonexistent/model").unwrap().starts_with("Folder not found"));
        assert!(airllm_problem("justaname").unwrap().contains("repo id"));
        let d = tempfile::tempdir().unwrap();
        std::fs::write(d.path().join("m.gguf"), "x").unwrap();
        assert!(airllm_problem(&d.path().join("m.gguf").to_string_lossy()).unwrap().contains("GGUF file"));
        assert!(airllm_problem(&d.path().to_string_lossy()).unwrap().contains("GGUF model"));
        std::fs::write(d.path().join("config.json"), r#"{"quantization":{"bits":4}}"#).unwrap();
        std::fs::write(d.path().join("model.safetensors"), "x").unwrap();
        assert!(airllm_problem(&d.path().to_string_lossy()).unwrap().contains("quantised for MLX"));
        std::fs::write(d.path().join("config.json"), r#"{"architectures":["LlamaForCausalLM"]}"#).unwrap();
        assert!(airllm_problem(&d.path().to_string_lossy()).is_none());
    }

    #[test]
    fn classify_gguf_and_mlx_folders() {
        let d = tempfile::tempdir().unwrap();
        std::fs::write(d.path().join("qwen-7b-q4.gguf"), "x").unwrap();
        std::fs::write(d.path().join("mmproj-f16.gguf"), "x").unwrap();
        let out = classify(d.path(), "org/qwen-7b", "HF cache");
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].provider_id, "gguf");
        assert_eq!(out[0].model, "qwen-7b-q4");
        assert_eq!(out[0].available, shell::which("llama-server").is_some());
        let m = tempfile::tempdir().unwrap();
        std::fs::write(m.path().join("config.json"), r#"{"architectures":["Qwen2ForCausalLM"],"quantization":{"bits":4}}"#).unwrap();
        std::fs::write(m.path().join("model.safetensors"), "0123456789").unwrap();
        std::fs::write(m.path().join("tokenizer.json"), "{}").unwrap();
        let out = classify(m.path(), "mlx-community/Qwen2-7B-4bit", "HF cache");
        assert_eq!(out.len(), 1);
        assert_eq!((out[0].provider_id.as_str(), out[0].name.as_str(), out[0].size_bytes), ("mlx", "Qwen2-7B-4bit", Some(10.0)));
    }

    #[test]
    fn custom_and_apple() {
        let mut s = StudioSettings::default();
        s.custom_clis.push(crate::settings::CustomCli { id: "1".into(), name: "Echo".into(), template: "echo {prompt}".into() });
        s.custom_clis.push(crate::settings::CustomCli { id: "2".into(), name: "Gone".into(), template: "no-such-tool-xyz {prompt}".into() });
        let c = custom_clis(&s);
        assert!(c[0].available && c[0].command_template.as_deref() == Some("echo {prompt}"));
        assert!(!c[1].available && c[1].status_note.as_deref() == Some("no-such-tool-xyz not found"));
        let a = apple_model();
        assert!(!a[0].available && a[0].backend == Backend::AppleFoundation);
    }

    /// Discovery on this Mac finds the agent CLIs that `which` finds, in parallel and in reasonable time.
    #[tokio::test]
    async fn discovers_cli_agents_on_this_mac() {
        crate::paths::testenv::home();
        let t = std::time::Instant::now();
        let all = tokio::spawn(async { discover_all(&StudioSettings::default()).await }).await.unwrap();
        let secs = t.elapsed().as_secs_f64();
        let mut installed = 0;
        for def in &CLIS {
            let rows: Vec<&AgentDescriptor> = all.iter().filter(|a| a.provider_id == def.id).collect();
            assert!(!rows.is_empty(), "{} listed", def.id);
            match shell::which(def.binary) {
                Some(bin) => {
                    installed += 1;
                    let d = rows.iter().find(|a| a.model == "default").expect("default model row");
                    assert!(d.available && d.binary.as_deref() == Some(bin.as_str()), "{}", def.id);
                    eprintln!("{}: {} rows, version {:?}", def.id, rows.len(), d.status_note);
                }
                None => assert!(rows.len() == 1 && !rows[0].available, "{} not installed", def.id),
            }
        }
        if shell::which("claude").is_some() { assert!(all.iter().any(|a| a.id == "claude-code:sonnet")); }
        assert!(all.iter().any(|a| a.id == "apple:system" && !a.available));
        // CLI agents come first, cloud last; ids are unique.
        let kinds: Vec<usize> = all.iter().map(|a| kind_order(a.kind)).collect();
        assert!(kinds.windows(2).all(|w| w[0] <= w[1]));
        let ids: HashSet<&str> = all.iter().map(|a| a.id.as_str()).collect();
        assert_eq!(ids.len(), all.len());
        let lm = all.iter().filter(|a| a.provider_id == "lmstudio").count();
        eprintln!("discovered {} agents ({} CLIs installed, {} LM Studio models) in {secs:.1}s", all.len(), installed, lm);
        assert!(secs < 60.0);
    }
}
