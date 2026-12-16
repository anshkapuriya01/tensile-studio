//! Tensile Cloud screens: the Settings section (link, plan, remote access, terminal) and the billing sheet.
//!
//! The billing sheet's animation, "the tether": this Mac on the left, a phone on the right with the globe behind it,
//! joined by a cable. Offer: the cable hangs slack and sways. Opening: it starts to tighten. Waiting for payment:
//! signals run along it both ways. Paid: it snaps taut with a spring, a bright pulse crosses, both ends light up and a
//! check draws itself. Failed: it drops slack again.
use crate::cloud::{self, egui_color::Kind, Billing};
use crate::state::State;
use crate::theme::{self as t, *};
use crate::widgets::{self as w, LOGO_GRAY};
use eframe::egui::{self, epaint::PathShape, pos2, vec2, Align2, Color32, CornerRadius, Id, Pos2, Rect, Sense, Stroke, Ui};
use std::f32::consts::PI;
use tensile_core as tc;

fn kind_color(k: Kind) -> Color32 { match k { Kind::Good => MINT, Kind::Warn => AMBER, Kind::Bad => EMBER, Kind::Muted => TEXT3 } }

fn when(ms: i64) -> String {
    chrono::DateTime::from_timestamp_millis(ms).map(|d| d.with_timezone(&chrono::Local).format("%-d %b %Y").to_string()).unwrap_or_default()
}

/// The "Cloud connect" section (sidebar, ⌘6): the whole of Tensile Cloud on one page.
pub fn show(ui: &mut Ui, s: &mut State) {
    let (line, kind) = cloud::status_line(s);
    crate::views::page_header(ui, "Tensile Cloud", "Cloud connect", Some(&line), |ui| {
        let (dot, dot_resp) = ui.allocate_exact_size(vec2(12.0, 12.0), Sense::hover());
        ui.painter().circle_filled(dot.center(), 4.0, kind_color(kind));
        dot_resp.on_hover_text(line.clone());
        if w::icon(ui, "⟳", 26.0, false).on_hover_text("Check the plan and connection again").clicked() { s.cloud_refresh(); }
    });
    w::hairline(ui);
    egui::ScrollArea::vertical().id_salt("cloud-page").auto_shrink([false, false]).show(ui, |ui| {
        w::centered(ui, 820.0, 28.0, |ui| {
            ui.add_space(18.0);
            ui.spacing_mut().item_spacing.y = 14.0;
            w::eyebrow(ui, "This Mac");
            w::card(ui, 18, |ui| { ui.spacing_mut().item_spacing.y = 12.0; section(ui, s); });
            w::eyebrow(ui, "What you reach from a browser or your phone");
            w::card(ui, 18, |ui| {
                ui.spacing_mut().item_spacing.y = 8.0;
                for (glyph, title, body) in [
                    ("◷", "Your chats", "Open any chat of any project on this Mac, send a message and watch the agent work."),
                    ("≋", "Live runs", "Every tool call, the answer as it arrives, tokens and cost. Stop a run from anywhere."),
                    ("▥", "Project files", "Browse and preview files of the projects you have opened here. Nothing outside them."),
                    ("⌘", "Terminal", "A shell on this Mac, as you. It stays off for every browser until you turn \u{201c}Allow terminal\u{201d} on."),
                ] {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 10.0;
                        let (r, _) = ui.allocate_exact_size(vec2(22.0, 22.0), Sense::hover());
                        ui.painter().rect_filled(r, soft(22.0, 26.0), RAISED2);
                        ui.painter().text(r.center(), Align2::CENTER_CENTER, glyph, t::ui(11.0), TEXT2);
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = 2.0;
                            w::text(ui, title, t::ui_m(12.0), TEXT);
                            w::wrap(ui, body, t::ui(11.0), TEXT3);
                        });
                    });
                }
            });
            w::eyebrow(ui, "Who can reach it");
            w::card(ui, 18, |ui| {
                ui.spacing_mut().item_spacing.y = 6.0;
                w::wrap(ui, "Only the GitHub account this Mac is linked to. Each browser and phone signs in to that same \
                    account and is checked against it on every connection, so no one else's browser, phone or Mac can \
                    ever reach this one. This Mac opens the connection outwards: no port is opened on your router.", t::ui(11.5), TEXT3);
                ui.add_space(2.0);
                w::wrap(ui, "Sign a device out, unlink this Mac, or turn remote access off, and it stops at once.", t::ui(11.5), TEXT3);
            });
            ui.add_space(30.0);
            crate::widgets::snapshot_scroll_end(ui);
        });
    });
}

