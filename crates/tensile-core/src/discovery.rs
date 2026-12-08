//! Every agent and model on this Mac: agent CLIs on PATH, LM Studio / Ollama / llama.cpp / MLX servers, Colibri,
//! AirLLM, cloud APIs with keys, custom CLIs. Port of Discovery.swift. Probes run in parallel with short timeouts.
//! Apple's on-device model needs the Swift-only Foundation Models framework, so it is listed unavailable.
use crate::exec::{j, local_servers};
use crate::model::{AgentDescriptor, AgentKind, Backend};
use crate::service_keys::CloudProvider;
use crate::settings::StudioSettings;
use crate::shell;
use futures_util::future::{join_all, BoxFuture, FutureExt};
use once_cell::sync::Lazy;
use parking_lot::Mutex;
use regex::Regex;
use serde_json::Value;
use std::collections::HashSet;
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
    let mut models: Vec<(String, String)> = vec![("default".into(), format!("{} (default model)", def.family))];
    match def.backend {
        Backend::ClaudeCode => models.extend([("claude-opus-5-5", "Claude Opus 5.5"), ("claude-sonnet-5-5", "Claude Sonnet 5.5"), ("claude-haiku-5-5", "Claude Haiku 5.5")]
            .iter().map(|(a, b)| (a.to_string(), b.to_string()))),
        Backend::Codex => {
            models.extend(codex_models());
        }
        Backend::Antigravity => {
            static ID: Lazy<Regex> = Lazy::new(|| Regex::new(r"(?i)^[a-z0-9][a-z0-9._-]*[a-z0-9]").unwrap());
            let r = shell::capture(&bin, &["models"], None, 15.0).await;
            for line in r.stdout.lines() {
                if let Some(m) = ID.find(line.trim()) {
                    let id = m.as_str();
                    if id.contains('-') || id.contains('.') { models.push((id.into(), id.into())); }
                }
            }
        }
        Backend::Opencode => {
            static ID: Lazy<Regex> = Lazy::new(|| Regex::new(r"^[\w.-]+/[\w.:@-]+$").unwrap());
            let r = shell::capture(&bin, &["models"], None, 20.0).await;
            models.extend(r.stdout.lines().map(str::trim).filter(|l| ID.is_match(l)).take(40).map(|l| (l.to_string(), l.to_string())));
        }
        Backend::GrokBuild => {
            // Every model the signed-in account offers, uncapped: with a cursor.com login that is Cursor's catalogue.
            let r = shell::capture(&bin, &["models"], None, 30.0).await;
            models.extend(crate::exec::grok::parse_models(&r.stdout));
        }
        _ => {}
    }
    let mut seen = HashSet::new();
    models.into_iter().filter(|m| seen.insert(m.0.clone())).map(|(id, name)| {
        let mut a = AgentDescriptor::new(&format!("{}:{id}", def.id), &name, def.family, AgentKind::CliAgent, def.backend, &id, def.id);
        a.binary = Some(bin.clone());
        a.status_note = version.clone();
        a
    }).collect()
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

static SKIP_MODELS: Lazy<Regex> = Lazy::new(|| Regex::new("(?i)embed|whisper|tts|dall-e|image|moderation|rerank|guard|transcribe|audio|realtime|search").unwrap());

pub async fn cloud(p: &CloudProvider) -> Vec<AgentDescriptor> {
    let Some(key) = crate::service_keys::api_key(p.id) else { return vec![] };
    let res = match p.backend {
        Backend::Anthropic => crate::exec::http::get_json(&format!("{}/v1/models?limit=100", p.base_url),
            &[("x-api-key", &key), ("anthropic-version", crate::exec::http::ANTHROPIC_VERSION)], 6.0).await
            .map(|v| j::arr(&v, "data").iter().filter_map(|m| j::s(m, "id").map(String::from)).collect::<Vec<_>>()),
        Backend::Gemini => crate::exec::http::get_json(&format!("{}/models?pageSize=200", p.base_url), &[("x-goog-api-key", &key)], 6.0).await
            .map(|v| j::arr(&v, "models").iter().filter(|m| j::strs(m, "supportedGenerationMethods").iter().any(|s| s == "generateContent"))
                .filter_map(|m| j::s(m, "name").map(|n| n.replace("models/", ""))).filter(|n| n.contains("gemini") || n.contains("gemma")).collect()),
        _ => crate::exec::http::get_json(&format!("{}/models", p.base_url), &[("authorization", &format!("Bearer {key}"))], 6.0).await
            .map(|v| j::arr(&v, "data").iter().filter_map(|m| j::s(m, "id").map(String::from)).filter(|id| !SKIP_MODELS.is_match(id)).collect()),
    };
    let mut ids = res.unwrap_or_default();
    if ids.is_empty() { ids = p.default_models.iter().map(|s| s.to_string()).collect(); }
    ids.into_iter().take(200).map(|m| {
        let mut a = AgentDescriptor::new(&format!("{}:{m}", p.id), &m, p.name, AgentKind::Cloud, p.backend, &m, p.id);
        a.base_url = Some(p.base_url.into());
        a.status_note = Some("Your API key".into());
        a
    }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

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
        if shell::which("claude").is_some() { assert!(all.iter().any(|a| a.id == "claude-code:claude-sonnet-5-5")); }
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
