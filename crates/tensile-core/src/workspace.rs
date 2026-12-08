//! The open project: file tree, text preview, stats, before/after snapshots and their diff, run persistence.
//! Port of Workspace.swift and the run file handling in AppStore.swift.
use crate::model::{FileChange, FileChangeKind, Run};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::io::Read;
use std::path::{Path, PathBuf};

/// Dependency, build and tool folders never walked (same set as WorkspaceScanner.ignoredDirs).
pub const IGNORED_DIRS: [&str; 23] = [
    ".git", "node_modules", ".build", ".tensile", "dist", "build", ".next", ".nuxt", "DerivedData", "__pycache__", ".venv", "venv",
    "target", "Pods", ".gradle", ".idea", ".turbo", ".cache", "coverage", ".parcel-cache", ".svelte-kit", ".expo", ".swiftpm",
];
const IGNORED_FILES: [&str; 1] = [".DS_Store"];

fn ignored_dir(name: &str) -> bool { IGNORED_DIRS.contains(&name) }

/// Build caches that mark themselves (Cargo's target dirs, including custom CARGO_TARGET_DIRs, write
/// CACHEDIR.TAG per https://bford.info/cachedir/).
fn is_cache_dir(path: &Path) -> bool { path.join("CACHEDIR.TAG").is_file() }

#[derive(Clone, Debug, PartialEq)]
pub struct TreeEntry { pub name: String, pub path: String, pub is_dir: bool, pub depth: usize }

/// Children of `dir` (skips .git, node_modules, .build, target, .tensile, dist caches), dirs first.
/// `depth` is 0; callers building a nested tree add their own level.
pub fn list_dir(dir: &Path) -> Vec<TreeEntry> {
    let Ok(rd) = std::fs::read_dir(dir) else { return vec![] };
    let mut out: Vec<TreeEntry> = rd
        .filter_map(|e| e.ok())
        .filter_map(|e| {
            let name = e.file_name().to_string_lossy().into_owned();
            if IGNORED_FILES.contains(&name.as_str()) {
                return None;
            }
            // is_dir follows symlinks to directories, like Finder; a dangling link is a file.
            let is_dir = e.path().is_dir();
            if is_dir && (ignored_dir(&name) || is_cache_dir(&e.path())) {
                return None;
            }
            Some(TreeEntry { name, path: e.path().to_string_lossy().into_owned(), is_dir, depth: 0 })
        })
        .collect();
    out.sort_by(|a, b| b.is_dir.cmp(&a.is_dir).then_with(|| crate::git::natural_cmp(&a.name, &b.name)));
    out
}

