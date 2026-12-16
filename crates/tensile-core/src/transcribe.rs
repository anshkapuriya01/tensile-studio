//! Speech to text for audio attachments (and the sound of videos): a local Whisper when one is installed
//! (`mlx_whisper`, `whisper`), else the Groq or OpenAI transcription API when the user saved that key. Transcripts are
//! cached per source file (path, size, mtime) like MarkItDown's Markdown, and staged next to the attachment as
//! `<name>.transcript.txt` so agents read words instead of guessing at a sound file.
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;

/// Speech-to-text commands agents may run on attached audio (pre-approved for CLI agents).
pub const LOCAL_TOOLS: &[&str] = &["mlx_whisper", "whisper", "whisper-cli"];

/// Where a staged attachment's transcript lives (`talk.mp3` → `talk.mp3.transcript.txt`).
pub fn transcript_path(attachment: &Path) -> PathBuf { PathBuf::from(format!("{}.transcript.txt", attachment.to_string_lossy())) }

pub fn cache_dir() -> PathBuf { crate::paths::cache_dir().join("transcripts") }

/// Cache file for a source file, keyed by its path, size and modification time.
pub fn cache_path(src: &Path) -> Option<PathBuf> {
    let meta = std::fs::metadata(src).ok()?;
    let mtime = meta.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_nanos()).unwrap_or(0);
    let canon = std::fs::canonicalize(src).unwrap_or_else(|_| src.to_path_buf());
    let key = format!("{}\n{}\n{}", canon.display(), meta.len(), mtime);
    Some(cache_dir().join(format!("{:016x}.txt", crate::text::fnv1a64(key.as_bytes()))))
}

/// The transcript of a staged attachment (next to it) or of a source file (in the cache), when there is one.
pub fn cached(p: &Path) -> Option<String> {
    let read = |f: PathBuf| std::fs::read_to_string(f).ok().filter(|t| !t.trim().is_empty());
    read(transcript_path(p)).or_else(|| cache_path(p).and_then(read))
}

/// The cached transcript file of a source file, for staging next to its copy.
pub fn cached_file(src: &Path) -> Option<PathBuf> { cache_path(src).filter(|p| p.is_file()) }

/// What would transcribe right now, for the UI ("Transcribing with Groq…"), or None.
pub fn engine() -> Option<&'static str> {
    if crate::shell::which("mlx_whisper").is_some() { return Some("mlx-whisper on this Mac"); }
    if crate::shell::which("whisper").is_some() { return Some("Whisper on this Mac"); }
    if crate::service_keys::api_key("groq").is_some() { return Some("Groq Whisper"); }
    if crate::service_keys::api_key("openai").is_some() { return Some("OpenAI transcription"); }
    None
}

/// Transcribes `src` into the cache (no-op when cached). Blocking; can take a while for long recordings.
pub fn transcribe_cached(src: &Path) -> Result<String, String> {
    if let Some(t) = cache_path(src).and_then(|p| std::fs::read_to_string(p).ok()).filter(|t| !t.trim().is_empty()) { return Ok(t); }
    let target = cache_path(src).ok_or("the file can't be read")?;
    let text = transcribe(src)?;
    let _ = std::fs::create_dir_all(cache_dir());
    let tmp = target.with_extension(format!("txt.tmp-{}", std::process::id()));
    std::fs::write(&tmp, &text).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, &target).map_err(|e| e.to_string())?;
    Ok(text)
}

/// A small mono MP3 of the file's sound (16 kHz, 32 kbps: ~4 MB per 15 minutes, under the APIs' 25 MB limit),
/// or None when ffmpeg is missing or the file has no audio.
fn speech_copy(src: &Path) -> Option<tempfile_path::TempPath> {
    let ffmpeg = crate::shell::which("ffmpeg")?;
    let out = tempfile_path::TempPath::new("mp3");
    let ok = Command::new(ffmpeg)
        .args(["-hide_banner", "-loglevel", "error", "-y", "-i"]).arg(src)
        .args(["-vn", "-ac", "1", "-ar", "16000", "-b:a", "32k"]).arg(out.path())
        .stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status().map(|s| s.success()).unwrap_or(false);
    (ok && std::fs::metadata(out.path()).map(|m| m.len() > 512).unwrap_or(false)).then_some(out)
}

fn transcribe(src: &Path) -> Result<String, String> {
    let ext = src.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    let is_audio = crate::attachments::AUDIO_EXTENSIONS.contains(&ext.as_str());
    // Videos and formats the APIs don't take go through a small speech copy; ffmpeg is needed for those.
    let api_ok = ["mp3", "m4a", "wav", "flac", "ogg", "webm", "mp4", "mpeg", "mpga"].contains(&ext.as_str());
    let size = std::fs::metadata(src).map(|m| m.len()).unwrap_or(0);
    let copy = if !is_audio || !api_ok || size > 20_000_000 { speech_copy(src) } else { None };
    if !is_audio && copy.is_none() { return Err("ffmpeg is needed to read a video's sound".into()); }
    let input: &Path = copy.as_ref().map(|c| c.path()).unwrap_or(src);
    let mut errors: Vec<String> = vec![];
    for tool in ["mlx_whisper", "whisper"] {
        let Some(bin) = crate::shell::which(tool) else { continue };
        match local_whisper(&bin, tool, input) { Ok(t) => return Ok(t), Err(e) => errors.push(format!("{tool}: {e}")) }
    }
    for (provider, url, model) in [("groq", "https://api.groq.com/openai/v1/audio/transcriptions", "whisper-large-v3-turbo"),
                                   ("openai", "https://api.openai.com/v1/audio/transcriptions", "gpt-4o-mini-transcribe")] {
        let Some(key) = crate::service_keys::api_key(provider) else { continue };
        match api(url, &key, model, input) { Ok(t) => return Ok(t), Err(e) => errors.push(format!("{provider}: {e}")) }
    }
    if errors.is_empty() { Err("no speech-to-text available: install mlx-whisper or add a Groq or OpenAI key in Settings".into()) } else { Err(errors.join("; ")) }
}