/// Settings > Cloud.
pub fn section(ui: &mut Ui, s: &mut State) {
    use crate::views::settings::row;
    let now = ui.input(|i| i.time);
    w::wrap(ui, "Reach this Mac from any browser: your projects, chats, live runs, files and (if you allow it) a terminal. \
        Sign in with GitHub on the website and link this Mac with a code. Tensile Cloud costs $5/month.", t::ui(11.5), TEXT3);
    ui.add_space(10.0);
    if let Some(e) = s.cloud.error.clone() {
        ui.horizontal(|ui| { w::wrap(ui, &e, t::ui(11.5), EMBER); if w::quiet_small(ui, "Dismiss", TEXT3, true).clicked() { s.cloud.error = None; } });
        ui.add_space(6.0);
    }
    let Some(acc) = s.cloud.account.clone() else {
        if let Some(l) = &s.cloud.linking {
            let (code, url) = (l.code.clone(), l.url.clone());
            let left = l.expires.saturating_duration_since(std::time::Instant::now()).as_secs();
            egui::Frame::new().fill(RAISED2).corner_radius(CornerRadius::same(12)).inner_margin(egui::Margin::same(14)).show(ui, |ui| {
                ui.set_width(ui.available_width());
                w::text(ui, "Approve this code in your browser", t::ui_m(12.5), TEXT);
                ui.add_space(6.0);
                w::text(ui, &code, t::display(34.0), TEXT);
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    w::thinking_orb(ui, 14.0, w::OrbState::Searching, Some(WARM));
                    w::text(ui, format!("Waiting for approval · expires in {}:{:02}", left / 60, left % 60), t::mono(10.0), TEXT3);
                });
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    if w::quiet_small(ui, "Open the page again", TEXT, true).on_hover_text(&url).clicked() { let _ = open::that(&url); }
                    if w::quiet_small(ui, "Cancel", TEXT3, true).clicked() { s.cloud_cancel_link(); }
                });
            });
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(500));
        } else {
            row(ui, "Link this Mac", "Opens tensile.amplfyd.com in your browser. Sign in with GitHub there and approve the code shown here.", |ui| {
                if s.cloud.busy { w::thinking_orb(ui, 18.0, w::OrbState::Working, Some(ACCENT)); }
                else if w::primary(ui, "Link this Mac", true).clicked() { s.cloud_link(); }
            });
        }
        return;
    };
    let me = s.cloud.me.clone();
    row(ui, "Account", &format!("This Mac is linked as \u{201c}{}\u{201d}.", acc.host.name), |ui| {
        if w::quiet_small(ui, "Unlink", EMBER, !s.cloud.busy).on_hover_text("This Mac stops being reachable; link it again any time.").clicked() { s.cloud_unlink(); }
        w::text(ui, format!("@{}", acc.user.login), t::mono_m(11.0), TEXT2);
    });
    ui.add_space(10.0);
    let plan_help = match &me {
        None if s.cloud.busy => "Checking your plan…".to_string(),
        None => "Couldn't check the plan.".to_string(),
        Some(m) if m.plan.active && m.plan.is_complimentary() => match m.plan.comped_until {
            // The admin app's "until removed" grant is stored as 1 Jan 2100.
            Some(c) if c < 4_102_444_800_000 - 86_400_000 => format!("Free access until {}.", when(c)),
            _ => "Free access.".into(),
        },
        Some(m) if m.plan.active && m.plan.is_app_store() => match m.plan.renews_at {
            Some(r) if m.plan.status == "cancelled" => format!("Active through the App Store until {} (auto-renew off). Manage it on your iPhone.", when(r)),
            Some(r) => format!("Active through the App Store · renews {}. Manage it on your iPhone.", when(r)),
            None => "Active through the App Store. Manage it on your iPhone.".into(),
        },
        Some(m) if m.plan.active => match m.plan.renews_at { Some(r) if m.plan.status == "cancelled" => format!("Active until {} (cancelled).", when(r)), Some(r) => format!("Active · renews {}.", when(r)), None => "Active.".into() },
        Some(m) => match m.plan.status.as_str() { "on_hold" => "On hold: the last payment didn't go through.".into(), "expired" | "cancelled" => "Ended.".into(), "failed" => "The payment failed.".into(), _ => "Not subscribed.".into() },
    };
    row(ui, "Tensile Cloud plan · $5/month", &plan_help, |ui| {
        let active = s.cloud.plan_active();
        if active {
            if me.as_ref().is_some_and(|m| m.plan.web_billing_manageable()) && w::quiet_small(ui, "Manage billing", TEXT, true).clicked() { s.cloud_manage_billing(); }
        } else if w::primary(ui, "Subscribe", me.is_some()).clicked() { s.cloud_open_billing(now); }
        if me.as_ref().is_some_and(|m| m.plan.mode == "test_mode") { w::chip(ui, "test mode", AMBER, false).on_hover_text("Dodo Payments is in test mode: use a test card; nothing is charged."); }
        if w::icon(ui, "⟳", 24.0, false).on_hover_text("Check again").clicked() { s.cloud_refresh(); }
    });
    ui.add_space(10.0);
    let (line, k) = cloud::status_line(s);
    let mut remote = s.settings.cloud_remote;
    row(ui, "Remote access", &line, |ui| {
        let enabled = s.cloud.plan_active();
        let r = ui.add_enabled_ui(enabled, |ui| w::switch(ui, &mut remote)).inner;
        if r.changed() { s.cloud_set_remote(remote); }
        let (dot, _) = ui.allocate_exact_size(vec2(10.0, 10.0), Sense::hover());
        ui.painter().circle_filled(dot.center(), 3.5, kind_color(k));
    });
    ui.add_space(10.0);
    let mut term = s.settings.cloud_terminal;
    row(ui, "Allow terminal", "A shell on this Mac, as you, from the browser. Only turn this on if you need it; it is off for every browser until you do.", |ui| {
        if w::switch(ui, &mut term).changed() { s.cloud_set_terminal(term); }
    });
    ui.add_space(10.0);
    let site = tc::cloud::dashboard_url();
    row(ui, "Open Tensile Cloud", "Your Macs, the plan and remote access in the browser.", |ui| {
        if w::link(ui, site.split("://").nth(1).unwrap_or(&site), t::mono(11.0), TEXT2).clicked() { let _ = open::that(&site); }
    });
}

