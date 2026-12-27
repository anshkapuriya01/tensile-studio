//! The one sidebar (T3 Code style): logo, New chat, sections, the open project's chats by name, and the account with
//! Settings at the bottom. Tools, usage and the terminal live in the bottom bar. Linked chats stand together in a block
//! (drag a chat onto another to link them), and a chat that waits for another sits under it.
use crate::bridge;
use crate::state::{Section, State, ThreadInfo};
use crate::theme::{self as t, *};
use crate::icons::{self, Ic};
use crate::widgets as w;
use eframe::egui::{self, pos2, vec2, Align2, CornerRadius, Id, Rect, Sense, Ui};
use tensile_core::RunStatus;

pub fn show(ui: &mut Ui, s: &mut State) {
    let threads = if s.workspace.is_some() { s.threads() } else { vec![] };
    w::drag_strip(ui, 30.0);
    egui::Frame::new().inner_margin(egui::Margin { left: super::SIDE, right: super::SIDE, top: 0, bottom: 12 }).show(ui, |ui| {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 9.0;
            w::logomark(ui, 34.0);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let live = s.live_runs();
                if live > 0 { w::thinking_orb(ui, 16.0, w::OrbState::Working, Some(ACCENT)).on_hover_text(format!("{live} agent run(s) in progress")); }
            });
        });
    });

    egui::Frame::new().inner_margin(egui::Margin { left: 8, right: 8, top: 0, bottom: 8 }).show(ui, |ui| {
        ui.spacing_mut().item_spacing.y = 1.0;
        // Drawn first so it lies under the labels, placed once the rows know which is active.
        let mark = ui.painter().add(egui::Shape::Noop);
        ui.data_mut(|d| d.insert_temp(Id::new("nav-active"), Rect::NOTHING));
        let area = Rect::from_min_size(ui.cursor().min, vec2(ui.available_width(), 8.0 * ROW + 7.0));
        let lens = Dock::over(ui, s, Id::new("nav-lens"), area);
        let active = s.section == Section::Home && s.selected_thread.is_none();
        if row(ui, &lens, Ic::Pen, "New chat", active, false, Some("⌘T"), None).clicked() { s.new_chat(); }
        for sec in [Section::Changes, Section::Pulls, Section::Runs, Section::Library, Section::Connectors, Section::Cloud, Section::Video] { nav_row(ui, s, &lens, sec); }
        nav_mark(ui, mark, &lens);
    });

    egui::Frame::new().inner_margin(egui::Margin { left: super::SIDE, right: super::SIDE - 5, top: 8, bottom: 2 }).show(ui, |ui| {
        w::bar(ui, 28.0, |ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            w::text(ui, "Chats", t::ui_m(10.5), TEXT4);
            if let Some(ws) = &s.workspace {
                let name = ws.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
                ui.add_space(6.0);
                w::trunc(ui, name, t::ui(10.5), TEXT4).on_hover_text(bridge::tilde(&ws.to_string_lossy()));
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if icons::button(ui, Ic::Clone, 28.0, false).on_hover_text("Clone a GitHub repo  ⌘⇧O").clicked() { s.show_clone = true; }
                if icons::button(ui, Ic::Folder, 28.0, false).on_hover_text("Open folder  ⌘O").clicked() { s.choose_workspace(); }
            });
        });
    });

    // Footer first (a bottom panel inside the sidebar) so the chat list fills what is left.
    egui::TopBottomPanel::bottom("sidebar-footer").frame(egui::Frame::new().fill(SHELL)).show_separator_line(false).show_inside(ui, |ui| {
        if s.upd.visible() {
            egui::Frame::new().inner_margin(egui::Margin { left: 8, right: 8, top: 10, bottom: 0 }).show(ui, |ui| crate::views::update::sidebar_card(ui, s));
        }
        if !s.outdated_clis().is_empty() {
            egui::Frame::new().inner_margin(egui::Margin { left: 8, right: 8, top: 10, bottom: 0 }).show(ui, |ui| cli_updates_card(ui, s));
        }
        egui::Frame::new().inner_margin(egui::Margin { left: 8, right: super::SIDE - 6, top: 8, bottom: 8 }).show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 2.0;
                let avail = ui.available_width() - 34.0;
                ui.allocate_ui(vec2(avail, 40.0), |ui| account_row(ui, s));
                if icons::button(ui, Ic::Gear, 32.0, s.section == Section::Settings).on_hover_text("Settings  ⌘,").clicked() { s.section = Section::Settings; }
            });
        });
    });
    {
        if s.workspace.is_none() {
            egui::Frame::new().inner_margin(egui::Margin::symmetric(super::SIDE, 4)).show(ui, |ui| {
                w::wrap(ui, "Open a project to start chatting with an agent in it.", t::ui(11.5), TEXT3);
                ui.add_space(8.0);
                if w::quiet(ui, "Open folder…", TEXT, true).clicked() { s.choose_workspace(); }
                let recents: Vec<String> = s.settings.recent_workspaces.iter().filter(|p| std::path::Path::new(p).is_dir()).take(6).cloned().collect();
                if !recents.is_empty() {
                    ui.add_space(14.0);
                    w::text(ui, "Recent", t::ui_m(10.5), TEXT4);
                    ui.add_space(2.0);
                    ui.spacing_mut().item_spacing.y = 1.0;
                    for p in recents {
                        let name = std::path::Path::new(&p).file_name().map(|x| x.to_string_lossy().to_string()).unwrap_or(p.clone());
                        if ui.scope_builder(egui::UiBuilder::new().max_rect(ui.available_rect_before_wrap().expand2(vec2(super::ROW_PAD as f32, 0.0))), |ui| row(ui, &Dock::OFF, Ic::Folder, &name, false, false, None, None)).inner.on_hover_text(bridge::tilde(&p)).clicked() { let p: std::path::PathBuf = p.into(); s.later(move |s| s.open_workspace(p)); }
                    }
                }
            });
        } else if threads.is_empty() {
            egui::Frame::new().inner_margin(egui::Margin::symmetric(super::SIDE, 4)).show(ui, |ui| { w::text(ui, "No chats in this project yet.", t::ui(11.5), TEXT4); });
        } else {
            egui::ScrollArea::vertical().id_salt("threads").auto_shrink([false, false]).show(ui, |ui| {
                egui::Frame::new().inner_margin(egui::Margin { left: 8, right: 8, top: 0, bottom: 8 }).show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 1.0;
                    chats(ui, s, &threads);
                });
            });
        }
    }
}

