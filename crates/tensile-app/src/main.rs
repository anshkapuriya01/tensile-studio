//! Tensile Studio: the egui desktop app. Layout: sidebar | main section | (preview) | explorer, status bar
//! below, toasts and the permission card on top. All engine work runs on the tokio runtime owned by `State`.
mod bridge;
mod features;
mod highlight;
mod snapshot;
mod state;
mod theme;
mod views;
mod widgets;
mod updater;
mod paste;
mod cloud;

use eframe::egui::{self, Key, KeyboardShortcut, Modifiers};
use state::{Section, State};
use theme::*;

struct App {
    state: State,
    snap: Option<snapshot::Driver>,
}

impl App {
    fn new(cc: &eframe::CreationContext<'_>) -> App {
        let loaded = theme::install_fonts(&cc.egui_ctx);
        theme::install_style(&cc.egui_ctx);
        let mut state = State::new(&cc.egui_ctx);
        state.fonts_loaded = loaded;
        if let Ok(ws) = std::env::var("TENSILE_WORKSPACE") { state.open_workspace(ws.into()); }
        if let Ok(sec) = std::env::var("TENSILE_SECTION") { if let Some(s) = section_named(&sec) { state.section = s; } }
        App { state, snap: snapshot::Driver::from_env() }
    }
}

pub fn section_named(s: &str) -> Option<Section> {
    Some(match s.to_lowercase().as_str() { "home" => Section::Home, "changes" => Section::Changes, "pulls" | "prs" => Section::Pulls, "runs" => Section::Runs, "library" => Section::Library, "cloud" => Section::Cloud, "settings" => Section::Settings, _ => return None })
}

impl State {
    pub fn new_chat(&mut self) {
        self.section = Section::Home;
        self.selected_thread = None;
        self.correction = None;
        self.focus_composer = true;
    }
}

fn shortcuts(ctx: &egui::Context, s: &mut State) {
    let sc = |m: Modifiers, k: Key| ctx.input_mut(|i| i.consume_shortcut(&KeyboardShortcut::new(m, k)));
    let cmd = Modifiers::COMMAND;
    let cmd_shift = Modifiers::COMMAND | Modifiers::SHIFT;
    if sc(cmd_shift, Key::P) || sc(cmd, Key::K) { views::palette::toggle(s); }
    if s.ov.palette { return; }
    if sc(cmd, Key::Slash) { s.ov.guide = !s.ov.guide; }
    if sc(cmd, Key::Num1) { s.section = Section::Home; }
    if sc(cmd, Key::Num2) && s.workspace.is_some() { s.section = Section::Changes; }
    if sc(cmd, Key::Num3) && s.workspace.is_some() { s.section = Section::Pulls; }
    if sc(cmd, Key::Num4) && s.workspace.is_some() { s.section = Section::Runs; }
    if sc(cmd, Key::Num5) { s.section = Section::Library; }
    if sc(cmd, Key::Num6) { s.section = Section::Cloud; s.cloud_refresh(); }
    if sc(cmd, Key::Comma) { s.section = Section::Settings; }
    if sc(cmd, Key::T) { s.new_chat(); }
    if sc(cmd_shift, Key::O) { s.show_clone = true; }
    if sc(cmd, Key::O) { s.choose_workspace(); }
    if sc(cmd, Key::N) { s.show_new_project = true; }
    if sc(cmd, Key::B) { s.show_explorer = !s.show_explorer; }
    if sc(cmd_shift, Key::R) { s.refresh_agents(); }
    if sc(Modifiers::NONE, Key::Escape) {
        if s.preview.is_some() { s.preview = None; } else if s.correction.is_some() { s.correction = None; }
    }
    // Files dropped on the window become attachments.
    let dropped: Vec<std::path::PathBuf> = ctx.input(|i| i.raw.dropped_files.iter().filter_map(|f| f.path.clone()).collect());
    if !dropped.is_empty() { s.add_attachments(dropped); }
    paste_files(ctx, s);
}

