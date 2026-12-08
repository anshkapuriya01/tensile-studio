//! App updates from GitHub Releases. The app asks the releases API for the latest release of
//! `anshkapuriya01/tensile-studio`, compares versions, downloads the macOS zip, checks its SHA-256 against the
//! `.sha256` file published next to it, unpacks it with `ditto`, verifies the bundle (identifier, version, code
//! signature) and swaps it in place of the running app after the app quits, then reopens it.
//!
//! `TENSILE_UPDATE_FEED` overrides the feed URL (http(s) or file://, same JSON shape as GitHub's
//! `releases/latest`), for testing a release before publishing it.
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

pub const REPO: &str = "anshkapuriya01/tensile-studio";
pub const BUNDLE_ID: &str = "app.tensile.studio.rs";
pub const RELEASES_PAGE: &str = "https://github.com/anshkapuriya01/tensile-studio/releases";

fn feed_override() -> Option<String> { std::env::var("TENSILE_UPDATE_FEED").ok().filter(|v| !v.trim().is_empty()) }

pub fn feed_url() -> String { feed_override().unwrap_or_else(|| format!("https://api.github.com/repos/{REPO}/releases/latest")) }

/// Where a release's zip and checksum may come from. From the real feed: only this repository's release downloads on
/// github.com over HTTPS, so a tampered feed entry can't point the app at another server. A test feed
/// (TENSILE_UPDATE_FEED) may also use file:// and http://localhost.
pub fn asset_url_allowed(url: &str, test_feed: bool) -> bool {
    if url.chars().any(|c| c.is_control() || c.is_whitespace() || c == '\\') || url.contains("/../") || url.contains("/./") { return false; }
    let prefix = format!("https://github.com/{REPO}/releases/download/");
    if url.starts_with(&prefix) && url.len() > prefix.len() { return true; }
    test_feed && (url.starts_with("file:///") || url.starts_with("http://127.0.0.1:") || url.starts_with("http://localhost:") || url.starts_with("https://"))
}

pub fn current_version() -> &'static str { env!("CARGO_PKG_VERSION") }

#[derive(Clone, Debug, PartialEq)]
pub struct Release {
    pub version: String,
    pub tag: String,
    pub notes: String,
    pub published: Option<String>,
    pub page: String,
    pub zip_name: String,
    pub zip_url: String,
    pub zip_size: u64,
    pub sha256_url: Option<String>,
    /// A checksum written in the release notes (`SHA-256: <hex>`), used when no .sha256 asset exists.
    pub sha256_inline: Option<String>,
}

/// (major, minor, patch, pre-release) from "v2.1.0", "2.1", "2.1.0-beta.2".
pub fn parse_version(s: &str) -> Option<(u64, u64, u64, Option<String>)> {
    let s = s.trim().trim_start_matches(['v', 'V']);
    let (core, pre) = match s.split_once('-') { Some((c, p)) => (c, Some(p.to_string())), None => (s, None) };
    let core = core.split('+').next()?;
    let mut it = core.split('.');
    let major = it.next()?.parse().ok()?;
    let minor = it.next().map(|x| x.parse().ok()).unwrap_or(Some(0))?;
    let patch = it.next().map(|x| x.parse().ok()).unwrap_or(Some(0))?;
    if it.next().is_some() { return None; }
    Some((major, minor, patch, pre))
}

/// True when `candidate` is a later version than `current` (a release beats its own pre-releases).
pub fn is_newer(candidate: &str, current: &str) -> bool {
    let (Some(a), Some(b)) = (parse_version(candidate), parse_version(current)) else { return false };
    match (a.0, a.1, a.2).cmp(&(b.0, b.1, b.2)) {
        std::cmp::Ordering::Greater => true,
        std::cmp::Ordering::Less => false,
        std::cmp::Ordering::Equal => match (&a.3, &b.3) { (None, Some(_)) => true, (Some(x), Some(y)) => x > y, _ => false },
    }
}

