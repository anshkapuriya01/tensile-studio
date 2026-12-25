//! Command palette (CommandPalette in SettingsView.swift), ⌘K or ⇧⌘P: fuzzy search over actions, sections, chats,
//! skills, agents, recent projects and files. ↑/↓ move, Return runs, Esc or a click outside closes.
use crate::bridge;
use crate::state::{LibraryTab, Section, State};
use crate::theme::{self as t, *};
use crate::widgets as w;
use eframe::egui::{self, pos2, vec2, Align2, Color32, CornerRadius, Id, Key, Modifiers, Sense};

#[derive(Clone)]
enum Act {
    NewChat, NewProject, OpenFolder, Clone, RunApp, ToggleExplorer, ToggleTerminal, Go(Section), Library(LibraryTab), Rescan, Guide, FirstRun,
    Pull, Push, NewPr, Publish, CloseProject, Tasks, Pet, Resets, Thread(String), Skill(String), Agent(String), Workspace(String), File(String),
}

#[derive(Clone)]
struct Item { title: String, detail: String, glyph: &'static str, group: &'static str, act: Act }

fn item(title: impl Into<String>, detail: impl Into<String>, glyph: &'static str, group: &'static str, act: Act) -> Item {
    Item { title: title.into(), detail: detail.into(), glyph, group, act }
}

/// Subsequence match of `q` in `hay` (both lowercase); higher is better. Word starts, runs of consecutive
/// characters and an early first match score more.
pub fn fuzzy(q: &str, hay: &str) -> Option<i32> {
    if q.is_empty() { return Some(0); }
    let h: Vec<char> = hay.chars().collect();
    let mut score = 0i32;
    let mut hi = 0usize;
    let mut prev: Option<usize> = None;
    for qc in q.chars() {
        if qc == ' ' { continue; }
        let mut found = None;
        while hi < h.len() { if h[hi] == qc { found = Some(hi); break; } hi += 1; }
        let i = found?;
        let word_start = i == 0 || !h[i - 1].is_alphanumeric();
        score += 1 + if word_start { 8 } else { 0 } + if prev.is_some_and(|p| p + 1 == i) { 6 } else { 0 };
        if let Some(p) = prev { score -= ((i - p - 1) as i32).min(4); }
        if prev.is_none() { score -= (i as i32).min(20) / 2; }
        prev = Some(i);
        hi = i + 1;
    }
    if hay.starts_with(q) { score += 20; } else if hay.contains(q) { score += 10; }
    Some(score)
}

