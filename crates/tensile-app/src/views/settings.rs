//! Settings: permission mode, concurrency, timeout, default agent, cloud and service keys (Keychain), image
//! generation, browser headed, Browser/Computer policies and grants, and the MEMORY.md / USER.md editor
//! (SettingsView.swift).
use crate::bridge;
use crate::state::{self, KeyRowInfo, State, IMAGE_MODELS};
use crate::theme::{self as t, *};
use crate::views;
use crate::widgets as w;
use crate::icons::{self, Ic};
use eframe::egui::{self, vec2, CornerRadius, Id, Ui};
use tensile_core::permissions::{ControlKind, ControlPolicy};
use tensile_core::PermissionMode;

/// The settings pages: nav label, the section title it replaces (snapshot driver and the sidebar's Cloud row), icon,
/// one line about it.
pub const PAGES: [(&str, &str, Ic, &str); 9] = [
    ("Agents", "agents", Ic::Bot, "Permission, default agent, how many chats run at once, where projects go."),
    ("Model keys", "cloud model keys", Ic::Key, "API keys for cloud models, kept in the macOS Keychain."),
    ("Service keys", "search and service keys", Ic::Globe, "Web search, scraping, voice and image services the agents can use."),
    ("Agent tools", "agent tools", Ic::Package, "Installers, MarkItDown, images, the browser and what agents may control."),
    ("Context", "context", Ic::Compact, "When long chats are compacted so they cost fewer tokens."),
    ("Memory", "memory", Ic::BookOpen, "What agents remember between chats."),
    ("Cloud", "cloud", Ic::Cloud, "Reach this Mac from your phone or a browser."),
    ("Updates", "updates", Ic::Download, "New versions of Tensile Studio."),
    ("About", "about", Ic::Info, "Version and where Tensile keeps its files."),
];

pub fn show(ui: &mut Ui, s: &mut State) {
    s.settings_appeared(true);
    // `snapshot-scroll-to` (the snapshot driver, the sidebar's Cloud row) opens the page with that title, once.
    if let Some(t) = ui.data(|d| d.get_temp::<String>(Id::new("snapshot-scroll-to"))) {
        if let Some(i) = PAGES.iter().position(|p| p.0.eq_ignore_ascii_case(&t) || p.1.eq_ignore_ascii_case(&t)) { s.settings_page = i; }
        ui.data_mut(|d| d.remove_temp::<String>(Id::new("snapshot-scroll-to")));
    }
    let page = s.settings_page.min(PAGES.len() - 1);
    views::page_header(ui, "Preferences", "Settings", Some("Saved as you change them."), |_| {});
    w::hairline(ui);
    // A navigation rail on the left (its highlight slides between pages like a blob), the page on the right.
    let full = ui.available_rect_before_wrap();
    let rail_w = 214.0;
    let rail = egui::Rect::from_min_size(full.min, vec2(rail_w, full.height()));
    let content = egui::Rect::from_min_max(egui::pos2(full.left() + rail_w, full.top()), full.max);
    let mut rui = ui.new_child(egui::UiBuilder::new().max_rect(rail.shrink2(vec2(14.0, 16.0))).layout(egui::Layout::top_down(egui::Align::Min)));
    if let Some(i) = nav(&mut rui, page) { if i != page { s.settings_page = i; } }
    ui.painter().vline(content.left(), content.y_range(), egui::Stroke::new(1.0_f32, HAIRLINE));
    // The new page slides in from the side it lies on (below for later pages, above for earlier ones) and settles
    // with a small bounce.
    let ctx = ui.ctx().clone();
    let last_id = Id::new("settings-last-page");
    let last: usize = ctx.data(|d| d.get_temp(last_id)).unwrap_or(page);
    if last != page {
        ctx.data_mut(|d| d.insert_temp(last_id, page));
        crate::anim::set(&ctx, Id::new("settings-slide"), if page > last { 40.0 } else { -40.0 });
    }
    let dy = crate::anim::spring(&ctx, Id::new("settings-slide"), 0.0, crate::anim::BOUNCY);
    let mut cui = ui.new_child(egui::UiBuilder::new().max_rect(content.translate(vec2(0.0, dy))).layout(egui::Layout::top_down(egui::Align::Min)));
    cui.set_clip_rect(content.intersect(ui.clip_rect()));
    egui::ScrollArea::vertical().id_salt(("settings", page)).auto_shrink([false, false]).show(&mut cui, |ui| {
        // Left-aligned next to the rail (a centred column left a gap that read as a misalignment).
        let avail = ui.available_rect_before_wrap();
        let col = egui::Rect::from_min_size(avail.min + vec2(32.0, 0.0), vec2((avail.width() - 64.0).clamp(300.0, 780.0), avail.height()));
        ui.scope_builder(egui::UiBuilder::new().max_rect(col).layout(egui::Layout::top_down(egui::Align::Min)), |ui| {
            ui.set_width(col.width());
            ui.add_space(22.0);
            ui.spacing_mut().item_spacing.y = 14.0;
            let (title, _, ic, blurb) = PAGES[page];
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 10.0;
                let (r, _) = ui.allocate_exact_size(vec2(34.0, 34.0), egui::Sense::hover());
                ui.painter().rect_filled(r, soft(34.0, 26.0), RAISED2);
                let bounce = crate::anim::spring_from(ui.ctx(), Id::new(("settings-icon", page)), 0.4, 1.0, crate::anim::WOBBLE);
                icons::paint_xf(ui.painter(), egui::Rect::from_center_size(r.center(), vec2(17.0, 17.0)), ic, TEXT, icons::Xf { rot: 0.0, sx: bounce, sy: bounce });
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 2.0;
                    w::text(ui, title, t::display(19.0), TEXT);
                    w::text(ui, blurb, t::ui(11.5), TEXT3);
                });
            });
            w::card(ui, 18, |ui| {
                ui.spacing_mut().item_spacing.y = 12.0;
                match page {
                    0 => agents(ui, s),
                    1 => keys(ui, s, true),
                    2 => keys(ui, s, false),
                    3 => tools(ui, s),
                    4 => context(ui, s),
                    5 => memory(ui, s),
                    6 => crate::views::cloud::section(ui, s),
                    7 => updates(ui, s),
                    _ => about(ui, s),
                }
            });
            ui.add_space(30.0);
            crate::widgets::snapshot_scroll_end(ui);
        });
    });
}

