//! The one sidebar: logo, New chat, sections, every chat of the open project with its agent and live status,
//! and Settings / explorer toggle at the bottom (Sidebar.swift).
use crate::bridge;
use crate::state::{Section, State, ThreadInfo};
use crate::theme::{self as t, *};
use crate::widgets as w;
use eframe::egui::{self, pos2, vec2, Align2, CornerRadius, Sense, Ui};
use tensile_core::RunStatus;

pub fn show(ui: &mut Ui, s: &mut State) {
    let threads = if s.workspace.is_some() { s.threads() } else { vec![] };
    w::drag_strip(ui, 30.0);
    egui::Frame::new().inner_margin(egui::Margin { left: 10, right: 16, top: 0, bottom: 14 }).show(ui, |ui| {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 9.0;
            w::logomark(ui, 44.0);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let live = s.live_runs();
                if live > 0 { w::thinking_orb(ui, 18.0, w::OrbState::Working, Some(ACCENT)).on_hover_text(format!("{live} agent run(s) in progress")); }
            });
        });
    });

    egui::Frame::new().inner_margin(egui::Margin { left: 10, right: 10, top: 0, bottom: 10 }).show(ui, |ui| {
        let active = s.section == Section::Home && s.selected_thread.is_none();
        let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 32.0), Sense::click());
        ui.painter().rect_filled(rect, soft(32.0, 10.0), if active || resp.hovered() { LIFT } else { RAISED2 });
        ui.painter().text(pos2(rect.left() + 12.0, rect.center().y), Align2::LEFT_CENTER, "✏", t::ui(12.0), TEXT);
        ui.painter().text(pos2(rect.left() + 30.0, rect.center().y), Align2::LEFT_CENTER, "New chat", t::ui_m(12.5), TEXT);
        ui.painter().text(pos2(rect.right() - 11.0, rect.center().y), Align2::RIGHT_CENTER, "⌘T", t::mono(9.5), TEXT4);
        if resp.hovered() { ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand); }
        if resp.clicked() { s.new_chat(); }
        ui.add_space(8.0);
        ui.spacing_mut().item_spacing.y = 1.0;
        for sec in [Section::Changes, Section::Pulls, Section::Runs, Section::Library, Section::Cloud] { nav_row(ui, s, sec); }
    });
    w::hairline(ui);

    egui::Frame::new().inner_margin(egui::Margin { left: 18, right: 18, top: 12, bottom: 6 }).show(ui, |ui| {
        ui.horizontal(|ui| {
            w::text(ui, "Chats", t::ui_m(11.0), TEXT3);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let live = threads.iter().filter(|t| t.live).count();
                if !threads.is_empty() {
                    if live == 0 { w::text(ui, threads.len().to_string(), t::mono(9.5), TEXT4); } else { w::text(ui, format!("{live} running"), t::mono(9.5), WARM); }
                }
            });
        });
    });

    // Footer first (a bottom panel inside the sidebar) so the chat list fills what is left.
    egui::TopBottomPanel::bottom("sidebar-footer").frame(egui::Frame::new().fill(SHELL)).show_separator_line(true).show_inside(ui, |ui| {
        if s.upd.visible() {
            egui::Frame::new().inner_margin(egui::Margin { left: 10, right: 10, top: 10, bottom: 0 }).show(ui, |ui| crate::views::update::sidebar_card(ui, s));
        }
        if !s.outdated_clis().is_empty() {
            egui::Frame::new().inner_margin(egui::Margin { left: 10, right: 10, top: 10, bottom: 0 }).show(ui, |ui| cli_updates_card(ui, s));
        }
        egui::Frame::new().inner_margin(egui::Margin { left: 10, right: 10, top: 8, bottom: 0 }).show(ui, |ui| tools_row(ui, s));
        if !s.quotas.is_empty() {
            egui::Frame::new().inner_margin(egui::Margin { left: 14, right: 14, top: 10, bottom: 0 }).show(ui, |ui| crate::views::quota::sidebar_strip(ui, s));
        }
        egui::Frame::new().inner_margin(egui::Margin::symmetric(10, 8)).show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                if w::icon(ui, "⚙", 30.0, s.section == Section::Settings).on_hover_text("Settings  ⌘,").clicked() { s.section = Section::Settings; }
                if w::icon(ui, "⟳", 30.0, false).on_hover_text("Refresh agents  ⌘⇧R").clicked() { s.refresh_agents(); }
                if w::icon(ui, "?", 30.0, s.ov.guide).on_hover_text("How Tensile works  ⌘/").clicked() { s.ov.guide = true; }
                if w::icon(ui, "⌘", 30.0, s.ov.palette).on_hover_text("Command palette  ⌘K").clicked() { crate::views::palette::toggle(s); }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if s.workspace.is_some() {
                        if w::icon(ui, "▥", 30.0, s.show_explorer).on_hover_text("Files  ⌘B").clicked() { s.show_explorer = !s.show_explorer; }
                    }
                });
            });
        });
        // Last line of the sidebar: who this Mac is signed in as.
        w::hairline(ui);
        egui::Frame::new().inner_margin(egui::Margin { left: 10, right: 10, top: 6, bottom: 8 }).show(ui, |ui| account_row(ui, s));
    });
    {
        if s.workspace.is_none() {
            egui::Frame::new().inner_margin(egui::Margin::symmetric(18, 0)).show(ui, |ui| {
                w::wrap(ui, "Open a project to start chatting with an agent in it.", t::ui(11.5), TEXT3);
                ui.add_space(8.0);
                if w::quiet(ui, "Open folder…", TEXT, true).clicked() { s.choose_workspace(); }
                let recents: Vec<String> = s.settings.recent_workspaces.iter().filter(|p| std::path::Path::new(p).is_dir()).take(6).cloned().collect();
                if !recents.is_empty() {
                    ui.add_space(14.0);
                    w::text(ui, "Recent", t::ui_m(11.0), TEXT3);
                    ui.add_space(4.0);
                    for p in recents {
                        let name = std::path::Path::new(&p).file_name().map(|x| x.to_string_lossy().to_string()).unwrap_or(p.clone());
                        if w::link(ui, &format!("◷  {name}"), t::ui(12.0), TEXT2).on_hover_text(bridge::tilde(&p)).clicked() { let p: std::path::PathBuf = p.into(); s.later(move |s| s.open_workspace(p)); }
                    }
                }
            });
        } else if threads.is_empty() {
            egui::Frame::new().inner_margin(egui::Margin::symmetric(18, 0)).show(ui, |ui| { w::text(ui, "No chats in this project yet.", t::ui(11.5), TEXT3); });
        } else {
            egui::ScrollArea::vertical().id_salt("threads").auto_shrink([false, false]).show(ui, |ui| {
                egui::Frame::new().inner_margin(egui::Margin { left: 8, right: 8, top: 0, bottom: 8 }).show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 2.0;
                    for th in &threads { thread_row(ui, s, th); }
                });
            });
        }
    }
}

