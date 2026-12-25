//! Usage ledger (usage-ledger.jsonl in app support, same format as the Swift UsageLedger) and Claude Code / Codex / Grok Build
//! limits where cheaply available (quota.json, same format as the Swift QuotaStore). Port of Quota.swift.
use crate::model::{AgentKind, Run, RunKind, RunStatus};
use chrono::{DateTime, Local, SecondsFormat, TimeZone, Utc};
use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;
use std::io::Write;
use std::path::{Path, PathBuf};

static LOCK: Mutex<()> = Mutex::new(());

// MARK: - ledger

/// One line of usage-ledger.jsonl (Swift `UsageEntry`, ISO 8601 dates, nil optionals omitted).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UsageEntry {
    #[serde(with = "crate::model::iso_date")]
    pub date: DateTime<Utc>,
    #[serde(rename = "agentID")]
    pub agent_id: String,
    pub family: String,
    pub model: String,
    pub kind: AgentKind,
    pub input: i64,
    pub output: i64,
    pub cache_read: i64,
    pub cache_write: i64,
    #[serde(rename = "costUSD", default, skip_serializing_if = "Option::is_none")]
    pub cost_usd: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub duration_ms: Option<f64>,
    pub succeeded: bool,
}

pub fn ledger_file() -> PathBuf { crate::paths::app_support().join("usage-ledger.jsonl") }

pub fn entry_for(run: &Run) -> Option<UsageEntry> {
    if !(run.kind == RunKind::Task || run.kind == RunKind::Probe) { return None; }
    let model = run.environment.get("model").cloned()
        .unwrap_or_else(|| if run.agent.model == "default" { "default model".into() } else { run.agent.model.clone() });
    Some(UsageEntry {
        date: run.ended_at.unwrap_or_else(Utc::now), agent_id: run.agent.id.clone(), family: run.agent.family.clone(), model,
        kind: run.agent.kind, input: run.usage.input, output: run.usage.output, cache_read: run.usage.cache_read,
        cache_write: run.usage.cache_write, cost_usd: run.cost_usd, duration_ms: run.duration_ms, succeeded: run.status == RunStatus::Succeeded,
    })
}

pub fn append(run: &Run) { append_to(&ledger_file(), run) }

pub fn append_to(file: &Path, run: &Run) {
    let Some(e) = entry_for(run) else { return };
    let Ok(mut line) = serde_json::to_vec(&e) else { return };
    line.push(b'\n');
    let _g = LOCK.lock();
    if let Some(dir) = file.parent() { let _ = std::fs::create_dir_all(dir); }
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(file) { let _ = f.write_all(&line); }
}

pub fn load_from(file: &Path, since: DateTime<Utc>) -> Vec<UsageEntry> {
    let _g = LOCK.lock();
    let Ok(text) = std::fs::read_to_string(file) else { return vec![] };
    text.lines().filter_map(|l| serde_json::from_str::<UsageEntry>(l).ok()).filter(|e| e.date >= since).collect()
}
pub fn load(since: DateTime<Utc>) -> Vec<UsageEntry> { load_from(&ledger_file(), since) }

/// Per model for one day. `input` is the whole prompt (input + cache read + cache write).
#[derive(Clone, Debug, Default)]
pub struct DayUsage { pub model: String, pub runs: i64, pub input: i64, pub output: i64, pub cost_usd: f64 }

fn local_midnight() -> DateTime<Utc> {
    let now = Local::now();
    let midnight = now.date_naive().and_hms_opt(0, 0, 0).unwrap();
    Local.from_local_datetime(&midnight).earliest().map(|d| d.with_timezone(&Utc)).unwrap_or_else(|| now.with_timezone(&Utc))
}

/// Totals per model since local midnight, most tokens first.
pub fn today() -> Vec<DayUsage> { totals(&load(local_midnight())) }

pub fn totals(entries: &[UsageEntry]) -> Vec<DayUsage> {
    let mut by: BTreeMap<String, DayUsage> = BTreeMap::new();
    for e in entries {
        let key = format!("{}/{}", e.family, e.model);
        let t = by.entry(key).or_insert_with(|| DayUsage { model: e.model.clone(), ..Default::default() });
        t.runs += 1;
        t.input += e.input + e.cache_read + e.cache_write;
        t.output += e.output;
        t.cost_usd += e.cost_usd.unwrap_or(0.0);
    }
    let mut v: Vec<DayUsage> = by.into_values().collect();
    v.sort_by(|a, b| (b.input + b.output).cmp(&(a.input + a.output)));
    v
}

