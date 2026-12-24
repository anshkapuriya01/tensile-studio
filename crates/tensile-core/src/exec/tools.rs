//! Tensile's tools for chat models: terminal, read_file, write_file, patch, search_files, web_search, web_extract,
//! browser_exec, computer_use, image_generate, skills_list, skill_view, skill_manage, memory, rust_anything
//! (optional). Port of Tools.swift with the security fixes (symlink-safe writes, protected dirs, read-only set).
//! Web, browser, desktop and image tools run the scripts in ~/.tensile/bin, which agent CLIs use too.
use crate::model::{Attachment, AttachmentKind, FileChangeKind, ImagePart, PermissionMode};
use crate::recorder::RunRecorder;
use crate::shell::{self, RunOptions};
use once_cell::sync::Lazy;
use regex::Regex;
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

#[derive(Clone)]
pub struct ToolContext {
    pub workspace: PathBuf,
    pub permission: PermissionMode,
    pub env: BTreeMap<String, String>,
    pub recorder: Option<RunRecorder>,
    pub optional_tools: BTreeSet<String>,
    pub hub: Option<std::sync::Arc<crate::mcp::Hub>>,
}
impl ToolContext {
    pub fn new(workspace: PathBuf, permission: PermissionMode) -> Self {
        ToolContext { workspace, permission, env: BTreeMap::new(), recorder: None, optional_tools: BTreeSet::new(), hub: None }
    }
}
#[derive(Clone, Debug)]
pub struct ToolOutput { pub text: String, pub is_error: bool, pub image: Option<ImagePart> }
impl ToolOutput {
    fn ok(t: impl Into<String>) -> Self { ToolOutput { text: t.into(), is_error: false, image: None } }
    fn fail(t: impl Into<String>) -> Self { ToolOutput { text: t.into(), is_error: true, image: None } }
}
#[derive(Clone, Debug)]
pub struct ToolSpec { pub name: String, pub description: String, pub parameters: Value }

// MARK: schemas

fn p(ty: &str, desc: &str) -> Value { json!({"type": ty, "description": desc}) }
fn spec(name: &str, description: &str, parameters: Value) -> ToolSpec { ToolSpec { name: name.into(), description: description.into(), parameters } }

pub fn specs() -> Vec<ToolSpec> {
    vec![
        spec("terminal", "Run a shell command (zsh) in the project folder and return its output. Use for builds, tests, git, package managers and anything a developer runs. Set background=true for servers and watchers (returns a pid and a log file); stop them with kill when done.",
             json!({"type": "object", "properties": {"command": p("string", "The shell command"),
                    "timeout": p("integer", "Seconds before the command is stopped (default 180, max 600)"),
                    "workdir": p("string", "Working directory (default: the project)"),
                    "background": p("boolean", "Run detached and return immediately")}, "required": ["command"]})),
        spec("read_file", "Read a text file with line numbers (LINE|content). Documents (PDF, Word, RTF) are converted to text. Use offset and limit for long files.",
             json!({"type": "object", "properties": {"path": p("string", "File path (relative to the project, absolute, or ~/...)"),
                    "offset": p("integer", "First line, 1-based (default 1)"), "limit": p("integer", "Lines to read (default 2000)")}, "required": ["path"]})),
        spec("write_file", "Create or overwrite a file with the given content. Parent folders are created.",
             json!({"type": "object", "properties": {"path": p("string", "File path"), "content": p("string", "The complete file content")}, "required": ["path", "content"]})),
        spec("patch", "Replace an exact, unique snippet in a file (old_string -> new_string). Include enough surrounding lines to make it unique, or set replace_all.",
             json!({"type": "object", "properties": {"path": p("string", "File path"), "old_string": p("string", "Exact text to find"),
                    "new_string": p("string", "Replacement text"), "replace_all": p("boolean", "Replace every occurrence")}, "required": ["path", "old_string", "new_string"]})),
        spec("search_files", "Search file contents with a regex (target=content) or find files by glob (target=files). Skips .git and node_modules.",
             json!({"type": "object", "properties": {"pattern": p("string", "Regex for content, glob for files (e.g. *.swift)"),
                    "target": {"type": "string", "enum": ["content", "files"], "description": "content (default) or files"},
                    "path": p("string", "Folder or file to search (default: the project)"),
                    "file_glob": p("string", "Only search files matching this glob (content search)"),
                    "limit": p("integer", "Maximum results (default 50)")}, "required": ["pattern"]})),
        spec("web_search", "Search the web. Returns titles, URLs and descriptions. Uses the search keys from Settings > Keys.",
             json!({"type": "object", "properties": {"query": p("string", "The search query"), "limit": p("integer", "Results (default 5, max 20)")}, "required": ["query"]})),
        spec("web_extract", "Read web pages (up to 5 URLs) as clean text/markdown.",
             json!({"type": "object", "properties": {"urls": {"type": "array", "items": {"type": "string"}, "description": "Page URLs"},
                    "char_limit": p("integer", "Characters per page (default 15000)")}, "required": ["urls"]})),
        spec("browser_exec", "Drive a real browser with Python (Obscura, a fast headless engine for agents, when installed; otherwise Chrome). Tabs, logins and page state persist between calls. Helpers: new_tab(url), goto_url(url), wait_for_load(), page_info(), markdown() (the page as compact Markdown; prefer it for reading text), js(expr), click(selector), fill_input(selector, text), click_at_xy(x, y), press_key(key), scroll_by(dy), set_viewport(w, h, mobile=False), capture_screenshot(path=None, full_page=False), tabs(), switch_tab(i), cdp(method, **params), ensure_real_tab(). print() what you need back. The last screenshot taken is shown to you.",
             json!({"type": "object", "properties": {"code": p("string", "Python code using the helpers"), "timeout": p("integer", "Seconds (default 120)")}, "required": ["code"]})),
        spec("computer_use", "Drive native macOS apps in the background (does not move the user's cursor). Actions: capture (mode=som|vision|ax, app), click/double_click/right_click/middle_click (element=N or coordinate=[x,y]), drag, scroll (direction, amount), type (text), key (keys like 'cmd+s' or 'return'), set_value, wait, list_apps, list_windows, focus_app. Capture first, act by element index, re-capture to verify. See the computer-use skill.",
             json!({"type": "object", "properties": {"action": p("string", "The action"), "app": p("string", "App name for capture/focus_app"),
                    "mode": p("string", "som (default), vision or ax"), "element": p("integer", "Element index from the latest capture"),
                    "coordinate": {"type": "array", "items": {"type": "number"}, "description": "[x, y] in the capture's pixels"},
                    "from_element": p("integer", "Drag start element"), "to_element": p("integer", "Drag end element"),
                    "from_coordinate": {"type": "array", "items": {"type": "number"}, "description": "Drag start [x, y]"},
                    "to_coordinate": {"type": "array", "items": {"type": "number"}, "description": "Drag end [x, y]"},
                    "button": p("string", "left, right or middle"), "direction": p("string", "up, down, left or right"),
                    "amount": p("integer", "Scroll ticks"), "text": p("string", "Text to type"), "keys": p("string", "Key or shortcut"),
                    "value": p("string", "Value for set_value"), "seconds": p("number", "For wait"),
                    "modifiers": {"type": "array", "items": {"type": "string"}, "description": "Held keys: cmd, shift, option, ctrl"},
                    "delivery_mode": p("string", "background (default) or foreground"),
                    "capture_after": p("boolean", "Capture again after the action"),
                    "raise_window": p("boolean", "focus_app only: bring the window to the front")}, "required": ["action"]})),
        spec("image_generate", "Generate an image with OpenAI (key from Settings > Images) and save it into the project.",
             json!({"type": "object", "properties": {"prompt": p("string", "What to draw, in detail"), "out": p("string", "Output path (.png, .webp, .jpg)"),
                    "size": p("string", "1024x1024, 1536x1024, 1024x1536 or auto"), "quality": p("string", "low, medium, high"),
                    "transparent": p("boolean", "Transparent background (png/webp)")}, "required": ["prompt", "out"]})),
        spec("skills_list", "List the installed skills (name, description, category).",
             json!({"type": "object", "properties": {"category": p("string", "Only this category folder")}})),
        spec("skill_view", "Load a skill's SKILL.md (and the list of its linked files), or one linked file with file_path.",
             json!({"type": "object", "properties": {"name": p("string", "Skill name (folder name)"), "file_path": p("string", "A linked file, e.g. references/api.md")}, "required": ["name"]})),
        spec("skill_manage", "Create or improve skills, your procedural memory. Ops apply atomically. Actions: create (name, content = full SKILL.md with name/description frontmatter, optional category), patch (name, old_string, new_string, optional file_path, replace_all; or content to rewrite the file), write_file (name, file_path under references/ templates/ scripts/ assets/, file_content), remove_file (name, file_path), delete (name). Write lessons as imperative rules with the reason, not logs.",
             json!({"type": "object", "properties": {"operations": {"type": "array", "description": "Ordered operations",
                    "items": {"type": "object", "properties": {"action": p("string", "create, patch, write_file, remove_file, delete"),
                              "name": p("string", "Skill name"), "content": p("string", "SKILL.md text"),
                              "category": p("string", "Category folder for create"),
                              "old_string": p("string", "Text to find"), "new_string": p("string", "Replacement"),
                              "replace_all": p("boolean", "Replace all"), "file_path": p("string", "Supporting file"),
                              "file_content": p("string", "Supporting file text")}, "required": ["action", "name"]}}}, "required": ["operations"]})),
        spec("memory", "Save durable facts to persistent memory (shown in every future conversation). target 'memory' = your notes (environment, conventions, tool quirks), 'user' = who the user is and their preferences. Batch every change to one target in operations; the size limit applies to the final result, so remove stale entries and add new ones together.",
             json!({"type": "object", "properties": {"target": {"type": "string", "enum": ["memory", "user"], "description": "Which file"},
                    "operations": {"type": "array", "description": "Changes",
                    "items": {"type": "object", "properties": {"action": p("string", "add, replace, patch or remove"),
                              "content": p("string", "New entry text (add, replace, patch)"),
                              "old_text": p("string", "Text identifying the entry (replace, patch, remove)")}, "required": ["action"]}}}, "required": ["target", "operations"]})),
    ]
}

