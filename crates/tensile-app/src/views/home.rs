//! Home: the open thread, or the composer for a new one with live threads as lanes underneath (DashboardView.swift).
use crate::bridge;
use crate::state::{DevPhase, LibraryTab, Section, State};
use crate::theme::{self as t, *};
use crate::views::{self, composer, thread};
use crate::widgets as w;
use eframe::egui::{self, vec2, CornerRadius, Ui};
use tensile_core::{FileChangeKind, Run, RunKind};

pub fn show(ui: &mut Ui, s: &mut State) {
    if let Some(th) = s.thread(s.selected_thread.clone().as_deref()) {
        thread::show(ui, s, &th);
        return;
    }
    let h = ui.available_height();
    egui::ScrollArea::vertical().id_salt("home").auto_shrink([false, false]).show(ui, |ui| {
        let live: Vec<Run> = s.runs.iter().filter(|r| r.status.is_active() && r.kind == RunKind::Task).cloned().collect();
        ui.add_space((h * if live.is_empty() { 0.20 } else { 0.07 }).max(36.0));
        w::centered(ui, 760.0, 28.0, |ui| {
            ui.spacing_mut().item_spacing.y = 22.0;
            title(ui, s);
            composer::composer_card(ui, s);
            if live.is_empty() { ui.add_space(14.0); hints(ui, s); } else { lanes(ui, s, &live); }
            ui.add_space(30.0);
        });
    });
}

fn title(ui: &mut Ui, s: &mut State) {
    ui.vertical_centered(|ui| {
        ui.spacing_mut().item_spacing.y = 8.0;
        let name = s.workspace.as_ref().and_then(|w| w.file_name()).map(|x| x.to_string_lossy().to_string()).unwrap_or_else(|| "What should we build?".into());
        w::text(ui, name, t::display(28.0), TEXT);
        if s.workspace.is_some() {
            let gs = s.git_status.clone();
            w::hcenter(ui, egui::Id::new("home-title-line"), |ui| {
                ui.spacing_mut().item_spacing.x = 14.0;
                if let Some(g) = gs.filter(|g| g.is_repo) {
                    let label = if g.files.is_empty() { format!("⌥ {}", g.branch) } else { format!("⌥ {}, {} changed", g.branch, g.files.len()) };
                    if w::link(ui, &label, t::mono(10.5), TEXT3).on_hover_text("Review changes").clicked() { s.section = Section::Changes; }
                }
                dev_server_control(ui, s);
            });
        }
    });
}

/// Run app: start, then the phase, the URL and Stop; the popup shows the server log.
pub fn dev_server_control(ui: &mut Ui, s: &mut State) {
    let Some(ws) = s.workspace.clone() else { return };
    let state = s.dev_state().map(|d| (d.phase.clone(), d.url.clone(), d.title.clone(), d.logs.clone()));
    match state {
        Some((phase, url, title, logs)) if matches!(phase, DevPhase::Installing | DevPhase::Starting | DevPhase::Running) => {
            let (label, color) = match &phase { DevPhase::Installing => ("Installing…", WARM), DevPhase::Starting => ("Starting…", WARM), _ => ("Running", MINT) };
            // Drawn in reading order; reversed when the parent lays out right to left (headers).
            let rtl = ui.layout().prefer_right_to_left();
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                let mut stop = false;
                let mut parts: Vec<u8> = vec![0, 1, 2, 3];
                if rtl { parts.reverse(); }
                for p in parts {
                    match p {
                        0 => { w::status_dot(ui, color, 6.0, phase != DevPhase::Running); }
                        1 => {
                            let r = w::link(ui, &format!("{label}{}", url.as_ref().map(|u| format!("  {u}")).unwrap_or_default()), t::mono(10.5), color).on_hover_text(format!("{title}\nClick for the server log"));
                            egui::Popup::from_toggle_button_response(&r).id(egui::Id::new("devlog")).width(520.0).frame(views::popup_frame())
                                .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
                                    ui.set_width(510.0);
                                    w::eyebrow(ui, &title);
                                    views::mono_block(ui, egui::Id::new("devlog-text"), &logs.join("\n"), 280.0);
                                });
                        }
                        2 => { if let Some(u) = &url { if w::quiet_small(ui, "Open", TEXT, true).clicked() { let _ = open::that(u); } } }
                        _ => { if w::quiet_small(ui, "Stop", EMBER, true).clicked() { stop = true; } }
                    }
                }
                if stop { s.stop_dev_server(); }
            });
        }
        other => {
            let failed = matches!(other.as_ref().map(|o| &o.0), Some(DevPhase::Failed(_)));
            let r = w::quiet_small(ui, "▶ Run app", if failed { AMBER } else { TEXT }, true)
                .on_hover_text(if failed { other.as_ref().and_then(|o| if let DevPhase::Failed(m) = &o.0 { Some(m.clone()) } else { None }).unwrap_or_default() }
                    else { format!("Install, start and open {} on localhost. No model needed.", ws.file_name().unwrap_or_default().to_string_lossy()) });
            if r.clicked() { s.start_dev_server(); }
        }
    }
}

