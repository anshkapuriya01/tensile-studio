//! Home: the open thread, or a new one. A new chat has its message box at the bottom, where replies are written too,
//! and above it what you can go back to: the chats that are working and the latest ones.
use crate::bridge;
use crate::state::{DevPhase, State, ThreadInfo};
use crate::theme::{self as t, *};
use crate::views::{self, composer, thread};
use crate::widgets as w;
use eframe::egui::{self, vec2, CornerRadius, Sense, Ui};
use tensile_core::{FileChangeKind, Run, RunKind};

pub fn show(ui: &mut Ui, s: &mut State) {
    if let Some(th) = s.thread(s.selected_thread.clone().as_deref()) {
        thread::show(ui, s, &th);
        return;
    }
    egui::TopBottomPanel::bottom("home-composer").frame(egui::Frame::new()).show_separator_line(false).show_inside(ui, |ui| {
        w::centered(ui, 860.0, 28.0, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            composer::composer_card(ui, s);
            ui.add_space(18.0);
        });
    });
    egui::ScrollArea::vertical().id_salt("home").auto_shrink([false, false]).stick_to_bottom(true).show(ui, |ui| {
        let live: Vec<Run> = s.runs.iter().filter(|r| r.status.is_active() && r.kind == RunKind::Task).cloned().collect();
        let recent: Vec<ThreadInfo> = if s.workspace.is_some() { s.threads().into_iter().filter(|t| !t.live).take(6).collect() } else { vec![] };
        // Sits on the message box, by the height it had last frame.
        let id = egui::Id::new("home-height");
        let tall: f32 = ui.data(|d| d.get_temp(id)).unwrap_or(200.0);
        ui.add_space((ui.clip_rect().height() - tall - 28.0).max(28.0));
        let from = ui.cursor().top();
        w::centered(ui, 860.0, 28.0, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            title(ui, s);
            if !live.is_empty() { ui.add_space(20.0); ui.spacing_mut().item_spacing.y = 14.0; lanes(ui, s, &live); }
            if !recent.is_empty() { ui.add_space(20.0); ui.spacing_mut().item_spacing.y = 2.0; recents(ui, s, &recent); }
        });
        ui.add_space(18.0);
        let now = ui.min_rect().bottom() - from;
        if (now - tall).abs() > 0.5 { ui.data_mut(|d| d.insert_temp(id, now)); ui.ctx().request_repaint(); }
    });
}

/// What the screen asks, naming the project; a dev server that is up stands at its end.
fn title(ui: &mut Ui, s: &mut State) {
    let name = s.workspace.as_ref().and_then(|w| w.file_name()).map(|x| x.to_string_lossy().to_string());
    let ask = name.map_or("What should we build?".to_string(), |n| format!("What's next for {n}?"));
    let size = (ui.available_width() / 22.0).clamp(24.0, 34.0);
    w::wrap(ui, ask, t::display(size), TEXT);
    if s.dev_state().is_some() { ui.add_space(8.0); ui.horizontal(|ui| dev_server_control(ui, s)); }
}

/// The latest chats as plain lines: the name, then what it is doing and when.
fn recents(ui: &mut Ui, s: &mut State, list: &[ThreadInfo]) {
    for th in list {
        let (Some(root), Some(last)) = (th.runs.first().and_then(|i| s.runs.get(*i)), th.runs.last().and_then(|i| s.runs.get(*i))) else { continue };
        let (name, when) = (root.title.clone(), format!("{}, {}", s.chat_state(th), bridge::fmt_relative(last.started_at)));
        let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 34.0), Sense::click());
        let p = ui.painter();
        // The highlight reaches past the text, so the names stand under the title and over the message box's edge.
        if resp.hovered() || resp.has_focus() { p.rect_filled(rect.expand2(egui::vec2(super::ROW_PAD as f32, 0.0)), CornerRadius::same(8), RAISED); ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand); }
        let right = w::galley(ui, &when, t::ui(11.0), if th.pending.is_some() { AMBER } else { TEXT3 }, 0.0);
        let mut job = w::job(&name, t::ui(13.5), TEXT, 0.0);
        job.wrap.max_width = (rect.width() - right.size().x - 16.0).max(40.0);
        job.wrap.max_rows = 1;
        job.wrap.break_anywhere = true;
        let left = ui.fonts_mut(|f| f.layout_job(job));
        p.galley(egui::pos2(rect.left(), rect.center().y - left.size().y / 2.0), left, TEXT);
        p.galley(egui::pos2(rect.right() - right.size().x, rect.center().y - right.size().y / 2.0), right, TEXT3);
        if resp.clicked() { s.selected_thread = Some(th.id.clone()); s.correction = None; }
    }
}

/// A dev server that is up: its phase, the URL and Stop; the popup shows the server log. Nothing when there is none.
pub fn dev_server_control(ui: &mut Ui, s: &mut State) {
    let Some((phase, url, title, logs)) = s.dev_state().map(|d| (d.phase.clone(), d.url.clone(), d.title.clone(), d.logs.clone())) else { return };
    if !matches!(phase, DevPhase::Installing | DevPhase::Starting | DevPhase::Running) { return; }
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
                            w::label(ui, &title);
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

fn lanes(ui: &mut Ui, s: &mut State, live: &[Run]) {
    ui.horizontal(|ui| {
        w::text(ui, "Working now", t::ui_m(11.5), TEXT2);
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let n = s.live_thread_count();
            w::text(ui, format!("{n} thread{}", if n == 1 { "" } else { "s" }), t::mono(9.5), TEXT3);
        });
    });
    for run in live {
        let color = agent_color(&run.agent.family);
        egui::Frame::new().fill(RAISED).corner_radius(CornerRadius::same(16)).inner_margin(egui::Margin::same(14)).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 10.0;
            ui.horizontal(|ui| {
                w::activity_orb(ui, run, 34.0);
                ui.add_space(6.0);
                w::text(ui, &run.title, t::ui_b(13.0), TEXT);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if w::icon(ui, "■", 32.0, false).on_hover_text("Stop").clicked() { s.cancel_run(&run.id); }
                    if w::icon(ui, "↗", 32.0, false).on_hover_text("Open thread").clicked() { s.selected_thread = Some(run.thread().to_string()); }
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
        return run.events.last().map(|e| format!("{}{}", e.title, e.body.as_ref().map(|b| format!(", {b}")).unwrap_or_default())).unwrap_or_else(|| format!("Starting {}…", run.agent.family));
    }
    lines[lines.len().saturating_sub(5)..].join("\n")
}
