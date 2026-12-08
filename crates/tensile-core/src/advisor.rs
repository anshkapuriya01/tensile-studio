//! The suggested agent for a prompt: task size, this Mac's memory and bandwidth, and each local model's fit and
//! speed. Port of ModelAdvisor.swift (MachineInfo, TaskSize, ModelAssessment, ModelAdvisor.assess/suggest).
use std::collections::{HashMap, HashSet};
use std::time::{Duration, Instant};

use once_cell::sync::Lazy;
use parking_lot::Mutex;
use regex::Regex;

use crate::model::{AgentDescriptor, AgentKind, RunStatus};

/// Below this speed a local model is too slow to beat an agent CLI, even on a small task.
pub const MIN_TOKENS_PER_SECOND: f64 = 12.0;

// MARK: - This Mac

#[derive(Clone, Debug, PartialEq)]
pub struct MachineInfo {
    pub chip: String,
    pub total_bytes: f64,
    /// Memory free right now (free + inactive + purgeable + speculative pages).
    pub available_bytes: f64,
    /// Metal's recommended working set (about 3/4 of RAM on Apple Silicon), capped at 80% of RAM.
    pub gpu_budget_bytes: f64,
}

static MACHINE_CACHE: Lazy<Mutex<Option<(Instant, MachineInfo)>>> = Lazy::new(|| Mutex::new(None));

fn sysctl_bytes(name: &str) -> Option<Vec<u8>> {
    let cname = std::ffi::CString::new(name).ok()?;
    let mut size: libc::size_t = 0;
    unsafe {
        if libc::sysctlbyname(cname.as_ptr(), std::ptr::null_mut(), &mut size, std::ptr::null_mut(), 0) != 0 || size == 0 {
            return None;
        }
        let mut buf = vec![0u8; size];
        if libc::sysctlbyname(cname.as_ptr(), buf.as_mut_ptr() as *mut libc::c_void, &mut size, std::ptr::null_mut(), 0) != 0 {
            return None;
        }
        buf.truncate(size);
        Some(buf)
    }
}

/// A string sysctl such as machdep.cpu.brand_string.
pub fn sysctl_string(name: &str) -> Option<String> {
    let b = sysctl_bytes(name)?;
    let end = b.iter().position(|&c| c == 0).unwrap_or(b.len());
    let s = String::from_utf8_lossy(&b[..end]).trim().to_string();
    (!s.is_empty()).then_some(s)
}

/// An integer sysctl (4 or 8 bytes) such as hw.memsize.
pub fn sysctl_u64(name: &str) -> Option<u64> {
    let b = sysctl_bytes(name)?;
    match b.len() {
        8 => Some(u64::from_ne_bytes(b[..8].try_into().ok()?)),
        4 => Some(u32::from_ne_bytes(b[..4].try_into().ok()?) as u64),
        _ => None,
    }
}

/// `MTLCreateSystemDefaultDevice().recommendedMaxWorkingSetSize` through the Objective-C runtime (no extra crates).
#[cfg(target_os = "macos")]
pub fn metal_recommended_working_set() -> Option<f64> {
    use std::ffi::c_void;
    #[link(name = "Metal", kind = "framework")]
    extern "C" { fn MTLCreateSystemDefaultDevice() -> *mut c_void; }
    #[link(name = "objc")]
    extern "C" {
        fn sel_registerName(name: *const libc::c_char) -> *const c_void;
        fn objc_msgSend();
        fn objc_release(obj: *mut c_void);
    }
    unsafe {
        let device = MTLCreateSystemDefaultDevice();
        if device.is_null() { return None; }
        let sel = sel_registerName(c"recommendedMaxWorkingSetSize".as_ptr());
        let send: unsafe extern "C" fn(*mut c_void, *const c_void) -> u64 = std::mem::transmute(objc_msgSend as unsafe extern "C" fn());
        let v = send(device, sel);
        objc_release(device);
        Some(v as f64)
    }
}
#[cfg(not(target_os = "macos"))]
pub fn metal_recommended_working_set() -> Option<f64> { None }

