//! tensilectl: headless access to Tensile Studio's Rust engine, for scripting, verification and benchmarks.
//! Same commands as the Swift `studioctl`, plus `bench`.
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::process::exit;
use std::time::{Duration, Instant};

use tensile_core::exec::{self, tools, RunRequest};
use tensile_core::model::{AgentDescriptor, AgentKind, Backend, PermissionMode, Run, RunKind, RunStatus};
use tensile_core::recorder::RunRecorder;
use tensile_core::settings::StudioSettings;
use tensile_core::{devserver, git, workspace};

const USAGE: &str = "usage:
  tensilectl discover
  tensilectl run <agent-id> <prompt> [workspace-dir] [--json]
  tensilectl ask <agent-id> <workspace-dir> <prompt> [files...]
  tensilectl prompt <agent-id> <workspace-dir> <request>
  tensilectl tool <name> '<json>' [workspace-dir]
  tensilectl skills
  tensilectl serve <workspace-dir> [seconds]
  tensilectl quota [--live]                                  (--live asks Claude Code, Codex and Grok Build for their limits now)
  tensilectl usage-series hours|days|months                  (the Library > Usage chart's buckets)
  tensilectl transcribe <audio-or-video>                     (speech to text for attachments: local Whisper, else Groq/OpenAI)
  tensilectl runtimes
  tensilectl permissions [browser|computer|command|connector] [ask|allow|deny]
  tensilectl permissions watch                               (answer permission requests from Terminal; y/c/n per request)
  tensilectl mcp                                             (connectors: yours, and the ones other apps on this Mac use)
  tensilectl mcp tools <connector> | call <connector> <tool> ['<json>'] | ask <agent-id> <connector> <prompt>
  tensilectl git <workspace-dir>
  tensilectl runs <workspace-dir>
  tensilectl suggest <prompt>
  tensilectl bench [--agent <agent-id>] [--swift <path-to-studioctl>] [--runs N] [--dir <workspace-dir>] [--json]
  tensilectl markdown <file-or-url> | markdown --install     (MarkItDown: documents and YouTube links to Markdown)
  tensilectl attach-check <files...>                         (which files may be attached, and why not)
  tensilectl update [check|download|install]                 (GitHub Releases; download verifies and unpacks, install swaps the app)
  tensilectl context <workspace-dir>                         (context size of each chat and the compaction threshold)
  tensilectl ponytail install
  tensilectl obscura install | status                        (the agents' fast headless browser)
  tensilectl cloud link | status | unlink | serve [--terminal]   (Tensile Cloud; TENSILE_CLOUD_URL overrides the server; link asks you to allow the account)
  tensilectl cli-versions [--update]                         (agent CLIs: installed vs newest; --update updates the old ones)
  tensilectl skill-fingerprints <skills-dir>";

fn usage() -> ! {
    println!("{USAGE}");
    exit(2)
}

fn ms(d: Duration) -> f64 { d.as_secs_f64() * 1000.0 }

fn pad(s: &str, n: usize) -> String {
    let len = s.chars().count();
    if len >= n { s.to_string() } else { format!("{s}{}", " ".repeat(n - len)) }
}

fn abs_dir(p: &str) -> PathBuf {
    let path = PathBuf::from(p);
    let path = if path.is_absolute() { path } else { std::env::current_dir().unwrap_or_default().join(path) };
    std::fs::canonicalize(&path).unwrap_or(path)
}

async fn find_agent(id: &str) -> AgentDescriptor {
    let all = tensile_core::discovery::discover_all(&StudioSettings::load()).await;
    match all.into_iter().find(|a| a.id == id) {
        Some(a) => a,
        None => {
            eprintln!("No agent with id {id}. Run `tensilectl discover`.");
            exit(1)
        }
    }
}

fn summary(r: &Run) -> String {
    let mut s = format!("status      {}{}\n", status_raw(r.status), r.error.as_ref().map(|e| format!(" — {e}")).unwrap_or_default());
    s += &format!("agent       {} · {}\n", r.agent.family, r.agent.model);
    s += &format!("command     {}\n", r.command.as_deref().unwrap_or("-"));
    s += &format!(
        "duration    {:.0} ms   first token {}   tok/s {}\n",
        r.duration_ms.unwrap_or(0.0),
        r.first_token_ms.map(|v| format!("{v:.0} ms")).unwrap_or("-".into()),
        r.tokens_per_second().map(|v| format!("{v:.1}")).unwrap_or("-".into())
    );
    let u = &r.usage;
    s += &format!(
        "tokens      in {}  out {}  reasoning {}  cache r/w {}/{}{}\n",
        u.input, u.output, u.reasoning, u.cache_read, u.cache_write, if u.estimated { " (est.)" } else { "" }
    );
    s += &format!(
        "cost        {}\n",
        r.cost_usd.map(|c| format!("${c:.5} ({})", r.cost_source.as_deref().unwrap_or(""))).unwrap_or("not reported".into())
    );
    s += &format!("requests    {}   tools {}   files {}   raw lines {}\n", r.api_calls.len(), r.tool_calls.len(), r.files.len(), r.raw_lines.len());
    if !r.thinking.is_empty() {
        s += &format!("thinking    {} chars\n", r.thinking.chars().count());
    }
    let answer: String = r.answer().trim().chars().take(600).collect();
    s += &format!("answer      {}\n", answer.replace('\n', "\n            "));
    s
}

fn status_raw(s: RunStatus) -> &'static str {
    match s {
        RunStatus::Queued => "queued",
        RunStatus::Running => "running",
        RunStatus::Succeeded => "succeeded",
        RunStatus::Failed => "failed",
        RunStatus::Cancelled => "cancelled",
    }
}

fn readable_dirs() -> Vec<String> { vec![tensile_core::paths::tensile_root().to_string_lossy().into_owned()] }

async fn markdown_cmd(pos: &[String]) {
    use tensile_core::markdown;
    let Some(src) = pos.get(1) else { usage() };
    if src == "--install" {
        let log: std::sync::Arc<dyn Fn(&str) + Send + Sync> = std::sync::Arc::new(|l: &str| println!("  {l}"));
        match markdown::install(log).await { Ok(m) => println!("{m}"), Err(e) => { eprintln!("{e}"); exit(1) } }
        return;
    }
    match markdown::binary() { Some(b) => eprintln!("MarkItDown: {b}"), None => { eprintln!("MarkItDown is not installed. Run: tensilectl markdown --install"); exit(4) } }
    let t = Instant::now();
    match markdown::convert(src, Duration::from_secs(300)) {
        Ok(md) => { print!("{md}"); eprintln!("\n[{} characters in {:.1} s]", md.chars().count(), t.elapsed().as_secs_f64()); }
        Err(e) => { eprintln!("{e}"); exit(3) }
    }
}

async fn update_cmd(pos: &[String]) {
    use tensile_core::updates;
    println!("this version  {}", updates::current_version());
    println!("feed          {}", updates::feed_url());
    let rel = match updates::check().await {
        Ok(Some(r)) => r,
        Ok(None) => { println!("up to date"); return; }
        Err(e) => { println!("check failed: {e}"); exit(1) }
    };
    println!("new version   {} ({}, {})", rel.version, rel.zip_name, tensile_core::shell::tilde(&rel.page));
    if !matches!(pos.get(1).map(String::as_str), Some("download" | "install")) { return; }
    let last = std::sync::Mutex::new(0u64);
    let file = match updates::download(&rel, |d, t| {
        let mut l = last.lock().unwrap();
        if d - *l > 2_000_000 || d == t { *l = d; println!("  {:.1} / {:.1} MB", d as f64 / 1e6, t as f64 / 1e6); }
    }).await { Ok(f) => f, Err(e) => { println!("download failed: {e}"); exit(1) } };
    println!("checksum ok   {}", file.display());
    let app = match updates::stage(&file, &rel) { Ok(app) => { println!("staged        {}", app.display()); app } Err(e) => { println!("stage failed: {e}"); exit(1) } };
    match updates::install_blocker() { Some(b) => println!("install       not possible here: {b}"), None => println!("install       ready") }
    if pos.get(1).map(String::as_str) == Some("install") {
        match updates::schedule_install(&app, false) {
            Ok(()) => println!("install       scheduled: the app is replaced as soon as this command exits"),
            Err(e) => { println!("install failed: {e}"); exit(1) }
        }
    }
}

fn context_cmd(pos: &[String]) {
    use tensile_core::compaction;
    if pos.len() < 2 { usage() }
    let dir = abs_dir(&pos[1]);
    let settings = StudioSettings::load();
    let mut runs: Vec<Run> = workspace::load_runs(&dir).into_iter().filter(|r| r.kind == RunKind::Task).collect();
    runs.sort_by(|a, b| a.started_at.cmp(&b.started_at));
    let mut threads: std::collections::BTreeMap<String, Vec<Run>> = Default::default();
    for r in runs { threads.entry(r.thread().to_string()).or_default().push(r); }
    println!("auto-compact {} at {}% of the model's window", if settings.auto_compact { "on" } else { "off" }, settings.compact_percent);
    for (id, rs) in threads {
        let last = rs.last().unwrap();
        let (comp, after) = compaction::since_last_compaction(&rs);
        let tokens = compaction::thread_tokens(rs.iter());
        let limit = compaction::threshold(&last.agent, settings.compact_percent, tokens);
        println!("{id}  {:>8} / {:<8} tokens  {} turns{}  {}  {}", tokens, limit, after.len(),
                 if comp.is_some() { " (after compaction)" } else { "" },
                 if compaction::should_compact_thread(rs.iter(), &last.agent, settings.auto_compact, settings.compact_percent) { "COMPACT NEXT" } else { "ok" }, rs[0].title);
    }
}

#[tokio::main]
async fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let json = args.iter().any(|a| a == "--json");
    let pos: Vec<String> = args.iter().filter(|a| *a != "--json").cloned().collect();
    let Some(cmd) = pos.first().map(String::as_str) else { usage() };
    match cmd {
        // Exits right away: `bench` spawns it to measure process start-up.
        "__noop" | "--version" | "version" => {
            if cmd != "__noop" {
                println!("tensilectl {}", env!("CARGO_PKG_VERSION"));
            }
        }
        "discover" => discover().await,
        "run" => run(&pos, json).await,
        "ask" => ask(&pos).await,
        "prompt" => prompt(&pos).await,
        "tool" => tool(&pos).await,
        "skills" => {
            let all = tensile_core::skills::load_all();
            println!("{} skills in {}", all.len(), tensile_core::skills::root().display());
            let disabled: BTreeSet<String> = StudioSettings::load().disabled_skills.into_iter().collect();
            println!("{}", tensile_core::skills::index(&all, &disabled, true));
        }
        "serve" => serve(&pos).await,
        "quota" => {
            if args.iter().any(|a| a == "--live") {
                let t = Instant::now();
                let n = tensile_core::usage::refresh_live().len();
                println!("asked the CLIs in {:.1} s: {n} with limits", t.elapsed().as_secs_f64());
            }
            quota()
        }
        "usage-series" => {
            use tensile_core::usage::{self as u, Granularity};
            let g = match pos.get(1).map(String::as_str) { Some("hours") => Granularity::Hours, Some("days") => Granularity::Days, Some("months") => Granularity::Months, _ => usage() };
            let entries = u::load(chrono::Utc::now() - chrono::Duration::days(400));
            for b in u::series(&entries, g, chrono::Utc::now()) {
                let fams: Vec<String> = b.by_family.iter().map(|(f, t)| format!("{f} {t}")).collect();
                println!("{:<8} runs {:>3}  in {:>9}  out {:>8}  ${:.2}  {}", b.label, b.runs, b.input, b.output, b.cost_usd, fams.join(", "));
            }
        }
        "transcribe" => {
            let Some(f) = pos.get(1) else { usage() };
            println!("engine: {}", tensile_core::transcribe::engine().unwrap_or("none"));
            match tensile_core::transcribe::transcribe_cached(Path::new(f)) { Ok(t) => println!("{t}"), Err(e) => { eprintln!("{e}"); exit(1) } }
        }
        "runtimes" => runtimes().await,
        "permissions" => permissions(&pos),
        "mcp" => mcp_cmd(&pos).await,
        "git" => git_cmd(&pos).await,
        "runs" => {
            if pos.len() < 2 { usage() }
            let dir = abs_dir(&pos[1]);
            for r in workspace::load_runs(&dir) {
                println!("{}  {:<9}  {}  {}", r.id, status_raw(r.status), r.agent.short_name(), r.title);
            }
        }
        "suggest" => suggest(&pos).await,
        "bench" => bench(&pos, json).await,
        "markdown" => markdown_cmd(&pos).await,
        "attach-check" => {
            if pos.len() < 2 { usage() }
            let mut bad = 0;
            for f in &pos[1..] {
                match tensile_core::attachments::check(Path::new(f)) {
                    Ok(()) => println!("ok       {f} ({})", tensile_core::attachments::kind(Path::new(f)).title()),
                    Err(e) => { bad += 1; println!("refused  {e}"); }
                }
            }
            if bad > 0 { exit(1) }
        }
        "update" => update_cmd(&pos).await,
        "context" => context_cmd(&pos),
        "ponytail" => {
            if pos.get(1).map(String::as_str) != Some("install") { usage() }
            let log: std::sync::Arc<dyn Fn(&str) + Send + Sync> = std::sync::Arc::new(|l: &str| println!("  {l}"));
            match tensile_core::ponytail::install(log).await { Ok(m) => println!("{m}"), Err(e) => { eprintln!("{e}"); exit(1) } }
        }
        "cli-versions" => {
            use tensile_core::cli_versions as cv;
            let update = args.iter().any(|a| a == "--update");
            for v in cv::check_all().await {
                let (i, l) = (v.installed.clone().unwrap_or_else(|| "?".into()), v.latest.clone().unwrap_or_else(|| "?".into()));
                println!("{:<12} installed {:<10} newest {:<10} {}", v.id, i, l, if v.update_available() { "UPDATE AVAILABLE" } else { "" });
                if !(update && v.update_available()) { continue; }
                let bin = tensile_core::cli_versions::CLIS.iter().find(|c| c.0 == v.id).and_then(|c| tensile_core::shell::which(c.1)).unwrap_or_default();
                let Some((prog, a)) = cv::update_command(&v.id, &bin) else { println!("  don't know how to update {}", v.id); continue };
                println!("  $ {prog} {}", a.join(" "));
                let r = tensile_core::shell::run(&prog, &a, tensile_core::shell::RunOptions { timeout_secs: Some(900.0), ..Default::default() }, None, None).await;
                let now = cv::installed_version(&bin).await.unwrap_or_else(|| "?".into());
                println!("  {} -> now {now}{}", if r.succeeded() { "ok" } else { "FAILED" }, if r.succeeded() { String::new() } else { format!("\n{}", r.stderr_tail()) });
            }
        }
        "cloud" => cloud_cmd(pos.get(1).map(String::as_str), args.iter().any(|a| a == "--terminal")).await,
        "obscura" => {
            match pos.get(1).map(String::as_str) {
                Some("install") => {
                    let log: std::sync::Arc<dyn Fn(&str) + Send + Sync> = std::sync::Arc::new(|l: &str| println!("  {l}"));
                    match tensile_core::obscura::install(log).await { Ok(m) => println!("{m}"), Err(e) => { eprintln!("{e}"); exit(1) } }
                }
                Some("status") | None => match tensile_core::obscura::binary() {
                    Some(b) => println!("installed  {} ({})", tensile_core::obscura::version().await.unwrap_or_else(|| "?".into()), tensile_core::shell::tilde(&b)),
                    None => { println!("not installed (tensilectl obscura install)"); exit(1) }
                },
                _ => usage(),
            }
        }
        "skill-fingerprints" => {
            if pos.len() < 2 { usage() }
            let root = abs_dir(&pos[1]);
            let root_s = root.to_string_lossy().to_string();
            for f in tensile_core::skills::top_level_skill_folders(&root, 4) {
                let rel = f.to_string_lossy().strip_prefix(&format!("{root_s}/")).unwrap_or(&f.to_string_lossy()).to_string();
                println!("{rel}\t{:016x}", tensile_core::home::skill_fingerprint(&f));
            }
        }
        _ => usage(),
    }
}

