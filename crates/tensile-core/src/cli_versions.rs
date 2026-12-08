//! Version checks and updates for the coding-agent CLIs. An old CLI is the usual reason a model list looks out of
//! date or a newer model doesn't answer: the model catalogue ships inside the CLI. This module compares each installed
//! CLI with its newest release and knows the right update command for how it was installed (npm, Homebrew, or the
//! vendor's own installer).
use std::path::Path;

/// (Tensile tool id, binary) of every CLI this module knows.
pub const CLIS: [(&str, &str); 6] = [("claude", "claude"), ("codex", "codex"), ("gemini", "gemini"), ("opencode", "opencode"), ("antigravity", "agy"), ("grok", "grok")];

const AGY_MANIFEST: &str = "https://antigravity-cli-auto-updater-974169037036.us-central1.run.app/manifests";

fn npm_package(id: &str) -> Option<&'static str> {
    Some(match id {
        "claude" => "@anthropic-ai/claude-code",
        "codex" => "@openai/codex",
        "gemini" => "@google/gemini-cli",
        "opencode" => "opencode-ai",
        _ => return None,
    })
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CliVersion {
    pub id: String,
    pub installed: Option<String>,
    pub latest: Option<String>,
}

impl CliVersion {
    pub fn update_available(&self) -> bool {
        matches!((&self.installed, &self.latest), (Some(i), Some(l)) if newer(l, i))
    }
}

/// The first dotted version number in `--version` output ("codex-cli 0.160.0" -> "0.160.0").
pub fn parse_version(s: &str) -> Option<String> {
    static RE: once_cell::sync::Lazy<regex::Regex> = once_cell::sync::Lazy::new(|| regex::Regex::new(r"\d+\.\d+(?:\.\d+)?").unwrap());
    RE.find(s).map(|m| m.as_str().to_string())
}

/// True when version `a` is newer than `b`, comparing the numeric parts.
pub fn newer(a: &str, b: &str) -> bool {
    let p = |v: &str| v.split(|c: char| !c.is_ascii_digit()).filter(|x| !x.is_empty()).map(|x| x.parse::<u64>().unwrap_or(0)).collect::<Vec<_>>();
    let (a, b) = (p(a), p(b));
    for i in 0..a.len().max(b.len()) {
        let (x, y) = (a.get(i).copied().unwrap_or(0), b.get(i).copied().unwrap_or(0));
        if x != y { return x > y; }
    }
    false
}

pub async fn installed_version(binary: &str) -> Option<String> {
    let r = crate::shell::capture(binary, &["--version"], None, 15.0).await;
    parse_version(&r.stdout).or_else(|| parse_version(&r.stderr))
}

async fn fetch_json(url: &str) -> Option<serde_json::Value> {
    let args: Vec<String> = ["-fsSL", "--max-time", "12", "-H", "User-Agent: TensileStudio", url].iter().map(|s| s.to_string()).collect();
    let r = crate::shell::run("/usr/bin/curl", &args, crate::shell::RunOptions { timeout_secs: Some(20.0), ..Default::default() }, None, None).await;
    r.succeeded().then(|| serde_json::from_str(&r.stdout).ok()).flatten()
}

/// The newest released version of a CLI, from the npm registry (or Antigravity's update manifest, or Grok's own check).
pub async fn latest_version(id: &str) -> Option<String> {
    if id == "grok" {
        let bin = crate::shell::which("grok")?;
        let r = crate::shell::capture(&bin, &["update", "--check", "--json"], None, 20.0).await;
        return serde_json::from_str::<serde_json::Value>(r.stdout.trim()).ok()?.get("latestVersion")?.as_str().map(String::from);
    }
    let url = match (id, npm_package(id)) {
        (_, Some(pkg)) => format!("https://registry.npmjs.org/{pkg}/latest"),
        ("antigravity", _) => format!("{AGY_MANIFEST}/darwin_{}.json", if cfg!(target_arch = "aarch64") { "arm64" } else { "amd64" }),
        _ => return None,
    };
    fetch_json(&url).await?.get("version")?.as_str().map(String::from)
}

/// Installed and newest versions of every installed CLI (checked in parallel).
pub async fn check_all() -> Vec<CliVersion> {
    let jobs = CLIS.iter().filter_map(|(id, bin)| crate::shell::which(bin).map(|b| (id.to_string(), b))).map(|(id, b)| async move {
        let (installed, latest) = tokio::join!(installed_version(&b), latest_version(&id));
        CliVersion { id, installed, latest }
    });
    futures_util::future::join_all(jobs).await
}

