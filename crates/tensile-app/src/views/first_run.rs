//! First-run setup (FirstRunSheet in RuntimesView.swift, extended): what Tensile found on this Mac, install offers
//! for agent CLIs and local model apps through the Tools install flow, the default agent, the permission mode and
//! the Browser/Computer policy. Shown while `settings.first_run_done` is false; Settings reopens it.
use crate::state::{self, State, TOOLS};
use crate::theme::{self as t, *};
use crate::views;
use crate::widgets as w;
use eframe::egui::{self, vec2, Color32, CornerRadius, Id, Ui};
use tensile_core::permissions::ControlPolicy;
use tensile_core::{AgentKind, PermissionMode};

fn block(ui: &mut Ui, title: &str, add: impl FnOnce(&mut Ui)) {
    w::eyebrow(ui, title);
    egui::Frame::new().fill(RAISED).corner_radius(CornerRadius::same(14)).inner_margin(egui::Margin::same(14)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.spacing_mut().item_spacing.y = 8.0;
        add(ui);
    });
}

pub fn show(ctx: &egui::Context, s: &mut State) {
    if !s.ov.first_run { return; }
    if s.tool_installed.is_empty() && !ctx.data(|d| d.get_temp::<bool>(Id::new("first-run-tools")).unwrap_or(false)) {
        ctx.data_mut(|d| d.insert_temp(Id::new("first-run-tools"), true));
        s.refresh_tools();
    }
    if s.policies.is_empty() { s.load_policies(); }
    let mut finish = false;
    egui::Modal::new(Id::new("first-run")).backdrop_color(Color32::from_black_alpha(140))
        .frame(egui::Frame::new().fill(BASE).corner_radius(CornerRadius::same(18))).show(ctx, |ui| {
        ui.set_width(660.0);
        egui::Frame::new().inner_margin(egui::Margin { left: 28, right: 28, top: 26, bottom: 14 }).show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 16.0;
                w::logomark(ui, 50.0);
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 6.0;
                    w::eyebrow_c(ui, "Welcome to Tensile Studio", ACCENT);
                    w::text(ui, "Set up your agents", t::display(24.0), TEXT);
                });
            });
            ui.add_space(10.0);
            w::wrap(ui, "Tensile drives the coding agents and models already on this Mac. Pick what runs your chats and how much it may do on its own. Installs run in the background and show their log; nothing large is downloaded without asking.", t::ui(12.5), TEXT2);
        });
        egui::ScrollArea::vertical().id_salt("first-run-scroll").max_height(470.0).auto_shrink([false, true]).show(ui, |ui| {
            egui::Frame::new().inner_margin(egui::Margin { left: 28, right: 28, top: 4, bottom: 8 }).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.spacing_mut().item_spacing.y = 10.0;
                block(ui, "Found on this Mac", |ui| found(ui, s));
                block(ui, "Install", |ui| installs(ui, s));
                block(ui, "Default agent", |ui| {
                    ui.horizontal(|ui| {
                        w::wrap(ui, "Runs new chats unless you pick another in the composer. With none set, Tensile suggests one per prompt.", t::ui(11.5), TEXT3);
                    });
                    let cur = s.settings.default_agent_id.clone();
                    ui.horizontal(|ui| {
                        if let Some(a) = views::agent_menu(ui, s, Id::new("first-run-agent"), cur.as_deref(), "Choose agent") { s.settings.default_agent_id = Some(a.id); }
                        if cur.is_some() && w::link(ui, "Clear", t::ui(11.0), TEXT3).clicked() { s.settings.default_agent_id = None; }
                    });
                });
                block(ui, "Permission", |ui| {
                    let mut idx = PermissionMode::ALL.iter().position(|m| *m == s.settings.permission).unwrap_or(1);
                    let names: Vec<String> = PermissionMode::ALL.iter().map(|m| m.title().to_string()).collect();
                    if w::segment(ui, &names, &mut idx, &[]) { s.settings.permission = PermissionMode::ALL[idx]; }
                    w::wrap(ui, s.settings.permission.explanation(), t::ui(11.5), if s.settings.permission == PermissionMode::FullAuto { AMBER } else { TEXT3 });
                });
                block(ui, "Browser and computer control", |ui| {
                    w::wrap(ui, "When an agent wants to open a real browser window or control this Mac:", t::ui(11.5), TEXT3);
                    for (k, p) in s.policies.clone() {
                        ui.horizontal(|ui| {
                            w::text(ui, state::ctl_title(k), t::ui_m(12.5), TEXT);
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                let opts = [ControlPolicy::Ask, ControlPolicy::Allow, ControlPolicy::Deny];
                                let mut idx = opts.iter().position(|x| *x == p).unwrap_or(0);
                                let names: Vec<String> = opts.iter().map(|o| state::policy_title(*o)).collect();
                                if w::segment(ui, &names, &mut idx, &[]) { s.set_policy(k, opts[idx]); }
                            });
                        });
                    }
                });
            });
        });
        w::hairline(ui);
        egui::Frame::new().inner_margin(egui::Margin::symmetric(28, 14)).show(ui, |ui| {
            ui.horizontal(|ui| {
                if w::quiet(ui, "Not now", TEXT2, true).on_hover_text("Reopen it any time from Settings").clicked() { finish = true; }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if w::primary(ui, "Finish", true).clicked() { finish = true; }
                    if s.discovering { w::text(ui, "looking for agents…", t::mono(9.5), TEXT3); w::thinking_orb(ui, 16.0, w::OrbState::Searching, Some(ACCENT)); }
                });
            });
        });
    });
    if finish {
        s.settings.first_run_done = true;
        s.ov.first_run = false;
    }
}