async fn discover() {
    let all = tensile_core::discovery::discover_all(&StudioSettings::load()).await;
    for kind in AgentKind::ALL {
        let group: Vec<_> = all.iter().filter(|a| a.kind == kind).collect();
        if group.is_empty() {
            continue;
        }
        println!("\n{}", kind.title().to_uppercase());
        for a in group {
            // The name the app shows, and the model passed to the agent when it differs from the row id.
            let model = if a.id.ends_with(&format!(":{}", a.model)) { String::new() } else { format!(" → {}", a.model) };
            println!(
                "  {} {} {} {}{}",
                if a.available { "●" } else { "○" },
                pad(&a.id, 52),
                pad(&format!("{}{model}", a.name), 44),
                a.status_note.as_deref().unwrap_or(""),
                a.detail.as_ref().map(|d| format!(" · {d}")).unwrap_or_default()
            );
        }
    }
}

async fn run(pos: &[String], json: bool) {
    if pos.len() < 3 { usage() }
    let agent = find_agent(&pos[1]).await;
    let dir = if pos.len() >= 4 { abs_dir(&pos[3]) } else { std::env::current_dir().unwrap_or_default() };
    let prompt = &pos[2];
    let run = Run::new(RunKind::Probe, "tensilectl", prompt, prompt, None, agent.clone(), &dir.to_string_lossy(), None, None, PermissionMode::ReadOnly);
    let rec = RunRecorder::new(run);
    let mut req = RunRequest::new(agent.clone(), prompt.clone(), None, dir, PermissionMode::ReadOnly);
    req.api_key = tensile_core::service_keys::api_key(&agent.provider_id);
    req.max_tokens = if agent.kind == AgentKind::CliAgent { None } else { Some(2048) };
    req.use_tools = false;
    exec::execute(req, rec.clone()).await;
    let r = rec.snapshot();
    if json {
        println!("{}", serde_json::to_string_pretty(&serde_json::to_value(&r).unwrap_or_default()).unwrap_or_default());
    } else {
        println!("{}", summary(&r));
    }
    exit(if r.status == RunStatus::Succeeded { 0 } else { 1 })
}