// MARK: - quota (usage limits reported by agent CLIs)

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct QuotaWindow {
    pub name: String,
    /// 0...100
    pub used_percent: f64,
    #[serde(with = "crate::model::iso_date_opt", default, skip_serializing_if = "Option::is_none")]
    pub resets_at: Option<DateTime<Utc>>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CliQuota {
    /// "claude-code", "codex"
    pub id: String,
    pub family: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub plan: Option<String>,
    pub windows: Vec<QuotaWindow>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub status: Option<String>,
    #[serde(with = "crate::model::iso_date")]
    pub updated_at: DateTime<Utc>,
}
impl CliQuota {
    pub fn highest(&self) -> Option<&QuotaWindow> { self.windows.iter().max_by(|a, b| a.used_percent.total_cmp(&b.used_percent)) }
}

pub fn quota_file() -> PathBuf { crate::paths::app_support().join("quota.json") }

fn read_quota() -> BTreeMap<String, CliQuota> {
    std::fs::read(quota_file()).ok().and_then(|d| serde_json::from_slice(&d).ok()).unwrap_or_default()
}

/// Every CLI's latest limits: Claude Code from the last run's events, Codex from its session files.
pub fn quotas() -> Vec<CliQuota> {
    let mut stored = { let _g = LOCK.lock(); read_quota() };
    if let Some(c) = codex_latest(&crate::paths::home()) {
        if stored.get("codex").map(|q| q.updated_at <= c.updated_at).unwrap_or(true) { stored.insert("codex".into(), c); }
    }
    let mut v: Vec<CliQuota> = stored.into_values().collect();
    v.sort_by(|a, b| a.family.cmp(&b.family));
    v
}

pub fn record_quota(q: &CliQuota) {
    let _g = LOCK.lock();
    let mut stored = read_quota();
    stored.insert(q.id.clone(), q.clone());
    if let Ok(s) = serde_json::to_string_pretty(&stored) {
        let f = quota_file();
        let tmp = f.with_extension("json.tmp");
        if std::fs::write(&tmp, s).is_ok() { let _ = std::fs::rename(&tmp, &f); }
    }
}

fn num(v: Option<&Value>) -> Option<f64> {
    match v? { Value::Number(n) => n.as_f64(), Value::String(s) => s.parse().ok(), _ => None }
}
fn date(v: Option<&Value>) -> Option<DateTime<Utc>> {
    let d = num(v)?;
    if d <= 0.0 { return None; }
    let secs = if d > 1e12 { d / 1000.0 } else { d };
    Utc.timestamp_opt(secs as i64, ((secs.fract()) * 1e9) as u32).single()
}
fn capitalized(s: &str) -> String {
    s.split(' ').map(|w| { let mut c = w.chars(); match c.next() { Some(f) => f.to_uppercase().collect::<String>() + &c.as_str().to_lowercase(), None => String::new() } })
        .collect::<Vec<_>>().join(" ")
}
fn pct(u: f64) -> f64 { if u <= 1.0001 { u * 100.0 } else { u } }

/// Claude Code's `{"type":"rate_limit_event","rate_limit_info":{...}}`.
pub fn claude_quota_from_event(ev: &Value) -> Option<CliQuota> {
    let info = ev.get("rate_limit_info")?.as_object()?;
    if info.is_empty() { return None; }
    let mut windows = vec![];
    let empty = serde_json::Map::new();
    let unified = info.get("unifiedWindows").and_then(|v| v.as_object()).unwrap_or(&empty);
    let names = [("five_hour", "5-hour"), ("seven_day", "Weekly"), ("seven_day_opus", "Weekly (Opus)"), ("seven_day_sonnet", "Weekly (Sonnet)")];
    for (key, title) in names {
        let Some(w) = unified.get(key) else { continue };
        let Some(u) = num(w.get("utilization")) else { continue };
        windows.push(QuotaWindow { name: title.into(), used_percent: pct(u), resets_at: date(w.get("resetsAt")) });
    }
    for (key, w) in unified {
        if names.iter().any(|(k, _)| k == key) { continue; }
        let Some(u) = num(w.get("utilization")) else { continue };
        windows.push(QuotaWindow { name: capitalized(&key.replace('_', " ")), used_percent: pct(u), resets_at: date(w.get("resetsAt")) });
    }
    if windows.is_empty() {
        if let Some(u) = num(info.get("utilization")) {
            let t = info.get("rateLimitType").and_then(|v| v.as_str());
            let name = match t { Some("five_hour") => "5-hour".to_string(), Some("seven_day") => "Weekly".to_string(), other => capitalized(&other.unwrap_or("Limit").replace('_', " ")) };
            windows.push(QuotaWindow { name, used_percent: pct(u), resets_at: date(info.get("resetsAt")) });
        }
    }
    let status = info.get("status").and_then(|v| v.as_str()).map(String::from);
    if windows.is_empty() && status.is_none() { return None; }
    Some(CliQuota { id: "claude-code".into(), family: "Claude Code".into(), plan: None, windows, status, updated_at: Utc::now() })
}

fn window_name(minutes: i64) -> String {
    match minutes {
        300 => "5-hour".into(),
        10_080 => "Weekly".into(),
        40_000..=45_000 => "Monthly".into(),
        0 => "Limit".into(),
        m if m % 1440 == 0 => format!("{}-day", m / 1440),
        m => format!("{}-hour", m / 60),
    }
}

pub fn codex_quota_from_rate_limits(rl: &Value, at: DateTime<Utc>) -> Option<CliQuota> {
    let mut windows = vec![];
    for key in ["primary", "secondary"] {
        let Some(w) = rl.get(key) else { continue };
        let Some(used) = num(w.get("used_percent")) else { continue };
        let minutes = num(w.get("window_minutes")).unwrap_or(0.0) as i64;
        windows.push(QuotaWindow { name: window_name(minutes), used_percent: used, resets_at: date(w.get("resets_at")) });
    }
    if windows.is_empty() { return None; }
    let reached = rl.get("rate_limit_reached_type").and_then(|v| v.as_str());
    Some(CliQuota { id: "codex".into(), family: "Codex CLI".into(), plan: rl.get("plan_type").and_then(|v| v.as_str()).map(String::from), windows,
                    status: Some(if reached.is_none() { "allowed" } else { "rejected" }.into()), updated_at: at })
}

/// `grok usage`: "Plan: Premium\nWeekly limit: 17%\nNext reset: December 15, 01:01" (the reset has no year and is local time).
pub fn grok_quota_from_usage(text: &str, now: DateTime<Utc>) -> Option<CliQuota> {
    let (mut plan, mut windows, mut reset) = (None, vec![], None);
    for raw in text.lines() {
        let line = crate::exec::cli::strip_ansi(raw);
        let Some((key, value)) = line.trim().split_once(':') else { continue };
        let (key, value) = (key.trim(), value.trim());
        let low = key.to_lowercase();
        if low == "plan" { plan = Some(value.to_string()); }
        else if low.starts_with("next reset") { reset = grok_reset(value, now); }
        else if low.ends_with("limit") {
            let Ok(pct) = value.trim_end_matches('%').trim().parse::<f64>() else { continue };
            let name = key[..key.len() - "limit".len()].trim();
            windows.push(QuotaWindow { name: if name.is_empty() { "Limit".into() } else { capitalized(name) }, used_percent: pct, resets_at: None });
        }
    }
    if windows.is_empty() { return None; }
    for w in &mut windows { w.resets_at = reset; }
    let full = windows.iter().any(|w| w.used_percent >= 100.0);
    Some(CliQuota { id: "grok-build".into(), family: "Grok Build".into(), plan, windows,
                    status: Some(if full { "rejected" } else { "allowed" }.into()), updated_at: now })
}

fn grok_reset(s: &str, now: DateTime<Utc>) -> Option<DateTime<Utc>> {
    use chrono::Datelike;
    let year = now.with_timezone(&Local).year();
    [year, year + 1].iter().find_map(|y| {
        let naive = chrono::NaiveDateTime::parse_from_str(&format!("{y} {s}"), "%Y %B %d, %H:%M").ok()?;
        let d = Local.from_local_datetime(&naive).earliest()?.with_timezone(&Utc);
        (d > now - chrono::Duration::days(1)).then_some(d)
    })
}

fn find<'a>(key: &str, v: &'a Value) -> Option<&'a Value> {
    match v {
        Value::Object(m) => {
            if let Some(hit) = m.get(key) { if !hit.is_null() { return Some(hit); } }
            m.values().find_map(|x| find(key, x))
        }
        Value::Array(a) => a.iter().find_map(|x| find(key, x)),
        _ => None,
    }
}