/// Bytes free right now from `vm_stat` output: (free + inactive + purgeable + speculative) pages * page size.
pub fn parse_vm_stat(text: &str) -> Option<f64> {
    let page = text
        .lines()
        .next()
        .and_then(|l| l.split("page size of ").nth(1))
        .and_then(|r| r.split_whitespace().next())
        .and_then(|n| n.parse::<f64>().ok())
        .unwrap_or(16384.0);
    let mut pages = 0.0;
    let mut found = false;
    for line in text.lines() {
        let Some((key, val)) = line.split_once(':') else { continue };
        if matches!(key.trim(), "Pages free" | "Pages inactive" | "Pages purgeable" | "Pages speculative") {
            if let Ok(n) = val.trim().trim_end_matches('.').parse::<f64>() {
                pages += n;
                found = true;
            }
        }
    }
    found.then_some(pages * page)
}

impl MachineInfo {
    /// Reads sysctl (hw.memsize, machdep.cpu.brand_string) and vm_stat. Cached for a few seconds.
    pub fn current() -> MachineInfo {
        let mut cache = MACHINE_CACHE.lock();
        if let Some((at, m)) = cache.as_ref() {
            if at.elapsed() < Duration::from_secs(5) {
                return m.clone();
            }
        }
        let m = Self::read();
        *cache = Some((Instant::now(), m.clone()));
        m
    }

    fn read() -> MachineInfo {
        let total = sysctl_u64("hw.memsize").map(|v| v as f64).unwrap_or(8e9);
        let available = std::process::Command::new("/usr/bin/vm_stat")
            .env("LC_ALL", "C")
            .output()
            .ok()
            .and_then(|o| parse_vm_stat(&String::from_utf8_lossy(&o.stdout)))
            .unwrap_or(total * 0.4)
            .clamp(0.0, total);
        // Metal's recommendedMaxWorkingSetSize, as the Swift app reads it; if Metal is unavailable, the GPU wired
        // limit when the user raised it, else about 3/4 of unified memory.
        let budget = metal_recommended_working_set().filter(|b| *b > 0.0).unwrap_or_else(|| match sysctl_u64("iogpu.wired_limit_mb") {
            Some(mb) if mb > 0 => mb as f64 * 1024.0 * 1024.0,
            _ => total * 0.75,
        });
        MachineInfo {
            chip: sysctl_string("machdep.cpu.brand_string").unwrap_or_else(|| "Apple silicon".into()),
            total_bytes: total,
            available_bytes: available,
            gpu_budget_bytes: budget.min(total * 0.8),
        }
    }

    /// Unified-memory bandwidth in GB/s, from Apple's published figures. Generation speed of a local model is
    /// bounded by how fast its active weights can be read once per token.
    pub fn bandwidth_gbs(&self) -> f64 {
        static GEN: Lazy<Regex> = Lazy::new(|| Regex::new(r"m(\d+)").unwrap());
        let c = self.chip.to_lowercase();
        let gen: i64 = GEN.captures(&c).and_then(|m| m[1].parse().ok()).unwrap_or(0);
        let tier = if c.contains("ultra") { 3 } else if c.contains("max") { 2 } else if c.contains("pro") { 1 } else { 0 };
        let row: Option<[f64; 4]> = match gen {
            1 => Some([68.0, 200.0, 400.0, 800.0]),
            2 => Some([100.0, 200.0, 400.0, 800.0]),
            3 => Some([100.0, 150.0, 400.0, 800.0]),
            4 => Some([120.0, 273.0, 546.0, 819.0]),
            5 => Some([153.0, 307.0, 614.0, 1228.0]),
            g if g > 5 => Some([160.0, 320.0, 640.0, 1280.0]),
            _ => None,
        };
        row.map(|r| r[tier]).unwrap_or(100.0)
    }
}