fn hints(ui: &mut Ui, s: &mut State) {
    let items: [(&str, &str, u8); 4] = [
        ("Your words, as typed", "Your message goes to the agent exactly as you wrote it, like a chat.", 0),
        ("Any agent on this Mac", "Claude Code, Codex, OpenCode, local and cloud models.", 1),
        ("Skills and memory", "Agents load the skills they need and learn as they work.", 2),
        ("Run it on localhost", "Run app installs, starts and opens the project. No model needed.", 3),
    ];
    let col_w = (ui.available_width() - 28.0) / 2.0;
    for row in items.chunks(2) {
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 28.0;
            for (title, detail, act) in row {
                ui.allocate_ui_with_layout(vec2(col_w, 50.0), egui::Layout::top_down(egui::Align::Min), |ui| {
                    ui.set_width(col_w);
                    ui.spacing_mut().item_spacing.y = 3.0;
                    let r = w::link(ui, title, t::ui_m(12.5), TEXT2);
                    w::wrap(ui, *detail, t::ui(11.5), TEXT3);
                    if r.clicked() {
                        match act { 0 => s.focus_composer = true, 1 => { s.section = Section::Library; s.library_tab = LibraryTab::Models; }
                            2 => { s.section = Section::Library; s.library_tab = LibraryTab::Skills; } _ => s.start_dev_server() }
                    }
                });
            }
        });
    }
}

fn lanes(ui: &mut Ui, s: &mut State, live: &[Run]) {
    ui.horizontal(|ui| {
        w::eyebrow_c(ui, "Working now", TEXT2);
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let n = s.live_thread_count();
            w::text(ui, format!("{n} thread{}", if n == 1 { "" } else { "s" }), t::mono(9.5), TEXT3);
        });
    });
    for run in live {
        let color = agent_color(&run.agent.family);
        egui::Frame::new().fill(RAISED).corner_radius(CornerRadius::same(16)).inner_margin(egui::Margin::same(14))
            .stroke(egui::Stroke::new(1.0_f32, alpha(color, 0.35))).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 10.0;
            ui.horizontal(|ui| {
                w::activity_orb(ui, run, 34.0);
                ui.add_space(6.0);
                w::text(ui, &run.title, t::ui_b(13.0), TEXT);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if w::icon(ui, "■", 26.0, false).on_hover_text("Stop").clicked() { s.cancel_run(&run.id); }
                    if w::icon(ui, "↗", 26.0, false).on_hover_text("Open thread").clicked() { s.selected_thread = Some(run.thread().to_string()); }
                });
            });
            let tail = lane_tail(run);
            egui::Frame::new().show(ui, |ui| {
                ui.set_min_height(64.0);
                ui.set_max_height(74.0);
                w::wrap(ui, tail, t::mono(9.5), TEXT2);
            });
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 12.0;
                let out = if run.usage.output > 0 { run.usage.output } else { ((run.text.len() + run.thinking.len()) / 4) as i64 };
                for (k, v) in [("in", bridge::fmt_tokens(run.usage.prompt_total())), ("out", bridge::fmt_tokens(out)), ("tools", run.tool_calls.len().to_string()),
                    ("files", run.files.iter().filter(|f| f.kind != FileChangeKind::Read).count().to_string())] {
                    w::text(ui, k, t::mono(8.5), TEXT3);
                    w::text(ui, v, t::mono_m(9.5), TEXT);
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| { w::chip(ui, &bridge::model_label(run), color, false); });
            });
        });
    }
}

fn lane_tail(run: &Run) -> String {
    if let Some(open) = run.tool_calls.iter().rev().find(|c| c.t_end.is_none()) { return format!("{}: {}", open.name, bridge::tool_summary(&open.input)); }
    let src = if run.text.is_empty() { &run.thinking } else { &run.text };
    let lines: Vec<&str> = src.lines().filter(|l| !l.trim().is_empty()).collect();
    if lines.is_empty() {
        return run.events.last().map(|e| format!("{}{}", e.title, e.body.as_ref().map(|b| format!(" · {b}")).unwrap_or_default())).unwrap_or_else(|| format!("Starting {}…", run.agent.family));
    }
    lines[lines.len().saturating_sub(5)..].join("\n")
}