/// Asks the owner before a newly approved link may reach this Mac (modal; only Allow or Deny closes it).
pub fn confirm_sheet(ctx: &egui::Context, s: &mut State) {
    let Some(user) = s.cloud.confirm.clone() else { return };
    let mut choice = None;
    let _ = egui::Modal::new(Id::new("cloud-confirm")).backdrop_color(Color32::from_black_alpha(200))
        .frame(egui::Frame::new().fill(RAISED).corner_radius(CornerRadius::same(18)).inner_margin(egui::Margin::same(24))
            .stroke(Stroke::new(1.0_f32, TEXT.gamma_multiply(0.09)))).show(ctx, |ui| {
        ui.set_width(470.0);
        ui.spacing_mut().item_spacing.y = 8.0;
        w::eyebrow(ui, "Tensile Cloud");
        w::wrap(ui, tc::cloud::confirm_question(&user), t::display(20.0), TEXT);
        w::wrap(ui, "Only continue if this is your own GitHub account.", t::ui_m(12.5), AMBER);
        w::wrap(ui, "A browser approved this Mac's link code for that account. If it wasn't you, choose Deny: nothing on this Mac \
            can be reached until you allow it, and Deny removes the link.", t::ui(11.5), TEXT3);
        if let Some(e) = s.cloud.error.clone() { w::wrap(ui, e, t::ui(11.5), EMBER); }
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            if s.cloud.busy { w::thinking_orb(ui, 18.0, w::OrbState::Working, Some(ACCENT)); }
            if w::primary(ui, "Allow", !s.cloud.busy).clicked() { choice = Some(true); }
            if w::quiet(ui, "Deny", EMBER, !s.cloud.busy).clicked() { choice = Some(false); }
        });
    });
    match choice { Some(true) => s.cloud_allow(), Some(false) => s.cloud_deny(), None => {} }
}