/// The settings rail: one row per page. The highlight is a blob that springs to the chosen row, stretching while it
/// travels; icons wiggle when the pointer arrives and bounce when picked.
fn nav(ui: &mut Ui, page: usize) -> Option<usize> {
    let ctx = ui.ctx().clone();
    ui.spacing_mut().item_spacing.y = 0.0;
    let row_h = 36.0;
    let gap = 4.0;
    let top = ui.cursor().top();
    let left = ui.cursor().left();
    let width = ui.available_width();
    let id = Id::new("settings-nav");
    // The blob: its top and its height spring separately, so it stretches toward where it is going.
    let target = (row_h + gap) * page as f32;
    let y = crate::anim::spring(&ctx, id.with("y"), target, crate::anim::BOUNCY);
    let lead = crate::anim::spring(&ctx, id.with("lead"), target, crate::anim::Spring { stiffness: 620.0, damping: 30.0 });
    let (y0, y1) = (y.min(lead), y.max(lead) + row_h);
    let blob = egui::Rect::from_min_max(egui::pos2(left, top + y0), egui::pos2(left + width, top + y1));
    ui.painter().rect_filled(blob, CornerRadius::same(11), LIFT);
    // A bright notch on the left edge of the blob.
    let notch = egui::Rect::from_min_size(egui::pos2(left + 4.0, blob.center().y - 7.0), vec2(3.0, 14.0));
    ui.painter().rect_filled(notch, CornerRadius::same(2), ACCENT);
    let mut picked = None;
    for (i, (label, _, ic, _)) in PAGES.iter().enumerate() {
        let (rect, resp) = ui.allocate_exact_size(vec2(width, row_h), egui::Sense::click());
        let active = i == page;
        let hover = resp.hovered();
        if hover && !active { ui.painter().rect_filled(rect, CornerRadius::same(11), RAISED); }
        let rot = crate::anim::wiggle(&ctx, resp.id, hover, resp.clicked());
        let pick = crate::anim::spring(&ctx, resp.id.with("pick"), if active { 1.0 } else { 0.0 }, crate::anim::WOBBLE);
        let slide = crate::anim::spring(&ctx, resp.id.with("slide"), if hover && !active { 4.0 } else { 0.0 }, crate::anim::WOBBLE);
        let fg = if active { TEXT } else if hover { TEXT } else { TEXT3 };
        let s_ic = 1.0 + 0.18 * (pick - pick.clamp(0.0, 1.0)).abs() * 6.0;
        icons::paint_xf(ui.painter(), egui::Rect::from_center_size(egui::pos2(rect.left() + 22.0 + slide, rect.center().y), vec2(15.0, 15.0)), *ic, fg,
            icons::Xf { rot, sx: s_ic, sy: s_ic });
        ui.painter().text(egui::pos2(rect.left() + 40.0 + slide, rect.center().y), egui::Align2::LEFT_CENTER, *label, if active { t::ui_m(12.0) } else { t::ui(12.0) }, fg);
        if hover { ctx.set_cursor_icon(egui::CursorIcon::PointingHand); }
        if resp.clicked() { picked = Some(i); crate::anim::kick(&ctx, resp.id.with("pick"), 8.0); }
        ui.add_space(gap);
    }
    picked
}

