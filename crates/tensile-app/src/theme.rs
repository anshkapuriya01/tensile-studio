//! The Tensile "mono" theme, taken darker after T3 Code: a near-black #050505 ground, panels at #0b0b0b, surfaces the
//! ink mixed in at 3–12 %, #f2f2f2 ink, labels in electric blue #4c8dff, colour only for status. Fonts: JetBrains
//! Mono for the interface and headings, IBM Plex Mono for code.
use eframe::egui::{self, Color32, FontData, FontDefinitions, FontFamily, FontId};
use std::path::PathBuf;
use std::sync::Arc;
use tensile_core::RunStatus;

const fn hex(h: u32) -> Color32 { Color32::from_rgb(((h >> 16) & 0xFF) as u8, ((h >> 8) & 0xFF) as u8, (h & 0xFF) as u8) }
const fn hexa(h: u32, a: f32) -> Color32 {
    // premultiplied
    let r = ((h >> 16) & 0xFF) as f32 * a;
    let g = ((h >> 8) & 0xFF) as f32 * a;
    let b = (h & 0xFF) as f32 * a;
    Color32::from_rgba_premultiplied(r as u8, g as u8, b as u8, (a * 255.0) as u8)
}

pub const INK0: Color32 = hex(0xEAEAEA);
pub const CANVAS: Color32 = hex(0x050505);
pub const SHELL: Color32 = hex(0x0B0B0B);
pub const BASE: Color32 = hex(0x0E0E0E);
pub const RAISED: Color32 = hex(0x131313);
pub const RAISED2: Color32 = hex(0x1A1A1A);
pub const LIFT: Color32 = hex(0x222222);
pub const HAIRLINE: Color32 = hexa(0xFFFFFF, 0.08);
pub const HAIRLINE_STRONG: Color32 = hexa(0xFFFFFF, 0.18);

pub const TEXT: Color32 = hex(0xF2F2F2);
pub const TEXT2: Color32 = hexa(0xF2F2F2, 0.78);
pub const TEXT3: Color32 = hexa(0xF2F2F2, 0.64);
pub const TEXT4: Color32 = hexa(0xF2F2F2, 0.48);
pub const LABEL: Color32 = hexa(0x4C8DFF, 0.85);

pub const ACCENT: Color32 = hex(0xEAEAEA);
pub const ACCENT_DEEP: Color32 = hex(0xBDBDBD);
pub const INK: Color32 = hex(0x050505);
pub const AMBER: Color32 = hex(0xFFBD38);
pub const EMBER: Color32 = hex(0xFB2C36);
pub const MINT: Color32 = hex(0x4ADE80);
/// The brand highlight: electric blue, used wherever something is active, busy or worth noticing (was a yellowish
/// cream, #ffe6cb — changed because it read as dated, not eye-catching).
pub const WARM: Color32 = hex(0x4C8DFF);
pub const TEAL: Color32 = hex(0xC4DAD4);
pub const SKY: Color32 = hex(0xC9D6E2);
pub const SAND: Color32 = hex(0xE6D8C3);
pub const TANGERINE: Color32 = hex(0xF2CDAA);
pub const CYAN: Color32 = hex(0xC6DEE4);
pub const STEEL: Color32 = hex(0xB8BEC6);
/// A muted gold, standing in for `WARM`'s old cream tone in the agent-colour palette below: now that `WARM` itself
/// is a vivid blue (too saturated to sit next to the rest of this muted pastel set), this keeps that palette slot
/// visually distinct from its neighbours (SAND, TANGERINE) instead of just losing a color.
pub const GOLD: Color32 = hex(0xD9C27A);

const AGENT_COLORS: [Color32; 10] = [INK0, GOLD, SKY, TEAL, SAND, STEEL, TANGERINE, CYAN, hex(0xD5DCC4), hex(0xD8CBBE)];

/// Agent identity tint: FNV-1a of the family, like P.agentColor.
pub fn agent_color(key: &str) -> Color32 {
    let mut h: u64 = 1469598103934665603;
    for b in key.bytes() { h = (h ^ b as u64).wrapping_mul(1099511628211); }
    AGENT_COLORS[(h % AGENT_COLORS.len() as u64) as usize]
}

pub fn status(s: RunStatus) -> Color32 {
    match s {
        RunStatus::Queued => TEXT3,
        RunStatus::Running => WARM,
        RunStatus::Succeeded => MINT,
        RunStatus::Failed => EMBER,
        RunStatus::Cancelled => AMBER,
    }
}

