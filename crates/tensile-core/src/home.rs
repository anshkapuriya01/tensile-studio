//! Seeds ~/.tensile: copies bundled skills never seeded before (manifest), installs/refreshes tool scripts in
//! bin/, seeds memory. Safe to call often (runs once per process).
//!
//! Layout (TensileHome.swift):
//!   skills/    every skill, seeded from the bundle on first launch, then owned by the user and the agents
//!   memories/  MEMORY.md and USER.md, injected into every prompt
//!   bin/       the tool scripts (refreshed from the bundle every launch)
//!   tools/     optional helpers such as CuaDriver.app
//!   browser/   Chrome profile for the browser tool
//!   cache/     screenshots and scratch files
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

static PREPARED: parking_lot::Mutex<bool> = parking_lot::Mutex::new(false);

pub fn prepare() {
    let mut done = PREPARED.lock();
    if *done { return; }
    *done = true;
    let _ = std::fs::create_dir_all(crate::paths::scratch_dir());
    seed_skills();
    install_scripts();
    crate::memory::seed_defaults();
    // Isolated runs (TENSILE_HOME set: tests, sandboxes) never touch the real Application Support folder.
    if std::env::var("TENSILE_HOME").map(|v| v.is_empty()).unwrap_or(true) { remove_old_skill_folders(); }
}

/// Tool script names (installed in ~/.tensile/bin).
pub const WEB: &str = "tensile_web.py";
pub const BROWSER: &str = "tensile_browser.py";
pub const COMPUTER: &str = "tensile_computer.py";
pub const IMAGE: &str = "tensile_image.py";
pub const PERMISSIONS: &str = "tensile_permissions.py";
/// Claude Code's permission prompt (an MCP server; `--permission-prompt-tool mcp__tensile__approve`).
pub const APPROVE: &str = "tensile_approve.py";
/// Runs a command outside an agent's sandbox once the user allows it (the other agent CLIs).
pub const RUN: &str = "tensile_run.py";
/// Lists and runs connector tools for agent CLIs that take no MCP server for one run.
pub const MCP: &str = "tensile_mcp.py";
pub const MARKITDOWN: &str = crate::markdown::SCRIPT;
pub const ALL_SCRIPTS: [&str; 9] = [WEB, BROWSER, COMPUTER, IMAGE, PERMISSIONS, APPROVE, RUN, MCP, MARKITDOWN];

fn manifest_file() -> PathBuf { crate::paths::skills_dir().join(".bundled_manifest") }
fn hashes_file() -> PathBuf { crate::paths::skills_dir().join(".bundled_hashes") }

/// A stable fingerprint of a skill folder's files (names and bytes; Finder and Python caches ignored).
pub fn skill_fingerprint(dir: &Path) -> u64 {
    let mut files: Vec<PathBuf> = walkdir::WalkDir::new(dir).follow_links(false).into_iter().flatten()
        .filter(|e| e.file_type().is_file())
        .filter(|e| { let n = e.file_name().to_string_lossy(); n != ".DS_Store" && !n.ends_with(".pyc") })
        .filter(|e| !e.path().components().any(|c| c.as_os_str() == "__pycache__"))
        .map(|e| e.path().to_path_buf()).collect();
    files.sort();
    let mut buf: Vec<u8> = Vec::new();
    for f in files {
        let rel = f.strip_prefix(dir).unwrap_or(&f).to_string_lossy().to_string();
        buf.extend_from_slice(rel.as_bytes());
        buf.push(0);
        buf.extend_from_slice(&std::fs::read(&f).unwrap_or_default());
        buf.push(0);
    }
    crate::text::fnv1a64(&buf)
}

/// `rel<TAB>hash` lines (several lines per skill are allowed).
fn read_hashes(p: &Path) -> std::collections::BTreeMap<String, BTreeSet<u64>> {
    let mut out: std::collections::BTreeMap<String, BTreeSet<u64>> = Default::default();
    for l in std::fs::read_to_string(p).unwrap_or_default().lines() {
        if let Some((rel, h)) = l.split_once('\t') {
            if let Ok(h) = u64::from_str_radix(h.trim(), 16) { out.entry(rel.trim().to_string()).or_default().insert(h); }
        }
    }
    out
}

