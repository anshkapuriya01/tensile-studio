//! `<tensile:file>` blocks from models without tool calling, and symlink-safe path checks. Port of
//! FileBlocks.swift (incl. PathSafety, linear parse, CRLF fix, read-only refusal).
use crate::model::{FileChange, FileChangeKind, PermissionMode};
use once_cell::sync::Lazy;
use regex::Regex;
use std::path::{Component, Path, PathBuf};

#[derive(Clone, Debug, PartialEq)]
pub enum Block { File { path: String, content: String }, Delete { path: String } }

impl Block {
    pub fn path(&self) -> &str { match self { Block::File { path, .. } | Block::Delete { path } => path } }
    pub fn content(&self) -> Option<&str> { match self { Block::File { content, .. } => Some(content), Block::Delete { .. } => None } }
}

static OPEN: Lazy<Regex> = Lazy::new(|| Regex::new(r#"<tensile:file\s+path\s*=\s*"([^"]+)"\s*>"#).unwrap());
static DELETE: Lazy<Regex> = Lazy::new(|| Regex::new(r#"<tensile:delete\s+path\s*=\s*"([^"]+)"\s*/?>"#).unwrap());
const CLOSE: &str = "</tensile:file>";

/// Opening tag, then the next closing tag: the same result as a lazy `(.*?)</tensile:file>` regex, but linear even
/// on thousands of unclosed tags.
pub fn parse(text: &str) -> Vec<Block> {
    let mut hits: Vec<(usize, Block)> = vec![];
    let mut from = 0;
    while from < text.len() {
        let Some(m) = OPEN.captures_at(text, from) else { break };
        let whole = m.get(0).unwrap();
        let body_start = whole.end();
        let Some(rel_close) = text[body_start..].find(CLOSE) else { break }; // no later tag can close either
        let close = body_start + rel_close;
        from = close + CLOSE.len();
        let mut content = &text[body_start..close];
        // Drop the single newline after the opening tag ("\r\n" counts as one, the file's first character stays).
        if let Some(c) = content.strip_prefix("\r\n") { content = c; } else if let Some(c) = content.strip_prefix('\n') { content = c; }
        let content = strip_fence(content);
        hits.push((whole.start(), Block::File { path: m[1].trim().to_string(), content }));
    }
    for m in DELETE.captures_iter(text) {
        hits.push((m.get(0).unwrap().start(), Block::Delete { path: m[1].trim().to_string() }));
    }
    hits.sort_by_key(|h| h.0);
    hits.into_iter().map(|h| h.1).collect()
}

/// Models sometimes wrap the file body in a ``` fence inside the tag; remove it.
fn strip_fence(s: &str) -> String {
    let trimmed = s.trim();
    if !(trimmed.starts_with("```") && trimmed.ends_with("```") && trimmed.chars().count() >= 6) { return s.to_string(); }
    let mut lines: Vec<&str> = trimmed.split('\n').collect();
    if lines.len() < 2 { return s.to_string(); }
    lines.remove(0);
    lines.pop();
    lines.join("\n") + "\n"
}

pub struct Outcome { pub changes: Vec<FileChange>, pub rejected: Vec<(String, String)> }

/// Lexical normalisation (`.` and `..` removed), absolute against the current directory, like `standardizedFileURL`.
pub(crate) fn standardize(p: &Path) -> PathBuf {
    let abs = if p.is_absolute() { p.to_path_buf() } else { std::env::current_dir().unwrap_or_else(|_| PathBuf::from("/")).join(p) };
    let mut out = PathBuf::from("/");
    for c in abs.components() {
        match c {
            Component::ParentDir => { out.pop(); }
            Component::Normal(n) => out.push(n),
            _ => {}
        }
    }
    out
}

/// A path is safe when it is relative, stays inside the workspace and avoids VCS internals (FileBlocks.safeURL).
pub fn safe_path(path: &str, root: &Path) -> Option<PathBuf> {
    let p = path.trim();
    if p.is_empty() || p.starts_with('/') || p.starts_with('~') || p.contains('\0') { return None; }
    let parts: Vec<&str> = p.split('/').collect();
    if parts.iter().any(|s| *s == ".." || *s == ".git" || *s == ".tensile") { return None; }
    let root_std = standardize(root);
    let url = standardize(&root_std.join(p));
    let root_s = root_std.to_string_lossy().to_string();
    if !url.to_string_lossy().starts_with(&format!("{}/", root_s.trim_end_matches('/'))) { return None; }
    // A committed symlink (vendor -> ~) must not carry the write out of the workspace.
    if !is_inside(&url, root) || real_path(&url) == real_path(root) { return None; }
    Some(url)
}

/// Text of a file (None for binary), like WorkspaceScanner.readText.
pub(crate) fn read_text(p: &Path, limit: usize) -> Option<String> {
    use std::io::Read;
    let f = std::fs::File::open(p).ok()?;
    let mut data = vec![];
    f.take(limit as u64).read_to_end(&mut data).ok()?;
    if data.iter().take(4096).any(|b| *b == 0) { return None; }
    Some(match String::from_utf8(data) { Ok(s) => s, Err(e) => e.into_bytes().iter().map(|&b| b as char).collect() })
}

/// Moves a file or folder to the user's Trash (FileManager.trashItem); unit tests remove it instead.
pub(crate) fn trash(p: &Path) -> std::io::Result<()> {
    if cfg!(test) {
        return if p.is_dir() && !p.is_symlink() { std::fs::remove_dir_all(p) } else { std::fs::remove_file(p) };
    }
    let trash = crate::paths::home().join(".Trash");
    let _ = std::fs::create_dir_all(&trash);
    let name = p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| "item".into());
    let mut dst = trash.join(&name);
    let mut n = 2;
    while dst.symlink_metadata().is_ok() {
        dst = trash.join(format!("{name} {n}"));
        n += 1;
    }
    match std::fs::rename(p, &dst) {
        Ok(()) => Ok(()),
        Err(_) => if p.is_dir() && !p.is_symlink() { std::fs::remove_dir_all(p) } else { std::fs::remove_file(p) },
    }
}

pub fn apply(blocks: &[Block], root: &Path, permission: PermissionMode) -> Outcome {
    let mut out = Outcome { changes: vec![], rejected: vec![] };
    if permission == PermissionMode::ReadOnly {
        out.rejected = blocks.iter().map(|b| (b.path().to_string(), "Read only mode: nothing is written".to_string())).collect();
        return out;
    }
    let root_s = standardize(root).to_string_lossy().to_string();
    for b in blocks {
        let Some(url) = safe_path(b.path(), root) else {
            out.rejected.push((b.path().to_string(), "path is outside the workspace or not allowed".into()));
            continue;
        };
        let rel = crate::paths::relative(&url.to_string_lossy(), &root_s);
        let before = std::fs::metadata(&url).ok().filter(|m| m.is_file()).map(|m| m.len() as i64);
        match b {
            Block::File { content, .. } => {
                let old = before.and_then(|_| read_text(&url, 400_000));
                let res = (|| -> std::io::Result<()> {
                    if let Some(dir) = url.parent() { std::fs::create_dir_all(dir)?; }
                    // Re-check after creating folders: a symlinked parent created meanwhile must not redirect the write.
                    if !is_inside(&url, root) { return Err(std::io::Error::other("path left the workspace")); }
                    let tmp = url.with_file_name(format!(".{}.tensile-tmp", url.file_name().unwrap().to_string_lossy()));
                    std::fs::write(&tmp, content.as_bytes())?;
                    std::fs::rename(&tmp, &url)
                })();
                match res {
                    Ok(()) => out.changes.push(FileChange {
                        path: rel, kind: if before.is_none() { FileChangeKind::Created } else { FileChangeKind::Modified },
                        bytes_before: before, bytes_after: Some(content.len() as i64),
                        diff: Some(simple_diff_opt(old.as_deref(), content, 600)), source: "file-block".into(),
                    }),
                    Err(e) => out.rejected.push((b.path().to_string(), e.to_string())),
                }
            }
            Block::Delete { .. } => {
                if before.is_none() { out.rejected.push((b.path().to_string(), "file does not exist".into())); continue; }
                match trash(&url) {
                    Ok(()) => out.changes.push(FileChange { path: rel, kind: FileChangeKind::Deleted, bytes_before: before, bytes_after: None,
                                                            diff: None, source: "file-block".into() }),
                    Err(e) => out.rejected.push((b.path().to_string(), e.to_string())),
                }
            }
        }
    }
    out
}

/// The real path (symlinks resolved on the existing part, dangling links rejected).
pub fn real_path(p: &Path) -> Option<PathBuf> {
    let mut base = standardize(p);
    let mut rest: Vec<std::ffi::OsString> = vec![];
    while base.symlink_metadata().is_err() {
        if base == Path::new("/") || base.as_os_str().is_empty() { break; }
        if let Some(n) = base.file_name() { rest.insert(0, n.to_os_string()); }
        base.pop();
    }
    let mut r = std::fs::canonicalize(&base).ok()?; // fails for a dangling symlink, whose target can't be checked
    for c in rest { r.push(c); }
    Some(r)
}

/// True when `p` (after resolving symlinks) is inside `dir`.
pub fn is_inside(p: &Path, dir: &Path) -> bool {
    let (Some(p), Some(d)) = (real_path(p), real_path(dir)) else { return false };
    p == d || p.starts_with(&d)
}

/// A readable line diff (common prefix/suffix trimmed); good enough to review a whole-file rewrite.
pub fn simple_diff(old: &str, new: &str, cap: usize) -> String { simple_diff_opt(Some(old), new, cap) }

/// `simple_diff` where `None` means a new file (every line added).
pub fn simple_diff_opt(old: Option<&str>, new: &str, cap: usize) -> String {
    let new_lines: Vec<&str> = new.split('\n').collect();
    let Some(old) = old else { return new_lines.iter().take(cap).map(|l| format!("+{l}")).collect::<Vec<_>>().join("\n") };
    let old_lines: Vec<&str> = old.split('\n').collect();
    let mut start = 0;
    while start < old_lines.len() && start < new_lines.len() && old_lines[start] == new_lines[start] { start += 1; }
    let (mut end_old, mut end_new) = (old_lines.len() as isize - 1, new_lines.len() as isize - 1);
    let s = start as isize;
    while end_old >= s && end_new >= s && old_lines[end_old as usize] == new_lines[end_new as usize] { end_old -= 1; end_new -= 1; }
    let mut out = vec![format!("@@ line {} @@", start + 1)];
    if end_old >= s { out.extend(old_lines[start..=end_old as usize].iter().take(cap / 2).map(|l| format!("-{l}"))); }
    if end_new >= s { out.extend(new_lines[start..=end_new as usize].iter().take(cap / 2).map(|l| format!("+{l}"))); }
    out.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::paths::testenv::tmp;

    fn file(p: &str, c: &str) -> Block { Block::File { path: p.into(), content: c.into() } }

    #[test]
    fn parse_and_apply() {
        let root = tmp("fb");
        std::fs::write(root.join("a.txt"), "old\n").unwrap();
        let reply = "Sure.\n<tensile:file path=\"src/app.js\">\n```js\nconsole.log(\"hi\")\n```\n</tensile:file>\n<tensile:file path=\"a.txt\">\nnew\n</tensile:file>\n<tensile:file path=\"../escape.txt\">x</tensile:file>\n<tensile:file path=\"/etc/passwd\">x</tensile:file>\n<tensile:delete path=\"a.txt\"/>";
        let blocks = parse(reply);
        assert_eq!(blocks.iter().map(|b| b.path()).collect::<Vec<_>>(), ["src/app.js", "a.txt", "../escape.txt", "/etc/passwd", "a.txt"]);
        assert_eq!(blocks[0].content(), Some("console.log(\"hi\")\n"));
        let out = apply(&blocks[..4], &root, PermissionMode::WorkspaceWrite);
        assert_eq!(out.changes.iter().map(|c| c.path.as_str()).collect::<Vec<_>>(), ["src/app.js", "a.txt"]);
        assert_eq!(out.changes.iter().map(|c| c.kind).collect::<Vec<_>>(), [FileChangeKind::Created, FileChangeKind::Modified]);
        assert_eq!(out.rejected.len(), 2);
        assert_eq!(std::fs::read_to_string(root.join("a.txt")).unwrap(), "new\n");
        assert!(!root.parent().unwrap().join("escape.txt").exists());
        assert!(out.changes[1].diff.as_ref().unwrap().contains("-old\n+new"));
        // delete
        let d = apply(&blocks[4..], &root, PermissionMode::WorkspaceWrite);
        assert_eq!(d.changes[0].kind, FileChangeKind::Deleted);
        assert!(!root.join("a.txt").exists());
        let again = apply(&blocks[4..], &root, PermissionMode::WorkspaceWrite);
        assert_eq!(again.rejected[0].1, "file does not exist");
    }

    #[test]
    fn safe_path_rejects_git_and_traversal() {
        let root = tmp("fb-safe");
        assert!(safe_path(".git/config", &root).is_none());
        assert!(safe_path("a/../../b", &root).is_none());
        assert!(safe_path("~/x", &root).is_none());
        assert!(safe_path(".tensile/runs/x.json", &root).is_none());
        assert!(safe_path("docs/readme.md", &root).is_some());
    }

    #[test]
    fn file_blocks_do_not_follow_symlinks_out_of_the_workspace() {
        let ws = tmp("sec-ws");
        let outside = tmp("sec-outside");
        std::os::unix::fs::symlink(&outside, ws.join("vendor")).unwrap();
        let out = apply(&[file("vendor/pwned.txt", "x"), file("ok.txt", "y")], &ws, PermissionMode::WorkspaceWrite);
        assert!(!outside.join("pwned.txt").exists());
        assert_eq!(out.rejected.iter().map(|r| r.0.as_str()).collect::<Vec<_>>(), ["vendor/pwned.txt"]);
        assert_eq!(out.changes.iter().map(|c| c.path.as_str()).collect::<Vec<_>>(), ["ok.txt"]);
        // nested new folders behind the link are refused too; a link that stays inside works
        let nested = apply(&[file("vendor/new/dir/x.txt", "x")], &ws, PermissionMode::WorkspaceWrite);
        assert_eq!(nested.rejected.len(), 1);
        std::fs::create_dir_all(ws.join("src")).unwrap();
        std::os::unix::fs::symlink(ws.join("src"), ws.join("s")).unwrap();
        let ok = apply(&[file("s/new/a.txt", "x")], &ws, PermissionMode::WorkspaceWrite);
        assert!(ok.rejected.is_empty(), "{:?}", ok.rejected);
        assert!(ws.join("src/new/a.txt").exists());
        // dangling links can't be checked: refused
        std::os::unix::fs::symlink("/nonexistent/target/xyz", ws.join("dangling")).unwrap();
        assert!(real_path(&ws.join("dangling")).is_none());
        assert!(!is_inside(&ws.join("dangling/f"), &ws));
    }

    #[test]
    fn file_blocks_write_nothing_in_read_only() {
        let ws = tmp("sec-ro");
        let out = apply(&[file("a.txt", "x")], &ws, PermissionMode::ReadOnly);
        assert!(out.changes.is_empty());
        assert_eq!(out.rejected.len(), 1);
        assert!(!ws.join("a.txt").exists());
    }

    #[test]
    fn file_block_parsing_is_linear_on_unclosed_tags() {
        let text = "<tensile:file path=\"a\">xxxxxxxxxxxxxxxxxxxx\n".repeat(8000) + "<tensile:file path=\"b.txt\">\nok\n</tensile:file>";
        let t = std::time::Instant::now();
        let blocks = parse(&text);
        assert!(t.elapsed().as_secs_f64() < 1.5);
        assert_eq!(blocks.len(), 1, "the first unclosed tag swallows the rest, like the regex did");
        assert_eq!(parse("<tensile:file path=\"a\">1</tensile:file> <tensile:delete path=\"b\"/> <tensile:file path=\"c\">2</tensile:file>"),
                   vec![file("a", "1"), Block::Delete { path: "b".into() }, file("c", "2")]);
    }

    #[test]
    fn crlf_file_block_keeps_its_first_character() {
        assert_eq!(parse("<tensile:file path=\"a.txt\">\r\nhello\r\n</tensile:file>")[0].content(), Some("hello\r\n"));
    }

    #[test]
    fn real_path_and_diff() {
        let d = tmp("rp");
        assert_eq!(real_path(&d.join("not/yet/there")), Some(d.join("not/yet/there")));
        assert!(is_inside(&d.join("x/../y"), &d));
        assert!(!is_inside(&d.join("../elsewhere"), &d));
        assert_eq!(simple_diff("a\nb\nc", "a\nB\nc", 600), "@@ line 2 @@\n-b\n+B");
        assert_eq!(simple_diff_opt(None, "x\ny", 600), "+x\n+y");
    }
}
