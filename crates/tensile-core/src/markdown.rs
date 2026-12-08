//! Documents, web pages and YouTube links to Markdown with Microsoft MarkItDown (MIT,
//! https://github.com/microsoft/markitdown). Tensile installs it into a private virtualenv at
//! `~/.tensile/tools/markitdown` (with uv when available, which also brings a suitable Python; otherwise a system
//! Python 3.10-3.13 and `python -m venv`), converts attached documents in the background, and gives every agent the
//! `tensile_markitdown.py` script.
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::time::{Duration, Instant};

pub const SCRIPT: &str = "tensile_markitdown.py";
pub const PACKAGE: &str = "markitdown[all]";
pub const HOMEPAGE: &str = "https://github.com/microsoft/markitdown";

/// File types MarkItDown converts with more structure (headings, tables, slides) than Tensile's own extractors.
pub const CONVERTIBLE: &[&str] = &["pdf", "docx", "pptx", "xlsx", "xls", "epub", "html", "htm", "ipynb"];

pub fn venv_dir() -> PathBuf { crate::paths::tools_dir().join("markitdown") }
pub fn venv_python() -> PathBuf { venv_dir().join("bin/python") }

/// The `markitdown` executable: Tensile's private copy first, then one on PATH.
pub fn binary() -> Option<String> {
    let own = venv_dir().join("bin/markitdown").to_string_lossy().to_string();
    if crate::paths::is_executable(&own) { return Some(own); }
    crate::paths::which("markitdown")
}

/// The Python that can `import markitdown` (Tensile's venv, or the interpreter next to a PATH install).
pub fn python() -> Option<String> {
    let own = venv_python().to_string_lossy().to_string();
    if crate::paths::is_executable(&own) && crate::paths::is_executable(&venv_dir().join("bin/markitdown").to_string_lossy()) { return Some(own); }
    let bin = binary()?;
    let sibling = Path::new(&bin).parent()?.join("python3").to_string_lossy().to_string();
    crate::paths::is_executable(&sibling).then_some(sibling)
}

pub fn installed() -> bool { binary().is_some() }

pub fn convertible(p: &Path) -> bool {
    let ext = p.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    CONVERTIBLE.contains(&ext.as_str())
}

pub fn is_youtube(url: &str) -> bool {
    let u = url.trim().to_lowercase();
    (u.starts_with("https://") || u.starts_with("http://"))
        && ["youtube.com/watch", "youtu.be/", "youtube.com/shorts/", "m.youtube.com/watch", "youtube.com/live/"].iter().any(|h| u.contains(h))
}

/// A Python 3.10-3.13 on this Mac (MarkItDown's dependencies don't all ship wheels for newer versions yet).
fn system_python() -> Option<String> {
    let mut candidates: Vec<String> = ["python3.12", "python3.11", "python3.13", "python3.10"].iter().filter_map(|n| crate::paths::which(n)).collect();
    candidates.extend(crate::paths::which("python3"));
    candidates.into_iter().find(|p| {
        Command::new(p).args(["-c", "import sys; raise SystemExit(0 if (3,10) <= sys.version_info[:2] <= (3,13) else 1)"])
            .stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status().map(|s| s.success()).unwrap_or(false)
    })
}

/// The commands that install MarkItDown into Tensile's private environment, in order (program, args).
pub fn install_steps() -> Result<Vec<(String, Vec<String>)>, String> {
    let dir = venv_dir().to_string_lossy().to_string();
    let py = venv_python().to_string_lossy().to_string();
    if let Some(uv) = crate::paths::which("uv") {
        return Ok(vec![
            (uv.clone(), vec!["venv".into(), "--python".into(), "3.12".into(), dir]),
            (uv, vec!["pip".into(), "install".into(), "--python".into(), py, PACKAGE.into()]),
        ]);
    }
    let Some(sys_py) = system_python() else {
        return Err("MarkItDown needs uv (brew install uv) or Python 3.10 to 3.13 (brew install python@3.12).".into());
    };
    Ok(vec![
        (sys_py, vec!["-m".into(), "venv".into(), dir]),
        (py.clone(), vec!["-m".into(), "pip".into(), "install".into(), "--upgrade".into(), "pip".into()]),
        (py, vec!["-m".into(), "pip".into(), "install".into(), PACKAGE.into()]),
    ])
}