/// Agent CLIs with a newer release (checked at launch and every six hours), each with its own Update button. An old
/// CLI is the usual reason its model list is out of date.
fn cli_updates_card(ui: &mut Ui, s: &mut State) {
    let list = s.outdated_clis();
    egui::Frame::new().fill(RAISED2).corner_radius(CornerRadius::same(12)).inner_margin(egui::Margin { left: 12, right: 8, top: 9, bottom: 9 }).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.spacing_mut().item_spacing.y = 5.0;
        w::text(ui, if list.len() == 1 { "CLI update available".to_string() } else { format!("{} CLI updates available", list.len()) }, t::ui_m(11.5), TEXT);
        for (i, have, new) in list {
            let tool = &crate::state::TOOLS[i];
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 1.0;
                    w::text(ui, tool.name, t::ui(11.0), TEXT2);
                    w::text(ui, format!("{have} → {new}"), t::mono(8.5), TEXT4);
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if s.tool_busy.contains(tool.id) { w::text(ui, "Updating…", t::mono(9.0), WARM); }
                    else if w::quiet_small(ui, "Update", TEXT, true).on_hover_text(format!("Update {} to {new}. The log is in Library > Tools.", tool.name)).clicked() { s.update_tool(i); }
                });
            });
        }
    });
}

