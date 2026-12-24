//! "How Tensile works" sheet (Guide.swift): a getting-started checklist, where things are, the words you'll see
//! and the shortcuts. Opens from the sidebar (?), ⌘/ and the palette.
use crate::state::{Section, State};
use crate::theme::{self as t, *};
use crate::widgets as w;
use eframe::egui::{self, pos2, vec2, Align2, Color32, CornerRadius, Id, Sense, Ui};
use tensile_core::RunKind;

const SECTIONS: [(Section, &str); 7] = [
    (Section::Home, "Start here. Type a prompt and press Send: it goes to the agent exactly as you wrote it and opens a chat. Reply in the chat to correct or continue it. Several chats can run at once. The map shows your project: blue files aren't committed yet, and a working agent's logo sits on the file it is using."),
    (Section::Changes, "Every file the agents changed, line by line. Tick files to stage them, write a message, commit, push and pull."),
    (Section::Pulls, "Pull requests on GitHub for this project: open one for your work, read its diff, review it, check it out or merge it."),
    (Section::Runs, "The full record of each agent run: prompt, output, thinking, tool calls, files, tokens, time and cost."),
    (Section::Library, "Skills grouped by job (frontend, backend, security, testing, production checks, bug fixing...), agent tools, models and usage limits."),
    (Section::Connectors, "MCP servers that let agents use GitHub, Notion, Linear, a database or your own program. Add one, run its tools by hand, then ask for it in a chat. Grok Bot is set up here too."),
    (Section::Settings, "Permissions, magnification, API keys, Browser and Computer control, memory, and where projects are saved."),
];

const TERMS: [(&str, &str); 10] = [
    ("Project", "A folder on your Mac. Agents read and write code there."),
    ("Chat", "One conversation with an agent: your message, its work, and every reply after it. The model name is shown on each."),
    ("@skills", "Agents load the skills a task needs on their own. Type @ to hand one over yourself (@anti-slop-web-design) or a whole category (@frontend, @bugfix)."),
    ("Needs input", "The agent stopped to ask instead of guessing. Answer in your own words next to the original request."),
    ("Agent / model", "Who does a task: a coding agent like Claude Code or Codex, a local model, or a cloud API."),
    ("Effort", "How long a model thinks before it answers. Pick it beside the model; it is remembered for each model."),
    ("Run", "One agent working on one task. Everything it did is recorded."),
    ("Skill", "A written guide (SKILL.md) every agent can load. Agents write and improve skills as they learn."),
    ("Memory", "Short facts every agent sees in every chat. Agents add to it; edit it in Settings."),
    ("Commit / push / PR", "Save a snapshot of the code, send it to GitHub, and propose merging it."),
];

const SHORTCUTS: [(&str, &str); 9] = [
    ("⌘N", "New project"), ("⌘O", "Open a folder"), ("⇧⌘O", "Clone from GitHub"),
    ("⌘K", "Command palette: jump anywhere, search chats, skills and files"), ("↩", "Send a message (⇧↩ for a new line)"), ("⌘T", "New chat"),
    ("⌘B", "Show or hide files"), ("⌘/", "This guide"), ("⌘1–7", "Home, Changes, Pull requests, Runs, Library, Connectors, Cloud connect"),
];

