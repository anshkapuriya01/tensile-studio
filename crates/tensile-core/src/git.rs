//! git through the git CLI: status, diff, stage, commit, push, pull, log, branches, clone (`--` before URLs).
//! Port of Git.swift (status/numstat/diff parsing, actions) plus the `gh` helpers studioctl uses.
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::Duration;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct GitFile {
    pub path: String,
    pub label: String,
    pub staged: bool,
    pub unstaged: bool,
    pub additions: Option<i64>,
    pub deletions: Option<i64>,
    /// Index (staged) and worktree status letters, as in `git status --porcelain`.
    pub x: char,
    pub y: char,
    /// The old path of a rename or copy.
    pub orig_path: Option<String>,
}

impl GitFile {
    /// Builds a file entry from porcelain status letters (label, staged and unstaged derived like Swift's).
    pub fn new(path: &str, x: char, y: char, orig_path: Option<String>) -> GitFile {
        let untracked = x == '?';
        let conflicted = x == 'U' || y == 'U' || (x == 'A' && y == 'A') || (x == 'D' && y == 'D');
        let staged = !untracked && x != ' ';
        let unstaged = untracked || y != ' ';
        let label = if conflicted {
            "conflict"
        } else if untracked {
            "new"
        } else {
            match if staged { x } else { y } {
                'A' => "added",
                'D' => "deleted",
                'R' => "renamed",
                'C' => "copied",
                _ => "modified",
            }
        };
        GitFile { path: path.into(), label: label.into(), staged, unstaged, additions: None, deletions: None, x, y, orig_path }
    }
    pub fn untracked(&self) -> bool { self.x == '?' }
    pub fn conflicted(&self) -> bool { self.label == "conflict" }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct GitStatus {
    pub is_repo: bool,
    pub branch: String,
    pub upstream: Option<String>,
    pub ahead: i64,
    pub behind: i64,
    pub remote_url: Option<String>,
    pub files: Vec<GitFile>,
    /// False before the first commit (`No commits yet on main`).
    pub has_commits: bool,
}

impl GitStatus {
    pub fn staged(&self) -> Vec<&GitFile> { self.files.iter().filter(|f| f.staged).collect() }
    pub fn unstaged(&self) -> Vec<&GitFile> { self.files.iter().filter(|f| !f.staged || f.y != ' ').collect() }
    pub fn is_github(&self) -> bool { self.remote_url.as_deref().is_some_and(|r| r.contains("github.com")) }
    /// `owner/name` for a GitHub remote.
    pub fn github_slug(&self) -> Option<String> { github_slug(self.remote_url.as_deref()?) }
}

/// `owner/name` from a GitHub remote URL (ssh or https).
pub fn github_slug(remote: &str) -> Option<String> {
    let i = remote.find("github.com")?;
    let mut rest = remote[i + "github.com".len()..].trim_matches(|c| c == ':' || c == '/').to_string();
    if rest.ends_with(".git") {
        rest.truncate(rest.len() - 4);
    }
    if rest.is_empty() { None } else { Some(rest) }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct GitCommit { pub hash: String, pub short: String, pub subject: String, pub author: String, pub date: String }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DiffLineKind { Context, Add, Del, Hunk, Meta }

#[derive(Clone, Debug, PartialEq)]
pub struct DiffLine { pub kind: DiffLineKind, pub text: String, pub old_no: Option<i64>, pub new_no: Option<i64> }

#[derive(Clone, Debug, Default, PartialEq)]
pub struct FileDiff {
    pub path: String,
    pub old_path: Option<String>,
    pub lines: Vec<DiffLine>,
    pub binary: bool,
    pub is_new: bool,
    pub is_deleted: bool,
}

impl FileDiff {
    pub fn additions(&self) -> usize { self.lines.iter().filter(|l| l.kind == DiffLineKind::Add).count() }
    pub fn deletions(&self) -> usize { self.lines.iter().filter(|l| l.kind == DiffLineKind::Del).count() }
}

// MARK: - running git

const GIT: &str = "/usr/bin/git";

/// Output of one git (or gh) invocation.
#[derive(Clone, Debug, Default)]
pub struct GitOutput { pub stdout: String, pub stderr: String, pub code: i32, pub launch_error: Option<String> }
impl GitOutput { pub fn ok(&self) -> bool { self.code == 0 && self.launch_error.is_none() } }

async fn exec(program: &str, args: &[String], cwd: Option<&Path>, env: &[(&str, &str)], stdin: Option<&str>, timeout: f64) -> GitOutput {
    use std::process::Stdio;
    use tokio::io::AsyncWriteExt;
    let mut cmd = tokio::process::Command::new(program);
    cmd.args(args).env_remove("NODE_ENV").stdout(Stdio::piped()).stderr(Stdio::piped()).kill_on_drop(true);
    cmd.stdin(if stdin.is_some() { Stdio::piped() } else { Stdio::null() });
    for (k, v) in env {
        cmd.env(k, v);
    }
    if let Some(c) = cwd {
        cmd.current_dir(c);
    }
    let mut child = match cmd.spawn() {
        Ok(c) => c,
        Err(e) => return GitOutput { code: -1, launch_error: Some(format!("{program}: {e}")), ..Default::default() },
    };
    if let (Some(s), Some(mut pipe)) = (stdin, child.stdin.take()) {
        let data = s.as_bytes().to_vec();
        tokio::spawn(async move {
            let _ = pipe.write_all(&data).await;
            let _ = pipe.shutdown().await;
        });
    }
    match tokio::time::timeout(Duration::from_secs_f64(timeout), child.wait_with_output()).await {
        Ok(Ok(o)) => GitOutput {
            stdout: String::from_utf8_lossy(&o.stdout).into_owned(),
            stderr: String::from_utf8_lossy(&o.stderr).into_owned(),
            code: o.status.code().unwrap_or(-1),
            launch_error: None,
        },
        Ok(Err(e)) => GitOutput { code: -1, launch_error: Some(e.to_string()), ..Default::default() },
        Err(_) => GitOutput { code: -1, launch_error: Some(format!("timed out after {timeout:.0}s")), ..Default::default() },
    }
}

const GIT_ENV: [(&str, &str); 3] = [("GIT_TERMINAL_PROMPT", "0"), ("GIT_OPTIONAL_LOCKS", "0"), ("LC_ALL", "C")];

/// `git -C <dir> <args>` with prompts disabled.
pub async fn run(args: &[&str], dir: &Path, timeout: f64, stdin: Option<&str>) -> GitOutput {
    let mut full = vec!["-C".to_string(), dir.to_string_lossy().into_owned()];
    full.extend(args.iter().map(|s| s.to_string()));
    exec(GIT, &full, Some(dir), &GIT_ENV, stdin, timeout).await
}

fn check(r: &GitOutput, what: &str) -> Result<(), String> {
    if let Some(e) = &r.launch_error {
        return Err(format!("{what} failed: {e}"));
    }
    if r.ok() {
        return Ok(());
    }
    let msg = if r.stderr.trim().is_empty() { r.stdout.trim() } else { r.stderr.trim() };
    let lines: Vec<&str> = msg.lines().collect();
    let tail = lines[lines.len().saturating_sub(4)..].join(" ");
    Err(format!("{what} failed: {tail}"))
}

pub fn is_repo(dir: &Path) -> bool { dir.join(".git").exists() }

// MARK: - status

pub async fn status(ws: &Path) -> GitStatus {
    let mut s = GitStatus { has_commits: true, ..Default::default() };
    if !is_repo(ws) {
        return GitStatus::default();
    }
    s.is_repo = true;
    let r = run(&["status", "--porcelain=v1", "-z", "-b", "--untracked-files=all"], ws, 20.0, None).await;
    s = parse_status(&r.stdout, s);
    let (unstaged, staged, remote) = tokio::join!(
        run(&["diff", "--numstat", "-z"], ws, 20.0, None),
        run(&["diff", "--cached", "--numstat", "-z"], ws, 20.0, None),
        run(&["remote", "get-url", "origin"], ws, 5.0, None),
    );
    let counts = merge_numstat(parse_numstat(&unstaged.stdout), parse_numstat(&staged.stdout));
    for f in s.files.iter_mut() {
        if let Some(&(a, d)) = counts.get(&f.path) {
            f.additions = Some(a);
            f.deletions = Some(d);
        } else if f.untracked() {
            if let Some(text) = crate::workspace::read_text(&ws.join(&f.path), 300_000) {
                let n = if text.is_empty() { 0 } else { text.matches('\n').count() + usize::from(!text.ends_with('\n')) };
                f.additions = Some(n as i64);
                f.deletions = Some(0);
            }
        }
    }
    if remote.ok() {
        s.remote_url = Some(remote.stdout.trim().to_string());
    }
    s
}

/// Parses `git status --porcelain=v1 -z -b` into `base`.
pub fn parse_status(raw: &str, base: GitStatus) -> GitStatus {
    let mut s = base;
    let mut parts: Vec<&str> = raw.split('\0').filter(|p| !p.is_empty()).collect();
    if let Some(first) = parts.first().copied() {
        if let Some(h) = first.strip_prefix("## ") {
            parts.remove(0);
            let mut head = h.to_string();
            for p in ["No commits yet on ", "Initial commit on "] {
                if let Some(rest) = head.strip_prefix(p) {
                    s.has_commits = false;
                    head = rest.to_string();
                }
            }
            let mut tracking = String::new();
            if let Some(i) = head.find(" [") {
                tracking = head[i + 2..].replace(']', "");
                head.truncate(i);
            }
            if let Some(i) = head.find("...") {
                s.branch = head[..i].to_string();
                s.upstream = Some(head[i + 3..].to_string());
            } else {
                s.branch = head;
            }
            for piece in tracking.split(',') {
                let p = piece.trim();
                if let Some(n) = p.strip_prefix("ahead ") {
                    s.ahead = n.trim().parse().unwrap_or(0);
                }
                if let Some(n) = p.strip_prefix("behind ") {
                    s.behind = n.trim().parse().unwrap_or(0);
                }
            }
        }
    }
    let mut files = Vec::new();
    let mut i = 0;
    while i < parts.len() {
        let entry = parts[i];
        i += 1;
        let chars: Vec<char> = entry.chars().collect();
        if chars.len() < 4 {
            continue;
        }
        let (x, y) = (chars[0], chars[1]);
        let path: String = chars[3..].iter().collect();
        let mut orig = None;
        if (x == 'R' || x == 'C') && i < parts.len() {
            orig = Some(parts[i].to_string());
            i += 1;
        }
        files.push(GitFile::new(&path, x, y, orig));
    }
    files.sort_by(|a, b| natural_cmp(&a.path, &b.path));
    s.files = files;
    s
}

/// `git diff --numstat -z`: "added\tdeleted\tpath\0" or for renames "added\tdeleted\t\0old\0new\0".
pub fn parse_numstat(raw: &str) -> HashMap<String, (i64, i64)> {
    let mut out = HashMap::new();
    let parts: Vec<&str> = raw.split('\0').collect();
    let mut i = 0;
    while i < parts.len() {
        let fields: Vec<&str> = parts[i].split('\t').collect();
        i += 1;
        if fields.len() < 3 {
            continue;
        }
        let a = fields[0].parse().unwrap_or(0);
        let d = fields[1].parse().unwrap_or(0);
        let mut path = fields[2].to_string();
        if path.is_empty() && i + 1 < parts.len() {
            path = parts[i + 1].to_string();
            i += 2;
        }
        out.insert(path, (a, d));
    }
    out
}

pub fn merge_numstat(a: HashMap<String, (i64, i64)>, b: HashMap<String, (i64, i64)>) -> HashMap<String, (i64, i64)> {
    let mut out = a;
    for (k, v) in b {
        let e = out.entry(k).or_insert((0, 0));
        e.0 += v.0;
        e.1 += v.1;
    }
    out
}

/// Finder-like ordering: case-insensitive, digit runs compared by value (localizedStandardCompare).
pub fn natural_cmp(a: &str, b: &str) -> std::cmp::Ordering {
    use std::cmp::Ordering;
    let (a, b): (Vec<char>, Vec<char>) = (a.to_lowercase().chars().collect(), b.to_lowercase().chars().collect());
    let (mut i, mut j) = (0, 0);
    while i < a.len() && j < b.len() {
        if a[i].is_ascii_digit() && b[j].is_ascii_digit() {
            let si = i;
            while i < a.len() && a[i].is_ascii_digit() { i += 1; }
            let sj = j;
            while j < b.len() && b[j].is_ascii_digit() { j += 1; }
            let na: String = a[si..i].iter().collect::<String>().trim_start_matches('0').to_string();
            let nb: String = b[sj..j].iter().collect::<String>().trim_start_matches('0').to_string();
            let o = na.len().cmp(&nb.len()).then_with(|| na.cmp(&nb));
            if o != Ordering::Equal { return o; }
        } else {
            let o = a[i].cmp(&b[j]);
            if o != Ordering::Equal { return o; }
            i += 1;
            j += 1;
        }
    }
    (a.len() - i).cmp(&(b.len() - j))
}

// MARK: - diffs

/// Unified diff text for one file against HEAD (staged and unstaged together); untracked files show every line
/// as added.
pub async fn diff(ws: &Path, file: &GitFile) -> String {
    if file.untracked() {
        let Some(text) = crate::workspace::read_text(&ws.join(&file.path), 600_000) else {
            return format!("Binary files /dev/null and b/{} differ\n", file.path);
        };
        let mut lines: Vec<&str> = text.split('\n').collect();
        if lines.last() == Some(&"") { lines.pop(); }
        let mut out = format!("diff --git a/{p} b/{p}\nnew file mode 100644\n--- /dev/null\n+++ b/{p}\n@@ -0,0 +1,{} @@\n", lines.len(), p = file.path);
        for l in lines.iter().take(4000) {
            out.push('+');
            out.push_str(l);
            out.push('\n');
        }
        return out;
    }
    let mut args = vec!["diff", "--no-color", "--no-ext-diff", "-M", "HEAD", "--", file.path.as_str()];
    if let Some(o) = &file.orig_path { args.push(o.as_str()); }
    let r = run(&args, ws, 30.0, None).await;
    if r.ok() && !r.stdout.is_empty() {
        return r.stdout;
    }
    // No HEAD yet (first commit): compare the index with the empty tree.
    run(&["diff", "--no-color", "--no-ext-diff", "--cached", "--", file.path.as_str()], ws, 30.0, None).await.stdout
}

/// The diff of one file, parsed into numbered lines.
pub async fn file_diff(ws: &Path, file: &GitFile) -> FileDiff {
    if file.untracked() {
        let Some(text) = crate::workspace::read_text(&ws.join(&file.path), 600_000) else {
            return FileDiff { path: file.path.clone(), binary: true, is_new: true, ..Default::default() };
        };
        let mut lines: Vec<&str> = text.split('\n').collect();
        if lines.last() == Some(&"") { lines.pop(); }
        let mut dl = vec![DiffLine { kind: DiffLineKind::Hunk, text: format!("@@ new file, {} lines @@", lines.len()), old_no: None, new_no: None }];
        dl.extend(lines.iter().take(4000).enumerate().map(|(i, l)| DiffLine { kind: DiffLineKind::Add, text: l.to_string(), old_no: None, new_no: Some(i as i64 + 1) }));
        return FileDiff { path: file.path.clone(), lines: dl, is_new: true, ..Default::default() };
    }
    let text = diff(ws, file).await;
    parse_diff(&text, 6000).into_iter().next().unwrap_or(FileDiff { path: file.path.clone(), ..Default::default() })
}

/// Splits unified diff output (git diff, gh pr diff) into files with numbered lines.
pub fn parse_diff(text: &str, line_limit: usize) -> Vec<FileDiff> {
    let mut files = Vec::new();
    let mut cur: Option<FileDiff> = None;
    let (mut old_no, mut new_no) = (0i64, 0i64);
    fn has_hunk(f: &FileDiff) -> bool { f.lines.iter().any(|l| l.kind == DiffLineKind::Hunk) }
    for line in text.split('\n') {
        if let Some(p) = line.strip_prefix("diff --git ") {
            if let Some(c) = cur.take() { files.push(c); }
            let path = p.find(" b/").map(|i| p[i + 3..].to_string()).unwrap_or_else(|| p.to_string());
            cur = Some(FileDiff { path, ..Default::default() });
            continue;
        }
        let Some(c) = cur.as_mut() else {
            // Diff without "diff --git" headers (plain `diff -u` output).
            if line.starts_with("--- ") {
                let mut f = FileDiff::default();
                handle_header(line, &mut f);
                cur = Some(f);
            }
            continue;
        };
        if line.starts_with("@@") {
            let nums: Vec<&str> = line.split(' ').filter(|s| !s.is_empty()).collect();
            if nums.len() >= 3 {
                old_no = nums[1].get(1..).and_then(|s| s.split(',').next()).and_then(|s| s.parse().ok()).unwrap_or(0);
                new_no = nums[2].get(1..).and_then(|s| s.split(',').next()).and_then(|s| s.parse().ok()).unwrap_or(0);
            }
            c.lines.push(DiffLine { kind: DiffLineKind::Hunk, text: line.into(), old_no: None, new_no: None });
        } else if line.starts_with("--- ") || line.starts_with("+++ ") {
            if has_hunk(c) { append(line, c, &mut old_no, &mut new_no, line_limit) } else { handle_header(line, c) }
        } else if line.starts_with("Binary files") {
            c.binary = true;
        } else if line.starts_with("new file mode") {
            c.is_new = true;
        } else if line.starts_with("deleted file mode") {
            c.is_deleted = true;
        } else if let Some(o) = line.strip_prefix("rename from ") {
            c.old_path = Some(o.into());
        } else if ["index ", "similarity ", "rename to ", "old mode", "new mode"].iter().any(|p| line.starts_with(p)) {
            continue;
        } else if has_hunk(c) {
            append(line, c, &mut old_no, &mut new_no, line_limit);
        }
    }
    if let Some(c) = cur.take() { files.push(c); }
    files
}

fn handle_header(line: &str, f: &mut FileDiff) {
    let p = &line[4..];
    if line.starts_with("+++ ") && p != "/dev/null" { f.path = p.strip_prefix("b/").unwrap_or(p).into(); }
    if line.starts_with("--- ") && p != "/dev/null" && f.path.is_empty() { f.path = p.strip_prefix("a/").unwrap_or(p).into(); }
    if line.starts_with("--- ") && p == "/dev/null" { f.is_new = true; }
    if line.starts_with("+++ ") && p == "/dev/null" { f.is_deleted = true; }
}

fn append(line: &str, f: &mut FileDiff, old_no: &mut i64, new_no: &mut i64, limit: usize) {
    if f.lines.len() >= limit { return; }
    if let Some(t) = line.strip_prefix('+') {
        f.lines.push(DiffLine { kind: DiffLineKind::Add, text: t.into(), old_no: None, new_no: Some(*new_no) });
        *new_no += 1;
    } else if let Some(t) = line.strip_prefix('-') {
        f.lines.push(DiffLine { kind: DiffLineKind::Del, text: t.into(), old_no: Some(*old_no), new_no: None });
        *old_no += 1;
    } else if line.starts_with('\\') {
        f.lines.push(DiffLine { kind: DiffLineKind::Meta, text: line.into(), old_no: None, new_no: None });
    } else if let Some(t) = line.strip_prefix(' ') {
        f.lines.push(DiffLine { kind: DiffLineKind::Context, text: t.into(), old_no: Some(*old_no), new_no: Some(*new_no) });
        *old_no += 1;
        *new_no += 1;
    }
}

// MARK: - history and branches

pub async fn log(ws: &Path, limit: usize) -> Vec<GitCommit> {
    let n = format!("-{limit}");
    let r = run(&["log", &n, "--format=%H%x1f%s%x1f%an%x1f%ct"], ws, 15.0, None).await;
    if !r.ok() { return vec![]; }
    r.stdout.lines().filter_map(|l| {
        let f: Vec<&str> = l.split('\u{1f}').collect();
        if f.len() != 4 { return None; }
        let ts: i64 = f[3].trim().parse().unwrap_or(0);
        let date = chrono::DateTime::from_timestamp(ts, 0).map(|d| d.to_rfc3339_opts(chrono::SecondsFormat::Secs, true)).unwrap_or_default();
        Some(GitCommit { hash: f[0].into(), short: f[0].chars().take(7).collect(), subject: f[1].into(), author: f[2].into(), date })
    }).collect()
}

pub async fn branches(ws: &Path) -> Vec<String> {
    let r = run(&["branch", "--format=%(refname:short)"], ws, 10.0, None).await;
    r.stdout.lines().filter(|l| !l.is_empty()).map(String::from).collect()
}

pub async fn checkout(ws: &Path, branch: &str, create: bool) -> Result<(), String> {
    // A name starting with "-" would be read as an option (git refuses such branch names anyway).
    if branch.is_empty() || branch.starts_with('-') { return Err("That isn't a valid branch name.".into()); }
    let args: Vec<&str> = if create { vec!["checkout", "-b", branch] } else { vec!["checkout", branch] };
    check(&run(&args, ws, 60.0, None).await, if create { "Creating branch" } else { "Switching branch" })
}

pub async fn default_branch(ws: &Path) -> String {
    let r = run(&["symbolic-ref", "--short", "refs/remotes/origin/HEAD"], ws, 5.0, None).await;
    let s = r.stdout.trim();
    if r.ok() {
        if let Some(i) = s.find('/') { return s[i + 1..].to_string(); }
    }
    let names = branches(ws).await;
    if names.iter().any(|n| n == "main") { "main".into() }
    else if names.iter().any(|n| n == "master") { "master".into() }
    else { names.first().cloned().unwrap_or_else(|| "main".into()) }
}

async fn has_commits(ws: &Path) -> bool { run(&["rev-parse", "--verify", "-q", "HEAD"], ws, 5.0, None).await.ok() }

// MARK: - actions

pub async fn stage(ws: &Path, paths: &[String]) -> Result<(), String> {
    if paths.is_empty() { return Ok(()); }
    let mut args = vec!["add", "-A", "--"];
    args.extend(paths.iter().map(String::as_str));
    check(&run(&args, ws, 60.0, None).await, "Staging")
}

pub async fn unstage(ws: &Path, paths: &[String]) -> Result<(), String> {
    if paths.is_empty() { return Ok(()); }
    let mut args: Vec<&str> = if has_commits(ws).await { vec!["reset", "-q", "HEAD", "--"] } else { vec!["rm", "-q", "--cached", "-r", "--"] };
    args.extend(paths.iter().map(String::as_str));
    check(&run(&args, ws, 60.0, None).await, "Unstaging")
}

/// Throws away local changes to tracked files (`git checkout HEAD -- paths`). Untracked files are left alone
/// (the Swift app moves them to the Trash; callers decide).
pub async fn discard(ws: &Path, paths: &[String]) -> Result<(), String> {
    if paths.is_empty() { return Ok(()); }
    let mut args = vec!["checkout", "HEAD", "--"];
    args.extend(paths.iter().map(String::as_str));
    check(&run(&args, ws, 60.0, None).await, "Discarding")
}

/// Commits what is staged; if nothing is staged, commits every change. Returns the short hash.
pub async fn commit(ws: &Path, message: &str) -> Result<String, String> {
    let st = status(ws).await;
    commit_with(ws, message, st.staged().is_empty()).await
}

/// Commits (staging everything first when `all`); returns the short hash. The message goes through stdin.
pub async fn commit_with(ws: &Path, message: &str, all: bool) -> Result<String, String> {
    if all { check(&run(&["add", "-A"], ws, 60.0, None).await, "Staging")?; }
    check(&run(&["commit", "-q", "-F", "-"], ws, 60.0, Some(message)).await, "Commit")?;
    Ok(run(&["rev-parse", "--short", "HEAD"], ws, 5.0, None).await.stdout.trim().to_string())
}

/// Pushes the current branch (setting `origin/<branch>` as upstream when there is none yet).
pub async fn push(ws: &Path) -> Result<String, String> {
    let st = status(ws).await;
    let set_upstream = st.upstream.is_none();
    let args: Vec<&str> = if set_upstream { vec!["push", "-u", "origin", st.branch.as_str()] } else { vec!["push"] };
    let r = run(&args, ws, 180.0, None).await;
    if !r.ok() && ["could not read Username", "Authentication failed", "terminal prompts disabled"].iter().any(|p| r.stderr.contains(p)) {
        return Err("GitHub refused the push: git has no credentials. Run `gh auth setup-git` once (Settings › GitHub has a button), then push again.".into());
    }
    check(&r, "Push")?;
    Ok(format!("{}{}", r.stdout, r.stderr).trim().to_string())
}

pub async fn pull(ws: &Path) -> Result<String, String> {
    let r = run(&["pull", "--ff-only"], ws, 180.0, None).await;
    if !r.ok() && (r.stderr.contains("Not possible to fast-forward") || r.stderr.contains("diverging")) {
        return Err("Your branch and the remote have both changed. Pull with a merge in Terminal (`git pull --no-rebase`) and resolve any conflicts.".into());
    }
    check(&r, "Pull")?;
    Ok(r.stdout.trim().to_string())
}

pub async fn fetch(ws: &Path) { run(&["fetch", "--quiet", "--prune"], ws, 90.0, None).await; }

pub async fn init(ws: &Path) -> Result<(), String> { check(&run(&["init", "-b", "main"], ws, 60.0, None).await, "git init") }

/// `--` so a "URL" like `--upload-pack=<cmd>` is never read as an option (it runs <cmd>).
pub fn clone_args(url: &str, into: &Path) -> Vec<String> {
    vec!["clone".into(), "--".into(), url.into(), into.to_string_lossy().into_owned()]
}

/// Clones `url` into the folder `into` (which must not exist or be empty); returns the folder.
pub async fn clone(url: &str, into: &Path) -> Result<PathBuf, String> {
    if let Some(parent) = into.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let r = exec(GIT, &clone_args(url, into), None, &GIT_ENV, None, 900.0).await;
    check(&r, "Clone")?;
    Ok(into.to_path_buf())
}

// MARK: - GitHub through the gh CLI

pub mod github {
    use super::*;

    fn gh_path() -> Option<String> {
        if let Ok(p) = std::env::var("PATH") {
            for d in p.split(':') {
                let c = Path::new(d).join("gh");
                if c.is_file() { return Some(c.to_string_lossy().into_owned()); }
            }
        }
        ["/opt/homebrew/bin/gh", "/usr/local/bin/gh"].iter().find(|p| Path::new(p).is_file()).map(|s| s.to_string())
    }

    async fn gh(args: &[&str], dir: Option<&Path>, timeout: f64) -> GitOutput {
        let Some(gh) = gh_path() else {
            return GitOutput { code: -1, launch_error: Some("The GitHub CLI (gh) is not installed. Install it from Library › Tools.".into()), ..Default::default() };
        };
        let args: Vec<String> = args.iter().map(|s| s.to_string()).collect();
        exec(&gh, &args, dir, &[("GH_PROMPT_DISABLED", "1"), ("NO_COLOR", "1"), ("GH_NO_UPDATE_NOTIFIER", "1")], None, timeout).await
    }

    /// The signed-in login, or None when gh is missing or signed out.
    pub async fn login() -> Option<String> {
        let r = gh(&["api", "user", "--jq", ".login"], None, 15.0).await;
        let s = r.stdout.trim();
        (r.ok() && !s.is_empty()).then(|| s.to_string())
    }

    /// Pull requests of the repo as raw JSON objects (number, title, state, headRefName, url...).
    pub async fn pull_requests(ws: &Path) -> Result<Vec<serde_json::Value>, String> {
        let r = gh(&["pr", "list", "--state", "all", "--limit", "40", "--json",
                     "number,title,state,headRefName,baseRefName,url,author,isDraft,additions,deletions,changedFiles,updatedAt,reviewDecision"], Some(ws), 30.0).await;
        if let Some(e) = r.launch_error { return Err(e); }
        check(&r, "Loading pull requests")?;
        serde_json::from_str(&r.stdout).map_err(|e| e.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn parse_status_branch_and_files() {
        let raw = "## main...origin/main [ahead 2, behind 1]\0 M src/a.ts\0A  new.txt\0?? notes/todo.md\0R  b.txt\0a.txt\0";
        let s = parse_status(raw, GitStatus::default());
        assert_eq!(s.branch, "main");
        assert_eq!(s.upstream.as_deref(), Some("origin/main"));
        assert_eq!((s.ahead, s.behind), (2, 1));
        assert_eq!(s.files.len(), 4);
        let a = s.files.iter().find(|f| f.path == "src/a.ts").unwrap();
        assert!(!a.staged && a.unstaged);
        assert_eq!(a.label, "modified");
        let n = s.files.iter().find(|f| f.path == "new.txt").unwrap();
        assert!(n.staged);
        assert_eq!(n.label, "added");
        assert!(s.files.iter().find(|f| f.path == "notes/todo.md").unwrap().untracked());
        assert_eq!(s.files.iter().find(|f| f.path == "b.txt").unwrap().orig_path.as_deref(), Some("a.txt"));
    }

    #[test]
    fn parse_status_no_commits() {
        let s = parse_status("## No commits yet on main\0?? index.html\0", GitStatus { has_commits: true, ..Default::default() });
        assert_eq!(s.branch, "main");
        assert!(!s.has_commits);
        assert!(s.upstream.is_none());
    }

    #[test]
    fn parse_numstat_with_renames() {
        let m = parse_numstat("3\t1\tsrc/a.ts\0-\t-\tlogo.png\x002\t0\t\0old.txt\0new.txt\0");
        assert_eq!(m["src/a.ts"], (3, 1));
        assert_eq!(m["logo.png"], (0, 0));
        assert_eq!(m["new.txt"], (2, 0));
        let merged = merge_numstat(m, parse_numstat("1\t1\tsrc/a.ts\0"));
        assert_eq!(merged["src/a.ts"], (4, 2));
    }

    #[test]
    fn parse_diff_numbers_lines() {
        let d = "diff --git a/app.js b/app.js\nindex 1..2 100644\n--- a/app.js\n+++ b/app.js\n@@ -1,3 +1,4 @@\n const a = 1;\n-const b = 2;\n+const b = 3;\n+const c = 4;\n export { a };\ndiff --git a/gone.txt b/gone.txt\ndeleted file mode 100644\n--- a/gone.txt\n+++ /dev/null\n@@ -1 +0,0 @@\n--- not a header, a removed line\n";
        let files = parse_diff(d, 6000);
        assert_eq!(files.len(), 2);
        assert_eq!(files[0].path, "app.js");
        assert_eq!((files[0].additions(), files[0].deletions()), (2, 1));
        let add = files[0].lines.iter().find(|l| l.kind == DiffLineKind::Add).unwrap();
        assert_eq!(add.new_no, Some(2));
        assert_eq!(add.text, "const b = 3;");
        let last = files[0].lines.last().unwrap();
        assert_eq!((last.kind, last.old_no, last.new_no), (DiffLineKind::Context, Some(3), Some(4)));
        assert!(files[1].is_deleted);
        assert_eq!(files[1].deletions(), 1);
        assert_eq!(files[1].lines.last().unwrap().text, "-- not a header, a removed line");
    }

    #[test]
    fn github_slugs() {
        assert_eq!(github_slug("git@github.com:ansh/habit.git").as_deref(), Some("ansh/habit"));
        assert_eq!(github_slug("https://github.com/ansh/habit").as_deref(), Some("ansh/habit"));
        assert_eq!(github_slug("https://gitlab.com/a/b"), None);
    }

    #[test]
    fn clone_url_is_never_an_option() {
        let args = clone_args("--upload-pack=touch /tmp/pwn", Path::new("/tmp/x"));
        let dd = args.iter().position(|a| a == "--").unwrap();
        let url = args.iter().position(|a| a == "--upload-pack=touch /tmp/pwn").unwrap();
        assert!(dd < url);
    }

    #[test]
    fn natural_ordering() {
        let mut v = vec!["file10.txt", "File2.txt", "file1.txt", "a.txt"];
        v.sort_by(|a, b| natural_cmp(a, b));
        assert_eq!(v, ["a.txt", "file1.txt", "File2.txt", "file10.txt"]);
    }

    async fn git(ws: &Path, args: &[&str]) { assert!(run(args, ws, 30.0, None).await.ok(), "git {args:?}"); }

    #[tokio::test]
    async fn real_repo_round_trip() {
        let tmp = tempfile::tempdir().unwrap();
        let ws = tmp.path().join("demo");
        fs::create_dir_all(&ws).unwrap();
        assert!(!status(&ws).await.is_repo);
        init(&ws).await.unwrap();
        git(&ws, &["config", "user.email", "t@example.com"]).await;
        git(&ws, &["config", "user.name", "Test"]).await;
        git(&ws, &["config", "commit.gpgsign", "false"]).await;
        fs::write(ws.join(".gitignore"), ".tensile/\n").unwrap();
        fs::write(ws.join("a.txt"), "hello\n").unwrap();
        let s = status(&ws).await;
        assert!(s.is_repo && !s.has_commits);
        assert_eq!(s.branch, "main");
        let mut paths: Vec<_> = s.files.iter().map(|f| f.path.as_str()).collect();
        paths.sort();
        assert_eq!(paths, [".gitignore", "a.txt"]);
        assert_eq!(s.files.iter().find(|f| f.path == "a.txt").unwrap().additions, Some(1));
        let hash = commit(&ws, "first").await.unwrap();
        assert!(!hash.is_empty());
        assert!(status(&ws).await.files.is_empty());

        // modified (unstaged), staged, untracked
        fs::write(ws.join("a.txt"), "hello\nworld\n").unwrap();
        fs::write(ws.join("b.txt"), "one\ntwo\nthree\n").unwrap();
        stage(&ws, &["b.txt".into()]).await.unwrap();
        fs::create_dir_all(ws.join("notes")).unwrap();
        fs::write(ws.join("notes/todo.md"), "x\ny").unwrap();
        let s = status(&ws).await;
        assert_eq!(s.files.len(), 3);
        let a = s.files.iter().find(|f| f.path == "a.txt").unwrap();
        assert!(!a.staged && a.unstaged);
        assert_eq!((a.label.as_str(), a.additions, a.deletions), ("modified", Some(1), Some(0)));
        let b = s.files.iter().find(|f| f.path == "b.txt").unwrap();
        assert!(b.staged && !b.unstaged);
        assert_eq!((b.label.as_str(), b.additions), ("added", Some(3)));
        let t = s.files.iter().find(|f| f.path == "notes/todo.md").unwrap();
        assert!(t.untracked());
        assert_eq!((t.label.as_str(), t.additions), ("new", Some(2)));

        let d = file_diff(&ws, a).await;
        assert_eq!(d.lines.iter().filter(|l| l.kind == DiffLineKind::Add).map(|l| l.text.as_str()).collect::<Vec<_>>(), ["world"]);
        assert!(diff(&ws, a).await.contains("+world"));
        assert_eq!(file_diff(&ws, t).await.additions(), 2);

        stage(&ws, &["a.txt".into()]).await.unwrap();
        assert!(status(&ws).await.files.iter().find(|f| f.path == "a.txt").unwrap().staged);
        unstage(&ws, &["a.txt".into()]).await.unwrap();
        assert!(!status(&ws).await.files.iter().find(|f| f.path == "a.txt").unwrap().staged);

        // commit with something staged commits only that
        let _ = commit(&ws, "add b").await.unwrap();
        let s = status(&ws).await;
        assert!(s.files.iter().all(|f| f.path != "b.txt"));
        assert!(s.files.iter().any(|f| f.path == "a.txt"));
        let lg = log(&ws, 30).await;
        assert_eq!(lg.iter().map(|c| c.subject.as_str()).collect::<Vec<_>>(), ["add b", "first"]);
        assert_eq!(lg[0].short.len(), 7);
        assert!(lg[0].date.ends_with('Z'));
        assert_eq!(branches(&ws).await, ["main"]);
        discard(&ws, &["a.txt".into()]).await.unwrap();
        assert_eq!(fs::read_to_string(ws.join("a.txt")).unwrap(), "hello\n");
    }

    #[tokio::test]
    async fn ahead_behind_against_a_local_remote() {
        let tmp = tempfile::tempdir().unwrap();
        let origin = tmp.path().join("origin");
        fs::create_dir_all(&origin).unwrap();
        init(&origin).await.unwrap();
        for (k, v) in [("user.email", "t@example.com"), ("user.name", "T"), ("commit.gpgsign", "false")] { git(&origin, &["config", k, v]).await; }
        fs::write(origin.join("r.txt"), "1\n").unwrap();
        commit(&origin, "c1").await.unwrap();
        let clone_dir = tmp.path().join("clone");
        clone(&origin.to_string_lossy(), &clone_dir).await.unwrap();
        for (k, v) in [("user.email", "t@example.com"), ("user.name", "T"), ("commit.gpgsign", "false")] { git(&clone_dir, &["config", k, v]).await; }
        fs::write(origin.join("r.txt"), "1\n2\n").unwrap();
        commit(&origin, "c2").await.unwrap();
        fs::write(clone_dir.join("l.txt"), "local\n").unwrap();
        commit(&clone_dir, "local").await.unwrap();
        fetch(&clone_dir).await;
        let s = status(&clone_dir).await;
        assert_eq!(s.upstream.as_deref(), Some("origin/main"));
        assert_eq!((s.ahead, s.behind), (1, 1));
        assert_eq!(s.remote_url.as_deref(), Some(origin.to_string_lossy().as_ref()));
        assert!(pull(&clone_dir).await.unwrap_err().contains("both changed"));
        assert_eq!(default_branch(&clone_dir).await, "main");
    }
}