// MARK: - How big a task is

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TaskSize { Small, Medium, Large }
impl TaskSize {
    pub fn title(self) -> &'static str {
        match self { TaskSize::Small => "Small", TaskSize::Medium => "Medium", TaskSize::Large => "Large" }
    }

    /// From a free-form prompt: short, contained edits are small; building, redesigning or touching the whole
    /// project is large.
    pub fn from_prompt(prompt: &str) -> TaskSize {
        const BIG: [&str; 27] = ["build", "implement", "redesign", "architecture", "migrate", "migration", "rewrite", "app", "application",
            "system", "platform", "entire", "whole", "full", "authentication", "auth", "payments", "dashboard",
            "backend", "database", "deploy", "refactor", "scaffold", "website", "integrate", "integration", "audit"];
        const SMALL: [&str; 33] = ["typo", "typos", "rename", "comment", "comments", "tweak", "minor", "small", "quick", "color", "colour",
            "label", "text", "copy", "wording", "spacing", "padding", "margin", "bump", "lint", "log", "docstring",
            "readme", "title", "icon", "button", "link", "font", "one", "single", "change", "update", "remove"];
        let p = prompt.to_lowercase();
        let words: Vec<&str> = p.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).collect();
        let set: HashSet<&str> = words.iter().copied().collect();
        let big = set.iter().filter(|w| BIG.contains(w)).count();
        let small = set.iter().filter(|w| SMALL.contains(w)).count();
        if words.len() > 70 || big >= 2 { return TaskSize::Large; }
        if big == 1 { return if words.len() > 30 { TaskSize::Large } else { TaskSize::Medium }; }
        if small > 0 && words.len() <= 30 { return TaskSize::Small; }
        if words.len() <= 12 { TaskSize::Small } else { TaskSize::Medium }
    }
}

// MARK: - Local model assessment

#[derive(Clone, Debug, PartialEq)]
pub struct ModelAssessment {
    pub agent_id: String,
    pub params_b: Option<f64>,
    pub active_b: Option<f64>,
    pub quant_bits: f64,
    pub need_bytes: f64,
    pub fits_machine: bool,
    pub fits_now: bool,
    pub tokens_per_second: f64,
    pub measured_speed: bool,
    pub code_grade: bool,
    pub capable_of_small: bool,
    pub effective_b: f64,
    /// Why it can't be suggested, in plain words; None when usable.
    pub problem: Option<String>,
}
impl ModelAssessment { pub fn usable(&self) -> bool { self.problem.is_none() } }

const CODE_FAMILIES: [&str; 10] = ["coder", "codestral", "devstral", "starcoder2", "gpt-oss", "qwen3", "glm-4", "deepseek-v", "granite-4", "magistral"];
const WEAK_FAMILIES: [&str; 8] = ["llama-2", "llama2", "codellama", "tinyllama", "phi-2", "gpt2", "gemma-2b", "smollm"];
const NON_TEXT: [&str; 10] = ["embed", "whisper", "rerank", "image", "flux", "diffusion", "sdxl", "tts", "vae", "stable-"];

/// First match of an anchored `re` tried at each position of `t`, emulating the look-arounds of the Swift
/// regexes (the regex crate has none): the char before the match must not satisfy `bad_before`, the char after
/// it must not satisfy `bad_after`.
fn first_match(t: &str, re: &Regex, bad_before: Option<fn(char) -> bool>, bad_after: Option<fn(char) -> bool>) -> Option<Vec<f64>> {
    let mut prev: Option<char> = None;
    for (i, c) in t.char_indices() {
        let before_ok = match (bad_before, prev) { (Some(f), Some(p)) => !f(p), _ => true };
        prev = Some(c);
        if !before_ok { continue; }
        let Some(caps) = re.captures(&t[i..]) else { continue };
        let end = caps.get(0).unwrap().end();
        if let Some(f) = bad_after {
            if t[i + end..].chars().next().map(f).unwrap_or(false) { continue; }
        }
        return Some((1..caps.len()).filter_map(|k| caps.get(k).and_then(|m| m.as_str().parse().ok())).collect());
    }
    None
}