/// Height of a sidebar row.
const ROW: f32 = 32.0;

/// Dock magnification for a column of rows: the ones near the pointer grow, the rest make room. Rows keep their
/// places for clicks; only where they are drawn changes.
pub struct Dock { lens: crate::shapes::Lens, lo: f32, hi: f32 }
impl Dock {
    pub const OFF: Dock = Dock { lens: crate::shapes::Lens { at: egui::Pos2::ZERO, power: 0.0 }, lo: 0.0, hi: 0.0 };
    pub fn over(ui: &Ui, s: &State, id: Id, area: Rect) -> Dock {
        let power = if s.settings.magnify { s.settings.magnify_percent as f32 / 100.0 } else { 0.0 };
        Dock { lens: crate::shapes::lens(ui, id, area, power), lo: area.top(), hi: area.bottom() }
    }
    /// Where a row is drawn, and how much larger its icon is.
    pub fn place(&self, r: Rect) -> (Rect, f32) {
        if self.lens.power < 0.002 { return (r, 1.0); }
        let y = |u| crate::shapes::dock(u, self.lens.at.y, self.lens.power, 88.0, self.lo, self.hi, 8.0);
        let to = Rect::from_min_max(pos2(r.left(), y(r.top())), pos2(r.right(), y(r.bottom())));
        (to, (to.height() / r.height()).max(1.0))
    }
}

