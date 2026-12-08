//! Chat input (Return sends, Shift+Return adds a line), @skill suggestions, the skill picker, attachment chips,
//! the permission indicator and the Home composer card (ChatInput.swift, SkillMentionViews.swift, ComposerCard).
use crate::bridge::{self, g};
use crate::state::{Section, State};
use crate::theme::{self as t, *};
use crate::views;
use crate::widgets as w;
use eframe::egui::{self, vec2, CornerRadius, Id, Key, KeyboardShortcut, Modifiers, Sense, Ui};
use tensile_core as tc;
use tc::skills::SkillCategory;
use tc::PermissionMode;

/// Multiline input; returns true when the user pressed Return (without Shift) to send.
pub fn chat_input(ui: &mut Ui, id: Id, text: &mut String, hint: &str, font_size: f32, min_h: f32, max_h: f32, focus: bool) -> bool {
    let rows = (min_h / (font_size * 1.45)).max(1.0) as usize;
    let mut send = false;
    egui::ScrollArea::vertical().id_salt(id.with("scroll")).max_height(max_h).auto_shrink([false, true]).show(ui, |ui| {
        let edit = egui::TextEdit::multiline(text).id(id).font(t::ui(font_size)).text_color(TEXT)
            .hint_text(egui::RichText::new(hint).font(t::ui(font_size)).color(TEXT4))
            .frame(false).desired_rows(rows).desired_width(f32::INFINITY).lock_focus(true)
            .return_key(KeyboardShortcut::new(Modifiers::SHIFT, Key::Enter));
        let r = ui.add(edit);
        if focus { r.request_focus(); }
        if r.has_focus() && ui.input(|i| i.key_pressed(Key::Enter) && !i.modifiers.shift && !i.modifiers.alt) { send = true; }
    });
    send
}

/// Chips under the input for the partial `@token` being typed; clicking completes it.
pub fn mention_strip(ui: &mut Ui, s: &State, text: &mut String, input_id: Id) {
    let Some(Some(partial)) = g("skills::trailing_partial", || tc::skills::trailing_partial(text)) else { return };
    let skills = s.skills.clone();
    let Some(sugg) = g("skills::suggestions_for", || tc::skills::suggestions_for(&partial, &skills, 8)) else { return };
    if sugg.is_empty() { return; }
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
        for sg in sugg {
            let label = format!("{}  {}", sg.token, sg.title);
            let r = pill(ui, &label, if sg.is_category { WARM } else { TEXT2 });
            if r.clicked() {
                if let Some(nt) = g("skills::complete", || tc::skills::complete(text, &sg.token)) { *text = nt; }
                ui.ctx().memory_mut(|m| m.request_focus(input_id));
            }
        }
    });
}

/// "Using: …" line naming the skills and categories the message mentions.
pub fn mention_summary(ui: &mut Ui, s: &State, text: &str) {
    if !text.contains('@') { return; }
    let Some(m) = g("skills::parse_mentions", || tc::skills::parse_mentions(text, &s.skills)) else { return };
    if m.is_empty() && m.unknown.is_empty() { return; }
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        if !m.is_empty() { w::text(ui, "Uses", t::ui(11.0), TEXT3); }
        for sk in &m.skills { w::chip(ui, &sk.name, TEXT2, false); }
        for c in &m.categories { w::chip(ui, &crate::state::cat_title(*c), WARM, false); }
        for u in &m.unknown { w::chip(ui, &format!("{u}?"), AMBER, false); }
    });
}

fn pill(ui: &mut Ui, label: &str, color: egui::Color32) -> egui::Response {
    let g = w::galley(ui, label, t::ui(11.0), color, 0.0);
    let (rect, resp) = ui.allocate_exact_size(g.size() + vec2(18.0, 8.0), Sense::click());
    ui.painter().rect_filled(rect, soft(rect.height(), 26.0), if resp.hovered() { LIFT } else { RAISED2 });
    ui.painter().galley(rect.center() - g.size() / 2.0, g, color);
    if resp.hovered() { ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand); }
    resp
}

