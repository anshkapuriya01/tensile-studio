//! Painted widgets matching Theme.swift: labels, chips, primary/quiet/icon buttons, cards, glyphs, the working
//! orb, metric tiles, segmented pickers, fields and switches.
#![allow(dead_code)]
use crate::theme::{self as t, *};
use eframe::egui::{self, pos2, vec2, Align2, Color32, CornerRadius, FontId, Rect, Response, Sense, Stroke, Ui};
use eframe::egui::text::{LayoutJob, TextFormat};

pub fn job(text: &str, font: FontId, color: Color32, tracking: f32) -> LayoutJob {
    let mut j = LayoutJob::default();
    j.append(text, 0.0, TextFormat { font_id: font, color, extra_letter_spacing: tracking, ..Default::default() });
    j
}

pub fn galley(ui: &Ui, text: &str, font: FontId, color: Color32, tracking: f32) -> std::sync::Arc<egui::Galley> {
    ui.fonts_mut(|f| f.layout_job(job(text, font, color, tracking)))
}

/// Plain label with a font and colour, no wrapping.
pub fn text(ui: &mut Ui, s: impl Into<String>, font: FontId, color: Color32) -> Response {
    ui.add(egui::Label::new(egui::RichText::new(s).font(font).color(color)).extend())
}
/// Label that wraps to the available width.
pub fn wrap(ui: &mut Ui, s: impl Into<String>, font: FontId, color: Color32) -> Response {
    ui.add(egui::Label::new(egui::RichText::new(s).font(font).color(color)).wrap())
}
/// Label truncated with an ellipsis.
pub fn trunc(ui: &mut Ui, s: impl Into<String>, font: FontId, color: Color32) -> Response {
    ui.add(egui::Label::new(egui::RichText::new(s).font(font).color(color)).truncate())
}
/// Selectable wrapping text (answers, code).
pub fn selectable(ui: &mut Ui, s: impl Into<String>, font: FontId, color: Color32) -> Response {
    ui.add(egui::Label::new(egui::RichText::new(s).font(font).color(color)).wrap().selectable(true))
}

/// Section label.
pub fn label(ui: &mut Ui, s: &str) -> Response { text(ui, s, t::ui_m(11.5), TEXT2) }

pub fn chip(ui: &mut Ui, s: &str, color: Color32, filled: bool) -> Response {
    let fg = if filled { INK } else { color };
    let mut j = job(s, t::ui(10.0), fg, 0.0);
    // Never wider than the column it is in.
    j.wrap = egui::text::TextWrapping::truncate_at_width((ui.max_rect().width() - 14.0).max(24.0));
    let g = ui.fonts_mut(|f| f.layout_job(j));
    let size = g.size() + vec2(14.0, 5.0);
    let (rect, resp) = ui.allocate_exact_size(size, Sense::hover());
    ui.painter().rect_filled(rect, soft(rect.height(), 26.0), if filled { color } else { mix(BASE, color, 0.13) });
    ui.painter().galley(rect.center() - g.size() / 2.0, g, fg);
    resp
}

fn button_core(ui: &mut Ui, label: &str, font: FontId, pad: egui::Vec2, enabled: bool, paint: impl Fn(&Response) -> (Color32, Color32)) -> Response {
    let g = galley(ui, label, font, Color32::WHITE, 0.0);
    let size = g.size() + pad * 2.0;
    let (rect, resp) = ui.allocate_exact_size(size, if enabled { Sense::click() } else { Sense::hover() });
    if ui.is_rect_visible(rect) {
        let (bg, fg) = paint(&resp);
        if bg != Color32::TRANSPARENT {
            let k = crate::anim::press(ui.ctx(), resp.id, enabled && resp.is_pointer_button_down_on());
            ui.painter().rect_filled(Rect::from_center_size(rect.center(), rect.size() * k), soft(rect.height(), 9.0), bg);
        }
        ui.painter().galley_with_override_text_color(rect.center() - g.size() / 2.0, g, fg);
        focus_ring(ui, &resp, rect);
    }
    if enabled && resp.hovered() { ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand); }
    resp
}

/// Primary button: blue, brighter under the pointer.
pub fn primary(ui: &mut Ui, label: &str, enabled: bool) -> Response {
    // Disabled: a dim, flat chip with readable text (not grey on grey).
    if !enabled { return button_core(ui, label, t::ui_m(12.0), vec2(16.0, 9.0), false, |_| (RAISED2, TEXT3)); }
    button_core(ui, label, t::ui_b(12.0), vec2(17.0, 9.0), true, |r| (if r.hovered() { mix(WARM, TEXT, 0.18) } else { WARM }, INK))
}

