//! System prompts. Port of TaskPrompt.swift (identity, tools, memory, skills, Rust Anything section, design and
//! security defaults, notes, attachments, earlier turns, plain delivery, environment). The user's message is
//! always sent verbatim.
use crate::model::{AgentDescriptor, Attachment, ChatTurn, PromptMode, Skill};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug)]
pub struct PromptContext {
    pub workspace: PathBuf,
    pub agent: AgentDescriptor,
    pub skills: Vec<Skill>,
    pub disabled: BTreeSet<String>,
    pub selected_skills: String,
    pub attachments: Vec<Attachment>,
    pub notes: Vec<String>,
    pub mode: Option<PromptMode>,
    pub rust_anything: bool,
    /// Summary of the compacted part of the conversation (see `compaction`), shown before the earlier turns.
    pub summary: Option<String>,
}

impl PromptContext {
    /// A context with only the essentials set (like Swift's PromptContext init defaults).
    pub fn new(workspace: PathBuf, agent: AgentDescriptor, skills: Vec<Skill>) -> PromptContext {
        PromptContext { workspace, agent, skills, disabled: BTreeSet::new(), selected_skills: String::new(), attachments: vec![], notes: vec![],
                        mode: None, rust_anything: false, summary: None }
    }
}

#[derive(Clone, Debug)]
pub struct Turn { pub request: String, pub report: String }

pub struct Prompt { pub system: String, pub prompt: String, pub history: Vec<ChatTurn> }

fn suffix_chars(s: &str, n: usize) -> String {
    let count = s.chars().count();
    if count <= n { s.to_string() } else { s.chars().skip(count - n).collect() }
}

/// Asks for the chat's name at the end of the first report (the thread is renamed from it).
pub const TITLE_NOTE: &str = "This message starts a new chat. End your final reply with one line `Title: <a 3-6 word name for this chat>` \
(plain words, no quotes or punctuation at the end). Tensile names the chat from it and hides the line.";

/// A new thread: the request verbatim as the user message.
pub fn direct(request: &str, c: &PromptContext) -> Prompt {
    let mut c = c.clone();
    if !c.notes.iter().any(|n| n == TITLE_NOTE) { c.notes.push(TITLE_NOTE.into()); }
    Prompt { system: system(&c, &[]), prompt: request.to_string(), history: vec![] }
}

/// A message that continues a thread, verbatim. `resumed` is true when the agent continues its own session and
/// already has the earlier turns. Chat models get the earlier turns as real messages; agent CLIs that can't resume
/// get them in the system prompt.
pub fn follow_up(message: &str, history: &[Turn], resumed: bool, c: &PromptContext) -> Prompt {
    let mode = c.mode.unwrap_or_else(|| c.agent.prompt_mode());
    if resumed { return Prompt { system: system(c, &[]), prompt: message.into(), history: vec![] }; }
    if mode == PromptMode::Cli { return Prompt { system: system(c, history), prompt: message.into(), history: vec![] }; }
    let start = history.len().saturating_sub(8);
    let turns = history[start..].iter().flat_map(|t| [
        ChatTurn { role: "user".into(), text: t.request.clone() },
        ChatTurn { role: "assistant".into(), text: suffix_chars(&t.report, 12_000) },
    ]).collect();
    Prompt { system: system(c, &[]), prompt: message.into(), history: turns }
}

pub fn system(c: &PromptContext, earlier: &[Turn]) -> String {
    let mode = c.mode.unwrap_or_else(|| c.agent.prompt_mode());
    if c.agent.backend == crate::model::Backend::GrokBot { return grok_bot(c); }
    let mut s = identity(&c.workspace);
    s += &format!("\n\n{}", tools(mode));
    s += &format!("\n\n{}", memory(mode));
    s += &format!("\n\n{}", skills(c, mode));
    if !c.selected_skills.is_empty() {
        s += "\n\n# Skills the user picked for this message (the @names in the message)\nFollow these closely.\n\n";
        s += &c.selected_skills;
    }
    if c.rust_anything { s += &format!("\n\n{}", crate::rust_anything::prompt_section(mode)); }
    s += &format!("\n\n{DESIGN_DEFAULTS}");
    s += &format!("\n\n{SECURITY_DEFAULTS}");
    if !c.notes.is_empty() {
        s += "\n\n# Notes\n";
        s += &c.notes.iter().map(|n| format!("- {n}")).collect::<Vec<_>>().join("\n");
    }
    let att = crate::attachments::prompt_section(&c.attachments, mode != PromptMode::Plain, &c.workspace);
    if !att.is_empty() { s += &format!("\n\n{}", att.trim()); }
    if let Some(sum) = c.summary.as_ref().filter(|x| !x.trim().is_empty()) { s += &format!("\n\n{}", crate::compaction::prompt_section(sum)); }
    if !earlier.is_empty() {
        s += "\n\n# Earlier in this conversation (context; the user's new message is the task now)\n";
        for t in &earlier[earlier.len().saturating_sub(4)..] {
            s += &format!("User:\n{}\n\nYou:\n{}\n\n", t.request.trim(), suffix_chars(t.report.trim(), 2400));
        }
    }
    if mode == PromptMode::Plain { s += &format!("\n\n{}", plain_delivery(&c.workspace)); }
    s += &format!("\n\n{}", environment(&c.workspace));
    s
}