/// Codex's newest `rate_limits` object from ~/.codex/sessions (the newest session file that has one).
pub fn codex_latest(home: &Path) -> Option<CliQuota> {
    let root = home.join(".codex/sessions");
    if !root.exists() { return None; }
    let mut files: Vec<PathBuf> = walkdir::WalkDir::new(&root).into_iter().filter_map(|e| e.ok())
        .filter(|e| e.path().extension().map(|x| x == "jsonl").unwrap_or(false)).map(|e| e.into_path()).collect();
    files.sort_by(|a, b| b.file_name().cmp(&a.file_name()));
    files.iter().take(6).find_map(|f| codex_from_session_file(f))
}

fn codex_from_session_file(f: &Path) -> Option<CliQuota> {
    use std::io::{Read, Seek, SeekFrom};
    let mut h = std::fs::File::open(f).ok()?;
    let size = h.metadata().ok()?.len();
    if size > 400_000 { h.seek(SeekFrom::Start(size - 400_000)).ok()?; }
    let mut data = vec![];
    h.read_to_end(&mut data).ok()?;
    let text = String::from_utf8_lossy(&data);
    for line in text.split('\n').rev().filter(|l| l.contains("\"rate_limits\"")) {
        let Ok(obj) = serde_json::from_str::<Value>(line) else { continue };
        let Some(rl) = find("rate_limits", &obj).filter(|v| v.is_object()) else { continue };
        let mod_time = std::fs::metadata(f).and_then(|m| m.modified()).map(DateTime::<Utc>::from).unwrap_or_else(|_| Utc::now());
        let ts = obj.get("timestamp").and_then(|v| v.as_str()).and_then(|t| DateTime::parse_from_rfc3339(t).ok()).map(|d| d.with_timezone(&Utc)).unwrap_or(mod_time);
        return codex_quota_from_rate_limits(rl, ts);
    }
    None
}

#[allow(dead_code)]
fn iso(d: &DateTime<Utc>) -> String { d.to_rfc3339_opts(SecondsFormat::Secs, true) }

// MARK: - live limits (asked at launch, not only after a run)

