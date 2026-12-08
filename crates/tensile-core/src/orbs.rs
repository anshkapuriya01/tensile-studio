//! The thinking-orb animations from the `thinking-orbs` npm package (MIT © Jakub Antalik), exactly as the Swift
//! app shows them: the package's geometry engine (resources/Scripts/thinking-orbs.js, bundled by
//! OrbWeb/build.mjs) runs in an embedded QuickJS, and the UI paints the dots and lines it returns. Port of
//! ThinkingOrbs.swift (OrbEngine, OrbState.forRun) and the ink rule in ThinkingOrbView.swift.

use crate::model::{Run, RunKind, RunStatus};
use parking_lot::Mutex;
use std::collections::HashMap;

/// The nine animations.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum OrbState { Working, Searching, Solving, Listening, Connecting, Weaving, Composing, Breathing, Shaping }

impl OrbState {
    pub const ALL: [OrbState; 9] = [OrbState::Working, OrbState::Searching, OrbState::Solving, OrbState::Listening,
        OrbState::Connecting, OrbState::Weaving, OrbState::Composing, OrbState::Breathing, OrbState::Shaping];
    pub fn raw(self) -> &'static str {
        match self {
            OrbState::Working => "working", OrbState::Searching => "searching", OrbState::Solving => "solving",
            OrbState::Listening => "listening", OrbState::Connecting => "connecting", OrbState::Weaving => "weaving",
            OrbState::Composing => "composing", OrbState::Breathing => "breathing", OrbState::Shaping => "shaping",
        }
    }
    /// The verb shown next to the orb.
    pub fn label(self) -> &'static str {
        match self {
            OrbState::Working => "Working", OrbState::Searching => "Searching", OrbState::Solving => "Thinking",
            OrbState::Listening => "Listening", OrbState::Connecting => "Connecting", OrbState::Weaving => "Weaving",
            OrbState::Composing => "Writing", OrbState::Breathing => "Waiting", OrbState::Shaping => "Planning",
        }
    }
    /// The orb that matches what a run is doing right now.
    pub fn for_run(run: &Run) -> OrbState {
        if run.status == RunStatus::Queued { return OrbState::Breathing; }
        if run.kind == RunKind::Plan { return OrbState::Shaping; }
        if run.kind == RunKind::ImportSkills { return OrbState::Weaving; }
        if let Some(open) = run.tool_calls.iter().rev().find(|t| t.t_end.is_none()) {
            let n = open.name.to_lowercase();
            if ["search", "grep", "glob", "read", "fetch"].iter().any(|k| n.contains(k)) { return OrbState::Searching; }
            if open.kind == "mcp" || open.kind == "subagent" { return OrbState::Connecting; }
            return OrbState::Working;
        }
        if run.first_token_ms.is_none() { return OrbState::Connecting; }
        if !run.thinking.is_empty() && run.text.is_empty() { return OrbState::Solving; }
        OrbState::Composing
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OrbDot { pub x: f64, pub y: f64, pub r: f64, pub white: f64, pub alpha: f64 }
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OrbLine { pub x1: f64, pub y1: f64, pub x2: f64, pub y2: f64, pub white: f64, pub alpha: f64, pub width: f64 }
#[derive(Clone, Debug, Default, PartialEq)]
pub struct OrbFrame { pub dots: Vec<OrbDot>, pub lines: Vec<OrbLine> }

/// The engine computes geometry for 20, 32 or 64 point orbs.
pub fn supported_size(size: f32) -> i32 {
    let s = size.round() as i32;
    if s >= 48 { 64 } else if s >= 26 { 32 } else { 20 }
}

/// Same ink rule as the package on dark backgrounds: the ink value is mirrored so near dots read bright; with a
/// tint the colour ramps from black to the tint. Returns sRGB (r, g, b, a) in 0...1.
pub fn ink(white: f64, alpha: f64, tint: Option<(f64, f64, f64)>) -> (f64, f64, f64, f64) {
    let w = white.clamp(0.0, 1.0);
    let a = alpha.clamp(0.0, 1.0);
    match tint {
        None => { let v = 1.0 - w; (v, v, v, a) }
        Some((r, g, b)) => (r * (1.0 - w), g * (1.0 - w), b * (1.0 - w), a),
    }
}

/// Decodes the flat layout written by OrbWeb/build.mjs:
/// `[lineCount, (x1, y1, x2, y2, white, alpha, width) × lineCount, dotCount, (x, y, r, white, alpha) × dotCount]`.
pub fn decode(v: &[f64]) -> OrbFrame {
    let mut f = OrbFrame::default();
    let Some(&first) = v.first() else { return f };
    if !first.is_finite() || first < 0.0 { return f; }
    let lines = first as usize;
    let mut i = 1;
    if v.len() < 1 + lines * 7 + 1 { return f; }
    f.lines.reserve(lines);
    for _ in 0..lines {
        f.lines.push(OrbLine { x1: v[i], y1: v[i + 1], x2: v[i + 2], y2: v[i + 3], white: v[i + 4], alpha: v[i + 5], width: v[i + 6] });
        i += 7;
    }
    let dots = v[i];
    i += 1;
    if !dots.is_finite() || dots < 0.0 || v.len() < i + dots as usize * 5 { return f; }
    f.dots.reserve(dots as usize);
    for _ in 0..dots as usize {
        f.dots.push(OrbDot { x: v[i], y: v[i + 1], r: v[i + 2], white: v[i + 3], alpha: v[i + 4] });
        i += 5;
    }
    f
}

struct Js {
    _rt: rquickjs::Runtime,
    ctx: rquickjs::Context,
}

/// One QuickJS context holding the package's engine. Frames are cached per (state, size, 1/120 s tick), so
/// several orbs showing the same state at the same time cost one engine call.
pub struct OrbEngine {
    js: Option<Js>,
    pub load_error: Option<String>,
    pub version: Option<String>,
    cache: HashMap<(OrbState, i32, i64), OrbFrame>,
}

// QuickJS values never leave the engine's mutex.
unsafe impl Send for OrbEngine {}

static ENGINE: once_cell::sync::Lazy<Mutex<OrbEngine>> = once_cell::sync::Lazy::new(|| {
    let src = crate::paths::resources_dir()
        .map(|d| d.join("Scripts").join("thinking-orbs.js"))
        .and_then(|p| std::fs::read_to_string(p).ok());
    Mutex::new(match src {
        Some(s) => OrbEngine::new(&s),
        None => OrbEngine { js: None, load_error: Some("thinking-orbs.js is missing from the app resources".into()), version: None, cache: HashMap::new() },
    })
});

impl OrbEngine {
    /// An engine built from the bundle's source (tests use this directly).
    pub fn new(source: &str) -> OrbEngine {
        let mut e = OrbEngine { js: None, load_error: None, version: None, cache: HashMap::new() };
        let rt = match rquickjs::Runtime::new() { Ok(r) => r, Err(err) => { e.load_error = Some(err.to_string()); return e; } };
        let ctx = match rquickjs::Context::full(&rt) { Ok(c) => c, Err(err) => { e.load_error = Some(err.to_string()); return e; } };
        let loaded: Result<Option<String>, String> = ctx.with(|ctx| {
            ctx.eval::<(), _>(source).map_err(|err| format!("thinking-orbs engine did not load: {err}"))?;
            let api: rquickjs::Object = ctx.globals().get("TensileOrbs").map_err(|_| "TensileOrbs is missing".to_string())?;
            let _f: rquickjs::Function = api.get("frame").map_err(|_| "TensileOrbs.frame is missing".to_string())?;
            Ok(api.get::<_, String>("version").ok())
        });
        match loaded {
            Ok(v) => { e.version = v; e.js = Some(Js { _rt: rt, ctx }); }
            Err(err) => e.load_error = Some(err),
        }
        e
    }

    pub fn is_ready(&self) -> bool { self.js.is_some() }

    /// Geometry for one instant; `seconds` is a shared clock.
    pub fn frame(&mut self, state: OrbState, size: i32, seconds: f64) -> OrbFrame {
        let key = (state, size, (seconds * 120.0).floor() as i64);
        if let Some(f) = self.cache.get(&key) { return f.clone(); }
        let Some(js) = &self.js else { return OrbFrame::default() };
        let raw: Vec<f64> = js.ctx.with(|ctx| {
            let api: rquickjs::Object = ctx.globals().get("TensileOrbs").ok()?;
            let f: rquickjs::Function = api.get("frame").ok()?;
            f.call::<_, Vec<f64>>((state.raw(), size, seconds)).ok()
        }).unwrap_or_default();
        let frame = decode(&raw);
        if self.cache.len() > 256 { self.cache.clear(); }
        self.cache.insert(key, frame.clone());
        frame
    }
}

/// A frame from the shared engine. `size` is the orb's size in points (mapped to 20, 32 or 64).
pub fn frame(state: OrbState, size: f32, seconds: f64) -> OrbFrame {
    ENGINE.lock().frame(state, supported_size(size), seconds)
}

/// Why the shared engine is not drawing, if it isn't.
pub fn load_error() -> Option<String> { ENGINE.lock().load_error.clone() }

#[cfg(test)]
mod tests {
    use super::*;

    fn engine() -> OrbEngine {
        let src = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../resources/Scripts/thinking-orbs.js")).unwrap();
        OrbEngine::new(&src)
    }

    #[test]
    fn every_state_renders_at_every_size() {
        let mut e = engine();
        assert!(e.is_ready(), "{:?}", e.load_error);
        assert_eq!(e.version.as_deref(), Some("0.3.2"));
        for s in OrbState::ALL {
            for size in [20, 32, 64] {
                let f = e.frame(s, size, 1.25);
                assert!(!f.dots.is_empty(), "{s:?}@{size} has no dots");
                for d in &f.dots {
                    assert!(d.x.is_finite() && d.y.is_finite() && d.r > 0.0, "{s:?}@{size}");
                    assert!(d.x >= -size as f64 && d.x <= 2.0 * size as f64);
                }
            }
        }
    }

    #[test]
    fn frames_move_over_time() {
        let mut e = engine();
        let a = e.frame(OrbState::Working, 32, 0.5);
        let b = e.frame(OrbState::Working, 32, 0.9);
        assert_ne!(a, b, "the animation changes between instants");
        assert_eq!(a, e.frame(OrbState::Working, 32, 0.5), "same instant, same frame");
    }

    #[test]
    fn decode_rejects_malformed_input() {
        assert_eq!(decode(&[]), OrbFrame::default());
        assert_eq!(decode(&[f64::NAN]), OrbFrame::default());
        assert_eq!(decode(&[3.0, 1.0]), OrbFrame::default());
        let f = decode(&[0.0, 1.0, 5.0, 6.0, 1.5, 0.2, 0.9]);
        assert_eq!(f.dots.len(), 1);
        assert_eq!(f.dots[0], OrbDot { x: 5.0, y: 6.0, r: 1.5, white: 0.2, alpha: 0.9 });
    }

    #[test]
    fn ink_matches_the_swift_rule() {
        assert_eq!(ink(0.0, 1.0, None), (1.0, 1.0, 1.0, 1.0));
        assert_eq!(ink(1.0, 0.5, None), (0.0, 0.0, 0.0, 0.5));
        assert_eq!(ink(0.5, 2.0, Some((1.0, 0.5, 0.0))), (0.5, 0.25, 0.0, 1.0));
    }

    #[test]
    fn sizes_map_like_swift() {
        assert_eq!(supported_size(14.0), 20);
        assert_eq!(supported_size(26.0), 32);
        assert_eq!(supported_size(30.0), 32);
        assert_eq!(supported_size(48.0), 64);
    }
}