/// Shows which control the keyboard is on.
fn focus_ring(ui: &Ui, resp: &Response, r: Rect) {
    if resp.has_focus() { ui.painter().rect_stroke(r.expand(2.5), soft(r.height() + 5.0, 11.0), Stroke::new(1.5_f32, TEXT), egui::StrokeKind::Outside); }
}

/// Secondary button: raised fill, tinted text.
pub fn quiet(ui: &mut Ui, label: &str, tint: Color32, enabled: bool) -> Response {
    button_core(ui, label, t::ui_m(12.0), vec2(14.0, 9.0), enabled, |r| {
        (if r.hovered() && enabled { mix(LIFT, TEXT, 0.07) } else { LIFT }, if enabled { tint } else { alpha(tint, 0.45) })
    })
}
pub fn quiet_small(ui: &mut Ui, label: &str, tint: Color32, enabled: bool) -> Response {
    button_core(ui, label, t::ui_m(11.0), vec2(10.0, 6.0), enabled, |r| {
        (if r.hovered() && enabled { mix(LIFT, TEXT, 0.07) } else { LIFT }, if enabled { tint } else { alpha(tint, 0.45) })
    })
}

/// Square icon button, filled when active. Known glyphs draw their line icon (see `icons`); others draw the text.
pub fn icon(ui: &mut Ui, glyph: &str, size: f32, active: bool) -> Response {
    if let Some(ic) = crate::icons::from_glyph(glyph) { return crate::icons::button(ui, ic, size, active); }
    let (rect, resp) = ui.allocate_exact_size(vec2(size, size), Sense::click());
    if ui.is_rect_visible(rect) {
        let hover = resp.hovered();
        let ctx = ui.ctx().clone();
        let fill = crate::anim::spring(&ctx, resp.id.with("fill"), if hover || active { 1.0 } else { 0.0 }, crate::anim::SMOOTH);
        let k = crate::anim::press(&ctx, resp.id, resp.is_pointer_button_down_on());
        let fg = if active || hover { TEXT } else { TEXT2 };
        if fill > 0.01 { ui.painter().rect_filled(Rect::from_center_size(rect.center(), rect.size() * k), soft(size, 26.0), alpha(if active { LIFT } else { RAISED2 }, fill)); }
        ui.painter().text(rect.center(), Align2::CENTER_CENTER, glyph, t::ui(size * 0.45), fg);
    }
    if resp.hovered() { ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand); }
    resp
}

/// Plain clickable text that brightens on hover.
pub fn link(ui: &mut Ui, s: &str, font: FontId, color: Color32) -> Response {
    let g = galley(ui, s, font, color, 0.0);
    let (rect, resp) = ui.allocate_exact_size(g.size(), Sense::click());
    let c = if resp.hovered() { TEXT } else { color };
    ui.painter().galley_with_override_text_color(rect.min, g, c);
    if resp.hovered() { ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand); }
    resp
}

pub fn hairline(ui: &mut Ui) {
    let w = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(vec2(w, 1.0), Sense::hover());
    ui.painter().rect_filled(rect, 0.0, HAIRLINE);
}
pub fn vline(ui: &mut Ui) {
    let h = ui.available_height();
    let (rect, _) = ui.allocate_exact_size(vec2(1.0, h), Sense::hover());
    ui.painter().rect_filled(rect, 0.0, HAIRLINE);
}

pub fn card_frame(fill: Color32, pad: i8, radius: u8) -> egui::Frame {
    egui::Frame::new().fill(fill).inner_margin(egui::Margin::same(pad)).corner_radius(CornerRadius::same(radius))
}
/// A solid card (Card/Bezel): raised fill, full width.
pub fn card<R>(ui: &mut Ui, pad: i8, add: impl FnOnce(&mut Ui) -> R) -> R {
    egui::Frame::new().fill(RAISED).inner_margin(egui::Margin::same(pad)).corner_radius(CornerRadius::same(16))
        .show(ui, |ui| { ui.set_width(ui.available_width()); add(ui) }).inner
}
pub fn well<R>(ui: &mut Ui, fill: Color32, pad: egui::Margin, add: impl FnOnce(&mut Ui) -> R) -> R {
    egui::Frame::new().fill(fill).inner_margin(pad).corner_radius(CornerRadius::same(10)).show(ui, add).inner
}

