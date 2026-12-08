//! The update UI: a sidebar card, the update sheet and the install animation. The motif is the app's own mark, a
//! tensile test specimen: while the update downloads the specimen is pulled (strain = progress), while it is
//! verified it necks, when it is ready it springs back with green gauge marks, and on "Restart and update" it is
//! pulled until it fractures and the halves part while the version number rolls over to the new one.
use crate::state::State;
use crate::theme::{self as t, *};
use crate::updater::Phase;
use crate::views;
use crate::widgets as w;
use eframe::egui::{self, pos2, vec2, Align2, Color32, CornerRadius, Id, Painter, Pos2, Rect, Sense, Ui};

fn ease_out_cubic(x: f32) -> f32 { let x = x.clamp(0.0, 1.0); 1.0 - (1.0 - x).powi(3) }
fn ease_in_out(x: f32) -> f32 { let x = x.clamp(0.0, 1.0); if x < 0.5 { 4.0 * x * x * x } else { 1.0 - (-2.0 * x + 2.0).powi(3) / 2.0 } }
/// Damped spring from 1 to 0 (with one small overshoot), for the specimen relaxing.
fn spring_back(x: f32) -> f32 { let x = x.max(0.0); (-6.0 * x).exp() * (9.0 * x).cos() }

/// Half-width profile of the specimen at height `u` (0 top .. 1 bottom of its own length).
struct Profile { grip: f32, shoulder: f32, grip_w: f32, neck_w: f32, necking: f32 }
impl Profile {
    fn half(&self, u: f32) -> f32 {
        let s = |a: f32, b: f32, x: f32| { let k = ((x - a) / (b - a)).clamp(0.0, 1.0); k * k * (3.0 - 2.0 * k) };
        let d = u.min(1.0 - u); // distance from the nearer end
        let base = if d <= self.grip { self.grip_w } else {
            let k = s(self.grip, self.grip + self.shoulder, d);
            self.grip_w + (self.neck_w - self.grip_w) * k
        };
        // Necking: a local waist at the middle just before fracture.
        let mid = (u - 0.5) / 0.09;
        base * (1.0 - 0.42 * self.necking * (-mid * mid).exp())
    }
}

/// Paints the specimen centred in `rect`. `strain` 0..1 stretches and thins it, `necking` 0..1 waists the middle,
/// `fracture` 0..1 splits it at the middle and moves the halves apart.
pub fn specimen(p: &Painter, rect: Rect, strain: f32, necking: f32, fracture: f32, body: Color32, mark: Color32) {
    let (wd, ht) = (rect.width(), rect.height());
    let rest = ht * 0.66;
    let len = rest * (1.0 + 0.42 * strain.clamp(0.0, 1.2));
    let grip_frac = (rest * 0.21) / len;
    let prof = Profile { grip: grip_frac, shoulder: (rest * 0.08) / len, grip_w: wd * 0.29, neck_w: wd * 0.11 * (1.0 - 0.28 * strain.clamp(0.0, 1.0)), necking: necking.clamp(0.0, 1.0) };
    let cx = rect.center().x;
    let top = rect.center().y - len / 2.0;
    let gap = ease_out_cubic(fracture) * ht * 0.16;
    let n = 72;
    let mut mesh = egui::Mesh::default();
    // Two halves; the break is slanted (the left edge tears a little higher than the right).
    for half in 0..2 {
        let (u0, u1, dy) = if half == 0 { (0.0, 0.5, -gap) } else { (0.5, 1.0, gap) };
        let base = mesh.vertices.len() as u32;
        for i in 0..=n {
            let u = u0 + (u1 - u0) * i as f32 / n as f32;
            let hw = prof.half(u);
            let y = top + u * len + dy;
            let tilt = if fracture > 0.0 && ((half == 0 && i == n) || (half == 1 && i == 0)) { len * 0.018 } else { 0.0 };
            mesh.colored_vertex(pos2(cx - hw, y - tilt), body);
            mesh.colored_vertex(pos2(cx + hw, y + tilt), body);
        }
        for i in 0..n as u32 {
            let a = base + i * 2;
            mesh.add_triangle(a, a + 1, a + 3);
            mesh.add_triangle(a, a + 3, a + 2);
        }
    }
    p.add(egui::Shape::mesh(mesh));
    // Grip serrations.
    let serr = mix(body, CANVAS, 0.55);
    for (k, sign) in [(0.0f32, -1.0f32), (1.0, 1.0)] {
        let gy0 = top + k * len - k * (rest * 0.21) + sign * gap;
        for j in 1..=3 {
            let y = gy0 + rest * 0.21 * j as f32 / 4.0;
            p.line_segment([pos2(cx - prof.grip_w * 0.72, y), pos2(cx + prof.grip_w * 0.72, y)], egui::Stroke::new(1.0_f32, serr));
        }
    }
    // Gauge marks, a quarter of the length either side of the middle (they spread as it stretches).
    for (u, dy) in [(0.5 - 0.17, -gap), (0.5 + 0.17, gap)] {
        let hw = prof.half(u) + wd * 0.05;
        let y = top + u * len + dy;
        p.line_segment([pos2(cx - hw, y), pos2(cx + hw, y)], egui::Stroke::new((wd * 0.022).max(1.5), mark));
    }
}

