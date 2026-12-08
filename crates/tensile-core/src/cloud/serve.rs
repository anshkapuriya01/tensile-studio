//! What the Mac serves to the owner's browser over the relay that doesn't need the app's UI state: chats read from a
//! project's `.tensile/runs`, and project files. Every path is confined to the project folder.
use crate::model::{Run, RunKind};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::path::{Component, Path, PathBuf};

const TEXT_LIMIT: u64 = 400_000;
const IMAGE_LIMIT: u64 = 600_000;
const TOOL_OUTPUT_LIMIT: usize = 4_000;
const SKIP_DIRS: [&str; 9] = ["node_modules", ".git", "target", ".next", "dist", "build", ".venv", "__pycache__", ".tensile"];

fn cut(s: &str, n: usize) -> String {
    if s.len() <= n { return s.to_string(); }
    let mut end = n;
    while !s.is_char_boundary(end) { end -= 1; }
    format!("{}… [{} more characters]", &s[..end], s.len() - end)
}

fn ms(d: chrono::DateTime<chrono::Utc>) -> i64 { d.timestamp_millis() }

fn status(r: &Run) -> &'static str {
    use crate::model::RunStatus::*;
    match r.status { Succeeded => "succeeded", Failed => "failed", Cancelled => "cancelled", _ => "running" }
}

fn agent_label(r: &Run) -> String {
    if r.agent.model == "default" || r.agent.model.is_empty() { r.agent.family.clone() } else { format!("{} · {}", r.agent.family, r.agent.model) }
}

/// One turn of a chat as the browser shows it.
pub fn turn(r: &Run) -> Value {
    json!({
        "runId": r.id, "prompt": r.prompt, "answer": crate::text::without_title_line(r.answer()), "status": status(r), "live": r.status.is_active(),
        "agent": agent_label(r), "startedAt": ms(r.started_at), "durationMs": r.ended_at.map(|e| (e - r.started_at).num_milliseconds()),
        "error": r.error,
        "tools": r.tool_calls.iter().rev().take(60).rev().map(|t| json!({
            "name": t.name, "input": cut(&t.input, TOOL_OUTPUT_LIMIT), "output": t.output.as_deref().map(|o| cut(o, TOOL_OUTPUT_LIMIT)), "isError": t.is_error,
        })).collect::<Vec<_>>(),
    })
}

/// Chats (task runs grouped by thread), newest first.
pub fn threads(runs: &[Run]) -> Value {
    let mut by: BTreeMap<&str, Vec<&Run>> = BTreeMap::new();
    for r in runs.iter().filter(|r| r.kind == RunKind::Task) { by.entry(r.thread()).or_default().push(r); }
    let mut list: Vec<(i64, Value)> = by.into_iter().map(|(id, mut rs)| {
        rs.sort_by_key(|r| r.started_at);
        let (first, last) = (rs[0], rs[rs.len() - 1]);
        let updated = ms(last.ended_at.unwrap_or(last.started_at));
        (updated, json!({"id": id, "title": first.title, "status": status(last), "live": rs.iter().any(|r| r.status.is_active()),
                         "turns": rs.len(), "updatedAt": updated, "agent": agent_label(last)}))
    }).collect();
    list.sort_by(|a, b| b.0.cmp(&a.0));
    Value::Array(list.into_iter().map(|x| x.1).collect())
}

pub fn thread(runs: &[Run], id: &str) -> Option<Value> {
    let mut rs: Vec<&Run> = runs.iter().filter(|r| r.kind == RunKind::Task && r.thread() == id).collect();
    if rs.is_empty() { return None; }
    rs.sort_by_key(|r| r.started_at);
    Some(json!({"id": id, "title": rs[0].title, "turns": rs.iter().map(|r| turn(r)).collect::<Vec<_>>()}))
}

/// A path inside `project`, or an error. Rejects absolute paths and `..`, and anything whose real location (symlinks
/// resolved) is outside the project.
pub fn confine(project: &Path, rel: &str) -> Result<PathBuf, String> {
    let root = project.canonicalize().map_err(|_| "That project doesn't exist on this Mac any more.".to_string())?;
    let rel = rel.trim_start_matches("./");
    let p = Path::new(rel);
    if p.is_absolute() || p.components().any(|c| matches!(c, Component::ParentDir | Component::Prefix(_) | Component::RootDir)) {
        return Err("Only paths inside the project can be opened.".into());
    }
    let full = root.join(p);
    let real = full.canonicalize().map_err(|_| "No such file or folder.".to_string())?;
    if !real.starts_with(&root) { return Err("Only paths inside the project can be opened.".into()); }
    Ok(real)
}