/// The agent's provider logo (initials on a tinted square when there is none).
pub fn agent_glyph(ui: &mut Ui, family: &str, size: f32) -> Response {
    let c = agent_color(family);
    let letters: String = family.split(' ').filter(|w| !w.is_empty()).take(2).filter_map(|w| w.chars().next()).collect::<String>().to_uppercase();
    let (rect, resp) = ui.allocate_exact_size(vec2(size, size), Sense::hover());
    if crate::logos::paint(ui.painter(), rect, family) { return resp; }
    ui.painter().rect_filled(rect, soft(size, 26.0), mix(BASE, c, 0.16));
    ui.painter().text(rect.center(), Align2::CENTER_CENTER, letters, display(size * 0.4 / 0.78), c);
    resp
}

/// A state's colour as a dot; a small spinner while it is `busy`.
pub fn status_dot(ui: &mut Ui, color: Color32, size: f32, busy: bool) -> Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(size * 2.4, size * 2.4), Sense::hover());
    let c = rect.center();
    if busy { ui.put(rect, egui::Spinner::new().size(size * 1.8).color(color)); return resp; }
    ui.painter().circle_filled(c, size / 2.0, color);
    resp
}

/// The working orb, now the real thinking-orbs animation in the Working state (kept for older call sites).
pub fn orb(ui: &mut Ui, size: f32, tint: Color32) -> Response { thinking_orb(ui, size, OrbState::Working, Some(tint)) }

pub use tensile_core::orbs::OrbState;

/// True when macOS asks for reduced motion (read once, off the UI thread; false until known).
pub fn reduced_motion() -> bool {
    use std::sync::atomic::{AtomicU8, Ordering};
    static RM: AtomicU8 = AtomicU8::new(0); // 0 unknown, 1 asking, 2 no, 3 yes
    match RM.load(Ordering::Relaxed) {
        0 => {
            RM.store(1, Ordering::Relaxed);
            std::thread::spawn(|| {
                let on = std::process::Command::new("/usr/bin/defaults").args(["read", "com.apple.universalaccess", "reduceMotion"]).output()
                    .map(|o| String::from_utf8_lossy(&o.stdout).trim() == "1").unwrap_or(false);
                RM.store(if on { 3 } else { 2 }, Ordering::Relaxed);
            });
            false
        }
        3 => true,
        _ => false,
    }
}

thread_local! {
    /// Frames computed this frame time, so several orbs in the same state share one engine call.
    static ORB_FRAMES: std::cell::RefCell<(f64, std::collections::HashMap<(OrbState, i32), std::sync::Arc<tensile_core::orbs::OrbFrame>>)> = Default::default();
}

fn orb_frame(state: OrbState, size: f32, seconds: f64) -> Option<std::sync::Arc<tensile_core::orbs::OrbFrame>> {
    let key = (state, tensile_core::orbs::supported_size(size));
    ORB_FRAMES.with(|c| {
        let mut c = c.borrow_mut();
        if c.0 != seconds { c.0 = seconds; c.1.clear(); }
        if let Some(f) = c.1.get(&key) { return Some(f.clone()); }
        let f = std::sync::Arc::new(crate::bridge::g("orbs::frame", || tensile_core::orbs::frame(state, size, seconds))?);
        if f.dots.is_empty() && f.lines.is_empty() { return None; }
        c.1.insert(key, f.clone());
        Some(f)
    })
}

/// Paints the thinking-orbs animation (ThinkingOrbView.swift) into `rect`: the package's engine gives lines and
/// dots for a 20/32/64 pt orb, scaled to the rect; colours follow its ink rule, ramped to `tint` when given.
/// Animates at ~60 fps while drawn; a still frame when reduced motion is on.
pub fn paint_orb(ui: &Ui, rect: Rect, state: OrbState, tint: Option<Color32>) {
    if !ui.is_rect_visible(rect) { return; }
    let still = reduced_motion();
    let seconds = if still { 0.6 } else { ui.input(|i| i.time) };
    let Some(f) = orb_frame(state, rect.width(), seconds) else { return paint_fallback(ui, rect, tint.unwrap_or(TEXT)) };
    let scale = rect.width() / tensile_core::orbs::supported_size(rect.width()) as f32;
    let tint = tint.map(|c| (c.r() as f64 / 255.0, c.g() as f64 / 255.0, c.b() as f64 / 255.0));
    let col = |w: f64, a: f64| {
        let (r, g, b, a) = tensile_core::orbs::ink(w, a, tint);
        Color32::from_rgba_unmultiplied((r * 255.0) as u8, (g * 255.0) as u8, (b * 255.0) as u8, (a * 255.0) as u8)
    };
    let at = |x: f64, y: f64| rect.min + vec2(x as f32 * scale, y as f32 * scale);
    let p = ui.painter();
    for l in &f.lines { p.line_segment([at(l.x1, l.y1), at(l.x2, l.y2)], Stroke::new((l.width as f32 * scale).max(0.4), col(l.white, l.alpha))); }
    for d in &f.dots { p.circle_filled(at(d.x, d.y), (d.r as f32 * scale).max(0.3), col(d.white, d.alpha)); }
    if !still { ui.ctx().request_repaint_after(std::time::Duration::from_millis(16)); }
}