struct Step { title: &'static str, detail: &'static str, done: bool, action: &'static str, go: u8 }

fn steps(s: &State) -> Vec<Step> {
    let first_task = s.runs.iter().filter(|r| r.kind == RunKind::Task).map(|r| r.started_at).min();
    let committed_after = first_task.is_some_and(|t| s.git_log.iter().any(|c| chrono::DateTime::parse_from_rfc3339(&c.date).map(|d| d > t).unwrap_or(false)));
    vec![
        Step { title: "Open or create a project", detail: "A folder on this Mac where the code is written.", done: s.workspace.is_some(), action: "New project", go: 0 },
        Step { title: "Type a prompt and send it", detail: "On Home, write what you want and press Send. The agent works in the project straight away.", done: s.runs.iter().any(|r| r.kind == RunKind::Task), action: "Write it", go: 1 },
        Step { title: "Run it on localhost", detail: "Press Run app (or type \"run it on localhost\"). Tensile installs, starts and opens it.", done: s.dev_state().is_some(), action: "Run app", go: 2 },
        Step { title: "Review the code and commit", detail: "Changes shows every line the agents wrote. Commit what you keep.", done: committed_after, action: "Review", go: 3 },
        Step { title: "Push or open a pull request", detail: "Send it to GitHub straight from Tensile.", done: s.git_status.as_ref().is_some_and(|g| g.upstream.is_some()) || !s.pr.list.is_empty(), action: "Pull requests", go: 4 },
    ]
}

fn getting_started(ui: &mut Ui, s: &mut State) {
    let hidden_id = Id::new("guide-checklist-hidden");
    if ui.data_mut(|d| d.get_persisted::<bool>(hidden_id)).unwrap_or(false) { return; }
    let list = steps(s);
    let done = list.iter().filter(|x| x.done).count();
    if done == list.len() { return; }
    let next = list.iter().position(|x| !x.done);
    let mut go = None;
    egui::Frame::new().fill(RAISED).corner_radius(CornerRadius::same(16)).inner_margin(egui::Margin::same(16)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.spacing_mut().item_spacing.y = 10.0;
        ui.horizontal(|ui| {
            w::label(ui, &format!("Getting started, {done} of {}", list.len()));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if w::icon(ui, "✕", 24.0, false).on_hover_text("Hide this checklist").clicked() { ui.data_mut(|d| d.insert_persisted(hidden_id, true)); }
            });
        });
        let (track, _) = ui.allocate_exact_size(vec2(ui.available_width(), 5.0), Sense::hover());
        ui.painter().rect_filled(track, CornerRadius::same(2), RAISED2);
        let frac = ui.ctx().animate_value_with_time(Id::new("guide-progress"), done as f32 / list.len() as f32, 0.3);
        ui.painter().rect_filled(egui::Rect::from_min_size(track.min, vec2((track.width() * frac).max(6.0), 5.0)), CornerRadius::same(2), MINT);
        ui.spacing_mut().item_spacing.y = 4.0;
        for (i, st) in list.iter().enumerate() {
            let is_next = Some(i) == next;
            egui::Frame::new().fill(if is_next { LIFT } else { Color32::TRANSPARENT }).corner_radius(CornerRadius::same(10))
                .inner_margin(egui::Margin::symmetric(8, if is_next { 8 } else { 4 })).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 12.0;
                    let (r, _) = ui.allocate_exact_size(vec2(26.0, 26.0), Sense::hover());
                    let fill = if st.done { mix(BASE, MINT, 0.14) } else if is_next { ACCENT } else { RAISED2 };
                    ui.painter().circle_filled(r.center(), 13.0, fill);
                    if st.done { ui.painter().text(r.center(), Align2::CENTER_CENTER, "✓", t::ui_b(12.0), MINT); }
                    else { ui.painter().text(r.center(), Align2::CENTER_CENTER, (i + 1).to_string(), t::mono_m(10.5), if is_next { INK } else { TEXT2 }); }
                    let tw = ui.available_width() - if is_next { 140.0 } else { 0.0 };
                    ui.allocate_ui_with_layout(vec2(tw, 10.0), egui::Layout::top_down(egui::Align::Min), |ui| {
                        ui.spacing_mut().item_spacing.y = 1.0;
                        let title = egui::RichText::new(st.title).font(if is_next { t::ui_b(12.5) } else { t::ui(12.5) }).color(if st.done { TEXT3 } else { TEXT });
                        ui.add(egui::Label::new(if st.done { title.strikethrough() } else { title }));
                        if is_next { w::wrap(ui, st.detail, t::ui(11.5), TEXT2); }
                    });
                    if is_next { ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| { if w::primary(ui, st.action, true).clicked() { go = Some(st.go); } }); }
                });
            });
        }
    });
    if let Some(gid) = go {
        s.ov.guide = false;
        match gid {
            0 => s.show_new_project = true,
            1 => { s.section = Section::Home; s.selected_thread = None; s.focus_composer = true; }
            2 => { s.section = Section::Home; s.start_dev_server(); }
            3 => s.section = Section::Changes,
            _ => s.section = Section::Pulls,
        }
    }
}

