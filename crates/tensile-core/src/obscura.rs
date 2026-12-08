//! Obscura (Apache-2.0, https://github.com/h4ckf0r0day/obscura): a headless browser engine built for agents. It
//! runs JavaScript in V8 and speaks the Chrome DevTools Protocol, starts in milliseconds and uses a fraction of
//! Chrome's memory. When it is installed, the browser tool (tensile_browser.py, browser_exec) uses it instead of
//! Chrome; a visible window (Settings > Show the browser) or the Chrome engine setting still uses Chrome.
//!
//! Installed from the project's GitHub release into `~/.tensile/tools/obscura/` (`obscura` and `obscura-worker`),
//! checked against the SHA-256 digest GitHub publishes for the archive.
use std::path::{Path, PathBuf};
use std::sync::Arc;

pub const REPO: &str = "h4ckf0r0day/obscura";
pub const HOMEPAGE: &str = "https://github.com/h4ckf0r0day/obscura";
const LATEST: &str = "https://api.github.com/repos/h4ckf0r0day/obscura/releases/latest";

pub fn dir() -> PathBuf { crate::paths::tools_dir().join("obscura") }

/// The obscura binary Tensile installed, or one on PATH.
pub fn binary() -> Option<String> {
    let own = dir().join("obscura");
    if is_exec(&own) { return Some(own.to_string_lossy().to_string()); }
    crate::shell::which("obscura")
}

pub fn installed() -> bool { binary().is_some() }

fn is_exec(p: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    std::fs::metadata(p).map(|m| m.is_file() && m.permissions().mode() & 0o111 != 0).unwrap_or(false)
}

/// The release archive for this Mac: the standard build (rendering, so screenshots work; no stealth transport).
pub fn asset_name() -> String {
    let arch = if cfg!(target_arch = "aarch64") { "aarch64" } else { "x86_64" };
    format!("obscura-{arch}-macos.tar.gz")
}

/// (download URL, size, sha256 hex, version tag) of this Mac's archive in a GitHub release JSON.
pub fn pick_asset(release: &serde_json::Value) -> Result<(String, u64, String, String), String> {
    let tag = release.get("tag_name").and_then(|t| t.as_str()).unwrap_or("").to_string();
    let want = asset_name();
    let assets = release.get("assets").and_then(|a| a.as_array()).cloned().unwrap_or_default();
    let a = assets.iter().find(|a| a.get("name").and_then(|n| n.as_str()) == Some(want.as_str()))
        .ok_or_else(|| format!("The latest Obscura release ({tag}) has no {want}."))?;
    let url = a.get("browser_download_url").and_then(|u| u.as_str()).unwrap_or("").to_string();
    let size = a.get("size").and_then(|s| s.as_u64()).unwrap_or(0);
    let digest = a.get("digest").and_then(|d| d.as_str()).unwrap_or("");
    let sha = digest.strip_prefix("sha256:").unwrap_or("").to_lowercase();
    if url.is_empty() { return Err(format!("{want} has no download link.")); }
    if sha.len() != 64 { return Err(format!("GitHub published no SHA-256 for {want}, so it can't be verified.")); }
    Ok((url, size, sha, tag))
}

/// The installed version ("obscura 0.2.8" -> "0.2.8").
pub async fn version() -> Option<String> {
    let b = binary()?;
    let r = crate::shell::capture(&b, &["--version"], None, 15.0).await;
    r.succeeded().then(|| r.stdout.trim().trim_start_matches("obscura").trim().to_string()).filter(|v| !v.is_empty())
}

async fn curl(args: &[&str], timeout: f64) -> Result<crate::shell::ProcessResult, String> {
    let args: Vec<String> = args.iter().map(|s| s.to_string()).collect();
    let r = crate::shell::run("/usr/bin/curl", &args, crate::shell::RunOptions { timeout_secs: Some(timeout), ..Default::default() }, None, None).await;
    if r.succeeded() { Ok(r) } else { Err(r.launch_error.clone().unwrap_or_else(|| r.stderr_tail())) }
}