/// Label + help on the left, control on the right.
pub(crate) fn row(ui: &mut Ui, label: &str, help: &str, control: impl FnOnce(&mut Ui)) {
    ui.horizontal(|ui| {
        let lw = (ui.available_width() * 0.55).max(240.0);
        ui.allocate_ui_with_layout(vec2(lw, 10.0), egui::Layout::top_down(egui::Align::Min), |ui| {
            ui.set_width(lw);
            ui.spacing_mut().item_spacing.y = 3.0;
            w::text(ui, label, t::ui_m(12.5), TEXT);
            if !help.is_empty() { w::wrap(ui, help, t::ui(11.0), TEXT3); }
        });
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), control);
    });
}

fn stepper(ui: &mut Ui, v: &mut i64, min: i64, max: i64, unit: &str) {
    if w::icon(ui, "+", 24.0, false).clicked() && *v < max { *v += 1; }
    let (r, _) = ui.allocate_exact_size(vec2(64.0, 20.0), egui::Sense::hover());
    ui.painter().text(r.center(), egui::Align2::CENTER_CENTER, format!("{v}{unit}"), t::mono_m(12.0), TEXT);
    if w::icon(ui, "−", 24.0, false).clicked() && *v > min { *v -= 1; }
}

fn agents(ui: &mut Ui, s: &mut State) {
    row(ui, "Permission", s.settings.permission.explanation(), |ui| {
        let mut idx = PermissionMode::ALL.iter().position(|m| *m == s.settings.permission).unwrap_or(1);
        let names: Vec<String> = PermissionMode::ALL.iter().map(|m| m.title().to_string()).collect();
        if w::segment(ui, &names, &mut idx, &[]) { s.settings.permission = PermissionMode::ALL[idx]; }
    });
    w::hairline(ui);
    row(ui, "Threads at once", "How many chats can run at the same time.", |ui| stepper(ui, &mut s.settings.concurrency, 1, 16, ""));
    w::hairline(ui);
    let current = s.settings.default_agent_id.clone();
    row(ui, "Default agent", "Used for new chats unless you pick another in the composer.", |ui| {
        if current.is_some() && w::link(ui, "Clear", t::ui(11.0), TEXT3).clicked() { s.settings.default_agent_id = None; }
        if let Some(a) = views::agent_menu(ui, s, Id::new("settings-default-agent"), current.as_deref(), "Choose agent") { s.settings.default_agent_id = Some(a.id); }
    });
    row(ui, "First-run setup", "What Tensile found, agent installs, default agent, permission and Browser/Computer control in one sheet.", |ui| {
        if w::quiet_small(ui, "Open setup…", TEXT, true).clicked() { s.ov.first_run = true; }
        if w::link(ui, "Guide", t::ui(11.0), TEXT3).on_hover_text("How Tensile works  ⌘/").clicked() { s.ov.guide = true; }
    });
    let projects = bridge::SettingsIo::projects_any(&s.settings);
    row(ui, "Projects folder", &format!("New projects and clones go to {}.", bridge::tilde(&projects.to_string_lossy())), |ui| {
        if w::quiet_small(ui, "Change…", TEXT, true).clicked() {
            if let Some(d) = rfd::FileDialog::new().set_title("Folder for new projects").pick_folder() { s.settings.projects_dir = Some(d.to_string_lossy().to_string()); }
        }
    });
}