/// Rolls `from` over to `to` character by character (an odometer); `k` 0..1. Returns the width used.
pub fn odometer(p: &Painter, at: Pos2, from: &str, to: &str, k: f32, font: egui::FontId, color: Color32) -> f32 {
    let n = from.chars().count().max(to.chars().count());
    let (fa, ta): (Vec<char>, Vec<char>) = (from.chars().collect(), to.chars().collect());
    let mut x = at.x;
    let line_h = p.ctx().fonts_mut(|f| f.row_height(&font));
    for i in 0..n {
        let a = fa.get(i).copied().unwrap_or(' ');
        let b = ta.get(i).copied().unwrap_or(' ');
        let ga = p.layout_no_wrap(a.to_string(), font.clone(), color);
        let gb = p.layout_no_wrap(b.to_string(), font.clone(), color);
        let cw = ga.size().x.max(gb.size().x);
        let cell = Rect::from_min_size(pos2(x, at.y), vec2(cw, line_h));
        if a == b {
            p.galley(pos2(x, at.y), gb, color);
        } else {
            // Later characters start a little later, so the roll travels left to right.
            let local = ease_in_out((k * 1.25 - i as f32 * 0.05).clamp(0.0, 1.0));
            let cp = p.with_clip_rect(cell.intersect(p.clip_rect()));
            cp.galley(pos2(x, at.y - local * line_h), ga, color);
            cp.galley(pos2(x, at.y + (1.0 - local) * line_h), gb, color);
        }
        x += cw;
    }
    x - at.x
}

fn mb(b: u64) -> String { format!("{:.1} MB", b as f64 / 1e6) }

/// Strain, necking and gauge colour for the current phase at egui time `now`.
fn pose(s: &State, now: f64) -> (f32, f32, Color32) {
    let still = w::reduced_motion();
    let since = (now - s.upd.phase_t) as f32;
    match &s.upd.phase {
        Phase::Downloading => {
            let wobble = if still { 0.0 } else { 0.012 * (now as f32 * 17.0).sin() };
            (s.upd.shown * 0.85 + wobble, 0.0, WARM)
        }
        Phase::Verifying => (0.85 + 0.12 * ease_out_cubic(since / 0.8), 0.35 * ease_out_cubic(since / 0.8), WARM),
        Phase::Ready => (if still { 0.0 } else { 0.97 * spring_back(since * 1.2) }, 0.0, MINT),
        Phase::Failed(_) => (0.0, 0.0, EMBER),
        _ => (0.0, 0.0, WARM),
    }
}

fn animating(s: &State, now: f64) -> bool {
    if w::reduced_motion() { return matches!(s.upd.phase, Phase::Downloading | Phase::Verifying); }
    match s.upd.phase {
        Phase::Downloading | Phase::Verifying | Phase::Installing | Phase::Checking => true,
        Phase::Ready => now - s.upd.phase_t < 2.5,
        _ => false,
    }
}

/// Eases the shown progress toward the real one (called once per frame while downloading).
fn tick(s: &mut State, ctx: &egui::Context) {
    let real = s.upd.fraction();
    if matches!(s.upd.phase, Phase::Downloading) {
        let dt = ctx.input(|i| i.stable_dt).min(0.05);
        s.upd.shown += (real - s.upd.shown) * (1.0 - (-dt * 8.0).exp());
    } else if matches!(s.upd.phase, Phase::Verifying | Phase::Ready) { s.upd.shown = 1.0; }
}