/// Replaces `target` with a copy of `src` without ever leaving a half-copied skill in place.
fn replace_dir(src: &Path, target: &Path) -> std::io::Result<()> {
    let name = target.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
    let fresh = target.with_file_name(format!(".{name}.updating"));
    let old = target.with_file_name(format!(".{name}.old"));
    let _ = std::fs::remove_dir_all(&fresh);
    let _ = std::fs::remove_dir_all(&old);
    copy_dir(src, &fresh)?;
    std::fs::rename(target, &old)?;
    if let Err(e) = std::fs::rename(&fresh, target) { let _ = std::fs::rename(&old, target); return Err(e); }
    let _ = std::fs::remove_dir_all(&old);
    Ok(())
}

/// Names (relative paths) of bundled skills already copied into skills/, so a skill the user deleted is not copied back.
pub fn bundled_manifest() -> BTreeSet<String> {
    std::fs::read_to_string(manifest_file()).unwrap_or_default().lines().map(|l| l.trim().to_string()).filter(|l| !l.is_empty()).collect()
}

/// Recursive copy; symlinks are copied as links (never followed).
pub(crate) fn copy_dir(src: &Path, dst: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(dst)?;
    for e in std::fs::read_dir(src)? {
        let e = e?;
        let ft = e.file_type()?;
        let to = dst.join(e.file_name());
        if ft.is_dir() { copy_dir(&e.path(), &to)?; }
        else if ft.is_symlink() {
            let target = std::fs::read_link(e.path())?;
            let _ = std::os::unix::fs::symlink(target, &to);
        } else { std::fs::copy(e.path(), &to)?; }
    }
    Ok(())
}

/// Copies every bundled skill that has never been seeded, and brings seeded copies up to date when a new version of
/// Tensile ships a changed skill. A copy is only replaced while it is still exactly what Tensile put there (its
/// fingerprint matches the recorded one, or a known earlier bundled version); skills the user or an agent edited, and
/// skills the user deleted, are left alone.
fn seed_skills() {
    let Some(bundle) = crate::paths::resource("Skills") else { return };
    let mut manifest = bundled_manifest();
    let mut recorded = read_hashes(&hashes_file());
    let previous = read_hashes(&bundle.join(".previous_hashes"));
    let skills = crate::paths::skills_dir();
    let bundle_s = bundle.to_string_lossy().to_string();
    for folder in crate::skills::top_level_skill_folders(&bundle, 4) {
        let rel = crate::paths::relative(&folder.to_string_lossy(), &bundle_s);
        let target = skills.join(&rel);
        let bundled = skill_fingerprint(&folder);
        if !manifest.contains(&rel) {
            if !target.exists() {
                if let Some(p) = target.parent() { let _ = std::fs::create_dir_all(p); }
                if copy_dir(&folder, &target).is_ok() { recorded.insert(rel.clone(), [bundled].into()); }
            } else if skill_fingerprint(&target) == bundled {
                recorded.insert(rel.clone(), [bundled].into());
            }
            manifest.insert(rel);
            continue;
        }
        if !target.exists() { continue; } // deleted by the user: never copied back
        let current = skill_fingerprint(&target);
        if current == bundled { recorded.insert(rel.clone(), [bundled].into()); continue; }
        let pristine = recorded.get(&rel).is_some_and(|h| h.contains(&current)) || previous.get(&rel).is_some_and(|h| h.contains(&current));
        if pristine && replace_dir(&folder, &target).is_ok() { recorded.insert(rel.clone(), [bundled].into()); }
    }
    retire_skills(&skills, &mut manifest, &mut recorded);
    // Category descriptions next to the skills.
    if let Ok(items) = std::fs::read_dir(&bundle) {
        for d in items.flatten() {
            let desc = d.path().join("DESCRIPTION.md");
            let target_dir = skills.join(d.file_name());
            let target = target_dir.join("DESCRIPTION.md");
            if desc.exists() && !target.exists() && target_dir.exists() { let _ = std::fs::copy(&desc, &target); }
        }
    }
    let text = manifest.into_iter().collect::<Vec<_>>().join("\n");
    let tmp = manifest_file().with_extension("tmp");
    if std::fs::write(&tmp, text).is_ok() { let _ = std::fs::rename(&tmp, manifest_file()); }
    let lines: Vec<String> = recorded.iter().flat_map(|(rel, hs)| hs.iter().map(move |h| format!("{rel}\t{h:016x}"))).collect();
    let tmp = hashes_file().with_extension("tmp");
    if std::fs::write(&tmp, lines.join("\n")).is_ok() { let _ = std::fs::rename(&tmp, hashes_file()); }
}