/// Claude Code's sign-in token from the Keychain item it keeps ("Claude Code-credentials"), read through
/// /usr/bin/security (the tool Claude Code itself stores it with, so macOS doesn't prompt), with the plan name. None when
/// Claude Code isn't signed in with an account or the token has expired (Claude Code refreshes it on its next run;
/// Tensile never does). The token is only used for the request at hand, never stored or logged. Blocking.
pub fn claude_oauth_token() -> Option<(String, Option<String>)> {
    crate::shell::which("claude")?;
    let out = std::process::Command::new("/usr/bin/security").args(["find-generic-password", "-s", "Claude Code-credentials", "-w"])
        .stdin(std::process::Stdio::null()).stderr(std::process::Stdio::null()).output().ok()?;
    if !out.status.success() { return None; }
    let cred: Value = serde_json::from_slice(String::from_utf8_lossy(&out.stdout).trim().as_bytes()).ok()?;
    let oauth = cred.get("claudeAiOauth")?;
    let token = oauth.get("accessToken")?.as_str()?.to_string();
    if let Some(exp) = num(oauth.get("expiresAt")) { if exp / 1000.0 < Utc::now().timestamp() as f64 { return None; } }
    Some((token, oauth.get("subscriptionType").and_then(|v| v.as_str()).map(capitalized)))
}

/// Claude Code's plan usage from Anthropic's OAuth usage endpoint (`/api/oauth/usage`, the numbers Claude Code's own
/// /usage shows), with the sign-in token from `claude_oauth_token`.
pub fn claude_live() -> Option<CliQuota> {
    let (token, plan) = claude_oauth_token()?;
    let body = std::thread::spawn(move || -> Option<Value> {
        let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().ok()?;
        rt.block_on(async move {
            let client = reqwest::Client::builder().timeout(std::time::Duration::from_secs(12)).build().ok()?;
            let r = client.get("https://api.anthropic.com/api/oauth/usage").bearer_auth(token)
                .header("anthropic-beta", "oauth-2025-04-20").header("accept", "application/json").send().await.ok()?;
            if !r.status().is_success() { return None; }
            r.json::<Value>().await.ok()
        })
    }).join().ok()??;
    claude_quota_from_oauth_usage(&body, plan, Utc::now())
}

/// `/api/oauth/usage`: `{"five_hour":{"utilization":8.0,"resets_at":"…"},"seven_day":{…},"seven_day_opus":null,…}`
/// (utilization is already a percentage here).
pub fn claude_quota_from_oauth_usage(v: &Value, plan: Option<String>, now: DateTime<Utc>) -> Option<CliQuota> {
    let mut windows = vec![];
    for (key, title) in [("five_hour", "5-hour"), ("seven_day", "Weekly"), ("seven_day_opus", "Weekly (Opus)"), ("seven_day_sonnet", "Weekly (Sonnet)")] {
        let Some(w) = v.get(key).filter(|w| w.is_object()) else { continue };
        let Some(u) = num(w.get("utilization")) else { continue };
        let resets = w.get("resets_at").and_then(|r| r.as_str()).and_then(|r| DateTime::parse_from_rfc3339(r).ok()).map(|d| d.with_timezone(&Utc));
        windows.push(QuotaWindow { name: title.into(), used_percent: u, resets_at: resets });
    }
    if windows.is_empty() { return None; }
    let full = windows.iter().any(|w| w.used_percent >= 100.0);
    Some(CliQuota { id: "claude-code".into(), family: "Claude Code".into(), plan, windows, status: Some(if full { "rejected" } else { "allowed" }.into()), updated_at: now })
}

/// Codex's limits from `codex app-server` (`account/rateLimits/read`), the same numbers its /status shows.
pub fn codex_live() -> Option<CliQuota> {
    let reply = codex_rpc("account/rateLimits/read", Value::Null, 15.0)?;
    codex_quota_from_app_server(reply.get("result")?, Utc::now())
}

// MARK: - saved limit resets (Codex)

/// A limit reset the account has saved up.
#[derive(Clone, Debug, PartialEq)]
pub struct SavedReset { pub id: String, pub title: Option<String>, pub expires_at: Option<DateTime<Utc>> }
/// Codex accounts can save resets and use one to clear their current limits.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SavedResets { pub count: i64, pub resets: Vec<SavedReset> }