pub fn category(c: &str) -> Color32 {
    match c {
        "setup" => SAND, "backend" => SKY, "frontend" => GOLD, "data" => CYAN, "testing" => TEAL,
        "security" => TANGERINE, "devops" => STEEL, "docs" => TEXT2, _ => TEXT3,
    }
}

/// `base` mixed toward `other` by `t` (0...1), opaque result (Color.mix in Surfaces.swift).
pub fn mix(base: Color32, other: Color32, t: f32) -> Color32 {
    let l = |a: u8, b: u8| (a as f32 + (b as f32 - a as f32) * t).round().clamp(0.0, 255.0) as u8;
    // un-premultiply `other` against black is fine for our opaque palette
    Color32::from_rgb(l(base.r(), other.r()), l(base.g(), other.g()), l(base.b(), other.b()))
}

pub fn alpha(c: Color32, a: f32) -> Color32 { c.gamma_multiply(a) }

/// Soft corner: 40 % of the shorter side, capped (Soft in Surfaces.swift).
pub fn soft(h: f32, cap: f32) -> egui::CornerRadius {
    egui::CornerRadius::same((h * 0.4).min(cap).round().clamp(0.0, 255.0) as u8)
}

// MARK: - Typography

pub fn fam(name: &str) -> FontFamily { FontFamily::Name(name.into()) }
/// Interface text (JetBrains Mono).
pub fn ui(s: f32) -> FontId { FontId::new(s, fam("jb")) }
pub fn ui_m(s: f32) -> FontId { FontId::new(s, fam("jb-m")) }
pub fn ui_b(s: f32) -> FontId { FontId::new(s, fam("jb-b")) }
/// Headings: sizes scaled down like T.display.
pub fn display(s: f32) -> FontId { FontId::new((s * 0.78).round(), fam("jb-sb")) }
pub fn display_m(s: f32) -> FontId { FontId::new((s * 0.78).round(), fam("jb-m")) }
/// Code (IBM Plex Mono).
pub fn mono(s: f32) -> FontId { FontId::new(s * 1.04, fam("plex")) }
pub fn mono_m(s: f32) -> FontId { FontId::new(s * 1.04, fam("plex-m")) }
pub fn mono_b(s: f32) -> FontId { FontId::new(s * 1.04, fam("plex-sb")) }

/// The bundled resources folder: core's lookup first, then the same places it checks.
pub fn resources_dir() -> Option<PathBuf> {
    if let Some(Some(p)) = crate::bridge::g("paths::resources_dir", tensile_core::paths::resources_dir) {
        if p.join("Fonts").is_dir() { return Some(p); }
    }
    if let Ok(p) = std::env::var("TENSILE_RESOURCES") { let p = PathBuf::from(p); if p.join("Fonts").is_dir() { return Some(p); } }
    if let Ok(exe) = std::env::current_exe() {
        let exe = exe.canonicalize().unwrap_or(exe);
        if let Some(dir) = exe.parent() {
            let bundled = dir.join("../Resources/resources");
            if bundled.join("Fonts").is_dir() { return Some(bundled); }
            let mut d = Some(dir);
            while let Some(x) = d {
                if x.join("resources/Fonts").is_dir() { return Some(x.join("resources")); }
                d = x.parent();
            }
        }
    }
    let dev = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../resources");
    if dev.join("Fonts").is_dir() { return Some(dev); }
    None
}