/// The highlight behind the active section; it slides from row to row.
fn nav_mark(ui: &Ui, at: egui::layers::ShapeIdx, lens: &Dock) {
    let Some(r) = ui.data(|d| d.get_temp::<Rect>(Id::new("nav-active"))).filter(|r| r.is_positive()) else { return };
    let y = lens.lo + crate::anim::spring(ui.ctx(), Id::new("nav-mark"), r.top() - lens.lo, crate::anim::SMOOTH);
    ui.painter().set(at, egui::Shape::rect_filled(lens.place(Rect::from_min_size(pos2(r.left(), y), r.size())).0, CornerRadius::same(10), RAISED2));
}

/// A sidebar row: icon, label, then an optional shortcut or count on the right.
fn row(ui: &mut Ui, lens: &Dock, ic: Ic, label: &str, active: bool, disabled: bool, shortcut: Option<&str>, badge: Option<String>) -> egui::Response {
    let (own, resp) = ui.allocate_exact_size(vec2(ui.available_width(), ROW), Sense::click());
    if active { ui.data_mut(|d| d.insert_temp(Id::new("nav-active"), own)); }
    let (rect, k) = lens.place(own);
    let p = ui.painter();
    if resp.hovered() && !disabled && !active { p.rect_filled(rect, CornerRadius::same(10), RAISED); }
    let fg = if disabled { TEXT4 } else if active { TEXT } else { TEXT2 };
    icons::at(p, pos2(rect.left() + 19.0 + 8.0 * (k - 1.0), rect.center().y), 18.0 * k, ic, fg);
    w::scaled_text(p, pos2(rect.left() + 38.0 + 17.0 * (k - 1.0), rect.center().y), label, if active { t::ui_m(12.5) } else { t::ui(12.5) }, fg, 1.0 + 0.7 * (k - 1.0));
    if let Some(b) = badge { p.text(pos2(rect.right() - 10.0, rect.center().y), Align2::RIGHT_CENTER, b, t::mono_m(9.0), TEXT3); }
    else if let Some(k) = shortcut { if resp.hovered() || active { p.text(pos2(rect.right() - 10.0, rect.center().y), Align2::RIGHT_CENTER, k, t::mono(9.5), TEXT4); } }
    if resp.hovered() && !disabled { ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand); }
    resp
}