fn keys(ui: &mut Ui, s: &mut State, cloud: bool) {
    let list: Vec<KeyRowInfo> = if cloud { s.cloud_keys.clone() } else { s.service_keys.clone() };
    if cloud { w::wrap(ui, "Keys are stored in the macOS Keychain, never in files. Cloud models appear in the agent picker once a key is set.", t::ui(11.0), TEXT3); }
    else if let Some(p) = &s.search_provider { w::text(ui, format!("Web search uses: {p}"), t::ui(11.0), TEXT3); }
    for k in list {
        let present = s.key_present.get(&k.account).copied().unwrap_or(false);
        ui.horizontal(|ui| {
            let lw = 230.0;
            ui.allocate_ui_with_layout(vec2(lw, 10.0), egui::Layout::top_down(egui::Align::Min), |ui| {
                ui.set_width(lw);
                ui.spacing_mut().item_spacing.y = 2.0;
                ui.horizontal(|ui| {
                    w::text(ui, &k.name, t::ui_m(12.0), TEXT);
                    if present { w::chip(ui, "set", MINT, false); }
                });
                let sub = if k.purpose.is_empty() { k.env_key.clone() } else { format!("{} · {}", k.purpose, k.env_key) };
                w::wrap(ui, sub, t::mono(9.0), TEXT4);
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let val = s.key_input.get(&k.account).map(|v| v.trim().to_string()).unwrap_or_default();
                if !k.signup.is_empty() && w::icon(ui, "↗", 22.0, false).on_hover_text(format!("Get a key: {}", k.signup)).clicked() { let _ = open::that(&k.signup); }
                let mut save = w::quiet_small(ui, if present && val.is_empty() { "Remove" } else { "Save" }, if present && val.is_empty() { EMBER } else { TEXT }, present || !val.is_empty()).clicked();
                if save && val.is_empty() { s.save_key(&k.account, None); save = false; }
                let input = s.key_input.entry(k.account.clone()).or_default();
                let hint = if present { "•••••••• saved in Keychain".to_string() } else if k.hint.is_empty() { format!("Paste {} key", k.name) } else { k.hint.clone() };
                let fw = (ui.available_width() - 20.0).max(120.0);
                let r = w::field(ui, input, &hint, t::mono(11.0), true, fw);
                let enter = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                if (save || enter) && !val.is_empty() { s.save_key(&k.account, Some(val)); }
            });
        });
    }
}

