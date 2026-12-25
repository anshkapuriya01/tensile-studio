//! Commands typed into a message box: "/" opens a list of everything Tensile can do from there, then every skill. ↑/↓
//! move, Return or Tab picks, Esc closes it. Some commands ask which one ("/model ", "/after ") and list the choices.
//! Text that is no command ("/usr/bin is missing") is an ordinary message.
use crate::flow::first_line;
use crate::icons::{self, Ic};
use crate::state::{LibraryTab, Section, State};
use crate::theme::{self as t, *};
use crate::views;
use crate::widgets as w;
use eframe::egui::{self, pos2, vec2, CornerRadius, Id, Key, Modifiers, Rect, Sense, Ui};
use tensile_core::exec::effort;
use tensile_core::PermissionMode;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Cmd { New, After, Tasks, Activity, Usage, Resets, Skills, Plugins, Model, Effort, Permissions, Link, Unlink, Compact, Stop, Rename, Changes, Files, Terminal, Run, Pet, Settings, Help }

struct Spec { name: &'static str, also: &'static str, help: &'static str, ic: Ic, cmd: Cmd, place: Place }
/// Where a command makes sense: anywhere, only in the new-chat box, or only in a chat.
#[derive(Clone, Copy, PartialEq)]
enum Place { Any, New, Chat }

const COMMANDS: [Spec; 23] = [
    Spec { name: "after", also: "schedule queue next", help: "Start this as a new chat when another one is done", ic: Ic::Clock, cmd: Cmd::After, place: Place::New },
    Spec { name: "tasks", also: "running queue", help: "Chats that work, wait for you or start next", ic: Ic::Runs, cmd: Cmd::Tasks, place: Place::Any },
    Spec { name: "activity", also: "runs history log", help: "Every run here, with tools, files and tokens", ic: Ic::Chart, cmd: Cmd::Activity, place: Place::Any },
    Spec { name: "usage", also: "limits tokens cost quota", help: "Plan limits and today's tokens", ic: Ic::Chart, cmd: Cmd::Usage, place: Place::Any },
    Spec { name: "resets", also: "limits codex", help: "Codex limit resets you have saved", ic: Ic::Refresh, cmd: Cmd::Resets, place: Place::Any },
    Spec { name: "model", also: "agent provider", help: "Who gets the message", ic: Ic::Bot, cmd: Cmd::Model, place: Place::Any },
    Spec { name: "effort", also: "thinking reasoning", help: "How hard the model thinks", ic: Ic::Bulb, cmd: Cmd::Effort, place: Place::Any },
    Spec { name: "permissions", also: "access mode sandbox", help: "What agents may do", ic: Ic::Shield, cmd: Cmd::Permissions, place: Place::Any },
    Spec { name: "skills", also: "library", help: "Browse and manage skills", ic: Ic::Bulb, cmd: Cmd::Skills, place: Place::Any },
    Spec { name: "plugins", also: "connectors mcp", help: "Turn connectors on or off", ic: Ic::Plug, cmd: Cmd::Plugins, place: Place::Any },
    Spec { name: "link", also: "group join", help: "Link this chat with another", ic: Ic::Link, cmd: Cmd::Link, place: Place::Chat },
    Spec { name: "unlink", also: "group leave", help: "Take this chat out of its group", ic: Ic::Unlink, cmd: Cmd::Unlink, place: Place::Chat },
    Spec { name: "compact", also: "summary context", help: "Replace this chat's history with a summary", ic: Ic::Compact, cmd: Cmd::Compact, place: Place::Chat },
    Spec { name: "stop", also: "cancel", help: "Stop the working agent", ic: Ic::Stop, cmd: Cmd::Stop, place: Place::Chat },
    Spec { name: "rename", also: "title name", help: "Rename this chat", ic: Ic::Pen, cmd: Cmd::Rename, place: Place::Chat },
    Spec { name: "new", also: "chat clear", help: "Start a new chat", ic: Ic::Plus, cmd: Cmd::New, place: Place::Chat },
    Spec { name: "changes", also: "diff git commit", help: "Review and commit what changed", ic: Ic::Diff, cmd: Cmd::Changes, place: Place::Any },
    Spec { name: "run", also: "localhost dev server start", help: "Run the project on localhost", ic: Ic::Play, cmd: Cmd::Run, place: Place::Any },
    Spec { name: "files", also: "explorer", help: "Show or hide the files", ic: Ic::PanelRight, cmd: Cmd::Files, place: Place::Any },
    Spec { name: "terminal", also: "shell", help: "Show or hide the terminal", ic: Ic::Terminal, cmd: Cmd::Terminal, place: Place::Any },
    Spec { name: "pet", also: "babe character feed", help: "Dress up the one on your message box", ic: Ic::Shirt, cmd: Cmd::Pet, place: Place::Any },
    Spec { name: "settings", also: "preferences", help: "Open Settings", ic: Ic::Gear, cmd: Cmd::Settings, place: Place::Any },
    Spec { name: "help", also: "guide", help: "How Tensile works", ic: Ic::Help, cmd: Cmd::Help, place: Place::Any },
];

#[derive(Clone, PartialEq, Debug)]
enum Act {
    /// Puts text into the box and goes on (a command that wants a choice, a skill's token).
    Fill(String),
    Do(Cmd), Model(String), Effort(String, String), Permission(PermissionMode), Connector(String), Connectors, After(String), Link(String), Rename(String),
}

#[derive(Clone)]
pub struct Item { ic: Ic, family: Option<String>, title: String, help: String, on: bool, act: Act }
fn item(ic: Ic, title: impl Into<String>, help: impl Into<String>, act: Act) -> Item { Item { ic, family: None, title: title.into(), help: help.into(), on: false, act } }

/// How well `q` fits a name: 3 = is it, 2 = starts it, 1 = in it (or in the words it also goes by), 0 = no. Loose matches
/// are left out on purpose: Return would run something the user didn't write.
fn fits(q: &str, name: &str, also: &str) -> u8 {
    let name = name.to_lowercase();
    if name == q { 3 } else if name.starts_with(q) { 2 } else if q.is_empty() || name.contains(q) || also.split(' ').any(|a| !a.is_empty() && a.starts_with(q)) { 1 } else { 0 }
}

/// "/model opus" → the command and what follows it. None when the text is no command line.
fn split(text: &str) -> Option<(&str, Option<&str>)> {
    let line = text.strip_prefix('/').filter(|l| !l.contains('\n'))?;
    Some(match line.split_once(' ') { Some((c, rest)) => (c, Some(rest.trim_start())), None => (line, None) })
}

fn asks(c: Cmd) -> bool { matches!(c, Cmd::Model | Cmd::Effort | Cmd::Permissions | Cmd::Plugins | Cmd::After | Cmd::Link | Cmd::Rename) }

fn items(s: &mut State, text: &str, chat: Option<&str>) -> Vec<Item> {
    let Some((word, rest)) = split(text) else { return vec![] };
    let word = word.to_lowercase();
    let here = |p: Place| p == Place::Any || (p == Place::Chat) == chat.is_some();
    if let Some(rest) = rest {
        let Some(c) = COMMANDS.iter().find(|c| c.name == word && here(c.place) && asks(c.cmd)) else { return vec![] };
        return choices(s, c.cmd, rest, chat);
    }
    let mut out: Vec<(u8, Item)> = COMMANDS.iter().filter(|c| here(c.place)).filter_map(|c| {
        let k = fits(&word, c.name, c.also);
        (k > 0).then(|| (k, item(c.ic, format!("/{}", c.name), c.help, if asks(c.cmd) { Act::Fill(format!("/{} ", c.name)) } else { Act::Do(c.cmd) })))
    }).collect();
    for k in s.skills.iter().filter(|k| !s.settings.disabled_skills.contains(&k.id())) {
        let token = tensile_core::skills::skill_token(k);
        let name = token.trim_start_matches('@');
        let f = fits(&word, name, "");
        if f > 0 { out.push((f, item(Ic::BookOpen, format!("/{name}"), first_line(&k.description), Act::Fill(format!("{token} "))))); }
    }
    // The sort keeps the lists' own order within a rank: commands, then skills.
    out.sort_by_key(|(k, _)| std::cmp::Reverse(*k));
    out.into_iter().map(|(_, i)| i).take(60).collect()
}

/// The choices of a command that wants one.
fn choices(s: &mut State, c: Cmd, rest: &str, chat: Option<&str>) -> Vec<Item> {
    let q = rest.trim().to_lowercase();
    let agent = match chat {
        Some(id) => s.follow_agent.get(id).cloned().or_else(|| s.runs.iter().filter(|r| r.thread() == id).max_by_key(|r| r.started_at).map(|r| r.agent.id.clone())),
        None => views::composer::current(s),
    };
    let mut out: Vec<Item> = match c {
        Cmd::Model => s.available_agents().map(|a| Item { family: Some(a.family.clone()), on: Some(&a.id) == agent.as_ref(), ..item(Ic::Bot, a.short_name(), if a.family == a.short_name() { String::new() } else { a.family.clone() }, Act::Model(a.id.clone())) }).collect(),
        Cmd::Effort => {
            let Some(a) = s.agent(agent.as_deref()).cloned() else { return vec![] };
            let now = s.settings.effort_for(&a);
            let list: Vec<Item> = a.efforts.iter().map(|e| Item { on: now.as_ref() == Some(e), ..item(Ic::Bulb, effort::title(e), a.short_name(), Act::Effort(a.id.clone(), e.clone())) }).collect();
            if list.is_empty() { return vec![item(Ic::Info, format!("{} has no effort levels", a.short_name()), "", Act::Fill(String::new()))]; }
            list
        }
        Cmd::Permissions => PermissionMode::ALL.into_iter().map(|m| Item { on: s.settings.permission == m, ..item(Ic::Shield, m.title(), m.explanation(), Act::Permission(m)) }).collect(),
        Cmd::Plugins => s.settings.connectors.iter().map(|k| Item { on: k.enabled, ..item(Ic::Plug, k.name.clone(), if k.enabled { "On. Pick it to turn it off" } else { "Off. Pick it to turn it on" }, Act::Connector(k.id.clone())) })
            .chain(std::iter::once(item(Ic::Plus, "Add or edit connectors", "Opens Connectors", Act::Connectors))).collect(),
        Cmd::After => {
            let list: Vec<Item> = s.followable().into_iter().map(|(id, name)| item(Ic::Clock, name, if id.starts_with("next-") { "Waiting itself, so this starts after it" } else { "Working now" }, Act::After(id))).collect();
            if list.is_empty() { return vec![item(Ic::Info, "No chat is working right now", "Start one first, then schedule the next", Act::Fill(String::new()))]; }
            list
        }
        Cmd::Link => {
            let me = chat.unwrap_or_default();
            let mine: Vec<String> = s.board().group_of(me).map(|g| g.chats.clone()).unwrap_or_default();
            let ids: Vec<String> = s.threads().into_iter().map(|t| t.id).filter(|i| i != me && !mine.contains(i)).collect();
            let list: Vec<Item> = ids.into_iter().filter_map(|id| Some(item(Ic::Link, s.chat_name(&id)?, s.board().group_of(&id).map(|g| format!("In {}", g.name)).unwrap_or_default(), Act::Link(id)))).collect();
            if list.is_empty() { return vec![item(Ic::Info, "No other chat to link with", "", Act::Fill(String::new()))]; }
            list
        }
        Cmd::Rename => return vec![if rest.trim().is_empty() { item(Ic::Pen, "Type the new name", "", Act::Fill("/rename ".into())) } else { item(Ic::Pen, format!("Rename to \"{}\"", rest.trim()), "", Act::Rename(rest.trim().into())) }],
        _ => vec![],
    };
    if !q.is_empty() { out.retain(|i| i.title.to_lowercase().contains(&q) || i.help.to_lowercase().contains(&q)); }
    // Never an empty list: the menu would close and Return would send the command to an agent as a message.
    if out.is_empty() { out.push(item(Ic::Info, if c == Cmd::Model && s.discovering { "Still looking for agents".to_string() } else { format!("Nothing here matches \"{}\"", rest.trim()) }, "", Act::Fill(format!("/{} ", COMMANDS.iter().find(|x| x.cmd == c).map_or("", |x| x.name))))); }
    out
}

fn mem(input: Id) -> Id { input.with("slash") }

/// Is a menu on screen? The app's own Esc shortcut leaves the key to it then.
pub fn is_open(ctx: &egui::Context) -> bool {
    let now = ctx.cumulative_pass_nr();
    ctx.data(|d| d.get_temp::<u64>(Id::new("slash-open"))).is_some_and(|at| now.saturating_sub(at) <= 2)
}

/// Before the box is drawn: what the menu lists for its text, taking the keys that drive the menu. A pick changes `text`.
pub fn keys(ui: &Ui, s: &mut State, text: &mut String, input: Id, chat: Option<&str>) -> Vec<Item> {
    let ctx = ui.ctx().clone();
    let id = mem(input);
    if !text.starts_with('/') { ctx.data_mut(|d| d.remove_temp::<String>(id.with("closed"))); return vec![]; }
    // Closed with Esc until the text changes. (egui drops the focus on Esc before anyone sees the key.)
    let was: String = ctx.data(|d| d.get_temp(id.with("text"))).unwrap_or_default();
    if ctx.data(|d| d.get_temp::<String>(id.with("closed"))).as_deref() == Some(text.as_str()) { return vec![]; }
    let list = items(s, text, chat);
    if list.is_empty() { return list; }
    let focused = ctx.memory(|m| m.has_focus(input));
    // A list of choices opens on the one in use.
    let first = if text.ends_with(' ') { list.iter().position(|i| i.on).unwrap_or(0) } else { 0 };
    let mut at: usize = if was == *text { ctx.data(|d| d.get_temp(id)).unwrap_or(0) } else { first };
    if was == *text && ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)) {
        ctx.data_mut(|d| d.insert_temp(id.with("closed"), text.clone()));
        ctx.memory_mut(|m| m.request_focus(input));
        return vec![];
    }
    let mut picked = false;
    if focused {
        ctx.input_mut(|i| {
            if i.consume_key(Modifiers::NONE, Key::ArrowDown) { at = (at + 1) % list.len(); }
            if i.consume_key(Modifiers::NONE, Key::ArrowUp) { at = (at + list.len() - 1) % list.len(); }
            picked = i.consume_key(Modifiers::NONE, Key::Enter) | i.consume_key(Modifiers::NONE, Key::Tab);
        });
    }
    at = at.min(list.len() - 1);
    ctx.data_mut(|d| { d.insert_temp(id, at); d.insert_temp(id.with("text"), text.clone()); });
    if picked { pick(&ctx, s, list[at].act.clone(), text, input, chat); return vec![]; }
    list
}

