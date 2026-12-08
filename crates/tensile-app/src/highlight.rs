//! Syntax highlighting for code views (explorer preview, diffs, tool output, code blocks in answers), done off the
//! UI thread. A single worker thread owns syntect's syntax set and a theme built from the app palette; views ask for
//! spans with `get(ctx, key, ...)` and draw plain text until the spans are ready (the worker requests a repaint).
//! Results are cached per key (file path + mtime, or a hash of the text), so scrolling only builds layout jobs for
//! the visible lines. Text over `MAX_BYTES` is never highlighted.
use eframe::egui::{self, text::LayoutJob, Color32, FontId, TextFormat};
use parking_lot::Mutex;
use std::collections::{HashMap, VecDeque};
use std::hash::{Hash, Hasher};
use std::sync::mpsc::{channel, Sender};
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};

pub const MAX_BYTES: usize = 400_000;

/// Colour runs for one line: (byte start, byte end, colour), relative to the line.
pub type LineSpans = Vec<(u32, u32, Color32)>;
pub struct Highlighted { pub lines: Vec<LineSpans> }

enum Slot { Pending(Instant), Ready(Arc<Highlighted>) }

struct Cache { map: HashMap<u64, Slot>, order: VecDeque<u64> }

struct Req { key: u64, text: String, lang: String, ctx: egui::Context }

static CACHE: OnceLock<Mutex<Cache>> = OnceLock::new();
static WORKER: OnceLock<Mutex<Sender<Req>>> = OnceLock::new();

fn cache() -> &'static Mutex<Cache> { CACHE.get_or_init(|| Mutex::new(Cache { map: HashMap::new(), order: VecDeque::new() })) }

fn worker() -> &'static Mutex<Sender<Req>> {
    WORKER.get_or_init(|| {
        let (tx, rx) = channel::<Req>();
        std::thread::Builder::new().name("highlight".into()).spawn(move || {
            let ss = syntect::parsing::SyntaxSet::load_defaults_newlines();
            let theme = palette_theme();
            while let Ok(first) = rx.recv() {
                // Newest first; skip requests nobody asked for in the last two seconds (streamed text moved on).
                let mut batch = vec![first];
                while let Ok(r) = rx.try_recv() { batch.push(r); }
                for r in batch.into_iter().rev() {
                    let wanted = matches!(cache().lock().map.get(&r.key), Some(Slot::Pending(at)) if at.elapsed() < Duration::from_secs(2));
                    if !wanted { cache().lock().map.remove(&r.key); continue; }
                    let out = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| run(&ss, &theme, &r.text, &r.lang)))
                        .unwrap_or_else(|_| Highlighted { lines: vec![] });
                    let mut c = cache().lock();
                    c.map.insert(r.key, Slot::Ready(Arc::new(out)));
                    drop(c);
                    r.ctx.request_repaint();
                }
            }
        }).expect("highlight thread");
        Mutex::new(tx)
    })
}

fn find_syntax<'a>(ss: &'a syntect::parsing::SyntaxSet, lang: &str) -> Option<&'a syntect::parsing::SyntaxReference> {
    let l = lang.trim().to_lowercase();
    if l.is_empty() { return None; }
    let alias = match l.as_str() {
        "ts" | "tsx" | "typescript" | "jsx" | "mjs" | "cjs" | "javascript" | "node" => "js",
        "sh" | "bash" | "zsh" | "shell" | "console" | "fish" => "sh",
        "py" | "python3" => "py",
        "rs" | "rust" => "rs",
        "yml" => "yaml",
        "md" | "markdown" | "mdx" => "md",
        "htm" | "svelte" | "vue" => "html",
        "scss" | "less" => "css",
        "h" | "hpp" | "cc" | "cxx" | "c++" => "cpp",
        "kt" | "kts" | "kotlin" => "java",
        "jsonc" | "json5" => "json",
        "toml" | "ini" | "cfg" | "conf" | "env" => "ini",
        "rb" | "ruby" => "rb",
        "golang" => "go",
        other => other,
    };
    ss.find_syntax_by_token(alias).or_else(|| ss.find_syntax_by_extension(alias))
}

fn run(ss: &syntect::parsing::SyntaxSet, theme: &syntect::highlighting::Theme, text: &str, lang: &str) -> Highlighted {
    let Some(syntax) = find_syntax(ss, lang) else { return Highlighted { lines: vec![] } };
    let mut h = syntect::easy::HighlightLines::new(syntax, theme);
    let mut lines = Vec::new();
    for line in syntect::util::LinesWithEndings::from(text) {
        let mut spans: LineSpans = vec![];
        if let Ok(ranges) = h.highlight_line(line, ss) {
            let mut at = 0u32;
            for (style, piece) in ranges {
                let n = piece.len() as u32;
                let c = style.foreground;
                spans.push((at, at + n, Color32::from_rgb(c.r, c.g, c.b)));
                at += n;
            }
        }
        lines.push(spans);
    }
    Highlighted { lines }
}