fn found(ui: &mut Ui, s: &mut State) {
    if s.agents.is_empty() {
        ui.horizontal(|ui| {
            if s.discovering { w::thinking_orb(ui, 20.0, w::OrbState::Searching, Some(ACCENT)); }
            w::text(ui, if s.discovering { "Looking for agent CLIs, local models and cloud keys…" } else { "Nothing found yet. Install an agent below or add a cloud key in Settings." }, t::ui(12.0), TEXT3);
        });
        return;
    }
    for kind in AgentKind::ALL {
        let list: Vec<_> = s.available_agents().filter(|a| a.kind == kind).cloned().collect();
        ui.horizontal_top(|ui| {
            let (rw, _) = ui.allocate_exact_size(vec2(120.0, 18.0), egui::Sense::hover());
            ui.painter().text(rw.left_center(), egui::Align2::LEFT_CENTER, kind.title(), t::ui_m(11.5), TEXT2);
            ui.allocate_ui_with_layout(vec2(ui.available_width(), 18.0), egui::Layout::left_to_right(egui::Align::Center).with_main_wrap(true), |ui| {
                ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
                if list.is_empty() { w::text(ui, "none", t::ui(11.0), TEXT4); }
                for a in list.iter().take(10) { w::chip(ui, &a.short_name(), agent_color(&a.family), false); }
                if list.len() > 10 { w::text(ui, format!("+{} more", list.len() - 10), t::ui(11.0), TEXT3); }
            });
        });
    }
    if let Some(a) = s.fallback_agent() { w::text(ui, format!("Ready to use: {}", a.short_name()), t::ui(11.5), MINT); }
}

fn installs(ui: &mut Ui, s: &mut State) {
    let mut any = false;
    for (i, tool) in TOOLS.iter().enumerate().filter(|(_, t)| t.group != "Helpers" || t.id == "node") {
        let installed = s.tool_installed.get(tool.id).cloned();
        let busy = s.tool_busy.contains(tool.id);
        any = true;
        ui.horizontal(|ui| {
            w::agent_glyph(ui, tool.name, 26.0);
            ui.allocate_ui_with_layout(vec2(ui.available_width() - 130.0, 10.0), egui::Layout::top_down(egui::Align::Min), |ui| {
                ui.spacing_mut().item_spacing.y = 2.0;
                w::text(ui, tool.name, t::ui_b(12.5), TEXT);
                w::clamp(ui, tool.blurb, t::ui(11.0), TEXT3, 1);
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                match (&installed, busy) {
                    (_, true) => { w::text(ui, "Installing…", t::mono(9.5), WARM); w::thinking_orb(ui, 20.0, w::OrbState::Working, Some(ACCENT)); }
                    (Some(Some(_)), _) => { w::chip(ui, "installed", MINT, false); }
                    (Some(None), _) => { if w::quiet_small(ui, "Install", TEXT, true).on_hover_text(format!("$ {}", tool.install.join(" "))).clicked() { s.install_tool(i); } }
                    (None, _) => { w::spinner(ui, 10.0); }
                }
            });
        });
        if let Some(log) = s.tool_logs.get(tool.id).filter(|l| busy && !l.is_empty()) {
            views::mono_block(ui, Id::new(("fr-log", tool.id)), &log[log.len().saturating_sub(40)..].join("\n"), 90.0);
        }
    }
    if !any { w::text(ui, "Everything is installed.", t::ui(12.0), MINT); }
}