/// Grok Bot has its own instructions, tools and computer: it gets only what it can't know, the project and how files come back.
fn grok_bot(c: &PromptContext) -> String {
    let mut s = String::from("The user works on this project in Tensile Studio on their Mac. You can't open that folder from your computer: what you need of it is below. \
Only return files when the task is about the project's files; otherwise just answer.");
    if !c.selected_skills.is_empty() { s += &format!("\n\n# Guidance for this work\n{}", c.selected_skills); }
    if c.notes.iter().any(|n| n == TITLE_NOTE) { s += &format!("\n\n{TITLE_NOTE}"); }
    let att = crate::attachments::prompt_section(&c.attachments, false, &c.workspace);
    if !att.is_empty() { s += &format!("\n\n{}", att.trim()); }
    if let Some(sum) = c.summary.as_ref().filter(|x| !x.trim().is_empty()) { s += &format!("\n\n{}", crate::compaction::prompt_section(sum)); }
    s + &format!("\n\n{}", plain_delivery(&c.workspace))
}

fn identity(ws: &Path) -> String {
    format!("You are Tensile, the agent inside Tensile Studio, a native macOS coding workspace. You pair with the user in their \
project at {}. Operate like a careful senior engineer.\n\
\n\
The user's message is the task. Do what it asks in the user's own terms; don't expand it into features, pages or \
changes they didn't ask for.\n\
\n\
Gather context first: read the relevant files and search the project before changing anything. Trace a symbol to its \
definition and usages rather than guessing its shape. Never invent files, symbols, APIs or imports; check the project \
manifest before assuming a library is available.\n\
\n\
Make changes through your tools (edit the files), not by pasting code into chat. Match the project's conventions. Touch \
only what the task needs: no drive-by refactors, renames or reformatting.\n\
\n\
Finish the job: the deliverable is working output backed by real tool results. Run the build, linter or tests and \
confirm they pass before saying it's done. If a tool, install or network call fails, say so and try another way. Never \
fabricate output, data or results; reporting a blocker honestly is always better.\n\
\n\
Batch independent lookups into one step. Don't leave dev servers or watchers running when you finish (Tensile's Run \
app button keeps the project running for the user). Don't commit, push or rewrite git history unless asked. Never read, \
print or commit secrets. Work inside the project. When the task needs something outside it (another folder, a global \
install, a system setting), do it: Tensile asks the user for permission first, so don't refuse or stop to ask in chat. \
Never touch anything outside the project that the task doesn't need; Tensile's own folder (~/.tensile) is fine for \
memory and skills.\n\
\n\
If the request is ambiguous in a way that would change the result, or you are blocked (a missing file, credential or \
decision), don't guess: stop and end your reply with one line `Needs input: <your question>`.\n\
\n\
Be direct and concise: lead with what changed, how it was verified and what's left. No filler.", ws.display())
}