/// Tensile Cloud's relay state while remote access is on; opens Cloud connect.
/// Kept for the command palette and the snapshot driver; the sidebar shows the account row instead.
#[allow(dead_code)]
fn cloud_row(ui: &mut Ui, s: &mut State) {
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 26.0), Sense::click());
    let p = ui.painter();
    if resp.hovered() { p.rect_filled(rect, soft(26.0, 10.0), RAISED); }
    let (line, kind) = crate::cloud::status_line(s);
    let c = match kind { crate::cloud::egui_color::Kind::Good => MINT, crate::cloud::egui_color::Kind::Warn => AMBER, crate::cloud::egui_color::Kind::Bad => EMBER, _ => TEXT4 };
    let pulse = if s.cloud.online() { 0.75 + 0.25 * (ui.input(|i| i.time) as f32 * 2.0).sin() } else { 1.0 };
    p.circle_filled(pos2(rect.left() + 18.0, rect.center().y), 3.5, c.gamma_multiply(pulse));
    p.text(pos2(rect.left() + 34.0, rect.center().y), Align2::LEFT_CENTER, "Tensile Cloud", t::ui(11.5), TEXT2);
    p.text(pos2(rect.right() - 10.0, rect.center().y), Align2::RIGHT_CENTER, if s.cloud.online() { "online" } else { "offline" }, t::mono(9.0), TEXT4);
    if s.cloud.online() { ui.ctx().request_repaint_after(std::time::Duration::from_millis(60)); }
    if resp.hovered() { ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand); }
    if resp.on_hover_text(line).clicked() {
        s.section = Section::Settings;
        ui.ctx().data_mut(|d| d.insert_temp(egui::Id::new("snapshot-scroll-to"), "cloud".to_string()));
    }
}

/// "Tools installer": opens Library > Tools (agent CLIs, local model apps, MarkItDown, Ponytail) with what each costs.
fn tools_row(ui: &mut Ui, s: &mut State) {
    let active = s.section == Section::Library && s.library_tab == crate::state::LibraryTab::Tools;
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 30.0), Sense::click());
    let p = ui.painter();
    p.rect_filled(rect, soft(30.0, 10.0), if active { RAISED2 } else if resp.hovered() { RAISED } else { SHELL });
    p.text(pos2(rect.left() + 18.0, rect.center().y), Align2::CENTER_CENTER, "⊕", t::ui(12.5), if active { TEXT } else { TEXT2 });
    p.text(pos2(rect.left() + 34.0, rect.center().y), Align2::LEFT_CENTER, "Tools installer", if active { t::ui_m(12.5) } else { t::ui(12.5) }, if active { TEXT } else { TEXT2 });
    let missing = crate::state::TOOLS.iter().filter(|t| matches!(s.tool_installed.get(t.id), Some(None))).count();
    if missing > 0 { p.text(pos2(rect.right() - 10.0, rect.center().y), Align2::RIGHT_CENTER, format!("{missing} to install"), t::mono(9.0), TEXT4); }
    if resp.hovered() { ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand); }
    if resp.on_hover_text("Install agent CLIs, local model apps, MarkItDown and Ponytail. Shows which are free, open source or need a paid plan.").clicked() {
        s.section = Section::Library;
        s.library_tab = crate::state::LibraryTab::Tools;
        s.refresh_tools();
    }
}

fn nav_row(ui: &mut Ui, s: &mut State, sec: Section) {
    let active = s.section == sec;
    let disabled = sec.needs_project() && s.workspace.is_none();
    let badge = match sec { Section::Changes => s.git_status.as_ref().map(|g| g.files.len()).unwrap_or(0), Section::Runs => s.live_runs(), _ => 0 };
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 28.0), Sense::click());
    let p = ui.painter();
    if active { p.rect_filled(rect, soft(28.0, 10.0), RAISED2); } else if resp.hovered() { p.rect_filled(rect, soft(28.0, 10.0), RAISED); }
    let fg = if disabled { TEXT4 } else if active { TEXT } else { TEXT2 };
    p.text(pos2(rect.left() + 18.0, rect.center().y), Align2::CENTER_CENTER, sec.glyph(), t::ui(12.0), fg);
    p.text(pos2(rect.left() + 34.0, rect.center().y), Align2::LEFT_CENTER, sec.title(), if active { t::ui_m(12.5) } else { t::ui(12.5) }, fg);
    if badge > 0 { p.text(pos2(rect.right() - 10.0, rect.center().y), Align2::RIGHT_CENTER, if badge > 99 { "99+".to_string() } else { badge.to_string() }, t::mono_m(9.0), TEXT3); }
    if resp.hovered() { ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand); }
    if resp.on_hover_text(format!("{}  {}", sec.title(), sec.shortcut())).clicked() {
        if sec == Section::Cloud && s.section != Section::Cloud { s.cloud_refresh(); }
        s.section = sec;
    }
}