/// Used only if the orb engine could not load: a soft core with orbiting particles.
fn paint_fallback(ui: &Ui, rect: Rect, tint: Color32) {
    let c = rect.center();
    let tm = ui.input(|i| i.time) as f32;
    let r = rect.width() * 0.5;
    ui.painter().circle_filled(c, r * 0.22, alpha(tint, 0.9));
    for i in 0..6 {
        let a = tm * 2.2 + i as f32 * std::f32::consts::TAU / 6.0;
        ui.painter().circle_filled(c + vec2(a.cos(), a.sin()) * r * 0.7, (rect.width() * 0.055).max(1.2), alpha(tint, 0.6));
    }
    ui.ctx().request_repaint_after(std::time::Duration::from_millis(33));
}

/// A thinking orb of `size` points in the layout.
pub fn thinking_orb(ui: &mut Ui, size: f32, state: OrbState, tint: Option<Color32>) -> Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(size, size), Sense::hover());
    paint_orb(ui, rect, state, tint);
    resp.on_hover_text(format!("{}…", state.label()))
}

/// ActivityOrb: the run's orb tinted with its agent colour, "<label>…" and a detail line (the open tool, or
/// agent, elapsed, tokens).
pub fn activity_orb(ui: &mut Ui, run: &tensile_core::Run, size: f32) -> Response {
    let state = crate::bridge::g("orbs::OrbState::for_run", || OrbState::for_run(run)).unwrap_or(OrbState::Working);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 10.0;
        thinking_orb(ui, size, state, Some(agent_color(&run.agent.family)));
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            text(ui, format!("{}…", state.label()), t::ui_m(12.5), TEXT);
            text(ui, activity_detail(run), t::mono(9.5), TEXT3);
        });
    }).response
}

pub fn activity_detail(run: &tensile_core::Run) -> String {
    if let Some(open) = run.tool_calls.iter().rev().find(|c| c.t_end.is_none()) { return open.name.clone(); }
    let out = if run.usage.output > 0 { run.usage.output } else { ((run.text.len() + run.thinking.len()) / 4) as i64 };
    format!("{}, {}, {} tok", run.agent.short_name(), crate::bridge::fmt_ms(Some(crate::bridge::elapsed_ms(run.started_at))), crate::bridge::fmt_tokens(out))
}

/// Small spinner for steps in progress.
pub fn spinner(ui: &mut Ui, size: f32) -> Response { ui.add(egui::Spinner::new().size(size).color(TEXT2)) }

pub fn metric_tile(ui: &mut Ui, label: &str, value: &str, unit: Option<&str>, color: Color32) {
    egui::Frame::new().fill(BASE).corner_radius(CornerRadius::same(14)).inner_margin(egui::Margin::symmetric(12, 10)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.spacing_mut().item_spacing.y = 4.0;
        text(ui, label, t::ui(11.0), TEXT3);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            text(ui, value, display_m(20.0), color);
            if let Some(u) = unit { text(ui, u, t::ui(11.0), TEXT3); }
        });
    });
}

