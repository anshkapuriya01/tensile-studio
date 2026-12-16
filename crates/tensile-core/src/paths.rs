//! Where things live. Same locations as the Swift app so both share data.
use std::path::{Path, PathBuf};

/// The user's home folder.
pub fn home() -> PathBuf {
    if let Some(h) = std::env::var_os("HOME").filter(|h| !h.is_empty()) {
        return PathBuf::from(h);
    }
    PathBuf::from("/Users").join(std::env::var("USER").unwrap_or_default())
}

/// `$TENSILE_HOME` or `~/.tensile` (skills/, memories/, bin/, tools/, browser/, cache/, permissions/).
pub fn tensile_root() -> PathBuf {
    match std::env::var("TENSILE_HOME") {
        Ok(o) if !o.is_empty() => PathBuf::from(o),
        _ => home().join(".tensile"),
    }
}

/// A subfolder of the Tensile root, created if missing.
pub fn tensile_dir(name: &str) -> PathBuf {
    let u = tensile_root().join(name);
    let _ = std::fs::create_dir_all(&u);
    u
}
pub fn skills_dir() -> PathBuf { tensile_dir("skills") }
pub fn memories_dir() -> PathBuf { tensile_dir("memories") }
pub fn bin_dir() -> PathBuf { tensile_dir("bin") }
pub fn tools_dir() -> PathBuf { tensile_dir("tools") }
pub fn cache_dir() -> PathBuf { tensile_dir("cache") }
pub fn scratch_dir() -> PathBuf { cache_dir().join("scratch") }

/// `$TENSILE_APP_SUPPORT` or `~/Library/Application Support/TensileStudio` (settings.json). The override exists so
/// testing against a second Tensile Cloud server never touches the real settings file — same idea as `TENSILE_HOME`.
pub fn app_support() -> PathBuf {
    let u = match std::env::var("TENSILE_APP_SUPPORT") {
        Ok(o) if !o.is_empty() => PathBuf::from(o),
        _ => home().join("Library/Application Support/TensileStudio"),
    };
    let _ = std::fs::create_dir_all(&u);
    u
}
pub fn settings_file() -> PathBuf { app_support().join("settings.json") }

/// Bundled resources (Skills/, Scripts/, Fonts/): `$TENSILE_RESOURCES`, `<exe>/../Resources/resources` inside the
/// .app, or the repo's `resources/` folder in development.
pub fn resources_dir() -> Option<PathBuf> {
    let ok = |p: &Path| p.join("Scripts").is_dir() || p.join("Skills").is_dir();
    if let Ok(r) = std::env::var("TENSILE_RESOURCES") {
        if !r.is_empty() && ok(Path::new(&r)) { return Some(PathBuf::from(r)); }
    }
    if let Ok(exe) = std::env::current_exe() {
        let exe = std::fs::canonicalize(&exe).unwrap_or(exe);
        if let Some(dir) = exe.parent() {
            let mut candidates = vec![dir.join("../Resources/resources"), dir.join("../Resources"), dir.join("resources")];
            // target/{debug,release}[/deps]/<exe> -> <repo>/resources
            for up in dir.ancestors().skip(1).take(4) { candidates.push(up.join("resources")); }
            for c in candidates {
                if ok(&c) { return Some(std::fs::canonicalize(&c).unwrap_or(c)); }
            }
        }
    }
    let dev = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../resources");
    if ok(&dev) { return Some(std::fs::canonicalize(&dev).unwrap_or(dev)); }
    None
}

/// `<workspace>/.tensile`.
pub fn workspace_tensile_dir(ws: &Path) -> PathBuf { ws.join(".tensile") }

/// A file inside the bundled resources, if it exists (ResourceLocator.url).
pub fn resource(relative: &str) -> Option<PathBuf> {
    let u = resources_dir()?.join(relative);
    u.exists().then_some(u)
}

pub(crate) fn is_executable(p: &str) -> bool {
    use std::os::unix::fs::PermissionsExt;
    let p = Path::new(p);
    p.is_file() && p.metadata().map(|m| m.permissions().mode() & 0o111 != 0).unwrap_or(false)
}

/// Absolute path of an executable on PATH plus the usual install folders. A small self-contained version of
/// `shell::which` (no login-shell probe) so foundation code has no runtime dependency on the shell module.
pub(crate) fn which(name: &str) -> Option<String> {
    if name.starts_with('/') { return is_executable(name).then(|| name.to_string()); }
    let h = home().to_string_lossy().to_string();
    let mut dirs: Vec<String> = std::env::var("PATH").unwrap_or_default().split(':').filter(|s| !s.is_empty()).map(String::from).collect();
    dirs.extend([format!("{h}/.local/bin"), "/opt/homebrew/bin".into(), "/opt/homebrew/sbin".into(), "/usr/local/bin".into(),
                 format!("{h}/.bun/bin"), format!("{h}/.cargo/bin"), format!("{h}/.npm-global/bin"), format!("{h}/.volta/bin"),
                 format!("{h}/Library/pnpm"), "/usr/bin".into(), "/bin".into(), "/usr/sbin".into(), "/sbin".into()]);
    dirs.into_iter().map(|d| format!("{d}/{name}")).find(|p| is_executable(p))
}

/// `path` relative to `root` when inside it, else unchanged (WorkspaceScanner.relative).
pub(crate) fn relative(path: &str, root: &str) -> String {
    let prefix = format!("{}/", root.trim_end_matches('/'));
    path.strip_prefix(&prefix).map(String::from).unwrap_or_else(|| path.to_string())
}

/// Shared test environment: one temp TENSILE_HOME for the whole test process (env vars are process-wide and tests run
/// in parallel), and a lock for tests that change shared state under it.
#[cfg(test)]
pub(crate) mod testenv {
    use once_cell::sync::Lazy;
    use std::path::PathBuf;
    static HOME: Lazy<PathBuf> = Lazy::new(|| {
        let d = std::env::temp_dir().join(format!("tensile-rs-test-{}", uuid::Uuid::new_v4().simple()));
        std::fs::create_dir_all(&d).unwrap();
        let d = std::fs::canonicalize(&d).unwrap();
        std::env::set_var("TENSILE_HOME", &d);
        d
    });
    pub static LOCK: parking_lot::Mutex<()> = parking_lot::Mutex::new(());
    pub fn home() -> PathBuf { HOME.clone() }
    pub fn tmp(prefix: &str) -> PathBuf {
        home();
        let d = std::env::temp_dir().join(format!("{prefix}-{}", uuid::Uuid::new_v4().simple()));
        std::fs::create_dir_all(&d).unwrap();
        std::fs::canonicalize(&d).unwrap()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn tensile_home_override_and_layout() {
        let h = testenv::home();
        assert_eq!(tensile_root(), h);
        assert_eq!(skills_dir(), h.join("skills"));
        assert!(skills_dir().is_dir());
        assert_eq!(scratch_dir(), h.join("cache/scratch"));
        assert!(settings_file().ends_with("Library/Application Support/TensileStudio/settings.json"));
        let r = resources_dir().expect("resources");
        assert!(r.join("Scripts/tensile_permissions.py").is_file());
        assert_eq!(relative("/a/b/c", "/a"), "b/c");
        assert_eq!(relative("/ab/c", "/a"), "/ab/c");
        assert!(which("ls").is_some());
        assert!(which("definitely-not-a-binary-xyz").is_none());
    }
}