fn arch_words() -> &'static [&'static str] { if cfg!(target_arch = "aarch64") { &["arm64", "aarch64", "universal"] } else { &["x86_64", "x64", "intel", "universal"] } }

/// Reads a GitHub release object.
pub fn parse_release(v: &Value) -> Result<Release, String> {
    if let Some(m) = v.get("message").and_then(|m| m.as_str()) { if v.get("tag_name").is_none() { return Err(m.to_string()); } }
    if v.get("draft").and_then(|d| d.as_bool()) == Some(true) { return Err("The latest release is a draft.".into()); }
    let tag = v.get("tag_name").and_then(|t| t.as_str()).ok_or("The release has no tag.")?.to_string();
    let version = tag.trim_start_matches(['v', 'V']).to_string();
    if parse_version(&version).is_none() { return Err(format!("Release tag {tag} is not a version number.")); }
    let assets = v.get("assets").and_then(|a| a.as_array()).cloned().unwrap_or_default();
    let name_of = |a: &Value| a.get("name").and_then(|n| n.as_str()).unwrap_or("").to_string();
    let url_of = |a: &Value| a.get("browser_download_url").and_then(|n| n.as_str()).unwrap_or("").to_string();
    let zips: Vec<&Value> = assets.iter().filter(|a| { let n = name_of(a).to_lowercase(); n.ends_with(".zip") && (n.contains("mac") || n.contains("darwin")) }).collect();
    let zip = zips.iter().find(|a| { let n = name_of(a).to_lowercase(); arch_words().iter().any(|w| n.contains(w)) })
        .or_else(|| zips.iter().find(|a| { let n = name_of(a).to_lowercase(); !["arm64", "aarch64", "x86_64", "x64", "intel"].iter().any(|w| n.contains(w)) }))
        .ok_or("The release has no macOS zip for this Mac.")?;
    let zip_name = name_of(zip);
    let sha = assets.iter().find(|a| { let n = name_of(a); n == format!("{zip_name}.sha256") || n == format!("{zip_name}.sha256sum") }).map(url_of).filter(|u| !u.is_empty());
    let notes = v.get("body").and_then(|b| b.as_str()).unwrap_or("").to_string();
    let inline = notes.lines().find_map(|l| {
        let low = l.to_lowercase();
        if !(low.contains("sha-256") || low.contains("sha256")) { return None; }
        l.split(|c: char| !c.is_ascii_hexdigit()).find(|w| w.len() == 64).map(|w| w.to_lowercase())
    });
    Ok(Release {
        version, tag, notes,
        published: v.get("published_at").and_then(|p| p.as_str()).map(String::from),
        page: v.get("html_url").and_then(|p| p.as_str()).map(String::from).unwrap_or_else(|| RELEASES_PAGE.into()),
        zip_url: url_of(zip), zip_size: zip.get("size").and_then(|s| s.as_u64()).unwrap_or(0), zip_name,
        sha256_url: sha, sha256_inline: inline,
    })
}

fn client() -> Result<reqwest::Client, String> {
    reqwest::Client::builder().user_agent(format!("TensileStudio/{}", current_version()))
        .connect_timeout(std::time::Duration::from_secs(15)).build().map_err(|e| e.to_string())
}

async fn fetch_text(url: &str) -> Result<String, String> {
    if let Some(p) = url.strip_prefix("file://") {
        if feed_override().is_none() { return Err("Local update files are only read from a test feed.".into()); }
        return std::fs::read_to_string(p).map_err(|e| format!("{p}: {e}"));
    }
    let r = client()?.get(url).header("Accept", "application/vnd.github+json").timeout(std::time::Duration::from_secs(30))
        .send().await.map_err(|e| format!("Could not reach the update server: {e}"))?;
    let status = r.status();
    let text = r.text().await.map_err(|e| e.to_string())?;
    if status.as_u16() == 404 { return Err("No release has been published yet.".into()); }
    if status.as_u16() == 403 && text.to_lowercase().contains("rate limit") { return Err("GitHub's rate limit was hit; Tensile will try again later.".into()); }
    if !status.is_success() { return Err(format!("The update server answered {status}.")); }
    Ok(text)
}