/// Agent CLIs with a newer release (checked at launch and every six hours), each with its own Update button. An old
/// CLI is the usual reason its model list is out of date.
fn cli_updates_card(ui: &mut Ui, s: &mut State) {
    let list = s.outdated_clis();
    egui::Frame::new().fill(RAISED2).corner_radius(CornerRadius::same(12)).inner_margin(egui::Margin { left: 10, right: 10, top: 10, bottom: 10 }).show(ui, |ui| {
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

fn nav_row(ui: &mut Ui, s: &mut State, lens: &Dock, sec: Section) {
    let active = s.section == sec;
    let disabled = sec.needs_project() && s.workspace.is_none();
    let badge = match sec { Section::Changes => s.git_status.as_ref().map(|g| g.files.len()).unwrap_or(0), Section::Runs => s.live_runs(), _ => 0 };
    let ic = match sec { Section::Changes => Ic::Diff, Section::Pulls => Ic::PullRequest, Section::Runs => Ic::Runs, Section::Library => Ic::Library, Section::Connectors => Ic::Plug, Section::Cloud => Ic::Phone, Section::Video => Ic::Film, Section::Settings => Ic::Gear, Section::Home => Ic::Home };
    let b = (badge > 0).then(|| if badge > 99 { "99+".to_string() } else { badge.to_string() });
    let resp = row(ui, lens, ic, sec.title(), active, disabled, Some(sec.shortcut()), b);
    if resp.on_hover_text(format!("{}  {}", sec.title(), sec.shortcut())).clicked() && !disabled {
        if sec == Section::Video { return s.open_video(); }
        if sec == Section::Cloud && s.section != Section::Cloud { s.cloud_refresh(); }
        s.section = sec;
    }
}

/// The signed-in GitHub account, at the very bottom of the sidebar. Opens Cloud connect.
/// When this Mac is not linked yet it invites you to link it instead.
fn account_row(ui: &mut Ui, s: &mut State) {
    let account = s.cloud.account.clone();
    let h = 40.0;
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), h), Sense::click());
    let active = s.section == Section::Cloud;
    let p = ui.painter().clone();
    if active || resp.hovered() { p.rect_filled(rect, soft(h, 10.0), if active { RAISED2 } else { RAISED }); }
    let av = egui::Rect::from_min_size(pos2(rect.left() + 10.0, rect.center().y - 12.0), vec2(24.0, 24.0));
    match &account {
        Some(acc) => {
            // The real GitHub avatar when it has loaded; the login's initial on a warm tile until then (or if it
            // never loads — no avatar_url, offline, or the fetch failed).
            let photo = acc.user.avatar_url.as_deref().filter(|u| !u.is_empty())
                .and_then(|u| crate::media::avatar(ui.ctx(), &s.bg.rt, u)).and_then(|r| r.ok());
            if let Some(tex) = photo {
                egui::Image::new(&tex).corner_radius(CornerRadius::same(12)).paint_at(ui, av);
            } else {
                let initial = acc.user.login.chars().next().map(|c| c.to_uppercase().to_string()).unwrap_or_else(|| "?".into());
                p.rect_filled(av, soft(22.0, 26.0), mix(BASE, WARM, 0.18));
                p.text(av.center(), Align2::CENTER_CENTER, initial, t::ui_b(10.0), WARM);
            }
            let name = acc.user.name.clone().filter(|n| !n.trim().is_empty()).unwrap_or_else(|| acc.user.login.clone());
            p.text(pos2(av.right() + 9.0, rect.center().y - 6.0), Align2::LEFT_CENTER, name, t::ui_m(11.5), TEXT);
            p.text(pos2(av.right() + 9.0, rect.center().y + 7.0), Align2::LEFT_CENTER, format!("@{}", acc.user.login), t::mono(9.0), TEXT4);
            let (c, _) = { let (_, k) = crate::cloud::status_line(s); (match k { crate::cloud::egui_color::Kind::Good => MINT, crate::cloud::egui_color::Kind::Warn => AMBER, crate::cloud::egui_color::Kind::Bad => EMBER, _ => TEXT4 }, ()) };
            p.circle_filled(pos2(av.right() - 1.0, av.bottom() - 1.0), 3.5, c);
        }
        None => {
            p.rect_filled(av, soft(22.0, 26.0), RAISED2);
            icons::at(&p, av.center(), 16.0, Ic::Phone, TEXT3);
            p.text(pos2(av.right() + 9.0, rect.center().y - 6.0), Align2::LEFT_CENTER, "Not signed in", t::ui_m(11.5), TEXT2);
            p.text(pos2(av.right() + 9.0, rect.center().y + 7.0), Align2::LEFT_CENTER, "Use this Mac from your iPhone", t::mono(9.0), TEXT4);
        }
    }
    if resp.hovered() { ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand); }
    let hover = match &account {
        Some(acc) => format!("Signed in to Tensile Cloud as @{}, this Mac is \u{201c}{}\u{201d}", acc.user.login, acc.host.name),
        None => "Sign in with GitHub on the website and link this Mac".to_string(),
    };
    if resp.on_hover_text(hover).clicked() {
        if s.section != Section::Cloud { s.cloud_refresh(); }
        s.section = Section::Cloud;
    }
}

/// The chat being dragged to a message box.
pub(crate) struct Held(pub String);