async fn ask(pos: &[String]) {
    // tensilectl ask <agent> <dir> "<prompt>" <file>...: a direct run with attachments, as the composer sends it
    if pos.len() < 4 { usage() }
    let agent = find_agent(&pos[1]).await;
    let dir = abs_dir(&pos[2]);
    let text = &pos[3];
    let files: Vec<PathBuf> = pos[4..].iter().map(|f| abs_dir(f)).collect();
    let atts = match tensile_core::attachments::stage(&files, &dir) {
        Ok(a) => a,
        Err(e) => {
            eprintln!("attachments: {e}");
            exit(1)
        }
    };
    let settings = StudioSettings::load();
    let skills = tensile_core::skills::load_all();
    let (ctx, used) = tensile_core::prompts::context_for(text, &agent, &dir, atts.clone(), &settings, &skills);
    let p = tensile_core::prompts::direct(text, &ctx);
    let mut run = Run::new(RunKind::Task, &tensile_core::text::run_title(text), text, &p.prompt, Some(p.system.clone()), agent.clone(),
        &dir.to_string_lossy(), None, None, PermissionMode::WorkspaceWrite);
    run.skills_used = used.clone();
    if !atts.is_empty() {
        run.attachments = Some(atts.clone());
    }
    let rec = RunRecorder::new(run);
    let mut req = RunRequest::new(agent.clone(), p.prompt.clone(), Some(p.system.clone()), dir.clone(), PermissionMode::WorkspaceWrite);
    req.api_key = tensile_core::service_keys::api_key(&agent.provider_id);
    req.max_tokens = if agent.kind == AgentKind::CliAgent { None } else { Some(16_000) };
    req.history = p.history;
    let native = agent.edits_files_natively();
    req.allowed_tools = if native { tensile_core::attachments::agent_tools(&atts) } else { vec![] };
    req.extra_read_dirs = if native { readable_dirs() } else { vec![] };
    req.extra_env = tensile_core::service_keys::environment(Some(&settings.image_model));
    // As the app does: permission cards name the agent and chat (answer them with `tensilectl permissions watch`).
    let run_id = rec.snapshot().id;
    req.extra_env.insert("TENSILE_RUN_ID".into(), run_id.clone());
    req.extra_env.insert("TENSILE_THREAD".into(), run_id);
    req.extra_env.insert("TENSILE_AGENT".into(), agent.short_name());
    req.connectors = settings.connectors.clone();
    if !native {
        req.images = tensile_core::attachments::image_parts(&atts);
    }
    if agent.backend == Backend::Codex {
        req.image_files = atts.iter().filter(|a| a.kind == tensile_core::model::AttachmentKind::Image).map(|a| a.path.clone()).collect();
    }
    println!("picked skills: {}", used.join(", "));
    exec::execute(req, rec.clone()).await;
    let r = rec.snapshot();
    workspace::save_run(&r);
    println!("{}", summary(&r));
    println!("full answer:\n{}", r.answer());
    let tools: Vec<String> = r.tool_calls.iter().map(|t| {
        let input: String = t.input.replace('\n', " ").chars().take(160).collect();
        format!("{}{}: {input}", t.name, if t.is_error { " (error)" } else { "" })
    }).collect();
    println!("tools: {}", tools.join("\n       "));
    exit(if r.status == RunStatus::Succeeded { 0 } else { 1 })
}

async fn prompt(pos: &[String]) {
    // tensilectl prompt <agent> <dir> "<request>": the system prompt and the message exactly as the composer sends them.
    if pos.len() < 4 { usage() }
    let agent = find_agent(&pos[1]).await;
    let dir = abs_dir(&pos[2]);
    let request = pos[3..].join(" ");
    let settings = StudioSettings::load();
    let skills = tensile_core::skills::load_all();
    let (ctx, used) = tensile_core::prompts::context_for(&request, &agent, &dir, vec![], &settings, &skills);
    let p = tensile_core::prompts::direct(&request, &ctx);
    println!(
        "mode: {}\npicked skills: {}\nsystem chars: {}\n--- SYSTEM ---\n{}\n--- MESSAGE (sent as typed) ---\n{}",
        agent.prompt_mode().raw(), used.join(", "), p.system.chars().count(), p.system, p.prompt
    );
}