fn tools(mode: PromptMode) -> String {
    use crate::home::{BROWSER, COMPUTER, IMAGE, RUN, WEB};
    let bin = crate::paths::bin_dir().to_string_lossy().to_string();
    let py = "python3"; // pre-approved for agent CLIs; the scripts need only the standard library
    let note = crate::permissions::prompt_note();
    let md = crate::markdown::prompt_line(&format!("{bin}/{}", crate::markdown::SCRIPT));
    match mode {
        PromptMode::Tools => format!("# Tools\n\
You have these tools; use them the way a developer at this Mac would:\n\
terminal (shell commands in the project), read_file, write_file, patch, search_files, web_search, web_extract, \
browser_exec (a real browser you drive with Python helpers: Obscura, a fast headless engine, when installed, else \
Chrome; state persists between calls; markdown() reads a page compactly), computer_use (native \
macOS apps in the background), image_generate, skills_list, skill_view, skill_manage and memory.\n\
Prefer read_file/search_files/patch over shell equivalents. When several calls don't depend on each other, make them \
in one step. Verify visual work in the browser (browser_exec: goto_url, page_info, capture_screenshot) at phone and \
desktop widths before reporting it done.\n\
Run these Tensile scripts with terminal:\n\
{md}\n\
{note}"),
        PromptMode::Cli => format!("# Tensile tools (run them with your shell; they take the user's keys from the environment)\n\
- Web search: `{py} {bin}/{WEB} search \"query\" --limit 5`; read pages: `{py} {bin}/{WEB} extract URL [URL...]`\n\
- Real browser (Obscura, a fast headless engine for agents, when installed, else Chrome; over DevTools; tabs and logins \
persist between calls): `{py} {bin}/{BROWSER} -c '<python>'` with helpers new_tab(url), goto_url(url), wait_for_load(), \
page_info(), markdown() (the page as compact Markdown: prefer it for reading), js(expr), click(selector), \
fill_input(selector, text), press_key(key), scroll_by(dy), set_viewport(w, h, mobile), capture_screenshot(path, full_page), \
tabs(), cdp(method, **params). Run `--help` for details. Look at the screenshots you take.\n\
- Desktop computer use (native apps, in the background): `{py} {bin}/{COMPUTER} '{{\"action\": \"capture\", \"app\": \"Finder\"}}'` \
with the actions in the computer-use skill.\n\
- Image generation (OpenAI key from Settings): `{py} {bin}/{IMAGE} \"prompt\" --out path.png [--size 1536x1024] [--transparent]`\n\
- Outside your sandbox: when your own sandbox or approval rules refuse a command or a change outside the project, run \
it through `{py} {bin}/{RUN} --cwd /folder/to/run/in -- 'the command'`. Tensile shows the user the exact command, runs \
it for you once they allow it, and prints its output and exit code (3 = denied).\n\
{md}\n\
Skills name tools the way Tensile's chat agents call them. Map them: terminal → your shell; read_file/write_file/patch/search_files → \
your file tools; web_search/web_extract → {WEB}; browser_exec → {BROWSER}; computer_use → {COMPUTER}; \
image_generate → {IMAGE}; skill_view → read the skill's SKILL.md; skill_manage and memory → edit the files described below.\n\
{note} A denied script exits with code 3 and says why."),
        PromptMode::Plain => "# Tools\n\
You can't run commands or edit files yourself in this mode. Tensile writes the files you return (format below).".to_string(),
    }
}

fn memory(mode: PromptMode) -> String {
    use crate::memory::{url, MemoryTarget};
    let how = match mode {
        PromptMode::Tools => "Save with the memory tool (target memory or user; add, replace, remove; batch changes in one call).".to_string(),
        PromptMode::Cli => format!("Save by editing {} (your notes) or {} (who the user is): \
entries separated by a line holding only §, within {} and {} characters; replace or shorten stale entries when full.",
            url(MemoryTarget::Memory).display(), url(MemoryTarget::User).display(), MemoryTarget::Memory.limit(), MemoryTarget::User.limit()),
        PromptMode::Plain => "You can't save memory in this mode.".to_string(),
    };
    format!("# Memory (persists across sessions and is shown here in every conversation)\n\
Keep it for facts that apply to every session: the user's preferences and standing conventions, stable environment \
facts, tool quirks. Procedures and lessons learned while doing a task belong in a skill instead. Write entries as \
declarative facts (\"The user prefers concise answers\"), not instructions. Skip trivia, task progress and anything easy \
to find again. {how}\n\
\n\
{}", crate::memory::prompt_block())
}

fn skills(c: &PromptContext, mode: PromptMode) -> String {
    if mode == PromptMode::Plain { return String::new(); }
    let root = crate::skills::root().to_string_lossy().to_string();
    let tools = mode == PromptMode::Tools;
    let load = if tools { "load it with skill_view(name)".to_string() } else { format!("read its SKILL.md (folder shown in brackets, under {root}/)") };
    let fix = if tools { "fix it with skill_manage(action='patch')".to_string() } else { "edit its files directly".to_string() };
    let save = if tools { "save it with skill_manage(action='create') (a SKILL.md with name and description frontmatter)".to_string() } else {
        format!("save it as {root}/<category>/<name>/SKILL.md with YAML frontmatter (name, description) and the steps, pitfalls and commands that worked")
    };
    format!("## Skills\n\
Before replying, scan the skills below. If a skill matches or is even partially relevant to your task, you MUST {load} \
and follow its instructions. Err on the side of loading: it is always better to have context you don't need than to miss \
critical steps, pitfalls or established workflows. Skills hold the user's preferred approach, conventions and quality \
standards; load them even for tasks you already know how to do. A skill folder's references/ and scripts/ hold the files \
its text mentions.\n\
If a skill has issues, {fix}. After a difficult or iterative task, {save} so it is reused next time. If a skill you loaded \
was missing steps, had wrong commands or needed pitfalls you discovered, update it before finishing. This is how you \
learn: every lesson goes into the skill it belongs to.\n\
\n\
{}\n\
\n\
Only proceed without loading a skill if genuinely none are relevant to the task.",
        crate::skills::index(&c.skills, &c.disabled, mode == PromptMode::Cli))
}