/// Up to `limit` bytes of a text file; None for binary files (a NUL in the first 4 KB) or unreadable ones.
/// Invalid UTF-8 falls back to Latin-1 like the Swift app.
pub fn read_text(p: &Path, limit: usize) -> Option<String> {
    let f = std::fs::File::open(p).ok()?;
    if f.metadata().ok()?.is_dir() {
        return None;
    }
    let mut data = Vec::new();
    f.take(limit as u64).read_to_end(&mut data).ok()?;
    if data[..data.len().min(4096)].contains(&0) {
        return None;
    }
    match String::from_utf8(data) {
        Ok(s) => Some(s),
        Err(e) => {
            let ue = e.utf8_error();
            let bytes = e.into_bytes();
            // Cut in the middle of a character by the limit: keep the valid part.
            if ue.error_len().is_none() && bytes.len() >= limit {
                return Some(String::from_utf8_lossy(&bytes[..ue.valid_up_to()]).into_owned());
            }
            Some(bytes.iter().map(|&b| b as char).collect())
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct Stats {
    pub files: usize,
    pub lines: usize,
    pub languages: Vec<(String, usize)>,
    pub directories: usize,
    pub bytes: u64,
    /// True when the walk stopped at the file limit.
    pub truncated: bool,
}

/// Walks the workspace (skipping dependency and build folders, never following symlinks) up to `limit` files.
/// Returns true when truncated.
pub fn walk(root: &Path, limit: usize, mut body: impl FnMut(&str, &Path, u64, i64)) -> bool {
    let mut n = 0usize;
    let it = walkdir::WalkDir::new(root).follow_links(false).min_depth(1).into_iter()
        .filter_entry(|e| !(e.file_type().is_dir() && (ignored_dir(&e.file_name().to_string_lossy()) || is_cache_dir(e.path()))));
    for e in it.filter_map(|e| e.ok()) {
        if e.file_type().is_dir() {
            continue;
        }
        let name = e.file_name().to_string_lossy();
        if IGNORED_FILES.contains(&name.as_ref()) {
            continue;
        }
        n += 1;
        if n > limit {
            return true;
        }
        let (size, mtime) = match e.metadata() {
            Ok(m) => {
                let t = m.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_nanos() as i64).unwrap_or(0);
                (m.len(), t)
            }
            Err(_) => (0, 0),
        };
        let rel = relative(&e.path().to_string_lossy(), &root.to_string_lossy());
        body(&rel, e.path(), size, mtime);
    }
    false
}

pub fn language(path: &str) -> Option<&'static str> {
    let ext = Path::new(path).extension()?.to_string_lossy().to_lowercase();
    Some(match ext.as_str() {
        "swift" => "Swift", "ts" | "tsx" => "TypeScript", "js" | "jsx" | "mjs" | "cjs" => "JavaScript", "py" => "Python", "rb" => "Ruby",
        "go" => "Go", "rs" => "Rust", "java" => "Java", "kt" => "Kotlin", "c" | "h" => "C", "m" | "mm" => "Objective-C",
        "cpp" | "cc" | "hpp" => "C++", "cs" => "C#", "php" => "PHP", "html" => "HTML", "css" | "scss" => "CSS", "vue" => "Vue",
        "svelte" => "Svelte", "md" => "Markdown", "json" => "JSON", "yml" | "yaml" => "YAML", "toml" => "TOML", "sql" => "SQL",
        "sh" | "zsh" => "Shell", "dart" => "Dart", "lua" => "Lua", "ex" | "exs" => "Elixir", "zig" => "Zig",
        _ => return None,
    })
}

/// Files, folders, bytes, languages; lines are counted in source files under 512 KB (up to 64 MB read in total).
pub fn stats(ws: &Path) -> Stats {
    let mut s = Stats::default();
    let mut langs: HashMap<&'static str, usize> = HashMap::new();
    let mut dirs: HashSet<String> = HashSet::new();
    let mut budget: u64 = 64 << 20;
    s.truncated = walk(ws, 40_000, |rel, path, size, _| {
        s.files += 1;
        s.bytes += size;
        if let Some(i) = rel.rfind('/') {
            dirs.insert(rel[..i].to_string());
        }
        if let Some(l) = language(rel) {
            *langs.entry(l).or_default() += 1;
            if size < 512 * 1024 && size <= budget {
                budget -= size;
                if let Ok(data) = std::fs::read(path) {
                    if !data.is_empty() {
                        s.lines += data.iter().filter(|&&b| b == b'\n').count() + usize::from(*data.last().unwrap() != b'\n');
                    }
                }
            }
        }
    });
    s.directories = dirs.len();
    let mut l: Vec<(String, usize)> = langs.into_iter().map(|(k, v)| (k.to_string(), v)).collect();
    l.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    s.languages = l;
    s
}

pub type Snapshot = BTreeMap<String, (u64, i64)>; // rel path -> (size, mtime ns)

pub fn snapshot(ws: &Path) -> Snapshot {
    let mut out = Snapshot::new();
    walk(ws, 60_000, |rel, _, size, mtime| {
        out.insert(rel.to_string(), (size, mtime));
    });
    out
}

/// Files created, modified or deleted between two snapshots: created text files get a `+` diff, modified files
/// in git repos get `git diff` output.
pub fn diff(before: &Snapshot, after: &Snapshot, ws: &Path) -> Vec<FileChange> {
    let mut changes = Vec::new();
    for (path, a) in after {
        match before.get(path) {
            Some(b) if b != a => changes.push(FileChange { path: path.clone(), kind: FileChangeKind::Modified, bytes_before: Some(b.0 as i64),
                bytes_after: Some(a.0 as i64), diff: None, source: "snapshot".into() }),
            Some(_) => {}
            None => changes.push(FileChange { path: path.clone(), kind: FileChangeKind::Created, bytes_before: None, bytes_after: Some(a.0 as i64),
                diff: None, source: "snapshot".into() }),
        }
    }
    for (path, b) in before {
        if !after.contains_key(path) {
            changes.push(FileChange { path: path.clone(), kind: FileChangeKind::Deleted, bytes_before: Some(b.0 as i64), bytes_after: None,
                diff: None, source: "snapshot".into() });
        }
    }
    changes.sort_by(|a, b| a.path.cmp(&b.path));
    let git = crate::git::is_repo(ws);
    for c in changes.iter_mut().take(200) {
        let size = c.bytes_after.unwrap_or(0);
        if c.kind == FileChangeKind::Created && size < 200_000 {
            if let Some(text) = read_text(&ws.join(&c.path), 400_000) {
                c.diff = Some(text.split('\n').take(400).map(|l| format!("+{l}")).collect::<Vec<_>>().join("\n"));
            }
        } else if c.kind == FileChangeKind::Modified && git && size < 400_000 {
            c.diff = git_diff(ws, &c.path);
        }
    }
    changes
}

fn git_diff(root: &Path, path: &str) -> Option<String> {
    let out = std::process::Command::new("/usr/bin/git")
        .arg("-C").arg(root).args(["diff", "--no-color", "--no-ext-diff", "--", path])
        .env("GIT_OPTIONAL_LOCKS", "0").stderr(std::process::Stdio::null()).output().ok()?;
    let data = &out.stdout[..out.stdout.len().min(80_000)];
    let s = String::from_utf8_lossy(data).into_owned();
    (!s.is_empty()).then_some(s)
}

pub fn relative(path: &str, root: &str) -> String {
    let root = root.trim_end_matches('/');
    match path.strip_prefix(root).and_then(|r| r.strip_prefix('/')) {
        Some(r) => r.to_string(),
        None => path.to_string(),
    }
}

// MARK: - runs (<workspace>/.tensile/runs/<id>.json)

fn runs_dir(ws: &Path) -> PathBuf { ws.join(".tensile").join("runs") }

/// The runs folder, only when it really is inside the workspace (a symlinked .tensile or runs pointing elsewhere
/// is refused so run files are never written outside the project).
fn safe_runs_dir(ws: &Path) -> Option<PathBuf> {
    let dir = runs_dir(ws);
    let real_ws = std::fs::canonicalize(ws).ok()?;
    let real = std::fs::canonicalize(&dir).ok()?;
    real.starts_with(&real_ws).then_some(dir)
}

/// Run ids are `yyyyMMdd-HHmmss-xxxxxx`: anything that could leave the folder is refused.
fn valid_id(id: &str) -> bool {
    !id.is_empty() && id.len() <= 128 && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

/// Creates .tensile/runs and its .gitignore.
pub fn prepare(ws: &Path) {
    let dir = ws.join(".tensile");
    let _ = std::fs::create_dir_all(dir.join("runs"));
    let ignore = dir.join(".gitignore");
    if std::fs::symlink_metadata(&ignore).is_err() {
        let _ = std::fs::write(&ignore, "*\n");
    }
}

/// Runs of a workspace, newest first; active ones from a quit app become cancelled.
pub fn load_runs(ws: &Path) -> Vec<Run> {
    let Ok(rd) = std::fs::read_dir(runs_dir(ws)) else { return vec![] };
    let mut runs: Vec<Run> = rd
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x == "json"))
        .filter_map(|p| serde_json::from_slice::<Run>(&std::fs::read(p).ok()?).ok())
        .map(|mut r| {
            if r.status.is_active() {
                r.status = crate::model::RunStatus::Cancelled;
                if r.error.is_none() {
                    r.error = Some("Interrupted (the app quit during the run)".into());
                }
            }
            r
        })
        .collect();
    runs.sort_by(|a, b| b.started_at.cmp(&a.started_at));
    runs
}