fn tools(ui: &mut Ui, s: &mut State) {
    row(ui, "Tools installer", "Agent CLIs, local model apps, MarkItDown and Ponytail, with which are free, open source or need a paid plan.", |ui| {
        if w::quiet_small(ui, "Open tools installer", TEXT, true).clicked() {
            s.section = state::Section::Library;
            s.library_tab = state::LibraryTab::Tools;
            s.refresh_tools();
        }
    });
    let md = match s.tool_installed.get("markitdown") { Some(Some(_)) => "installed", Some(None) => "not installed", None => "" };
    row(ui, "Convert documents with MarkItDown", &format!("Attached PDFs, Word, PowerPoint, Excel, EPUB and HTML files are converted to Markdown so agents read them for fewer tokens; agents can also convert YouTube links. Installs itself the first time Tensile opens. {md}"), |ui| {
        w::switch(ui, &mut s.settings.auto_install_markitdown);
    });
    w::hairline(ui);
    row(ui, "Image generation", "Agents can create images with OpenAI's image models (needs the OpenAI key).", |ui| { w::switch(ui, &mut s.settings.image_generation); });
    if s.settings.image_generation {
        row(ui, "Image model", "", |ui| {
            let cur = IMAGE_MODELS.iter().find(|m| m.0 == s.settings.image_model).map(|m| m.1).unwrap_or(s.settings.image_model.as_str()).to_string();
            let r = w::quiet_small(ui, &format!("{cur}  ⇕"), TEXT, true);
            egui::Popup::from_toggle_button_response(&r).id(Id::new("image-model")).width(300.0).frame(views::popup_frame())
                .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
                    ui.set_width(290.0);
                    for (id, name) in IMAGE_MODELS {
                        if views::menu_row(ui, "▣", name, s.settings.image_model == id).clicked() { s.settings.image_model = id.to_string(); egui::Popup::close_id(ui.ctx(), Id::new("image-model")); }
                    }
                });
        });
    }
    let obscura = tensile_core::obscura::installed();
    let engine_help = match (s.settings.browser_engine.as_str(), obscura) {
        ("chrome", _) => "Agents drive Chrome.".to_string(),
        (_, true) => "Agents drive Obscura, a headless browser for agents that starts in milliseconds and needs far less memory than Chrome. Chrome is used when the window must be visible.".into(),
        ("obscura", false) => "Obscura isn't installed yet, so agents use Chrome until it is (Library > Tools).".into(),
        _ => "Obscura when installed (it installs itself in the background), otherwise Chrome.".into(),
    };
    row(ui, "Browser engine", &engine_help, |ui| {
        let opts = ["auto", "obscura", "chrome"];
        let mut idx = opts.iter().position(|o| *o == s.settings.browser_engine).unwrap_or(0);
        let names = vec!["Auto".to_string(), "Obscura".to_string(), "Chrome".to_string()];
        if w::segment(ui, &names, &mut idx, &[]) { s.settings.browser_engine = opts[idx].to_string(); }
    });
    row(ui, "Show the browser", "Browser automation opens a visible Chrome window instead of running headless (Obscura has no window, so this uses Chrome).", |ui| { w::switch(ui, &mut s.settings.browser_headed); });
    match &s.browser_app { Some(Some(b)) => { w::text(ui, format!("Browser: {}", bridge::tilde(b)), t::mono(9.5), TEXT4); } Some(None) => { w::text(ui, "No Chrome or Chromium found for browser control.", t::ui(10.5), AMBER); } None => {} }
    w::hairline(ui);
    w::text(ui, "When an agent wants…", t::ui_m(12.5), TEXT);
    for (k, p) in s.policies.clone() {
        row(ui, &state::ctl_title(k), &state::ctl_detail(k), |ui| {
            let opts = [ControlPolicy::Ask, ControlPolicy::Allow, ControlPolicy::Deny];
            let mut idx = opts.iter().position(|x| *x == p).unwrap_or(0);
            let names: Vec<String> = opts.iter().map(|o| state::policy_title(*o)).collect();
            if w::segment(ui, &names, &mut idx, &[]) { s.set_policy(k, opts[idx]); }
        });
    }
    if let Some(Some(c)) = &s.cua_driver { w::text(ui, format!("Computer control driver: {}", bridge::tilde(c)), t::mono(9.5), TEXT4); }
    else if matches!(s.cua_driver, Some(None)) { w::text(ui, "Computer control needs cua-driver (not found).", t::ui(10.5), TEXT4); }
    row(ui, "Chat grants", &format!("{} chat(s) allowed to use the browser, the computer or command access for the rest of the chat.", s.grant_count), |ui| {
        if w::quiet_small(ui, "Forget all", EMBER, s.grant_count > 0).clicked() { s.clear_grants(); s.toast("Forgot every chat grant.", false); }
    });
    let _ = ControlKind::ALL;
}