pub fn list_files(project: &Path, rel: &str) -> Result<Value, String> {
    let dir = confine(project, if rel.is_empty() { "." } else { rel })?;
    if !dir.is_dir() { return Err("That isn't a folder.".into()); }
    let root = project.canonicalize().map_err(|e| e.to_string())?;
    let mut entries: Vec<(bool, String, Value)> = std::fs::read_dir(&dir).map_err(|e| e.to_string())?.flatten().filter_map(|e| {
        let name = e.file_name().to_string_lossy().to_string();
        let ft = e.file_type().ok()?;
        let is_dir = ft.is_dir() || (ft.is_symlink() && e.path().is_dir());
        if is_dir && SKIP_DIRS.contains(&name.as_str()) { return None; }
        if name == ".DS_Store" { return None; }
        let path = e.path().strip_prefix(&root).ok()?.to_string_lossy().to_string();
        let size = if is_dir { 0 } else { e.metadata().map(|m| m.len()).unwrap_or(0) };
        Some((is_dir, name.to_lowercase(), json!({"name": name, "path": path, "dir": is_dir, "size": size})))
    }).collect();
    entries.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    Ok(Value::Array(entries.into_iter().take(2000).map(|x| x.2).collect()))
}

fn image_mime(p: &Path) -> Option<&'static str> {
    Some(match p.extension()?.to_str()?.to_ascii_lowercase().as_str() {
        "png" => "image/png", "jpg" | "jpeg" => "image/jpeg", "gif" => "image/gif", "webp" => "image/webp", "svg" => "image/svg+xml", "ico" => "image/x-icon",
        _ => return None,
    })
}

pub fn read_file(project: &Path, rel: &str) -> Result<Value, String> {
    use base64::Engine;
    use std::io::Read;
    let p = confine(project, rel)?;
    if !p.is_file() { return Err("That isn't a file.".into()); }
    let size = std::fs::metadata(&p).map(|m| m.len()).unwrap_or(0);
    let shown = rel.trim_start_matches("./").to_string();
    if let Some(mime) = image_mime(&p).filter(|m| *m != "image/svg+xml") {
        if size > IMAGE_LIMIT { return Ok(json!({"path": shown, "size": size, "kind": "image", "mime": mime, "truncated": true})); }
        let bytes = std::fs::read(&p).map_err(|e| e.to_string())?;
        return Ok(json!({"path": shown, "size": size, "kind": "image", "mime": mime, "base64": base64::engine::general_purpose::STANDARD.encode(bytes), "truncated": false}));
    }
    let mut buf = Vec::new();
    std::fs::File::open(&p).and_then(|f| f.take(TEXT_LIMIT).read_to_end(&mut buf)).map_err(|e| e.to_string())?;
    let sample = &buf[..buf.len().min(8000)];
    if sample.contains(&0) || std::str::from_utf8(sample).is_err() && String::from_utf8_lossy(sample).matches('\u{FFFD}').count() > 8 {
        return Ok(json!({"path": shown, "size": size, "kind": "binary", "truncated": false}));
    }
    let text = String::from_utf8_lossy(&buf).to_string();
    Ok(json!({"path": shown, "size": size, "kind": "text", "text": text, "truncated": size > TEXT_LIMIT}))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paths_stay_inside_the_project() {
        let d = tempfile::tempdir().unwrap();
        let root = d.path().join("proj");
        std::fs::create_dir_all(root.join("src")).unwrap();
        std::fs::write(root.join("src/main.rs"), "fn main() {}\n").unwrap();
        std::fs::write(d.path().join("secret.txt"), "no").unwrap();
        std::os::unix::fs::symlink(d.path().join("secret.txt"), root.join("link.txt")).unwrap();
        assert!(confine(&root, "src/main.rs").is_ok());
        assert!(confine(&root, "../secret.txt").is_err());
        assert!(confine(&root, "/etc/passwd").is_err());
        assert!(confine(&root, "src/../../secret.txt").is_err());
        assert!(confine(&root, "link.txt").is_err(), "a symlink out of the project is refused");
        let text = read_file(&root, "src/main.rs").unwrap();
        assert_eq!(text["kind"], "text");
        assert_eq!(text["text"], "fn main() {}\n");
        std::fs::write(root.join("blob.bin"), [0u8, 159, 146, 150, 0, 1]).unwrap();
        assert_eq!(read_file(&root, "blob.bin").unwrap()["kind"], "binary");
        std::fs::write(root.join("dot.png"), [137u8, 80, 78, 71]).unwrap();
        let img = read_file(&root, "dot.png").unwrap();
        assert_eq!((img["kind"].as_str(), img["mime"].as_str(), img["base64"].as_str()), (Some("image"), Some("image/png"), Some("iVBORw==")));
        std::fs::create_dir_all(root.join("node_modules/x")).unwrap();
        let list = list_files(&root, "").unwrap();
        let names: Vec<&str> = list.as_array().unwrap().iter().map(|e| e["name"].as_str().unwrap()).collect();
        assert_eq!(names.first(), Some(&"src"), "folders first");
        assert!(!names.contains(&"node_modules"));
        assert_eq!(list_files(&root, "src").unwrap()[0]["path"], "src/main.rs");
    }
}
