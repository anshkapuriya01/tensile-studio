//! Things drawn over the layout: the browser/computer permission card, toasts, New project and Clone dialogs,
//! plus the status bar (ControlPermissionView.swift, ToastStack, NewProjectSheet, CloneSheet, StatusBar).
use crate::bridge::{self, SettingsIo};
use crate::state::{self, Section, State};
use crate::theme::{self as t, *};
use crate::views;
use crate::widgets as w;
use eframe::egui::{self, vec2, Align2, Color32, CornerRadius, Id, Ui};
use tensile_core::permissions::ControlDecision;
use tensile_core::PermissionMode;

pub fn status_bar(ui: &mut Ui, s: &mut State) {
    ui.horizontal_centered(|ui| {
        ui.spacing_mut().item_spacing.x = 14.0;
        if let Some(ws) = &s.workspace { w::text(ui, format!("▢ {}", bridge::tilde(&ws.to_string_lossy())), t::mono(9.5), TEXT2); }
        if let Some(g) = s.git_status.clone().filter(|g| g.is_repo) {
            let mut l = format!("⌥ {}", g.branch);
            if !g.files.is_empty() { l.push_str(&format!("  {} changed", g.files.len())); }
            if g.ahead > 0 { l.push_str(&format!("  ↑{}", g.ahead)); }
            if g.behind > 0 { l.push_str(&format!("  ↓{}", g.behind)); }
            if w::link(ui, &l, t::mono(9.5), TEXT2).clicked() { s.section = Section::Changes; }
        }
        if let Some(b) = &s.git_busy { w::spinner(ui, 9.0); w::text(ui, b, t::mono(9.5), ACCENT); }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let p = s.settings.permission;
            w::text(ui, p.title(), t::mono_m(9.5), if p == PermissionMode::FullAuto { AMBER } else { TEXT2 });
            let n = s.available_agents().count();
            let r = w::text(ui, format!("{n} agents"), t::mono(9.5), TEXT2);
            let missing = bridge::missing_list();
            if !missing.is_empty() { r.on_hover_text(format!("Engine functions not available yet: {}", missing.join(", "))); }
            let tokens: i64 = s.runs.iter().map(|r| r.usage.total()).sum();
            w::text(ui, format!("{} tokens", bridge::fmt_tokens(tokens)), t::mono(9.5), TEXT2);
            views::quota::status_chips(ui, s);
            let live = s.live_thread_count();
            if s.live_runs() > 0 {
                w::text(ui, format!("{live} thread{} running", if live == 1 { "" } else { "s" }), t::mono_m(9.5), ACCENT);
                w::thinking_orb(ui, 14.0, w::OrbState::Working, Some(ACCENT));
            }
            if s.discovering { w::text(ui, "finding agents…", t::mono(9.5), TEXT3); w::thinking_orb(ui, 14.0, w::OrbState::Searching, Some(ACCENT)); }
        });
    });
}

/// Rename a chat (sidebar double-click or right-click > Rename chat).
pub fn rename(ctx: &egui::Context, s: &mut State) {
    let Some((id, mut text)) = s.rename.take() else { return };
    let mut done: Option<bool> = None;
    let resp = egui::Modal::new(egui::Id::new("rename-chat")).backdrop_color(egui::Color32::from_black_alpha(110))
        .frame(egui::Frame::new().fill(RAISED).corner_radius(egui::CornerRadius::same(16)).inner_margin(egui::Margin::same(20))).show(ctx, |ui| {
        ui.set_width(400.0);
        w::eyebrow(ui, "Rename chat");
        ui.add_space(8.0);
        let r = ui.add(egui::TextEdit::singleline(&mut text).id(egui::Id::new("rename-chat-input")).font(t::ui(14.0)).desired_width(f32::INFINITY).char_limit(60));
        if ui.memory(|m| m.focused().is_none()) { r.request_focus(); }
        if r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) { done = Some(true); }
        ui.add_space(12.0);
        ui.horizontal(|ui| {
            if w::primary(ui, "Rename", !text.trim().is_empty()).clicked() { done = Some(true); }
            if w::quiet(ui, "Cancel", TEXT2, true).clicked() { done = Some(false); }
        });
    });
    if resp.should_close() && done.is_none() { done = Some(false); }
    match done {
        Some(true) => { if !text.trim().is_empty() { s.retitle(&id, text); } }
        Some(false) => {}
        None => s.rename = Some((id, text)),
    }
}

