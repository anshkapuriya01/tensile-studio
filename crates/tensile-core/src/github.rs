//! GitHub through the gh CLI: repos, pull requests (list, detail, diff, create, merge, checkout, review), publish,
//! and `gh auth setup-git`. Port of the GitHub parts of Git.swift. (git::github::login/pull_requests stay as they are.)
use std::collections::BTreeMap;
use std::path::Path;

use serde_json::Value;

use crate::shell::{self, ProcessResult, RunOptions};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct PullRequest {
    pub number: i64, pub title: String, pub state: String, pub head_ref: String, pub base_ref: String, pub url: String,
    pub author: Option<String>, pub is_draft: bool, pub additions: Option<i64>, pub deletions: Option<i64>,
    pub changed_files: Option<i64>, pub updated_at: Option<String>, pub body: Option<String>,
    pub review_decision: Option<String>, pub mergeable: Option<String>,
    /// Status checks: (name, conclusion or state).
    pub checks: Vec<(String, String)>,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Repo { pub name_with_owner: String, pub description: Option<String>, pub url: String, pub is_private: bool, pub updated_at: Option<String>, pub language: Option<String> }

impl Repo {
    /// The repo name without the owner.
    pub fn name(&self) -> &str { self.name_with_owner.rsplit('/').next().unwrap_or(&self.name_with_owner) }
}

pub const NOT_INSTALLED: &str = "The GitHub CLI (gh) is not installed. Install it from Library › Tools (or `brew install gh`).";
pub const NOT_SIGNED_IN: &str = "Sign in to GitHub first: run `gh auth login` in Terminal.";

const PR_LIST_FIELDS: &str = "number,title,state,headRefName,baseRefName,url,author,isDraft,additions,deletions,changedFiles,updatedAt,reviewDecision";
const PR_VIEW_FIELDS: &str = "number,title,state,headRefName,baseRefName,url,author,isDraft,additions,deletions,changedFiles,updatedAt,reviewDecision,body,mergeable,statusCheckRollup";
const REPO_FIELDS: &str = "nameWithOwner,description,url,isPrivate,updatedAt,primaryLanguage";

/// Path of the gh binary (login-shell PATH, then Homebrew locations).
pub fn gh_path() -> Option<String> {
    shell::which("gh").or_else(|| ["/opt/homebrew/bin/gh", "/usr/local/bin/gh"].iter().find(|p| Path::new(p).is_file()).map(|s| s.to_string()))
}

async fn gh(args: &[&str], dir: Option<&Path>, timeout: f64, stdin: Option<&str>) -> ProcessResult {
    let Some(gh) = gh_path() else {
        return ProcessResult { exit_code: -1, launch_error: Some(NOT_INSTALLED.into()), ..Default::default() };
    };
    let env: BTreeMap<String, String> = [("GH_PROMPT_DISABLED", "1"), ("NO_COLOR", "1"), ("GH_NO_UPDATE_NOTIFIER", "1"), ("GH_SPINNER_DISABLED", "1")]
        .iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect();
    let opts = RunOptions { cwd: dir.map(|d| d.to_path_buf()), env, stdin: stdin.map(String::from), timeout_secs: Some(timeout) };
    let args: Vec<String> = args.iter().map(|s| s.to_string()).collect();
    shell::run(&gh, &args, opts, None, None).await
}

/// Turns a failed gh call into a message a person can act on.
pub fn error_message(r: &ProcessResult, what: &str) -> Option<String> {
    if let Some(e) = &r.launch_error { return Some(e.clone()); }
    if r.timed_out { return Some(format!("{what} timed out.")); }
    if r.succeeded() { return None; }
    let msg = if r.stderr.trim().is_empty() { r.stdout.trim() } else { r.stderr.trim() };
    let lower = msg.to_lowercase();
    if lower.contains("gh auth login") || lower.contains("not logged") || lower.contains("authentication required")
        || lower.contains("bad credentials") || lower.contains("http 401") {
        return Some(NOT_SIGNED_IN.into());
    }
    if lower.contains("not a git repository") || lower.contains("no git remotes") || lower.contains("none of the git remotes") {
        return Some(format!("{what} failed: this folder has no GitHub remote. Publish it to GitHub or add a github.com remote first."));
    }
    let lines: Vec<&str> = msg.lines().filter(|l| !l.trim().is_empty()).collect();
    Some(format!("{what} failed: {}", lines[lines.len().saturating_sub(3)..].join(" ")))
}

fn check(r: &ProcessResult, what: &str) -> Result<(), String> {
    match error_message(r, what) { Some(e) => Err(e), None => Ok(()) }
}

/// Rejects values gh would read as a flag where it takes them as a positional argument.
fn no_flag(value: &str, what: &str) -> Result<(), String> {
    if value.trim().is_empty() { return Err(format!("Give the {what}.")); }
    if value.starts_with('-') { return Err(format!("The {what} can't start with '-'.")); }
    Ok(())
}

// MARK: - JSON (gh --json output)

fn s(v: &Value, k: &str) -> Option<String> { v.get(k).and_then(Value::as_str).filter(|x| !x.is_empty()).map(String::from) }
fn i(v: &Value, k: &str) -> Option<i64> { v.get(k).and_then(Value::as_i64) }

/// One status check: CheckRun {name, status, conclusion} or StatusContext {context, state}.
fn check_entry(c: &Value) -> Option<(String, String)> {
    let name = s(c, "name").or_else(|| s(c, "context"))?;
    let result = s(c, "conclusion").or_else(|| s(c, "state")).or_else(|| s(c, "status")).unwrap_or_else(|| "PENDING".into());
    Some((name, result))
}

pub fn parse_pull_request(v: &Value) -> Option<PullRequest> {
    Some(PullRequest {
        number: i(v, "number")?,
        title: s(v, "title").unwrap_or_default(),
        state: s(v, "state").unwrap_or_default(),
        head_ref: s(v, "headRefName").unwrap_or_default(),
        base_ref: s(v, "baseRefName").unwrap_or_default(),
        url: s(v, "url").unwrap_or_default(),
        author: v.get("author").and_then(|a| s(a, "login")),
        is_draft: v.get("isDraft").and_then(Value::as_bool).unwrap_or(false),
        additions: i(v, "additions"),
        deletions: i(v, "deletions"),
        changed_files: i(v, "changedFiles"),
        updated_at: s(v, "updatedAt"),
        body: v.get("body").and_then(Value::as_str).map(String::from),
        review_decision: s(v, "reviewDecision"),
        mergeable: s(v, "mergeable"),
        checks: v.get("statusCheckRollup").and_then(Value::as_array).map(|a| a.iter().filter_map(check_entry).collect()).unwrap_or_default(),
    })
}

pub fn parse_pull_requests(json: &str) -> Result<Vec<PullRequest>, String> {
    let v: Value = serde_json::from_str(json).map_err(|e| format!("gh returned unreadable JSON: {e}"))?;
    let arr = v.as_array().ok_or("gh returned JSON that is not a list of pull requests")?;
    Ok(arr.iter().filter_map(parse_pull_request).collect())
}

pub fn parse_repos(json: &str) -> Result<Vec<Repo>, String> {
    let v: Value = serde_json::from_str(json).map_err(|e| format!("gh returned unreadable JSON: {e}"))?;
    let arr = v.as_array().ok_or("gh returned JSON that is not a list of repositories")?;
    Ok(arr
        .iter()
        .filter_map(|r| {
            Some(Repo {
                name_with_owner: s(r, "nameWithOwner")?,
                description: s(r, "description"),
                url: s(r, "url").unwrap_or_default(),
                is_private: r.get("isPrivate").and_then(Value::as_bool).unwrap_or(false),
                updated_at: s(r, "updatedAt"),
                language: r.get("primaryLanguage").and_then(|l| s(l, "name")),
            })
        })
        .collect())
}

/// The https URL gh printed (last line starting with https://, or the first github.com URL in any line).
pub fn url_in_output(text: &str) -> Option<String> {
    text.lines().rev().map(str::trim).find(|l| l.starts_with("https://")).map(|l| l.split_whitespace().next().unwrap_or(l).to_string())
        .or_else(|| text.split_whitespace().find(|w| w.starts_with("https://") && w.contains("github.com")).map(String::from))
}

// MARK: - commands

/// The signed-in login, or None when gh is missing or signed out.
pub async fn login() -> Option<String> {
    let r = gh(&["api", "user", "--jq", ".login"], None, 15.0, None).await;
    let s = r.stdout.trim();
    (r.succeeded() && !s.is_empty()).then(|| s.to_string())
}

pub async fn repos(limit: usize) -> Result<Vec<Repo>, String> {
    let limit = limit.clamp(1, 1000).to_string();
    let r = gh(&["repo", "list", "--limit", &limit, "--json", REPO_FIELDS], None, 30.0, None).await;
    check(&r, "Listing repositories")?;
    parse_repos(&r.stdout)
}

/// state: "open", "closed", "merged" or "all".
pub async fn pull_requests(ws: &Path, state: &str) -> Result<Vec<PullRequest>, String> {
    let state = if state.is_empty() { "all" } else { state };
    if !matches!(state, "open" | "closed" | "merged" | "all") {
        return Err(format!("Unknown pull request state {state:?} (open, closed, merged or all)."));
    }
    let r = gh(&["pr", "list", "--state", state, "--limit", "40", "--json", PR_LIST_FIELDS], Some(ws), 30.0, None).await;
    check(&r, "Loading pull requests")?;
    parse_pull_requests(&r.stdout)
}

pub async fn pull_request(ws: &Path, number: i64) -> Result<PullRequest, String> {
    let n = number.to_string();
    let r = gh(&["pr", "view", "--json", PR_VIEW_FIELDS, "--", &n], Some(ws), 30.0, None).await;
    check(&r, "Loading the pull request")?;
    let v: Value = serde_json::from_str(&r.stdout).map_err(|e| format!("gh returned unreadable JSON: {e}"))?;
    parse_pull_request(&v).ok_or_else(|| "gh returned a pull request without a number".into())
}

pub async fn pull_request_diff(ws: &Path, number: i64) -> Result<Vec<crate::git::FileDiff>, String> {
    let n = number.to_string();
    let r = gh(&["pr", "diff", "--color", "never", "--", &n], Some(ws), 60.0, None).await;
    check(&r, "Loading the diff")?;
    Ok(crate::git::parse_diff(&r.stdout, 20_000))
}

/// Returns the new PR's URL. The body goes through stdin (`--body-file -`), so any text is safe.
pub async fn create_pull_request(ws: &Path, title: &str, body: &str, base: &str, head: &str, draft: bool) -> Result<String, String> {
    if title.trim().is_empty() { return Err("Give the pull request a title.".into()); }
    no_flag(base, "base branch")?;
    no_flag(head, "head branch")?;
    let title_arg = format!("--title={title}");
    let base_arg = format!("--base={base}");
    let head_arg = format!("--head={head}");
    let mut args = vec!["pr", "create", &title_arg, "--body-file", "-", &base_arg, &head_arg];
    if draft { args.push("--draft"); }
    let r = gh(&args, Some(ws), 120.0, Some(body)).await;
    check(&r, "Creating the pull request")?;
    Ok(url_in_output(&r.stdout).unwrap_or_else(|| r.stdout.trim().to_string()))
}

/// method: "squash", "merge" or "rebase". Keeps the branch (`--delete-branch=false`).
pub async fn merge(ws: &Path, number: i64, method: &str) -> Result<(), String> {
    let flag = match method { "" | "squash" => "--squash", "merge" => "--merge", "rebase" => "--rebase",
        m => return Err(format!("Unknown merge method {m:?} (squash, merge or rebase).")) };
    let n = number.to_string();
    let r = gh(&["pr", "merge", flag, "--delete-branch=false", "--", &n], Some(ws), 120.0, None).await;
    check(&r, "Merging")
}

pub async fn checkout(ws: &Path, number: i64) -> Result<(), String> {
    let n = number.to_string();
    check(&gh(&["pr", "checkout", "--", &n], Some(ws), 120.0, None).await, "Checking out the pull request")
}

/// event: "approve", "request-changes" or "comment".
pub async fn review(ws: &Path, number: i64, event: &str, body: &str) -> Result<(), String> {
    let flag = match event { "approve" => "--approve", "request-changes" => "--request-changes", "comment" => "--comment",
        e => return Err(format!("Unknown review {e:?} (approve, request-changes or comment).")) };
    if flag != "--approve" && body.trim().is_empty() { return Err("Write what the review says.".into()); }
    let n = number.to_string();
    let mut args = vec!["pr", "review", flag];
    // -b takes the next argument as its value even when it starts with '-'.
    if !body.trim().is_empty() { args.extend(["-b", body]); }
    args.extend(["--", &n]);
    check(&gh(&args, Some(ws), 60.0, None).await, "Reviewing")
}

pub async fn comment(ws: &Path, number: i64, body: &str) -> Result<(), String> {
    if body.trim().is_empty() { return Err("Write the comment first.".into()); }
    let n = number.to_string();
    check(&gh(&["pr", "comment", "--body-file", "-", "--", &n], Some(ws), 60.0, Some(body)).await, "Commenting")
}

/// Creates a GitHub repo from the folder and pushes; returns its URL.
pub async fn publish(ws: &Path, name: &str, private: bool, description: Option<&str>) -> Result<String, String> {
    no_flag(name, "repository name")?;
    let desc = description.map(str::trim).filter(|d| !d.is_empty()).map(|d| format!("--description={}", d.chars().take(300).collect::<String>()));
    let mut args = vec!["repo", "create", if private { "--private" } else { "--public" }, "--source", ".", "--remote", "origin", "--push"];
    if let Some(d) = desc.as_deref() { args.push(d); }
    args.extend(["--", name]);
    let r = gh(&args, Some(ws), 300.0, None).await;
    check(&r, "Publishing to GitHub")?;
    Ok(url_in_output(&format!("{}\n{}", r.stdout, r.stderr)).unwrap_or_default())
}

/// Makes git use gh's login for https pushes.
pub async fn setup_git() -> Result<(), String> {
    check(&gh(&["auth", "setup-git"], None, 30.0, None).await, "gh auth setup-git")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture(name: &str) -> String {
        std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/gh").join(name)).unwrap()
    }

    #[test]
    fn parses_recorded_pr_list() {
        let prs = parse_pull_requests(&fixture("pr_list.json")).unwrap();
        assert_eq!(prs.len(), 3);
        let p = &prs[0];
        assert_eq!(p.number, 15213);
        assert_eq!(p.title, "Warn when an expiring token cannot be refreshed");
        assert_eq!(p.base_ref, "trunk");
        assert!(p.url.starts_with("https://github.com/cli/cli/pull/"));
        assert!(p.author.is_some() && !p.state.is_empty() && !p.head_ref.is_empty());
        assert!(p.additions.is_some() && p.changed_files.is_some() && p.updated_at.is_some());
        assert!(p.checks.is_empty() && p.body.is_none());
    }

    #[test]
    fn parses_recorded_pr_view_with_checks() {
        let v: Value = serde_json::from_str(&fixture("pr_view.json")).unwrap();
        let p = parse_pull_request(&v).unwrap();
        assert_eq!(p.number, 15213);
        assert_eq!(p.author.as_deref(), Some("babakks"));
        assert_eq!(p.additions, Some(95));
        assert!(p.body.as_deref().unwrap().starts_with("### Description"));
        assert_eq!(p.checks.len(), 18);
        assert!(p.checks.contains(&("lint".into(), "SUCCESS".into())));
        assert!(p.checks.contains(&("ready-for-review".into(), "SKIPPED".into())));
        assert!(p.mergeable.is_some());
    }

    #[test]
    fn status_contexts_and_pending_runs() {
        let v: Value = serde_json::from_str(r#"{"number":7,"title":"t","statusCheckRollup":[
            {"__typename":"StatusContext","context":"ci/circleci","state":"FAILURE"},
            {"__typename":"CheckRun","name":"build","status":"IN_PROGRESS","conclusion":""},
            {"__typename":"CheckRun","status":"QUEUED"}]}"#).unwrap();
        let p = parse_pull_request(&v).unwrap();
        assert_eq!(p.checks, vec![("ci/circleci".to_string(), "FAILURE".to_string()), ("build".into(), "IN_PROGRESS".into())]);
        assert!(!p.is_draft && p.author.is_none());
    }

    #[test]
    fn parses_recorded_repo_list() {
        let r = parse_repos(&fixture("repo_list.json")).unwrap();
        assert_eq!(r.len(), 3);
        assert_eq!(r[0].name_with_owner, "cli/cli");
        assert_eq!(r[0].name(), "cli");
        assert_eq!(r[0].language.as_deref(), Some("Go"));
        assert!(!r[0].is_private && r[0].description.is_some());
        assert!(parse_repos("not json").unwrap_err().contains("unreadable"));
    }

    #[test]
    fn parses_recorded_pr_diff() {
        let files = crate::git::parse_diff(&fixture("pr.diff"), 20_000);
        assert!(!files.is_empty());
        assert_eq!(files[0].path, "internal/config/refreshable.go");
        let adds: usize = files.iter().map(|f| f.additions()).sum();
        assert_eq!(adds, 95, "matches the PR's additions in pr_view.json");
    }

    #[test]
    fn urls_and_errors() {
        assert_eq!(url_in_output("Creating pull request for x into main\n\nhttps://github.com/o/r/pull/3\n").as_deref(), Some("https://github.com/o/r/pull/3"));
        assert_eq!(url_in_output("✓ Created repository o/r on GitHub\n  https://github.com/o/r\n✓ Pushed").as_deref(), Some("https://github.com/o/r"));
        let fail = |stderr: &str| ProcessResult { exit_code: 1, stderr: stderr.into(), ..Default::default() };
        assert_eq!(error_message(&fail("To get started with GitHub CLI, please run:  gh auth login"), "x").unwrap(), NOT_SIGNED_IN);
        assert!(error_message(&fail("none of the git remotes configured for this repository point to a known GitHub host"), "Loading pull requests")
            .unwrap().contains("no GitHub remote"));
        assert_eq!(error_message(&fail("a\nb\nc\nGraphQL: boom"), "Merging").unwrap(), "Merging failed: b c GraphQL: boom");
        let missing = ProcessResult { exit_code: -1, launch_error: Some(NOT_INSTALLED.into()), ..Default::default() };
        assert_eq!(error_message(&missing, "x").unwrap(), NOT_INSTALLED);
        assert!(error_message(&ProcessResult::default(), "x").is_none());
    }

    #[tokio::test]
    async fn rejects_bad_arguments_before_running_gh() {
        let d = Path::new("/tmp");
        assert!(merge(d, 1, "yolo").await.unwrap_err().contains("Unknown merge method"));
        assert!(review(d, 1, "lgtm", "x").await.unwrap_err().contains("Unknown review"));
        assert!(review(d, 1, "comment", " ").await.is_err());
        assert!(comment(d, 1, "").await.is_err());
        assert!(publish(d, "--force", true, None).await.unwrap_err().contains("can't start with '-'"));
        assert!(create_pull_request(d, "t", "b", "-x", "h", false).await.is_err());
        assert!(pull_requests(d, "weird").await.is_err());
    }

    /// Real, read-only: lists PRs of a local repo with a GitHub remote. Run by hand:
    /// `cargo test -p tensile-core github::tests::real_pull_requests -- --ignored --nocapture`
    #[tokio::test]
    #[ignore]
    async fn real_pull_requests() {
        let ws = std::env::var("TENSILE_GH_REPO").unwrap_or_else(|_| "/Users/anshkapuriya/portfolio/My-Portfolio-Updated".into());
        let login = login().await;
        println!("gh login: {login:?}");
        assert!(login.is_some(), "gh is not signed in");
        let prs = pull_requests(Path::new(&ws), "all").await.expect("pr list");
        println!("{ws}: {} pull requests", prs.len());
        for p in prs.iter().take(5) { println!("  #{} {} [{}] {} -> {}", p.number, p.title, p.state, p.head_ref, p.base_ref); }
        if let Some(p) = prs.first() {
            let d = pull_request(Path::new(&ws), p.number).await.expect("pr view");
            println!("  checks: {:?}", d.checks);
            let files = pull_request_diff(Path::new(&ws), p.number).await.expect("pr diff");
            println!("  diff: {} files", files.len());
        }
        let repos = repos(5).await.expect("repo list");
        println!("repos: {:?}", repos.iter().map(|r| &r.name_with_owner).collect::<Vec<_>>());
        assert!(!repos.is_empty());
    }
}