/// Tools offered only when the user calls them by name: Rust Anything.
pub fn optional_specs() -> Vec<ToolSpec> {
    let (name, description, parameters) = crate::rust_anything::spec();
    vec![ToolSpec { name, description, parameters }]
}

/// Tensile's tools for this run, then the connectors' tools.
pub fn for_run(req: &super::RunRequest) -> Vec<ToolSpec> {
    let connectors = req.hub.iter().flat_map(|h| h.specs()).map(|(name, description, parameters)| ToolSpec { name, description, parameters });
    available(req.permission, &req.optional_tools).into_iter().chain(connectors).collect()
}

/// Tools left out in Read only mode. browser_exec runs arbitrary Python; skill_manage writes scripts other runs load.
pub const WRITING: [&str; 8] = ["terminal", "write_file", "patch", "image_generate", "computer_use", "browser_exec", "skill_manage", crate::rust_anything::TOOL_NAME];

pub fn available(permission: PermissionMode, optional: &BTreeSet<String>) -> Vec<ToolSpec> {
    let all = specs().into_iter().chain(optional_specs().into_iter().filter(|s| optional.contains(&s.name)));
    all.filter(|s| permission != PermissionMode::ReadOnly || !WRITING.contains(&s.name.as_str())).collect()
}

pub fn kind_of(name: &str) -> &'static str {
    match name {
        "terminal" => "command",
        "read_file" | "write_file" | "patch" | "search_files" => "file",
        "web_search" | "web_extract" => "web",
        "browser_exec" => "browser",
        "computer_use" => "computer",
        crate::rust_anything::TOOL_NAME => "command",
        "skills_list" | "skill_view" | "skill_manage" => "skill",
        "memory" => "memory",
        n if n.contains("__") => "mcp",
        _ => "tool",
    }
}

// MARK: dispatch

