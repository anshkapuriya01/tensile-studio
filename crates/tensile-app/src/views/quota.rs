//! Usage-limit bars (QuotaBar, QuotaStrip, QuotaStatusChips in ThreadsView.swift/App.swift): Claude Code's 5-hour and
//! weekly windows and Codex's limits from `usage::quotas()`, as compact chips in the status bar, thin bars in the
//! sidebar footer and full cards in Library > Usage.
use crate::bridge;
use crate::state::{LibraryTab, Section, State};
use crate::theme::{self as t, *};
use crate::widgets as w;
use eframe::egui::{self, pos2, vec2, Align2, Color32, CornerRadius, Sense, Ui};
use tensile_core::usage::{CliQuota, QuotaWindow};

pub fn level_color(pct: f64) -> Color32 { if pct >= 90.0 { EMBER } else if pct >= 70.0 { AMBER } else { TEXT2 } }

fn short_family(f: &str) -> String { f.replace(" CLI", "").replace(" Code", "") }

/// "resets in 2 hr." / "resets Mon 09:00".
pub fn reset_label(at: chrono::DateTime<chrono::Utc>) -> String {
    let s = (at - chrono::Utc::now()).num_seconds();
    if s <= 0 { return "resets now".into(); }
    if s < 3600 { return format!("resets in {} min", (s / 60).max(1)); }
    if s < 86_400 { return format!("resets in {} hr {} min", s / 3600, (s % 3600) / 60); }
    format!("resets {}", at.with_timezone(&chrono::Local).format("%a %H:%M"))
}

fn tooltip(q: &CliQuota) -> String {
    let mut lines: Vec<String> = q.windows.iter().map(|w| format!("{}: {:.0}% used{}", w.name, w.used_percent, w.resets_at.map(|r| format!(", {}", reset_label(r))).unwrap_or_default())).collect();
    lines.push(format!("Reported {}", bridge::fmt_relative(q.updated_at)));
    lines.join("\n")
}

/// One window: name, percent, reset time, and the bar (it grows to its value). `cli` disambiguates the
/// spring id: two different CLIs can both report a window called "Weekly", and sharing one spring between them
/// would make it chase both percentages forever, repainting at full speed even once nothing is really changing.
pub fn bar(ui: &mut Ui, cli: &str, win: &QuotaWindow, height: f32, show_reset: bool) {
    let pct = win.used_percent.clamp(0.0, 100.0);
    let color = level_color(pct);
    let width = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(vec2(width, 14.0 + height), Sense::hover());
    let p = ui.painter();
    p.text(pos2(rect.left(), rect.top() + 5.0), Align2::LEFT_CENTER, &win.name, t::mono(8.5), TEXT3);
    let pr = p.text(pos2(rect.right(), rect.top() + 5.0), Align2::RIGHT_CENTER, format!("{:.0}%", pct), t::mono_m(8.5), color);
    if show_reset { if let Some(r) = win.resets_at { p.text(pos2(pr.left() - 8.0, rect.top() + 5.0), Align2::RIGHT_CENTER, reset_label(r), t::mono(8.0), TEXT4); } }
    let track = egui::Rect::from_min_size(pos2(rect.left(), rect.bottom() - height), vec2(width, height));
    let grown = crate::anim::spring_from(ui.ctx(), ui.id().with(("quota-bar", cli, &win.name)), 0.0, pct as f32 / 100.0, crate::anim::SMOOTH);
    crate::shapes::gauge(ui.painter(), track, grown, if pct >= 70.0 { color } else { WARM });
}

/// The installed agent CLIs (one per provider), in picker order.
pub fn installed_clis(s: &State) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = vec![];
    for a in s.available_agents().filter(|a| a.kind == tensile_core::AgentKind::CliAgent && a.provider_id != "custom") {
        if !out.iter().any(|(id, _)| *id == a.provider_id) { out.push((a.provider_id.clone(), a.family.clone())); }
    }
    out
}