fn status_line(s: &State) -> (String, Color32) {
    let ver = s.upd.release.as_ref().map(|r| r.version.clone()).unwrap_or_default();
    match &s.upd.phase {
        Phase::Available => (format!("Tensile {ver} is available"), TEXT2),
        Phase::Downloading => {
            let (d, tot) = s.upd.bytes();
            (format!("Downloading {}%  ·  {} of {}", (s.upd.fraction() * 100.0).round() as i64, mb(d), mb(tot)), TEXT2)
        }
        Phase::Verifying => ("Checking the checksum and signature".into(), TEXT2),
        Phase::Ready => ("Downloaded and verified".into(), MINT),
        Phase::Installing => ("Installing".into(), WARM),
        Phase::Failed(e) => (e.clone(), EMBER),
        Phase::Checking => ("Checking for updates".into(), TEXT3),
        _ => (String::new(), TEXT3),
    }
}

/// The card at the bottom of the sidebar while an update is available, downloading or ready.
pub fn sidebar_card(ui: &mut Ui, s: &mut State) {
    tick(s, ui.ctx());
    if !s.upd.visible() { return; }
    let now = ui.input(|i| i.time);
    let ver = s.upd.release.as_ref().map(|r| r.version.clone()).unwrap_or_default();
    let width = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(vec2(width, 60.0), Sense::click());
    let p = ui.painter().clone();
    p.rect_filled(rect, CornerRadius::same(12), if resp.hovered() { LIFT } else { RAISED2 });
    let (strain, neck, mark) = pose(s, now);
    specimen(&p, Rect::from_min_size(rect.min + vec2(8.0, 6.0), vec2(26.0, 48.0)), strain, neck, 0.0, TEXT, mark);
    let x = rect.left() + 42.0;
    p.text(pos2(x, rect.top() + 12.0), Align2::LEFT_TOP, format!("Update {ver}"), t::ui_m(12.0), TEXT);
    let (line, c) = match s.upd.phase {
        Phase::Ready => ("Restart to update".to_string(), MINT),
        Phase::Available => ("Click to download".to_string(), TEXT3),
        Phase::Downloading => { let (d, tot) = s.upd.bytes(); (format!("{}% · {:.1}/{:.1} MB", (s.upd.fraction() * 100.0).round() as i64, d as f64 / 1e6, tot as f64 / 1e6), TEXT2) }
        Phase::Verifying => ("Verifying".to_string(), TEXT2),
        _ => { let (l, c) = status_line(s); (l.replace("  ·  ", " · "), c) }
    };
    let galley = p.layout_no_wrap(views::cut(&line, 34).to_string(), t::mono(9.0), c);
    p.galley(pos2(x, rect.top() + 32.0), galley, c);
    if matches!(s.upd.phase, Phase::Downloading | Phase::Verifying) {
        let bar = Rect::from_min_size(pos2(rect.left() + 12.0, rect.bottom() - 5.0), vec2(width - 24.0, 2.0));
        p.rect_filled(bar, CornerRadius::same(1), mix(RAISED2, TEXT, 0.12));
        p.rect_filled(Rect::from_min_size(bar.min, vec2(bar.width() * s.upd.shown.clamp(0.0, 1.0), 2.0)), CornerRadius::same(1), WARM);
    }
    if resp.hovered() { ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand); }
    if resp.on_hover_text("Open the update").clicked() {
        if matches!(s.upd.phase, Phase::Available) { s.download_update(); }
        s.upd.sheet = true;
    }
    if animating(s, now) { ui.ctx().request_repaint_after(std::time::Duration::from_millis(16)); }
}