pub async fn run(name: &str, a: &Value, ctx: &ToolContext) -> ToolOutput {
    if let Some(hub) = ctx.hub.as_ref().filter(|h| h.has(name)) {
        return match hub.call(name, a.clone()).await {
            Ok(r) => {
                let (text, is_error) = crate::mcp::result_text(&r);
                let image = crate::mcp::result_image(&r).map(|(mime, data)| ImagePart { data, mime, label: name.into() });
                ToolOutput { text: clip(&text, 50_000), is_error, image }
            }
            Err(why) => ToolOutput::fail(why),
        };
    }
    if ctx.permission == PermissionMode::ReadOnly && WRITING.contains(&name) {
        return ToolOutput::fail(format!("{name} is not allowed in Read only mode."));
    }
    // A write outside the project asks the user first (command access); once allowed, this one call may write there.
    let approved;
    let ctx = match outside_write(name, a, ctx) {
        None => ctx,
        Some(what) => match ask_command_access(what, ctx).await {
            Ok(()) => { let mut c = ctx.clone(); c.permission = PermissionMode::FullAuto; approved = c; &approved }
            Err(why) => return ToolOutput::fail(why),
        },
    };
    let r: anyhow::Result<ToolOutput> = async {
        Ok(match name {
            "terminal" => terminal(a, ctx).await,
            "read_file" => read_file(a, ctx),
            "write_file" => write_file(a, ctx)?,
            "patch" => patch(a, ctx)?,
            "search_files" => search_files(a, ctx).await,
            "web_search" => {
                let limit = int(a, "limit").unwrap_or(5).to_string();
                script(crate::home::WEB, &["search".into(), str_(a, "query").unwrap_or_default(), "--limit".into(), limit], ctx, 60.0, false).await
            }
            "web_extract" => {
                let mut urls: Vec<String> = a.get("urls").and_then(|v| v.as_array()).map(|v| v.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default();
                if urls.is_empty() { if let Some(u) = str_(a, "url") { urls.push(u); } }
                if urls.is_empty() { return Ok(ToolOutput::fail("Pass urls.")); }
                let mut args = vec!["extract".to_string()];
                args.extend(urls);
                args.extend(["--chars".into(), int(a, "char_limit").unwrap_or(15000).to_string()]);
                script(crate::home::WEB, &args, ctx, 120.0, false).await
            }
            "browser_exec" => {
                let Some(code) = str_(a, "code") else { return Ok(ToolOutput::fail("Pass code.")) };
                script(crate::home::BROWSER, &["-c".into(), code], ctx, int(a, "timeout").unwrap_or(120).min(600) as f64, true).await
            }
            "computer_use" => script(crate::home::COMPUTER, &[a.to_string()], ctx, 120.0, true).await,
            "image_generate" => {
                let (Some(prompt), Some(out)) = (str_(a, "prompt"), str_(a, "out")) else { return Ok(ToolOutput::fail("Pass prompt and out.")) };
                let path = resolve(&out, ctx);
                if !can_write(&path, ctx) { return Ok(ToolOutput::fail(format!("Can't write outside the project: {}", path.display()))); }
                let ps = path.to_string_lossy().to_string();
                let r = script(crate::home::IMAGE, &image_args(&prompt, &ps, a), ctx, 300.0, false).await;
                if !r.is_error { if let Some(rec) = &ctx.recorder { rec.file(&rel(&ps, ctx), FileChangeKind::Created); } }
                r
            }
            crate::rust_anything::TOOL_NAME => {
                if !ctx.optional_tools.contains(name) {
                    return Ok(ToolOutput::fail("Rust Anything is used only when the user calls it (names \"Rust Anything\" in their message)."));
                }
                let Some(command) = str_(a, "command") else { return Ok(ToolOutput::fail("Pass command.")) };
                rust_anything(&command, ctx, int(a, "timeout").unwrap_or(600).clamp(10, 1800) as f64).await
            }
            "skills_list" => {
                let cat = str_(a, "category");
                let list: Vec<String> = crate::skills::load_all().into_iter().filter(|s| cat.is_none() || s.group == cat)
                    .map(|s| format!("{} [{}]: {}", s.folder, s.group.as_deref().unwrap_or("-"), s.description)).collect();
                ToolOutput::ok(list.join("\n"))
            }
            "skill_view" => {
                let Some(n) = str_(a, "name") else { return Ok(ToolOutput::fail("Pass name.")) };
                ToolOutput::ok(crate::skills::view(&n, str_(a, "file_path").as_deref())?)
            }
            "skill_manage" => {
                let ops: Vec<crate::skills::ManageOp> = op_list(a).iter().map(|o| crate::skills::ManageOp {
                    action: str_(o, "action").unwrap_or_default(), name: str_(o, "name").unwrap_or_default(), content: str_(o, "content"),
                    category: str_(o, "category"), old_string: str_(o, "old_string"), new_string: str_(o, "new_string"),
                    replace_all: bool_(o, "replace_all").unwrap_or(false), file_path: str_(o, "file_path"), file_content: str_(o, "file_content") }).collect();
                if ops.is_empty() { return Ok(ToolOutput::fail("Pass operations.")); }
                ToolOutput::ok(crate::skills::manage(&ops)?)
            }
            "memory" => {
                let target = crate::memory::MemoryTarget::from_raw(&str_(a, "target").unwrap_or_else(|| "memory".into())).unwrap_or(crate::memory::MemoryTarget::Memory);
                let ops: Vec<crate::memory::Operation> = op_list(a).iter().map(|o| crate::memory::Operation {
                    action: str_(o, "action").unwrap_or_default(), content: str_(o, "content").or_else(|| str_(o, "new_text")), old_text: str_(o, "old_text") }).collect();
                if ops.is_empty() { return Ok(ToolOutput::fail("Pass operations.")); }
                ToolOutput::ok(crate::memory::apply(&ops, target)?)
            }
            _ => ToolOutput::fail(format!("Unknown tool {name}.")),
        })
    }.await;
    r.unwrap_or_else(|e| ToolOutput::fail(e.to_string()))
}

/// `operations`, or the arguments themselves when the model passed a single op inline.
fn op_list(a: &Value) -> Vec<Value> {
    let ops: Vec<Value> = a.get("operations").and_then(|v| v.as_array()).map(|v| v.iter().filter(|x| x.is_object()).cloned().collect()).unwrap_or_default();
    if ops.is_empty() && a.get("action").is_some() { vec![a.clone()] } else { ops }
}

// MARK: argument helpers

/// Image script arguments; `--` keeps a prompt starting with "-" from being read as options.
pub fn image_args(prompt: &str, out: &str, a: &Value) -> Vec<String> {
    let mut args = vec!["--out".to_string(), out.to_string()];
    if let Some(s) = str_(a, "size") { args.extend(["--size".into(), s]); }
    if let Some(q) = str_(a, "quality") { args.extend(["--quality".into(), q]); }
    if bool_(a, "transparent") == Some(true) { args.push("--transparent".into()); }
    args.extend(["--".into(), prompt.to_string()]);
    args
}

/// A non-empty string (numbers rendered as text, like JSON.string).
fn str_(a: &Value, k: &str) -> Option<String> {
    match a.get(k)? { Value::String(s) if !s.is_empty() => Some(s.clone()), Value::Number(n) => Some(n.to_string()), _ => None }
}
/// A string that may be empty (file content, replacement text).
fn raw_str(a: &Value, k: &str) -> Option<String> {
    match a.get(k)? { Value::String(s) => Some(s.clone()), Value::Number(n) => Some(n.to_string()), _ => None }
}
fn int(a: &Value, k: &str) -> Option<i64> { a.get(k).and_then(super::j::int) }
fn bool_(a: &Value, k: &str) -> Option<bool> {
    match a.get(k)? { Value::Bool(b) => Some(*b), Value::Number(n) => n.as_f64().map(|x| x != 0.0), Value::String(s) => Some(s == "true"), _ => None }
}

/// A path from the model: `~` and `~/…` expand to home (not `~user`), relative paths are under the workspace, and
/// `.`/`..` are resolved lexically.
pub fn resolve(p: &str, ctx: &ToolContext) -> PathBuf {
    let mut path = p.trim().to_string();
    if path == "~" || path.starts_with("~/") { path = format!("{}{}", crate::paths::home().to_string_lossy(), &path[1..]); }
    let u = if path.starts_with('/') { PathBuf::from(&path) } else { ctx.workspace.join(&path) };
    crate::file_blocks::standardize(&u)
}

/// What the user approves when a file tool writes outside the project in Edit workspace mode, or None when the write
/// needs no approval (inside the project) or can't be approved (Read only, the protected folders, a dangling link).
fn outside_write(name: &str, a: &Value, ctx: &ToolContext) -> Option<String> {
    if ctx.permission != PermissionMode::WorkspaceWrite { return None; }
    let (key, verb, body) = match name {
        "write_file" => ("path", "Write", raw_str(a, "content")),
        "patch" => ("path", "Edit", raw_str(a, "new_string")),
        "image_generate" => ("out", "Save a generated image to", None),
        _ => return None,
    };
    let u = resolve(&str_(a, key)?, ctx);
    if can_write(&u, ctx) || crate::home::is_protected(&u) { return None; }
    // A path that only leads outside through a link in the project is the attack the link check exists for: refuse it
    // as before. Only a path the agent names outside the project is the user's call.
    if u.starts_with(&ctx.workspace) { return None; }
    let real = crate::file_blocks::real_path(&u)?;
    let mut what = format!("{verb} {}", real.display());
    if let Some(b) = body.filter(|b| !b.is_empty()) { what.push_str("\n\n"); what.push_str(&b); }
    Some(what)
}

/// Asks the user for command access through the permission card (blocking wait off the async runtime).
async fn ask_command_access(what: String, ctx: &ToolContext) -> Result<(), String> {
    let (agent, thread) = (ctx.env.get("TENSILE_AGENT").cloned(), ctx.env.get("TENSILE_THREAD").cloned());
    let run = ctx.env.get("TENSILE_RUN_ID").cloned();
    let ws = ctx.workspace.to_string_lossy().to_string();
    tokio::task::spawn_blocking(move || crate::permissions::ask(crate::permissions::ControlKind::Command, &what, agent.as_deref(), thread.as_deref(),
                                                                Some(&ws), run.as_deref(), crate::exec::cli::CLAUDE_APPROVE_WAIT as f64))
        .await.unwrap_or_else(|_| Err("Tensile couldn't ask the user for permission.".into()))
}

/// Symlinks are followed, so a link committed to the project can't carry a write outside it. The permission gate and
/// the tool scripts (~/.tensile/permissions, bin, tools) are never written by the file tools: that would let an agent
/// approve itself.
pub fn can_write(u: &Path, ctx: &ToolContext) -> bool {
    use crate::file_blocks::is_inside;
    if ctx.permission == PermissionMode::ReadOnly { return false; }
    if crate::home::is_protected(u) { return false; }
    // A dangling symlink can't be checked, so it's refused.
    if crate::file_blocks::real_path(u).is_none() { return false; }
    if ctx.permission == PermissionMode::FullAuto { return true; }
    is_inside(u, &ctx.workspace) || is_inside(u, &crate::paths::tensile_root()) || is_inside(u, &std::env::temp_dir())
}

fn rel(p: &str, ctx: &ToolContext) -> String { crate::paths::relative(p, &ctx.workspace.to_string_lossy()) }

pub fn clip(s: &str, limit: usize) -> String {
    let n = s.chars().count();
    if n <= limit { return s.to_string(); }
    let head = (limit as f64 * 0.4) as usize;
    let start: String = s.chars().take(head).collect();
    let end: String = s.chars().skip(n - (limit - head)).collect();
    format!("{start}\n\n… ({} characters omitted) …\n\n{end}", n - limit)
}

pub fn shell_quote(s: &str) -> String { format!("'{}'", s.replace('\'', "'\\''")) }

fn combined(stdout: &str, stderr: &str, launch: &Option<String>) -> String {
    let mut out = stdout.to_string();
    if !stderr.is_empty() { if !out.is_empty() { out.push('\n'); } out.push_str(stderr); }
    if let Some(l) = launch { out = l.clone(); }
    out
}

// MARK: implementations

async fn terminal(a: &Value, ctx: &ToolContext) -> ToolOutput {
    let Some(command) = str_(a, "command") else { return ToolOutput::fail("Pass command.") };
    let cwd = str_(a, "workdir").map(|w| resolve(&w, ctx)).unwrap_or_else(|| ctx.workspace.clone());
    if bool_(a, "background") == Some(true) {
        let id = uuid::Uuid::new_v4().simple().to_string();
        let log = crate::paths::cache_dir().join(format!("bg-{}-{}.log", chrono::Utc::now().timestamp(), &id[..8])).to_string_lossy().to_string();
        let wrapped = format!("nohup /bin/zsh -c {} > {} 2>&1 & echo $!", shell_quote(&command), shell_quote(&log));
        let r = shell::run("/bin/zsh", &["-c".into(), wrapped], RunOptions { cwd: Some(cwd), env: ctx.env.clone(), stdin: None, timeout_secs: Some(20.0) }, None, None).await;
        return ToolOutput::ok(format!("started in the background, pid {}; output goes to {log}. Stop it with kill when done.", r.stdout.trim()));
    }
    let timeout = int(a, "timeout").unwrap_or(180).clamp(1, 600) as f64;
    let r = shell::run("/bin/zsh", &["-c".into(), command], RunOptions { cwd: Some(cwd), env: ctx.env.clone(), stdin: None, timeout_secs: Some(timeout) }, None, None).await;
    let out = combined(r.stdout.trim_end_matches('\n'), &r.stderr, &r.launch_error);
    let mut text = clip(out.trim_matches('\n'), 50_000);
    if r.timed_out { text.push_str(&format!("\n[stopped after {} s]", timeout as i64)); }
    text.push_str(&format!("\n[exit code {}]", r.exit_code));
    ToolOutput { text, is_error: !r.succeeded(), image: None }
}

fn document_kind(ext: &str) -> Option<AttachmentKind> {
    match ext {
        "pdf" => Some(AttachmentKind::Pdf),
        "doc" | "docx" | "rtf" => Some(AttachmentKind::Document),
        "xlsx" => Some(AttachmentKind::Spreadsheet),
        "pptx" => Some(AttachmentKind::Presentation),
        _ => None,
    }
}

fn read_file(a: &Value, ctx: &ToolContext) -> ToolOutput {
    let Some(p) = str_(a, "path") else { return ToolOutput::fail("Pass path.") };
    let u = resolve(&p, ctx);
    if !u.exists() {
        let stem = u.file_stem().map(|s| s.to_string_lossy().to_lowercase()).unwrap_or_default();
        let key: String = stem.chars().take(4).collect();
        let near: Vec<String> = u.parent().and_then(|d| std::fs::read_dir(d).ok()).map(|it| it.flatten().map(|e| e.file_name().to_string_lossy().to_string())
            .filter(|n| n.to_lowercase().contains(&key)).take(5).collect()).unwrap_or_default();
        return ToolOutput::fail(format!("Not found: {}{}", u.display(), if near.is_empty() { String::new() } else { format!(". Similar: {}", near.join(", ")) }));
    }
    let name = u.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
    let ext = u.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    let text = if let Some(kind) = document_kind(&ext) {
        let att = Attachment { name: name.clone(), path: u.to_string_lossy().to_string(), kind, bytes: 0 };
        // Document extraction lives in attachments; a failure there must not take the run down.
        std::panic::catch_unwind(|| crate::attachments::extract_text(&att, 2_000_000)).ok().flatten().unwrap_or_default()
    } else {
        match crate::workspace::read_text(&u, 5_000_000) { Some(t) => t, None => return ToolOutput::fail(format!("{name} is not a text file.")) }
    };
    let lines: Vec<&str> = text.split('\n').collect();
    let offset = int(a, "offset").unwrap_or(1).max(1) as usize;
    let limit = int(a, "limit").unwrap_or(2000).clamp(1, 2000) as usize;
    let slice: Vec<&str> = lines.iter().skip(offset - 1).take(limit).copied().collect();
    let mut out = String::new();
    let mut n = offset;
    let mut truncated = false;
    for l in &slice {
        let shown = if l.chars().count() > 2000 { l.chars().take(2000).collect::<String>() + "…" } else { l.to_string() };
        out.push_str(&format!("{n}|{shown}\n"));
        n += 1;
        if out.len() > 100_000 { out.push_str(&format!("… (truncated; continue with offset={n})\n")); truncated = true; break; }
    }
    if offset - 1 + slice.len() < lines.len() && !truncated { out.push_str(&format!("… {} lines in total; continue with offset={n}\n", lines.len())); }
    if let Some(rec) = &ctx.recorder { rec.file(&rel(&u.to_string_lossy(), ctx), FileChangeKind::Read); }
    ToolOutput::ok(if out.is_empty() { "(empty file)".to_string() } else { out })
}

fn write_atomic(u: &Path, data: &[u8]) -> std::io::Result<()> {
    let tmp = u.with_file_name(format!(".{}.tensile-{}", u.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default(), &uuid::Uuid::new_v4().simple().to_string()[..8]));
    std::fs::write(&tmp, data)?;
    std::fs::rename(&tmp, u).inspect_err(|_| { let _ = std::fs::remove_file(&tmp); })
}

/// The file a write lands in: a symlink's target (already checked by can_write), so the link itself stays.
fn write_target(u: &Path) -> PathBuf {
    if u.symlink_metadata().map(|m| m.file_type().is_symlink()).unwrap_or(false) { crate::file_blocks::real_path(u).unwrap_or_else(|| u.to_path_buf()) } else { u.to_path_buf() }
}

fn write_file(a: &Value, ctx: &ToolContext) -> anyhow::Result<ToolOutput> {
    let Some(p) = str_(a, "path") else { return Ok(ToolOutput::fail("Pass path.")) };
    let content = raw_str(a, "content").unwrap_or_default();
    let u = resolve(&p, ctx);
    if !can_write(&u, ctx) { return Ok(ToolOutput::fail(format!("Can't write outside the project in this permission mode: {}", u.display()))); }
    let existed = u.exists();
    if let Some(parent) = u.parent() { std::fs::create_dir_all(parent)?; }
    // Re-check after creating folders: a parent could be a symlink created between the check and the write.
    if !can_write(&u, ctx) { return Ok(ToolOutput::fail(format!("Can't write outside the project in this permission mode: {}", u.display()))); }
    write_atomic(&write_target(&u), content.as_bytes())?;
    if let Some(rec) = &ctx.recorder { rec.file(&rel(&u.to_string_lossy(), ctx), if existed { FileChangeKind::Modified } else { FileChangeKind::Created }); }
    Ok(ToolOutput::ok(format!("{} {} ({} bytes, {} lines)", if existed { "Wrote" } else { "Created" }, u.display(), content.len(), content.split('\n').count())))
}

static TRAILING_WS: Lazy<Regex> = Lazy::new(|| Regex::new(r"[ \t]+$").unwrap());

fn patch(a: &Value, ctx: &ToolContext) -> anyhow::Result<ToolOutput> {
    let (Some(p), Some(old), Some(new)) = (str_(a, "path"), raw_str(a, "old_string"), raw_str(a, "new_string")) else {
        return Ok(ToolOutput::fail("Pass path, old_string and new_string."));
    };
    let u = resolve(&p, ctx);
    let name = u.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
    if !can_write(&u, ctx) { return Ok(ToolOutput::fail(format!("Can't edit outside the project in this permission mode: {}", u.display()))); }
    let Some(text) = crate::workspace::read_text(&u, 10_000_000) else { return Ok(ToolOutput::fail(format!("Can't read {}.", u.display()))) };
    if old.is_empty() { return Ok(ToolOutput::fail("old_string is empty. Pass the exact text to replace.")); }
    let mut target = old.clone();
    let mut count = text.matches(&old).count();
    if count == 0 {
        // Tolerate trailing-whitespace differences per line.
        let norm = |s: &str| s.split('\n').map(|l| TRAILING_WS.replace(l, "").into_owned()).collect::<Vec<_>>().join("\n");
        let (nt, no) = (norm(&text), norm(&old));
        if !no.is_empty() && nt.matches(&no).count() == 1 {
            if let Some(pos) = nt.find(&no) {
                // Normalising only drops whitespace at line ends, so each original line starts with its normalised
                // text: map the match back to the same span of the original (not whole lines, which would also
                // replace text after old_string on its last line).
                let line_start = nt[..pos].matches('\n').count();
                let col = pos - nt[..pos].rfind('\n').map(|i| i + 1).unwrap_or(0);
                let old_lines: Vec<&str> = no.split('\n').collect();
                let orig: Vec<&str> = text.split('\n').collect();
                let end_line = line_start + old_lines.len() - 1;
                if end_line < orig.len() {
                    let last_len = old_lines.last().map(|l| l.len()).unwrap_or(0) + if old_lines.len() == 1 { col } else { 0 };
                    let mut span: Vec<String> = orig[line_start..=end_line].iter().map(|l| l.to_string()).collect();
                    let n = span.len();
                    let last = &mut span[n - 1];
                    // A whole last line keeps its trailing whitespace in the match.
                    if last.trim_end_matches([' ', '\t']).len() > last_len { last.truncate(last_len); }
                    span[0] = span[0][col.min(span[0].len())..].to_string();
                    target = span.join("\n");
                    count = text.matches(&target).count();
                }
            }
        }
    }
    if count == 0 { return Ok(ToolOutput::fail(format!("old_string was not found in {name}. Read the file again for its current text."))); }
    let all = bool_(a, "replace_all") == Some(true);
    if count > 1 && !all {
        return Ok(ToolOutput::fail(format!("old_string occurs {count} times in {name}. Add surrounding lines to make it unique, or set replace_all.")));
    }
    let updated = if all { text.replace(&target, &new) } else { text.replacen(&target, &new, 1) };
    write_atomic(&write_target(&u), updated.as_bytes())?;
    if let Some(rec) = &ctx.recorder { rec.file(&rel(&u.to_string_lossy(), ctx), FileChangeKind::Modified); }
    let (removed, added) = (target.split('\n').count(), new.split('\n').count());
    Ok(ToolOutput::ok(format!("Patched {}: {}, -{removed} +{added} lines.", u.display(), if count == 1 { "1 place".to_string() } else { format!("{count} places") })))
}

fn rg() -> Option<String> {
    shell::which("rg").or_else(|| { let t = crate::paths::tools_dir().join("rg").to_string_lossy().to_string(); crate::paths::is_executable(&t).then_some(t) })
}

async fn search_files(a: &Value, ctx: &ToolContext) -> ToolOutput {
    let Some(pattern) = str_(a, "pattern") else { return ToolOutput::fail("Pass pattern.") };
    let base = str_(a, "path").map(|b| resolve(&b, ctx)).unwrap_or_else(|| ctx.workspace.clone()).to_string_lossy().to_string();
    let limit = int(a, "limit").unwrap_or(50).clamp(1, 500) as usize;
    let s = |v: &[&str]| v.iter().map(|x| x.to_string()).collect::<Vec<String>>();
    let opts = RunOptions { timeout_secs: Some(30.0), ..Default::default() };
    let r = if str_(a, "target").as_deref().unwrap_or("content") == "files" {
        let mut args = vec![base.clone()];
        args.extend(s(&["(", "-name", ".git", "-o", "-name", "node_modules", "-o", "-name", ".build", ")", "-prune", "-o", "-name"]));
        args.extend([pattern, "-print".into()]);
        shell::run("/usr/bin/find", &args, opts, None, None).await
    } else if let Some(rg) = rg() {
        let mut args = s(&["-n", "--no-heading", "--color", "never", "-M", "400", "-g", "!.git", "-g", "!node_modules"]);
        if let Some(g) = str_(a, "file_glob") { args.extend(["-g".into(), g]); }
        args.extend(["-e".into(), pattern, base.clone()]);
        shell::run(&rg, &args, opts, None, None).await
    } else {
        let mut args = s(&["-rnE", "--exclude-dir=.git", "--exclude-dir=node_modules"]);
        if let Some(g) = str_(a, "file_glob") { args.push(format!("--include={g}")); }
        args.extend([pattern, base.clone()]);
        shell::run("/usr/bin/grep", &args, opts, None, None).await
    };
    let prefix = format!("{}/", ctx.workspace.to_string_lossy().trim_end_matches('/'));
    let lines: Vec<String> = r.stdout.split('\n').filter(|l| !l.is_empty()).map(|l| l.replace(&prefix, "")).collect();
    if lines.is_empty() {
        return if r.stderr.is_empty() { ToolOutput::ok("No matches.") } else { ToolOutput { text: r.stderr_tail(), is_error: r.exit_code > 1, image: None } };
    }
    let mut out = lines.iter().take(limit).cloned().collect::<Vec<_>>().join("\n");
    if lines.len() > limit { out.push_str(&format!("\n… {} more (raise limit or narrow the pattern)", lines.len() - limit)); }
    ToolOutput::ok(out)
}

/// Runs one of the helper scripts with the tool environment. Screenshots it mentions are returned as an image.
async fn script(name: &str, args: &[String], ctx: &ToolContext, timeout: f64, wants_image: bool) -> ToolOutput {
    crate::home::prepare();
    let mut all = vec![crate::home::script_path(name).to_string_lossy().to_string()];
    all.extend(args.iter().cloned());
    let r = shell::run(&crate::home::python(), &all, RunOptions { cwd: Some(ctx.workspace.clone()), env: ctx.env.clone(), stdin: None, timeout_secs: Some(timeout) }, None, None).await;
    let mut out = combined(r.stdout.trim_matches('\n'), r.stderr.trim_matches('\n'), &r.launch_error);
    if r.timed_out { out.push_str(&format!("\n[stopped after {} s]", timeout as i64)); }
    let image = if wants_image { last_screenshot(&out).and_then(|p| image_part(&p)) } else { None };
    let is_error = !r.succeeded() || out.contains("\"error\":");
    ToolOutput { text: clip(if out.is_empty() { "(no output)" } else { &out }, 50_000), is_error, image }
}

static SHOT_PATTERNS: Lazy<[Regex; 2]> = Lazy::new(|| [Regex::new(r"SCREENSHOT (\S+\.png)").unwrap(), Regex::new(r#""screenshot": "([^"]+)""#).unwrap()]);

/// The last screenshot path a script printed, when the file exists.
pub fn last_screenshot(text: &str) -> Option<String> {
    let mut found = None;
    for re in SHOT_PATTERNS.iter() {
        if let Some(c) = re.captures_iter(text).last() { found = Some(c[1].to_string()); }
    }
    found.filter(|p| Path::new(p).exists())
}

/// A screenshot scaled to at most 1568 px and re-encoded as JPEG (sips), for the model to look at.
pub fn image_part(path: &str) -> Option<ImagePart> {
    let out = std::env::temp_dir().join(format!("tensile-shot-{}.jpg", uuid::Uuid::new_v4()));
    let mut child = std::process::Command::new("/usr/bin/sips")
        .args(["-Z", "1568", "-s", "format", "jpeg", "-s", "formatOptions", "80", path, "--out"]).arg(&out)
        .stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).spawn().ok()?;
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(20);
    loop {
        match child.try_wait() {
            Ok(Some(_)) => break,
            Ok(None) if std::time::Instant::now() < deadline => std::thread::sleep(std::time::Duration::from_millis(30)),
            _ => { let _ = child.kill(); let _ = child.wait(); break; }
        }
    }
    let data = std::fs::read(&out).ok();
    let _ = std::fs::remove_file(&out);
    let data = data.filter(|d| !d.is_empty())?;
    Some(ImagePart { data, mime: "image/jpeg".into(), label: Path::new(path).file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default() })
}

/// Runs `rust-anything <args>` in the project, installing the tool first if it is missing (RustAnything.run).
async fn rust_anything(command_line: &str, ctx: &ToolContext, timeout: f64) -> ToolOutput {
    use crate::rust_anything as ra;
    if let Some(r) = ra::refusal(command_line) { return ToolOutput::fail(r); }
    let (args, _) = ra::parse_command(command_line);
    let opts = |t: f64| RunOptions { cwd: Some(ctx.workspace.clone()), env: ctx.env.clone(), stdin: None, timeout_secs: Some(t) };
    let mut log = String::new();
    if ra::binary().is_none() {
        let Some((program, install_args)) = ra::install_command() else {
            return ToolOutput::fail("Rust Anything is not installed and neither cargo nor npm was found. Install Rust (https://rustup.rs) or Node, then try again.");
        };
        let r = shell::run(&program, &install_args, opts(ra::install_timeout(&program) as f64), None, None).await;
        log = format!("Installed Rust Anything: {program} {} [exit {}]\n", install_args.join(" "), r.exit_code);
        if ra::binary().is_none() { return ToolOutput::fail(format!("{log}{}", clip(&format!("{}\n{}", r.stdout, r.stderr), 8000))); }
    }
    let Some(bin) = ra::binary() else { return ToolOutput::fail("Rust Anything is not installed.") };
    let r = shell::run(&bin, &args, opts(timeout), None, None).await;
    let out = combined(&r.stdout, &r.stderr, &r.launch_error);
    let mut text = log + &clip(out.trim_matches('\n'), 50_000);
    if r.timed_out { text.push_str(&format!("\n[stopped after {} s]", timeout as i64)); }
    text.push_str(&format!("\n[exit code {}]", r.exit_code));
    ToolOutput { text, is_error: !r.succeeded(), image: None }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ctx(ws: &Path, perm: PermissionMode) -> ToolContext { ToolContext::new(ws.to_path_buf(), perm) }
    fn ws() -> PathBuf { crate::paths::testenv::tmp("tools-ws") }

    #[test]
    fn read_only_removes_writing_tools() {
        let ro: Vec<String> = available(PermissionMode::ReadOnly, &BTreeSet::new()).into_iter().map(|s| s.name).collect();
        for t in ["terminal", "write_file", "patch", "image_generate", "computer_use", "browser_exec", "skill_manage", "rust_anything"] {
            assert!(!ro.contains(&t.to_string()), "{t}");
        }
        for t in ["read_file", "search_files", "web_search", "web_extract", "skills_list", "skill_view", "memory"] { assert!(ro.contains(&t.to_string()), "{t}"); }
        let rw: Vec<String> = available(PermissionMode::WorkspaceWrite, &BTreeSet::new()).into_iter().map(|s| s.name).collect();
        assert_eq!(rw.len(), 14);
        assert!(!rw.contains(&"rust_anything".to_string()));
        let opt: BTreeSet<String> = ["rust_anything".to_string()].into();
        assert!(available(PermissionMode::WorkspaceWrite, &opt).iter().any(|s| s.name == "rust_anything"));
        assert!(!available(PermissionMode::ReadOnly, &opt).iter().any(|s| s.name == "rust_anything"));
        assert_eq!(kind_of("terminal"), "command");
        assert_eq!(kind_of("patch"), "file");
        assert_eq!(kind_of("memory"), "memory");
        assert_eq!(kind_of("other"), "tool");
    }

    #[tokio::test]
    async fn read_only_refuses_writes_even_when_called() {
        let w = ws();
        let c = ctx(&w, PermissionMode::ReadOnly);
        for (name, args) in [("write_file", json!({"path": "a.txt", "content": "x"})), ("terminal", json!({"command": "touch b.txt"})),
                             ("patch", json!({"path": "a.txt", "old_string": "a", "new_string": "b"})), ("browser_exec", json!({"code": "print(1)"})),
                             ("skill_manage", json!({"operations": []})), ("rust_anything", json!({"command": "doctor"}))] {
            let r = run(name, &args, &c).await;
            assert!(r.is_error && r.text.contains("not allowed in Read only mode"), "{name}: {}", r.text);
        }
        assert!(!w.join("a.txt").exists() && !w.join("b.txt").exists());
    }

    #[tokio::test]
    async fn write_read_patch_in_workspace() {
        let w = ws();
        let c = ctx(&w, PermissionMode::WorkspaceWrite);
        let r = run("write_file", &json!({"path": "src/app.js", "content": "let a = 1;   \nlet b = 2;\n"}), &c).await;
        assert!(!r.is_error, "{}", r.text);
        assert!(r.text.starts_with("Created "));
        let r = run("read_file", &json!({"path": "src/app.js"}), &c).await;
        assert_eq!(r.text, "1|let a = 1;   \n2|let b = 2;\n3|\n");
        let r = run("read_file", &json!({"path": "src/app.js", "offset": 2, "limit": 1}), &c).await;
        assert!(r.text.starts_with("2|let b = 2;\n… 3 lines in total; continue with offset=3"), "{}", r.text);
        // trailing whitespace tolerated
        let r = run("patch", &json!({"path": "src/app.js", "old_string": "let a = 1;\nlet b", "new_string": "let a = 10;\nlet b"}), &c).await;
        assert!(!r.is_error, "{}", r.text);
        assert_eq!(std::fs::read_to_string(w.join("src/app.js")).unwrap(), "let a = 10;\nlet b = 2;\n");
        // mid-line match with trailing whitespace on the last line keeps the rest of that line
        std::fs::write(w.join("m.txt"), "fn a() {  \n  call(1);  \n}\n").unwrap();
        let r = run("patch", &json!({"path": "m.txt", "old_string": "a() {\n  call", "new_string": "b() {\n  run"}), &c).await;
        assert!(!r.is_error, "{}", r.text);
        assert_eq!(std::fs::read_to_string(w.join("m.txt")).unwrap(), "fn b() {\n  run(1);  \n}\n");
        std::fs::write(w.join("d.txt"), "x x x").unwrap();
        let r = run("patch", &json!({"path": "d.txt", "old_string": "x", "new_string": "y"}), &c).await;
        assert!(r.is_error && r.text.contains("occurs 3 times"));
        let r = run("patch", &json!({"path": "d.txt", "old_string": "x", "new_string": "y", "replace_all": true}), &c).await;
        assert!(!r.is_error && r.text.contains("3 places"));
        let r = run("read_file", &json!({"path": "missing-app.js"}), &c).await;
        assert!(r.is_error && r.text.starts_with("Not found"));
        let r = run("search_files", &json!({"pattern": "let b"}), &c).await;
        assert!(r.text.contains("src/app.js:2:let b = 2;"), "{}", r.text);
        let r = run("search_files", &json!({"pattern": "*.js", "target": "files"}), &c).await;
        assert!(r.text.contains("app.js"), "{}", r.text);
        let r = run("terminal", &json!({"command": "echo hi; echo err >&2; exit 3"}), &c).await;
        assert!(r.is_error);
        assert_eq!(r.text, "hi\nerr\n[exit code 3]");
    }

    #[tokio::test]
    async fn symlink_escape_is_refused() {
        let w = ws();
        let outside = crate::paths::testenv::tmp("tools-outside");
        std::fs::write(outside.join("secret.txt"), "keep").unwrap();
        std::os::unix::fs::symlink(&outside, w.join("vendor")).unwrap();
        std::os::unix::fs::symlink(outside.join("secret.txt"), w.join("link.txt")).unwrap();
        std::os::unix::fs::symlink("/nonexistent/target", w.join("dangling")).unwrap();
        let c = ctx(&w, PermissionMode::WorkspaceWrite);
        let home_outside = crate::paths::home().join("Desktop/tensile-should-not-exist/x.txt");
        assert!(!can_write(&home_outside, &c));
        for p in ["vendor/secret.txt", "link.txt", "vendor/new.txt"] {
            let u = resolve(p, &c);
            assert!(crate::file_blocks::is_inside(&u, &outside), "{p} resolves outside");
            assert!(!crate::file_blocks::is_inside(&u, &w), "{p} is not in the workspace after resolving links");
        }
        assert!(!can_write(&resolve("dangling", &c), &c), "dangling link refused");
        let r = run("write_file", &json!({"path": "dangling", "content": "x"}), &c).await;
        assert!(r.is_error);
        assert!(!can_write(Path::new("/etc/hosts"), &c));
        assert!(can_write(&resolve("src/new.txt", &c), &c));
    }

    #[tokio::test]
    async fn symlink_to_home_is_refused() {
        // The workspace is in the temp dir (allowed), so escape to a real non-temp folder: the user's home.
        let w = ws();
        std::os::unix::fs::symlink(crate::paths::home(), w.join("home")).unwrap();
        let c = ctx(&w, PermissionMode::WorkspaceWrite);
        let target = resolve("home/tensile-escape-test.txt", &c);
        assert!(!crate::file_blocks::is_inside(&crate::paths::home(), &std::env::temp_dir()));
        assert!(!can_write(&target, &c), "write through a link to ~ refused");
        let r = run("write_file", &json!({"path": "home/tensile-escape-test.txt", "content": "x"}), &c).await;
        assert!(r.is_error && r.text.starts_with("Can't write outside the project"), "{}", r.text);
        assert!(!crate::paths::home().join("tensile-escape-test.txt").exists());
        let r = run("patch", &json!({"path": "home/.zshrc", "old_string": "a", "new_string": "b"}), &c).await;
        assert!(r.is_error && r.text.starts_with("Can't edit outside the project"), "{}", r.text);
    }

    #[test]
    fn writes_outside_the_project_ask_the_user_but_link_escapes_and_the_gate_never_do() {
        let w = ws();
        std::os::unix::fs::symlink(crate::paths::home(), w.join("home")).unwrap();
        let c = ctx(&w, PermissionMode::WorkspaceWrite);
        let outside = crate::paths::home().join("Desktop/tensile-outside-test/notes.txt");
        let what = outside_write("write_file", &json!({"path": outside.to_string_lossy(), "content": "hello"}), &c).expect("asks");
        assert!(what.starts_with(&format!("Write {}", outside.display())) && what.ends_with("hello"), "{what}");
        assert!(outside_write("patch", &json!({"path": "~/.zshrc", "old_string": "a", "new_string": "b"}), &c).unwrap().starts_with("Edit "));
        // Inside the project: no question. Through a link in the project, the gate's own folder, Read only: never asked.
        assert!(outside_write("write_file", &json!({"path": "src/a.txt", "content": "x"}), &c).is_none());
        assert!(outside_write("write_file", &json!({"path": "home/x.txt", "content": "x"}), &c).is_none());
        let gate = crate::paths::tensile_root().join("permissions/policy.json");
        assert!(outside_write("write_file", &json!({"path": gate.to_string_lossy(), "content": "{}"}), &c).is_none());
        assert!(outside_write("write_file", &json!({"path": outside.to_string_lossy(), "content": "x"}), &ctx(&w, PermissionMode::ReadOnly)).is_none());
        assert!(outside_write("read_file", &json!({"path": outside.to_string_lossy()}), &c).is_none());
    }

    #[test]
    fn protected_dirs_are_never_written() {
        let root = crate::paths::testenv::home();
        let w = ws();
        for perm in [PermissionMode::WorkspaceWrite, PermissionMode::FullAuto] {
            let c = ctx(&w, perm);
            for d in ["permissions/answers/x.json", "bin/tensile_permissions.py", "tools/rg"] {
                assert!(!can_write(&root.join(d), &c), "{d} {perm:?}");
            }
            assert!(can_write(&root.join("skills/new/SKILL.md"), &c));
            assert!(can_write(&root.join("memories/MEMORY.md"), &c));
        }
        // A workspace link into a protected folder is refused too.
        std::fs::create_dir_all(root.join("bin")).unwrap();
        std::os::unix::fs::symlink(root.join("bin"), w.join("gate")).unwrap();
        let c = ctx(&w, PermissionMode::FullAuto);
        assert!(!can_write(&resolve("gate/tensile_permissions.py", &c), &c));
        assert!(!can_write(&root.join("x.txt"), &ctx(&w, PermissionMode::ReadOnly)));
    }

    #[test]
    fn tilde_only_for_home() {
        let w = PathBuf::from("/tmp/ws");
        let c = ctx(&w, PermissionMode::WorkspaceWrite);
        let home = crate::paths::home();
        assert_eq!(resolve("~", &c), home);
        assert_eq!(resolve("~/a/b", &c), home.join("a/b"));
        assert_eq!(resolve("~root/x", &c), PathBuf::from("/tmp/ws/~root/x"));
        assert_eq!(resolve("a/../b", &c), PathBuf::from("/tmp/ws/b"));
        assert_eq!(resolve("/etc/./hosts", &c), PathBuf::from("/etc/hosts"));
    }

    #[test]
    fn image_prompt_after_double_dash_and_helpers() {
        let a = image_args("-rf a dragon", "/w/x.png", &json!({"size": "1024x1024", "transparent": true}));
        assert_eq!(a, ["--out", "/w/x.png", "--size", "1024x1024", "--transparent", "--", "-rf a dragon"]);
        assert_eq!(shell_quote("it's"), "'it'\\''s'");
        let c = clip(&"a".repeat(100), 10);
        assert!(c.starts_with("aaaa\n\n… (90 characters omitted) …\n\naaaaaa"));
        assert!(last_screenshot("SCREENSHOT /nonexistent/x.png").is_none());
    }

    #[tokio::test]
    async fn background_logs_are_unique() {
        crate::paths::testenv::home();
        let w = ws();
        let c = ctx(&w, PermissionMode::WorkspaceWrite);
        let a = run("terminal", &json!({"command": "echo one", "background": true}), &c).await;
        let b = run("terminal", &json!({"command": "echo two", "background": true}), &c).await;
        let log = |t: &str| t.split("output goes to ").nth(1).unwrap().split(". Stop").next().unwrap().to_string();
        let (la, lb) = (log(&a.text), log(&b.text));
        assert_ne!(la, lb);
        assert!(Regex::new(r"/bg-\d+-[0-9a-f]{8}\.log$").unwrap().is_match(&la), "{la}");
        for _ in 0..60 { if std::fs::read_to_string(&lb).map(|s| s.contains("two")).unwrap_or(false) { break; } tokio::time::sleep(std::time::Duration::from_millis(50)).await; }
        assert_eq!(std::fs::read_to_string(&lb).unwrap().trim(), "two");
    }

    #[test]
    fn screenshot_to_image_part_via_sips() {
        let src = ["/System/Library/CoreServices/CoreTypes.bundle/Contents/Resources/GenericDocumentIcon.icns",
                   "/System/Library/Desktop Pictures/Solid Colors/Black.png"].into_iter().find(|p| Path::new(p).exists());
        let Some(src) = src else { return };
        let png = std::env::temp_dir().join(format!("tensile-test-{}.png", uuid::Uuid::new_v4()));
        let ok = std::process::Command::new("/usr/bin/sips").args(["-s", "format", "png", src, "--out"]).arg(&png).output().map(|o| o.status.success()).unwrap_or(false);
        if !ok { return; }
        let text = format!("done\nSCREENSHOT {}\n", png.display());
        let found = last_screenshot(&text).unwrap();
        let img = image_part(&found).expect("jpeg");
        assert_eq!(img.mime, "image/jpeg");
        assert_eq!(&img.data[..2], &[0xFF, 0xD8]);
        let _ = std::fs::remove_file(png);
    }

    #[tokio::test]
    async fn rust_anything_only_when_called() {
        let w = ws();
        let mut c = ctx(&w, PermissionMode::WorkspaceWrite);
        let r = run("rust_anything", &json!({"command": "doctor"}), &c).await;
        assert!(r.is_error && r.text.contains("only when the user calls it"));
        c.optional_tools.insert("rust_anything".into());
        let r = run("rust_anything", &json!({"command": "--verbose setup"}), &c).await;
        assert!(r.is_error && r.text.contains("not run from Tensile"));
    }

    #[tokio::test]
    async fn memory_and_misc_tools() {
        crate::paths::testenv::home();
        let w = ws();
        let c = ctx(&w, PermissionMode::ReadOnly);
        {
            let _g = crate::paths::testenv::LOCK.lock();
            let r = run("memory", &json!({"target": "memory", "action": "add", "content": "tools-test fact 8812"}), &c).await;
            assert!(!r.is_error, "{}", r.text);
            assert!(crate::memory::entries(crate::memory::MemoryTarget::Memory).iter().any(|e| e.contains("8812")));
            let r = run("memory", &json!({"target": "memory", "operations": [{"action": "remove", "old_text": "tools-test fact 8812"}]}), &c).await;
            assert!(!r.is_error, "{}", r.text);
        }
        let r = run("memory", &json!({"target": "memory"}), &c).await;
        assert!(r.is_error && r.text == "Pass operations.");
        let r = run("skill_view", &json!({}), &c).await;
        assert!(r.is_error);
        let r = run("nope", &json!({}), &c).await;
        assert!(r.is_error && r.text == "Unknown tool nope.");
    }
}