/// The latest release when it is newer than this app, else None.
pub async fn check() -> Result<Option<Release>, String> {
    let text = fetch_text(&feed_url()).await?;
    let v: Value = serde_json::from_str(&text).map_err(|e| format!("The update feed isn't valid JSON: {e}"))?;
    let rel = parse_release(&v)?;
    Ok(is_newer(&rel.version, current_version()).then_some(rel))
}

pub fn updates_dir() -> PathBuf { crate::paths::cache_dir().join("updates") }

/// SHA-256 of a file with macOS's `shasum`.
pub fn sha256(p: &Path) -> Result<String, String> {
    let out = Command::new("/usr/bin/shasum").args(["-a", "256"]).arg(p).stdin(Stdio::null()).output().map_err(|e| e.to_string())?;
    if !out.status.success() { return Err("shasum failed".into()); }
    String::from_utf8_lossy(&out.stdout).split_whitespace().next().map(|h| h.to_lowercase()).filter(|h| h.len() == 64).ok_or_else(|| "shasum gave no hash".into())
}

/// Downloads the release zip into the updates folder and verifies its checksum. `progress(done, total)`.
pub async fn download(rel: &Release, progress: impl Fn(u64, u64) + Send) -> Result<PathBuf, String> {
    use futures_util::StreamExt;
    use tokio::io::AsyncWriteExt;
    let test_feed = feed_override().is_some();
    if !is_newer(&rel.version, current_version()) { return Err(format!("Version {} isn't newer than this app ({}), so Tensile won't install it.", rel.version, current_version())); }
    for u in std::iter::once(&rel.zip_url).chain(rel.sha256_url.iter()) {
        if !asset_url_allowed(u, test_feed) { return Err("The release points somewhere other than Tensile's GitHub releases, so Tensile won't download it.".into()); }
    }
    let expected = match (&rel.sha256_url, &rel.sha256_inline) {
        (Some(u), _) => fetch_text(u).await?.split_whitespace().next().map(|h| h.to_lowercase()).filter(|h| h.len() == 64)
            .ok_or("The release's .sha256 file has no checksum.")?,
        (None, Some(h)) => h.clone(),
        (None, None) => return Err("The release publishes no SHA-256 checksum, so Tensile won't install it.".into()),
    };
    let dir = updates_dir();
    tokio::fs::create_dir_all(&dir).await.map_err(|e| e.to_string())?;
    let safe_name: String = rel.zip_name.chars().map(|c| if c.is_ascii_alphanumeric() || ".-_".contains(c) { c } else { '-' }).collect();
    let dest = dir.join(&safe_name);
    let part = dir.join(format!("{safe_name}.part"));
    if let Some(p) = rel.zip_url.strip_prefix("file://") {
        let total = std::fs::metadata(p).map(|m| m.len()).unwrap_or(0);
        tokio::fs::copy(p, &part).await.map_err(|e| format!("{p}: {e}"))?;
        progress(total, total);
    } else {
        let r = client()?.get(&rel.zip_url).send().await.map_err(|e| format!("Download failed: {e}"))?;
        if !r.status().is_success() { return Err(format!("Download failed: {}", r.status())); }
        let total = r.content_length().unwrap_or(rel.zip_size);
        let mut f = tokio::fs::File::create(&part).await.map_err(|e| e.to_string())?;
        let mut done = 0u64;
        let mut stream = r.bytes_stream();
        while let Some(chunk) = stream.next().await {
            let chunk = chunk.map_err(|e| format!("Download interrupted: {e}"))?;
            f.write_all(&chunk).await.map_err(|e| e.to_string())?;
            done += chunk.len() as u64;
            progress(done, total.max(done));
        }
        f.flush().await.map_err(|e| e.to_string())?;
    }
    let got = sha256(&part)?;
    if got != expected {
        let _ = std::fs::remove_file(&part);
        return Err(format!("The download's checksum doesn't match ({}… instead of {}…), so it was deleted.", &got[..12], &expected[..12]));
    }
    std::fs::rename(&part, &dest).map_err(|e| e.to_string())?;
    Ok(dest)
}