/// Installs MarkItDown (a few minutes on first install). `log` gets every output line. A half-finished environment
/// from an earlier attempt is removed first.
pub async fn install(log: Arc<dyn Fn(&str) + Send + Sync>) -> Result<String, String> {
    let steps = install_steps()?;
    let dir = venv_dir();
    if dir.exists() {
        log(&format!("Removing the old environment at {}", crate::shell::tilde(&dir.to_string_lossy())));
        std::fs::remove_dir_all(&dir).map_err(|e| format!("Could not remove {}: {e}", dir.display()))?;
    }
    if let Some(p) = dir.parent() { let _ = std::fs::create_dir_all(p); }
    for (prog, args) in steps {
        log(&format!("$ {} {}", prog, args.join(" ")));
        let (l1, l2) = (log.clone(), log.clone());
        let r = crate::shell::run(&prog, &args, crate::shell::RunOptions { timeout_secs: Some(1200.0), ..Default::default() },
            Some(Box::new(move |l: &str| l1(l))), Some(Box::new(move |l: &str| l2(l)))).await;
        if !r.succeeded() {
            let why = r.launch_error.clone().unwrap_or_else(|| if r.timed_out { "timed out".into() } else { format!("exit {}", r.exit_code) });
            return Err(format!("`{}` failed ({why}). {}", Path::new(&prog).file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or(prog), r.stderr_tail()));
        }
    }
    let Some(py) = python() else { return Err("The install finished but the markitdown command is missing.".into()) };
    let check = crate::shell::capture(&py, &["-c", "import markitdown, importlib.metadata as m; print(m.version('markitdown'))"], None, 120.0).await;
    if !check.succeeded() { return Err(format!("MarkItDown doesn't import: {}", check.stderr_tail())); }
    Ok(format!("MarkItDown {} installed.", check.stdout.trim()))
}

/// Converts a local file or an http(s) URL (YouTube links give the transcript) to Markdown. Blocking.
pub fn convert(source: &str, timeout: Duration) -> Result<String, String> {
    let py = python().ok_or("MarkItDown isn't installed (Library > Tools > MarkItDown).")?;
    let installed_script = crate::home::script_path(SCRIPT);
    let script = if installed_script.is_file() { installed_script } else {
        crate::paths::resource(&format!("Scripts/{SCRIPT}")).ok_or_else(|| format!("{SCRIPT} is missing; restart Tensile."))?
    };
    let mut child = Command::new(&py).arg(&script).arg("--").arg(source)
        .env("TENSILE_MD_REEXEC", "1")
        .stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().map_err(|e| e.to_string())?;
    let mut out = child.stdout.take().ok_or("no stdout")?;
    let mut err = child.stderr.take().ok_or("no stderr")?;
    let reader = std::thread::spawn(move || { let mut b = Vec::new(); let _ = out.read_to_end(&mut b); b });
    let err_reader = std::thread::spawn(move || { let mut b = Vec::new(); let _ = err.read_to_end(&mut b); b });
    let start = Instant::now();
    let status = loop {
        match child.try_wait() {
            Ok(Some(s)) => break s,
            Ok(None) if start.elapsed() > timeout => { let _ = child.kill(); let _ = child.wait(); return Err(format!("MarkItDown took longer than {} s.", timeout.as_secs())); }
            Ok(None) => std::thread::sleep(Duration::from_millis(40)),
            Err(e) => return Err(e.to_string()),
        }
    };
    let stdout = String::from_utf8_lossy(&reader.join().unwrap_or_default()).into_owned();
    let stderr = String::from_utf8_lossy(&err_reader.join().unwrap_or_default()).into_owned();
    if !status.success() {
        let tail: Vec<&str> = stderr.lines().filter(|l| !l.trim().is_empty()).collect();
        let msg = tail[tail.len().saturating_sub(3)..].join(" ").trim().to_string();
        return Err(if msg.is_empty() { "MarkItDown failed.".to_string() } else { msg });
    }
    Ok(stdout)
}

pub fn cache_dir() -> PathBuf { crate::paths::cache_dir().join("markdown") }

