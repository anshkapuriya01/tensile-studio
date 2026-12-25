//! Chats side by side: the Tasks sheet (what works now, what waits for you, what starts next), the link popup in a chat's
//! header, renaming a group, and Codex's saved limit resets. The rows are shared with the reply box and the sidebar.
use crate::bridge::{self, g};
use crate::features::Resets;
use crate::flow::first_line;
use crate::icons::{self, Ic};
use crate::state::{Section, State};
use crate::theme::{self as t, *};
use crate::views;
use crate::widgets as w;
use eframe::egui::{self, vec2, Color32, CornerRadius, Id, Sense, Ui};
use tensile_core as tc;
use tc::board::Waiting;

/// An icon, what it is about, how it stands, and what you can do: on one line, or with how it stands `under` it, where
/// there is room for the whole of it. Returns the action clicked.
pub fn row(ui: &mut Ui, ic: Ic, tint: Color32, text: &str, status: &str, actions: &[&str], under: bool) -> Option<usize> {
    let mut hit = None;
    egui::Frame::new().fill(BASE).corner_radius(CornerRadius::same(9)).inner_margin(egui::Margin { left: 10, right: 12, top: 0, bottom: 0 }).show(ui, |ui| {
        ui.allocate_ui_with_layout(vec2(ui.available_width(), if under { 46.0 } else { 30.0 }), egui::Layout::left_to_right(egui::Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            let r = ui.allocate_exact_size(vec2(14.0, 14.0), Sense::hover()).0;
            icons::at(ui.painter(), r.center(), 13.0, ic, tint);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 12.0;
                for (i, a) in actions.iter().enumerate().rev() { if w::link(ui, a, t::ui_m(11.0), TEXT2).clicked() { hit = Some(i); } }
                if under {
                    let line = |ui: &Ui, words: &str, size: f32, ink: Color32| { let mut j = w::job(words, t::ui(size), ink, 0.0); j.wrap.max_width = ui.available_width() - 8.0; j.wrap.max_rows = 1; j.wrap.break_anywhere = true; ui.fonts_mut(|f| f.layout_job(j)) };
                    let (a, b) = (line(ui, text, 12.0, TEXT), line(ui, status, 11.0, TEXT4));
                    let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 34.0), Sense::hover());
                    if a.elided || b.elided { resp.on_hover_text(format!("{text}\n{status}")); }
                    ui.painter().galley(r.left_top(), a, TEXT);
                    ui.painter().galley(r.left_bottom() - vec2(0.0, b.size().y), b, TEXT4);
                    return;
                }
                // The words get at least half of the line. A status that doesn't fit beside them shows on hover.
                let most = ui.available_width() * 0.5;
                let g = { let mut j = w::job(status, t::ui(11.0), TEXT4, 0.0); j.wrap.max_width = most; j.wrap.max_rows = 1; j.wrap.break_anywhere = true; ui.fonts_mut(|f| f.layout_job(j)) };
                let cut = g.elided;
                if !status.is_empty() && !cut { let sr = ui.allocate_exact_size(g.size(), Sense::hover()).0; ui.painter().galley(sr.min, g, TEXT4); }
                ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| { w::trunc(ui, text, t::ui(12.0), TEXT).on_hover_text(if cut { format!("{text}\n{status}") } else { text.into() }); });
            });
        });
    });
    hit
}

/// How a waiting chat or message stands. `inside` = shown in the chat it follows, so that one needs no name.
fn standing(s: &State, w: &Waiting, inside: bool) -> String {
    let name = if inside { "this chat".to_string() } else { s.chat_name(&w.after).map(|n| format!("\"{}\"", first_line(&n))).unwrap_or_else(|| "the chat before it".into()) };
    match &w.held {
        Some(why) => format!("{name} {why}"),
        None if w.due => "starts when there is room".into(),
        None if w.here => "goes out when this turn ends".into(),
        None => format!("starts when {name} is done"),
    }
}