async fn tool(pos: &[String]) {
    // tensilectl tool <name> '<json>' [dir]: runs one tool exactly as the agent loop does.
    if pos.len() < 3 { usage() }
    let dir = if pos.len() >= 4 { abs_dir(&pos[3]) } else { std::env::current_dir().unwrap_or_default() };
    let args: serde_json::Value = match serde_json::from_str(&pos[2]) {
        Ok(v @ serde_json::Value::Object(_)) => v,
        _ => {
            println!("arguments must be a JSON object");
            exit(2)
        }
    };
    let settings = StudioSettings::load();
    // Running a tool by hand is calling it, so the optional tools (Rust Anything) are available here.
    let ctx = tools::ToolContext {
        workspace: dir,
        permission: PermissionMode::WorkspaceWrite,
        env: tensile_core::service_keys::environment(Some(&settings.image_model)),
        recorder: None,
        optional_tools: [tensile_core::rust_anything::TOOL_NAME.to_string()].into_iter().collect(), hub: None };
    let out = tools::run(&pos[1], &args, &ctx).await;
    println!("{}", out.text);
    if let Some(img) = &out.image {
        println!("[image for the model: {}, {} bytes]", img.label, img.data.len());
    }
    exit(if out.is_error { 1 } else { 0 })
}

async fn serve(pos: &[String]) {
    // tensilectl serve <dir> [seconds]: what the Run app button does, headless.
    if pos.len() < 2 { usage() }
    let dir = abs_dir(&pos[1]);
    let wait: f64 = pos.get(2).and_then(|s| s.parse().ok()).unwrap_or(60.0);
    let Some(launch) = devserver::detect(&dir) else {
        println!("no way to run this project found");
        exit(1)
    };
    println!("launch: {}", launch.title);
    if let Some(k) = &launch.url_hint {
        println!("known url: {k}");
    }
    if let Some((p, a)) = &launch.install {
        println!("$ {p} {}  (in {})", a.join(" "), launch.cwd.display());
    }
    println!("$ {}  (in {})", launch.command_line(), launch.cwd.display());
    let mut handle = match devserver::start(&dir, launch.clone(), Box::new(|e| match e {
        devserver::DevEvent::Log(l) => println!("  | {l}"),
        devserver::DevEvent::Phase(p) => println!("  phase: {p}"),
        devserver::DevEvent::Url(u) => println!("  url: {u}"),
        devserver::DevEvent::Exited(c) => println!("  exited: {c}"),
    })) {
        Ok(h) => h,
        Err(e) => {
            println!("could not start: {e}");
            exit(1)
        }
    };
    let deadline = Instant::now() + Duration::from_secs_f64(wait);
    let mut ok = false;
    while Instant::now() < deadline {
        tokio::time::sleep(Duration::from_millis(500)).await;
        if let Some(u) = handle.url().or_else(|| launch.url_hint.clone()) {
            let probe = u.clone();
            if tokio::task::spawn_blocking(move || devserver::reachable(&probe)).await.unwrap_or(false) {
                println!("REACHABLE {u}");
                ok = true;
                break;
            }
        }
    }
    let port = handle.url().or_else(|| launch.url_hint.clone()).as_deref().and_then(devserver::port_of);
    tokio::task::spawn_blocking(move || handle.stop_blocking()).await.ok();
    if let Some(p) = port {
        let left = devserver::listeners(p);
        println!("stopped; listeners left on :{p}: {}", left.len());
    }
    exit(if ok { 0 } else { 1 })
}

fn quota() {
    // Limits the agent CLIs reported (the Swift app's quota.json), then today's usage per model.
    let file = tensile_core::paths::app_support().join("quota.json");
    if let Some(serde_json::Value::Object(m)) = std::fs::read(&file).ok().and_then(|d| serde_json::from_slice(&d).ok()) {
        for q in m.values() {
            let s = |k: &str| q.get(k).and_then(|v| v.as_str()).map(String::from);
            println!(
                "{}{}  status {}  reported {}",
                s("family").unwrap_or_default(),
                s("plan").map(|p| format!(" ({p})")).unwrap_or_default(),
                s("status").unwrap_or("-".into()),
                s("updatedAt").unwrap_or_default()
            );
            for w in q.get("windows").and_then(|w| w.as_array()).into_iter().flatten() {
                println!(
                    "  {:<16} {:5.1}%  resets {}",
                    w.get("name").and_then(|v| v.as_str()).unwrap_or(""),
                    w.get("usedPercent").and_then(|v| v.as_f64()).unwrap_or(0.0),
                    w.get("resetsAt").and_then(|v| v.as_str()).unwrap_or("-")
                );
            }
        }
    }
    let today = tensile_core::usage::today();
    if today.is_empty() {
        println!("today  no runs recorded");
    }
    for t in today {
        println!(
            "today  {}: {} runs, {} tokens (in {} / out {}){}",
            t.model, t.runs, t.input + t.output, t.input, t.output,
            if t.cost_usd > 0.0 { format!(", ${:.4}", t.cost_usd) } else { String::new() }
        );
    }
}

// MARK: runtimes (status only)

fn first_line(s: &str) -> Option<String> {
    s.lines().map(str::trim).find(|l| !l.is_empty()).map(|l| l.chars().take(80).collect())
}

async fn capture(program: &str, args: &[&str], secs: u64) -> Option<(i32, String, String)> {
    let mut cmd = tokio::process::Command::new(program);
    cmd.args(args).env_remove("NODE_ENV").kill_on_drop(true).stdin(std::process::Stdio::null());
    let out = tokio::time::timeout(Duration::from_secs(secs), cmd.output()).await.ok()?.ok()?;
    Some((out.status.code().unwrap_or(-1), String::from_utf8_lossy(&out.stdout).into_owned(), String::from_utf8_lossy(&out.stderr).into_owned()))
}

fn tilde(p: &str) -> String {
    let home = tensile_core::paths::home().to_string_lossy().into_owned();
    match p.strip_prefix(&home) { Some(r) => format!("~{r}"), None => p.to_string() }
}

struct RtStatus { installed: bool, running: Option<bool>, version: Option<String>, note: String, details: Vec<(String, String)> }