fn plist_value(app: &Path, key: &str) -> Option<String> {
    let out = Command::new("/usr/libexec/PlistBuddy").arg("-c").arg(format!("Print :{key}")).arg(app.join("Contents/Info.plist"))
        .stdin(Stdio::null()).stderr(Stdio::null()).output().ok()?;
    out.status.success().then(|| String::from_utf8_lossy(&out.stdout).trim().to_string())
}

/// Unpacks the zip and checks the app inside: one .app, Tensile's bundle identifier, the release's version and a valid
/// code signature. Returns the unpacked app.
pub fn stage(zip: &Path, rel: &Release) -> Result<PathBuf, String> {
    if !is_newer(&rel.version, current_version()) { return Err(format!("Version {} isn't newer than this app, so Tensile won't install it.", rel.version)); }
    let staging = updates_dir().join(format!("staged-{}", rel.version));
    let _ = std::fs::remove_dir_all(&staging);
    std::fs::create_dir_all(&staging).map_err(|e| e.to_string())?;
    let ok = Command::new("/usr/bin/ditto").args(["-x", "-k"]).arg(zip).arg(&staging).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null())
        .status().map(|s| s.success()).unwrap_or(false);
    if !ok { return Err("The update zip couldn't be unpacked.".into()); }
    let apps: Vec<PathBuf> = std::fs::read_dir(&staging).map_err(|e| e.to_string())?.flatten().map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| e == "app") && p.is_dir()).collect();
    let [app] = apps.as_slice() else { return Err(format!("The update zip should hold one app, it holds {}.", apps.len())) };
    let id = plist_value(app, "CFBundleIdentifier").unwrap_or_default();
    if id != BUNDLE_ID { return Err(format!("The update is a different app ({id}).")); }
    let v = plist_value(app, "CFBundleShortVersionString").unwrap_or_default();
    if v != rel.version { return Err(format!("The update says it is version {v}, the release is {}.", rel.version)); }
    let signed = Command::new("/usr/bin/codesign").args(["--verify", "--deep", "--strict"]).arg(app).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null())
        .status().map(|s| s.success()).unwrap_or(false);
    if !signed { return Err("The update's code signature doesn't verify.".into()); }
    let _ = Command::new("/usr/bin/xattr").args(["-dr", "com.apple.quarantine"]).arg(app).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status();
    Ok(app.clone())
}

/// The .app bundle this process runs from (None for `cargo run` builds).
pub fn running_app() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?.canonicalize().ok()?;
    exe.ancestors().find(|p| p.extension().is_some_and(|e| e == "app") && p.join("Contents/Info.plist").is_file()).map(|p| p.to_path_buf())
}

/// Why the running app can't replace itself, if it can't.
pub fn install_blocker() -> Option<String> {
    let Some(app) = running_app() else { return Some("This is a development build (not running from an .app), so it can't update itself.".into()) };
    let parent = app.parent()?;
    let probe = parent.join(format!(".tensile-update-probe-{}", std::process::id()));
    match std::fs::write(&probe, b"") {
        Ok(_) => { let _ = std::fs::remove_file(&probe); None }
        Err(_) => Some(format!("Tensile can't write to {}. Move the app to a folder you own (for example ~/Applications).", parent.display())),
    }
}

pub const INSTALL_SCRIPT: &str = r#"#!/bin/sh
# Waits for Tensile to quit, swaps the new app in, and reopens it. Args: pid target staged relaunch
pid="$1"; target="$2"; staged="$3"; relaunch="$4"
i=0
while kill -0 "$pid" 2>/dev/null; do
  sleep 0.2; i=$((i+1))
  if [ "$i" -gt 300 ]; then exit 1; fi