/// Skills an earlier version shipped and this one no longer does (they were written for one person: his clients,
/// outreach and posts). A copy that is still exactly what Tensile put there is deleted; one the user or an
/// agent changed is kept and becomes the user's own (dropped from the manifest, so it shows as installed, not core).
pub const RETIRED_SKILLS: [&str; 4] = [
    "productivity/client-outreach-challenge", "social-media/x-post-drafting", "software-development/client-site-edits",
    "creative/branded-greeting-cards",
];

fn retire_skills(skills: &Path, manifest: &mut BTreeSet<String>, recorded: &mut std::collections::BTreeMap<String, BTreeSet<u64>>) {
    for rel in RETIRED_SKILLS {
        if !manifest.remove(rel) { continue; } // never seeded here, or already the user's own
        let hashes = recorded.remove(rel).unwrap_or_default();
        let target = skills.join(rel);
        if target.is_dir() && hashes.contains(&skill_fingerprint(&target)) { let _ = std::fs::remove_dir_all(&target); }
    }
}

/// The tool scripts are refreshed from the bundle on every launch (they are code, not knowledge).
fn install_scripts() {
    use std::os::unix::fs::PermissionsExt;
    let Some(scripts) = crate::paths::resource("Scripts") else { return };
    let bin = crate::paths::bin_dir();
    for name in ALL_SCRIPTS {
        let Ok(data) = std::fs::read(scripts.join(name)) else { continue };
        let dst = bin.join(name);
        if std::fs::read(&dst).ok().as_deref() != Some(&data[..]) {
            let tmp = bin.join(format!(".{name}.tmp"));
            if std::fs::write(&tmp, &data).is_ok() { let _ = std::fs::rename(&tmp, &dst); }
        }
        let _ = std::fs::set_permissions(&dst, std::fs::Permissions::from_mode(0o755));
    }
}

/// Skills from earlier versions (Application Support/TensileStudio/Skills and Imports) were replaced by the bundled set.
fn remove_old_skill_folders() {
    for name in ["Skills", "Imports"] {
        let old = crate::paths::app_support().join(name);
        if old.exists() { let _ = std::fs::remove_dir_all(old); }
    }
}

pub fn script_path(name: &str) -> PathBuf { crate::paths::bin_dir().join(name) }

/// The Python interpreter for the scripts (they need only the standard library).
pub fn python() -> String {
    if crate::paths::is_executable("/usr/bin/python3") { return "/usr/bin/python3".into(); }
    crate::paths::which("python3").unwrap_or_else(|| "/usr/bin/python3".into())
}

/// Where the desktop driver lives, if installed.
pub fn cua_driver() -> Option<String> {
    let tools = crate::paths::tensile_root().join("tools/CuaDriver.app/Contents/MacOS/cua-driver").to_string_lossy().to_string();
    [crate::paths::which("cua-driver"), Some(tools), Some("/Applications/CuaDriver.app/Contents/MacOS/cua-driver".into())]
        .into_iter().flatten().find(|p| crate::paths::is_executable(p))
}