/// Registers the bundled fonts; returns how many loaded.
pub fn install_fonts(ctx: &egui::Context) -> usize {
    let mut defs = FontDefinitions::default();
    let fallbacks: Vec<String> = defs.families.get(&FontFamily::Proportional).cloned().unwrap_or_default();
    let mut loaded = 0;
    let files = [
        ("jb", "JetBrainsMono-Regular.ttf"), ("jb-m", "JetBrainsMono-Medium.ttf"), ("jb-sb", "JetBrainsMono-SemiBold.ttf"),
        ("jb-b", "JetBrainsMono-Bold.ttf"), ("plex", "IBMPlexMono-Regular.ttf"), ("plex-m", "IBMPlexMono-Medium.ttf"),
        ("plex-sb", "IBMPlexMono-SemiBold.ttf"),
    ];
    let dir = resources_dir().map(|r| r.join("Fonts"));
    for (name, file) in files {
        if let Some(b) = dir.as_ref().and_then(|d| std::fs::read(d.join(file)).ok()) {
            defs.font_data.insert(name.to_string(), Arc::new(FontData::from_owned(b)));
            loaded += 1;
        }
    }
    // Symbol coverage: the family's own face, then JetBrains Mono, IBM Plex Mono and Hack (arrows, geometric
    // shapes), then egui's defaults (Ubuntu, Noto Emoji, the emoji icon font).
    for (name, _) in files {
        let mut chain: Vec<String> = vec![];
        for n in [name, "jb", "plex"] { if defs.font_data.contains_key(n) && !chain.iter().any(|c| c == n) { chain.push(n.to_string()); } }
        if defs.font_data.contains_key("Hack") { chain.push("Hack".into()); }
        chain.extend(fallbacks.iter().filter(|f| !chain.contains(f)).cloned().collect::<Vec<_>>());
        defs.families.insert(fam(name), chain);
    }
    // Last resort for CJK and other scripts: a macOS system font with wide coverage.
    for sys in ["/System/Library/Fonts/Supplemental/Arial Unicode.ttf", "/Library/Fonts/Arial Unicode.ttf", "/System/Library/Fonts/STHeiti Light.ttc"] {
        if let Ok(b) = std::fs::read(sys) {
            defs.font_data.insert("system-fallback".into(), Arc::new(FontData::from_owned(b)));
            for chain in defs.families.values_mut() { chain.push("system-fallback".into()); }
            break;
        }
    }
    if defs.font_data.contains_key("jb") {
        defs.families.entry(FontFamily::Proportional).or_default().insert(0, "jb".into());
    }
    if defs.font_data.contains_key("plex") {
        defs.families.entry(FontFamily::Monospace).or_default().insert(0, "plex".into());
    }
    ctx.set_fonts(defs);
    loaded
}

pub fn install_style(ctx: &egui::Context) {
    ctx.set_theme(egui::Theme::Dark);
    ctx.style_mut_of(egui::Theme::Dark, |style| {
        use egui::{TextStyle, Stroke};
        style.text_styles = [
            (TextStyle::Small, ui(10.5)),
            (TextStyle::Body, ui(13.0)),
            (TextStyle::Button, ui(12.0)),
            (TextStyle::Heading, display(26.0)),
            (TextStyle::Monospace, mono(10.5)),
        ].into();
        let v = &mut style.visuals;
        v.dark_mode = true;
        v.panel_fill = CANVAS;
        v.window_fill = RAISED;
        v.window_stroke = Stroke::NONE;
        v.window_corner_radius = egui::CornerRadius::same(14);
        v.menu_corner_radius = egui::CornerRadius::same(10);
        v.extreme_bg_color = BASE;
        v.faint_bg_color = RAISED;
        v.code_bg_color = BASE;
        v.hyperlink_color = TEXT;
        v.selection.bg_fill = mix(CANVAS, ACCENT, 0.32);
        v.selection.stroke = Stroke::new(1.0_f32, TEXT);
        v.text_cursor.stroke = Stroke::new(1.5_f32, TEXT);
        v.popup_shadow = egui::epaint::Shadow { offset: [0, 8], blur: 24, spread: 0, color: Color32::from_black_alpha(140) };
        v.window_shadow = egui::epaint::Shadow { offset: [0, 12], blur: 30, spread: 0, color: Color32::from_black_alpha(115) };
        v.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, HAIRLINE);
        v.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, TEXT2);
        v.widgets.noninteractive.bg_fill = BASE;
        v.widgets.noninteractive.weak_bg_fill = BASE;
        for (w, fill) in [(&mut v.widgets.inactive, RAISED2), (&mut v.widgets.hovered, LIFT), (&mut v.widgets.active, LIFT), (&mut v.widgets.open, LIFT)] {
            w.bg_fill = fill;
            w.weak_bg_fill = fill;
            w.bg_stroke = Stroke::NONE;
            w.fg_stroke = Stroke::new(1.0_f32, TEXT);
            w.corner_radius = egui::CornerRadius::same(7);
            w.expansion = 0.0;
        }
        v.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, TEXT2);
        style.spacing.item_spacing = egui::vec2(8.0, 6.0);
        style.spacing.button_padding = egui::vec2(10.0, 5.0);
        style.spacing.scroll = egui::style::ScrollStyle::floating();
        style.spacing.scroll.floating_width = 6.0;
        style.interaction.selectable_labels = false;
        style.animation_time = 0.2;
    });
}