/// The signed-in GitHub account, at the very bottom of the sidebar. Opens Cloud connect.
/// When this Mac is not linked yet it invites you to link it instead.
fn account_row(ui: &mut Ui, s: &mut State) {
    let account = s.cloud.account.clone();
    let h = 36.0;
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), h), Sense::click());
    let active = s.section == Section::Cloud;
    let p = ui.painter().clone();
    if active || resp.hovered() { p.rect_filled(rect, soft(h, 10.0), if active { RAISED2 } else { RAISED }); }
    let av = egui::Rect::from_min_size(pos2(rect.left() + 6.0, rect.center().y - 11.0), vec2(22.0, 22.0));
    match &account {
        Some(acc) => {
            // Avatars are not fetched (no image loader, no extra request): the login's initial on a warm tile.
            let initial = acc.user.login.chars().next().map(|c| c.to_uppercase().to_string()).unwrap_or_else(|| "?".into());
            p.rect_filled(av, soft(22.0, 26.0), mix(BASE, WARM, 0.18));
            p.text(av.center(), Align2::CENTER_CENTER, initial, t::ui_b(10.0), WARM);
            let name = acc.user.name.clone().filter(|n| !n.trim().is_empty()).unwrap_or_else(|| acc.user.login.clone());
            p.text(pos2(av.right() + 9.0, rect.center().y - 6.0), Align2::LEFT_CENTER, name, t::ui_m(11.5), TEXT);
            p.text(pos2(av.right() + 9.0, rect.center().y + 7.0), Align2::LEFT_CENTER, format!("@{}", acc.user.login), t::mono(9.0), TEXT4);
            let (c, _) = { let (_, k) = crate::cloud::status_line(s); (match k { crate::cloud::egui_color::Kind::Good => MINT, crate::cloud::egui_color::Kind::Warn => AMBER, crate::cloud::egui_color::Kind::Bad => EMBER, _ => TEXT4 }, ()) };
            p.circle_filled(pos2(rect.right() - 12.0, rect.center().y), 3.5, c);
        }
        None => {
            p.rect_filled(av, soft(22.0, 26.0), RAISED2);
            p.text(av.center(), Align2::CENTER_CENTER, "◎", t::ui(11.0), TEXT3);
            p.text(pos2(av.right() + 9.0, rect.center().y - 6.0), Align2::LEFT_CENTER, "Not signed in", t::ui_m(11.5), TEXT2);
            p.text(pos2(av.right() + 9.0, rect.center().y + 7.0), Align2::LEFT_CENTER, "Link this Mac to Tensile Cloud", t::mono(9.0), TEXT4);
        }
    }
    if resp.hovered() { ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand); }
    let hover = match &account {
        Some(acc) => format!("Signed in to Tensile Cloud as @{} · this Mac is \u{201c}{}\u{201d}", acc.user.login, acc.host.name),
        None => "Sign in with GitHub on the website and link this Mac".to_string(),
    };
    if resp.on_hover_text(hover).clicked() {
        if s.section != Section::Cloud { s.cloud_refresh(); }
        s.section = Section::Cloud;
    }
}