fn local_whisper(bin: &str, tool: &str, input: &Path) -> Result<String, String> {
    let dir = tempfile_path::TempPath::new("dir");
    std::fs::create_dir_all(dir.path()).map_err(|e| e.to_string())?;
    let mut cmd = Command::new(bin);
    cmd.arg(input).args(["--output-dir"]).arg(dir.path()).args(["--output-format", "txt"]);
    if tool == "whisper" { cmd.args(["--model", "turbo", "--fp16", "False"]); }
    let ok = run_with_timeout(cmd, Duration::from_secs(1800))?;
    if !ok { return Err("failed".into()); }
    let txt = std::fs::read_dir(dir.path()).map_err(|e| e.to_string())?.filter_map(|e| e.ok().map(|e| e.path()))
        .find(|p| p.extension().is_some_and(|e| e == "txt")).ok_or("no transcript written")?;
    let t = std::fs::read_to_string(txt).map_err(|e| e.to_string())?;
    let _ = std::fs::remove_dir_all(dir.path());
    if t.trim().is_empty() { Err("empty transcript".into()) } else { Ok(t.trim().to_string()) }
}

/// OpenAI-style multipart upload with /usr/bin/curl; the key goes in on stdin (`-H @-`), never on the command line.
fn api(url: &str, key: &str, model: &str, input: &Path) -> Result<String, String> {
    use std::io::Write;
    let mut child = Command::new("/usr/bin/curl")
        .args(["-sS", "--max-time", "600", "-H", "@-", "-F", &format!("model={model}"), "-F", "response_format=text"])
        .arg("-F").arg(format!("file=@{}", input.to_string_lossy()))
        .arg(url)
        .stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().map_err(|e| e.to_string())?;
    if let Some(mut si) = child.stdin.take() { let _ = writeln!(si, "Authorization: Bearer {key}"); }
    let out = child.wait_with_output().map_err(|e| e.to_string())?;
    let body = String::from_utf8_lossy(&out.stdout).trim().to_string();
    if !out.status.success() { return Err(String::from_utf8_lossy(&out.stderr).trim().to_string()); }
    if body.starts_with('{') {
        let v: serde_json::Value = serde_json::from_str(&body).unwrap_or_default();
        if let Some(t) = v.get("text").and_then(|t| t.as_str()) { return Ok(t.trim().to_string()); }
        let msg = v.pointer("/error/message").and_then(|m| m.as_str()).unwrap_or("unexpected answer");
        return Err(msg.to_string());
    }
    if body.is_empty() { Err("empty transcript".into()) } else { Ok(body) }
}

fn run_with_timeout(mut cmd: Command, limit: Duration) -> Result<bool, String> {
    let mut child = cmd.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().map_err(|e| e.to_string())?;
    let start = std::time::Instant::now();
    loop {
        if let Some(st) = child.try_wait().map_err(|e| e.to_string())? { return Ok(st.success()); }
        if start.elapsed() > limit { let _ = child.kill(); return Err("timed out".into()); }
        std::thread::sleep(Duration::from_millis(200));
    }
}

/// A temp path that is deleted when dropped (files and folders).
mod tempfile_path {
    use std::path::{Path, PathBuf};
    pub struct TempPath(PathBuf);
    impl TempPath {
        pub fn new(ext: &str) -> TempPath {
            TempPath(std::env::temp_dir().join(format!("tensile-stt-{}.{ext}", uuid::Uuid::new_v4().simple())))
        }
        pub fn path(&self) -> &Path { &self.0 }
    }
    impl Drop for TempPath {
        fn drop(&mut self) { if self.0.is_dir() { let _ = std::fs::remove_dir_all(&self.0); } else { let _ = std::fs::remove_file(&self.0); } }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn transcript_lives_next_to_the_attachment_and_cache_key_follows_the_file() {
        assert_eq!(transcript_path(Path::new("/w/.tensile/attachments/x/talk.mp3")), PathBuf::from("/w/.tensile/attachments/x/talk.mp3.transcript.txt"));
        let dir = crate::paths::testenv::tmp("stt-cache");
        let f = dir.join("a.mp3");
        std::fs::write(&f, "one").unwrap();
        let k = cache_path(&f).unwrap();
        assert!(k.starts_with(cache_dir()));
        std::fs::write(&f, "two!").unwrap();
        assert_ne!(k, cache_path(&f).unwrap());
        // A transcript next to a staged copy wins.
        std::fs::write(transcript_path(&f), "hello there").unwrap();
        assert_eq!(cached(&f).as_deref(), Some("hello there"));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