// MARK: - billing sheet

fn ease_out(x: f32) -> f32 { 1.0 - (1.0 - x.clamp(0.0, 1.0)).powi(3) }

/// The cable's sag (px, positive = down) and how strongly it glows for the stage, `tau` seconds after it began.
fn cable(stage: &Billing, tau: f32, time: f32) -> (f32, f32) {
    match stage {
        Billing::Offer => (34.0 + 6.0 * (time * 1.3).sin(), 0.0),
        Billing::Opening => (34.0 - 20.0 * ease_out(tau / 0.8) + 1.5 * (time * 9.0).sin() * ease_out(tau / 0.8), 0.2),
        Billing::Waiting => (12.0 + 0.8 * (time * 23.0).sin(), 0.45),
        Billing::Done => (12.0 * (-6.0 * tau).exp() * (14.0 * tau).cos(), 1.0),
        Billing::Failed(_) => (48.0 - 14.0 * (-5.0 * tau).exp() * (10.0 * tau).cos(), 0.0),
    }
}

/// Points along the cable from `a` to `b`.
fn cable_points(a: Pos2, b: Pos2, sag: f32, wave: f32, time: f32) -> Vec<Pos2> {
    (0..=56).map(|i| {
        let u = i as f32 / 56.0;
        let bell = 4.0 * u * (1.0 - u);
        pos2(a.x + (b.x - a.x) * u, a.y + (b.y - a.y) * u + sag * bell + wave * bell * (u * 9.0 - time * 3.2).sin())
    }).collect()
}

fn at(points: &[Pos2], u: f32) -> Pos2 {
    let f = u.clamp(0.0, 1.0) * (points.len() - 1) as f32;
    let i = f.floor() as usize;
    let j = (i + 1).min(points.len() - 1);
    points[i] + (points[j] - points[i]) * (f - i as f32)
}

fn glow(p: &egui::Painter, c: Pos2, r: f32, col: Color32) {
    for (k, a) in [(3.2, 0.10), (2.0, 0.22), (1.0, 1.0)] { p.circle_filled(c, r * k, col.gamma_multiply(a)); }
}

/// This Mac: a laptop with the TS mark on its screen.
fn laptop(p: &egui::Painter, ctx: &egui::Context, c: Pos2, lit: f32) {
    let edge = mix(TEXT3, MINT, lit);
    let screen = Rect::from_center_size(c - vec2(0.0, 6.0), vec2(84.0, 54.0));
    p.rect_filled(screen, CornerRadius::same(7), RAISED2);
    p.rect_stroke(screen, CornerRadius::same(7), Stroke::new(1.4_f32, edge), egui::StrokeKind::Inside);
    let mark = Rect::from_center_size(screen.center(), vec2(26.0, 26.0));
    p.rect_filled(mark, CornerRadius::same(6), LOGO_GRAY);
    match w::mark_texture(ctx) {
        Some(tex) => { p.image(tex.id(), mark, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE); }
        None => { p.text(mark.center(), Align2::CENTER_CENTER, "TS", t::ui_b(10.0), TEXT); }
    }
    let base_y = screen.bottom() + 4.0;
    p.line_segment([pos2(screen.left() - 10.0, base_y), pos2(screen.right() + 10.0, base_y)], Stroke::new(3.0_f32, edge));
}