async fn runtime_status(id: &str, settings: &StudioSettings) -> RtStatus {
    use tensile_core::shell::which;
    let st = |installed: bool, note: &str| RtStatus { installed, running: None, version: None, note: note.into(), details: vec![] };
    match id {
        "colibri" => {
            let dir = settings.colibri_dir.as_ref().map(PathBuf::from).unwrap_or_else(|| tensile_core::paths::home().join("colibri"));
            let cli = dir.join("c/coli");
            if !cli.exists() {
                return st(false, "Not installed");
            }
            let mut s = st(true, "Engine downloaded");
            s.details.push(("Folder".into(), tilde(&dir.to_string_lossy())));
            if let Some(py) = which("python3") {
                if let Some((_, out, _)) = capture(&py, &[&cli.to_string_lossy(), "status", "--json"], 30).await {
                    if let Ok(o) = serde_json::from_str::<serde_json::Value>(&out) {
                        let state = o.pointer("/server/state").and_then(|v| v.as_str()).unwrap_or("");
                        let model = o.pointer("/server/model_id").and_then(|v| v.as_str());
                        s.running = Some(state == "ready");
                        if let Some(m) = model { s.details.push(("Model".into(), m.into())); }
                        if let Some(b) = o.pointer("/server/urls/openai_base_url").and_then(|v| v.as_str()) { s.details.push(("OpenAI URL".into(), b.into())); }
                        if let Some(p) = o.pointer("/install/phase").and_then(|v| v.as_str()) { s.details.push(("Install phase".into(), p.into())); }
                        let done = o.pointer("/install/done").and_then(|v| v.as_f64());
                        let total = o.pointer("/install/total").and_then(|v| v.as_f64());
                        if let (Some(d), Some(t)) = (done, total) {
                            if t > 0.0 { s.details.push(("Download".into(), format!("{:.1} / {:.1} GB", d / 1e9, t / 1e9))); }
                        }
                        s.details.sort();
                        let installing = o.pointer("/install/running").and_then(|v| v.as_bool()).unwrap_or(false);
                        s.note = if installing { format!("Installing ({})…", o.pointer("/install/phase").and_then(|v| v.as_str()).unwrap_or("working")) }
                            else if state == "ready" { format!("Serving {}", model.unwrap_or("a model")) }
                            else if o.get("configured").and_then(|v| v.as_bool()).unwrap_or(false) {
                                if state == "loading" { "Loading the model…".into() } else { "Ready to start".into() }
                            }
                            else { "Engine downloaded. Pick a model to install.".into() };
                    }
                }
            }
            s
        }
        "airllm" => {
            let venv = tensile_core::paths::app_support().join("Runtimes/airllm-venv");
            let ok = venv.join(".tensile-ok").exists();
            let mut s = st(ok, if ok { "Ready. Add a Llama- or Mistral-style model by repo id or folder." } else { "Not installed" });
            if ok { s.details.push(("Python".into(), tilde(&venv.join("bin/python").to_string_lossy()))); }
            s
        }
        "ollama" => {
            let Some(bin) = which("ollama") else { return st(false, "Not installed") };
            let up = tokio::task::spawn_blocking(|| devserver::reachable("http://127.0.0.1:11434/api/tags")).await.unwrap_or(false);
            let v = capture(&bin, &["--version"], 8).await.and_then(|(_, o, e)| first_line(&(o + &e)));
            RtStatus { installed: true, running: Some(up), version: v, note: if up { "Serving on :11434".into() } else { "Installed, server stopped".into() }, details: vec![] }
        }
        "llamacpp" => {
            let Some(bin) = which("llama-server") else { return st(false, "Not installed") };
            let v = capture(&bin, &["--version"], 8).await.and_then(|(_, o, e)| first_line(if e.trim().is_empty() { &o } else { &e }));
            RtStatus { installed: true, running: None, version: v, note: "Starts on demand for GGUF files".into(), details: vec![] }
        }
        "mlx" => {
            let local = tensile_core::paths::home().join(".local/bin/mlx_lm.server");
            let bin = if local.is_file() { Some(local.to_string_lossy().into_owned()) } else { which("mlx_lm.server") };
            let Some(bin) = bin else { return st(false, "Not installed") };
            let mut s = match capture(&bin, &["--help"], 30).await {
                Some((0, _, _)) => st(true, "Starts on demand for MLX models"),
                other => st(false, &format!("Installed but broken: {}. Reinstall to fix.",
                    other.and_then(|(_, _, e)| e.lines().last().map(String::from)).unwrap_or("error".into()))),
            };
            s.details.push(("Binary".into(), tilde(&bin)));
            s
        }
        "lmstudio" => {
            let Some(bin) = which("lms") else { return st(false, "Not installed") };
            let o: serde_json::Value = capture(&bin, &["server", "status", "--json"], 15).await
                .and_then(|(_, out, _)| serde_json::from_str(&out).ok()).unwrap_or_default();
            let running = o.get("running").and_then(|v| v.as_bool()).unwrap_or(false);
            let port = o.get("port").and_then(|v| v.as_i64()).unwrap_or(1234);
            RtStatus { installed: true, running: Some(running), version: None,
                note: if running { format!("Server on :{port}") } else { "Installed, server stopped".into() }, details: vec![] }
        }
        "apple" => {
            // The Foundation Models availability check needs Swift; report the OS requirement only.
            let ver = capture("/usr/bin/sw_vers", &["-productVersion"], 5).await.map(|(_, o, _)| o.trim().to_string()).unwrap_or_default();
            let major: u32 = ver.split('.').next().and_then(|v| v.parse().ok()).unwrap_or(0);
            let arm = std::env::consts::ARCH == "aarch64";
            let possible = major >= 26 && arm;
            RtStatus { installed: possible, running: None, version: Some(format!("macOS {ver}")),
                note: if possible { "macOS supports it (availability is checked by the Swift app)".into() } else { "Needs macOS 26 on Apple silicon".into() }, details: vec![] }
        }
        _ => st(false, "unknown"),
    }
}

async fn runtimes() {
    let s = StudioSettings::load();
    let all = [("colibri", "Colibri"), ("airllm", "AirLLM"), ("ollama", "Ollama"), ("llamacpp", "llama.cpp"), ("mlx", "MLX-LM"), ("lmstudio", "LM Studio"), ("apple", "Apple Intelligence")];
    for (id, name) in all {
        let st = runtime_status(id, &s).await;
        println!(
            "{} {} {}{}{}",
            if st.installed { "●" } else { "○" }, pad(name, 20), st.note,
            st.version.map(|v| format!("  ({v})")).unwrap_or_default(),
            if st.running == Some(true) { "  [running]" } else { "" }
        );
        for (k, v) in st.details { println!("      {k}: {v}"); }
    }
}

/// Connectors from Terminal. `<connector>` is one the user added, a catalog id or an address.
///   mcp                                        the ones added, and those other apps on this Mac use
///   mcp tools <connector>                      its tools
///   mcp call <connector> <tool> ['<json>']     runs one
///   mcp ask <agent> <connector> "<prompt>"     a run that may use the connector, with the same access as a chat
async fn mcp_cmd(pos: &[String]) {
    use tensile_core::mcp::{self, Approval, Connector, Transport};
    let settings = StudioSettings::load();
    let find = |k: &str| -> Connector {
        if let Some(c) = settings.connectors.iter().find(|c| c.id == k) { return Connector { enabled: true, ..c.clone() }; }
        if let Some(p) = mcp::preset(k) { return p.connector(std::env::current_dir().ok().as_deref().filter(|_| p.access == mcp::Access::Folder), &settings.connectors); }
        Connector { id: "tensilectl".into(), name: k.into(), transport: Transport::Http { url: k.into() }, enabled: true, approval: Approval::Ask }
    };
    let cwd = std::env::current_dir().unwrap_or_default();
    let open = |c: Connector| { let cwd = cwd.clone(); async move { mcp::connect(&c, &cwd).await.unwrap_or_else(|e| { eprintln!("{}: {e}", c.name); exit(1) }) } };
    match (pos.get(1).map(String::as_str), pos.len()) {
        (None, _) => {
            for c in &settings.connectors { println!("{} {}  {}", if c.enabled { "●" } else { "○" }, pad(&c.name, 20), c.target()); }
            for f in mcp::found(Some(&cwd)) { println!("+ {}  {}  (in {})", pad(&f.connector.name, 20), f.connector.target(), f.source); }
        }
        (Some("tools"), 3..) => {
            let client = open(find(&pos[2])).await;
            for t in client.tools().await.unwrap_or_else(|e| { eprintln!("{e}"); exit(1) }) {
                println!("{}{}  {}", t.name, if t.read_only { " (read-only)" } else { "" }, t.description.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(110).collect::<String>());
            }
        }
        (Some("call"), 4..) => {
            let args = serde_json::from_str(pos.get(4).map(String::as_str).unwrap_or("{}")).unwrap_or_else(|e| { eprintln!("The arguments aren't JSON: {e}"); exit(2) });
            let (text, bad) = mcp::result_text(&open(find(&pos[2])).await.call(&pos[3], args).await.unwrap_or_else(|e| { eprintln!("{e}"); exit(1) }));
            println!("{text}");
            mcp::shutdown();
            if bad { exit(1) }
        }
        (Some("ask"), 5..) => {
            tensile_core::home::prepare();
            let agent = find_agent(&pos[2]).await;
            let c = find(&pos[3]);
            let run = Run::new(RunKind::Probe, "tensilectl", &pos[4], &pos[4], None, agent.clone(), &cwd.to_string_lossy(), None, None, PermissionMode::WorkspaceWrite);
            let rec = RunRecorder::new(run);
            let mut req = RunRequest::new(agent.clone(), pos[4].clone(), None, cwd.clone(), PermissionMode::WorkspaceWrite);
            req.api_key = tensile_core::service_keys::api_key(&agent.provider_id);
            req.connectors = vec![c];
            exec::execute(req, rec.clone()).await;
            mcp::shutdown();
            let r = rec.snapshot();
            println!("{}", summary(&r));
            for t in &r.tool_calls { println!("tool {}{}", t.name, if t.is_error { " (error)" } else { "" }); }
            if r.status != RunStatus::Succeeded { exit(1) }
        }
        _ => usage(),
    }
    mcp::shutdown();
}

