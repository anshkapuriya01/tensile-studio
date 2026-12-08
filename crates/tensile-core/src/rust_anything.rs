//! Rust Anything (github.com/erkamyaman/rust-anything): offered only when the message names it. Port of
//! RustAnything.swift.
//!
//! It ships as Tensile's default porting tool, but it is used ONLY when the user calls it or names it in the message
//! ("Rust Anything", "rust-anything", "@rust-anything"): only then does the agent see the `rust_anything` tool, the
//! rust-anything skill and the prompt section below.
use crate::model::{PromptMode, Skill};
use once_cell::sync::Lazy;
use regex::Regex;
use std::collections::BTreeSet;

pub const TOOL_NAME: &str = "rust_anything";
pub const SKILL_NAME: &str = "rust-anything";
pub const REPO: &str = "https://github.com/erkamyaman/rust-anything";

/// Subcommands Tensile won't run for an agent: `setup` rewrites the user's agent configs globally.
pub const BLOCKED: [&str; 1] = ["setup"];

static MENTION: Lazy<Regex> = Lazy::new(|| Regex::new(r"(?i)(?:^|[^A-Za-z0-9])rust[\s_\-]*anything(?:$|[^A-Za-z0-9])").unwrap());

/// True when the message calls or names the tool.
pub fn is_mentioned(text: &str) -> bool { MENTION.is_match(text) }

/// The installed binary: PATH, cargo's bin folder, Homebrew or /usr/local.
pub fn binary() -> Option<String> {
    let home = crate::paths::home().to_string_lossy().to_string();
    [crate::paths::which("rust-anything"), Some(format!("{home}/.cargo/bin/rust-anything")),
     Some("/opt/homebrew/bin/rust-anything".into()), Some("/usr/local/bin/rust-anything".into())]
        .into_iter().flatten().find(|p| crate::paths::is_executable(p))
}

/// (program, args) to install it: npm's prebuilt binary first (`cargo install` needs the newest rustc), else cargo.
pub fn install_command() -> Option<(String, Vec<String>)> {
    if let Some(npm) = crate::paths::which("npm") {
        return Some((npm, vec!["install".into(), "-g".into(), "rust-anything".into()]));
    }
    let cargo = crate::paths::which("cargo").or_else(|| {
        let c = format!("{}/.cargo/bin/cargo", crate::paths::home().to_string_lossy());
        crate::paths::is_executable(&c).then_some(c)
    })?;
    Some((cargo, vec!["install".into(), "--locked".into(), "rust-anything".into()]))
}

/// Seconds an install may take (npm 900, cargo 1800), for the program `install_command` returned.
pub fn install_timeout(program: &str) -> u64 { if program.ends_with("npm") { 900 } else { 1800 } }

/// Splits a command line the way a shell would (quotes and backslashes), without running a shell.
pub fn split(line: &str) -> Vec<String> {
    let (mut out, mut cur, mut quote, mut escaped, mut has) = (Vec::new(), String::new(), None::<char>, false, false);
    for ch in line.chars() {
        if escaped { cur.push(ch); escaped = false; has = true; continue; }
        if ch == '\\' && quote != Some('\'') { escaped = true; continue; }
        if let Some(q) = quote {
            if ch == q { quote = None; } else { cur.push(ch); }
            continue;
        }
        if ch == '"' || ch == '\'' { quote = Some(ch); has = true; continue; }
        if ch == ' ' || ch == '\t' || ch == '\n' {
            if has || !cur.is_empty() { out.push(std::mem::take(&mut cur)); has = false; }
            continue;
        }
        cur.push(ch);
    }
    if has || !cur.is_empty() { out.push(cur); }
    out
}

/// The subcommand of a command line: the first word that isn't a flag (`--verbose setup` is still setup), after an
/// optional leading `rust-anything`. Returns the args to pass and the subcommand.
pub fn parse_command(line: &str) -> (Vec<String>, Option<String>) {
    let mut args = split(line);
    if args.first().map(String::as_str) == Some("rust-anything") { args.remove(0); }
    let sub = args.iter().find(|a| !a.starts_with('-')).or(args.first()).cloned();
    (args, sub)
}

/// Why Tensile refuses to run this command line, if it does (`setup`, or nothing to run).
pub fn refusal(line: &str) -> Option<String> {
    let (_, sub) = parse_command(line);
    match sub {
        None => Some("Pass command, e.g. \"analyze .\", \"go -- npm test\" or \"gate rust/<crate>\". Run \"--help\" for every command.".into()),
        Some(s) if BLOCKED.contains(&s.as_str()) => Some(format!("`rust-anything {s}` is not run from Tensile: it rewrites the user's agent configs, and Tensile already gives every agent this tool. Use doctor, analyze, go, bridge, record, diff, gate, report and the app commands.")),
        _ => None,
    }
}