/// Anywhere: a phone in front of a globe.
fn phone(p: &egui::Painter, c: Pos2, lit: f32, time: f32, ring: f32) {
    let edge = mix(TEXT3, MINT, lit);
    let globe_c = c;
    let gr = 50.0;
    let faint = mix(TEXT, MINT, lit).gamma_multiply(0.13 + 0.1 * lit);
    p.circle_stroke(globe_c, gr, Stroke::new(1.2_f32, faint));
    for k in 0..3 {
        // Meridians turning slowly.
        let ph = (time * 0.35 + k as f32 / 3.0) % 1.0;
        let rx = (gr * (ph * PI).cos()).abs();
        let pts: Vec<Pos2> = (0..=32).map(|i| { let a = i as f32 / 32.0 * PI * 2.0; pos2(globe_c.x + rx * a.cos(), globe_c.y + gr * a.sin()) }).collect();
        p.add(PathShape::line(pts, Stroke::new(1.0_f32, faint)));
    }
    for la in [-0.5f32, 0.0, 0.5] { let y = globe_c.y + gr * la; let hw = gr * (1.0 - la * la).sqrt(); p.line_segment([pos2(globe_c.x - hw, y), pos2(globe_c.x + hw, y)], Stroke::new(1.0_f32, faint)); }
    if ring > 0.0 {
        for k in 0..2 {
            let ph = ((time * 0.8 + k as f32 * 0.5) % 1.0) as f32;
            p.circle_stroke(c, 24.0 + 30.0 * ph, Stroke::new(1.2_f32, WARM.gamma_multiply(ring * (1.0 - ph) * 0.6)));
        }
    }
    let body = Rect::from_center_size(c, vec2(36.0, 66.0));
    p.rect_filled(body, CornerRadius::same(8), RAISED2);
    p.rect_stroke(body, CornerRadius::same(8), Stroke::new(1.4_f32, edge), egui::StrokeKind::Inside);
    p.line_segment([pos2(c.x - 6.0, body.top() + 6.0), pos2(c.x + 6.0, body.top() + 6.0)], Stroke::new(2.0_f32, edge));
    for i in 0..3 { let y = body.top() + 18.0 + i as f32 * 9.0; p.line_segment([pos2(body.left() + 7.0, y), pos2(body.right() - 7.0 - i as f32 * 5.0, y)], Stroke::new(2.0_f32, TEXT.gamma_multiply(0.18 + 0.3 * lit))); }
}