/// "@" button: a popup of skill categories and skills; picking one inserts its token.
pub fn skill_picker(ui: &mut Ui, s: &State, id: Id, text: &mut String) {
    let r = w::icon(ui, "@", 28.0, false).on_hover_text("Use a skill or a skill category (@ in the message)");
    let mut pick: Option<String> = None;
    egui::Popup::from_toggle_button_response(&r).id(id).width(300.0).frame(views::popup_frame())
        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
            ui.set_width(290.0);
            egui::ScrollArea::vertical().max_height(360.0).show(ui, |ui| {
                w::eyebrow(ui, "Categories");
                for c in SkillCategory::ALL {
                    let n = s.skills.iter().filter(|k| s.skill_category(k) == c && !s.settings.disabled_skills.contains(&k.id())).count();
                    if n == 0 { continue; }
                    if views::menu_row(ui, "#", &format!("{}  ({n})", crate::state::cat_title(c)), false).clicked() {
                        pick = g("skills::category_token", || tc::skills::category_token(c)).or_else(|| Some(format!("@{}", crate::state::cat_raw(c))));
                    }
                }
                ui.add_space(6.0);
                w::eyebrow(ui, "Skills");
                for k in s.skills.iter().filter(|k| !s.settings.disabled_skills.contains(&k.id())) {
                    if views::menu_row(ui, "◆", &k.name, false).on_hover_text(&k.description).clicked() {
                        pick = g("skills::skill_token", || tc::skills::skill_token(k)).or_else(|| Some(format!("@{}", k.folder)));
                    }
                }
                if s.skills.is_empty() { w::text(ui, "No skills installed.", t::ui(12.0), TEXT3); }
            });
        });
    if let Some(tok) = pick {
        *text = g("skills::insert", || tc::skills::insert(&tok, text)).unwrap_or_else(|| format!("{} {tok} ", text.trim_end()).trim_start().to_string());
        egui::Popup::close_id(ui.ctx(), id);
    }
}

/// The permission mode as a small capsule; the popup switches it.
pub fn permission_indicator(ui: &mut Ui, s: &mut State, id: Id) {
    let p = s.settings.permission;
    let color = if p == PermissionMode::FullAuto { AMBER } else if p == PermissionMode::ReadOnly { SKY } else { TEXT2 };
    let label = format!("◉ {}", p.title());
    let g = w::galley(ui, &label, t::ui(11.0), color, 0.0);
    let (rect, resp) = ui.allocate_exact_size(g.size() + vec2(18.0, 10.0), Sense::click());
    ui.painter().rect_filled(rect, soft(rect.height(), 26.0), if resp.hovered() { LIFT } else { RAISED2 });
    ui.painter().galley(rect.center() - g.size() / 2.0, g, color);
    let resp = resp.on_hover_text(p.explanation());
    egui::Popup::from_toggle_button_response(&resp).id(id).width(320.0).frame(views::popup_frame())
        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
            ui.set_width(310.0);
            for m in PermissionMode::ALL {
                if views::menu_row(ui, if m == PermissionMode::FullAuto { "!" } else { "◉" }, m.title(), m == p).on_hover_text(m.explanation()).clicked() {
                    s.settings.permission = m;
                    egui::Popup::close_id(ui.ctx(), id);
                }
            }
            ui.add_space(4.0);
            w::wrap(ui, s.settings.permission.explanation(), t::ui(10.5), TEXT3);
        });
}