fn pick(ctx: &egui::Context, s: &mut State, act: Act, text: &mut String, input: Id, chat: Option<&str>) {
    *text = if let Act::Fill(t) = &act { t.clone() } else { String::new() };
    if !text.is_empty() {
        // The caret goes to the end of what was filled in.
        let mut st = egui::text_edit::TextEditState::load(ctx, input).unwrap_or_default();
        st.cursor.set_char_range(Some(egui::text::CCursorRange::one(egui::text::CCursor::new(text.chars().count()))));
        st.store(ctx, input);
    }
    ctx.memory_mut(|m| m.request_focus(input));
    ctx.request_repaint();
    run(s, act, chat);
}

fn run(s: &mut State, act: Act, chat: Option<&str>) {
    let go = |s: &mut State, to: Section| if to.needs_project() && s.workspace.is_none() { s.toast("Open a project first.", true) } else { s.section = to };
    match act {
        Act::Fill(_) => {}
        Act::Model(id) => match chat { Some(c) => { s.follow_agent.insert(c.into(), id); } None => { s.actor_id = Some(id.clone()); s.settings.default_agent_id = Some(id); } },
        Act::Effort(agent, level) => { s.settings.efforts.insert(agent, level); }
        Act::Permission(m) => s.settings.permission = m,
        Act::Connector(id) => {
            let Some(c) = s.settings.connectors.iter_mut().find(|c| c.id == id) else { return };
            c.enabled = !c.enabled;
            let line = format!("{} is {} for the next message.", c.name, if c.enabled { "on" } else { "off" });
            s.toast(line, false);
        }
        Act::Connectors => s.section = Section::Connectors,
        Act::After(id) => s.start_after = Some(id),
        Act::Link(id) => if let Some(c) = chat { s.link_chats(c, &id) },
        Act::Rename(name) => if let Some(root) = chat.and_then(|c| s.runs.iter().filter(|r| r.thread() == c).min_by_key(|r| r.started_at)).map(|r| r.id.clone()) { s.retitle(&root, name) },
        Act::Do(c) => match c {
            Cmd::New => s.new_chat(),
            Cmd::Tasks => if s.workspace.is_some() { s.ov.tasks = true } else { s.toast("Open a project first.", true) },
            Cmd::Activity => go(s, Section::Runs),
            Cmd::Usage => { s.section = Section::Library; s.library_tab = LibraryTab::Usage; }
            Cmd::Resets => s.open_resets(),
            Cmd::Skills => { s.section = Section::Library; s.library_tab = LibraryTab::Skills; }
            Cmd::Unlink => if let Some(c) = chat { s.unlink_chat(c) },
            // It adds a run, and the chat on screen is drawn from run indices: next frame.
            Cmd::Compact => if let Some(c) = chat.map(String::from) { s.later(move |s| { s.compact_thread(&c, None); }) },
            Cmd::Stop => if let Some(c) = chat { s.stop_thread(c) },
            Cmd::Changes => go(s, Section::Changes),
            Cmd::Files => s.show_explorer = !s.show_explorer,
            Cmd::Terminal => { s.show_terminal = !s.show_terminal; s.terminal_focus = s.show_terminal; }
            Cmd::Run => if s.workspace.is_some() { s.start_dev_server() } else { s.toast("Open a project first.", true) },
            Cmd::Pet => s.ov.pet = true,
            Cmd::Settings => s.section = Section::Settings,
            Cmd::Help => s.ov.guide = true,
            Cmd::After | Cmd::Model | Cmd::Effort | Cmd::Permissions | Cmd::Plugins | Cmd::Link | Cmd::Rename => {}
        },
    }
}