/// The project's chats, newest first.
fn chats(ui: &mut Ui, s: &mut State, threads: &[ThreadInfo]) {
    let board = s.board();
    // Waiting chats whose predecessor was deleted have no row to sit under.
    let known = |id: &str| threads.iter().any(|t| t.id == id) || board.waiting.iter().any(|w| w.id == id);
    for q in board.waiting.iter().filter(|q| !q.here && !known(&q.after)) { waiting_row(ui, s, &board, q, 0.0); }
    for th in threads { chat(ui, s, &board, th); }
}

/// A chat and, under it, the ones that start when it is done.
fn chat(ui: &mut Ui, s: &mut State, board: &tensile_core::board::Board, th: &ThreadInfo) {
    thread_row(ui, s, th);
    for q in board.waiting_for(&th.id).filter(|q| !q.here) { waiting_row(ui, s, board, q, 14.0); }
}

/// A chat that hasn't started yet. A click shows all that waits.
fn waiting_row(ui: &mut Ui, s: &mut State, board: &tensile_core::board::Board, q: &tensile_core::board::Waiting, indent: f32) {
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 28.0), Sense::click());
    if resp.hovered() { ui.painter().rect_filled(rect, CornerRadius::same(8), RAISED); ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand); }
    let x = rect.left() + 10.0 + indent;
    icons::at(ui.painter(), pos2(x + 7.0, rect.center().y), 15.0, Ic::Clock, if q.held.is_some() { AMBER } else { TEXT4 });
    let g = {
        let mut job = w::job(&crate::flow::first_line(&q.prompt), t::ui(12.0), TEXT3, 0.0);
        job.wrap.max_width = rect.right() - x - 32.0;
        job.wrap.max_rows = 1;
        job.wrap.break_anywhere = true;
        ui.fonts_mut(|f| f.layout_job(job))
    };
    ui.painter().galley(pos2(x + 22.0, rect.center().y - g.size().y / 2.0), g, TEXT3);
    let after = s.chat_name(&q.after).unwrap_or_else(|| "the chat before it".into());
    let resp = resp.on_hover_text(match &q.held { Some(why) => format!("{}\n\nWaiting: \"{after}\" {why}.", q.prompt), None => format!("{}\n\nStarts by itself when \"{after}\" is done.", q.prompt) });
    if resp.clicked() { s.ov.tasks = true; }
    resp.context_menu(|ui| {
        ui.set_min_width(150.0);
        if ui.button("Start now").clicked() { s.start_now(&q.id); ui.close(); }
        if ui.button("Remove").clicked() { s.remove_waiting(&q.id); ui.close(); }
    });
    for next in board.waiting_for(&q.id) { waiting_row(ui, s, board, next, indent + 14.0); }
}

