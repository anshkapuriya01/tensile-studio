//! Data written by the Swift app loads in the Rust engine: real run files and the real settings.json.
//! Read-only against the user's files (nothing is written back to them).
use std::path::{Path, PathBuf};
use tensile_core::model::Run;
use tensile_core::settings::StudioSettings;

fn home() -> PathBuf { PathBuf::from(std::env::var("HOME").unwrap()) }

/// Run files under ~ (depth ≤ 6), like `find ~ -maxdepth 6 -path '*/.tensile/runs/*.json'`.
fn real_runs(limit: usize) -> Vec<PathBuf> {
    let mut out = vec![];
    for e in walkdir::WalkDir::new(home()).max_depth(6).into_iter()
        .filter_entry(|e| {
            let n = e.file_name().to_string_lossy();
            !(e.file_type().is_dir() && (n == "Library" || n == "node_modules" || n == ".Trash" || n == "target" || n.starts_with("target-")))
        })
        .flatten()
    {
        let p = e.path();
        if p.extension().map(|x| x == "json").unwrap_or(false)
            && p.parent().and_then(|d| d.file_name()).map(|n| n == "runs").unwrap_or(false)
            && p.parent().and_then(|d| d.parent()).and_then(|d| d.file_name()).map(|n| n == ".tensile").unwrap_or(false)
        {
            out.push(p.to_path_buf());
            if out.len() >= limit { break; }
        }
    }
    out
}

fn check_run(path: &Path) {
    let text = std::fs::read_to_string(path).unwrap();
    let run: Run = serde_json::from_str(&text).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    assert!(!run.id.is_empty());
    let raw: serde_json::Value = serde_json::from_str(&text).unwrap();
    assert_eq!(raw["id"].as_str(), Some(run.id.as_str()));
    assert_eq!(raw["prompt"].as_str(), Some(run.prompt.as_str()));
    // Re-serialize and decode again: same Run, and every key Swift wrote survives.
    let back = serde_json::to_string(&run).unwrap();
    let again: Run = serde_json::from_str(&back).unwrap();
    assert_eq!(again, run, "{}", path.display());
    let back_raw: serde_json::Value = serde_json::from_str(&back).unwrap();
    for (k, v) in raw.as_object().unwrap() {
        // planID/taskID: plan-era runs; the current Swift Run drops them too (testOldPlanRunsStillLoad).
        if v.is_null() || k == "planID" || k == "taskID" { continue; }
        assert!(back_raw.get(k).is_some(), "{}: key {k} lost on re-serialize", path.display());
    }
}

#[test]
fn real_swift_run_json_round_trips() {
    let runs = real_runs(25);
    if runs.is_empty() { eprintln!("no Swift run files under ~; skipped"); return; }
    for p in &runs { check_run(p); }
    eprintln!("{} real run files round-tripped", runs.len());
}

#[test]
fn fixture_run_round_trips() {
    check_run(&Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/swift_run.json"));
}

#[test]
fn real_settings_json_loads() {
    let p = home().join("Library/Application Support/TensileStudio/settings.json");
    let Ok(text) = std::fs::read_to_string(&p) else { eprintln!("no settings.json; skipped"); return };
    let s: StudioSettings = serde_json::from_str(&text).expect("settings.json decodes");
    assert_eq!(StudioSettings::load_from(&p), s);
    let raw: serde_json::Value = serde_json::from_str(&text).unwrap();
    if let Some(c) = raw["concurrency"].as_i64() { assert_eq!(s.concurrency, c); }
}