/// The saved resets in an `account/rateLimits/read` result; None when this Codex doesn't report them.
pub fn saved_resets(result: &Value) -> Option<SavedResets> {
    let r = result.get("rateLimitResetCredits").filter(|r| r.is_object())?;
    let text = |v: &Value, k: &str| v.get(k).and_then(|x| x.as_str()).map(String::from).filter(|s| !s.trim().is_empty());
    let resets = r.get("credits").and_then(|c| c.as_array()).map(|a| a.iter()
        .filter(|c| c.get("status").and_then(|s| s.as_str()).is_none_or(|s| s == "available"))
        .filter_map(|c| Some(SavedReset { id: text(c, "id")?, title: text(c, "title").or_else(|| text(c, "description")), expires_at: date(c.get("expiresAt")) })).collect()).unwrap_or_default();
    Some(SavedResets { count: r.get("availableCount").and_then(|c| c.as_i64()).unwrap_or(0), resets })
}
/// Asks Codex for the account's saved resets and its limits. Blocking.
pub fn codex_resets() -> Result<SavedResets, String> {
    let reply = codex_rpc("account/rateLimits/read", Value::Null, 15.0).ok_or("Codex didn't answer. Is it installed and signed in?")?;
    if let Some(e) = rpc_error(&reply) { return Err(e); }
    let result = reply.get("result").ok_or("Codex sent no limits.")?;
    if let Some(q) = codex_quota_from_app_server(result, Utc::now()) { record_quota(&q); }
    saved_resets(result).ok_or_else(|| "This version of Codex doesn't report saved resets. Update it in Library > Tools.".into())
}
/// Uses one saved reset (it can't be undone). `key` makes a repeated request count once. Blocking.
pub fn use_codex_reset(id: Option<&str>, key: &str) -> Result<String, String> {
    let mut p = serde_json::json!({"idempotencyKey": key});
    if let Some(id) = id { p["creditId"] = id.into(); }
    let reply = codex_rpc("account/rateLimitResetCredit/consume", p, 30.0).ok_or("Codex didn't answer, so the reset may or may not have been used. Check /resets again before retrying.")?;
    reset_outcome(&reply)
}
fn rpc_error(reply: &Value) -> Option<String> { reply.get("error").filter(|e| !e.is_null()).map(|e| e.get("message").and_then(|m| m.as_str()).unwrap_or("Codex refused the request.").to_string()) }
fn reset_outcome(reply: &Value) -> Result<String, String> {
    if let Some(e) = rpc_error(reply) { return Err(e); }
    match reply.pointer("/result/outcome").and_then(|o| o.as_str()) {
        Some("reset") => Ok("Your Codex limits are reset.".into()),
        Some("alreadyRedeemed") => Ok("That reset was already used; your limits are reset.".into()),
        Some("nothingToReset") => Err("Nothing to reset right now, so the reset was kept.".into()),
        Some("noCredit") => Err("There are no saved resets on this account.".into()),
        _ => Err("Codex gave an answer Tensile doesn't know. Check /resets.".into()),
    }
}

/// One request to `codex app-server` (JSON-RPC over stdio: initialize, initialized, then `method`); the whole reply
/// (`result` or `error`), or None when Codex is missing or doesn't answer within `timeout_secs`. Blocking.
pub fn codex_rpc(method: &str, params: Value, timeout_secs: f64) -> Option<Value> {
    use std::io::{BufRead, BufReader, Write};
    let bin = crate::shell::which("codex")?;
    let mut child = std::process::Command::new(bin).arg("app-server")
        .envs(crate::shell::child_env(&Default::default()))
        .stdin(std::process::Stdio::piped()).stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::null()).spawn().ok()?;
    let mut stdin = child.stdin.take()?;
    let stdout = child.stdout.take()?;
    let (tx, rx) = std::sync::mpsc::channel::<Value>();
    std::thread::spawn(move || {
        for line in BufReader::new(stdout).lines().map_while(Result::ok) {
            if let Ok(v) = serde_json::from_str::<Value>(&line) { if v.get("id").and_then(|i| i.as_i64()) == Some(2) { let _ = tx.send(v); return; } }
        }
    });
    let msgs = [
        serde_json::json!({"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {"clientInfo": {"name": "tensile-studio", "title": "Tensile Studio", "version": env!("CARGO_PKG_VERSION")}}}),
        serde_json::json!({"jsonrpc": "2.0", "method": "initialized", "params": {}}),
        serde_json::json!({"jsonrpc": "2.0", "id": 2, "method": method, "params": params}),
    ];
    for m in msgs { if writeln!(stdin, "{m}").is_err() { break; } }
    let reply = rx.recv_timeout(std::time::Duration::from_secs_f64(timeout_secs)).ok();
    let _ = child.kill();
    let _ = child.wait();
    reply
}

/// `account/rateLimits/read` result: `{"rateLimits":{"primary":{"usedPercent":0,"windowDurationMins":43200,"resetsAt":…},
/// "secondary":null,"planType":"free","rateLimitReachedType":null}}`.
pub fn codex_quota_from_app_server(result: &Value, now: DateTime<Utc>) -> Option<CliQuota> {
    let rl = result.get("rateLimits")?;
    let mut windows = vec![];
    for key in ["primary", "secondary"] {
        let Some(w) = rl.get(key).filter(|w| w.is_object()) else { continue };
        let Some(used) = num(w.get("usedPercent")) else { continue };
        let minutes = num(w.get("windowDurationMins")).unwrap_or(0.0) as i64;
        windows.push(QuotaWindow { name: window_name(minutes), used_percent: used, resets_at: date(w.get("resetsAt")) });
    }
    if windows.is_empty() { return None; }
    let reached = rl.get("rateLimitReachedType").and_then(|v| v.as_str());
    Some(CliQuota { id: "codex".into(), family: "Codex CLI".into(), plan: rl.get("planType").and_then(|v| v.as_str()).map(String::from), windows,
                    status: Some(if reached.is_none() { "allowed" } else { "rejected" }.into()), updated_at: now })
}

/// `grok usage` (Grok Build).
pub fn grok_live() -> Option<CliQuota> {
    let bin = crate::shell::which("grok")?;
    let out = std::process::Command::new(bin).arg("usage").envs(crate::shell::child_env(&Default::default())).env("GROK_DISABLE_AUTOUPDATER", "1")
        .stdin(std::process::Stdio::null()).stderr(std::process::Stdio::null()).output().ok()?;
    grok_quota_from_usage(&String::from_utf8_lossy(&out.stdout), Utc::now())
}

/// Asks every installed CLI that can report its plan limits (Claude Code, Codex, Grok Build) right now, in parallel,
/// records what came back and returns every CLI's latest limits. Blocking (a few seconds); run it off the UI thread.
pub fn refresh_live() -> Vec<CliQuota> {
    let jobs: Vec<std::thread::JoinHandle<Option<CliQuota>>> = vec![std::thread::spawn(claude_live), std::thread::spawn(codex_live), std::thread::spawn(grok_live)];
    for j in jobs { if let Ok(Some(q)) = j.join() { record_quota(&q); } }
    quotas()
}

// MARK: - analytics (Library > Usage chart)

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Granularity { Hours, Days, Months }

impl Granularity {
    pub const ALL: [Granularity; 3] = [Granularity::Hours, Granularity::Days, Granularity::Months];
    pub fn title(self) -> &'static str { match self { Granularity::Hours => "Hours", Granularity::Days => "Days", Granularity::Months => "Months" } }
    /// How far back the chart looks.
    pub fn span(self) -> &'static str { match self { Granularity::Hours => "last 24 hours", Granularity::Days => "last 30 days", Granularity::Months => "last 12 months" } }
    fn count(self) -> usize { match self { Granularity::Hours => 24, Granularity::Days => 30, Granularity::Months => 12 } }
}

/// One bar of the usage chart.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Bucket {
    pub start: DateTime<Utc>,
    /// Axis label: "14:00", "Dec 3", "Dec".
    pub label: String,
    /// Longer label for the tooltip: "Mon 14 Dec, 14:00–15:00".
    pub title: String,
    pub runs: i64,
    /// Whole prompt (input + cache read + cache write) and output tokens.
    pub input: i64,
    pub output: i64,
    pub cost_usd: f64,
    /// Tokens per agent family (Claude Code, Codex CLI, …), for stacked bars.
    pub by_family: BTreeMap<String, i64>,
}
impl Bucket { pub fn tokens(&self) -> i64 { self.input + self.output } }