fn memory(ui: &mut Ui, s: &mut State) {
    w::wrap(ui, "What agents remember between chats. Entries are separated by §. MEMORY.md holds facts about your projects and setup; USER.md holds facts about you.", t::ui(11.0), TEXT3);
    let Some((mut m, mut u)) = s.memory_text.clone() else { w::spinner(ui, 14.0); return };
    let mut changed = false;
    for (title, text, user) in [("MEMORY.md", &mut m, false), ("USER.md", &mut u, true)] {
        let limit = State::memory_limit(user);
        let n = text.chars().count();
        ui.horizontal(|ui| {
            w::text(ui, title, t::mono_m(11.5), TEXT);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| { w::text(ui, format!("{n} / {limit}"), t::mono(9.5), if n > limit { EMBER } else { TEXT3 }); });
        });
        egui::Frame::new().fill(BASE).corner_radius(CornerRadius::same(10)).inner_margin(egui::Margin::same(10)).show(ui, |ui| {
            let r = ui.add(egui::TextEdit::multiline(text).id(Id::new(("mem", user))).font(t::mono(11.0)).text_color(TEXT2).frame(false).desired_rows(6).desired_width(f32::INFINITY));
            if r.changed() { changed = true; }
        });
    }
    if changed { s.memory_text = Some((m, u)); s.memory_msg = None; }
    ui.horizontal(|ui| {
        if w::primary(ui, "Save memory", true).clicked() { s.save_memory(); }
        if w::quiet_small(ui, "Reload", TEXT2, true).clicked() { s.load_memory(); s.memory_msg = None; }
        if w::quiet_small(ui, "Reveal", TEXT2, true).clicked() { let _ = open::that(bridge::tensile_root().join("memories")); }
        if let Some((msg, err)) = &s.memory_msg { w::text(ui, msg, t::ui(11.0), if *err { EMBER } else { MINT }); }
    });
}

fn context(ui: &mut Ui, s: &mut State) {
    row(ui, "Compact automatically", "When a chat's context passes the threshold, Tensile compacts it before your next message (Claude Code uses its own /compact; other agents write a summary). You can also type /compact or use the Compact button.", |ui| {
        w::switch(ui, &mut s.settings.auto_compact);
    });
    if s.settings.auto_compact {
        row(ui, "Threshold", "Share of the model's context window a chat may use before it is compacted, and never more than 200k tokens (every message resends the whole context).", |ui| {
            let mut v = s.settings.compact_percent / 5;
            stepper(ui, &mut v, 4, 19, "");
            s.settings.compact_percent = v * 5;
            w::text(ui, format!("{}%", s.settings.compact_percent), t::mono_m(12.0), TEXT2);
        });
    }
}

fn updates(ui: &mut Ui, s: &mut State) {
    use crate::updater::Phase;
    row(ui, "Update automatically", &format!("Checks {} at launch and every six hours, downloads new versions in the background and verifies them before offering a restart.", tensile_core::updates::RELEASES_PAGE.trim_start_matches("https://")), |ui| {
        w::switch(ui, &mut s.settings.auto_update);
    });
    let line = match &s.upd.phase {
        Phase::Idle => "Not checked yet".to_string(),
        Phase::Checking => "Checking…".into(),
        Phase::UpToDate => format!("Tensile {} is the latest version", tensile_core::updates::current_version()),
        Phase::Available => format!("Tensile {} is available", s.upd.release.as_ref().map(|r| r.version.as_str()).unwrap_or("")),
        Phase::Downloading => format!("Downloading {}%", (s.upd.fraction() * 100.0).round() as i64),
        Phase::Verifying => "Verifying the download".into(),
        Phase::Ready => "Ready to install: restart to update".into(),
        Phase::Installing => "Installing".into(),
        Phase::Failed(e) => e.clone(),
    };
    let checked = s.upd.last_check.map(|t| format!(" · checked {} min ago", t.elapsed().as_secs() / 60)).unwrap_or_default();
    row(ui, &format!("Version {}", tensile_core::updates::current_version()), &format!("{line}{checked}"), |ui| {
        let ready = matches!(s.upd.phase, Phase::Ready | Phase::Available | Phase::Downloading | Phase::Verifying);
        if ready { if w::primary(ui, "Show update", true).clicked() { s.upd.sheet = true; } }
        else if w::quiet_small(ui, "Check now", TEXT, !s.upd.busy()).clicked() { s.check_for_update(true); }
    });
}

fn about(ui: &mut Ui, s: &mut State) {
    views::kv(ui, "Version", env!("CARGO_PKG_VERSION"));
    views::kv(ui, "Tensile home", &bridge::tilde(&bridge::tensile_root().to_string_lossy()));
    views::kv(ui, "Settings", &bridge::tilde(&bridge::app_support().to_string_lossy()));
    views::kv(ui, "Fonts", &format!("{} of 7 bundled fonts loaded", s.fonts_loaded));
    let missing = bridge::missing_list();
    if !missing.is_empty() { views::kv(ui, "Engine gaps", &missing.join(", ")); }
}