/// The tether scene for a stage, drawn into `rect`.
fn tether(p: &egui::Painter, ctx: &egui::Context, rect: Rect, stage: &Billing, tau: f32, time: f32) {
    let mid = rect.center().y + 4.0;
    let mac = pos2(rect.left() + 104.0, mid + 6.0);
    let ph = pos2(rect.right() - 112.0, mid);
    // Both ends level: the right edge of the laptop's screen and the left edge of the phone.
    let a = pos2(mac.x + 42.0, mid);
    let b = pos2(ph.x - 18.0, mid);
    let (sag, energy) = cable(stage, tau, time);
    let done_t = if matches!(stage, Billing::Done) { tau } else { 0.0 };
    let lit = if matches!(stage, Billing::Done) { ease_out((tau - 0.35) / 0.6) } else { 0.0 };
    let wave = match stage { Billing::Offer => 3.0, Billing::Failed(_) => 2.0 * (-3.0 * tau).exp(), _ => 0.0 };
    let pts = cable_points(a, b, sag, wave, time);
    let col = match stage { Billing::Failed(_) => mix(TEXT3, EMBER, ease_out(tau / 0.4)), Billing::Done => mix(TEXT2, MINT, lit), _ => mix(TEXT3, WARM, energy) };
    // A soft under-glow when the cable carries something.
    if energy > 0.0 {
        for (wd, a_) in [(16.0_f32, 0.025), (9.0, 0.05), (5.0, 0.09)] { p.add(PathShape::line(pts.clone(), Stroke::new(wd, col.gamma_multiply(a_ * energy)))); }
    }
    p.add(PathShape::line(pts.clone(), Stroke::new(2.0_f32, col)));
    for end in [a, b] { p.circle_filled(end, 3.2, col); }
    match stage {
        Billing::Opening => glow(p, at(&pts, ((time * 0.9) % 1.0) as f32), 2.6, WARM),
        Billing::Waiting => {
            for k in 0..3 { glow(p, at(&pts, (time * 0.42 + k as f32 / 3.0) % 1.0), 2.8, WARM); }
            for k in 0..2 { glow(p, at(&pts, 1.0 - (time * 0.31 + k as f32 / 2.0) % 1.0), 1.8, SKY.gamma_multiply(0.7)); }
        }
        Billing::Done if done_t < 0.9 => glow(p, at(&pts, ease_out(done_t / 0.7)), 4.0, MINT),
        _ => {}
    }
    if let Billing::Failed(_) = stage {
        // A small cross where the cable sags lowest.
        let k = ease_out((tau - 0.25) / 0.3);
        if k > 0.0 {
            let c = at(&pts, 0.5);
            p.circle_filled(c, 11.0 * k, BASE);
            p.circle_stroke(c, 11.0 * k, Stroke::new(1.4_f32, EMBER.gamma_multiply(k)));
            let d = 4.0 * k;
            p.line_segment([c + vec2(-d, -d), c + vec2(d, d)], Stroke::new(1.8_f32, EMBER));
            p.line_segment([c + vec2(-d, d), c + vec2(d, -d)], Stroke::new(1.8_f32, EMBER));
        }
    }
    laptop(p, ctx, mac, lit);
    phone(p, ph, lit, time, if matches!(stage, Billing::Waiting) { 1.0 } else { 0.0 });
    if matches!(stage, Billing::Done) {
        // The check draws itself above the middle of the now-straight cable.
        // The check is a seal set into the middle of the cable.
        let c = at(&pts, 0.5);
        let k = ease_out((tau - 0.5) / 0.35);
        if k > 0.0 {
            p.circle_filled(c, 15.0 * (0.6 + 0.4 * k), BASE);
            p.circle_filled(c, 15.0 * (0.6 + 0.4 * k), MINT.gamma_multiply(0.14 * k));
            p.circle_stroke(c, 15.0 * (0.6 + 0.4 * k), Stroke::new(1.4_f32, MINT.gamma_multiply(k)));
            let (p0, p1, p2) = (c + vec2(-6.0, 0.5), c + vec2(-1.5, 5.0), c + vec2(7.0, -5.0));
            let d = ((tau - 0.65) / 0.35).clamp(0.0, 1.0);
            let first = (d / 0.4).min(1.0);
            p.line_segment([p0, p0 + (p1 - p0) * first], Stroke::new(2.2_f32, MINT));
            if d > 0.4 { let second = (d - 0.4) / 0.6; p.line_segment([p1, p1 + (p2 - p1) * second], Stroke::new(2.2_f32, MINT)); }
        }
        // A few sparks leave the cable as it snaps taut.
        for i in 0..14 {
            let u = (i as f32 + 0.5) / 14.0;
            let life = ((tau - 0.1 - u * 0.2) / 1.1).clamp(0.0, 1.0);
            if life <= 0.0 || life >= 1.0 { continue; }
            let base = at(&pts, u);
            let dir = if i % 2 == 0 { -1.0 } else { 1.0 };
            let q = base + vec2((u - 0.5) * 18.0 * life, dir * 26.0 * ease_out(life));
            p.circle_filled(q, 2.6 * (1.0 - life * 0.7), MINT.gamma_multiply((1.0 - life).powf(0.7)));
        }
    }
}