const ROW: f32 = 32.0;

/// After the box is drawn: the menu, over the box (`above`) or under it.
#[allow(clippy::too_many_arguments)]
pub fn show(ui: &Ui, s: &mut State, list: &[Item], text: &mut String, input: Id, chat: Option<&str>, card: Rect, above: bool) {
    let ctx = ui.ctx().clone();
    let id = mem(input);
    let pass = ctx.cumulative_pass_nr(); // read first: the context can't be asked from inside data_mut
    ctx.data_mut(|d| d.insert_temp(Id::new("slash-open"), pass));
    let at: usize = ctx.data(|d| d.get_temp(id)).unwrap_or(0);
    let screen = ctx.content_rect().shrink(10.0);
    let room = if above { card.top() - 8.0 - screen.top() } else { screen.bottom() - card.bottom() - 8.0 };
    let tall = (list.len().min(8) as f32 * ROW).min((room - 14.0).max(3.0 * ROW));
    let mut hit = None;
    egui::Area::new(id.with("menu")).order(egui::Order::Foreground).pivot(if above { egui::Align2::LEFT_BOTTOM } else { egui::Align2::LEFT_TOP })
        .fixed_pos(if above { card.left_top() - vec2(0.0, 8.0) } else { card.left_bottom() + vec2(0.0, 8.0) }).show(&ctx, |ui| {
        views::popup_frame().show(ui, |ui| {
            let width = card.width().min(640.0) - 12.0;
            ui.set_width(width);
            let moved = ui.input(|i| i.pointer.delta() != egui::Vec2::ZERO);
            let shown = id.with("shown");
            let last: usize = ui.data(|d| d.get_temp(shown)).unwrap_or(usize::MAX);
            // Without the least height the list keeps the size of the shorter one shown before it.
            egui::ScrollArea::vertical().max_height(tall).min_scrolled_height(tall).auto_shrink([false, true]).show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                for (i, it) in list.iter().enumerate() {
                    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), ROW), Sense::click());
                    if i == at && last != at { resp.scroll_to_me(None); }
                    if !ui.is_rect_visible(rect) { continue; }
                    let p = ui.painter();
                    if i == at { p.rect_filled(rect, CornerRadius::same(8), LIFT); }
                    let mark = pos2(rect.left() + 18.0, rect.center().y);
                    match &it.family { Some(f) => views::provider_mark(p, Rect::from_center_size(mark, vec2(18.0, 18.0)), f), None => icons::at(p, mark, 14.0, it.ic, if i == at { TEXT } else { TEXT3 }) }
                    let line = |ui: &Ui, words: &str, font, color, wide: f32| { let mut j = w::job(words, font, color, 0.0); j.wrap.max_width = wide.max(30.0); j.wrap.max_rows = 1; j.wrap.break_anywhere = true; ui.fonts_mut(|f| f.layout_job(j)) };
                    let name = line(ui, &it.title, t::ui_m(12.5), TEXT, rect.width() * 0.52);
                    let from = (rect.left() + 38.0 + name.size().x + 14.0).max(rect.left() + 190.0);
                    let help = line(ui, &it.help, t::ui(11.5), TEXT4, rect.right() - from - if it.on { 30.0 } else { 10.0 });
                    p.galley(pos2(rect.left() + 38.0, rect.center().y - name.size().y / 2.0), name, TEXT);
                    p.galley(pos2(from, rect.center().y - help.size().y / 2.0), help, TEXT4);
                    if it.on { icons::at(p, pos2(rect.right() - 15.0, rect.center().y), 12.0, Ic::Check, TEXT); }
                    if resp.hovered() { ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand); if moved { ui.data_mut(|d| d.insert_temp(id, i)); } }
                    if resp.clicked() { hit = Some(it.act.clone()); }
                }
            });
            ui.data_mut(|d| d.insert_temp(shown, at));
        });
    });
    if let Some(a) = hit { pick(&ctx, s, a, text, input, chat); }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_command_line_opens_the_menu() {
        assert_eq!(split("/"), Some(("", None)));
        assert_eq!(split("/model op us"), Some(("model", Some("op us"))));
        assert!(split("say /model").is_none() && split("/usr/bin\nis gone").is_none());
    }

    #[test]
    fn names_fit_by_what_was_typed_and_never_loosely() {
        assert_eq!([fits("usage", "usage", ""), fits("us", "usage", ""), fits("limits", "usage", "limits tokens"), fits("", "x", "")], [3, 2, 1, 2]);
        // "/usr" and "/users/me" are paths someone wrote, not commands.
        for path in ["usr", "users/me", "tmp"] { assert!(COMMANDS.iter().all(|c| fits(path, c.name, c.also) == 0), "{path}"); }
    }

    #[test]
    fn command_names_are_unique() {
        let mut n: Vec<&str> = COMMANDS.iter().map(|c| c.name).collect();
        n.sort_unstable();
        n.dedup();
        assert_eq!(n.len(), COMMANDS.len());
    }
}