/// Cmd+V in the chat screens: files copied in Finder and copied images become attachments (text pastes as usual).
/// egui only sends a Paste event when the clipboard holds text, so the V key release is the signal for an image.
fn paste_files(ctx: &egui::Context, s: &mut state::State) {
    if s.section != Section::Home || s.workspace.is_none() { return; }
    let (text_paste, v_up) = ctx.input(|i| (
        i.events.iter().any(|e| matches!(e, egui::Event::Paste(_))),
        i.events.iter().any(|e| matches!(e, egui::Event::Key { key: Key::V, pressed: false, modifiers, .. } if modifiers.command)),
    ));
    let recent = s.paste_handled.is_some_and(|t| t.elapsed() < std::time::Duration::from_millis(1500));
    if !(text_paste || (v_up && !recent)) { return; }
    s.paste_handled = Some(std::time::Instant::now());
    let files = match paste::read() { paste::Clip::Files(f) => f, paste::Clip::Image(p) => vec![p], paste::Clip::Nothing => return };
    // The clipboard also holds the file names as text; don't type them into the box.
    ctx.input_mut(|i| i.events.retain(|e| !matches!(e, egui::Event::Paste(_))));
    let before = s.composer_attachments.len();
    s.add_attachments(files); // refused files raise their own toast
    let added = s.composer_attachments.len() - before;
    if added > 0 { s.toast(format!("Attached {added} pasted file{}.", if added == 1 { "" } else { "s" }), false); }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // TENSILE_FPS=1 prints frames per second and what asked for the repaint (for finding idle redraws).
        if std::env::var_os("TENSILE_FPS").is_some() {
            use std::sync::atomic::{AtomicU64, Ordering};
            static FRAMES: AtomicU64 = AtomicU64::new(0);
            static START: AtomicU64 = AtomicU64::new(0);
            let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
            if START.load(Ordering::Relaxed) != now {
                eprintln!("fps {} causes {:?}", FRAMES.swap(0, Ordering::Relaxed), ctx.repaint_causes());
                START.store(now, Ordering::Relaxed);
            }
            FRAMES.fetch_add(1, Ordering::Relaxed);
        }
        let s = &mut self.state;
        s.poll(ctx);
        if let Some(d) = &mut self.snap { d.step(ctx, s); }
        shortcuts(ctx, s);
        if s.section != Section::Settings { s.settings_appeared(false); }

        egui::TopBottomPanel::bottom("status").exact_height(26.0).frame(egui::Frame::new().fill(SHELL).inner_margin(egui::Margin::symmetric(14, 0)))
            .show_separator_line(false).show(ctx, |ui| {
                let r = ui.max_rect();
                ui.painter().hline(r.x_range().expand(14.0), r.top(), egui::Stroke::new(1.0_f32, HAIRLINE));
                views::overlays::status_bar(ui, s);
            });
        egui::SidePanel::left("sidebar").default_width(272.0).width_range(220.0..=380.0).resizable(true)
            .frame(egui::Frame::new().fill(SHELL)).show(ctx, |ui| views::sidebar::show(ui, s));
        if s.show_explorer && s.workspace.is_some() {
            egui::SidePanel::right("explorer").default_width(280.0).width_range(220.0..=460.0).resizable(true)
                .frame(egui::Frame::new().fill(SHELL)).show(ctx, |ui| views::explorer::show(ui, s));
        }
        if s.preview.is_some() {
            egui::SidePanel::right("preview").default_width(620.0).width_range(360.0..=900.0).resizable(true)
                .frame(egui::Frame::new().fill(BASE)).show(ctx, |ui| views::explorer::preview(ui, s));
        }
        egui::CentralPanel::default().frame(egui::Frame::new().fill(CANVAS)).show(ctx, |ui| {
            let top = ui.max_rect();
            widgets::drag_area(ui, egui::Rect::from_min_size(top.min, egui::vec2(top.width(), 28.0)));
            match s.section {
                Section::Home => views::home::show(ui, s),
                Section::Changes => views::changes::show(ui, s),
                Section::Pulls => views::pulls::show(ui, s),
                Section::Runs => views::runs::show(ui, s),
                Section::Library => views::library::show(ui, s),
                Section::Cloud => views::cloud::show(ui, s),
                Section::Settings => views::settings::show(ui, s),
            }
        });
        views::overlays::dialogs(ctx, s);
        views::pulls::sheets(ctx, s);
        views::guide::show(ctx, s);
        views::first_run::show(ctx, s);
        views::palette::show(ctx, s);
        views::overlays::permission(ctx, s);
        views::overlays::rename(ctx, s);
        views::update::sheet(ctx, s);
        views::cloud::sheet(ctx, s);
        views::cloud::confirm_sheet(ctx, s);
        views::update::install_overlay(ctx, s);
        views::overlays::toasts(ctx, s);
        if let Some(d) = &mut self.snap { d.after(ctx); }
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) { self.state.shutdown(); }
}

fn main() -> eframe::Result<()> {
    bridge::install_panic_hook();
    let vp = egui::ViewportBuilder::default()
        .with_title("Tensile Studio")
        .with_app_id("app.tensile.studio.rs")
        // TENSILE_WINDOW=WxH (snapshot checks of long pages) overrides the starting size.
        .with_inner_size(std::env::var("TENSILE_WINDOW").ok().and_then(|v| { let (w, h) = v.split_once('x')?; Some([w.parse::<f32>().ok()?, h.parse::<f32>().ok()?]) }).unwrap_or([1480.0, 920.0]))
        .with_min_inner_size([1180.0, 740.0])
        .with_fullsize_content_view(true)
        .with_titlebar_shown(false)
        .with_title_shown(false)
        .with_drag_and_drop(true);
    let opts = eframe::NativeOptions { viewport: vp, persist_window: true, ..Default::default() };
    eframe::run_native("Tensile Studio", opts, Box::new(|cc| Ok(Box::new(App::new(cc)))))
}