pub fn show(ctx: &egui::Context, s: &mut State) {
    if !s.ov.guide { return; }
    let mut close = false;
    let resp = egui::Modal::new(Id::new("guide")).backdrop_color(Color32::from_black_alpha(120))
        .frame(egui::Frame::new().fill(SHELL).corner_radius(CornerRadius::same(18))).show(ctx, |ui| {
        ui.set_width(640.0);
        ui.set_max_height(680.0);
        egui::Frame::new().inner_margin(egui::Margin::same(22)).show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.allocate_ui_with_layout(vec2(ui.available_width() - 100.0, 10.0), egui::Layout::top_down(egui::Align::Min), |ui| {
                    ui.spacing_mut().item_spacing.y = 4.0;
                    w::text(ui, "How Tensile works", t::display(22.0), TEXT);
                    w::wrap(ui, "Chat, review, commit, pull request. Your message goes to the agent exactly as typed.", t::ui(12.0), TEXT2);
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| { if w::primary(ui, "Done", true).clicked() { close = true; } });
            });
        });
        egui::ScrollArea::vertical().id_salt("guide-scroll").max_height(590.0).auto_shrink([false, true]).show(ui, |ui| {
            egui::Frame::new().inner_margin(egui::Margin { left: 22, right: 22, top: 0, bottom: 24 }).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.spacing_mut().item_spacing.y = 14.0;
                getting_started(ui, s);
                w::label(ui, "Where things are");
                ui.spacing_mut().item_spacing.y = 8.0;
                for (sec, text) in SECTIONS {
                    let resp = egui::Frame::new().fill(RAISED).corner_radius(CornerRadius::same(14)).inner_margin(egui::Margin::same(12)).show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal_top(|ui| {
                            ui.spacing_mut().item_spacing.x = 14.0;
                            let (r, _) = ui.allocate_exact_size(vec2(32.0, 32.0), Sense::hover());
                            ui.painter().rect_filled(r, soft(32.0, 12.0), LIFT);
                            if let Some(ic) = crate::icons::from_glyph(sec.glyph()) { crate::icons::at(ui.painter(), r.center(), 16.0, ic, TEXT); }
                            ui.allocate_ui_with_layout(vec2(ui.available_width() - 28.0, 10.0), egui::Layout::top_down(egui::Align::Min), |ui| {
                                ui.set_width(ui.available_width());
                                ui.spacing_mut().item_spacing.y = 3.0;
                                ui.horizontal(|ui| { w::text(ui, sec.title(), t::ui_b(13.0), TEXT); w::text(ui, sec.shortcut(), t::mono(10.0), TEXT3); });
                                w::wrap(ui, text, t::ui(12.0), TEXT2);
                            });
                            let (ar, _) = ui.allocate_exact_size(vec2(14.0, 32.0), Sense::hover());
                            ui.painter().text(pos2(ar.center().x, ar.top() + 16.0), Align2::CENTER_CENTER, "›", t::ui(13.0), TEXT3);
                        });
                    }).response.interact(Sense::click());
                    if resp.hovered() { ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand); }
                    if resp.clicked() && !(sec.needs_project() && s.workspace.is_none()) { s.section = sec; close = true; }
                }
                ui.add_space(6.0);
                w::label(ui, "Words you'll see");
                for (k, v) in TERMS {
                    ui.horizontal_top(|ui| {
                        ui.spacing_mut().item_spacing.x = 12.0;
                        let (r, _) = ui.allocate_exact_size(vec2(150.0, 16.0), Sense::hover());
                        ui.painter().text(r.left_center(), Align2::LEFT_CENTER, k, t::ui_b(12.0), WARM);
                        w::wrap(ui, v, t::ui(12.0), TEXT2);
                    });
                }
                ui.add_space(6.0);
                w::label(ui, "Shortcuts");
                ui.spacing_mut().item_spacing.y = 6.0;
                for (k, v) in SHORTCUTS {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 12.0;
                        let (r, _) = ui.allocate_exact_size(vec2(60.0, 16.0), Sense::hover());
                        ui.painter().text(r.left_center(), Align2::LEFT_CENTER, k, t::mono_m(11.0), TEXT);
                        w::text(ui, v, t::ui(12.0), TEXT2);
                    });
                }
            });
        });
    });
    if close || resp.should_close() { s.ov.guide = false; }
}