pub fn attachment_chips(ui: &mut Ui, s: &mut State) {
    if s.composer_attachments.is_empty() { return; }
    let mut remove = None;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
        for (i, f) in s.composer_attachments.iter().enumerate() {
            let name = f.file_name().map(|x| x.to_string_lossy().to_string()).unwrap_or_default();
            let size = std::fs::metadata(f).map(|m| m.len() as i64).unwrap_or(0);
            // A Frame doesn't wrap on its own: break the row first when the chip won't fit.
            let shown = views::cut(&name, 40);
            let chip_w = 18.0 + 3.0 * 6.0 + w::galley(ui, kind_glyph(f), t::ui(10.5), TEXT2, 0.0).size().x
                + w::galley(ui, shown, t::ui(11.5), TEXT, 0.0).size().x + w::galley(ui, &bridge::fmt_bytes(size), t::mono(9.0), TEXT3, 0.0).size().x
                + w::galley(ui, "✕", t::ui_b(9.0), TEXT3, 0.0).size().x;
            if ui.available_size_before_wrap().x < chip_w && ui.cursor().left() > ui.max_rect().left() + 1.0 { ui.end_row(); }
            egui::Frame::new().fill(RAISED2).corner_radius(CornerRadius::same(9)).inner_margin(egui::Margin::symmetric(9, 4)).show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    w::text(ui, kind_glyph(f), t::ui(10.5), TEXT2);
                    w::text(ui, views::cut(&name, 40), t::ui(11.5), TEXT).on_hover_text(f.to_string_lossy());
                    w::text(ui, bridge::fmt_bytes(size), t::mono(9.0), TEXT3);
                    if w::link(ui, "✕", t::ui_b(9.0), TEXT3).on_hover_text("Remove").clicked() { remove = Some(i); }
                });
            });
        }
    });
    if let Some(i) = remove { s.composer_attachments.remove(i); }
}

fn kind_glyph(p: &std::path::Path) -> &'static str {
    match p.extension().map(|e| e.to_string_lossy().to_lowercase()).as_deref() {
        Some("png" | "jpg" | "jpeg" | "gif" | "webp" | "heic") => "▣",
        Some("mp4" | "mov" | "m4v" | "webm") => "▶",
        Some("pdf") => "▤",
        Some("xlsx" | "xls" | "csv" | "numbers") => "▦",
        Some("pptx" | "ppt" | "key") => "▭",
        _ => "▢",
    }
}

/// Where the prompt runs: the open project, a new folder, a recent project, or new/open/clone.
pub fn project_menu(ui: &mut Ui, s: &mut State, id: Id) {
    let new_project = s.workspace.is_none() || s.composer_new_project;
    let name = if new_project { "New project".to_string() } else { s.workspace.as_ref().and_then(|w| w.file_name()).map(|x| x.to_string_lossy().to_string()).unwrap_or_default() };
    let label = format!("{}  {}  ⇕", if new_project { "+" } else { "▢" }, name);
    let g = w::galley(ui, &label, t::ui_m(11.5), TEXT2, 0.0);
    let (rect, resp) = ui.allocate_exact_size(g.size() + vec2(20.0, 10.0), Sense::click());
    ui.painter().rect_filled(rect, soft(rect.height(), 26.0), if resp.hovered() { LIFT } else { RAISED2 });
    ui.painter().galley(rect.center() - g.size() / 2.0, g, TEXT2);
    if resp.hovered() { ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand); }
    let hover = if new_project { format!("A new folder in {} named after the prompt", bridge::tilde(&crate::bridge::SettingsIo::projects_any(&s.settings).to_string_lossy())) }
        else { s.workspace.as_ref().map(|w| bridge::tilde(&w.to_string_lossy())).unwrap_or_default() };
    let resp = resp.on_hover_text(hover);
    egui::Popup::from_toggle_button_response(&resp).id(id).width(270.0).frame(views::popup_frame())
        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
            ui.set_width(260.0);
            let mut close = false;
            if let Some(ws) = s.workspace.clone() {
                let n = ws.file_name().map(|x| x.to_string_lossy().to_string()).unwrap_or_default();
                if views::menu_row(ui, "▢", &n, !s.composer_new_project).clicked() { s.composer_new_project = false; close = true; }
                if views::menu_row(ui, "+", "New folder for this prompt", s.composer_new_project).clicked() { s.composer_new_project = true; close = true; }
            }
            let cur = s.workspace.as_ref().map(|w| w.to_string_lossy().to_string());
            let recents: Vec<String> = s.settings.recent_workspaces.iter().filter(|p| std::path::Path::new(p).is_dir() && Some(*p) != cur.as_ref()).take(8).cloned().collect();
            if !recents.is_empty() {
                ui.add_space(4.0);
                w::text(ui, "  Recent", t::ui(10.5), TEXT3);
                for p in recents {
                    let n = std::path::Path::new(&p).file_name().map(|x| x.to_string_lossy().to_string()).unwrap_or(p.clone());
                    if views::menu_row(ui, "◷", &n, false).on_hover_text(bridge::tilde(&p)).clicked() { let p: std::path::PathBuf = p.into(); s.later(move |s| s.open_workspace(p)); close = true; }
                }
            }
            ui.add_space(2.0);
            w::hairline(ui);
            ui.add_space(2.0);
            if views::menu_row(ui, "⊞", "New project…", false).clicked() { s.show_new_project = true; close = true; }
            if views::menu_row(ui, "▢", "Open folder…", false).clicked() { close = true; s.choose_workspace(); }
            if views::menu_row(ui, "↓", "Clone from GitHub…", false).clicked() { s.show_clone = true; close = true; }
            if s.workspace.is_some() && views::menu_row(ui, "✕", "Close project", false).clicked() { s.later(|s| s.close_workspace()); close = true; }
            if close { egui::Popup::close_id(ui.ctx(), id); }
        });
}

