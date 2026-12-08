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

/// One window: name, percent, reset time, and the bar.
pub fn bar(ui: &mut Ui, win: &QuotaWindow, height: f32, show_reset: bool) {
    let pct = win.used_percent.clamp(0.0, 100.0);
    let color = level_color(pct);
    let width = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(vec2(width, 14.0 + height), Sense::hover());
    let p = ui.painter();
    p.text(pos2(rect.left(), rect.top() + 5.0), Align2::LEFT_CENTER, &win.name, t::mono(8.5), TEXT3);
    let pr = p.text(pos2(rect.right(), rect.top() + 5.0), Align2::RIGHT_CENTER, format!("{:.0}%", pct), t::mono_m(8.5), color);
    if show_reset { if let Some(r) = win.resets_at { p.text(pos2(pr.left() - 8.0, rect.top() + 5.0), Align2::RIGHT_CENTER, reset_label(r), t::mono(8.0), TEXT4); } }
    let track = egui::Rect::from_min_size(pos2(rect.left(), rect.bottom() - height), vec2(width, height));
    p.rect_filled(track, CornerRadius::same((height / 2.0) as u8), RAISED2);
    let fill = egui::Rect::from_min_size(track.min, vec2((width * pct as f32 / 100.0).max(2.0), height));
    p.rect_filled(fill, CornerRadius::same((height / 2.0) as u8), color);
}

/// Status bar: "Claude 5-hour 42%" per CLI (its fullest window), click opens Library > Usage.
pub fn status_chips(ui: &mut Ui, s: &mut State) {
    let quotas = s.quotas.clone();
    for q in quotas.iter().rev() {
        let Some(win) = q.highest() else { continue };
        let label = format!("{} {} {:.0}%", short_family(&q.family), win.name.to_lowercase(), win.used_percent);
        if w::link(ui, &label, t::mono(9.5), level_color(win.used_percent)).on_hover_text(tooltip(q)).clicked() {
            s.section = Section::Library;
            s.library_tab = LibraryTab::Usage;
        }
    }
}

/// Sidebar footer: each CLI with a thin bar per window.
pub fn sidebar_strip(ui: &mut Ui, s: &mut State) {
    if s.quotas.is_empty() { return; }
    let quotas = s.quotas.clone();
    let resp = ui.scope(|ui| {
        ui.spacing_mut().item_spacing.y = 4.0;
        for q in &quotas {
            ui.horizontal(|ui| {
                w::text(ui, &q.family, t::mono_m(9.0), TEXT2);
                if q.status.as_deref() == Some("rejected") { ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| { w::text(ui, "limit reached", t::mono(8.5), EMBER); }); }
            });
            for win in &q.windows { bar(ui, win, 3.0, false); }
            ui.add_space(4.0);
        }
    }).response.interact(Sense::click());
    if resp.hovered() { ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand); }
    if resp.on_hover_text("Plan limits reported by the agent CLIs. Open Library > Usage for details.").clicked() {
        s.section = Section::Library;
        s.library_tab = LibraryTab::Usage;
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
                            for win in &q.windows { bar(ui, win, 5.0, true); }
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