/// A Chromium browser for the browser tool, if installed.
pub fn browser_app() -> Option<String> {
    ["/Applications/Google Chrome.app/Contents/MacOS/Google Chrome", "/Applications/Chromium.app/Contents/MacOS/Chromium",
     "/Applications/Brave Browser.app/Contents/MacOS/Brave Browser", "/Applications/Microsoft Edge.app/Contents/MacOS/Microsoft Edge"]
        .into_iter().find(|p| crate::paths::is_executable(p)).map(String::from)
}

/// Folders under ~/.tensile agents may write (skills, memories, cache, browser).
pub fn agent_writable() -> Vec<PathBuf> {
    vec![crate::paths::skills_dir(), crate::paths::memories_dir(), crate::paths::cache_dir(), crate::paths::tensile_root().join("browser")]
}

/// Folders no agent tool may write in any mode (permissions, bin, tools).
pub fn protected() -> Vec<PathBuf> {
    let r = crate::paths::tensile_root();
    ["permissions", "bin", "tools"].iter().map(|n| r.join(n)).collect()
}

/// True when `p` (symlinks resolved) is inside one of the protected folders.
pub fn is_protected(p: &Path) -> bool {
    protected().iter().any(|d| crate::file_blocks::is_inside(p, d))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn prepare_seeds_skills_scripts_and_memory() {
        let h = crate::paths::testenv::home();
        prepare();
        for s in ALL_SCRIPTS {
            let p = script_path(s);
            assert!(p.is_file(), "{s}");
            assert!(crate::paths::is_executable(p.to_str().unwrap()));
        }
        assert!(h.join("skills/.bundled_manifest").is_file());
        assert!(bundled_manifest().len() >= 80, "{}", bundled_manifest().len());
        assert!(h.join("memories/MEMORY.md").is_file());
        assert!(protected().contains(&h.join("permissions")));
        assert!(is_protected(&h.join("bin/tensile_permissions.py")));
        assert!(is_protected(&h.join("permissions/answers/x.json")));
        assert!(!is_protected(&h.join("skills/x/SKILL.md")));
        assert!(agent_writable().contains(&h.join("browser")));
        // Retired skills: an untouched copy is removed, an edited one stays and is no longer core.
        let skills = crate::paths::skills_dir();
        let (gone, edited) = (skills.join(RETIRED_SKILLS[0]), skills.join(RETIRED_SKILLS[1]));
        for d in [&gone, &edited] { std::fs::create_dir_all(d).unwrap(); std::fs::write(d.join("SKILL.md"), "---\nname: x\n---\n").unwrap(); }
        let mut manifest: BTreeSet<String> = [RETIRED_SKILLS[0].to_string(), RETIRED_SKILLS[1].to_string()].into();
        let mut recorded: std::collections::BTreeMap<String, BTreeSet<u64>> = Default::default();
        recorded.insert(RETIRED_SKILLS[0].into(), [skill_fingerprint(&gone)].into());
        recorded.insert(RETIRED_SKILLS[1].into(), [skill_fingerprint(&edited)].into());
        std::fs::write(edited.join("SKILL.md"), "---\nname: x\n---\nmy notes\n").unwrap();
        retire_skills(&skills, &mut manifest, &mut recorded);
        assert!(!gone.exists(), "an untouched retired skill is removed");
        assert!(edited.join("SKILL.md").is_file(), "an edited retired skill is kept");
        assert!(manifest.is_empty() && recorded.is_empty());
        for r in RETIRED_SKILLS { assert!(crate::paths::resource("Skills").unwrap().join(r).symlink_metadata().is_err(), "{r} is no longer bundled"); }
        // A skill deleted by the user is not copied back on the next seed.
        let first = crate::skills::top_level_skill_folders(&crate::paths::skills_dir(), 4);
        assert!(!first.is_empty());
        assert!(python().ends_with("python3"));
    }
}