/// Segmented control; returns true when the selection changed.
pub fn segment(ui: &mut Ui, options: &[String], selected: &mut usize, badges: &[Option<String>]) -> bool {
    let mut changed = false;
    // Claim the full height first: a centred row places a control by the size it asks for, not the size it grows to.
    let height = galley(ui, "0", t::ui_b(11.5), TEXT, 0.0).size().y + 14.0;
    let size = vec2(ui.available_width(), height);
    let layout = if ui.layout().is_horizontal() { *ui.layout() } else { egui::Layout::left_to_right(egui::Align::Center) };
    ui.allocate_ui_with_layout(size, layout, |ui| egui::Frame::new().fill(BASE).corner_radius(CornerRadius::same(10)).inner_margin(egui::Margin::same(2)).show(ui, |ui| {
        ui.spacing_mut().interact_size.y = height - 4.0;
        // `horizontal` follows the parent's direction; iterate backwards inside right-to-left parents so the
        // options still read left to right.
        let rtl = ui.layout().prefer_right_to_left();
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            let mut order: Vec<usize> = (0..options.len()).collect();
            if rtl { order.reverse(); }
            // Lay every option out first, then draw the selection pill where its spring is (it slides between
            // options), then the labels on top.
            let bold = t::ui_b(11.5);
            let mut cells: Vec<(usize, Rect, Response)> = vec![];
            for &i in &order {
                let g = galley(ui, &options[i], bold.clone(), TEXT, 0.0);
                let bw = badges.get(i).cloned().flatten().map(|b| galley(ui, &b, t::mono(8.5), TEXT3, 0.0).size().x + 5.0).unwrap_or(0.0);
                let (rect, resp) = ui.allocate_exact_size(vec2(g.size().x + bw + 20.0, g.size().y + 10.0), Sense::click());
                cells.push((i, rect, resp));
            }
            // Keyed by the first option's widget id: unique per control even when two share options or a parent.
            let id = cells.first().map(|c| c.2.id).unwrap_or_else(|| ui.id()).with("segment-pill");
            let cur = cells.iter().find(|c| c.0 == *selected).map(|c| c.1);
            if let Some(cur) = cur {
                let ctx = ui.ctx().clone();
                // Relative to the control, so scrolling the page doesn't make the pill chase it.
                let base = cells.iter().map(|c| c.1.left()).fold(f32::INFINITY, f32::min);
                let x = base + crate::anim::spring(&ctx, id.with("x"), cur.left() - base, crate::anim::SMOOTH);
                let w = crate::anim::spring(&ctx, id.with("w"), cur.width(), crate::anim::SMOOTH);
                let r = Rect::from_min_size(pos2(x, cur.top()), vec2(w, cur.height()));
                ui.painter().rect_filled(r, soft(r.height(), 26.0), ACCENT);
            }
            for (i, rect, resp) in cells {
                let active = i == *selected;
                let o = &options[i];
                if !active && resp.hovered() { ui.painter().rect_filled(rect.shrink(1.0), soft(rect.height(), 26.0), RAISED2); }
                let fg = if active { INK } else if resp.hovered() { TEXT } else { TEXT3 };
                let g = galley(ui, o, if active { t::ui_b(11.5) } else { t::ui_m(11.5) }, fg, 0.0);
                let x = rect.left() + 10.0;
                let gy = rect.center().y - g.size().y / 2.0;
                let gw = g.size().x;
                ui.painter().galley(pos2(x, gy), g, fg);
                if let Some(b) = badges.get(i).cloned().flatten() {
                    let bg = galley(ui, &b, t::mono(8.5), if active { mix(ACCENT, INK, 0.6) } else { TEXT3 }, 0.0);
                    let by = rect.center().y - bg.size().y / 2.0;
                    ui.painter().galley(pos2(x + gw + 5.0, by), bg, TEXT3);
                }
                if resp.clicked() && !active { *selected = i; changed = true; }
                if resp.hovered() { ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand); }
            }
        });
    }));
    changed
}

/// Single-line field in a well.
pub fn field(ui: &mut Ui, value: &mut String, hint: &str, font: FontId, password: bool, width: f32) -> Response {
    // In a row the frame would otherwise stretch to the row's height.
    if ui.layout().is_horizontal() {
        let h = ui.fonts_mut(|f| f.row_height(&font)) + 18.0;
        return ui.allocate_ui_with_layout(vec2(width + 20.0, h), egui::Layout::top_down(egui::Align::Min), |ui| field(ui, value, hint, font, password, width)).inner;
    }
    egui::Frame::new().fill(BASE).corner_radius(CornerRadius::same(9)).inner_margin(egui::Margin::symmetric(10, 7)).show(ui, |ui| {
        ui.add(egui::TextEdit::singleline(value).hint_text(egui::RichText::new(hint).color(TEXT4).font(font.clone())).font(font).text_color(TEXT)
            .frame(false).password(password).desired_width(width))
    }).inner
}

/// A small on/off switch.
pub fn switch(ui: &mut Ui, on: &mut bool) -> Response {
    let (rect, mut resp) = ui.allocate_exact_size(vec2(30.0, 17.0), Sense::click());
    if resp.clicked() { *on = !*on; resp.mark_changed(); }
    let k = crate::anim::spring(ui.ctx(), resp.id.with("knob"), if *on { 1.0 } else { 0.0 }, crate::anim::SMOOTH).clamp(0.0, 1.0);
    ui.painter().rect_filled(rect, CornerRadius::same(8), mix(mix(LIFT, TEXT, 0.12), WARM, k));
    focus_ring(ui, &resp, rect);
    let x = egui::lerp(rect.left() + 8.5..=rect.right() - 8.5, k);
    ui.painter().circle_filled(pos2(x, rect.center().y), 6.5, if k > 0.5 { INK } else { TEXT3 });
    if resp.hovered() { ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand); }
    resp
}