/// Total and active parameters (billions) parsed from text such as "30B-A3B", "7.6B", "qwen3:8b", "8x7b" or "500M".
pub fn parse_params(text: &str) -> (Option<f64>, Option<f64>) {
    static MOE: Lazy<Regex> = Lazy::new(|| Regex::new(r"^(\d+(?:\.\d+)?)b[-_ ]?a(\d+(?:\.\d+)?)b").unwrap());
    static EXPERTS: Lazy<Regex> = Lazy::new(|| Regex::new(r"^(\d+)x(\d+(?:\.\d+)?)b").unwrap());
    static BILLIONS: Lazy<Regex> = Lazy::new(|| Regex::new(r"^(\d+(?:\.\d+)?)\s?b").unwrap());
    static MILLIONS: Lazy<Regex> = Lazy::new(|| Regex::new(r"^(\d+(?:\.\d+)?)\s?m").unwrap());
    fn letter(c: char) -> bool { c.is_ascii_lowercase() }
    fn alnum_dot(c: char) -> bool { c.is_ascii_lowercase() || c.is_ascii_digit() || c == '.' }
    let t = text.to_lowercase();
    if let Some(v) = first_match(&t, &MOE, None, None) {
        if v.len() == 2 { return (Some(v[0]), Some(v[1])); }
    }
    if let Some(v) = first_match(&t, &EXPERTS, None, Some(letter)) {
        if v.len() == 2 { return (Some(v[0] * v[1] * 0.8), Some(v[1] * 2.0 * 0.9)); }
    }
    if let Some(&total) = first_match(&t, &BILLIONS, Some(alnum_dot), Some(letter)).as_ref().and_then(|v| v.first()) {
        return (Some(total), None);
    }
    if let Some(&m) = first_match(&t, &MILLIONS, Some(alnum_dot), Some(letter)).as_ref().and_then(|v| v.first()) {
        return (Some(m / 1000.0), None);
    }
    (None, None)
}

/// Bits per weight from a quantisation label in the name or details.
pub fn quant_bits(text: &str) -> f64 {
    const TABLE: [(&str, f64); 20] = [("q2", 2.8), ("q3", 3.6), ("iq2", 2.5), ("iq3", 3.4), ("q4", 4.6), ("iq4", 4.4), ("mxfp4", 4.25),
        ("q5", 5.6), ("q6", 6.6), ("q8", 8.5), ("2bit", 2.5), ("3bit", 3.5), ("4bit", 4.5),
        ("5bit", 5.5), ("6bit", 6.5), ("8bit", 8.5), ("bf16", 16.0), ("fp16", 16.0), ("f16", 16.0), ("f32", 32.0)];
    let t = text.to_lowercase();
    TABLE.iter().find(|(k, _)| t.contains(k)).map(|(_, v)| *v).unwrap_or(4.6)
}

/// Local models Tensile can judge: served models (not layer streaming, the on-device model or SSD-streaming
/// Colibri, which are slow).
pub fn is_candidate(a: &AgentDescriptor) -> bool {
    a.available && a.kind == AgentKind::Local && a.family != "Colibri"
}