/// A dark theme in the app's palette: warm keywords, sage strings, tangerine numbers, steel-blue functions, teal
/// types, grey comments, everything else in the secondary ink.
fn palette_theme() -> syntect::highlighting::Theme {
    use std::str::FromStr;
    use syntect::highlighting::{Color, ScopeSelectors, StyleModifier, Theme, ThemeItem, ThemeSettings};
    let c = |h: u32| Color { r: (h >> 16) as u8, g: (h >> 8) as u8, b: h as u8, a: 255 };
    let item = |sel: &str, col: u32| ThemeItem {
        scope: ScopeSelectors::from_str(sel).unwrap_or_default(),
        style: StyleModifier { foreground: Some(c(col)), background: None, font_style: None },
    };
    Theme {
        name: Some("Tensile".into()),
        author: None,
        settings: ThemeSettings { foreground: Some(c(0xCFCFCF)), background: Some(c(0x141414)), ..Default::default() },
        scopes: vec![
            item("comment, punctuation.definition.comment", 0x707070),
            item("string, string.quoted, punctuation.definition.string", 0xB4D3A2),
            item("constant.character.escape", 0xD9C48F),
            item("constant.numeric, constant.language, constant.other", 0xF2B98A),
            item("keyword, storage, storage.type, storage.modifier, keyword.control, keyword.other", 0xF0C38E),
            item("keyword.operator", 0xBDBDBD),
            item("entity.name.function, support.function, meta.function-call entity.name, variable.function", 0x92B9DE),
            item("entity.name.type, entity.name.class, entity.name.struct, entity.name.enum, support.type, support.class, entity.other.inherited-class", 0x8FCFC0),
            item("entity.name.tag, meta.tag", 0xF0C38E),
            item("entity.other.attribute-name", 0xD8CBA8),
            item("variable.parameter", 0xE4DCCF),
            item("meta.attribute, meta.annotation, punctuation.definition.attribute", 0xB8BEC6),
            item("entity.name.section, markup.heading", 0xFFE6CB),
            item("markup.inserted", 0x4ADE80),
            item("markup.deleted", 0xFB2C36),
            item("punctuation", 0x9A9A9A),
        ],
    }
}

/// Hash for cache keys of in-memory text.
pub fn key_for(parts: impl Hash) -> u64 {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    parts.hash(&mut h);
    h.finish()
}

/// Spans for `text` in `lang` (a fence name or file extension) under `key`; None until the worker finished (or
/// when the language is unknown or the text too big). Cheap to call every frame.
pub fn get(ctx: &egui::Context, key: u64, text: &str, lang: &str) -> Option<Arc<Highlighted>> {
    if text.len() > MAX_BYTES || lang.trim().is_empty() { return None; }
    let mut c = cache().lock();
    match c.map.get_mut(&key) {
        Some(Slot::Ready(h)) => return if h.lines.is_empty() { None } else { Some(h.clone()) },
        Some(Slot::Pending(at)) => { *at = Instant::now(); return None; }
        None => {}
    }
    c.map.insert(key, Slot::Pending(Instant::now()));
    c.order.push_back(key);
    while c.order.len() > 400 { if let Some(k) = c.order.pop_front() { c.map.remove(&k); } }
    drop(c);
    let _ = worker().lock().send(Req { key, text: text.to_string(), lang: lang.to_string(), ctx: ctx.clone() });
    None
}

/// Language from a path's extension (or file name for Makefile/Dockerfile).
pub fn lang_of(path: &str) -> String {
    let name = path.rsplit('/').next().unwrap_or(path);
    match name { "Makefile" | "makefile" => return "make".into(), "Dockerfile" => return "sh".into(), _ => {} }
    name.rsplit_once('.').map(|(_, e)| e.to_lowercase()).unwrap_or_default()
}

/// A layout job for one line: highlighted spans when given, else the plain colour. Tabs become four spaces.
pub fn line_job(line: &str, spans: Option<&LineSpans>, font: FontId, plain: Color32) -> LayoutJob {
    let mut job = LayoutJob::default();
    let fmt = |c: Color32| TextFormat { font_id: font.clone(), color: c, ..Default::default() };
    let line = line.strip_suffix('\n').unwrap_or(line);
    match spans {
        Some(sp) if !sp.is_empty() => {
            let mut last = 0usize;
            for (a, b, col) in sp {
                let (a, b) = ((*a as usize).min(line.len()), (*b as usize).min(line.len()));
                if a >= b || !line.is_char_boundary(a) || !line.is_char_boundary(b) { continue; }
                if a > last && line.is_char_boundary(last) { job.append(&line[last..a].replace('\t', "    "), 0.0, fmt(plain)); }
                job.append(&line[a..b].replace('\t', "    "), 0.0, fmt(*col));
                last = b;
            }
            if last < line.len() && line.is_char_boundary(last) { job.append(&line[last..].replace('\t', "    "), 0.0, fmt(plain)); }
        }
        _ => job.append(&line.replace('\t', "    "), 0.0, fmt(plain)),
    }
    if job.sections.is_empty() { job.append(" ", 0.0, fmt(plain)); }
    job
}

/// A whole multi-line block as one layout job (code blocks in answers).
pub fn block_job(text: &str, hl: Option<&Highlighted>, font: FontId, plain: Color32) -> LayoutJob {
    let mut job = LayoutJob::default();
    for (i, line) in text.split('\n').enumerate() {
        if i > 0 { job.append("\n", 0.0, TextFormat { font_id: font.clone(), color: plain, ..Default::default() }); }
        let lj = line_job(line, hl.and_then(|h| h.lines.get(i)), font.clone(), plain);
        for s in lj.sections { job.append(&lj.text[s.byte_range.clone()], 0.0, s.format); }
    }
    job
}