fn thread_row(ui: &mut Ui, s: &mut State, th: &ThreadInfo) {
    let (Some(root), Some(last)) = (th.runs.first().and_then(|i| s.runs.get(*i)).cloned(), th.runs.last().and_then(|i| s.runs.get(*i)).cloned()) else { return };
    let selected = s.section == Section::Home && s.selected_thread.as_deref() == Some(th.id.as_str());
    let width = ui.available_width();
    let title_g = ui.fonts_mut(|f| {
        let mut job = w::job(&root.title, t::ui_m(12.5), TEXT, 0.0);
        job.wrap.max_width = width - 52.0;
        job.wrap.max_rows = 2;
        f.layout_job(job)
    });
    let h = 20.0 + title_g.size().y + 30.0;
    let (rect, resp) = ui.allocate_exact_size(vec2(width, h), Sense::click());
    let p = ui.painter().clone();
    if selected { p.rect_filled(rect, soft(h, 10.0), RAISED2); } else if resp.hovered() { p.rect_filled(rect, soft(h, 10.0), RAISED); }
    let c = agent_color(&last.agent.family);
    let gr = egui::Rect::from_min_size(pos2(rect.left() + 10.0, rect.top() + 10.0), vec2(22.0, 22.0));
    if th.live {
        let live_run = th.runs.iter().rev().filter_map(|i| s.runs.get(*i)).find(|r| r.status.is_active()).unwrap_or(&last);
        let state = crate::bridge::g("orbs::OrbState::for_run", || w::OrbState::for_run(live_run)).unwrap_or(w::OrbState::Working);
        w::paint_orb(ui, gr, state, Some(c));
    } else {
        p.rect_filled(gr, soft(22.0, 26.0), mix(BASE, c, 0.16));
        let letters: String = last.agent.family.split(' ').filter(|w| !w.is_empty()).take(2).filter_map(|w| w.chars().next()).collect::<String>().to_uppercase();
        p.text(gr.center(), Align2::CENTER_CENTER, letters, t::ui_b(8.5), c);
    }
    let x = gr.right() + 10.0;
    let mut y = rect.top() + 9.0;
    let th_h = title_g.size().y;
    p.galley(pos2(x, y), title_g, TEXT);
    y += th_h + 4.0;
    p.text(pos2(x, y), Align2::LEFT_TOP, bridge::model_label(&last), t::mono(8.5), c);
    y += 15.0;
    let compacting = tensile_core::compaction::is_compaction(&last);
    let (status, sc) = if th.live { (if compacting { "Compacting" } else { "Working" }, WARM) } else if th.pending.is_some() { ("Needs your input", AMBER) }
        else if compacting && last.status == RunStatus::Succeeded { ("Compacted", TEXT3) } else {
        match last.status { RunStatus::Succeeded => ("Done", MINT), RunStatus::Failed => ("Failed", EMBER), RunStatus::Cancelled => ("Stopped", AMBER), st => (st.title(), status_color(st)) }
    };
    let sr = p.text(pos2(x, y), Align2::LEFT_TOP, status, t::mono_m(8.5), sc);
    if th.runs.len() > 1 { p.text(pos2(sr.right() + 6.0, y), Align2::LEFT_TOP, format!("{} turns", th.runs.len()), t::mono(8.5), TEXT4); }
    let when = if th.live { bridge::fmt_ms(Some(bridge::elapsed_ms(last.started_at))) } else { bridge::fmt_relative(last.started_at) };
    p.text(pos2(rect.right() - 8.0, y), Align2::RIGHT_TOP, when, t::mono(8.5), TEXT4);
    if resp.hovered() { ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand); }
    let resp = resp.on_hover_text(w::cut_hover(&root.prompt));
    if resp.clicked() { s.section = Section::Home; s.selected_thread = Some(th.id.clone()); s.correction = None; }
    let id = th.id.clone();
    let last_id = last.id.clone();
    if resp.double_clicked() { s.rename = Some((root.id.clone(), root.title.clone())); }
    if ui.data_mut(|d| d.get_temp::<String>(egui::Id::new("snapshot-delete-thread"))).as_deref() == Some(id.as_str()) {
        ui.data_mut(|d| d.remove_temp::<String>(egui::Id::new("snapshot-delete-thread")));
        s.delete_thread(&id);
    }
    resp.context_menu(|ui| {
        ui.set_min_width(180.0);
        if th.live && ui.button("Stop").clicked() { s.stop_thread(&id); ui.close(); }
        if ui.button("Rename chat").clicked() { s.rename = Some((root.id.clone(), root.title.clone())); ui.close(); }
        if ui.add_enabled(!th.live, egui::Button::new("Compact context")).on_hover_text("Replace the history with a summary to cut token use").clicked() { s.compact_thread(&id, None); ui.close(); }
        if ui.button("Open run details").clicked() { s.selected_run = Some(last_id.clone()); s.section = Section::Runs; ui.close(); }
        if ui.add_enabled(!th.live, egui::Button::new("Delete chat")).clicked() { s.delete_thread(&id); ui.close(); }
    });
    let _ = CornerRadius::ZERO;
}

fn status_color(st: RunStatus) -> egui::Color32 { crate::theme::status(st) }