/// A slider for a whole number: drag it, click along it, or use the arrow keys.
pub fn slider(ui: &mut Ui, v: &mut i64, min: i64, max: i64, width: f32) -> Response {
    let (rect, mut resp) = ui.allocate_exact_size(vec2(width, 20.0), Sense::click_and_drag());
    let track = Rect::from_center_size(rect.center(), vec2(width - 14.0, 4.0));
    let mut to = *v;
    if let Some(p) = resp.interact_pointer_pos() { to = (min as f32 + (p.x - track.left()) / track.width() * (max - min) as f32).round() as i64; }
    if resp.has_focus() {
        ui.memory_mut(|m| m.set_focus_lock_filter(resp.id, egui::EventFilter { horizontal_arrows: true, ..Default::default() }));
        to += ui.input(|i| i.num_presses(egui::Key::ArrowRight) as i64 - i.num_presses(egui::Key::ArrowLeft) as i64) * 5;
    }
    let to = to.clamp(min, max);
    if to != *v { *v = to; resp.mark_changed(); }
    let x = track.left() + track.width() * (*v - min) as f32 / (max - min).max(1) as f32;
    let p = ui.painter();
    p.rect_filled(track, CornerRadius::same(2), mix(LIFT, TEXT, 0.12));
    p.rect_filled(Rect::from_min_max(track.min, pos2(x, track.bottom())), CornerRadius::same(2), WARM);
    p.circle_filled(pos2(x, track.center().y), if resp.hovered() || resp.dragged() { 7.5 } else { 6.5 }, TEXT);
    focus_ring(ui, &resp, rect);
    if resp.hovered() { ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand); }
    resp.widget_info(|| egui::WidgetInfo::slider(true, *v as f64, ""));
    resp
}

/// Text centred vertically on `at`, drawn `scale` times its font's size. Growing text is one large layout shrunk to
/// fit, so it swells smoothly instead of stepping through font sizes.
pub fn scaled_text(p: &egui::Painter, at: egui::Pos2, s: &str, font: FontId, color: Color32, scale: f32) {
    if (scale - 1.0).abs() < 0.005 { p.text(at, Align2::LEFT_CENTER, s, font, color); return; }
    let g = p.layout_no_wrap(s.to_string(), FontId::new(font.size * 2.0, font.family), color);
    let k = scale / 2.0;
    let mut shape: egui::Shape = egui::epaint::TextShape::new(egui::Pos2::ZERO, g.clone(), color).into();
    shape.transform(egui::emath::TSTransform::new(at.to_vec2() - vec2(0.0, g.size().y * k / 2.0), k));
    p.add(shape);
}

/// A strip that drags the window (the title bar is hidden).
pub fn drag_strip(ui: &mut Ui, height: f32) {
    let w = ui.available_width();
    let (_, resp) = ui.allocate_exact_size(vec2(w, height), Sense::click_and_drag());
    if resp.drag_started() { ui.ctx().send_viewport_cmd(egui::ViewportCommand::StartDrag); }
    if resp.double_clicked() {
        let max = ui.input(|i| i.viewport().maximized.unwrap_or(false));
        ui.ctx().send_viewport_cmd(egui::ViewportCommand::Maximized(!max));
    }
}

/// Lays `add` out in a column at most `max_w` wide, centred in the available width.
pub fn centered<R>(ui: &mut Ui, max_w: f32, pad_x: f32, add: impl FnOnce(&mut Ui) -> R) -> R {
    // A column of at most `max_w`, centred in the space left in `ui`. It gets the full remaining height (a
    // `horizontal` wrapper would only give it one row, which squeezes scroll areas and text inputs inside it).
    let avail = ui.available_rect_before_wrap();
    let w = (avail.width() - pad_x * 2.0).min(max_w).max(100.0);
    let left = avail.left() + ((avail.width() - w) / 2.0).max(0.0);
    let rect = Rect::from_min_size(pos2(left.round(), avail.top()), vec2(w, avail.height().max(0.0)));
    ui.scope_builder(egui::UiBuilder::new().max_rect(rect).layout(egui::Layout::top_down(egui::Align::Min)), |ui| {
        ui.set_width(w);
        add(ui)
    }).inner
}

/// The logo's charcoal tile and mark colour (same as the app icon; brand/make_brand.py).
pub const LOGO_GRAY: Color32 = Color32::from_rgb(0x25, 0x25, 0x25);
pub const LOGO_INK: Color32 = Color32::WHITE;

/// The "TS" monogram as an alpha mask, traced from brand/ts-source.png by brand/make_brand.py.
static MARK: &[u8] = include_bytes!("../assets/mark.alpha");