pub fn toasts(ctx: &egui::Context, s: &State) {
    if s.toasts.is_empty() { return; }
    egui::Area::new(Id::new("toasts")).order(egui::Order::Tooltip).anchor(Align2::CENTER_TOP, vec2(0.0, 36.0)).interactable(false).show(ctx, |ui| {
        ui.spacing_mut().item_spacing.y = 8.0;
        for tst in &s.toasts {
            let age = tst.born.elapsed().as_secs_f32();
            let a = (age / 0.2).min(1.0);
            let color = if tst.error { EMBER } else if tst.glyph == "✓" { MINT } else { WARM };
            egui::Frame::new().fill(RAISED2).corner_radius(CornerRadius::same(14)).inner_margin(egui::Margin::symmetric(16, 11))
                .shadow(egui::epaint::Shadow { offset: [0, 6], blur: 14, spread: 0, color: Color32::from_black_alpha(90) })
                .multiply_with_opacity(a).show(ui, |ui| {
                    ui.set_max_width(560.0);
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 10.0;
                        w::text(ui, tst.glyph, t::ui_b(13.0), color);
                        w::wrap(ui, &tst.text, t::ui_m(12.5), TEXT);
                    });
                });
            if a < 1.0 { ctx.request_repaint(); }
        }
    });
}

/// The pending browser/computer request (oldest first), with the agent, the chat and what it wants to do.
pub fn permission(ctx: &egui::Context, s: &mut State) {
    let Some(req) = s.control_requests.first().cloned() else { return };
    let more = s.control_requests.len() - 1;
    let screen = ctx.content_rect();
    egui::Area::new(Id::new("perm-backdrop")).order(egui::Order::Foreground).fixed_pos(screen.min).show(ctx, |ui| {
        let (r, _) = ui.allocate_exact_size(screen.size(), egui::Sense::click());
        ui.painter().rect_filled(r, 0.0, Color32::from_black_alpha(150));
    });
    let thread = s.thread_title(req.thread.as_deref());
    let mut decision = None;
    egui::Area::new(Id::new("perm-card")).order(egui::Order::Foreground).anchor(Align2::CENTER_CENTER, vec2(0.0, -20.0)).show(ctx, |ui| {
        egui::Frame::new().fill(RAISED).corner_radius(CornerRadius::same(18)).inner_margin(egui::Margin::same(22))
            .stroke(egui::Stroke::new(1.0_f32, alpha(AMBER, 0.45)))
            .shadow(egui::epaint::Shadow { offset: [0, 16], blur: 40, spread: 0, color: Color32::from_black_alpha(160) }).show(ui, |ui| {
            ui.set_width(520.0);
            ui.spacing_mut().item_spacing.y = 10.0;
            ui.horizontal(|ui| {
                w::status_dot(ui, AMBER, 7.0, true);
                w::text(ui, format!("{} wants {}", req.agent.clone().unwrap_or_else(|| "An agent".into()), state::ctl_title(req.kind).to_lowercase()), t::ui_b(14.0), TEXT);
                if more > 0 { ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| { w::chip(ui, &format!("+{more} waiting"), AMBER, false); }); }
            });
            w::wrap(ui, state::ctl_detail(req.kind), t::ui(12.0), TEXT2);
            if let Some(tt) = &thread { views::kv(ui, "Chat", tt); }
            if let Some(ws) = &req.workspace { views::kv(ui, "Project", &bridge::tilde(ws)); }
            w::eyebrow(ui, "What it will do");
            views::code_block(ui, Id::new(("perm-code", &req.id)), "", views::cut(&req.what, 6000));
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                // Same order as ControlPermissionView.swift: chat, once, deny … always.
                if w::primary(ui, "Allow for this chat", true).clicked() { decision = Some(ControlDecision::Thread); }
                if w::quiet(ui, "Allow once", TEXT, true).clicked() { decision = Some(ControlDecision::Once); }
                if w::quiet(ui, "Deny", EMBER, true).clicked() { decision = Some(ControlDecision::Deny); }
            });
            let label = format!("Always allow {}", state::ctl_title(req.kind).to_lowercase());
            if w::link(ui, &label, t::ui(11.0), TEXT3).on_hover_text("Never ask again (change it in Settings > Agent tools)").clicked() { decision = Some(ControlDecision::Always); }
        });
    });
    if let Some(d) = decision { s.answer_control(&req, d); }
}