pub fn assess(a: &AgentDescriptor, machine: &MachineInfo, measured_tps: Option<f64>) -> ModelAssessment {
    let file_name = a.model_path.as_deref().map(|p| p.rsplit('/').next().unwrap_or(p).to_string()).unwrap_or_default();
    let text = [a.name.as_str(), a.model.as_str(), a.params.as_deref().unwrap_or(""), a.detail.as_deref().unwrap_or(""), file_name.as_str()].join(" ");
    let lower = text.to_lowercase();
    let (mut total, mut active) = parse_params(a.params.as_deref().unwrap_or(""));
    if total.is_none() { (total, active) = parse_params(&text); }
    if active.is_none() {
        if let Some(moe) = parse_params(&text).1 { active = Some(moe); }
    }
    let bits = quant_bits(&text);
    let weights = a.size_bytes.filter(|s| *s > 0.0).or_else(|| total.map(|t| t * 1e9 * bits / 8.0)).unwrap_or(0.0);
    if total.is_none() && weights > 0.0 { total = Some(weights / (bits / 8.0) / 1e9); }
    let p = total.unwrap_or(0.0);
    let kv = (0.6 + 0.08 * p).min(6.0) * 1e9;
    let need = weights * 1.05 + kv + 0.6e9;
    let fits_machine = weights > 0.0 && need <= machine.gpu_budget_bytes;
    let fits_now = weights > 0.0 && need <= machine.available_bytes + 1e9;
    let active_bytes = active.map(|x| x * 1e9 * bits / 8.0).unwrap_or(weights);
    let estimated = if active_bytes > 0.0 { machine.bandwidth_gbs() * 1e9 * 0.6 / active_bytes } else { 0.0 };
    let speed = measured_tps.unwrap_or(estimated);
    let code_grade = CODE_FAMILIES.iter().any(|f| lower.contains(f));
    // Quality estimate in "dense billions": recent mixture-of-experts models land well above sqrt(total * active),
    // and 2-3 bit quants lose a lot of coding accuracy.
    let mut effective = active.map(|x| (p * x).sqrt() * 1.6).unwrap_or(p);
    if bits < 3.0 { effective *= 0.5 } else if bits < 4.0 { effective *= 0.7 }
    let not_for_code = NON_TEXT.iter().any(|f| lower.contains(f));
    let weak = not_for_code || WEAK_FAMILIES.iter().any(|f| lower.contains(f));
    let capable = !weak && if code_grade { effective >= 7.0 } else { effective >= 12.0 };

    let problem = if not_for_code {
        Some("not a text model for code (image, audio or embeddings)".to_string())
    } else if weak {
        Some("an older model, not good at code edits".into())
    } else if weights == 0.0 {
        Some("its size is unknown, so Tensile can't check it fits".into())
    } else if !fits_machine {
        Some(format!("needs {:.1} GB, more than this Mac can give a model ({:.1} GB)", need / 1e9, machine.gpu_budget_bytes / 1e9))
    } else if !fits_now {
        Some(format!("needs {:.1} GB, only {:.1} GB free right now; close some apps to free {:.1} GB",
                     need / 1e9, machine.available_bytes / 1e9, (need - machine.available_bytes) / 1e9))
    } else if !capable {
        Some(if bits < 4.0 { "too heavily quantised to edit code reliably" } else { "too small to edit code reliably" }.into())
    } else if speed < MIN_TOKENS_PER_SECOND {
        Some(format!("too slow here (about {speed:.0} tokens/s)"))
    } else {
        None
    };
    ModelAssessment {
        agent_id: a.id.clone(), params_b: total, active_b: active, quant_bits: bits, need_bytes: need, fits_machine, fits_now,
        tokens_per_second: speed, measured_speed: measured_tps.is_some(), code_grade, capable_of_small: capable,
        effective_b: effective, problem,
    }
}

fn rank(a: &ModelAssessment) -> f64 {
    // Prefer code-grade families, then quality (parameters), then speed.
    (if a.code_grade { 1000.0 } else { 0.0 }) + a.effective_b * 10.0 + a.tokens_per_second.min(80.0) / 10.0
}

#[derive(Clone, Debug, PartialEq)]
pub struct Suggestion { pub agent_id: String, pub is_local: bool, pub size: TaskSize, pub reason: String }