pub(crate) fn mark_texture(ctx: &egui::Context) -> Option<egui::TextureHandle> {
    let id = egui::Id::new("tensile-mark");
    if let Some(t) = ctx.data(|d| d.get_temp::<egui::TextureHandle>(id)) { return Some(t); }
    let nl = MARK.iter().position(|b| *b == b'\n')?;
    let mut it = std::str::from_utf8(&MARK[..nl]).ok()?.split_whitespace();
    if it.next()? != "TMK1" { return None; }
    let (w, h): (usize, usize) = (it.next()?.parse().ok()?, it.next()?.parse().ok()?);
    let data = &MARK[nl + 1..];
    if data.len() != w * h { return None; }
    let [r, g, b, _] = LOGO_INK.to_array();
    let rgba: Vec<u8> = data.iter().flat_map(|a| [r, g, b, *a]).collect();
    let img = egui::ColorImage::from_rgba_unmultiplied([w, h], &rgba);
    let opts = egui::TextureOptions { magnification: egui::TextureFilter::Linear, minification: egui::TextureFilter::Linear,
        wrap_mode: egui::TextureWrapMode::ClampToEdge, mipmap_mode: Some(egui::TextureFilter::Linear) };
    let tex = ctx.load_texture("tensile-mark", img, opts);
    ctx.data_mut(|d| d.insert_temp(id, tex.clone()));
    Some(tex)
}

/// The Tensile logo: the "TS" monogram on its charcoal tile, `size` points square.
pub fn logomark(ui: &mut Ui, size: f32) -> Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(size, size), Sense::hover());
    let p = ui.painter();
    p.rect_filled(rect, CornerRadius::same((size * 0.225).round() as u8), LOGO_GRAY);
    match mark_texture(ui.ctx()) {
        Some(t) => { p.image(t.id(), rect, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE); }
        None => { p.text(rect.center(), Align2::CENTER_CENTER, "TS", t::ui_b(size * 0.4), LOGO_INK); }
    }
    resp.on_hover_text("Tensile Studio")
}

/// Snapshot driver: scrolls the enclosing scroll area to its end once when asked (`<section>:end`).
pub fn snapshot_scroll_end(ui: &mut Ui) {
    if ui.data_mut(|d| d.get_temp::<bool>(egui::Id::new("snapshot-scroll-end"))).unwrap_or(false) { ui.scroll_to_cursor(Some(egui::Align::BOTTOM)); }
}

/// Snapshot driver: scrolls the enclosing scroll area to its top once when asked (`library:tools`).
pub fn snapshot_scroll_top(ui: &mut Ui) {
    if ui.data_mut(|d| d.get_temp::<bool>(egui::Id::new("snapshot-scroll-top"))).unwrap_or(false) { ui.scroll_to_cursor(Some(egui::Align::TOP)); }
}

/// Persistent bool in egui memory (disclosures).
pub fn flag(ui: &Ui, id: egui::Id) -> bool { ui.data(|d| d.get_temp::<bool>(id).unwrap_or(false)) }
pub fn set_flag(ui: &Ui, id: egui::Id, v: bool) { ui.data_mut(|d| d.insert_temp(id, v)); }

/// Disclosure row "› Title  detail"; returns the open state after clicks.
pub fn disclosure(ui: &mut Ui, id: egui::Id, title: &str, detail: &str) -> bool {
    let mut open = flag(ui, id);
    let resp = ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        crate::icons::glyph(ui, if open { crate::icons::Ic::ChevronDown } else { crate::icons::Ic::ChevronRight }, 15.0, TEXT2);
        text(ui, title, t::ui_m(11.0), TEXT2);
        text(ui, detail, t::mono(9.5), TEXT3);
    }).response.interact(Sense::click());
    if resp.clicked() { open = !open; set_flag(ui, id, open); }
    if resp.hovered() { ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand); }
    open
}

/// A row `h` tall. `horizontal` starts at one line of text, so words placed before a taller button end up above its centre.
pub fn bar<R>(ui: &mut Ui, h: f32, add: impl FnOnce(&mut Ui) -> R) -> R {
    // A child of its own: an icon nudged past the edge, so its drawing lines up, must not widen everything below.
    let (_, r) = ui.allocate_space(vec2(ui.available_width(), h));
    add(&mut ui.new_child(egui::UiBuilder::new().max_rect(r).layout(egui::Layout::left_to_right(egui::Align::Center))))
}