/// Downloads the latest release for this Mac, verifies it and installs it (replacing an earlier install).
pub async fn install(log: Arc<dyn Fn(&str) + Send + Sync>) -> Result<String, String> {
    log(&format!("$ curl {LATEST}"));
    let r = curl(&["-fsSL", "--max-time", "30", "-H", "Accept: application/vnd.github+json", "-H", "User-Agent: TensileStudio", LATEST], 40.0).await
        .map_err(|e| format!("Couldn't reach GitHub: {e}"))?;
    let release: serde_json::Value = serde_json::from_str(&r.stdout).map_err(|e| format!("GitHub's reply wasn't JSON: {e}"))?;
    let (url, size, sha, tag) = pick_asset(&release)?;
    let tmp = crate::paths::cache_dir().join(format!("obscura-download-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp);
    std::fs::create_dir_all(&tmp).map_err(|e| e.to_string())?;
    let archive = tmp.join(asset_name());
    log(&format!("$ curl -L {url}  ({:.0} MB)", size as f64 / 1e6));
    let res = async {
        curl(&["-fsSL", "--max-time", "900", "-o", &archive.to_string_lossy(), &url], 960.0).await.map_err(|e| format!("Download failed: {e}"))?;
        let got = crate::updates::sha256(&archive)?;
        if got != sha { return Err(format!("The download's checksum doesn't match ({}… instead of {}…).", &got[..12], &sha[..12])); }
        log("checksum ok");
        let unpack = tmp.join("unpacked");
        std::fs::create_dir_all(&unpack).map_err(|e| e.to_string())?;
        log("$ tar -xzf");
        let t = crate::shell::run("/usr/bin/tar", &["-xzf".into(), archive.to_string_lossy().to_string(), "-C".into(), unpack.to_string_lossy().to_string()],
            crate::shell::RunOptions { timeout_secs: Some(300.0), ..Default::default() }, None, None).await;
        if !t.succeeded() { return Err(format!("Unpacking failed: {}", t.stderr_tail())); }
        let found = walkdir::WalkDir::new(&unpack).into_iter().flatten().find(|e| e.file_name() == "obscura" && e.file_type().is_file())
            .map(|e| e.path().to_path_buf()).ok_or("The archive has no obscura binary.")?;
        let src_dir = found.parent().unwrap_or(&unpack).to_path_buf();
        let fresh = dir().with_file_name(".obscura.installing");
        let _ = std::fs::remove_dir_all(&fresh);
        std::fs::create_dir_all(&fresh).map_err(|e| e.to_string())?;
        for name in ["obscura", "obscura-worker"] {
            let s = src_dir.join(name);
            if s.is_file() {
                std::fs::copy(&s, fresh.join(name)).map_err(|e| e.to_string())?;
                use std::os::unix::fs::PermissionsExt;
                let _ = std::fs::set_permissions(fresh.join(name), std::fs::Permissions::from_mode(0o755));
            }
        }
        // Downloaded by curl, so macOS doesn't quarantine it; clear the flag anyway in case.
        let _ = std::process::Command::new("/usr/bin/xattr").args(["-dr", "com.apple.quarantine"]).arg(&fresh).status();
        let check = crate::shell::capture(&fresh.join("obscura").to_string_lossy(), &["--version"], None, 30.0).await;
        if !check.succeeded() { return Err(format!("The new obscura doesn't run: {}", check.stderr_tail())); }
        let _ = std::fs::remove_dir_all(dir());
        std::fs::rename(&fresh, dir()).map_err(|e| e.to_string())?;
        Ok(check.stdout.trim().to_string())
    }.await;
    let _ = std::fs::remove_dir_all(&tmp);
    let v = res?;
    log(&format!("Installed {v} into {}", crate::shell::tilde(&dir().to_string_lossy())));
    Ok(format!("Obscura {} installed ({v}). Agents now browse with it instead of Chrome.", tag.trim_start_matches('v')))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn picks_this_macs_archive_and_its_digest() {
        let arch = if cfg!(target_arch = "aarch64") { "aarch64" } else { "x86_64" };
        let other = if arch == "aarch64" { "x86_64" } else { "aarch64" };
        let sha = "399c1359e164a15818af3fc7b4d6831b2ad1ee9b43151e60f30881db96b03736";
        let rel = json!({"tag_name": "v0.2.8", "assets": [
            {"name": format!("obscura-{other}-macos.tar.gz"), "browser_download_url": "https://x/other", "size": 1, "digest": format!("sha256:{sha}")},
            {"name": format!("obscura-{arch}-macos-stealth.tar.gz"), "browser_download_url": "https://x/stealth", "size": 2, "digest": format!("sha256:{sha}")},
            {"name": format!("obscura-{arch}-macos.tar.gz"), "browser_download_url": "https://x/mine", "size": 67900088, "digest": format!("sha256:{}", sha.to_uppercase())},
        ]});
        let (url, size, got, tag) = pick_asset(&rel).unwrap();
        assert_eq!((url.as_str(), size, got.as_str(), tag.as_str()), ("https://x/mine", 67900088, sha, "v0.2.8"));
        let unsigned = json!({"tag_name": "v1", "assets": [{"name": asset_name(), "browser_download_url": "https://x", "size": 1}]});
        assert!(pick_asset(&unsigned).unwrap_err().contains("SHA-256"));
        assert!(pick_asset(&json!({"tag_name": "v1", "assets": []})).unwrap_err().contains("has no"));
    }
}