/// Small tasks go to a capable local model that fits and is fast enough; security/devops, medium and large tasks
/// go to the preferred agent CLI. `measured` maps agent id -> tokens/s measured from earlier runs.
pub fn suggest(size: TaskSize, category: &str, agents: &[AgentDescriptor], machine: &MachineInfo, preferred_id: Option<&str>,
               measured: &HashMap<String, f64>) -> Option<Suggestion> {
    let risky_for_local = matches!(category, "security" | "devops");
    let mut local_note = String::new();
    if size == TaskSize::Small && !risky_for_local {
        let assessed: Vec<(&AgentDescriptor, ModelAssessment)> = agents
            .iter()
            .filter(|a| is_candidate(a))
            .map(|a| (a, assess(a, machine, measured.get(&a.id).copied())))
            .collect();
        // Swift's max(by:) keeps the last of equal maxima.
        let mut best: Option<&(&AgentDescriptor, ModelAssessment)> = None;
        for x in assessed.iter().filter(|x| x.1.usable()) {
            if best.map_or(true, |b| rank(&b.1) <= rank(&x.1)) { best = Some(x); }
        }
        if let Some((agent, a)) = best {
            return Some(Suggestion {
                agent_id: agent.id.clone(), is_local: true, size,
                reason: format!("Small task, so a local model: {} needs {:.1} of {:.1} GB free and runs at about {:.0} tokens/s{}.",
                                agent.short_name(), a.need_bytes / 1e9, machine.available_bytes / 1e9, a.tokens_per_second,
                                if a.measured_speed { " (measured)" } else { "" }),
            });
        }
        // Swift's min(by:) keeps the first of equal minima.
        let mut closest: Option<&(&AgentDescriptor, ModelAssessment)> = None;
        for x in assessed.iter().filter(|x| x.1.capable_of_small) {
            if closest.map_or(true, |c| x.1.need_bytes < c.1.need_bytes) { closest = Some(x); }
        }
        if let Some((agent, why)) = closest.or(assessed.first()).and_then(|(a, x)| x.problem.as_ref().map(|p| (a, p))) {
            local_note = format!(" No local model qualifies ({}: {why}).", agent.short_name());
        } else if assessed.is_empty() {
            local_note = " No local model is installed or running.".into();
        }
    }
    let strong: Vec<&AgentDescriptor> = agents.iter().filter(|a| a.available && matches!(a.kind, AgentKind::CliAgent | AgentKind::Cloud)).collect();
    const ORDER: [&str; 6] = ["claude-code:default", "codex:default", "opencode:default", "antigravity:default", "gemini-cli:default", "grok-build:default"];
    let pick = strong.iter().find(|a| Some(a.id.as_str()) == preferred_id && a.kind == AgentKind::CliAgent)
        .or_else(|| ORDER.iter().find_map(|id| strong.iter().find(|a| a.id == *id)))
        .or_else(|| strong.iter().find(|a| a.kind == AgentKind::CliAgent))
        .or_else(|| strong.iter().find(|a| Some(a.id.as_str()) == preferred_id))
        .or_else(|| strong.first())?;
    let why = match size {
        TaskSize::Small if risky_for_local => format!("Small, but {category} work needs a strong agent."),
        TaskSize::Small => "Small task.".to_string(),
        TaskSize::Medium => "Medium task: needs an agent that reads the project, edits files and runs checks.".into(),
        TaskSize::Large => "Large task: needs the strongest agent available.".into(),
    };
    Some(Suggestion { agent_id: pick.id.clone(), is_local: false, size, reason: why + &local_note })
}