/// A chat or message that waits, with Start and Remove.
pub fn waiting_row(ui: &mut Ui, s: &mut State, q: &Waiting, inside: bool) {
    let how = standing(s, q, inside);
    let tint = if q.held.is_some() { AMBER } else { TEXT3 };
    let live = s.runs.iter().any(|r| r.thread() == q.after && r.status.is_active());
    let actions: &[&str] = match (q.here, live) { (true, true) => &["Take back"], (true, false) => &["Send now", "Take back"], _ => &["Start now", "Remove"] };
    let Some(i) = row(ui, if q.here { Ic::Pen } else { Ic::Clock }, tint, &first_line(&q.prompt), &how, actions, !inside) else { return };
    match actions[i] {
        "Take back" => {
            s.remove_waiting(&q.id);
            s.give_back(&q.after, q.prompt.clone());
            s.add_attachments(q.attachments.iter().map(|a| a.path.clone().into()).collect());
        }
        "Remove" => s.remove_waiting(&q.id),
        _ => s.start_now(&q.id),
    }
}

/// The link button in a chat's header: the chats it is linked with, one click away, and linking or unlinking.
pub fn link_button(ui: &mut Ui, s: &mut State, chat: &str) {
    let board = s.board();
    let group = board.group_of(chat).cloned();
    let tip = group.as_ref().map(|g| format!("Linked chats: {}", g.name)).unwrap_or_else(|| "Link this chat with others".into());
    let r = icons::button(ui, Ic::Link, 30.0, group.is_some()).on_hover_text(tip);
    let id = Id::new(("links", chat));
    egui::Popup::from_toggle_button_response(&r).id(id).width(320.0).gap(6.0).align(egui::RectAlign::BOTTOM_END).frame(views::popup_frame())
        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
            ui.set_width(310.0);
            let threads = s.threads();
            let mut close = false;
            if let Some(g) = &group {
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    ui.add_space(8.0);
                    w::trunc(ui, &g.name, t::ui_m(12.5), TEXT);
                });
                for th in threads.iter().filter(|x| g.chats.contains(&x.id)) {
                    let name = s.chat_name(&th.id).unwrap_or_default();
                    if menu_line(ui, &name, s.chat_state(th), th.id == chat).clicked() { s.selected_thread = Some(th.id.clone()); s.correction = None; close = true; }
                }
                if views::menu_row(ui, "+", "New chat in this group", false).clicked() { let g = g.id.clone(); s.new_chat_in(&g); close = true; }
                if views::menu_row(ui, "✎", "Rename group", false).clicked() { s.group_rename = Some((g.id.clone(), g.name.clone())); close = true; }
                if views::menu_row(ui, "⛓", "Unlink this chat", false).clicked() { s.unlink_chat(chat); close = true; }
                ui.add_space(4.0);
                w::hairline(ui);
            }
            let others: Vec<_> = threads.iter().filter(|x| x.id != chat && !group.as_ref().is_some_and(|g| g.chats.contains(&x.id))).collect();
            ui.add_space(6.0);
            if others.is_empty() { w::text(ui, if threads.len() < 2 { "  Start another chat to link it with this one." } else { "  Every chat here is linked with this one." }, t::ui(11.5), TEXT3); ui.add_space(4.0); }
            else {
                w::text(ui, "  Link with", t::ui(10.5), TEXT3);
                egui::ScrollArea::vertical().max_height(230.0).show(ui, |ui| {
                    for th in others {
                        let name = s.chat_name(&th.id).unwrap_or_default();
                        let other = board.group_of(&th.id).map(|g| g.name.clone()).unwrap_or_else(|| s.chat_state(th).into());
                        if menu_line(ui, &name, &other, false).clicked() { s.link_chats(chat, &th.id); close = true; }
                    }
                });
            }
            if close { egui::Popup::close_id(ui.ctx(), id); }
        });
}

/// A menu line with a name that may be long and a word on its right.
fn menu_line(ui: &mut Ui, name: &str, right: &str, here: bool) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 28.0), Sense::click());
    let p = ui.painter();
    if resp.hovered() { p.rect_filled(rect, CornerRadius::same(7), RAISED2); }
    let rg = w::galley(ui, &right.chars().take(26).collect::<String>(), t::ui(11.0), TEXT4, 0.0);
    let g = { let mut j = w::job(name, if here { t::ui_m(12.0) } else { t::ui(12.0) }, TEXT, 0.0); j.wrap.max_width = (rect.width() - rg.size().x - 32.0).max(60.0); j.wrap.max_rows = 1; j.wrap.break_anywhere = true; ui.fonts_mut(|f| f.layout_job(j)) };
    p.galley(egui::pos2(rect.left() + 10.0, rect.center().y - g.size().y / 2.0), g, TEXT);
    p.galley(egui::pos2(rect.right() - 10.0 - rg.size().x, rect.center().y - rg.size().y / 2.0), rg, TEXT4);
    if resp.hovered() { ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand); }
    resp
}