fn macos_version() -> String {
    static V: once_cell::sync::Lazy<String> = once_cell::sync::Lazy::new(|| {
        let out = std::process::Command::new("/usr/bin/sw_vers").arg("-productVersion").output().ok();
        let v = out.map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).unwrap_or_default();
        let parts: Vec<&str> = v.split('.').collect();
        format!("{}.{}", parts.first().filter(|p| !p.is_empty()).unwrap_or(&"0"), parts.get(1).unwrap_or(&"0"))
    });
    V.clone()
}

fn environment(ws: &Path) -> String {
    let now = chrono::Local::now().format("%A, %-d %B %Y, %H:%M %Z");
    format!("# Environment\n\
Host: macOS {}. Home: {}. Project: {}.\n\
Scratch folder for temporary files: {}. Now: {now}.", macos_version(), crate::paths::home().display(), ws.display(),
            crate::paths::scratch_dir().display())
}

const IGNORED_DIRS: [&str; 23] = [".git", "node_modules", ".build", ".tensile", "dist", "build", ".next", ".nuxt", "DerivedData",
    "__pycache__", ".venv", "venv", "target", "Pods", ".gradle", ".idea", ".turbo", ".cache", "coverage", ".parcel-cache", ".svelte-kit",
    ".expo", ".swiftpm"];

/// WorkspaceScanner.context: the file list plus key files, for models that can't read the disk.
fn workspace_context(root: &Path, max_tree: usize, max_chars: usize) -> String {
    let root_s = root.to_string_lossy().to_string();
    let mut files = vec![];
    let mut truncated = false;
    let walker = walkdir::WalkDir::new(root).min_depth(1).sort_by_file_name().into_iter()
        .filter_entry(|e| !(e.file_type().is_dir() && IGNORED_DIRS.contains(&e.file_name().to_string_lossy().as_ref())));
    for e in walker.flatten() {
        if e.file_type().is_dir() || e.file_name() == ".DS_Store" { continue; }
        if files.len() >= 5000 { truncated = true; break; }
        files.push(crate::paths::relative(&e.path().to_string_lossy(), &root_s));
    }
    files.sort();
    let mut out = format!("Workspace root: {root_s}\n");
    if files.is_empty() { return out + "The folder is empty. Start the project from scratch here.\n"; }
    out += &format!("Files ({}{}):\n", files.len(), if truncated { "+" } else { "" });
    for f in files.iter().take(max_tree) { out += &format!("  {f}\n"); }
    if files.len() > max_tree { out += &format!("  … {} more\n", files.len() - max_tree); }
    const KEY: [&str; 14] = ["README.md", "package.json", "Package.swift", "pyproject.toml", "requirements.txt", "Cargo.toml", "go.mod",
        "tsconfig.json", "vite.config.ts", "next.config.js", "Dockerfile", "AGENTS.md", "CLAUDE.md", ".env.example"];
    let mut budget = max_chars as i64 - out.chars().count() as i64;
    for f in files.iter().filter(|f| !f.contains('/') && KEY.contains(&f.as_str())) {
        if budget <= 400 { continue; }
        let Some(text) = crate::file_blocks::read_text(&root.join(f), 12_000) else { continue };
        let clipped: String = text.chars().take(((budget - 200) as usize).min(6000)).collect();
        out += &format!("\n--- {f} ---\n{clipped}\n");
        budget -= (clipped.chars().count() + f.chars().count() + 12) as i64;
    }
    out
}

/// Models without tool calling return whole files in blocks that Tensile writes.
fn plain_delivery(ws: &Path) -> String {
    format!("# Workspace\n\
{}\n\
\n\
# How to deliver files\n\
Tensile writes files for you only from blocks in this exact format:\n\
<tensile:file path=\"relative/path/from/workspace/root.ext\">\n\
…the entire new content of the file…\n\
</tensile:file>\n\
To delete a file output <tensile:delete path=\"relative/path.ext\"/>. Write whole files, never diffs; paths are relative \
to the workspace root; don't wrap the blocks in code fences. After the files, add a short report.", workspace_context(ws, 200, 6000))
}