/// Tokens/s per agent id measured from the given runs (median of recent successful runs).
pub fn measured_speeds(runs: &[crate::model::Run]) -> HashMap<String, f64> {
    const RECENT: usize = 20;
    let mut sorted: Vec<&crate::model::Run> = runs.iter().filter(|r| r.status == RunStatus::Succeeded && r.agent.kind == AgentKind::Local).collect();
    sorted.sort_by(|a, b| b.started_at.cmp(&a.started_at));
    let mut by: HashMap<String, Vec<f64>> = HashMap::new();
    for r in sorted {
        let Some(t) = r.tokens_per_second().filter(|t| *t > 0.0 && t.is_finite()) else { continue };
        let v = by.entry(r.agent.id.clone()).or_default();
        if v.len() < RECENT { v.push(t); }
    }
    by.into_iter()
        .map(|(k, mut v)| {
            v.sort_by(|a, b| a.partial_cmp(b).unwrap());
            (k, v[v.len() / 2])
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Backend;

    fn mac16() -> MachineInfo { MachineInfo { chip: "Apple M5".into(), total_bytes: 16e9, available_bytes: 9e9, gpu_budget_bytes: 10.7e9 } }

    fn local(id: &str, params: Option<&str>, size: f64, detail: &str) -> AgentDescriptor {
        let mut a = AgentDescriptor::new(&format!("lmstudio:{id}"), id, "LM Studio", AgentKind::Local, Backend::OpenAiCompatible, id, "lmstudio");
        a.detail = Some(detail.into());
        a.size_bytes = Some(size);
        a.params = params.map(String::from);
        a
    }
    fn claude() -> AgentDescriptor {
        AgentDescriptor::new("claude-code:default", "Claude Code", "Claude Code", AgentKind::CliAgent, Backend::ClaudeCode, "default", "claude-code")
    }
    /// The models actually installed on the M5 / 16 GB Mac the Swift app was built on.
    fn installed() -> Vec<AgentDescriptor> {
        vec![local("mistralai/codestral-22b-v0.1", Some("22B"), 8_272_115_071.0, "22B · GGUF · Q2_K · 8.3 GB"),
             local("qwen/qwen3.5-9b", Some("9B"), 5_977_257_833.0, "9B · GGUF · Q4_K_M · 6.0 GB"),
             local("llama-3.2-3b-instruct", Some("3B"), 1_824_807_894.0, ""),
             claude()]
    }
    fn none() -> HashMap<String, f64> { HashMap::new() }

    #[test]
    fn parses_parameter_counts() {
        assert_eq!(parse_params("qwen3:8b").0, Some(8.0));
        assert_eq!(parse_params("7.6B").0, Some(7.6));
        assert_eq!(parse_params("Qwen2.5-Coder-14B-Instruct-4bit").0, Some(14.0));
        assert_eq!(parse_params("llama-3.2-3b-instruct").0, Some(3.0));
        assert_eq!(parse_params("Qwen3-Coder-30B-A3B-Instruct"), (Some(30.0), Some(3.0)));
        assert_eq!(parse_params("qwen2.5:0.5b").0, Some(0.5));
        assert_eq!(parse_params("phi4").0, None);
        assert_eq!(quant_bits("22B · GGUF · Q2_K"), 2.8);
        assert_eq!(quant_bits("Llama-3.2-3B-Instruct-4bit"), 4.5);
        // extra cases for the look-around emulation
        let (t, a) = parse_params("mixtral-8x7b-instruct");
        assert!((t.unwrap() - 44.8).abs() < 1e-9 && (a.unwrap() - 12.6).abs() < 1e-9);
        assert_eq!(parse_params("smollm-500m").0, Some(0.5));
        assert_eq!(parse_params("gemma 7 b").0, Some(7.0));
        assert_eq!(parse_params("v1.5b").0, None, "a version glued to a letter is not a size");
    }

    #[test]
    fn judges_each_installed_model_honestly() {
        let m = mac16();
        let a: Vec<_> = installed().iter().take(3).map(|x| assess(x, &m, None)).collect();
        assert!(!a[0].usable(), "22B at Q2 needs more than a 16 GB Mac gives a model");
        assert!(!a[0].fits_machine);
        assert!(a[1].usable(), "9B Qwen 3.5 fits and is capable: {:?}", a[1].problem);
        assert!(a[1].tokens_per_second >= MIN_TOKENS_PER_SECOND);
        assert!(!a[2].usable(), "3B is too small to edit code reliably");
        assert!(a[2].problem.as_deref().unwrap_or("").contains("too small"));
    }

    #[test]
    fn small_tasks_go_local_others_to_agents() {
        let (m, ag) = (mac16(), installed());
        let small = suggest(TaskSize::Small, "frontend", &ag, &m, None, &none()).unwrap();
        assert_eq!(small.agent_id, "lmstudio:qwen/qwen3.5-9b");
        assert!(small.is_local);
        assert!(small.reason.starts_with("Small task, so a local model: qwen/qwen3.5-9b needs "), "{}", small.reason);
        assert_eq!(suggest(TaskSize::Medium, "frontend", &ag, &m, None, &none()).unwrap().agent_id, "claude-code:default");
        assert_eq!(suggest(TaskSize::Large, "backend", &ag, &m, None, &none()).unwrap().agent_id, "claude-code:default");
        let sec = suggest(TaskSize::Small, "security", &ag, &m, None, &none()).unwrap();
        assert!(!sec.is_local, "security work never goes to a small local model");
        assert_eq!(sec.reason, "Small, but security work needs a strong agent.");
    }

    #[test]
    fn no_local_suggestion_when_memory_is_taken_or_model_is_slow() {
        let mut busy = mac16();
        busy.available_bytes = 3e9;
        let s = suggest(TaskSize::Small, "frontend", &installed(), &busy, None, &none()).unwrap();
        assert_eq!(s.agent_id, "claude-code:default");
        assert!(s.reason.contains("free right now"), "{}", s.reason);
        let speeds: HashMap<String, f64> = [("lmstudio:qwen/qwen3.5-9b".to_string(), 4.0)].into();
        let slow = suggest(TaskSize::Small, "frontend", &installed(), &mac16(), None, &speeds).unwrap();
        assert!(!slow.is_local, "measured speed beats the estimate");
        assert!(slow.reason.contains("too slow here (about 4 tokens/s)"), "{}", slow.reason);
    }

    #[test]
    fn bigger_mac_prefers_the_stronger_local_model() {
        let mac64 = MachineInfo { chip: "Apple M4 Max".into(), total_bytes: 64e9, available_bytes: 40e9, gpu_budget_bytes: 48e9 };
        let mut agents = installed();
        agents.push(local("qwen/qwen3-coder-30b-a3b", Some("30B-A3B"), 17e9, "Q4_K_M"));
        assert_eq!(suggest(TaskSize::Small, "frontend", &agents, &mac64, None, &none()).unwrap().agent_id, "lmstudio:qwen/qwen3-coder-30b-a3b");
    }

    #[test]
    fn no_agents_and_no_locals() {
        let m = mac16();
        assert_eq!(suggest(TaskSize::Small, "frontend", &[], &m, None, &none()), None);
        let s = suggest(TaskSize::Small, "frontend", &[claude()], &m, None, &none()).unwrap();
        assert_eq!(s.reason, "Small task. No local model is installed or running.");
    }

    #[test]
    fn task_size_from_prompt() {
        assert_eq!(TaskSize::from_prompt("Fix the typo in the footer"), TaskSize::Small);
        assert_eq!(TaskSize::from_prompt("Change the button colour to green"), TaskSize::Small);
        assert_eq!(TaskSize::from_prompt("Build a habit tracker app with auth and a dashboard"), TaskSize::Large);
        assert_eq!(TaskSize::from_prompt("Implement a settings page"), TaskSize::Medium);
    }

    #[test]
    fn bandwidth_table() {
        let m = |c: &str| MachineInfo { chip: c.into(), total_bytes: 0.0, available_bytes: 0.0, gpu_budget_bytes: 0.0 }.bandwidth_gbs();
        assert_eq!(m("Apple M1"), 68.0);
        assert_eq!(m("Apple M4 Max"), 546.0);
        assert_eq!(m("Apple M3 Pro"), 150.0);
        assert_eq!(m("Apple M2 Ultra"), 800.0);
        assert_eq!(m("Apple M7 Pro"), 320.0);
        assert_eq!(m("Intel(R) Core(TM) i9"), 100.0);
    }

    #[test]
    fn parses_vm_stat() {
        let text = "Mach Virtual Memory Statistics: (page size of 16384 bytes)\nPages free:                               10000.\nPages active:                            999999.\nPages inactive:                           20000.\nPages speculative:                         3000.\nPages throttled:                              0.\nPages wired down:                         88888.\nPages purgeable:                           1000.\n";
        assert_eq!(parse_vm_stat(text), Some(34000.0 * 16384.0));
        assert_eq!(parse_vm_stat("garbage"), None);
    }

    #[test]
    fn machine_info_reads_this_mac() {
        let m = MachineInfo::current();
        println!("{m:?} bandwidth {}", m.bandwidth_gbs());
        assert!(m.total_bytes > 4e9);
        assert!(m.available_bytes > 0.0);
        assert!(m.gpu_budget_bytes <= m.total_bytes);
        assert!(m.bandwidth_gbs() > 50.0);
        assert!(!m.chip.is_empty());
    }

    #[test]
    fn measured_speeds_take_the_median_of_successful_local_runs() {
        use crate::model::{PermissionMode, Run, RunKind};
        let qwen = local("qwen/qwen3.5-9b", Some("9B"), 6e9, "");
        let mk = |agent: &AgentDescriptor, tps: f64, status: RunStatus| {
            let mut r = Run::new(RunKind::Probe, "t", "p", "p", None, agent.clone(), "/tmp", None, None, PermissionMode::ReadOnly);
            r.status = status;
            r.reported_tokens_per_second = Some(tps);
            r
        };
        let runs = vec![mk(&qwen, 10.0, RunStatus::Succeeded), mk(&qwen, 30.0, RunStatus::Succeeded), mk(&qwen, 20.0, RunStatus::Succeeded),
                        mk(&qwen, 99.0, RunStatus::Failed), mk(&claude(), 50.0, RunStatus::Succeeded)];
        let s = measured_speeds(&runs);
        assert_eq!(s.len(), 1);
        assert_eq!(s["lmstudio:qwen/qwen3.5-9b"], 20.0);
    }
}