/// The update sheet: the specimen, the version rolling over, release notes, progress and the actions.
pub fn sheet(ctx: &egui::Context, s: &mut State) {
    if !s.upd.sheet { return; }
    tick(s, ctx);
    let Some(rel) = s.upd.release.clone() else {
        // Opened from Settings with nothing to show yet.
        if !matches!(s.upd.phase, Phase::Checking) { s.upd.sheet = false; }
        return;
    };
    let now = ctx.input(|i| i.time);
    let cur = tensile_core::updates::current_version().to_string();
    let mut close = false;
    let resp = egui::Modal::new(Id::new("update-sheet")).backdrop_color(Color32::from_black_alpha(130))
        .frame(egui::Frame::new().fill(RAISED).corner_radius(CornerRadius::same(18)).inner_margin(egui::Margin::same(22))).show(ctx, |ui| {
        ui.set_width(620.0);
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 22.0;
            let (sr, _) = ui.allocate_exact_size(vec2(130.0, 250.0), Sense::hover());
            ui.painter().rect_filled(sr, CornerRadius::same(14), BASE);
            let (strain, neck, mark) = pose(s, now);
            specimen(ui.painter(), sr.shrink2(vec2(22.0, 14.0)), strain, neck, 0.0, TEXT, mark);
            ui.vertical(|ui| {
                ui.set_width(468.0);
                ui.spacing_mut().item_spacing.y = 8.0;
                ui.horizontal(|ui| {
                    w::eyebrow(ui, "Update");
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| { if w::icon(ui, "✕", 24.0, false).on_hover_text("Close").clicked() { close = true; } });
                });
                // The new version; when it becomes ready the number rolls over from this version to the new one.
                let font = t::display(28.0);
                let (r, _) = ui.allocate_exact_size(vec2(440.0, 30.0), Sense::hover());
                let lead = ui.painter().layout_no_wrap("Tensile ".into(), font.clone(), TEXT);
                let lw = lead.size().x;
                ui.painter().galley(r.min, lead, TEXT);
                let k = match s.upd.phase { Phase::Ready | Phase::Installing if !w::reduced_motion() => ease_out_cubic(((now - s.upd.phase_t) as f32 - 0.25) / 0.7), _ => 1.0 };
                odometer(ui.painter(), r.min + vec2(lw, 0.0), &cur, &rel.version, k, font, TEXT);
                let date = rel.published.as_deref().and_then(|d| chrono::DateTime::parse_from_rfc3339(d).ok()).map(|d| d.with_timezone(&chrono::Local).format("%-d %B %Y").to_string());
                w::text(ui, format!("{}You have {cur}.", date.map(|d| format!("Released on {d}. ")).unwrap_or_default()), t::ui(11.5), TEXT3);
                egui::Frame::new().fill(BASE).corner_radius(CornerRadius::same(10)).inner_margin(egui::Margin::same(12)).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    egui::ScrollArea::vertical().id_salt("update-notes").max_height(150.0).show(ui, |ui| {
                        let notes = rel.notes.lines().filter(|l| { let x = l.to_lowercase(); !(x.contains("sha-256") || x.contains("sha256")) }).collect::<Vec<_>>().join("\n");
                        if notes.trim().is_empty() { w::text(ui, "No release notes.", t::ui(11.5), TEXT3); } else { views::markdown(ui, Id::new(("notes", &rel.tag)), notes.trim()); }
                    });
                });
                // Progress
                let (line, c) = status_line(s);
                if matches!(s.upd.phase, Phase::Downloading | Phase::Verifying) {
                    let (bar, _) = ui.allocate_exact_size(vec2(ui.available_width(), 8.0), Sense::hover());
                    ui.painter().rect_filled(bar, CornerRadius::same(4), mix(BASE, TEXT, 0.14));
                    ui.painter().rect_filled(Rect::from_min_size(bar.min, vec2(bar.width() * s.upd.shown.clamp(0.0, 1.0), bar.height())), CornerRadius::same(4), WARM);
                    let mut detail = line.clone();
                    if let (Phase::Downloading, Some(st)) = (&s.upd.phase, s.upd.download_started) {
                        let (d, tot) = s.upd.bytes();
                        let secs = st.elapsed().as_secs_f64().max(0.2);
                        let rate = d as f64 / secs;
                        if rate > 1000.0 && d > 0 { detail += &format!("  ·  {:.1} MB/s  ·  {} s left", rate / 1e6, ((tot.saturating_sub(d)) as f64 / rate).ceil() as i64); }
                    }
                    w::text(ui, detail, t::mono(9.5), c);
                } else if !line.is_empty() {
                    w::wrap(ui, &line, t::mono(10.0), c);
                }
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    match &s.upd.phase {
                        Phase::Ready => {
                            let live = s.live_runs();
                            let label = if live > 0 { format!("Stop {live} run{} and restart", if live == 1 { "" } else { "s" }) } else { "Restart and update".into() };
                            if w::primary(ui, &label, true).clicked() { s.restart_to_update(); }
                            if w::quiet(ui, "Later", TEXT2, true).on_hover_text("It installs when you quit Tensile").clicked() { close = true; }
                        }
                        Phase::Available => { if w::primary(ui, "Download", true).clicked() { s.download_update(); } }
                        Phase::Failed(_) => { if w::primary(ui, "Try again", true).clicked() { s.check_for_update(true); } }
                        _ => {}
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if w::link(ui, "Release page", t::ui(11.0), TEXT3).on_hover_text(&rel.page).clicked() { let _ = open::that(&rel.page); }
                    });
                });
                if matches!(s.upd.phase, Phase::Ready) { w::text(ui, "If you choose Later, it installs when you quit Tensile.", t::ui(10.5), TEXT4); }
            });
        });
    });
    if resp.should_close() || close { s.upd.sheet = false; }
    if animating(s, now) { ctx.request_repaint_after(std::time::Duration::from_millis(16)); }
}