/// Writes `<workspace>/.tensile/runs/<id>.json` atomically (pretty, sorted keys, like JSONFile.write).
pub fn save_run(run: &Run) {
    let _ = try_save_run(run);
}

/// save_run with the error.
pub fn try_save_run(run: &Run) -> anyhow::Result<PathBuf> {
    anyhow::ensure!(valid_id(&run.id), "invalid run id {:?}", run.id);
    let ws = Path::new(&run.workspace_path);
    prepare(ws);
    let dir = safe_runs_dir(ws).ok_or_else(|| anyhow::anyhow!("{} is not inside the workspace", runs_dir(ws).display()))?;
    // to_value first: serde_json's Map sorts keys (Swift writes .sortedKeys).
    let value = serde_json::to_value(run)?;
    let data = serde_json::to_vec_pretty(&value)?;
    let url = dir.join(format!("{}.json", run.id));
    let tmp = dir.join(format!(".{}.json.tmp-{}", run.id, std::process::id()));
    std::fs::write(&tmp, data)?;
    if let Err(e) = std::fs::rename(&tmp, &url) {
        let _ = std::fs::remove_file(&tmp);
        return Err(e.into());
    }
    Ok(url)
}

pub fn delete_run(ws: &Path, id: &str) {
    if !valid_id(id) {
        return;
    }
    if let Some(dir) = safe_runs_dir(ws) {
        let _ = std::fs::remove_file(dir.join(format!("{id}.json")));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::RunStatus;
    use std::fs;

    #[test]
    fn list_dir_dirs_first_and_skips_caches() {
        let t = tempfile::tempdir().unwrap();
        for d in ["src", "node_modules", ".git", "target", "Assets"] { fs::create_dir(t.path().join(d)).unwrap(); }
        for f in ["b.txt", "a10.txt", "a2.txt", ".DS_Store"] { fs::write(t.path().join(f), "x").unwrap(); }
        let names: Vec<_> = list_dir(t.path()).into_iter().map(|e| (e.name, e.is_dir)).collect();
        assert_eq!(names, [("Assets".into(), true), ("src".into(), true), ("a2.txt".into(), false), ("a10.txt".into(), false), ("b.txt".into(), false)]);
    }

    #[test]
    fn list_dir_skips_tagged_build_caches() {
        let t = tempfile::tempdir().unwrap();
        fs::create_dir(t.path().join("target-app")).unwrap();
        fs::write(t.path().join("target-app/CACHEDIR.TAG"), "Signature: 8a477f597d28d172789f06886806bc55").unwrap();
        fs::create_dir(t.path().join("src")).unwrap();
        let names: Vec<_> = list_dir(t.path()).into_iter().map(|e| e.name).collect();
        assert_eq!(names, ["src"]);
    }

    #[test]
    fn read_text_rejects_binary_and_limits() {
        let t = tempfile::tempdir().unwrap();
        fs::write(t.path().join("b.bin"), [1u8, 0, 2]).unwrap();
        fs::write(t.path().join("a.txt"), "héllo world").unwrap();
        fs::write(t.path().join("l.txt"), [b'a', 0xE9, b'b']).unwrap();
        assert_eq!(read_text(&t.path().join("b.bin"), 100), None);
        assert_eq!(read_text(&t.path().join("a.txt"), 100).unwrap(), "héllo world");
        assert_eq!(read_text(&t.path().join("a.txt"), 2).unwrap(), "h"); // é cut in half
        assert_eq!(read_text(&t.path().join("l.txt"), 100).unwrap(), "aéb"); // Latin-1 fallback
        assert_eq!(read_text(&t.path().join("missing"), 100), None);
    }

    #[test]
    fn stats_counts_files_lines_languages() {
        let t = tempfile::tempdir().unwrap();
        fs::create_dir_all(t.path().join("src")).unwrap();
        fs::create_dir_all(t.path().join("node_modules/x")).unwrap();
        fs::write(t.path().join("src/main.rs"), "fn main() {\n}\n").unwrap();
        fs::write(t.path().join("src/lib.rs"), "a\nb\nc").unwrap();
        fs::write(t.path().join("index.html"), "<p>\n").unwrap();
        fs::write(t.path().join("node_modules/x/i.js"), "x\n").unwrap();
        let s = stats(t.path());
        assert_eq!(s.files, 3);
        assert_eq!(s.lines, 6);
        assert_eq!(s.directories, 1);
        assert_eq!(s.languages, [("Rust".to_string(), 2), ("HTML".to_string(), 1)]);
    }

    #[test]
    fn snapshot_and_diff() {
        let t = tempfile::tempdir().unwrap();
        let ws = t.path();
        fs::write(ws.join("keep.txt"), "same").unwrap();
        fs::write(ws.join("edit.txt"), "one").unwrap();
        fs::write(ws.join("gone.txt"), "bye").unwrap();
        fs::create_dir_all(ws.join(".tensile/runs")).unwrap();
        fs::write(ws.join(".tensile/runs/x.json"), "{}").unwrap();
        let before = snapshot(ws);
        assert_eq!(before.keys().cloned().collect::<Vec<_>>(), ["edit.txt", "gone.txt", "keep.txt"]);
        std::thread::sleep(std::time::Duration::from_millis(20));
        fs::write(ws.join("edit.txt"), "one two").unwrap();
        fs::remove_file(ws.join("gone.txt")).unwrap();
        fs::create_dir_all(ws.join("src")).unwrap();
        fs::write(ws.join("src/new.js"), "a\nb").unwrap();
        fs::write(ws.join(".tensile/runs/y.json"), "{}").unwrap();
        let changes = diff(&before, &snapshot(ws), ws);
        let summary: Vec<_> = changes.iter().map(|c| (c.path.as_str(), c.kind)).collect();
        assert_eq!(summary, [("edit.txt", FileChangeKind::Modified), ("gone.txt", FileChangeKind::Deleted), ("src/new.js", FileChangeKind::Created)]);
        assert_eq!(changes[0].bytes_before, Some(3));
        assert_eq!(changes[0].bytes_after, Some(7));
        assert_eq!(changes[2].diff.as_deref(), Some("+a\n+b"));
        assert!(changes.iter().all(|c| c.source == "snapshot"));
    }

    #[test]
    fn diff_uses_git_for_modified_files_in_repos() {
        let t = tempfile::tempdir().unwrap();
        let ws = t.path();
        let git = |args: &[&str]| assert!(std::process::Command::new("/usr/bin/git").arg("-C").arg(ws).args(args).output().unwrap().status.success());
        git(&["init", "-q", "-b", "main"]);
        git(&["config", "user.email", "t@e.com"]);
        git(&["config", "user.name", "T"]);
        git(&["config", "commit.gpgsign", "false"]);
        fs::write(ws.join("a.txt"), "hello\n").unwrap();
        git(&["add", "-A"]);
        git(&["commit", "-qm", "init"]);
        let before = snapshot(ws);
        fs::write(ws.join("a.txt"), "hello\nworld\n").unwrap();
        let c = diff(&before, &snapshot(ws), ws);
        assert_eq!(c.len(), 1);
        assert!(c[0].diff.as_deref().unwrap().contains("+world"));
    }

    #[test]
    fn relative_paths() {
        assert_eq!(relative("/a/b/c.txt", "/a"), "b/c.txt");
        assert_eq!(relative("/a/b/c.txt", "/a/"), "b/c.txt");
        assert_eq!(relative("/ab/c.txt", "/a"), "/ab/c.txt");
    }

    #[test]
    fn prepare_writes_gitignore_star() {
        let t = tempfile::tempdir().unwrap();
        prepare(t.path());
        assert!(t.path().join(".tensile/runs").is_dir());
        assert_eq!(fs::read_to_string(t.path().join(".tensile/.gitignore")).unwrap(), "*\n");
        fs::write(t.path().join(".tensile/.gitignore"), "custom\n").unwrap();
        prepare(t.path());
        assert_eq!(fs::read_to_string(t.path().join(".tensile/.gitignore")).unwrap(), "custom\n");
    }

    fn fixture() -> String { fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/swift_run.json")).unwrap() }

    #[test]
    fn load_runs_reads_swift_run_files_and_round_trips() {
        let t = tempfile::tempdir().unwrap();
        let ws = t.path();
        prepare(ws);
        let swift = fixture();
        fs::write(ws.join(".tensile/runs/20261127-013302-50f7ec.json"), &swift).unwrap();
        // an older run left "running" by a quit app
        let mut v: serde_json::Value = serde_json::from_str(&swift).unwrap();
        v["id"] = "20261120-000000-aaaaaa".into();
        v["status"] = "running".into();
        v["startedAt"] = "2026-11-20T00:00:00Z".into();
        v.as_object_mut().unwrap().remove("error");
        fs::write(ws.join(".tensile/runs/20261120-000000-aaaaaa.json"), v.to_string()).unwrap();
        fs::write(ws.join(".tensile/runs/broken.json"), "{not json").unwrap();
        fs::write(ws.join(".tensile/runs/notes.txt"), "x").unwrap();

        let runs = load_runs(ws);
        assert_eq!(runs.len(), 2);
        let r = &runs[0];
        assert_eq!(r.id, "20261127-013302-50f7ec");
        assert_eq!(r.status, RunStatus::Succeeded);
        assert_eq!(r.prompt, "What exact sentence did you put in README.md? Answer with the sentence only.");
        assert_eq!(r.thread_id.as_deref(), Some("20261127-013251-0fdd01"));
        assert_eq!(r.cost_usd, Some(0.0106798));
        assert_eq!(r.api_calls.len(), 1);
        assert_eq!(r.raw_lines.len(), 18);
        assert_eq!(runs[1].status, RunStatus::Cancelled);
        assert_eq!(runs[1].error.as_deref(), Some("Interrupted (the app quit during the run)"));

        // save_run writes a file that loads back identically, with every key Swift's decoder needs
        let mut copy = r.clone();
        copy.workspace_path = ws.to_string_lossy().into_owned();
        copy.id = "20261201-101010-bbbbbb".into();
        copy.started_at = "2026-12-01T10:10:10Z".parse().unwrap();
        save_run(&copy);
        let written = fs::read_to_string(ws.join(".tensile/runs/20261201-101010-bbbbbb.json")).unwrap();
        let wv: serde_json::Value = serde_json::from_str(&written).unwrap();
        let sv: serde_json::Value = serde_json::from_str(&swift).unwrap();
        for k in sv.as_object().unwrap().keys() {
            assert!(wv.get(k).is_some(), "missing key {k}");
        }
        assert_eq!(wv["startedAt"], "2026-12-01T10:10:10Z"); // no fractional seconds (Swift's .iso8601)
        assert_eq!(wv["endedAt"], sv["endedAt"]);
        let back = load_runs(ws);
        assert_eq!(back.len(), 3);
        assert_eq!(back[0], copy);

        delete_run(ws, "20261201-101010-bbbbbb");
        delete_run(ws, "../../etc/passwd");
        assert_eq!(load_runs(ws).len(), 2);
    }

    #[test]
    fn save_run_refuses_bad_ids_and_symlinked_runs_folders() {
        let t = tempfile::tempdir().unwrap();
        let outside = tempfile::tempdir().unwrap();
        let ws = t.path().join("ws");
        fs::create_dir_all(ws.join(".tensile")).unwrap();
        std::os::unix::fs::symlink(outside.path(), ws.join(".tensile/runs")).unwrap();
        let mut run: Run = serde_json::from_str(&fixture()).unwrap();
        run.workspace_path = ws.to_string_lossy().into_owned();
        assert!(try_save_run(&run).is_err());
        assert_eq!(fs::read_dir(outside.path()).unwrap().count(), 0);
        let ws2 = t.path().join("ws2");
        fs::create_dir_all(&ws2).unwrap();
        run.workspace_path = ws2.to_string_lossy().into_owned();
        run.id = "../evil".into();
        assert!(try_save_run(&run).is_err());
        run.id = "20261201-000000-cccccc".into();
        assert!(try_save_run(&run).is_ok());
    }
}