fn items(s: &mut State, with_query: bool) -> Vec<Item> {
    let mut out = vec![
        item("New chat", "⌘T", "✏", "Action", Act::NewChat),
        item("New project…", "⌘N", "+", "Action", Act::NewProject),
        item("Open folder…", "⌘O", "▢", "Action", Act::OpenFolder),
        item("Clone from GitHub…", "⇧⌘O", "⑂", "Action", Act::Clone),
        item(if s.show_terminal { "Hide terminal" } else { "Open terminal" }, "⌘J", ">_", "Action", Act::ToggleTerminal),
    ];
    if s.workspace.is_some() {
        out.push(item("Run app on localhost", s.dev_state().and_then(|d| d.url.clone()).unwrap_or_default(), "▶", "Action", Act::RunApp));
        out.push(item(if s.show_explorer { "Hide explorer" } else { "Show explorer" }, "⌘B", "▥", "Action", Act::ToggleExplorer));
    }
    out.push(item("Settings", "⌘,", "⚙", "Action", Act::Go(Section::Settings)));
    out.push(item("Rescan agents and models", "⇧⌘R", "⟳", "Action", Act::Rescan));
    out.push(item("How Tensile works", "⌘/", "?", "Action", Act::Guide));
    out.push(item("First-run setup", "", "◎", "Action", Act::FirstRun));
    out.push(item("Usage limits", "Library", "◔", "Action", Act::Library(LibraryTab::Usage)));
    if s.workspace.is_some() { out.push(item("Tasks: working and waiting chats", "/tasks", "⏱", "Action", Act::Tasks)); }
    out.push(item("Saved Codex limit resets", "/resets", "⟳", "Action", Act::Resets));
    out.push(item(format!("Dress up {}", s.settings.pet.name), "/pet", "◉", "Action", Act::Pet));
    out.push(item("Browse skills", "Library", "◆", "Action", Act::Library(LibraryTab::Skills)));
    out.push(item("Install tools", "Library", "⬇", "Action", Act::Library(LibraryTab::Tools)));
    out.push(item("Models on this Mac", "Library", "▤", "Action", Act::Library(LibraryTab::Models)));
    out.push(item("Add a connector", "Connectors", Section::Connectors.glyph(), "Action", Act::Go(Section::Connectors)));
    if let Some(g) = s.git_status.clone().filter(|g| g.is_repo) {
        out.push(item("Review and commit changes", format!("{} files", g.files.len()), "±", "Git", Act::Go(Section::Changes)));
        if g.remote_url.is_some() {
            out.push(item("Pull", g.branch.clone(), "↓", "Git", Act::Pull));
            out.push(item("Push", g.branch.clone(), "↑", "Git", Act::Push));
        }
        if g.is_github() { out.push(item("New pull request…", g.github_slug().unwrap_or_default(), "⇄", "Git", Act::NewPr)); }
        else { out.push(item("Publish to GitHub…", "", "↑", "Git", Act::Publish)); }
    }
    if s.workspace.is_some() { out.push(item("Close project", "", "✕", "Action", Act::CloseProject)); }
    for sec in [Section::Home, Section::Changes, Section::Pulls, Section::Runs, Section::Library, Section::Connectors, Section::Cloud, Section::Settings] {
        if sec.needs_project() && s.workspace.is_none() { continue; }
        out.push(item(format!("Go to {}", sec.title()), sec.shortcut(), sec.glyph(), "Section", Act::Go(sec)));
    }
    let threads = if s.workspace.is_some() { s.threads() } else { vec![] };
    for th in threads.iter().take(if with_query { 200 } else { 6 }) {
        let (Some(first), Some(last)) = (th.runs.first().and_then(|i| s.runs.get(*i)), th.runs.last().and_then(|i| s.runs.get(*i))) else { continue };
        out.push(item(first.title.clone(), bridge::model_label(last), "◌", "Chat", Act::Thread(th.id.clone())));
    }
    let cur = s.workspace.as_ref().map(|w| w.to_string_lossy().to_string());
    for p in s.settings.recent_workspaces.iter().filter(|p| Some(*p) != cur.as_ref()).take(if with_query { 12 } else { 4 }) {
        let name = std::path::Path::new(p).file_name().map(|x| x.to_string_lossy().to_string()).unwrap_or(p.clone());
        out.push(item(format!("Open {name}"), bridge::tilde(p), "◷", "Project", Act::Workspace(p.clone())));
    }
    if with_query {
        for a in s.available_agents() {
            out.push(item(format!("Use {}", a.short_name()), format!("{}, {}", a.kind.title(), a.family), "◉", "Agent", Act::Agent(a.id.clone())));
        }
        for k in &s.skills {
            out.push(item(k.name.clone(), format!("@{}", k.folder), "◆", "Skill", Act::Skill(k.id())));
        }
        if let (Some(ws), Some((root, files))) = (&s.workspace, &s.all_files) {
            if ws == root {
                for f in files { out.push(item(f.rsplit('/').next().unwrap_or(f).to_string(), f.clone(), "▢", "File", Act::File(f.clone()))); }
            }
        }
    }
    out
}

fn run(s: &mut State, act: Act) {
    s.ov.palette = false;
    match act {
        Act::NewChat => s.new_chat(),
        Act::NewProject => s.show_new_project = true,
        Act::OpenFolder => s.choose_workspace(),
        Act::Clone => s.show_clone = true,
        Act::RunApp => { s.section = Section::Home; s.start_dev_server(); }
        Act::ToggleExplorer => s.show_explorer = !s.show_explorer,
        Act::ToggleTerminal => { s.show_terminal = !s.show_terminal; s.terminal_focus = s.show_terminal; }
        Act::Go(sec) => { s.section = sec; if sec == Section::Home { s.selected_thread = None; } }
        Act::Library(tab) => { s.section = Section::Library; s.library_tab = tab; }
        Act::Rescan => s.refresh_agents(),
        Act::Guide => s.ov.guide = true,
        Act::FirstRun => s.ov.first_run = true,
        Act::Tasks => s.ov.tasks = true,
        Act::Pet => s.ov.pet = true,
        Act::Resets => s.open_resets(),
        Act::Pull => s.pull(),
        Act::Push => s.push(),
        Act::NewPr => { s.section = Section::Pulls; s.open_new_pr(); }
        Act::Publish => { s.section = Section::Pulls; s.pr.publish_open = true; }
        Act::CloseProject => s.later(|s| s.close_workspace()),
        Act::Thread(id) => { s.section = Section::Home; s.selected_thread = Some(id); s.correction = None; }
        Act::Skill(id) => {
            s.section = Section::Library; s.library_tab = LibraryTab::Skills; s.skill_filter = None;
            if let Some(k) = s.skills.iter().find(|k| k.id() == id).cloned() { s.selected_skill = Some(id); s.load_skill_body(&k); }
        }
        Act::Agent(id) => { s.actor_id = Some(id); s.new_chat(); }
        Act::Workspace(p) => { let p: std::path::PathBuf = p.into(); s.later(move |s| s.open_workspace(p)) }
        Act::File(rel) => { if let Some(ws) = s.workspace.clone() { s.open_preview(ws.join(rel)); } }
    }
}