/// Full-window install animation: the specimen is pulled until it breaks, the halves part, the version rolls over,
/// then the app quits and the installer reopens the new version.
pub fn install_overlay(ctx: &egui::Context, s: &mut State) {
    let (Phase::Installing, Some(t0)) = (&s.upd.phase, s.upd.install_t) else { return };
    let now = ctx.input(|i| i.time);
    let e = s.upd.freeze_install.unwrap_or((now - t0) as f32);
    let still = w::reduced_motion();
    let total = if still { 0.4 } else { 1.9 };
    let screen = ctx.content_rect();
    let rel_v = s.upd.release.as_ref().map(|r| r.version.clone()).unwrap_or_default();
    egui::Area::new(Id::new("update-install")).order(egui::Order::Foreground).fixed_pos(screen.min).show(ctx, |ui| {
        let (r, _) = ui.allocate_exact_size(screen.size(), Sense::click_and_drag());
        let p = ui.painter();
        // Covers the app from the middle outward (a mask, not a fade).
        let cover = if still { 1.0 } else { ease_out_cubic(e / 0.28) };
        let cr = Rect::from_center_size(r.center(), vec2(r.width(), r.height() * cover));
        p.rect_filled(cr, 0.0, CANVAS);
        let (strain, neck, frac) = if still { (0.0, 0.0, 0.0) } else {
            let pull = ease_in_out((e - 0.15) / 0.45);
            (pull, ease_out_cubic((e - 0.40) / 0.25), ease_out_cubic((e - 0.62) / 0.55))
        };
        let spec = Rect::from_center_size(r.center() - vec2(0.0, 70.0), vec2(120.0, 250.0));
        if cover > 0.6 {
            specimen(p, spec, strain, neck, frac, TEXT, if frac > 0.0 { MINT } else { WARM });
            let font = t::display(26.0);
            let lead = p.layout_no_wrap("Installing Tensile ".into(), font.clone(), TEXT);
            let num_w = p.layout_no_wrap(rel_v.clone(), font.clone(), TEXT).size().x;
            let total_w = lead.size().x + num_w;
            // Below the farthest the lower half travels (stretched length plus the fracture gap).
            let y = spec.center().y + spec.height() * 0.66 + 26.0;
            let x0 = r.center().x - total_w / 2.0;
            let lw = lead.size().x;
            p.galley(pos2(x0, y), lead, TEXT);
            let k = if still { 1.0 } else { ease_out_cubic((e - 0.9) / 0.6) };
            odometer(p, pos2(x0 + lw, y), tensile_core::updates::current_version(), &rel_v, k, font, TEXT);
            p.text(pos2(r.center().x, y + 44.0), Align2::CENTER_TOP, "Tensile closes and reopens on the new version.", t::ui(12.0), TEXT3);
        }
    });
    if s.upd.freeze_install.is_some() { return; }
    if e >= total { s.upd.install_t = None; s.finish_install(); } else { ctx.request_repaint_after(std::time::Duration::from_millis(16)); }
}