/// The Home composer card.
pub fn composer_card(ui: &mut Ui, s: &mut State) {
    let new_project = s.workspace.is_none() || s.composer_new_project;
    let input_id = Id::new("composer-input");
    let hovering_files = ui.ctx().input(|i| !i.raw.hovered_files.is_empty());
    let frame = egui::Frame::new().fill(RAISED).corner_radius(CornerRadius::same(18))
        .stroke(if hovering_files { egui::Stroke::new(1.5_f32, ACCENT) } else { egui::Stroke::NONE })
        .shadow(egui::epaint::Shadow { offset: [0, 10], blur: 26, spread: 0, color: egui::Color32::from_black_alpha(90) });
    frame.show(ui, |ui| {
        ui.set_width(ui.available_width());
        egui::Frame::new().inner_margin(egui::Margin { left: 16, right: 16, top: 14, bottom: 6 }).show(ui, |ui| {
            let hint = if new_project { "A habit tracker with 30-day streaks that works well on a phone" } else { "Ask anything, or describe the change  (@ picks a skill)" };
            let focus = std::mem::take(&mut s.focus_composer);
            let mut text = std::mem::take(&mut s.composer);
            let send = chat_input(ui, input_id, &mut text, hint, 15.0, 76.0, 240.0, focus);
            mention_strip(ui, s, &mut text, input_id);
            s.composer = text;
            if send {
                if s.composer.trim().ends_with('\n') { s.composer = s.composer.trim_end().to_string(); }
                if !s.composer.trim().is_empty() { s.start_direct(); }
            }
        });
        if !s.composer_attachments.is_empty() {
            egui::Frame::new().inner_margin(egui::Margin { left: 12, right: 12, top: 0, bottom: 8 }).show(ui, |ui| attachment_chips(ui, s));
        }
        egui::Frame::new().inner_margin(egui::Margin { left: 12, right: 12, top: 2, bottom: 12 }).show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                if w::icon(ui, "⎘", 28.0, false).on_hover_text("Attach photos, videos, PDFs, Word, Excel or PowerPoint files (or drop them here)").clicked() { s.pick_attachments(); }
                let mut text = std::mem::take(&mut s.composer);
                skill_picker(ui, s, Id::new("composer-skills"), &mut text);
                s.composer = text;
                project_menu(ui, s, Id::new("composer-project"));
                permission_indicator(ui, s, Id::new("composer-permission"));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let empty = s.composer.trim().is_empty();
                    if w::primary(ui, "Send", !empty).on_hover_text("Return sends, Shift+Return adds a new line").clicked() { s.start_direct(); }
                    // The picked agent, else the suggestion for this prompt, else the default (AppStore.actor(for:)).
                    let cur = s.agent(s.actor_id.as_deref()).filter(|a| a.available).map(|a| a.id.clone())
                        .or_else(|| s.sug.result.as_ref().filter(|_| !s.composer.trim().is_empty()).map(|x| x.agent_id.clone()))
                        .or_else(|| s.actor().map(|a| a.id.clone()));
                    if let Some(a) = views::agent_menu(ui, s, Id::new("composer-agent"), cur.as_deref(), "Choose agent") {
                        s.actor_id = Some(a.id.clone());
                        s.settings.default_agent_id = Some(a.id);
                    }
                    if s.discovering { w::thinking_orb(ui, 16.0, w::OrbState::Searching, Some(ACCENT)).on_hover_text("Looking for agents…"); }
                });
            });
        });
        s.tick_suggestion();
        let has_mentions = s.composer.contains('@');
        let sugg = if s.composer.trim().is_empty() { None } else { s.sug.result.clone() };
        if has_mentions || sugg.is_some() || s.sug.pending {
            egui::Frame::new().inner_margin(egui::Margin { left: 16, right: 16, top: 0, bottom: 12 }).show(ui, |ui| {
                let text = s.composer.clone();
                mention_summary(ui, s, &text);
                if let Some(sg) = sugg { suggestion_line(ui, s, &sg); }
            });
        }
    });
    let _ = Section::Home;
}

