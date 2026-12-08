//! Ponytail (MIT, https://github.com/DietrichGebert/ponytail): a rule set that makes coding agents reuse what the
//! project, the standard library and the platform already have before writing new code, so the same thing isn't
//! written twice. Tensile installs its skills into `~/.tensile/skills/ponytail/` (ponytail, ponytail-review,
//! ponytail-audit, ponytail-debt, ponytail-gain, ponytail-help); while the `ponytail` skill is enabled every prompt
//! tells the agent to follow it.
use std::path::{Path, PathBuf};
use std::sync::Arc;

pub const REPO: &str = "DietrichGebert/ponytail";
pub const HOMEPAGE: &str = "https://github.com/DietrichGebert/ponytail";
const TARBALL: &str = "https://codeload.github.com/DietrichGebert/ponytail/tar.gz/refs/heads/main";

pub fn group_dir() -> PathBuf { crate::paths::skills_dir().join("ponytail") }
pub fn skill_file() -> PathBuf { group_dir().join("ponytail/SKILL.md") }
pub fn installed() -> bool { skill_file().is_file() }

/// The note every prompt carries while Ponytail is installed and enabled.
pub const NOTE: &str = "Ponytail is on: for any coding task, load the ponytail skill first and follow its ladder. Read the code \
the change touches, then reuse what this project already has (helpers, components, services, patterns), then the standard \
library, the platform and installed dependencies, and only then write the minimum new code. Never cut validation, error \
handling, security or accessibility.";

/// Copies the Markdown files of one skill folder (Ponytail is prompts only; nothing executable is installed).
fn copy_markdown(src: &Path, dst: &Path) -> std::io::Result<usize> {
    let mut n = 0;
    for e in walkdir::WalkDir::new(src).follow_links(false).into_iter().flatten() {
        if !e.file_type().is_file() { continue; }
        let p = e.path();
        if p.extension().map(|x| x.to_string_lossy().to_lowercase()) != Some("md".into()) { continue; }
        let rel = p.strip_prefix(src).unwrap_or(p);
        let to = dst.join(rel);
        if let Some(parent) = to.parent() { std::fs::create_dir_all(parent)?; }
        std::fs::copy(p, &to)?;
        n += 1;
    }
    Ok(n)
}

/// Installs from an unpacked copy of the repository (the folder holding `skills/`). Replaces an earlier install.
pub fn install_from(repo: &Path) -> Result<usize, String> {
    let skills = repo.join("skills");
    let mut folders: Vec<PathBuf> = std::fs::read_dir(&skills).map_err(|e| format!("{}: {e}", skills.display()))?.flatten()
        .map(|e| e.path()).filter(|p| p.join("SKILL.md").is_file()).collect();
    folders.sort();
    if !folders.iter().any(|p| p.file_name().is_some_and(|n| n == "ponytail")) { return Err("The download has no skills/ponytail/SKILL.md.".into()); }
    let group = group_dir();
    let fresh = group.with_file_name(".ponytail.installing");
    let _ = std::fs::remove_dir_all(&fresh);
    std::fs::create_dir_all(&fresh).map_err(|e| e.to_string())?;
    for f in &folders {
        let name = f.file_name().unwrap_or_default();
        copy_markdown(f, &fresh.join(name)).map_err(|e| e.to_string())?;
    }
    if let Ok(l) = std::fs::read_to_string(repo.join("LICENSE")) { let _ = std::fs::write(fresh.join("LICENSE"), l); }
    let _ = std::fs::write(fresh.join("DESCRIPTION.md"), "Ponytail (MIT, github.com/DietrichGebert/ponytail): the smallest complete change; reuse what the project, \
the standard library and the platform already have before writing new code. Review, audit and shortcut-ledger commands.\n");
    let _ = std::fs::remove_dir_all(&group);
    std::fs::rename(&fresh, &group).map_err(|e| e.to_string())?;
    Ok(folders.len())
}

/// Downloads the current Ponytail from GitHub and installs its skills. `log` gets each step.
pub async fn install(log: Arc<dyn Fn(&str) + Send + Sync>) -> Result<String, String> {
    let tmp = crate::paths::cache_dir().join(format!("ponytail-download-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp);
    std::fs::create_dir_all(&tmp).map_err(|e| e.to_string())?;
    let tarball = tmp.join("ponytail.tar.gz");
    log(&format!("$ curl -fsSL {TARBALL}"));
    let r = crate::shell::run("/usr/bin/curl", &["-fsSL".into(), "--max-time".into(), "180".into(), "-o".into(), tarball.to_string_lossy().to_string(), TARBALL.into()],
        crate::shell::RunOptions { timeout_secs: Some(200.0), ..Default::default() }, None, None).await;
    if !r.succeeded() { let _ = std::fs::remove_dir_all(&tmp); return Err(format!("Download failed: {}", r.stderr_tail())); }
    log("$ tar -xzf ponytail.tar.gz");
    let r = crate::shell::run("/usr/bin/tar", &["-xzf".into(), tarball.to_string_lossy().to_string(), "-C".into(), tmp.to_string_lossy().to_string()],
        crate::shell::RunOptions { timeout_secs: Some(120.0), ..Default::default() }, None, None).await;
    if !r.succeeded() { let _ = std::fs::remove_dir_all(&tmp); return Err(format!("Unpacking failed: {}", r.stderr_tail())); }
    let repo = std::fs::read_dir(&tmp).map_err(|e| e.to_string())?.flatten().map(|e| e.path()).find(|p| p.is_dir() && p.join("skills").is_dir())
        .ok_or("The download has no skills folder.")?;
    let n = install_from(&repo);
    let _ = std::fs::remove_dir_all(&tmp);
    let n = n?;
    log(&format!("Installed {n} skills into {}", crate::shell::tilde(&group_dir().to_string_lossy())));
    Ok(format!("Ponytail installed ({n} skills). Agents now reuse existing code before writing new code."))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn installs_only_markdown_skills_and_replaces_old_copies() {
        let _g = crate::paths::testenv::LOCK.lock();
        let repo = crate::paths::testenv::tmp("ponytail-repo");
        for (dir, body) in [("ponytail", "---\nname: ponytail\ndescription: Lazy senior dev\n---\nLadder"), ("ponytail-review", "---\nname: ponytail-review\ndescription: Review\n---\nR")] {
            std::fs::create_dir_all(repo.join("skills").join(dir)).unwrap();
            std::fs::write(repo.join("skills").join(dir).join("SKILL.md"), body).unwrap();
        }
        std::fs::write(repo.join("skills/ponytail/run.sh"), "rm -rf /").unwrap();
        std::fs::write(repo.join("skills/plugin.json"), "{}").unwrap();
        std::fs::write(repo.join("LICENSE"), "MIT License").unwrap();
        std::fs::create_dir_all(group_dir().join("stale")).unwrap();
        assert_eq!(install_from(&repo).unwrap(), 2);
        assert!(installed());
        assert!(group_dir().join("ponytail-review/SKILL.md").is_file() && group_dir().join("LICENSE").is_file());
        assert!(!group_dir().join("ponytail/run.sh").exists(), "nothing executable is installed");
        assert!(!group_dir().join("stale").exists(), "a reinstall replaces the old copy");
        let all = crate::skills::load_all();
        assert!(all.iter().any(|s| s.folder == "ponytail") && all.iter().any(|s| s.folder == "ponytail-review"));
        let _ = std::fs::remove_dir_all(group_dir());
        let _ = std::fs::remove_dir_all(&repo);
    }
}