/// Cache file for a source file: keyed by its path, size and modification time, so an edited file converts again.
pub fn cache_path(src: &Path) -> Option<PathBuf> {
    let meta = std::fs::metadata(src).ok()?;
    let mtime = meta.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_nanos()).unwrap_or(0);
    let canon = std::fs::canonicalize(src).unwrap_or_else(|_| src.to_path_buf());
    let key = format!("{}\n{}\n{}", canon.display(), meta.len(), mtime);
    Some(cache_dir().join(format!("{:016x}.md", crate::text::fnv1a64(key.as_bytes()))))
}

/// The cached Markdown for a source file, if it was converted already.
pub fn cached(src: &Path) -> Option<PathBuf> { cache_path(src).filter(|p| p.is_file()) }

/// Converts a document into the cache (no-op when cached, not convertible or MarkItDown is missing). Blocking.
pub fn convert_cached(src: &Path) -> Option<PathBuf> {
    if !convertible(src) || !installed() { return None; }
    if let Some(p) = cached(src) { return Some(p); }
    let target = cache_path(src)?;
    let text = convert(&src.to_string_lossy(), Duration::from_secs(240)).ok()?;
    if text.trim().is_empty() { return None; }
    std::fs::create_dir_all(cache_dir()).ok()?;
    let tmp = target.with_extension(format!("md.tmp-{}", std::process::id()));
    std::fs::write(&tmp, text).ok()?;
    std::fs::rename(&tmp, &target).ok()?;
    Some(target)
}

/// The prompt line that tells agents about the converter.
pub fn prompt_line(script_path: &str) -> String {
    format!("- Documents to Markdown (MarkItDown): `python3 {script_path} <file or URL> [-o out.md]` converts PDF, Word, PowerPoint, \
Excel, EPUB, HTML, notebooks and images, and gives a YouTube video's transcript from its URL. Use it before reading any \
document or video link the task points to.")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn youtube_links_and_convertible_types() {
        assert!(is_youtube("https://www.youtube.com/watch?v=dQw4w9WgXcQ"));
        assert!(is_youtube("https://youtu.be/dQw4w9WgXcQ"));
        assert!(is_youtube("https://youtube.com/shorts/abc"));
        assert!(!is_youtube("https://vimeo.com/123"));
        assert!(!is_youtube("youtube.com/watch?v=x"), "a URL needs its scheme");
        assert!(convertible(Path::new("/a/Report.PDF")) && convertible(Path::new("deck.pptx")));
        assert!(!convertible(Path::new("photo.png")) && !convertible(Path::new("archive.zip")));
    }

    #[test]
    fn cache_key_follows_content_changes() {
        let dir = crate::paths::testenv::tmp("md-cache");
        let f = dir.join("a.pdf");
        std::fs::write(&f, "one").unwrap();
        let k1 = cache_path(&f).unwrap();
        assert_eq!(k1, cache_path(&f).unwrap(), "stable for the same file");
        assert!(k1.starts_with(cache_dir()));
        std::fs::write(&f, "two!").unwrap();
        assert_ne!(k1, cache_path(&f).unwrap(), "a changed file gets a new key");
        assert!(cache_path(&dir.join("missing.pdf")).is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn install_plan_uses_a_private_environment() {
        match install_steps() {
            Ok(steps) => {
                assert!(!steps.is_empty());
                let all: Vec<String> = steps.iter().flat_map(|(_, a)| a.clone()).collect();
                assert!(all.iter().any(|a| a == PACKAGE));
                assert!(all.iter().any(|a| a.contains("tools/markitdown")), "{all:?}");
            }
            Err(e) => assert!(e.contains("uv") && e.contains("Python")),
        }
    }

    /// Real conversion with the installed MarkItDown: `cargo test -p tensile-core markitdown_live -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn markitdown_live() {
        let dir = std::env::temp_dir().join(format!("md-live-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let html = dir.join("page.html");
        std::fs::write(&html, "<h1>Prices</h1><table><tr><th>Item</th><th>Cost</th></tr><tr><td>Shirt</td><td>120</td></tr></table>").unwrap();
        let md = convert(&html.to_string_lossy(), Duration::from_secs(120)).expect("converts");
        println!("{md}");
        assert!(md.contains("# Prices") && md.contains("| Shirt | 120 |"));
    }
}