/// Why the agent for this prompt was chosen (SuggestionLine in DashboardView.swift): the suggested agent and the
/// advisor's reason, with "Use it" to go back to the suggestion after a manual pick.
pub fn suggestion_line(ui: &mut Ui, s: &mut State, sg: &crate::features::Sugg) {
    let Some(a) = s.agent(Some(&sg.agent_id)).cloned() else { return };
    let overridden = s.actor_id.is_some() && !s.agrees(sg, s.actor_id.as_deref());
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        w::text(ui, if sg.is_local { "▭" } else { "›_" }, t::mono_m(10.0), TEXT3).on_hover_text(if sg.is_local { "Runs on this Mac" } else { "Agent CLI or cloud model" });
        let c = agent_color(&a.family);
        let label = if overridden { format!("Suggested: {}", a.short_name()) } else { a.short_name() };
        let g = w::galley(ui, &label, t::ui_m(11.0), c, 0.0);
        let (rect, _) = ui.allocate_exact_size(g.size() + vec2(14.0, 6.0), Sense::hover());
        ui.painter().rect_filled(rect, soft(rect.height(), 26.0), mix(BASE, c, 0.12));
        ui.painter().galley(rect.center() - g.size() / 2.0, g, c);
        if let Some(size) = sg.size { if let Some(st) = g_title(size) { if !sg.reason.to_lowercase().starts_with(st.trim_end_matches(" task")) { w::text(ui, st, t::mono(9.0), TEXT4); } } }
        let avail = ui.available_width() - if overridden { 60.0 } else { 0.0 };
        ui.allocate_ui(vec2(avail.max(80.0), 16.0), |ui| { w::clamp(ui, &sg.reason, t::ui(11.0), TEXT3, 2).on_hover_text(&sg.reason); });
        if overridden && w::link(ui, "Use it", t::ui_m(11.0), TEXT).clicked() { s.actor_id = None; }
    });
}

fn g_title(size: tc::advisor::TaskSize) -> Option<String> {
    g("advisor::TaskSize::title", || size.title().to_lowercase()).map(|t| format!("{t} task"))
}