pub fn toggle(s: &mut State) {
    s.ov.palette = !s.ov.palette;
    s.ov.palette_query.clear();
    s.ov.palette_index = 0;
    if s.ov.palette { s.ensure_all_files(); }
}

pub fn show(ctx: &egui::Context, s: &mut State) {
    if !s.ov.palette { return; }
    let q = s.ov.palette_query.trim().to_lowercase();
    let all = items(s, !q.is_empty());
    let mut ranked: Vec<(i32, usize)> = all.iter().enumerate().filter_map(|(i, it)| {
        let t = fuzzy(&q, &it.title.to_lowercase());
        let d = if it.group == "File" || it.group == "Skill" { fuzzy(&q, &it.detail.to_lowercase()).map(|x| x - 4) } else { None };
        let best = match (t, d) { (Some(a), Some(b)) => Some(a.max(b)), (a, b) => a.or(b) }?;
        // Actions and sections first on ties; files last.
        let bias = match it.group { "Action" | "Git" => 3, "Section" => 2, "Chat" | "Project" | "Agent" => 1, "File" => -3, _ => 0 };
        Some((best + bias, i))
    }).collect();
    if !q.is_empty() { ranked.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1))); }
    ranked.truncate(60);
    let list: Vec<Item> = ranked.iter().map(|(_, i)| all[*i].clone()).collect();

    let (up, down, enter, esc) = ctx.input_mut(|i| (i.consume_key(Modifiers::NONE, Key::ArrowUp), i.consume_key(Modifiers::NONE, Key::ArrowDown),
        i.consume_key(Modifiers::NONE, Key::Enter), i.consume_key(Modifiers::NONE, Key::Escape)));
    if esc { s.ov.palette = false; return; }
    let n = list.len();
    if down && n > 0 { s.ov.palette_index = (s.ov.palette_index + 1).min(n - 1); s.ov.palette_scroll = true; }
    if up { s.ov.palette_index = s.ov.palette_index.saturating_sub(1); s.ov.palette_scroll = true; }
    if s.ov.palette_index >= n { s.ov.palette_index = n.saturating_sub(1); }
    if enter { if let Some(it) = list.get(s.ov.palette_index) { run(s, it.act.clone()); } return; }

    let screen = ctx.content_rect();
    let mut close = false;
    egui::Area::new(Id::new("palette-backdrop")).order(egui::Order::Foreground).fixed_pos(screen.min).show(ctx, |ui| {
        let (r, resp) = ui.allocate_exact_size(screen.size(), Sense::click());
        ui.painter().rect_filled(r, 0.0, Color32::from_black_alpha(115));
        if resp.clicked() { close = true; }
    });
    let mut picked: Option<Act> = None;
    egui::Area::new(Id::new("palette")).order(egui::Order::Foreground).anchor(Align2::CENTER_TOP, vec2(0.0, 110.0)).show(ctx, |ui| {
        egui::Frame::new().fill(RAISED).corner_radius(CornerRadius::same(16))
            .shadow(egui::epaint::Shadow { offset: [0, 20], blur: 40, spread: 0, color: Color32::from_black_alpha(150) }).show(ui, |ui| {
            ui.set_width(620.0);
            ui.spacing_mut().item_spacing.y = 0.0;
            egui::Frame::new().inner_margin(egui::Margin::symmetric(16, 14)).show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 10.0;
                    w::text(ui, "⌘", t::ui_b(15.0), ACCENT);
                    let before = s.ov.palette_query.clone();
                    let r = ui.add(egui::TextEdit::singleline(&mut s.ov.palette_query).id(Id::new("palette-input")).font(t::ui(16.0)).text_color(TEXT)
                        .hint_text(egui::RichText::new("Type a command, chat, skill, agent or file name").font(t::ui(16.0)).color(TEXT4))
                        .frame(false).desired_width(530.0));
                    r.request_focus();
                    if s.ov.palette_query != before { s.ov.palette_index = 0; }
                    w::text(ui, "esc", t::mono(9.0), TEXT4);
                });
            });
            w::hairline(ui);
            egui::ScrollArea::vertical().id_salt("palette-list").max_height(380.0).auto_shrink([false, true]).show(ui, |ui| {
                egui::Frame::new().inner_margin(egui::Margin::same(8)).show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 2.0;
                    if list.is_empty() { ui.add_space(8.0); w::text(ui, "  Nothing matches.", t::ui(12.5), TEXT3); ui.add_space(8.0); }
                    let moved = ui.input(|i| i.pointer.delta() != egui::Vec2::ZERO);
                    for (i, it) in list.iter().enumerate() {
                        let sel = i == s.ov.palette_index;
                        let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 36.0), Sense::click());
                        let p = ui.painter();
                        if sel { p.rect_filled(rect, soft(36.0, 10.0), RAISED2); }
                        match crate::icons::from_glyph(it.glyph) {
                            Some(ic) => crate::icons::at(p, pos2(rect.left() + 20.0, rect.center().y), 14.0, ic, if sel { ACCENT } else { TEXT3 }),
                            None => { p.text(pos2(rect.left() + 20.0, rect.center().y), Align2::CENTER_CENTER, it.glyph, t::ui(12.0), if sel { ACCENT } else { TEXT3 }); }
                        }
                        // Right to left: detail (head-truncated to fit), group tag, then the title in what is left.
                        let mut detail = it.detail.clone();
                        let max_detail = rect.width() * 0.38;
                        let mut dg = w::galley(ui, &detail, t::mono(9.5), TEXT3, 0.0);
                        if dg.size().x > max_detail {
                            // Monospace: keep the tail that fits.
                            let n = detail.chars().count().max(1);
                            let keep = ((max_detail / (dg.size().x / n as f32)) as usize).saturating_sub(1).max(4);
                            detail = format!("…{}", detail.chars().skip(n.saturating_sub(keep)).collect::<String>());
                            dg = w::galley(ui, &detail, t::mono(9.5), TEXT3, 0.0);
                        }
                        let mut left_edge = rect.right() - 12.0 - dg.size().x;
                        p.galley(pos2(left_edge, rect.center().y - dg.size().y / 2.0), dg, TEXT3);
                        if !q.is_empty() && it.group != "Action" {
                            let tr = p.text(pos2(left_edge - 10.0, rect.center().y), Align2::RIGHT_CENTER, it.group, t::ui(10.0), TEXT3);
                            left_edge = tr.left();
                        }
                        let title_w = (left_edge - 14.0 - (rect.left() + 40.0)).max(60.0);
                        let g = ui.fonts_mut(|f| { let mut j = w::job(&it.title, t::ui_m(13.0), TEXT, 0.0); j.wrap.max_width = title_w; j.wrap.max_rows = 1; j.wrap.break_anywhere = true; j.wrap.overflow_character = Some('…'); f.layout_job(j) });
                        p.galley(pos2(rect.left() + 40.0, rect.center().y - g.size().y / 2.0), g, TEXT);
                        if resp.hovered() && moved { s.ov.palette_index = i; }
                        if resp.hovered() { ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand); }
                        if sel && s.ov.palette_scroll { resp.scroll_to_me(None); }
                        if resp.clicked() { picked = Some(it.act.clone()); }
                    }
                    s.ov.palette_scroll = false;
                });
            });
            w::hairline(ui);
            egui::Frame::new().inner_margin(egui::Margin::symmetric(16, 8)).show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 16.0;
                    for (k, v) in [("↑↓", "move"), ("↩", "run"), ("esc", "close")] {
                        ui.horizontal(|ui| { ui.spacing_mut().item_spacing.x = 5.0; w::text(ui, k, t::mono_m(9.5), TEXT2); w::text(ui, v, t::ui(10.0), TEXT4); });
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| { w::text(ui, format!("{} results", list.len()), t::mono(9.0), TEXT4); });
                });
            });
        });
    });
    if let Some(a) = picked { run(s, a); } else if close { s.ov.palette = false; }
}