/// A row of a mark, words and controls on one centre line, however many lines the words take. The words wrap in what
/// the controls leave (`trail_w`, or the width they had last frame), up to `max_words`.
#[allow(clippy::too_many_arguments)]
pub fn item<S: ?Sized>(ui: &mut Ui, id: impl std::hash::Hash, s: &mut S, mark: f32, max_words: f32, trail_w: Option<f32>,
    lead: impl FnOnce(&mut Ui, Rect), words: impl FnOnce(&mut Ui, &mut S), trail: impl FnOnce(&mut Ui, &mut S)) {
    const GAP: f32 = 14.0;
    let id = egui::Id::new(("item-row", id));
    let (words_h, trail_h, last_w): (f32, f32, f32) = ui.data(|d| d.get_temp(id)).unwrap_or((0.0, 0.0, 0.0));
    let full = ui.available_rect_before_wrap();
    let x = full.left() + if mark > 0.0 { mark + GAP } else { 0.0 };
    let tw = trail_w.unwrap_or(last_w);
    let words_w = (full.right() - x - if tw > 0.0 { tw + GAP } else { 0.0 }).clamp(60.0, max_words.max(60.0));
    let tall = words_h.max(trail_h).max(mark);
    let top = full.top() + ((tall - words_h) / 2.0).round();
    let mut a = ui.new_child(egui::UiBuilder::new().id_salt(id.with("words")).max_rect(Rect::from_min_size(pos2(x, top), vec2(words_w, f32::INFINITY))).layout(egui::Layout::top_down(egui::Align::Min)));
    a.set_width(words_w);
    words(&mut a, s);
    let wh = a.min_rect().height();
    let h = wh.max(trail_h).max(mark);
    let row = Rect::from_min_size(full.min, vec2(full.width(), h));
    if mark > 0.0 { lead(ui, Rect::from_center_size(pos2(row.left() + mark / 2.0, row.center().y), vec2(mark, mark))); }
    let mut b = ui.new_child(egui::UiBuilder::new().id_salt(id.with("trail")).max_rect(Rect::from_min_max(pos2(x + words_w + GAP, row.top()), row.max)).layout(egui::Layout::right_to_left(egui::Align::Center)));
    // Measured inside a row of its own: the space given is taller than the controls.
    let r = b.horizontal_centered(|ui| { trail(ui, s); ui.min_rect() }).inner;
    let (th, w) = (if r.is_positive() { r.height().min(44.0) } else { 0.0 }, if r.is_positive() { r.width() } else { 0.0 });
    ui.allocate_rect(row, Sense::hover());
    if (wh - words_h).abs() > 0.5 || (th - trail_h).abs() > 0.5 || (trail_w.is_none() && (w - last_w).abs() > 0.5) {
        ui.data_mut(|d| d.insert_temp(id, (wh, th, w)));
        ui.ctx().request_discard("row measured");
    }
}

/// Makes `rect` drag the window (for the hidden title bar) without allocating layout space.
pub fn drag_area(ui: &mut Ui, rect: Rect) {
    let resp = ui.interact(rect, ui.id().with("window-drag"), Sense::click_and_drag());
    if resp.drag_started() { ui.ctx().send_viewport_cmd(egui::ViewportCommand::StartDrag); }
    if resp.double_clicked() {
        let max = ui.input(|i| i.viewport().maximized.unwrap_or(false));
        ui.ctx().send_viewport_cmd(egui::ViewportCommand::Maximized(!max));
    }
}

/// Hover text capped to a readable length.
pub fn cut_hover(s: &str) -> String {
    if s.chars().count() <= 600 { s.to_string() } else { format!("{}…", s.chars().take(600).collect::<String>()) }
}

/// A row centred in the available width (its width is measured on the previous frame).
pub fn hcenter(ui: &mut Ui, id: egui::Id, add: impl FnOnce(&mut Ui)) {
    let prev: f32 = ui.data(|d| d.get_temp(id)).unwrap_or(0.0);
    let avail = ui.available_width();
    ui.horizontal(|ui| {
        ui.add_space(((avail - prev) / 2.0).max(0.0));
        let start = ui.cursor().left();
        add(ui);
        let w = ui.min_rect().right() - start;
        if (w - prev).abs() > 0.5 { ui.data_mut(|d| d.insert_temp(id, w)); ui.ctx().request_repaint(); }
    });
}

/// Wrapped text clamped to `rows` lines with an ellipsis.
pub fn clamp(ui: &mut Ui, s: &str, font: FontId, color: Color32, rows: usize) -> Response {
    let mut j = job(s, font, color, 0.0);
    j.wrap.max_width = ui.available_width();
    j.wrap.max_rows = rows;
    j.wrap.overflow_character = Some('…');
    let g = ui.fonts_mut(|f| f.layout_job(j));
    let (rect, resp) = ui.allocate_exact_size(g.size(), Sense::hover());
    ui.painter().galley(rect.min, g, color);
    resp
}