fn sheet<R>(ctx: &egui::Context, id: &str, width: f32, add: impl FnOnce(&mut Ui) -> R) -> egui::ModalResponse<R> {
    egui::Modal::new(Id::new(id)).backdrop_color(Color32::from_black_alpha(110))
        .frame(egui::Frame::new().fill(RAISED).corner_radius(CornerRadius::same(18)).inner_margin(egui::Margin::same(22))).show(ctx, |ui| { ui.set_width(width); add(ui) })
}

/// Everything open here: chats that work, chats that wait for you and chats that start next.
pub fn tasks(ctx: &egui::Context, s: &mut State) {
    if !s.ov.tasks { return; }
    let threads = if s.workspace.is_some() { s.threads() } else { vec![] };
    let waiting = s.board().waiting;
    let mut close = false;
    let r = sheet(ctx, "tasks", 620.0, |ui| {
        ui.spacing_mut().item_spacing.y = 6.0;
        w::text(ui, "Tasks", t::display(22.0), TEXT);
        let (live, asking): (Vec<_>, Vec<_>) = (threads.iter().filter(|x| x.live).collect(), threads.iter().filter(|x| !x.live && x.pending.is_some()).collect());
        if live.is_empty() && asking.is_empty() && waiting.is_empty() {
            w::wrap(ui, "Nothing is running and nothing waits. While a chat works, write the next one and choose After in the message box: it starts by itself when that chat is done.", t::ui(12.5), TEXT3);
        }
        egui::ScrollArea::vertical().max_height(420.0).auto_shrink([false, true]).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 5.0;
            for (head, list) in [("Working now", &live), ("Waiting for your answer", &asking)] {
                if list.is_empty() { continue; }
                ui.add_space(8.0);
                w::label(ui, head);
                for th in list {
                    let Some(last) = th.runs.last().and_then(|i| s.runs.get(*i)) else { continue };
                    let how = if th.live { format!("{}, {}", last.agent.short_name(), bridge::fmt_ms(Some(bridge::elapsed_ms(last.started_at)))) } else { th.pending.clone().unwrap_or_default() };
                    let name = s.chat_name(&th.id).unwrap_or_default();
                    match row(ui, if th.live { Ic::Runs } else { Ic::Help }, if th.live { WARM } else { AMBER }, &name, &how, if th.live { &["Open", "Stop"] } else { &["Open"] }, true) {
                        Some(0) => { s.section = Section::Home; s.selected_thread = Some(th.id.clone()); close = true; }
                        Some(_) => s.stop_thread(&th.id),
                        None => {}
                    }
                }
            }
            if !waiting.is_empty() {
                ui.add_space(8.0);
                w::label(ui, "Up next");
                for q in &waiting { waiting_row(ui, s, q, false); }
            }
        });
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            if w::primary(ui, "Done", true).clicked() { close = true; }
            let n = s.settings.concurrency.max(1);
            w::text(ui, format!("Up to {n} chat{} work at once. Change it in Settings.", if n == 1 { "" } else { "s" }), t::ui(11.0), TEXT4);
        });
        if !live.is_empty() { ui.ctx().request_repaint_after(std::time::Duration::from_secs(1)); }
    });
    if close || r.should_close() { s.ov.tasks = false; }
}

pub fn rename_group(ctx: &egui::Context, s: &mut State) {
    let Some((id, mut name)) = s.group_rename.take() else { return };
    let mut done: Option<bool> = None;
    let r = sheet(ctx, "rename-group", 400.0, |ui| {
        w::label(ui, "Rename group");
        ui.add_space(8.0);
        let r = ui.add(egui::TextEdit::singleline(&mut name).id(Id::new("rename-group-input")).font(t::ui(14.0)).desired_width(f32::INFINITY).char_limit(60));
        if ui.memory(|m| m.focused().is_none()) { r.request_focus(); }
        if r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) { done = Some(true); }
        ui.add_space(12.0);
        ui.horizontal(|ui| {
            if w::primary(ui, "Rename", !name.trim().is_empty()).clicked() { done = Some(true); }
            if w::quiet(ui, "Cancel", TEXT2, true).clicked() { done = Some(false); }
        });
    });
    if r.should_close() && done.is_none() { done = Some(false); }
    match done { Some(true) => s.rename_group(&id, &name), Some(false) => {} None => s.group_rename = Some((id, name)) }
}