/// The rust-anything skill is hidden from the skills index unless the message calls the tool; when it does, the
/// skill is inlined (forced) like an @mention. Returns the disabled set to use and the skills to force.
pub fn skill_scope(text: &str, skills: &[Skill], disabled: &BTreeSet<String>) -> (BTreeSet<String>, Vec<Skill>) {
    let mine: Vec<&Skill> = skills.iter().filter(|s| s.folder == SKILL_NAME || s.name == SKILL_NAME).collect();
    if !is_mentioned(text) {
        let mut d = disabled.clone();
        d.extend(mine.iter().map(|s| s.id()));
        return (d, vec![]);
    }
    (disabled.clone(), mine.into_iter().filter(|s| !disabled.contains(&s.id())).cloned().collect())
}

/// What agents are told when the user called the tool.
pub fn prompt_section(mode: PromptMode) -> String {
    let how = match mode {
        PromptMode::Tools => "Run it with the `rust_anything` tool (pass the arguments after `rust-anything`).".to_string(),
        PromptMode::Cli => format!("Run it with your shell: `{} <command>` (if it's missing, install it with `npm install -g rust-anything`; generated crates need rustc 1.97+, so run cargo with `RUSTUP_TOOLCHAIN=1.97.0` if the default is older). Never run `rust-anything setup`.",
                                   binary().unwrap_or_else(|| "rust-anything".into())),
        PromptMode::Plain => "You can't run it in this mode; explain the rust-anything commands the user should run.".to_string(),
    };
    format!("# Rust Anything (the user called this tool)\n\
The user asked for Rust Anything ({REPO}). Use it, and only it, for this porting work: don't hand-translate code \
outside its workflow. {how}\n\
Follow the rust-anything skill: analyze -> bridge one unit -> record the original -> write the port -> diff -> gate, \
one unit at a time; a unit is done only when `gate` passes, and code the tool keeps in the original language stays \
there (report its reasons). Work on a copy or a git branch: recording runs the original's real code. Never paste \
recorded answers into a port.")
}

/// JSON schema of the tool for chat models: (name, description, parameters).
pub fn spec() -> (String, String, serde_json::Value) {
    (TOOL_NAME.into(),
     "Rust Anything: port code to Rust and prove it behaves the same (github.com/erkamyaman/rust-anything). Pass the arguments after `rust-anything`, e.g. \"doctor\", \"analyze .\", \"go -- <workload>\", \"bridge . <unit>\", \"record rust/<crate>\", \"diff rust/<crate>\", \"gate rust/<crate>\", \"report rust/<crate>\", \"app record -- <cmd>\". A port is done only when gate passes. Installs itself on first use.".into(),
     serde_json::json!({"type": "object", "properties": {"command": {"type": "string", "description": "Arguments after rust-anything"},
                                                          "timeout": {"type": "integer", "description": "Seconds (default 600, max 1800)"}},
                        "required": ["command"]}))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::SkillOrigin;

    #[test]
    fn mention_detection() {
        for t in ["Port this with Rust Anything", "use rust-anything on utils.ts", "@rust-anything go", "RUST_ANYTHING please", "rustanything"] {
            assert!(is_mentioned(t), "{t}");
        }
        for t in ["Rewrite this in Rust", "anything in rust is fine", "I trust anything you pick", "rust-anythingness"] {
            assert!(!is_mentioned(t), "{t}");
        }
    }

    #[test]
    fn command_splitting() {
        assert_eq!(split("go -- npm test"), ["go", "--", "npm", "test"]);
        assert_eq!(split("rules . --add \"keep the trailing slash\""), ["rules", ".", "--add", "keep the trailing slash"]);
        assert_eq!(split("bridge 'my dir' unit\\ x"), ["bridge", "my dir", "unit x"]);
        assert_eq!(split("x \"\""), ["x", ""]);
    }

    #[test]
    fn setup_cannot_hide_behind_a_flag() {
        for cmd in ["setup", "--verbose setup", "rust-anything -q setup --all"] {
            assert!(refusal(cmd).unwrap().contains("not run from Tensile"), "{cmd}");
        }
        assert!(refusal("").unwrap().contains("Pass command"));
        assert!(refusal("gate rust/x").is_none());
        assert_eq!(parse_command("rust-anything analyze .").0, ["analyze", "."]);
    }

    #[test]
    fn skill_scope_only_when_called() {
        let skill = Skill { name: "rust-anything".into(), folder: "rust-anything".into(), description: "d".into(), tags: vec![], always: false,
                            origin: SkillOrigin::Core, path: "/x".into(), files: vec![], imported_from: None, declared_category: None,
                            source_ref: None, priority: None, group: None, relative_path: None };
        let (d, f) = skill_scope("make it faster", std::slice::from_ref(&skill), &BTreeSet::new());
        assert!(d.contains(&skill.id()), "hidden from the skills index");
        assert!(f.is_empty());
        let (d, f) = skill_scope("port utils with Rust Anything", std::slice::from_ref(&skill), &BTreeSet::new());
        assert!(!d.contains(&skill.id()));
        assert_eq!(f, vec![skill.clone()]);
        let s = prompt_section(PromptMode::Tools);
        assert!(s.contains("# Rust Anything") && s.contains("rust_anything") && s.contains("gate"));
        assert_eq!(spec().2["required"][0], "command");
    }
}