const INCLUDES: [(&str, &str); 4] = [
    ("Your Mac, anywhere", "Open it from a phone or any browser, with nothing to set up on your router."),
    ("Chats and live runs", "Read every chat, send messages to your agents and watch runs as they happen."),
    ("Files and a terminal", "Browse and preview project files; a shell when you allow it on this Mac."),
    ("Cancel any time", "Billed monthly by Dodo Payments. Manage or cancel from Settings."),
];

/// The billing sheet (modal).
pub fn sheet(ctx: &egui::Context, s: &mut State) {
    if !s.cloud.sheet { return; }
    let time = ctx.input(|i| i.time);
    let tau = s.cloud.freeze.unwrap_or((time - s.cloud.billing_t) as f32);
    let stage = s.cloud.billing.clone();
    let test_mode = s.cloud.me.as_ref().is_some_and(|m| m.plan.mode == "test_mode");
    let mut close = false;
    let resp = egui::Modal::new(Id::new("cloud-billing")).backdrop_color(Color32::from_black_alpha(225))
        .frame(egui::Frame::new().fill(RAISED).corner_radius(CornerRadius::same(18)).inner_margin(egui::Margin::same(0))
            .stroke(Stroke::new(1.0_f32, TEXT.gamma_multiply(0.09)))).show(ctx, |ui| {
        ui.set_width(600.0);
        let (scene, _) = ui.allocate_exact_size(vec2(600.0, 176.0), Sense::hover());
        let p = ui.painter_at(scene);
        p.rect_filled(scene, CornerRadius { nw: 18, ne: 18, sw: 0, se: 0 }, BASE);
        // A faint dot grid behind the scene.
        for gx in 0..30 { for gy in 0..9 {
            let q = pos2(scene.left() + 10.0 + gx as f32 * 20.0, scene.top() + 10.0 + gy as f32 * 20.0);
            p.circle_filled(q, 0.8, TEXT.gamma_multiply(0.05));
        } }
        tether(&p, ui.ctx(), scene, &stage, tau, time as f32);
        if test_mode { p.text(scene.right_top() + vec2(-16.0, 16.0), Align2::RIGHT_TOP, "TEST MODE", t::mono_m(9.0), AMBER); }
        egui::Frame::new().inner_margin(egui::Margin { left: 28, right: 28, top: 20, bottom: 24 }).show(ui, |ui| {
            // Every stage gets the offer's height, so the sheet doesn't jump as it moves between them.
            ui.set_min_height(318.0);
            ui.spacing_mut().item_spacing.y = 6.0;
            match &stage {
                Billing::Offer => {
                    // A row of fixed height so the title and the price share a baseline (an unbounded bottom-aligned
                    // layout would stretch the sheet to the whole window).
                    ui.allocate_ui_with_layout(vec2(ui.available_width(), 34.0), egui::Layout::left_to_right(egui::Align::Max), |ui| {
                        w::text(ui, "Tensile Cloud", t::display(26.0), TEXT);
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Max), |ui| {
                            w::text(ui, "/ month", t::mono(11.0), TEXT3);
                            // The price fades in; it never shows any other amount.
                            w::text(ui, "$5", t::display(30.0), TEXT.gamma_multiply(ease_out(tau / 0.5)));
                        });
                    });
                    ui.add_space(6.0);
                    for (i, (title, body)) in INCLUDES.iter().enumerate() {
                        let k = ease_out((tau - 0.15 - i as f32 * 0.09) / 0.4);
                        ui.horizontal(|ui| {
                            ui.add_space(14.0 * (1.0 - k));
                            let (dot, _) = ui.allocate_exact_size(vec2(14.0, 16.0), Sense::hover());
                            ui.painter().circle_filled(dot.center(), 3.0, MINT.gamma_multiply(k));
                            ui.vertical(|ui| {
                                ui.spacing_mut().item_spacing.y = 1.0;
                                w::text(ui, *title, t::ui_m(12.0), TEXT.gamma_multiply(k));
                                w::wrap(ui, *body, t::ui(11.0), TEXT3.gamma_multiply(k));
                            });
                        });
                    }
                    ui.add_space(12.0);
                    ui.horizontal(|ui| {
                        if w::primary(ui, "Subscribe · $5/month", true).clicked() { s.cloud_subscribe(); }
                        if w::quiet(ui, "Not now", TEXT3, true).clicked() { close = true; }
                    });
                    w::wrap(ui, "Checkout opens in your browser (Dodo Payments). This sheet updates by itself when the payment goes through.", t::ui(10.5), TEXT3);
                }
                Billing::Opening => {
                    w::text(ui, "Opening the checkout…", t::display(22.0), TEXT);
                    w::wrap(ui, "Dodo Payments will open in your browser.", t::ui(11.5), TEXT3);
                }
                Billing::Waiting => {
                    w::text(ui, "Finish paying in your browser", t::display(22.0), TEXT);
                    let dots = ".".repeat(1 + ((time * 2.0) as usize % 3));
                    w::text(ui, format!("Waiting for Dodo Payments to confirm{dots:<3}"), t::ui(11.5), TEXT3);
                    ui.add_space(10.0);
                    ui.horizontal(|ui| {
                        if w::primary(ui, "Open the checkout again", true).clicked() { s.cloud_subscribe(); }
                        if w::quiet(ui, "Cancel", TEXT3, true).clicked() { s.cloud_cancel_wait(); }
                    });
                }
                Billing::Done => {
                    w::text(ui, "You're connected", t::display(24.0), MINT.gamma_multiply(0.35 + 0.65 * ease_out((tau - 0.4) / 0.5)));
                    let renew = s.cloud.me.as_ref().and_then(|m| m.plan.renews_at).map(|r| format!(" It renews on {}.", when(r))).unwrap_or_default();
                    let site = tc::cloud::dashboard_url();
                    let site = site.split("://").nth(1).unwrap_or(&site).to_string();
                    let next = if s.settings.cloud_remote { format!("Remote access is on: open {site} on any device to reach this Mac.") } else { format!("Turn on remote access, then open {site} on any device to reach this Mac.") };
                    w::wrap(ui, format!("Tensile Cloud is active.{renew} {next}"), t::ui(11.5), TEXT3);
                    ui.add_space(10.0);
                    ui.horizontal(|ui| {
                        if !s.settings.cloud_remote {
                            if w::primary(ui, "Turn on remote access", true).clicked() { s.cloud_set_remote(true); close = true; }
                            if w::quiet(ui, "Later", TEXT3, true).clicked() { close = true; }
                        } else if w::primary(ui, "Done", true).clicked() { close = true; }
                    });
                }
                Billing::Failed(why) => {
                    w::text(ui, "That didn't go through", t::display(22.0), TEXT);
                    w::wrap(ui, why, t::ui(11.5), EMBER);
                    ui.add_space(10.0);
                    ui.horizontal(|ui| {
                        if w::primary(ui, "Try again", true).clicked() { s.cloud_subscribe(); }
                        if w::quiet(ui, "Close", TEXT3, true).clicked() { close = true; }
                    });
                }
            }
        });
    });
    if resp.should_close() && !matches!(stage, Billing::Opening) { close = true; }
    if close { s.cloud.sheet = false; if matches!(stage, Billing::Waiting) { s.cloud_cancel_wait(); s.cloud.sheet = false; } }
    // The scene always moves a little (sway, signals, globe), so keep drawing while the sheet is open.
    ctx.request_repaint_after(std::time::Duration::from_millis(16));
}