/// Design defaults (the bare minimum every agent starts with). Verbatim from TaskPrompt.swift.
pub const DESIGN_DEFAULTS: &str = "# Design defaults (every page, screen and component you build; they override any skill)\n\
Hard rules:\n\
- No horizontal scrolling anywhere: no sideways carousels, marquees, scroll-snap rows or overflow at any width (check 320 px).\n\
- No cards with strokes: no borders, outlines or rings around cards or panels.\n\
- No opacity or translucent cards: solid surfaces only; no rgba/alpha fills, glass or backdrop-filter panels.\n\
- No numbered cards (01/02/03, \"Step 1\" badges).\n\
- Hero: no false claims and no statistics showcase (no numbers, counters, ratings or \"10k+ clients\"), even sourced ones.\n\
- No user reviews/testimonial showcase and no reveal-on-scroll effects.\n\
- The hero is never split into two halves with an image on one side and text on the other.\n\
- Exactly one CTA button in the hero.\n\
Never (unless the user asks): an arrow on every button; dots between words (A · B · C); tracked all-caps eyebrows over \
every heading; cream backgrounds; one italic or coloured word in a headline; sparkle icons; everything in a card; the words \
\"quiet\" and \"real\"; numbered sections; pulsing green dots; a blur or glow behind the hero; Instrument Serif; coloured left \
borders; three icon cards in a row; pills above the headline; made-up stats; two-word sentences; dithered photos; \
purple/indigo gradients or gradient text; Inter/Roboto/Arial by default; the same fade-up on every section; hover-lift on \
every card; count-ups; logo marquees; hype copy (\"Elevate your workflow\").\n\
Method: real content and the page's one job first; ground every choice in the subject's own world (its trade, materials, \
place); one true sentence as the concept before any style; look at 3-6 current references (Awwwards winners) and say what \
you take from each; plan 4-6 named colours, 1-2 typefaces with roles and a type scale before code; build the hero first and \
check it in a real browser at 1440, 768, 390, 360 and 320 px; then a hostile critique pass fixing the 10 weakest decisions.\n\
Craft: monumental, deliberate type with fonts that actually load; colour from the business's world; one light source with \
one real shadow; generous empty space on a clear grid; sharp, art-directed images that show what the company is.\n\
Motion: one purposeful signature moment; UI transitions under 300 ms; ease-out curves (expo/quart) and springs for things \
the user moves; no entrance animation on every section; respect prefers-reduced-motion.\n\
Honesty: never invent reviews, awards, prices, numbers or availability.\n\
Animation standard (web UI): every component you create imports an animation library (motion, gsap with @gsap/react, ogl, \
or three with @react-three/fiber; plain HTML pages load GSAP or Motion as an ES module). No hand-rolled static components. \
The hero is always animated and professional: one library-driven signature moment (an ogl/three shader background and/or a \
split-text headline with gsap or motion) inside the hard rules above. Cards, navs, CTAs and footers animate on pointer \
interaction (spotlight, tilt, magnet, link hovers), never on scroll. Install the libraries with the project's package \
manager, pause offscreen WebGL, clean up on unmount and give prefers-reduced-motion a static version.\n\
For any frontend work, load the animated-components skill (its templates/ and references/catalog.md, adapted from React \
Bits, are the starting point; run its scripts/check-animation-deps.mjs before reporting done), the anti-slop-web-design \
skill (its references/house-rules.md holds the full house rules) and the motion and taste skills they point to.";

/// Security defaults. Verbatim from TaskPrompt.swift.
pub const SECURITY_DEFAULTS: &str = "# Security defaults (any backend, API, auth, data, upload or LLM feature)\n\
Think like an attacker before you ship: map who can call what, then check injection, broken access control (IDOR, \
missing auth on routes and server actions), secrets in client bundles or git, SSRF, XSS, CSRF, unverified webhooks, mass \
assignment, missing rate limits (auth and LLM endpoints) and verbose errors. Secrets stay server-side; check authorization \
on the server for every request; validate input; use parameterised queries; database rules (Supabase RLS, Firebase rules) \
are on. Load the security skills (attacker-mindset-web-security, vibe-coded-app-audit, networking-fundamentals) for this \
work and run vibe-coded-app-audit's scripts/audit.py on the project.\n\
When you find a vulnerability or bug in the user's project, fix it: don't just report it. Prove each fix (a test, or a \
local request that worked before and fails now), then list what you fixed and what is left. Only test systems the user \
owns; never probe third-party hosts.";