fn floor_local(d: DateTime<Local>, g: Granularity) -> DateTime<Local> {
    use chrono::{Datelike, Timelike};
    let naive = match g {
        Granularity::Hours => d.date_naive().and_hms_opt(d.hour(), 0, 0).unwrap(),
        Granularity::Days => d.date_naive().and_hms_opt(0, 0, 0).unwrap(),
        Granularity::Months => chrono::NaiveDate::from_ymd_opt(d.year(), d.month(), 1).unwrap().and_hms_opt(0, 0, 0).unwrap(),
    };
    Local.from_local_datetime(&naive).earliest().unwrap_or(d)
}

fn step_back(d: DateTime<Local>, g: Granularity, n: i64) -> DateTime<Local> {
    use chrono::{Datelike, Months};
    match g {
        Granularity::Hours => d - chrono::Duration::hours(n),
        Granularity::Days => {
            let day = d.date_naive() - chrono::Duration::days(n);
            Local.from_local_datetime(&day.and_hms_opt(0, 0, 0).unwrap()).earliest().unwrap_or(d)
        }
        Granularity::Months => {
            let first = chrono::NaiveDate::from_ymd_opt(d.year(), d.month(), 1).unwrap() - Months::new(n as u32);
            Local.from_local_datetime(&first.and_hms_opt(0, 0, 0).unwrap()).earliest().unwrap_or(d)
        }
    }
}