fn permissions(pos: &[String]) {
    use tensile_core::permissions::{self as p, ControlKind, ControlPolicy};
    if pos.get(1).map(String::as_str) == Some("watch") { return permissions_watch(); }
    let kind = |s: &str| match s { "browser" => Some(ControlKind::Browser), "computer" => Some(ControlKind::Computer), "command" => Some(ControlKind::Command), "connector" => Some(ControlKind::Connector), _ => None };
    let policy = |s: &str| match s { "ask" => Some(ControlPolicy::Ask), "allow" => Some(ControlPolicy::Allow), "deny" => Some(ControlPolicy::Deny), _ => None };
    let policy_raw = |c: ControlPolicy| match c { ControlPolicy::Ask => "ask", ControlPolicy::Allow => "allow", ControlPolicy::Deny => "deny" };
    if pos.len() >= 3 {
        let (Some(k), Some(v)) = (kind(&pos[1]), policy(&pos[2])) else { usage() };
        p::set_policy(k, v);
    }
    for k in ControlKind::ALL {
        println!("{} {}", pad(k.raw(), 10), policy_raw(p::policy(k)));
    }
    let g = p::grants();
    if !g.is_empty() {
        println!("allowed for {} chat(s): {}", g.len(), g.iter().map(|(k, t)| format!("{} {t}", k.raw())).collect::<Vec<_>>().join(", "));
    }
}

/// `tensilectl permissions watch`: answers permission requests from Terminal while Tensile Studio is closed (or for
/// headless runs). Each request is printed; type y (allow once), c (allow for this chat) or n (deny). Allowed command
/// requests from tensile_run.py run here, as they would in the app. Ends at end of input.
fn permissions_watch() {
    use std::io::BufRead;
    use tensile_core::permissions::{self as p, ControlDecision};
    let (tx, rx) = std::sync::mpsc::channel::<String>();
    std::thread::spawn(move || { for l in std::io::stdin().lock().lines().map_while(Result::ok) { if tx.send(l).is_err() { break; } } });
    let mut answered = std::collections::HashSet::new();
    let mut beat = std::time::Instant::now() - std::time::Duration::from_secs(10);
    println!("Answering permission requests (y = allow once, c = allow for this chat, n = deny).");
    loop {
        if beat.elapsed().as_secs() >= 3 { p::heartbeat(); beat = std::time::Instant::now(); }
        if let Some(r) = p::pending().into_iter().find(|r| !answered.contains(&r.id)) {
            println!("\n{} wants {} ({}):\n{}", r.agent.as_deref().unwrap_or("An agent"), r.kind.title().to_lowercase(), r.workspace.as_deref().unwrap_or("-"), r.what);
            print!("allow? [y/c/n] ");
            let _ = std::io::Write::flush(&mut std::io::stdout());
            let line = loop {
                match rx.recv_timeout(std::time::Duration::from_secs(2)) {
                    Ok(l) => break Some(l),
                    Err(std::sync::mpsc::RecvTimeoutError::Timeout) => p::heartbeat(),
                    Err(_) => break None,
                }
            };
            let Some(line) = line else { p::app_stopped(); return };
            let d = match line.trim() { "y" | "yes" | "once" => ControlDecision::Once, "c" | "chat" => ControlDecision::Thread, _ => ControlDecision::Deny };
            println!("{}", d.raw());
            p::answer(&r, d);
            answered.insert(r.id);
        }
        std::thread::sleep(std::time::Duration::from_millis(250));
    }
}

async fn git_cmd(pos: &[String]) {
    // tensilectl git <dir>: status, numstat and the first file's diff, as the Changes view sees them
    if pos.len() < 2 { usage() }
    let dir = abs_dir(&pos[1]);
    let s = git::status(&dir).await;
    println!(
        "repo {}  branch {}  upstream {}  ahead {} behind {}  remote {}  github {}",
        s.is_repo, s.branch, s.upstream.as_deref().unwrap_or("-"), s.ahead, s.behind,
        s.remote_url.as_deref().unwrap_or("-"), s.github_slug().unwrap_or("-".into())
    );
    for f in &s.files {
        println!(
            "  {}{} {} +{} -{}  {}",
            if f.staged { "S" } else { " " }, if f.unstaged { "W" } else { " " }, pad(&f.label, 9),
            f.additions.unwrap_or(0), f.deletions.unwrap_or(0), f.path
        );
    }
    if let Some(f) = s.files.first() {
        let d = git::file_diff(&dir, f).await;
        println!("diff {}: {} lines, +{} -{}", d.path, d.lines.len(), d.additions(), d.deletions());
    }
    for c in git::log(&dir, 3).await {
        println!("  {} {}", c.short, c.subject);
    }
    if let Some(login) = git::github::login().await {
        println!("gh login: {login}");
    }
    if s.is_github() {
        if let Ok(prs) = git::github::pull_requests(&dir).await {
            println!("PRs: {}", prs.len());
        }
    }
}

/// The agent the app would pick: the default agent when it is available, else the first CLI agent, else any.
fn default_agent<'a>(agents: &'a [AgentDescriptor], preferred: Option<&str>) -> Option<&'a AgentDescriptor> {
    preferred
        .and_then(|id| agents.iter().find(|a| a.id == id))
        .or_else(|| agents.iter().find(|a| a.kind == AgentKind::CliAgent))
        .or_else(|| agents.first())
}

async fn suggest(pos: &[String]) {
    // tensilectl suggest "<prompt>": this Mac, every local model's verdict, and the agent Tensile would pick
    // (same output as `studioctl suggest`). Speeds measured by earlier runs in the current folder are used.
    use tensile_core::advisor::{self, MachineInfo, TaskSize};
    let prompt = pos[1..].join(" ");
    let settings = StudioSettings::load();
    let agents: Vec<AgentDescriptor> = tensile_core::discovery::discover_all(&settings).await.into_iter().filter(|a| a.available).collect();
    let speeds = advisor::measured_speeds(&workspace::load_runs(&std::env::current_dir().unwrap_or_default()));
    let m = MachineInfo::current();
    println!("{}  {:.0} GB RAM, {:.1} GB free, model budget {:.1} GB, ~{:.0} GB/s",
             m.chip, m.total_bytes / 1e9, m.available_bytes / 1e9, m.gpu_budget_bytes / 1e9, m.bandwidth_gbs());
    for a in agents.iter().filter(|a| advisor::is_candidate(a)) {
        let x = advisor::assess(a, &m, speeds.get(&a.id).copied());
        println!("  {} {} needs {:5.1} GB  ~{:3.0} tok/s{}  {}", if x.usable() { "●" } else { "○" }, pad(&a.short_name(), 44),
                 x.need_bytes / 1e9, x.tokens_per_second, if x.measured_speed { " (measured)" } else { "" },
                 x.problem.as_deref().unwrap_or("ok for small tasks"));
    }
    if !prompt.is_empty() {
        let size = TaskSize::from_prompt(&prompt);
        let cat = tensile_core::skills::SkillCategory::task_category_for_prompt(&prompt);
        let s = advisor::suggest(size, &cat, &agents, &m, settings.default_agent_id.as_deref(), &speeds);
        println!("title: {}", tensile_core::text::run_title(&prompt));
        println!("{} {cat} task -> {}", size.title(), s.as_ref().map(|s| s.agent_id.as_str()).unwrap_or("none"));
        println!("{}", s.as_ref().map(|s| s.reason.as_str()).unwrap_or(""));
        println!("runs locally: {}", devserver::is_run_request(&prompt));
    }
}

