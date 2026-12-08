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