/// A chat: just its name. A small mark on the right only while it works or waits for you.
fn thread_row(ui: &mut Ui, s: &mut State, th: &ThreadInfo) {
    let (Some(root), Some(last)) = (th.runs.first().and_then(|i| s.runs.get(*i)).cloned(), th.runs.last().and_then(|i| s.runs.get(*i)).cloned()) else { return };
    let selected = s.section == Section::Home && s.selected_thread.as_deref() == Some(th.id.as_str());
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 30.0), Sense::click_and_drag());
    let p = ui.painter().clone();
    // Dragged onto a message box it is referenced there.
    resp.dnd_set_drag_payload(Held(th.id.clone()));
    if selected { p.rect_filled(rect, CornerRadius::same(8), RAISED2); } else if resp.hovered() { p.rect_filled(rect, CornerRadius::same(8), RAISED); }
    let mark_w = if th.live || th.pending.is_some() { 22.0 } else { 0.0 };
    let g = {
        let mut job = w::job(&root.title, if selected { t::ui_m(12.5) } else { t::ui(12.5) }, if selected { TEXT } else { TEXT2 }, 0.0);
        job.wrap.max_width = rect.width() - 20.0 - mark_w;
        job.wrap.max_rows = 1;
        job.wrap.break_anywhere = true;
        job.wrap.overflow_character = Some('…');
        ui.fonts_mut(|f| f.layout_job(job))
    };
    p.galley(pos2(rect.left() + 10.0, rect.center().y - g.size().y / 2.0), g, TEXT);
    if th.live {
        let live_run = th.runs.iter().rev().filter_map(|i| s.runs.get(*i)).find(|r| r.status.is_active()).unwrap_or(&last);
        let state = crate::bridge::g("orbs::OrbState::for_run", || w::OrbState::for_run(live_run)).unwrap_or(w::OrbState::Working);
        w::paint_orb(ui, egui::Rect::from_center_size(pos2(rect.right() - 18.0, rect.center().y), vec2(16.0, 16.0)), state, Some(agent_color(&last.agent.family)));
    } else if th.pending.is_some() {
        p.circle_filled(pos2(rect.right() - 14.0, rect.center().y), 4.0, AMBER);
    }
    if resp.hovered() { ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand); }
    if resp.dragged() {
        // Its name goes along with the pointer.
        if let Some(at) = ui.ctx().pointer_interact_pos() {
            let top = ui.ctx().layer_painter(egui::LayerId::new(egui::Order::Tooltip, Id::new("held-chat")));
            plate(&top, at + vec2(0.0, -10.0), &crate::flow::first_line(&root.title), "drop on the message box");
        }
    }
    let status = s.chat_state(th);
    let resp = resp.on_hover_text(format!("{}\n{}, {}, {}", root.title, bridge::model_label(&last), status, bridge::fmt_relative(last.started_at)));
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
        if th.live && ui.button("Start a chat after this one").on_hover_text("Write it now; it starts by itself when this chat is done").clicked() { s.new_chat(); s.start_after = Some(id.clone()); ui.close(); }
        if ui.button("Fork chat").on_hover_text("A copy up to the last reply, to try something on the side").clicked() { s.fork_chat(&id, None); ui.close(); }
        if let Some(parent) = s.parent_of(&id) {
            let into: String = s.chat_name(&parent).unwrap_or_default().chars().take(32).collect();
            if ui.button(format!("Merge back into {into}")).clicked() { s.merge_back(&id); ui.close(); }
        }
        if ui.button("Rename chat").clicked() { s.rename = Some((root.id.clone(), root.title.clone())); ui.close(); }
        if ui.add_enabled(!th.live, egui::Button::new("Compact context")).on_hover_text("Replace the history with a summary to cut token use").clicked() { s.compact_thread(&id, None); ui.close(); }
        if ui.button("Open run details").clicked() { s.selected_run = Some(last_id.clone()); s.section = Section::Runs; ui.close(); }
        if ui.add_enabled(!th.live, egui::Button::new("Delete chat")).clicked() { s.delete_thread(&id); ui.close(); }
    });
}

/// The name of what the pointer is on, on a small solid plate above it.
pub fn plate(p: &egui::Painter, foot: egui::Pos2, name: &str, more: &str) {
    let a = p.layout_no_wrap(name.to_string(), t::ui_m(12.0), INK);
    let b = p.layout_no_wrap(more.to_string(), t::ui(11.0), mix(TEXT, INK, 0.62));
    let gap = if more.is_empty() { 0.0 } else { 8.0 };
    let size = vec2(a.size().x + gap + b.size().x + 20.0, 26.0);
    let screen = p.ctx().content_rect().shrink(6.0);
    let left = (foot.x - size.x / 2.0).min(screen.right() - size.x).max(screen.left());
    let r = Rect::from_min_size(pos2(left, foot.y - size.y), size);
    p.rect_filled(r, CornerRadius::same(8), TEXT);
    let y = |g: &egui::Galley| r.center().y - g.size().y / 2.0;
    p.galley(pos2(r.left() + 10.0, y(&a)), a.clone(), INK);
    p.galley(pos2(r.left() + 10.0 + a.size().x + gap, y(&b)), b, INK);
}

#[allow(dead_code)]
fn status_color(st: RunStatus) -> egui::Color32 { crate::theme::status(st) }