// MARK: bench

fn stats_line(v: &mut [f64]) -> String {
    if v.is_empty() {
        return "-".into();
    }
    v.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let med = v[v.len() / 2];
    format!("min {:7.1} ms  median {:7.1} ms  max {:7.1} ms", v[0], med, v[v.len() - 1])
}

/// Wall-clock times of `runs` launches, and the last non-zero exit code (a failed run is not comparable).
fn time_process(program: &Path, args: &[&str], runs: usize) -> (Vec<f64>, Option<i32>) {
    let mut failed = None;
    let times = (0..runs)
        .filter_map(|_| {
            let t = Instant::now();
            let st = std::process::Command::new(program).args(args).env_remove("NODE_ENV")
                .stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).status().ok()?;
            let elapsed = ms(t.elapsed());
            if !st.success() {
                failed = Some(st.code().unwrap_or(-1));
            }
            Some(elapsed)
        })
        .collect();
    (times, failed)
}

fn failed_note(f: Option<i32>) -> String { f.map(|c| format!("  [exit {c}: failed, not comparable]")).unwrap_or_default() }

async fn bench(pos: &[String], json: bool) {
    let opt = |name: &str| pos.iter().position(|a| a == name).and_then(|i| pos.get(i + 1)).cloned();
    let runs: usize = opt("--runs").and_then(|s| s.parse().ok()).unwrap_or(10).max(1);
    let agent_id = opt("--agent");
    let swift = opt("--swift").map(PathBuf::from);
    let dir = opt("--dir").map(|d| abs_dir(&d)).unwrap_or_else(|| std::env::current_dir().unwrap_or_default());
    let me = std::env::current_exe().unwrap_or_else(|_| PathBuf::from("tensilectl"));
    let mut out = serde_json::Map::new();
    let mut put = |k: &str, v: serde_json::Value| { out.insert(k.into(), v); };

    // 1. process start-up
    let (mut cold, _) = time_process(&me, &["__noop"], runs);
    println!("cold start (tensilectl __noop, {runs}x)      {}", stats_line(&mut cold));
    put("cold_start_ms", cold.clone().into());
    if let Some(sw) = &swift {
        // studioctl with no arguments prints its usage and exits: the closest no-op it has.
        let (mut s, _) = time_process(sw, &[], runs);
        println!("cold start (studioctl usage, {runs}x)       {}", stats_line(&mut s));
        put("swift_cold_start_ms", s.into());
    }

    // 2. in-process engine timings (a step whose module is unfinished is reported, not fatal)
    std::panic::set_hook(Box::new(|info| {
        let loc = info.location().map(|l| format!("{}:{}", l.file(), l.line())).unwrap_or_default();
        eprintln!("  (step skipped: panic at {loc})");
    }));
    fn guarded<T>(f: impl FnOnce() -> T) -> Option<T> { std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)).ok() }

    let t = Instant::now();
    let settings = guarded(StudioSettings::load).unwrap_or_default();
    let settings_ms = ms(t.elapsed());
    println!("settings load                            {settings_ms:7.1} ms");
    put("settings_ms", settings_ms.into());

    let t = Instant::now();
    let skills = guarded(tensile_core::skills::load_all);
    let skills_ms = ms(t.elapsed());
    if let Some(s) = &skills {
        println!("skills load ({} skills)                 {skills_ms:7.1} ms", s.len());
        put("skills_load_ms", skills_ms.into());
    }
    let skills = skills.unwrap_or_default();

    let t = Instant::now();
    let disabled: BTreeSet<String> = settings.disabled_skills.iter().cloned().collect();
    if let Some(index) = guarded(|| tensile_core::skills::index(&skills, &disabled, false)) {
        let index_ms = ms(t.elapsed());
        println!("skills index ({} chars)               {index_ms:7.1} ms", index.chars().count());
        put("skills_index_ms", index_ms.into());
    }

    async fn discover_timed(s: &StudioSettings) -> Option<(Vec<AgentDescriptor>, f64)> {
        let s = s.clone();
        let t = Instant::now();
        let agents = tokio::spawn(async move { tensile_core::discovery::discover_all(&s).await }).await.ok()?;
        Some((agents, ms(t.elapsed())))
    }
    let mut agents = vec![];
    if let Some((a, disc_ms)) = discover_timed(&settings).await {
        println!("discovery ({} agents, first call)       {disc_ms:7.1} ms", a.len());
        put("discovery_ms", disc_ms.into());
        agents = a;
        if let Some((_, disc2_ms)) = discover_timed(&settings).await {
            println!("discovery (second call)                  {disc2_ms:7.1} ms");
            put("discovery_second_ms", disc2_ms.into());
        }
    }

    let request = "Build a small landing page with a hero section and a contact form, then add tests.";
    let prompt_agent = agent_id.as_ref().and_then(|id| agents.iter().find(|a| &a.id == id)).cloned()
        .or_else(|| default_agent(&agents.iter().filter(|a| a.available).cloned().collect::<Vec<_>>(), settings.default_agent_id.as_deref()).cloned())
        .unwrap_or_else(|| AgentDescriptor::new("bench", "Bench", "Bench", AgentKind::Cloud, Backend::Anthropic, "bench", "anthropic"));
    let t = Instant::now();
    let built = guarded(|| {
        let (ctx, used) = tensile_core::prompts::context_for(request, &prompt_agent, &dir, vec![], &settings, &skills);
        (tensile_core::prompts::direct(request, &ctx), used)
    });
    if let Some((p, used)) = built {
        let prompt_ms = ms(t.elapsed());
        println!("system prompt build ({}, {} chars, {} skills) {prompt_ms:7.1} ms", prompt_agent.prompt_mode().raw(), p.system.chars().count(), used.len());
        put("system_prompt_ms", prompt_ms.into());
        put("system_prompt_chars", p.system.chars().count().into());
    }

    // 3. process-level comparisons with the Swift CLI
    let mut compare = |label: &str, args: &[&str], key: &str| {
        let (mut r, rf) = time_process(&me, args, runs.min(5));
        println!("tensilectl {label:<30} {}{}", stats_line(&mut r), failed_note(rf));
        let mut entry = serde_json::Map::new();
        entry.insert("rust_ms".into(), r.into());
        if let Some(sw) = &swift {
            let (mut s, sf) = time_process(sw, args, runs.min(5));
            println!("studioctl  {label:<30} {}{}", stats_line(&mut s), failed_note(sf));
            entry.insert("swift_ms".into(), s.into());
        }
        out.insert(key.into(), entry.into());
    };
    compare("skills", &["skills"], "process_skills");
    compare("discover", &["discover"], "process_discover");
    if let Some(id) = &agent_id {
        let d = dir.to_string_lossy().into_owned();
        compare(&format!("prompt {id}"), &["prompt", id, &d, request], "process_prompt");
    }

    // 4. time to first token
    if let Some(id) = agent_id {
        match agents.iter().find(|a| a.id == id) {
            None => println!("ttft: no agent with id {id}"),
            Some(agent) => {
                let probe = "Reply with the single word: ok";
                let run = Run::new(RunKind::Probe, "tensilectl bench", probe, probe, None, agent.clone(), &dir.to_string_lossy(), None, None, PermissionMode::ReadOnly);
                let rec = RunRecorder::new(run);
                let mut req = RunRequest::new(agent.clone(), probe.into(), None, dir.clone(), PermissionMode::ReadOnly);
                req.api_key = tensile_core::service_keys::api_key(&agent.provider_id);
                req.max_tokens = if agent.kind == AgentKind::CliAgent { None } else { Some(64) };
                req.use_tools = false;
                let t = Instant::now();
                let ok = tokio::spawn(exec::execute(req, rec.clone())).await.is_ok();
                let wall = ms(t.elapsed());
                if !ok {
                    println!("ttft {}: exec::execute is not available", agent.id);
                    return;
                }
                let r = rec.snapshot();
                println!(
                    "ttft {}: status {}  first byte {}  first token {}  total {:.0} ms (wall {wall:.0} ms){}",
                    agent.id, status_raw(r.status),
                    r.first_byte_ms.map(|v| format!("{v:.0} ms")).unwrap_or("-".into()),
                    r.first_token_ms.map(|v| format!("{v:.0} ms")).unwrap_or("-".into()),
                    r.duration_ms.unwrap_or(wall),
                    r.error.map(|e| format!("  error: {e}")).unwrap_or_default()
                );
                out.insert("ttft".into(), serde_json::json!({
                    "agent": agent.id, "status": status_raw(r.status), "first_byte_ms": r.first_byte_ms,
                    "first_token_ms": r.first_token_ms, "duration_ms": r.duration_ms, "wall_ms": wall,
                }));
            }
        }
    }
    if json {
        println!("{}", serde_json::to_string_pretty(&serde_json::Value::Object(out)).unwrap_or_default());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_agent_prefers_setting_then_cli() {
        let a = AgentDescriptor::new("cloud:x", "X", "X", AgentKind::Cloud, Backend::Anthropic, "x", "anthropic");
        let b = AgentDescriptor::new("claude-code:default", "Claude", "Claude Code", AgentKind::CliAgent, Backend::ClaudeCode, "default", "claude-code");
        let v = vec![a.clone(), b.clone()];
        assert_eq!(default_agent(&v, None).unwrap().id, b.id);
        assert_eq!(default_agent(&v, Some("cloud:x")).unwrap().id, a.id);
        assert_eq!(default_agent(&v, Some("missing")).unwrap().id, b.id);
        assert!(default_agent(&[], None).is_none());
    }

    #[test]
    fn stats_line_sorts() {
        let mut v = vec![3.0, 1.0, 2.0];
        assert!(stats_line(&mut v).starts_with("min     1.0 ms  median     2.0 ms"));
    }
}