/// How a binary was installed, from where its real file lives.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Channel { Npm, Homebrew, Vendor }

pub fn channel(binary: &str) -> Channel {
    let real = std::fs::canonicalize(binary).map(|p| p.to_string_lossy().to_string()).unwrap_or_else(|_| binary.to_string());
    if real.contains("/node_modules/") { Channel::Npm }
    else if real.contains("/Cellar/") || real.contains("/Caskroom/") || real.starts_with("/opt/homebrew/") { Channel::Homebrew }
    else { Channel::Vendor }
}

/// The program and arguments that update this CLI in place, matching how it was installed.
pub fn update_command(id: &str, binary: &str) -> Option<(String, Vec<String>)> {
    let s = |v: &[&str]| v.iter().map(|x| x.to_string()).collect::<Vec<_>>();
    let npm = |pkg: &str| crate::shell::which("npm").map(|n| (n, s(&["install", "-g", &format!("{pkg}@latest")])));
    let brew = |formula: &str| crate::shell::which("brew").map(|b| (b, s(&["upgrade", formula])));
    match (id, channel(binary)) {
        (_, Channel::Npm) => npm(npm_package(id)?),
        ("codex" | "gemini" | "opencode", Channel::Homebrew) => brew(match id { "codex" => "codex", "gemini" => "gemini-cli", _ => "opencode" }),
        // The native Claude Code, Antigravity and Grok Build installs update themselves.
        ("claude" | "antigravity" | "grok", _) => Some((binary.to_string(), s(&["update"]))),
        // `opencode upgrade` fails on some Macs; the official installer always replaces ~/.opencode/bin/opencode.
        ("opencode", Channel::Vendor) if Path::new(binary).starts_with(crate::paths::home().join(".opencode")) =>
            Some(("/bin/bash".into(), s(&["-c", "curl -fsSL https://opencode.ai/install | bash"]))),
        (_, _) => npm(npm_package(id)?),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_parse_and_compare() {
        assert_eq!(parse_version("codex-cli 0.160.0").as_deref(), Some("0.160.0"));
        assert_eq!(parse_version("2.1.332 (Claude Code)").as_deref(), Some("2.1.332"));
        assert_eq!(parse_version("1.18.31\n").as_deref(), Some("1.18.31"));
        assert_eq!(parse_version("no version"), None);
        assert!(newer("0.174.0", "0.160.0"));
        assert!(newer("1.19.6", "1.18.31"));
        assert!(newer("2.1.337", "2.1.332"));
        assert!(newer("1.10", "1.9.9"));
        assert!(!newer("1.5.25", "1.5.25"));
        assert!(!newer("1.5.24", "1.5.25"));
        let v = CliVersion { id: "opencode".into(), installed: Some("1.18.31".into()), latest: Some("1.19.6".into()) };
        assert!(v.update_available());
        assert!(!CliVersion { latest: None, ..v }.update_available());
    }

    #[test]
    fn update_commands_follow_the_install_channel() {
        let d = std::env::temp_dir().join(format!("tensile-cliup-{}", std::process::id()));
        let npm_bin = d.join("lib/node_modules/@openai/codex/bin/codex.js");
        std::fs::create_dir_all(npm_bin.parent().unwrap()).unwrap();
        std::fs::write(&npm_bin, "").unwrap();
        std::fs::create_dir_all(d.join("bin")).unwrap();
        let link = d.join("bin/codex");
        let _ = std::fs::remove_file(&link);
        std::os::unix::fs::symlink(&npm_bin, &link).unwrap();
        assert_eq!(channel(&link.to_string_lossy()), Channel::Npm);
        if crate::shell::which("npm").is_some() {
            let (_, args) = update_command("codex", &link.to_string_lossy()).unwrap();
            assert_eq!(args, ["install", "-g", "@openai/codex@latest"]);
        }
        let own = crate::paths::home().join(".opencode/bin/opencode").to_string_lossy().to_string();
        assert_eq!(update_command("opencode", &own).unwrap().0, "/bin/bash");
        assert_eq!(update_command("antigravity", "/Users/x/.local/bin/agy").unwrap().1, ["update"]);
        assert_eq!(update_command("claude", "/Users/x/.local/bin/claude").unwrap().1, ["update"]);
        let _ = std::fs::remove_dir_all(&d);
    }
}