/// Usage per hour (last 24), day (last 30) or month (last 12), oldest first, ending with the bucket holding `now`.
/// Empty buckets are kept so the chart's time axis is even.
pub fn series(entries: &[UsageEntry], g: Granularity, now: DateTime<Utc>) -> Vec<Bucket> {
    let cur = floor_local(now.with_timezone(&Local), g);
    let n = g.count();
    let starts: Vec<DateTime<Local>> = (0..n).rev().map(|i| step_back(cur, g, i as i64)).collect();
    let mut out: Vec<Bucket> = starts.iter().map(|s| {
        let (label, title) = match g {
            Granularity::Hours => (s.format("%H:%M").to_string(), format!("{}, {}–{}", s.format("%a %-d %b"), s.format("%H:00"), (*s + chrono::Duration::hours(1)).format("%H:00"))),
            Granularity::Days => (s.format("%b %-d").to_string(), s.format("%a %-d %b %Y").to_string()),
            Granularity::Months => (s.format("%b").to_string(), s.format("%B %Y").to_string()),
        };
        Bucket { start: s.with_timezone(&Utc), label, title, ..Default::default() }
    }).collect();
    let first = starts[0].with_timezone(&Utc);
    for e in entries {
        if e.date < first || e.date > now { continue; }
        let at = floor_local(e.date.with_timezone(&Local), g).with_timezone(&Utc);
        let Some(b) = out.iter_mut().rev().find(|b| b.start <= at) else { continue };
        let tokens_in = e.input + e.cache_read + e.cache_write;
        b.runs += 1;
        b.input += tokens_in;
        b.output += e.output;
        b.cost_usd += e.cost_usd.unwrap_or(0.0);
        *b.by_family.entry(e.family.clone()).or_default() += tokens_in + e.output;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::*;

    #[test]
    fn ledger_round_trip_and_format() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("usage-ledger.jsonl");
        let agent = AgentDescriptor::new("lmstudio:q", "Q", "LM Studio", AgentKind::Local, Backend::OpenAiCompatible, "q", "lmstudio");
        let mut run = Run::new(RunKind::Task, "t", "p", "p", None, agent, "/w", None, None, PermissionMode::WorkspaceWrite);
        run.usage = TokenUsage { input: 10, output: 5, reasoning: 0, cache_read: 2, cache_write: 1, estimated: false };
        run.status = RunStatus::Succeeded;
        run.ended_at = Some(Utc::now());
        append_to(&file, &run);
        run.cost_usd = Some(0.5);
        append_to(&file, &run);
        run.kind = RunKind::ImportSkills;
        append_to(&file, &run);
        let text = std::fs::read_to_string(&file).unwrap();
        assert_eq!(text.lines().count(), 2);
        let first: Value = serde_json::from_str(text.lines().next().unwrap()).unwrap();
        assert_eq!(first["agentID"], "lmstudio:q");
        assert_eq!(first["kind"], "local");
        assert!(first.get("costUSD").is_none(), "nil optionals are omitted like Swift's encoder");
        assert!(!first["date"].as_str().unwrap().contains('.'), "no fractional seconds");
        let t = totals(&load_from(&file, local_midnight()));
        assert_eq!(t.len(), 1);
        assert_eq!((t[0].runs, t[0].input, t[0].output), (2, 26, 10));
        assert!((t[0].cost_usd - 0.5).abs() < 1e-9);
        // A line written by the Swift app decodes.
        let swift = r#"{"agentID":"claude-code:default","cacheRead":3,"cacheWrite":0,"date":"2026-11-24T10:00:00Z","family":"Claude Code","input":1,"kind":"cliAgent","model":"claude-opus-5-5","output":2,"succeeded":true,"costUSD":0.1,"durationMs":1200}"#;
        assert!(serde_json::from_str::<UsageEntry>(swift).is_ok());
    }

    #[test]
    fn grok_usage_becomes_quota() {
        let now = Local.with_ymd_and_hms(2026, 12, 8, 15, 0, 0).unwrap().with_timezone(&Utc);
        let q = grok_quota_from_usage("Plan: Premium\nWeekly limit: 17%\nNext reset: December 15, 01:01\n", now).unwrap();
        assert_eq!((q.id.as_str(), q.plan.as_deref()), ("grok-build", Some("Premium")));
        assert_eq!(q.windows.iter().map(|w| w.name.as_str()).collect::<Vec<_>>(), ["Weekly"]);
        assert_eq!(q.windows[0].used_percent, 17.0);
        let r = q.windows[0].resets_at.unwrap().with_timezone(&Local);
        assert_eq!(r.format("%Y-%m-%d %H:%M").to_string(), "2026-12-15 01:01");
        // A January reset seen in December belongs to next year.
        let jan = grok_quota_from_usage("Weekly limit: 3%\nNext reset: January 2, 09:00", now).unwrap().windows[0].resets_at.unwrap();
        assert_eq!(jan.with_timezone(&Local).format("%Y").to_string(), "2027");
        assert!(grok_quota_from_usage("Not logged in", now).is_none());
    }

    #[test]
    fn claude_rate_limit_event() {
        let line = r#"{"type":"rate_limit_event","rate_limit_info":{"status":"allowed","resetsAt":1795710000,"rateLimitType":"five_hour","unifiedWindows":{"five_hour":{"utilization":0.53,"resetsAt":1795710000,"status":"allowed"},"seven_day":{"utilization":0.29,"resetsAt":1795946400,"status":"allowed"}}}}"#;
        let q = claude_quota_from_event(&serde_json::from_str(line).unwrap()).unwrap();
        assert_eq!(q.id, "claude-code");
        assert_eq!(q.windows.iter().map(|w| w.name.as_str()).collect::<Vec<_>>(), vec!["5-hour", "Weekly"]);
        assert!((q.windows[0].used_percent - 53.0).abs() < 0.01);
        assert_eq!(q.windows[1].resets_at, Utc.timestamp_opt(1795946400, 0).single());
    }

    #[test]
    fn claude_oauth_usage_and_codex_app_server_become_quotas() {
        let now = Utc::now();
        let body: Value = serde_json::from_str(r#"{"five_hour":{"utilization":8.0,"resets_at":"2026-12-14T21:40:00.263288+00:00"},"seven_day":{"utilization":100.0,"resets_at":"2026-12-20T10:00:00+00:00"},"seven_day_opus":null}"#).unwrap();
        let q = claude_quota_from_oauth_usage(&body, Some("Pro".into()), now).unwrap();
        assert_eq!(q.windows.iter().map(|w| (w.name.as_str(), w.used_percent)).collect::<Vec<_>>(), vec![("5-hour", 8.0), ("Weekly", 100.0)]);
        assert_eq!(q.status.as_deref(), Some("rejected"));
        assert_eq!(q.windows[0].resets_at.unwrap().format("%H:%M").to_string(), "21:40");
        assert!(claude_quota_from_oauth_usage(&serde_json::json!({"five_hour": null}), None, now).is_none());
        let r: Value = serde_json::from_str(r#"{"rateLimits":{"primary":{"usedPercent":12,"windowDurationMins":300,"resetsAt":1799859051},"secondary":{"usedPercent":40,"windowDurationMins":10080,"resetsAt":1799959051},"planType":"plus","rateLimitReachedType":null}}"#).unwrap();
        let c = codex_quota_from_app_server(&r, now).unwrap();
        assert_eq!(c.windows.iter().map(|w| w.name.as_str()).collect::<Vec<_>>(), vec!["5-hour", "Weekly"]);
        assert_eq!((c.plan.as_deref(), c.status.as_deref()), (Some("plus"), Some("allowed")));
    }

    #[test]
    fn saved_resets_and_what_using_one_did() {
        // The shape codex-cli 0.179 sends.
        let r = serde_json::json!({"rateLimits": {}, "rateLimitResetCredits": {"availableCount": 2, "credits": [
            {"id": "c1", "status": "available", "resetType": "codex", "title": "Holiday reset", "grantedAt": 1798000000, "expiresAt": 1799000000},
            {"id": "c2", "status": "redeemed", "resetType": "codex", "grantedAt": 1798000000}]}});
        let s = saved_resets(&r).unwrap();
        assert_eq!((s.count, s.resets.len(), s.resets[0].title.as_deref()), (2, 1, Some("Holiday reset")));
        assert!(s.resets[0].expires_at.is_some());
        assert_eq!(saved_resets(&serde_json::json!({"rateLimitResetCredits": {"availableCount": 0, "credits": null}})), Some(SavedResets::default()));
        assert!(saved_resets(&serde_json::json!({"rateLimits": {}})).is_none());
        let out = |o: &str| reset_outcome(&serde_json::json!({"result": {"outcome": o}}));
        assert!(out("reset").is_ok() && out("alreadyRedeemed").is_ok());
        assert!(out("nothingToReset").unwrap_err().contains("kept") && out("noCredit").is_err() && out("new").is_err());
        assert_eq!(reset_outcome(&serde_json::json!({"error": {"message": "signed out"}})), Err("signed out".into()));
    }

    #[test]
    fn series_buckets_by_hour_day_and_month() {
        let now = Local.with_ymd_and_hms(2026, 12, 14, 15, 30, 0).unwrap().with_timezone(&Utc);
        let e = |d: DateTime<Utc>, fam: &str, i: i64, o: i64| UsageEntry { date: d, agent_id: "a".into(), family: fam.into(), model: "m".into(),
            kind: AgentKind::CliAgent, input: i, output: o, cache_read: 0, cache_write: 0, cost_usd: Some(0.25), duration_ms: None, succeeded: true };
        let at = |y, mo, d, h, mi| Local.with_ymd_and_hms(y, mo, d, h, mi, 0).unwrap().with_timezone(&Utc);
        let entries = vec![e(at(2026, 12, 14, 15, 5), "Claude Code", 100, 10), e(at(2026, 12, 14, 9, 59), "Codex CLI", 50, 5),
                           e(at(2026, 12, 2, 12, 0), "Claude Code", 7, 0), e(at(2026, 3, 1, 0, 0), "Claude Code", 1, 1), e(at(2025, 1, 1, 0, 0), "Old", 9, 9)];
        let h = series(&entries, Granularity::Hours, now);
        assert_eq!(h.len(), 24);
        assert_eq!(h.last().unwrap().label, "15:00");
        assert_eq!(h.last().unwrap().tokens(), 110);
        assert_eq!(h.iter().find(|b| b.label == "09:00").unwrap().by_family.get("Codex CLI"), Some(&55));
        assert_eq!(h.iter().map(|b| b.runs).sum::<i64>(), 2, "older entries fall outside the last 24 hours");
        let d = series(&entries, Granularity::Days, now);
        assert_eq!(d.len(), 30);
        assert_eq!(d.last().unwrap().tokens(), 165);
        assert_eq!(d.iter().find(|b| b.label == "Dec 2").unwrap().input, 7);
        let m = series(&entries, Granularity::Months, now);
        assert_eq!(m.len(), 12);
        assert_eq!(m.first().unwrap().label, "Jan");
        assert_eq!(m.iter().find(|b| b.label == "Mar").unwrap().runs, 1);
        assert_eq!(m.iter().map(|b| b.runs).sum::<i64>(), 4, "the 2025 entry is outside the last 12 months");
        assert!((m.last().unwrap().cost_usd - 0.75).abs() < 1e-9);
    }

    #[test]
    fn codex_rate_limits_from_session_file() {
        let home = tempfile::tempdir().unwrap();
        let dir = home.path().join(".codex/sessions/2026/11/24");
        std::fs::create_dir_all(&dir).unwrap();
        let line = r#"{"timestamp":"2026-11-24T16:30:00.000Z","type":"event_msg","payload":{"type":"token_count","rate_limits":{"primary":{"used_percent":9.0,"window_minutes":43200,"resets_at":1796893521},"secondary":null,"plan_type":"free","rate_limit_reached_type":null}}}"#;
        std::fs::write(dir.join("rollout-2026-11-24T21-58-51-x.jsonl"), format!("{{\"type\":\"session_meta\"}}\n{line}\n")).unwrap();
        let q = codex_latest(home.path()).unwrap();
        assert_eq!(q.plan.as_deref(), Some("free"));
        assert_eq!(q.windows[0].name, "Monthly");
        assert_eq!(q.windows[0].used_percent, 9.0);
    }
}