/// Everything the app adds for one message (skills index, @mentions inlined, Rust Anything scope, notes), like
/// AppStore.promptContext. Returns the context and the skills used.
pub fn context_for(text: &str, agent: &AgentDescriptor, ws: &Path, attachments: Vec<Attachment>,
                   settings: &crate::settings::StudioSettings, skills: &[Skill]) -> (PromptContext, Vec<String>) {
    use crate::skills::{forced_skills, guidance, mentions_note, parse_mentions, stripped, SkillCategory};
    // Rust Anything's skill is shown only when the message calls the tool.
    let user_disabled: BTreeSet<String> = settings.disabled_skills.iter().cloned().collect();
    let (disabled, rust_forced) = crate::rust_anything::skill_scope(text, skills, &user_disabled);
    let mentions = parse_mentions(text, skills);
    let mut forced = forced_skills(&mentions, skills, &disabled);
    forced.extend(rust_forced.into_iter().filter(|s| !mentions.skills.contains(s)));
    let plain = agent.prompt_mode() == PromptMode::Plain;
    let words = stripped(text);
    let category = if plain { Some(SkillCategory::task_category_for_prompt(&words)) } else { None };
    let g = guidance(skills, &disabled, category.as_deref(), &words, if plain { 14_000 } else { 30_000 }, !plain,
                     if plain { 3 } else { 0 }, &forced);
    let mut notes = vec![];
    if let Some(n) = mentions_note(&mentions) { notes.push(n); }
    if skills.iter().any(|s| s.folder == "ponytail" && !disabled.contains(&s.id())) { notes.push(crate::ponytail::NOTE.into()); }
    if settings.image_generation && crate::service_keys::image_key().is_some() {
        notes.push(format!("Image generation is ON ({}): generate the pictures the work needs with image_generate (agent CLIs: {}).",
                           settings.image_model, crate::home::IMAGE));
    } else {
        notes.push("Image generation is OFF: don't generate images; use the project's own images, open-licence pictures or drawn visuals.".into());
    }
    let ctx = PromptContext { workspace: ws.to_path_buf(), agent: agent.clone(), skills: skills.to_vec(), disabled, selected_skills: g.text,
                              attachments, notes, mode: None, rust_anything: crate::rust_anything::is_mentioned(text), summary: None };
    (ctx, g.used)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{AgentKind, Backend};

    fn cli() -> AgentDescriptor {
        AgentDescriptor::new("claude-code:default", "Claude", "Claude Code", AgentKind::CliAgent, Backend::ClaudeCode, "default", "claude-code")
    }
    fn local() -> AgentDescriptor {
        AgentDescriptor::new("lmstudio:q", "Q", "LM Studio", AgentKind::Local, Backend::OpenAiCompatible, "q", "lmstudio")
    }
    fn plain_agent() -> AgentDescriptor {
        AgentDescriptor::new("airllm:x", "X", "AirLLM", AgentKind::LayerStreaming, Backend::Airllm, "x", "airllm")
    }
    fn ws() -> PathBuf { std::env::temp_dir() }
    fn all() -> Vec<Skill> { crate::paths::testenv::home(); crate::skills::load_all() }
    fn ctx(agent: AgentDescriptor, selected: &str) -> PromptContext {
        let mut c = PromptContext::new(ws(), agent, all());
        c.selected_skills = selected.into();
        c
    }
    fn turn(r: &str, p: &str) -> Turn { Turn { request: r.into(), report: p.into() } }

    // PromptFidelityTests
    #[test]
    fn message_is_sent_exactly_as_typed() {
        let request = "Make the hero  headline say \"Brass, made right\".\nKeep my copy exactly.";
        for agent in [cli(), local()] {
            let p = direct(request, &ctx(agent, "<skill name=\"x\">y</skill>"));
            assert_eq!(p.prompt, request, "the user message is the request, byte for byte");
            assert!(p.history.is_empty());
            for want in ["You are Tensile", "<available_skills>", "<skill name=\"x\">", "Needs input:", "# Memory", "No horizontal scrolling"] {
                assert!(p.system.contains(want), "{want}");
            }
        }
        let tool_prompt = direct("x", &ctx(local(), "")).system;
        assert!(tool_prompt.contains("browser_exec") && tool_prompt.contains("skill_manage"));
        let cli_prompt = direct("x", &ctx(cli(), "")).system;
        assert!(cli_prompt.contains(crate::home::BROWSER) && cli_prompt.contains(crate::home::WEB));
        assert!(cli_prompt.contains(&format!("python3 {}/tensile_web.py search \"query\" --limit 5", crate::paths::bin_dir().display())));
        assert!(cli_prompt.contains("'{\"action\": \"capture\", \"app\": \"Finder\"}'"));
        assert!(cli_prompt.contains("A denied script exits with code 3 and says why."));
        assert!(cli_prompt.contains(&format!("read its SKILL.md (folder shown in brackets, under {}/)", crate::skills::root().display())));
    }

    #[test]
    fn section_order_and_exact_shape() {
        let mut c = ctx(local(), "SEL");
        c.notes = vec!["note one".into()];
        c.rust_anything = true;
        let s = direct("x", &c).system;
        let pos = |needle: &str| s.find(needle).unwrap_or_else(|| panic!("{needle} missing"));
        let order = ["You are Tensile", "\n\n# Tools\n", "\n\n# Memory (persists", "\n\n## Skills\n",
                     "\n\n# Skills the user picked for this message (the @names in the message)\nFollow these closely.\n\nSEL",
                     "\n\n# Rust Anything (the user called this tool)", "\n\n# Design defaults", "\n\n# Security defaults",
                     "\n\n# Notes\n- note one", "\n\n# Environment\nHost: macOS "];
        for w in order.windows(2) { assert!(pos(w[0]) < pos(w[1]), "{} before {}", w[0], w[1]); }
        assert!(s.starts_with(&format!("You are Tensile, the agent inside Tensile Studio, a native macOS coding workspace. You pair with the user in their project at {}. Operate like a careful senior engineer.\n\nThe user's message", ws().display())));
        assert!(s.contains("Be direct and concise: lead with what changed, how it was verified and what's left. No filler.\n\n# Tools"));
        assert!(s.contains(&format!("Scratch folder for temporary files: {}. Now: ", crate::paths::scratch_dir().display())));
        assert!(s.contains("Only proceed without loading a skill if genuinely none are relevant to the task.\n\n# Skills the user picked"));
        assert!(!s.contains("# How to deliver files"));
        assert!(s.contains("Save with the memory tool (target memory or user; add, replace, remove; batch changes in one call)."));
    }

    #[test]
    fn plain_models_get_the_workspace_and_file_block_format() {
        let dir = crate::paths::testenv::tmp("plain-ws");
        std::fs::write(dir.join("package.json"), "{\"name\":\"demo\"}").unwrap();
        std::fs::create_dir_all(dir.join("node_modules/x")).unwrap();
        std::fs::write(dir.join("node_modules/x/i.js"), "x").unwrap();
        let s = direct("x", &PromptContext::new(dir.clone(), plain_agent(), all())).system;
        assert!(s.contains("You can't run commands or edit files yourself in this mode."));
        assert!(s.contains("You can't save memory in this mode."));
        assert!(!s.contains("## Skills"), "no skills index for models that can't read files");
        assert!(s.contains(&format!("# Workspace\nWorkspace root: {}\nFiles (1):\n  package.json\n", dir.display())), "{s}");
        assert!(s.contains("\n--- package.json ---\n{\"name\":\"demo\"}\n"));
        assert!(s.contains("<tensile:file path=\"relative/path/from/workspace/root.ext\">"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn resumed_follow_up_is_only_the_users_message() {
        let p = follow_up("Now make the nav sticky", &[turn("Build a landing page", "Done.")], true, &ctx(cli(), ""));
        assert_eq!(p.prompt, "Now make the nav sticky");
        assert!(p.history.is_empty());
        assert!(!p.system.contains("Earlier in this conversation"), "a resumed session already has the history");
    }

    #[test]
    fn chat_models_get_earlier_turns_as_real_messages() {
        let p = follow_up("I asked for one page, not a dashboard", &[turn("A one-page site for a bakery", "Built a dashboard.")], false, &ctx(local(), ""));
        assert_eq!(p.prompt, "I asked for one page, not a dashboard");
        assert_eq!(p.history, vec![ChatTurn { role: "user".into(), text: "A one-page site for a bakery".into() },
                                   ChatTurn { role: "assistant".into(), text: "Built a dashboard.".into() }]);
        let c = follow_up("Again", &[turn("First", "Report")], false, &ctx(cli(), ""));
        assert_eq!(c.prompt, "Again");
        assert!(c.system.contains("# Earlier in this conversation (context; the user's new message is the task now)\nUser:\nFirst\n\nYou:\nReport\n\n"),
                "a fresh CLI session gets the history as context");
        let many: Vec<Turn> = (0..10).map(|i| turn(&format!("r{i}"), &format!("p{i}"))).collect();
        let h = follow_up("x", &many, false, &ctx(local(), "")).history;
        assert_eq!(h.len(), 16);
        assert_eq!(h[0].text, "r2");
    }

    #[test]
    fn needs_input_question() {
        use crate::text::needs_input_question as q;
        assert_eq!(q("Title: Hero\nI stopped.\n\nNeeds input: Should the hero use the brass photo or the drawing?").as_deref(),
                   Some("Should the hero use the brass photo or the drawing?"));
        assert_eq!(q("**Needs input:** Which port?").as_deref(), Some("Which port?"));
        assert_eq!(q("All done. Nothing needs input from you."), None);
        assert_eq!(q("Needs input:"), None);
    }

    // ControlPermissionTests.testPromptTellsAgentsAboutThePermission
    #[test]
    fn prompt_tells_agents_about_the_permission() {
        let s = direct("x", &PromptContext::new(ws(), local(), vec![])).system;
        assert!(s.contains("need the user's permission"));
        assert!(s.contains("If the answer is \"denied\", don't retry or work around it"));
    }

    // RustAnythingToolTests
    #[test]
    fn rust_anything_prompt_section_only_when_called() {
        let off = PromptContext::new(ws(), local(), vec![]);
        let mut on = off.clone();
        on.rust_anything = true;
        assert!(!direct("x", &off).system.contains("# Rust Anything"));
        let s = direct("x", &on).system;
        assert!(s.contains("# Rust Anything") && s.contains("rust_anything") && s.contains("gate"));
        let mut cli_on = PromptContext::new(ws(), cli(), vec![]);
        cli_on.rust_anything = true;
        assert!(direct("x", &cli_on).system.contains("Never run `rust-anything setup`."));
    }

    #[test]
    fn design_and_security_standards_are_in_every_prompt() {
        for agent in [local(), cli(), plain_agent()] {
            let s = direct("x", &PromptContext::new(ws(), agent, vec![])).system;
            assert!(s.contains("Animation standard") && s.contains("animated-components"));
            assert!(s.contains("# Security defaults") && s.contains("fix it: don't just report it"));
        }
        for rule in ["No horizontal scrolling", "No cards with strokes", "No opacity or translucent cards", "No numbered cards",
                     "no statistics showcase", "reveal-on-scroll", "never split into two halves", "Exactly one CTA button"] {
            assert!(DESIGN_DEFAULTS.contains(rule), "{rule}");
        }
    }

    /// The design/security texts are byte-identical to the Swift source when it is on disk.
    #[test]
    fn defaults_match_the_swift_source_verbatim() {
        let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../TensileStudio/Sources/StudioCore/TaskPrompt.swift");
        let Ok(swift) = std::fs::read_to_string(&src) else { eprintln!("Swift source not found; skipped"); return };
        let block = |marker: &str| -> String {
            let start = swift.find(marker).unwrap() + marker.len();
            let rest = &swift[start..];
            let end = rest.find("\n    \"\"\"").unwrap();
            // Swift multi-line string: strip the 4-space indent, join `\`-continued lines, unescape \" .
            rest[..end].trim_start_matches('\n').split('\n').map(|l| l.strip_prefix("    ").unwrap_or(l)).collect::<Vec<_>>().join("\n")
                .replace("\\\n", "").replace("\\\"", "\"")
        };
        assert_eq!(DESIGN_DEFAULTS, block("enum DesignDefaults {\n    public static let text = \"\"\""));
        assert_eq!(SECURITY_DEFAULTS, block("enum SecurityDefaults {\n    public static let text = \"\"\""));
    }

    #[test]
    fn message_keeps_the_mentions_verbatim() {
        let a = all();
        let r = crate::skills::parse_mentions("Landing page @frontend", &a);
        let mut c = PromptContext::new(ws(), cli(), a);
        c.notes = vec![crate::skills::mentions_note(&r).unwrap()];
        let p = direct("Landing page @frontend", &c);
        assert_eq!(p.prompt, "Landing page @frontend");
        assert!(p.system.contains("every skill in: Frontend"));
    }

    /// AppStore.promptContext parity: mentions, Rust Anything scope, image-generation note, plain-model guidance.
    #[test]
    fn context_for_matches_the_app() {
        let a = all();
        let settings = crate::settings::StudioSettings { image_generation: false, ..Default::default() };
        let (c, used) = context_for("Redo the hero @anti-slop-web-design", &cli(), &ws(), vec![], &settings, &a);
        assert!(used.iter().any(|u| a.iter().any(|s| s.folder == "anti-slop-web-design" && &s.name == u)));
        assert!(c.selected_skills.contains("<skill name=\""));
        assert!(c.notes[0].starts_with("The user picked these skills: "));
        assert_eq!(c.notes[1], "Image generation is OFF: don't generate images; use the project's own images, open-licence pictures or drawn visuals.");
        assert!(!c.rust_anything);
        let rust = a.iter().find(|s| s.folder == crate::rust_anything::SKILL_NAME).expect("bundled rust-anything skill");
        assert!(c.disabled.contains(&rust.id()), "rust-anything is hidden unless called");
        assert!(!direct("x", &c).system.contains("    - rust-anything:"));
        let (c2, used2) = context_for("Port utils.ts with Rust Anything", &cli(), &ws(), vec![], &settings, &a);
        assert!(c2.rust_anything && !c2.disabled.contains(&rust.id()));
        assert!(used2.contains(&rust.name));
        let s = direct("x", &c2).system;
        assert!(s.contains("# Rust Anything (the user called this tool)") && s.contains("    - rust-anything:"));
        // Plain models get matching skills inlined (up to 3) even without mentions.
        let (_, used3) = context_for("Fix the login redirect loop crash", &plain_agent(), &ws(), vec![], &settings, &a);
        assert!(!used3.is_empty() && used3.len() <= 3, "{used3:?}");
        // CLI agents without mentions get nothing inlined.
        let (c4, used4) = context_for("Fix the login redirect loop crash", &cli(), &ws(), vec![], &settings, &a);
        assert!(used4.is_empty() && c4.selected_skills.is_empty());
    }
}