/// Right sidebar: the plan limits of every installed agent CLI, asked of the CLIs each time the app opens.
pub fn sidebar_limits(ui: &mut Ui, s: &mut State) {
    let mut clis = installed_clis(s);
    // Before agent discovery finishes, show the CLIs that reported limits.
    if clis.is_empty() { clis = s.quotas.iter().map(|q| (q.id.clone(), q.family.clone())).collect(); }
    egui::Frame::new().fill(SHELL).inner_margin(egui::Margin { left: super::SIDE, right: super::SIDE, top: 8, bottom: 12 }).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.spacing_mut().item_spacing.y = 7.0;
        w::bar(ui, 28.0, |ui| {
            w::label(ui, "Usage limits");
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if s.quotas_loading { w::thinking_orb(ui, 14.0, w::OrbState::Searching, Some(TEXT2)).on_hover_text("Asking the CLIs…"); }
                else if { ui.add_space(-5.0); crate::icons::button(ui, crate::icons::Ic::Refresh, 28.0, false).on_hover_text("Ask the CLIs for their limits now").clicked() } { s.refresh_quotas_live(); }
                if let Some(t) = s.quotas_live_at.filter(|_| !s.quotas_loading) {
                    let m = t.elapsed().as_secs() / 60;
                    w::text(ui, if m == 0 { "just now".to_string() } else { format!("{m} min ago") }, t::mono(8.5), TEXT4);
                }
            });
        });
        if clis.is_empty() { w::wrap(ui, if s.discovering { "Looking for agent CLIs…" } else { "No agent CLIs installed." }, t::ui(10.5), TEXT4); return; }
        let mut silent = vec![];
        for (id, family) in clis {
            let q = s.quotas.iter().find(|q| q.id == id).cloned();
            if q.as_ref().is_none_or(|q| q.windows.is_empty() && q.status.is_none()) { silent.push(short_family(&family)); continue; }
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 7.0;
                let (r, _) = ui.allocate_exact_size(vec2(16.0, 16.0), Sense::hover());
                crate::views::provider_mark(ui.painter(), r, &family);
                w::text(ui, short_family(&family), t::ui_m(11.0), TEXT);
                if let Some(p) = q.as_ref().and_then(|q| q.plan.clone()) { w::text(ui, p, t::mono(8.5), TEXT4); }
                if q.as_ref().is_some_and(|q| q.status.as_deref() == Some("rejected")) {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| { w::text(ui, "limit reached", t::mono_m(8.5), EMBER); });
                }
            });
            if let Some(q) = q {
                for win in &q.windows { bar(ui, &id, win, 4.0, true); }
                if (chrono::Utc::now() - q.updated_at).num_minutes() > 30 {
                    w::text(ui, format!("as of {}", bridge::fmt_relative(q.updated_at)), t::mono(8.0), TEXT4);
                }
            }
            ui.add_space(2.0);
        }
        // One line for all that report nothing, once they have been asked.
        if !silent.is_empty() && !s.quotas_loading { w::wrap(ui, format!("No limits from {}.", silent.join(", ")), t::ui(10.5), TEXT4); }
    });
}

/// Status bar: "Claude 5-hour 42%" per CLI (its fullest window), click opens Library > Usage.
pub fn status_chips(ui: &mut Ui, s: &mut State) {
    let quotas = s.quotas.clone();
    for q in quotas.iter().rev() {
        let Some(win) = q.highest() else { continue };
        // Short in the bar ("Claude 69%"); the window and reset time are in the tooltip.
        let label = format!("{} {:.0}%", short_family(&q.family), win.used_percent);
        if w::link(ui, &label, t::mono(9.5), level_color(win.used_percent)).on_hover_text(tooltip(q)).clicked() {
            s.section = Section::Library;
            s.library_tab = LibraryTab::Usage;
        }
    }
}


/// Library > Usage: a card per CLI with every window, when it resets and when it was reported.
pub fn cards(ui: &mut Ui, s: &State) {
    let quotas = s.quotas.clone();
    if quotas.is_empty() {
        w::wrap(ui, "No limits reported yet. Claude Code reports its 5-hour and weekly limits during a run; Codex after its first session.", t::ui(12.0), TEXT3);
    } else {
        let gap = 12.0;
        let cw = (ui.available_width() - gap) / 2.0;
        for row in quotas.chunks(2) {
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                for q in row {
                    ui.allocate_ui_with_layout(vec2(cw, 10.0), egui::Layout::top_down(egui::Align::Min), |ui| {
                        ui.set_width(cw);
                        egui::Frame::new().fill(RAISED).corner_radius(CornerRadius::same(14)).inner_margin(egui::Margin::same(16)).show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.spacing_mut().item_spacing.y = 10.0;
                            ui.horizontal(|ui| {
                                w::text(ui, &q.family, t::ui_m(13.0), TEXT);
                                if let Some(p) = &q.plan { w::chip(ui, p, TEXT3, false); }
                                if q.status.as_deref() == Some("rejected") { ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| { w::chip(ui, "limit reached", EMBER, false); }); }
                            });
                            for win in &q.windows { bar(ui, &q.id, win, 5.0, true); }
                            w::text(ui, format!("Reported {}", bridge::fmt_relative(q.updated_at)), t::mono(8.5), TEXT4);
                        });
                    });
                }
            });
            ui.add_space(gap);
        }
    }
    let reporting: Vec<&str> = quotas.iter().map(|q| q.id.as_str()).collect();
    let silent: Vec<String> = s.available_agents().filter(|a| a.kind == tensile_core::AgentKind::CliAgent && a.model == "default" && !reporting.contains(&a.provider_id.as_str()))
        .map(|a| a.family.clone()).collect();
    if !silent.is_empty() {
        w::wrap(ui, format!("{} {} report plan limits. Their tokens and cost are measured below.", silent.join(", "), if silent.len() == 1 { "doesn't" } else { "don't" }), t::ui(11.5), TEXT3);
    }
}