impl State {
    /// Opens the saved-resets sheet and asks Codex what this account has.
    pub fn open_resets(&mut self) {
        self.ov.resets = Some(Resets::default());
        self.bg.blocking(|| g("usage::codex_resets", tc::usage::codex_resets), |s, r| {
            if let Some(m) = &mut s.ov.resets { m.found = Some(r.flatten().unwrap_or_else(|| Err("Codex didn't answer.".into()))); }
            s.refresh_quotas();
        });
    }
    /// Uses one saved reset. Only the "Yes" button calls this: a used reset doesn't come back.
    fn use_reset(&mut self) {
        let Some(m) = &mut self.ov.resets else { return };
        let Some((id, key)) = m.confirm.clone().filter(|_| !m.using) else { return };
        m.using = true;
        self.bg.blocking(move || g("usage::use_codex_reset", || tc::usage::use_codex_reset(id.as_deref(), &key)), |s, r| {
            match r.flatten() {
                Some(Ok(m)) => { s.toast(m, false); s.ov.resets = None; s.refresh_quotas_live(); }
                Some(Err(e)) => { s.toast(e, true); s.open_resets(); }
                None => { s.toast("Codex didn't answer.", true); s.open_resets(); }
            }
        });
    }
}

/// Codex's saved resets: how many there are, when they expire, and using one after a second yes.
pub fn resets(ctx: &egui::Context, s: &mut State) {
    if s.ov.resets.is_none() { return; }
    let (mut close, mut go, mut ask) = (false, false, None);
    let limits: Vec<String> = s.quotas.iter().find(|q| q.id == "codex").map(|q| q.windows.iter().map(|w| format!("{} {:.0}% used", w.name, w.used_percent)).collect()).unwrap_or_default();
    let m = s.ov.resets.as_ref().unwrap();
    let r = sheet(ctx, "resets", 460.0, |ui| {
        ui.spacing_mut().item_spacing.y = 10.0;
        w::text(ui, "Codex limit resets", t::display(20.0), TEXT);
        if m.confirm.is_some() {
            w::wrap(ui, format!("Use one saved reset now? It clears your current Codex limits{} and can't be undone.", if limits.is_empty() { String::new() } else { format!(" ({})", limits.join(", ")) }), t::ui(13.0), TEXT);
            ui.horizontal(|ui| {
                if w::primary(ui, if m.using { "Using it" } else { "Yes, use one" }, !m.using).clicked() { go = true; }
                if w::quiet(ui, "Keep it", TEXT2, !m.using).clicked() { ask = Some(None); }
            });
            return;
        }
        match &m.found {
            None => { ui.horizontal(|ui| { w::thinking_orb(ui, 18.0, w::OrbState::Searching, Some(ACCENT)); w::text(ui, "Asking Codex", t::ui(12.5), TEXT2); }); }
            Some(Err(e)) => { w::wrap(ui, e, t::ui(12.5), AMBER); }
            Some(Ok(f)) if f.count == 0 => { w::wrap(ui, "No saved resets on this account. When OpenAI gives you one, it shows here and clears your Codex limits whenever you want.", t::ui(12.5), TEXT2); }
            Some(Ok(f)) => {
                w::wrap(ui, format!("You have {} saved reset{}. Using one clears your current Codex limits.", f.count, if f.count == 1 { "" } else { "s" }), t::ui(12.5), TEXT2);
                for x in &f.resets {
                    let how = x.expires_at.map(|d| format!("use it before {}", d.with_timezone(&chrono::Local).format("%-d %b, %H:%M"))).unwrap_or_default();
                    if row(ui, Ic::Refresh, WARM, x.title.as_deref().unwrap_or("Limit reset"), &how, &["Use"], true).is_some() { ask = Some(Some(Some(x.id.clone()))); }
                }
                if f.resets.is_empty() && w::primary(ui, "Use one", true).clicked() { ask = Some(Some(None)); }
            }
        }
        if !limits.is_empty() { w::text(ui, format!("Now: {}", limits.join(", ")), t::ui(11.0), TEXT4); }
        if w::quiet(ui, "Close", TEXT2, true).clicked() { close = true; }
    });
    let using = m.using;
    if let (Some(a), Some(m)) = (ask, s.ov.resets.as_mut()) { m.confirm = a.map(|id| (id, uuid::Uuid::new_v4().to_string())); }
    if go { s.use_reset(); }
    if (close || r.should_close()) && !using { s.ov.resets = None; }
}