pub fn dialogs(ctx: &egui::Context, s: &mut State) {
    if s.show_new_project {
        let resp = egui::Modal::new(Id::new("new-project")).backdrop_color(Color32::from_black_alpha(120))
            .frame(egui::Frame::new().fill(RAISED).corner_radius(CornerRadius::same(18)).inner_margin(egui::Margin::same(22))).show(ctx, |ui| {
            ui.set_width(440.0);
            ui.spacing_mut().item_spacing.y = 10.0;
            w::text(ui, "New project", t::display(22.0), TEXT);
            w::wrap(ui, format!("A new folder in {}.", bridge::tilde(&s.settings.projects_any().to_string_lossy())), t::ui(12.0), TEXT3);
            let r = w::field(ui, &mut s.new_project_name, "habit-tracker", t::ui(13.0), false, 400.0);
            if s.new_project_name.is_empty() { r.request_focus(); }
            ui.horizontal(|ui| { w::switch(ui, &mut s.new_project_git); w::text(ui, "Initialise git", t::ui(12.0), TEXT2); });
            let enter = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            ui.horizontal(|ui| {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let ok = !s.new_project_name.trim().is_empty();
                    if (w::primary(ui, "Create", ok).clicked() || enter) && ok {
                        let (n, g) = (s.new_project_name.clone(), s.new_project_git);
                        s.new_project_name.clear();
                        s.create_project(&n, g, None);
                    }
                    if w::quiet(ui, "Cancel", TEXT2, true).clicked() { s.show_new_project = false; }
                });
            });
        });
        if resp.should_close() { s.show_new_project = false; }
    }
    if s.show_clone {
        let resp = egui::Modal::new(Id::new("clone")).backdrop_color(Color32::from_black_alpha(120))
            .frame(egui::Frame::new().fill(RAISED).corner_radius(CornerRadius::same(18)).inner_margin(egui::Margin::same(22))).show(ctx, |ui| {
            ui.set_width(460.0);
            ui.spacing_mut().item_spacing.y = 10.0;
            w::text(ui, "Clone from GitHub", t::display(22.0), TEXT);
            w::wrap(ui, format!("owner/repo or a git URL. It is cloned into {}.", bridge::tilde(&s.settings.projects_any().to_string_lossy())), t::ui(12.0), TEXT3);
            let r = w::field(ui, &mut s.clone_spec, "owner/repo", t::mono(12.5), false, 420.0);
            if s.clone_spec.is_empty() { r.request_focus(); }
            let enter = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            ui.horizontal(|ui| {
                if let Some(c) = &s.cloning { w::thinking_orb(ui, 16.0, w::OrbState::Connecting, Some(ACCENT)); w::text(ui, format!("Cloning {c}…"), t::mono(10.5), WARM); }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let ok = !s.clone_spec.trim().is_empty() && s.cloning.is_none();
                    if (w::primary(ui, "Clone", ok).clicked() || enter) && ok { s.clone_repo(); }
                    if w::quiet(ui, "Cancel", TEXT2, true).clicked() { s.show_clone = false; }
                });
            });
        });
        if resp.should_close() && s.cloning.is_none() { s.show_clone = false; }
    }
}