/// Tensile Cloud from the command line: link this Mac, show the plan, unlink, or serve the relay without the app
/// (projects from the app's settings; chats and files from disk; sending messages needs the app).
async fn cloud_cmd(sub: Option<&str>, terminal: bool) {
    use tensile_core::cloud as tcc;
    let need_token = || tcc::token().unwrap_or_else(|| { eprintln!("Not linked. Run: tensilectl cloud link"); exit(1) });
    match sub {
        Some("link") => {
            let start = tcc::link_start(&tcc::default_host_name()).await.unwrap_or_else(|e| { eprintln!("{e}"); exit(1) });
            println!("Approve this code in your browser: {}\n  {}", start.code, start.url);
            let until = std::time::Instant::now() + std::time::Duration::from_secs(start.expires_in);
            loop {
                tokio::time::sleep(std::time::Duration::from_secs(start.interval.max(1))).await;
                match tcc::link_poll(&start.poll_token).await {
                    Ok(tcc::LinkPoll::Approved { token, host, user }) => {
                        let acc = tcc::Account { host, user };
                        if let Err(e) = tcc::save_account(&token, &acc) { eprintln!("{e}"); exit(1) }
                        // Nothing is served until the owner allows the account here (someone may have typed the code by chance).
                        println!("{} Only continue if this is your own GitHub account. [y/N] ", tcc::confirm_question(&acc.user));
                        let mut answer = String::new();
                        let _ = std::io::stdin().read_line(&mut answer);
                        if matches!(answer.trim().to_lowercase().as_str(), "y" | "yes") {
                            if let Err(e) = tcc::confirm(&token).await { eprintln!("{e}"); exit(1) }
                            println!("Linked as @{} ({}, host {})", tcc::display_text(&acc.user.login, 39), acc.host.name, acc.host.id);
                        } else {
                            let r = tcc::deny(&token, &acc.host.id).await;
                            println!("Refused; this Mac isn't linked.{}", if r.is_err() { " (Tensile Cloud couldn't be told; the link lapses there in 15 minutes.)" } else { "" });
                            exit(1)
                        }
                        return;
                    }
                    Ok(tcc::LinkPoll::Expired) => { eprintln!("The code expired."); exit(1) }
                    Ok(tcc::LinkPoll::Pending) if std::time::Instant::now() < until => {}
                    Ok(tcc::LinkPoll::Pending) => { eprintln!("The code expired."); exit(1) }
                    Err(e) => { eprintln!("{e}"); exit(1) }
                }
            }
        }
        Some("status") | None => {
            let Some(acc) = tcc::account() else { println!("not linked ({})", tcc::base_url()); exit(1) };
            match tcc::me(&need_token()).await {
                Ok(me) => println!("@{} · {} ({}) · plan {}{}{} · {}", me.user.login, acc.host.name, acc.host.id, me.plan.status, if me.plan.active { " (active)" } else { "" },
                    match me.plan.source.as_str() { "apple_iap" => " via the App Store", "complimentary" => " via free access", "dodo" => " via the web", _ => "" }, tcc::base_url()),
                Err(e) => { eprintln!("{e}"); exit(1) }
            }
        }
        Some("unlink") => {
            let acc = tcc::account().unwrap_or_else(|| { println!("not linked"); exit(0) });
            match tcc::unlink(&need_token(), &acc.host.id).await { Ok(()) => println!("unlinked"), Err(e) => { eprintln!("{e}"); exit(1) } }
        }
        Some("serve") => {
            let acc = tcc::account().unwrap_or_else(|| { eprintln!("Not linked. Run: tensilectl cloud link"); exit(1) });
            let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel::<tcc::host::AppCall>();
            let opts = tcc::host::Options { token: need_token(), name: acc.host.name.clone(), version: tensile_core::updates::current_version().to_string(),
                allow_terminal: std::sync::Arc::new(std::sync::atomic::AtomicBool::new(terminal)), wake: None };
            let host = tcc::host::spawn(&tokio::runtime::Handle::current(), opts, tx, |st| println!("relay: {st:?}"));
            let settings = tensile_core::settings::StudioSettings::load();
            println!("serving {} as {} (Ctrl-C to stop; terminal {})", tcc::relay_url(), acc.host.name, if terminal { "on" } else { "off" });
            while let Some(call) = rx.recv().await {
                let r = match call.method.as_str() {
                    "projects.list" => Ok(serde_json::Value::Array(settings.recent_workspaces.iter().filter(|p| std::path::Path::new(p).is_dir()).map(|p| serde_json::json!({
                        "path": p, "name": std::path::Path::new(p).file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default(), "current": false})).collect())),
                    "workspace.current" | "threads.list" | "thread.get" => Ok(serde_json::Value::Null),
                    "agents.list" => Ok(serde_json::json!([])),
                    _ => Err("Sending messages needs Tensile Studio open on this Mac.".to_string()),
                };
                let _ = call.reply.send(r);
            }
            drop(host);
        }
        _ => usage(),
    }
}