done
old="$target.previous-version"
rm -rf "$old"
if mv "$target" "$old"; then
  if mv "$staged" "$target"; then
    rm -rf "$old"
  else
    mv "$old" "$target"
  fi
fi
if [ "$relaunch" = "1" ]; then /usr/bin/open "$target"; fi
"#;

/// Starts the helper that replaces the app once this process exits (the caller quits right after). With
/// `relaunch` the new version opens by itself.
pub fn schedule_install(staged: &Path, relaunch: bool) -> Result<(), String> {
    use std::os::unix::process::CommandExt;
    if let Some(why) = install_blocker() { return Err(why); }
    let target = running_app().ok_or("not running from an app bundle")?;
    let script = updates_dir().join("install.sh");
    std::fs::create_dir_all(updates_dir()).map_err(|e| e.to_string())?;
    std::fs::write(&script, INSTALL_SCRIPT).map_err(|e| e.to_string())?;
    let log = std::fs::File::create(updates_dir().join("install.log")).map_err(|e| e.to_string())?;
    Command::new("/bin/sh").arg(&script).arg(std::process::id().to_string()).arg(&target).arg(staged).arg(if relaunch { "1" } else { "0" })
        .stdin(Stdio::null()).stdout(log.try_clone().map_err(|e| e.to_string())?).stderr(log)
        .process_group(0).spawn().map_err(|e| format!("Could not start the installer: {e}"))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn version_order() {
        assert_eq!(parse_version("v2.1.0"), Some((2, 1, 0, None)));
        assert_eq!(parse_version("2.1"), Some((2, 1, 0, None)));
        assert_eq!(parse_version("2.1.0-beta.2").unwrap().3.as_deref(), Some("beta.2"));
        assert!(parse_version("latest").is_none() && parse_version("1.2.3.4").is_none());
        assert!(is_newer("2.1.0", "2.0.0") && is_newer("v10.0.0", "9.9.9") && is_newer("2.0.1", "2.0.0"));
        assert!(!is_newer("2.0.0", "2.0.0") && !is_newer("1.9.0", "2.0.0"));
        assert!(is_newer("2.1.0", "2.1.0-beta.1"), "a release beats its pre-release");
        assert!(!is_newer("2.1.0-beta.1", "2.1.0"));
        assert!(!is_newer("garbage", "2.0.0"));
    }

    fn release_json(assets: Value) -> Value {
        json!({"tag_name": "v2.1.0", "name": "2.1.0", "draft": false, "prerelease": false, "body": "Faster.\n\nSHA-256: ABCDEF0123456789abcdef0123456789abcdef0123456789abcdef0123456789",
               "html_url": "https://github.com/x/y/releases/tag/v2.1.0", "published_at": "2026-12-06T10:00:00Z", "assets": assets})
    }

    #[test]
    fn picks_the_mac_zip_and_its_checksum() {
        let arch = if cfg!(target_arch = "aarch64") { "arm64" } else { "x86_64" };
        let other = if cfg!(target_arch = "aarch64") { "x86_64" } else { "arm64" };
        let v = release_json(json!([
            {"name": format!("Tensile-Studio-2.1.0-macos-{other}.zip"), "browser_download_url": "https://dl/other.zip", "size": 1},
            {"name": format!("Tensile-Studio-2.1.0-macos-{arch}.zip"), "browser_download_url": "https://dl/mine.zip", "size": 42},
            {"name": format!("Tensile-Studio-2.1.0-macos-{arch}.zip.sha256"), "browser_download_url": "https://dl/mine.zip.sha256", "size": 1},
        ]));
        let r = parse_release(&v).unwrap();
        assert_eq!((r.version.as_str(), r.zip_url.as_str(), r.zip_size), ("2.1.0", "https://dl/mine.zip", 42));
        assert_eq!(r.sha256_url.as_deref(), Some("https://dl/mine.zip.sha256"));
        assert_eq!(r.sha256_inline.as_deref(), Some("abcdef0123456789abcdef0123456789abcdef0123456789abcdef0123456789"));
        let none = release_json(json!([{"name": "notes.txt", "browser_download_url": "x"}]));
        assert!(parse_release(&none).unwrap_err().contains("no macOS zip"));
        assert_eq!(parse_release(&json!({"message": "Not Found"})).unwrap_err(), "Not Found");
        assert!(parse_release(&json!({"tag_name": "v3", "draft": true})).is_err());
    }

    /// The whole path against a local release: feed → download → checksum → unpack → bundle checks.
    #[tokio::test]
    async fn local_release_downloads_verifies_and_stages() {
        let _g = crate::paths::testenv::LOCK.lock();
        let root = crate::paths::testenv::tmp("upd");
        let app = root.join("build/Tensile Studio.app");
        std::fs::create_dir_all(app.join("Contents/MacOS")).unwrap();
        std::fs::write(app.join("Contents/MacOS/tensile-studio"), "#!/bin/sh\necho hi\n").unwrap();
        std::fs::write(app.join("Contents/Info.plist"), format!(r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict><key>CFBundleIdentifier</key><string>{BUNDLE_ID}</string><key>CFBundleShortVersionString</key><string>9.9.9</string>
<key>CFBundleExecutable</key><string>tensile-studio</string><key>CFBundlePackageType</key><string>APPL</string></dict></plist>"#)).unwrap();
        assert!(Command::new("/usr/bin/codesign").args(["--force", "--deep", "--sign", "-"]).arg(&app).status().unwrap().success());
        let zip = root.join("Tensile-Studio-9.9.9-macos-universal.zip");
        assert!(Command::new("/usr/bin/ditto").args(["-c", "-k", "--keepParent"]).arg(&app).arg(&zip).status().unwrap().success());
        let sum = sha256(&zip).unwrap();
        std::fs::write(root.join("sum.sha256"), format!("{sum}  {}\n", zip.file_name().unwrap().to_string_lossy())).unwrap();
        let feed = json!({"tag_name": "v9.9.9", "body": "Test", "assets": [
            {"name": zip.file_name().unwrap().to_string_lossy(), "browser_download_url": format!("file://{}", zip.display()), "size": 1},
            {"name": format!("{}.sha256", zip.file_name().unwrap().to_string_lossy()), "browser_download_url": format!("file://{}", root.join("sum.sha256").display())}]});
        std::fs::write(root.join("feed.json"), feed.to_string()).unwrap();
        std::env::set_var("TENSILE_UPDATE_FEED", format!("file://{}", root.join("feed.json").display()));
        let rel = check().await.unwrap().expect("9.9.9 is newer");
        let seen = std::sync::Arc::new(parking_lot::Mutex::new((0u64, 0u64)));
        let s2 = seen.clone();
        let file = download(&rel, move |d, t| *s2.lock() = (d, t)).await.unwrap();
        assert!(file.is_file() && seen.lock().0 > 0);
        let staged = stage(&file, &rel).unwrap();
        assert!(staged.ends_with("Tensile Studio.app"));
        // A tampered checksum is refused and the file removed.
        let mut bad = rel.clone();
        bad.sha256_url = None;
        bad.sha256_inline = Some("0".repeat(64));
        assert!(download(&bad, |_, _| {}).await.unwrap_err().contains("checksum"));
        // The wrong version in the bundle is refused.
        let mut wrong = rel.clone();
        wrong.version = "9.9.8".into();
        assert!(stage(&file, &wrong).unwrap_err().contains("version 9.9.9"));
        assert!(install_blocker().is_some(), "tests don't run from an .app");
        // Without the test feed, local files are refused.
        std::env::remove_var("TENSILE_UPDATE_FEED");
        assert!(download(&rel, |_, _| {}).await.unwrap_err().contains("somewhere other"));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn release_assets_must_come_from_the_repository_over_https() {
        let ok = format!("https://github.com/{REPO}/releases/download/v9.9.9/Tensile-Studio-9.9.9-macos-arm64.zip");
        assert!(asset_url_allowed(&ok, false));
        for bad in [
            "http://github.com/anshkapuriya01/tensile-studio/releases/download/v9/x.zip".to_string(),
            "https://github.com/someone-else/tensile-studio/releases/download/v9/x.zip".into(),
            "https://github.com/anshkapuriya01/tensile-studio-evil/releases/download/v9/x.zip".into(),
            "https://github.com.evil.example/anshkapuriya01/tensile-studio/releases/download/v9/x.zip".into(),
            "https://evil.example/https://github.com/anshkapuriya01/tensile-studio/releases/download/v9/x.zip".into(),
            format!("https://github.com/{REPO}/releases/download/"),
            format!("https://github.com/{REPO}/releases/download/../../../evil/x.zip"),
            format!("https://github.com/{REPO}/releases/download/v9/x.zip\r\nHost: evil"),
            "file:///tmp/x.zip".into(), "ftp://github.com/x.zip".into(), "".into(), "javascript:alert(1)".into(),
        ] {
            assert!(!asset_url_allowed(&bad, false), "{bad:?} must be refused from the real feed");
        }
        assert!(asset_url_allowed("file:///tmp/x.zip", true) && asset_url_allowed("http://127.0.0.1:8000/x.zip", true));
        assert!(!asset_url_allowed("http://evil.example/x.zip", true), "plain http only to this Mac, even from a test feed");
    }

    #[tokio::test]
    async fn older_or_same_versions_and_foreign_urls_are_never_downloaded() {
        let mk = |v: &str, url: &str| Release { version: v.into(), tag: format!("v{v}"), notes: String::new(), published: None, page: String::new(),
            zip_name: "x.zip".into(), zip_url: url.into(), zip_size: 1, sha256_url: None, sha256_inline: Some("0".repeat(64)) };
        let good = |v: &str| format!("https://github.com/{REPO}/releases/download/v{v}/x.zip");
        assert!(download(&mk(current_version(), &good(current_version())), |_, _| {}).await.unwrap_err().contains("isn't newer"));
        assert!(download(&mk("0.0.1", &good("0.0.1")), |_, _| {}).await.unwrap_err().contains("isn't newer"));
        assert!(stage(Path::new("/nonexistent.zip"), &mk("0.0.1", "")).unwrap_err().contains("isn't newer"));
        let _g = crate::paths::testenv::LOCK.lock();
        assert!(download(&mk("999.0.0", "https://evil.example/x.zip"), |_, _| {}).await.unwrap_err().contains("somewhere other"));
    }

    #[test]
    fn install_script_swaps_and_restores() {
        let root = crate::paths::testenv::tmp("upd-script");
        let target = root.join("A.app");
        let staged = root.join("staged/A.app");
        std::fs::create_dir_all(target.join("Contents")).unwrap();
        std::fs::write(target.join("Contents/v"), "old").unwrap();
        std::fs::create_dir_all(staged.join("Contents")).unwrap();
        std::fs::write(staged.join("Contents/v"), "new").unwrap();
        let script = root.join("i.sh");
        std::fs::write(&script, INSTALL_SCRIPT).unwrap();
        // pid 999999 doesn't exist, so it swaps at once; no relaunch.
        let ok = Command::new("/bin/sh").arg(&script).arg("999999").arg(&target).arg(&staged).arg("0").status().unwrap().success();
        assert!(ok);
        assert_eq!(std::fs::read_to_string(target.join("Contents/v")).unwrap(), "new");
        assert!(!root.join("A.app.previous-version").exists() && !staged.exists());
        let _ = std::fs::remove_dir_all(&root);
    }
}
