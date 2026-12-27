//! Connectors: the MCP servers agents may use. The list on the left; on the right the catalog, the form for your own,
//! or one connector with its state, its settings and a place to run its tools by hand.
use crate::icons::{self, Ic};
use crate::state::{Section, State};
use crate::theme::{self as t, *};
use crate::views;
use crate::widgets as w;
use eframe::egui::{self, pos2, vec2, Align2, CornerRadius, Id, Rect, Sense, Ui};
use serde_json::{json, Map, Value};
use std::collections::{BTreeMap, HashMap};
use std::time::Instant;
use tensile_core::exec::grok_bot as grok;
use tensile_core::model::{RunKind, RunStatus};
use tensile_core::mcp::{self, Access, Approval, Connector, Found, McpError, Preset, Secrets, Tool, Transport};

#[derive(Clone, PartialEq, Default)]
pub enum Page { #[default] Browse, Custom, GrokBot, One(String) }

#[derive(Clone)]
enum Status { Connecting, Ready(Vec<Tool>), SignIn, Failed(String) }

/// What a tool run gave back.
struct Outcome { text: String, failed: bool, image: Option<egui::TextureHandle>, ms: u128 }

#[derive(Default)]
struct Form { name: String, kind: usize, url: String, command: String, pairs: Vec<(String, String)>, config: String, error: Option<String> }

#[derive(Default)]
pub struct Model {
    pub page: Page,
    status: HashMap<String, Status>,
    /// The tool open in the playground, per connector.
    tool: HashMap<String, String>,
    /// What was typed for each (connector, tool), by argument name.
    values: HashMap<(String, String), BTreeMap<String, String>>,
    results: HashMap<(String, String), Outcome>,
    running: Option<(String, String, Instant, tokio::task::AbortHandle)>,
    signing: Option<(String, tokio::task::AbortHandle)>,
    /// Servers other apps on this Mac use; None until looked for.
    found: Option<Vec<Found>>,
    looking: bool,
    form: Form,
    key: String,
    confirm_remove: bool,
    /// The webhook being typed on Grok Bot's page: address, key, what is wrong with it.
    hook: (String, String, Option<String>),
    /// Grok Bot's page: the steps said to be done (this Mac linked, the message sent), the one opened by hand, and
    /// whether its webhook is being replaced.
    grok_done: [bool; 2],
    grok_open: Option<usize>,
    grok_edit: bool,
}

// MARK: actions

impl State {
    /// Connects and lists the tools, for showing (agents open their own connections through the same pool).
    fn connector_check(&mut self, id: &str) {
        let Some(c) = self.settings.connectors.iter().find(|c| c.id == id && c.enabled).cloned() else { return };
        self.mcp.status.insert(c.id.clone(), Status::Connecting);
        let (bg, cwd) = (self.bg.clone(), self.connector_dir());
        self.bg.rt.spawn(async move {
            let r = async { mcp::connect(&c, &cwd).await?.tools().await }.await;
            bg.send(Box::new(move |s: &mut State| {
                // It may have been changed or removed meanwhile.
                if !s.settings.connectors.iter().any(|x| x.id == c.id && x.enabled && x.transport == c.transport) { return; }
                s.mcp.status.insert(c.id, match r { Ok(t) => Status::Ready(t), Err(McpError::SignIn) => Status::SignIn, Err(McpError::Failed(m)) => Status::Failed(m) });
            }));
        });
    }
    /// The folder programs start in, the same one agents use, so both share a connection.
    fn connector_dir(&self) -> std::path::PathBuf { self.workspace.clone().unwrap_or_else(tensile_core::paths::scratch_dir) }

    /// Adds a connector with its keys, opens its page and connects.
    fn connector_add(&mut self, c: Connector, secrets: Secrets) {
        let id = c.id.clone();
        self.settings.connectors.push(c);
        self.mcp.page = Page::One(id.clone());
        self.connector_keys(&id, secrets);
    }
    /// Saves a connector's keys to the Keychain, then connects with them.
    fn connector_keys(&mut self, id: &str, secrets: Secrets) {
        self.mcp.status.insert(id.into(), Status::Connecting);
        let (a, b) = (id.to_string(), id.to_string());
        self.bg.blocking(move || secrets.save(&a), move |s, ok| {
            if ok != Some(true) { s.toast("The key couldn't be saved to the Keychain.", true); }
            mcp::disconnect(&b);
            s.connector_check(&b);
        });
    }
    fn connector_remove(&mut self, id: &str) {
        self.settings.connectors.retain(|c| c.id != id);
        self.mcp.status.remove(id);
        self.mcp.results.retain(|k, _| k.0 != id);
        self.mcp.values.retain(|k, _| k.0 != id);
        if self.mcp.signing.as_ref().is_some_and(|x| x.0 == id) { if let Some((_, h)) = self.mcp.signing.take() { h.abort(); } }
        self.mcp.page = Page::Browse;
        mcp::disconnect(id);
        let id = id.to_string();
        self.bg.blocking(move || Secrets::default().save(&id), |_, _| {});
    }
    /// The service's own sign-in page in the browser; what comes back goes to the Keychain.
    fn connector_sign_in(&mut self, id: &str) {
        let Some(Transport::Http { url }) = self.settings.connectors.iter().find(|c| c.id == id).map(|c| c.transport.clone()) else { return };
        let (bg, cid) = (self.bg.clone(), id.to_string());
        let h = self.bg.rt.spawn(async move {
            let r = mcp::oauth::sign_in(&url, |page| { let _ = open::that(page); }).await;
            bg.send(Box::new(move |s: &mut State| {
                if !s.mcp.signing.as_ref().is_some_and(|x| x.0 == cid) { return; }
                s.mcp.signing = None;
                match r {
                    Ok(tokens) => s.connector_keys(&cid, Secrets { oauth: Some(tokens), ..Default::default() }),
                    Err(e) => { s.mcp.status.insert(cid, Status::Failed(e.to_string())); }
                }
            }));
        });
        self.mcp.signing = Some((id.into(), h.abort_handle()));
    }
    fn connector_run(&mut self, id: &str, tool: &str, args: Value) {
        let Some(c) = self.settings.connectors.iter().find(|c| c.id == id).cloned() else { return };
        let (bg, cwd, key) = (self.bg.clone(), self.connector_dir(), (id.to_string(), tool.to_string()));
        let started = Instant::now();
        self.mcp.results.remove(&key);
        let k = key.clone();
        let h = self.bg.rt.spawn(async move {
            let r = async { mcp::connect(&c, &cwd).await?.call(&k.1, args).await }.await;
            let ms = started.elapsed().as_millis();
            let (text, failed, picture) = match &r {
                Ok(v) => { let (text, bad) = mcp::result_text(v); (text, bad, mcp::result_image(v).and_then(|(_, b)| decode(&b))) }
                Err(e) => (e.to_string(), true, None),
            };
            let signed_out = r == Err(McpError::SignIn);
            bg.send(Box::new(move |s: &mut State| {
                if s.mcp.running.as_ref().is_some_and(|x| x.0 == k.0 && x.1 == k.1) { s.mcp.running = None; }
                if signed_out { s.mcp.status.insert(k.0.clone(), Status::SignIn); }
                let image = picture.map(|i| s.bg.ctx.load_texture(format!("mcp-{}-{}", k.0, k.1), i, egui::TextureOptions::LINEAR));
                s.mcp.results.insert(k, Outcome { text, failed, image, ms });
            }));
        });
        self.mcp.running = Some((key.0, key.1, started, h.abort_handle()));
    }
    /// Snapshot driver: opens a connector's page and runs its example. False until it is connected.
    pub fn connector_demo(&mut self, id: &str) -> bool {
        if !self.settings.connectors.iter().any(|c| c.id == id) {
            let Some(p) = mcp::preset(id) else { return true };
            self.connector_add(p.connector(None, &self.settings.connectors), Secrets::default());
        }
        self.mcp.page = Page::One(id.into());
        let Some(Status::Ready(_)) = self.mcp.status.get(id) else { return matches!(self.mcp.status.get(id), Some(Status::Failed(_) | Status::SignIn)) };
        let Some((tool, args)) = mcp::preset(id).and_then(|p| p.example) else { return true };
        if self.mcp.results.contains_key(&(id.to_string(), tool.to_string())) { return true; }
        if self.mcp.running.is_none() { self.connector_run(id, tool, serde_json::from_str(args).unwrap_or(Value::Null)); }
        false
    }
}

/// A picture a tool returned, at most 1600 px on its longer side.
fn decode(bytes: &[u8]) -> Option<egui::ColorImage> {
    let mut r = image::ImageReader::new(std::io::Cursor::new(bytes)).with_guessed_format().ok()?;
    // A server could send a tiny file that unpacks into gigabytes.
    let mut limits = image::Limits::default();
    limits.max_alloc = Some(256 << 20);
    r.limits(limits);
    let img = r.decode().ok()?.thumbnail(1600, 1600).to_rgba8();
    Some(egui::ColorImage::from_rgba_unmultiplied([img.width() as usize, img.height() as usize], &img))
}

// MARK: the screen

pub fn show(ui: &mut Ui, s: &mut State) {
    let ids: Vec<String> = s.settings.connectors.iter().filter(|c| c.enabled && !s.mcp.status.contains_key(&c.id)).map(|c| c.id.clone()).collect();
    for id in ids { s.connector_check(&id); }
    if let Page::One(id) = &s.mcp.page { if !s.settings.connectors.iter().any(|c| c.id == *id) { s.mcp.page = Page::Browse; } }
    views::page_header(ui, s, "Connectors", Some("Let agents use other services and programs, through MCP."), |_, _| {});
    let full = ui.available_rect_before_wrap();
    let rail_w = 248.0;
    let mut rail = ui.new_child(egui::UiBuilder::new().max_rect(Rect::from_min_size(full.min, vec2(rail_w, full.height())).shrink2(vec2((views::EDGE - views::ROW_PAD) as f32, 14.0))).layout(egui::Layout::top_down(egui::Align::Min)));
    list(&mut rail, s);
    let body = Rect::from_min_max(pos2(full.left() + rail_w, full.top()), full.max);
    let mut ui = ui.new_child(egui::UiBuilder::new().max_rect(body).layout(egui::Layout::top_down(egui::Align::Min)));
    ui.set_clip_rect(body.intersect(ui.clip_rect()));
    let page = s.mcp.page.clone();
    let salt = match &page { Page::Browse => "browse", Page::Custom => "custom", Page::GrokBot => "grok-bot", Page::One(id) => id }.to_string();
    egui::ScrollArea::vertical().id_salt(("connectors", salt)).auto_shrink([false, false]).show(&mut ui, |ui| {
        egui::Frame::new().inner_margin(egui::Margin { left: views::PANE - views::ROW_PAD, right: views::EDGE, top: 18, bottom: 32 }).show(ui, |ui| {
            ui.set_width(ui.available_width().min(if matches!(page, Page::Custom | Page::GrokBot) { 620.0 } else { 940.0 }));
            match page { Page::Browse => browse(ui, s), Page::Custom => custom(ui, s), Page::GrokBot => grok_bot(ui, s), Page::One(id) => one(ui, s, &id) }
            w::snapshot_scroll_end(ui);
        });
    });
}

fn list(ui: &mut Ui, s: &mut State) {
    ui.spacing_mut().item_spacing.y = 2.0;
    for (page, ic, label) in [(Page::Browse, Ic::Search, "Browse"), (Page::Custom, Ic::Plus, "Add your own")] {
        let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 34.0), Sense::click());
        row_fill(ui, r, &resp, s.mcp.page == page);
        icons::at(ui.painter(), pos2(r.left() + 19.0, r.center().y), 18.0, ic, TEXT2);
        ui.painter().text(pos2(r.left() + 36.0, r.center().y), Align2::LEFT_CENTER, label, t::ui_m(12.0), TEXT);
        if resp.clicked() { s.mcp.page = page; }
    }
    let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 34.0), Sense::click());
    row_fill(ui, r, &resp, s.mcp.page == Page::GrokBot);
    views::provider_mark(ui.painter(), Rect::from_center_size(pos2(r.left() + 19.0, r.center().y), vec2(20.0, 20.0)), grok::FAMILY);
    ui.painter().text(pos2(r.left() + 36.0, r.center().y), Align2::LEFT_CENTER, grok::FAMILY, t::ui_m(12.0), TEXT);
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, grok::FAMILY));
    if resp.clicked() { s.mcp.page = Page::GrokBot; s.mcp.confirm_remove = false; }
    ui.add_space(16.0);
    if s.settings.connectors.is_empty() {
        ui.horizontal(|ui| { ui.add_space(10.0); w::wrap(ui, "Connectors you add appear here.", t::ui(11.0), TEXT3); });
        return;
    }
    egui::ScrollArea::vertical().id_salt("connector-list").auto_shrink([false, true]).show(ui, |ui| {
        for c in s.settings.connectors.clone() {
            let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 46.0), Sense::click());
            row_fill(ui, r, &resp, s.mcp.page == Page::One(c.id.clone()));
            let st = s.mcp.status.get(&c.id).filter(|_| c.enabled);
            mark(ui.painter(), Rect::from_center_size(pos2(r.left() + 24.0, r.center().y), vec2(28.0, 28.0)), &c.name, st.is_some());
            let clip = ui.painter().with_clip_rect(r.shrink2(vec2(6.0, 0.0)));
            clip.text(pos2(r.left() + 48.0, r.center().y - 8.0), Align2::LEFT_CENTER, &c.name, t::ui_m(12.0), TEXT);
            let (line, col) = status_line(&c, st);
            clip.text(pos2(r.left() + 48.0, r.center().y + 8.0), Align2::LEFT_CENTER, line, t::ui(10.0), col);
            if resp.clicked() { s.mcp.page = Page::One(c.id.clone()); s.mcp.confirm_remove = false; s.mcp.key.clear(); }
        }
    });
}

/// A service's mark: its logo, else its initials. Dimmed while it is off.
fn mark(p: &egui::Painter, r: Rect, name: &str, on: bool) {
    if crate::logos::paint(p, r, name) { return; }
    p.rect_filled(r, soft(r.height(), 26.0), LIFT);
    p.text(r.center(), Align2::CENTER_CENTER, views::provider_initials(name), t::ui_b((r.height() * 0.38).round()), if on { TEXT } else { TEXT3 });
}

fn row_fill(ui: &Ui, r: Rect, resp: &egui::Response, active: bool) {
    let k = crate::anim::spring(ui.ctx(), resp.id.with("fill"), if active { 1.0 } else if resp.hovered() { 0.55 } else { 0.0 }, crate::anim::SMOOTH).clamp(0.0, 1.0);
    if k > 0.01 { ui.painter().rect_filled(r, CornerRadius::same(10), mix(CANVAS, RAISED2, k)); }
    if resp.hovered() { ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand); }
}

fn status_line(c: &Connector, st: Option<&Status>) -> (String, egui::Color32) {
    if !c.enabled { return ("Off".into(), TEXT3); }
    match st {
        Some(Status::Ready(t)) => (format!("{} tool{}", t.len(), if t.len() == 1 { "" } else { "s" }), TEXT3),
        Some(Status::SignIn) => ("Needs a sign-in".into(), AMBER),
        Some(Status::Failed(_)) => ("Can't connect".into(), EMBER),
        _ => ("Connecting…".into(), TEXT3),
    }
}

// MARK: catalog

fn browse(ui: &mut Ui, s: &mut State) {
    if s.mcp.found.is_none() && !s.mcp.looking {
        s.mcp.looking = true;
        let ws = s.workspace.clone();
        s.bg.blocking(move || mcp::found(ws.as_deref()), |s, r| { s.mcp.looking = false; s.mcp.found = Some(r.unwrap_or_default()); });
    }
    let mut add: Option<(Connector, Secrets, bool)> = None;
    let has = |s: &State, t: &Transport| s.settings.connectors.iter().find(|c| c.transport == *t).map(|c| c.id.clone());
    // Already set up elsewhere comes first: those work with one click.
    let found: Vec<Found> = s.mcp.found.iter().flatten().filter(|f| has(s, &f.connector.transport).is_none()).cloned().collect();
    for (title, own) in [("Ready to use", false), ("Uses your account", true)] {
        let list: Vec<&Preset> = mcp::CATALOG.iter().filter(|p| matches!(p.access, Access::SignIn | Access::Key(..)) == own).collect();
        w::text(ui, title, t::display(20.0), TEXT);
        ui.add_space(6.0);
        pairs(ui, list.len(), |ui, i| {
            let p = list[i];
            let mine = s.settings.connectors.iter().find(|c| mcp::preset_of(c).is_some_and(|q| q.id == p.id)).map(|c| c.id.clone());
            let need = match p.access { Access::Open => "", Access::SignIn => "You sign in with your browser.", Access::Key(..) => "It needs an access token.", Access::Folder => "You choose the folder." };
            if entry(ui, p.name, p.blurb, need, mine.is_some()).clicked() {
                match mine { Some(id) => s.mcp.page = Page::One(id), None => add = from_preset(s, p) }
            }
        });
        ui.add_space(24.0);
    }
    ui.horizontal(|ui| {
        w::text(ui, "Already on this Mac", t::display(20.0), TEXT);
        if s.mcp.looking { w::spinner(ui, 13.0); }
        else if icons::button(ui, Ic::Refresh, 30.0, false).on_hover_text("Look again").clicked() { s.mcp.found = None; }
    });
    w::wrap(ui, "Set up in another app or in this project's .mcp.json. Adding one copies its settings and keys; a program starts only after you add it.", t::ui(11.5), TEXT3);
    ui.add_space(8.0);
    if found.is_empty() && !s.mcp.looking { w::text(ui, "Nothing new found.", t::ui(12.0), TEXT3); }
    pairs(ui, found.len(), |ui, i| {
        let f = &found[i];
        if entry(ui, &f.connector.name, &format!("From {}", f.source), &f.connector.target(), false).clicked() {
            add = Some((Connector { id: mcp::new_id(&f.connector.name, &s.settings.connectors), ..f.connector.clone() }, f.secrets.clone(), false));
        }
    });
    if let Some((c, k, sign_in)) = add {
        let id = c.id.clone();
        s.connector_add(c, k);
        if sign_in { s.connector_sign_in(&id); }
    }
}

fn from_preset(s: &State, p: &Preset) -> Option<(Connector, Secrets, bool)> {
    let folder = if p.access == Access::Folder { Some(rfd::FileDialog::new().set_title("Folder agents may read and edit").pick_folder()?) } else { None };
    Some((p.connector(folder.as_deref(), &s.settings.connectors), Secrets::default(), p.access == Access::SignIn))
}

/// `n` entries in two columns, one when the page is narrow.
fn pairs(ui: &mut Ui, n: usize, mut add: impl FnMut(&mut Ui, usize)) {
    let cols = if ui.available_width() >= 660.0 { 2 } else { 1 };
    let gap = 20.0;
    let cw = (ui.available_width() - gap * (cols - 1) as f32) / cols as f32;
    ui.spacing_mut().item_spacing.y = 4.0;
    for from in (0..n).step_by(cols) {
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            for i in from..(from + cols).min(n) { ui.allocate_ui_with_layout(vec2(cw, 72.0), egui::Layout::top_down(egui::Align::Min), |ui| { ui.set_width(cw); add(ui, i); }); }
        });
    }
}

/// One entry of the catalog: the whole row adds it (or opens it once added). `more` shows on hover.
fn entry(ui: &mut Ui, name: &str, about: &str, more: &str, added: bool) -> egui::Response {
    let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 72.0), Sense::click());
    if !ui.is_rect_visible(r) { return resp; }
    // The fill reaches past the column, so logos and headings share one left edge.
    row_fill(ui, r.expand2(vec2(10.0, 0.0)), &resp, false);
    let tile = Rect::from_center_size(pos2(r.left() + 20.0, r.center().y), vec2(40.0, 40.0));
    if name == "Files" { ui.painter().rect_filled(tile, 10.0, RAISED2); icons::at(ui.painter(), tile.center(), 24.0, Ic::Folder, TEXT); } else { mark(ui.painter(), tile, name, true); }
    let x = r.left() + 54.0;
    let room = r.right() - 62.0 - x;
    let q = ui.painter();
    let fit = |s: &str, font, color, rows: usize| ui.fonts_mut(|f| { let mut j = w::job(s, font, color, 0.0); j.wrap.max_width = room; j.wrap.max_rows = rows; j.wrap.break_anywhere = rows == 1; j.wrap.overflow_character = Some('…'); f.layout_job(j) });
    let (title, body) = (fit(name, t::ui_b(13.0), TEXT, 1), fit(about, t::ui(11.0), TEXT3, 2));
    let mut y = r.center().y - (title.size().y + 3.0 + body.size().y) / 2.0;
    for g in [title, body] { let h = g.size().y; q.galley(pos2(x, y), g, TEXT2); y += h + 3.0; }
    let hot = resp.hovered() || resp.has_focus();
    let b = Rect::from_center_size(pos2(r.right() - 26.0, r.center().y), vec2(52.0, 26.0));
    q.rect_filled(b, soft(26.0, 9.0), if hot && !added { TEXT } else { LIFT });
    q.text(b.center(), Align2::CENTER_CENTER, if added { "Open" } else { "Add" }, t::ui_m(11.0), if hot && !added { INK } else { TEXT });
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, format!("{} {name}", if added { "Open" } else { "Add" })));
    if more.is_empty() { resp } else { resp.on_hover_text(more) }
}

// MARK: your own

fn custom(ui: &mut Ui, s: &mut State) {
    ui.spacing_mut().item_spacing.y = 10.0;
    w::text(ui, "Add your own", t::display(20.0), TEXT);
    let mut f = std::mem::take(&mut s.mcp.form);
    if w::segment(ui, &["Address".to_string(), "Program".to_string(), "Paste a config".to_string()], &mut f.kind, &[]) { f.error = None; f.pairs.clear(); }
    w::wrap(ui, match f.kind { 0 => "A server on the web or your network that speaks MCP over HTTP.", 1 => "A command that starts an MCP server on this Mac. It runs with your access, so add only ones you trust.",
        _ => "The JSON from a server's instructions, with \"mcpServers\" in it. Any programs it names run with your access, so add only ones you trust." }, t::ui(11.5), TEXT3);
    let wide = ui.available_width() - 20.0;
    let mut go = false;
    if f.kind < 2 {
        w::label(ui, "Name");
        let r = w::field(ui, &mut f.name, "My server", t::ui(12.5), false, wide);
        go |= entered(ui, &r);
        w::label(ui, if f.kind == 0 { "Address" } else { "Command" });
        let r = if f.kind == 0 { w::field(ui, &mut f.url, "https://example.com/mcp", t::mono(12.0), false, wide) } else { w::field(ui, &mut f.command, "npx -y some-mcp-server --option value", t::mono(12.0), false, wide) };
        go |= entered(ui, &r);
        w::label(ui, if f.kind == 0 { "Headers" } else { "Environment variables" });
        w::wrap(ui, if f.kind == 0 { "For a key, use Authorization with the value Bearer and your key. Leave empty if it has its own sign-in page. Values are kept in the Keychain." } else { "For keys the program needs. Values are kept in the Keychain." }, t::ui(11.0), TEXT3);
        let mut drop = None;
        for (i, (k, v)) in f.pairs.iter_mut().enumerate() {
            ui.horizontal(|ui| {
                w::field(ui, k, if f.kind == 0 { "Authorization" } else { "API_KEY" }, t::mono(11.5), false, 170.0);
                let rest = ui.available_width() - 56.0;
                w::field(ui, v, "Value", t::mono(11.5), true, rest);
                if icons::button(ui, Ic::Close, 30.0, false).on_hover_text("Remove").clicked() { drop = Some(i); }
            });
        }
        if let Some(i) = drop { f.pairs.remove(i); }
        if w::quiet_small(ui, if f.kind == 0 { "Add header" } else { "Add variable" }, TEXT, true).clicked() { f.pairs.push(Default::default()); }
    } else {
        egui::Frame::new().fill(BASE).corner_radius(CornerRadius::same(10)).inner_margin(egui::Margin::same(12)).show(ui, |ui| {
            ui.add(egui::TextEdit::multiline(&mut f.config).font(t::mono(11.5)).text_color(TEXT).frame(false).desired_rows(10).desired_width(f32::INFINITY)
                .hint_text(egui::RichText::new("{\n  \"mcpServers\": {\n    \"name\": { \"command\": \"npx\", \"args\": [\"-y\", \"some-mcp-server\"] }\n  }\n}").font(t::mono(11.5)).color(TEXT4)));
        });
    }
    if let Some(e) = &f.error { w::wrap(ui, e, t::ui(12.0), EMBER); }
    ui.add_space(4.0);
    let ready = match f.kind { 0 => !f.url.trim().is_empty(), 1 => !f.command.trim().is_empty(), _ => !f.config.trim().is_empty() };
    if (w::primary(ui, "Add connector", ready).clicked() || go) && ready {
        match f.read(&s.settings.connectors) {
            Ok(list) => { s.mcp.form = Form::default(); for (c, k) in list { s.connector_add(c, k); } return; }
            Err(e) => f.error = Some(e),
        }
    }
    s.mcp.form = f;
}

fn entered(ui: &Ui, r: &egui::Response) -> bool { r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) }

impl Form {
    /// The connectors the form describes, or what is wrong with it.
    fn read(&self, taken: &[Connector]) -> Result<Vec<(Connector, Secrets)>, String> {
        if self.kind == 2 {
            let mut all = taken.to_vec();
            return Ok(mcp::from_config(&self.config)?.into_iter().map(|f| {
                let c = Connector { id: mcp::new_id(&f.connector.name, &all), ..f.connector };
                all.push(c.clone());
                (c, f.secrets)
            }).collect());
        }
        let mut pairs = BTreeMap::new();
        for (k, v) in &self.pairs {
            let (k, v) = (k.trim(), v.trim());
            match (k.is_empty(), v.is_empty()) { (true, true) => {} (true, false) => return Err("One of the values has no name.".into()), (false, true) => return Err(format!("{k} has no value.")), _ => { pairs.insert(k.to_string(), v.to_string()); } }
        }
        let (transport, secrets) = if self.kind == 0 { (Transport::Http { url: self.url.trim().into() }, Secrets { headers: pairs, ..Default::default() }) } else {
            let mut words = mcp::split_command(&self.command)?;
            if words.is_empty() { return Err("Enter the command that starts the server.".into()); }
            (Transport::Stdio { command: words.remove(0), args: words }, Secrets { env: pairs, ..Default::default() })
        };
        let c = Connector { id: mcp::new_id(&self.name, taken), name: self.name.trim().into(), transport, enabled: true, approval: Approval::Ask };
        c.check()?;
        Ok(vec![(c, secrets)])
    }
}

// MARK: Grok Bot

/// Giving Grok Bot work from Tensile. Connected: start a chat or test it. Not yet: three steps, one open at a time.
fn grok_bot(ui: &mut Ui, s: &mut State) {
    let agent = s.agent(Some(grok::AGENT_ID)).cloned();
    ui.spacing_mut().item_spacing.y = 12.0;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 16.0;
        let (r, _) = ui.allocate_exact_size(vec2(56.0, 56.0), Sense::hover());
        views::provider_mark(ui.painter(), r, grok::FAMILY);
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 4.0;
            ui.add_space(5.0);
            w::text(ui, grok::FAMILY, t::display(24.0), TEXT);
            let (line, c) = if agent.is_some() { ("Connected", MINT) } else { ("Not connected", TEXT3) };
            w::text(ui, line, t::ui(11.5), c);
        });
        if agent.is_none() { return; }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if s.mcp.confirm_remove {
                if w::quiet_small(ui, "Keep", TEXT, true).clicked() { s.mcp.confirm_remove = false; }
                if w::quiet_small(ui, "Remove its webhook", EMBER, true).clicked() {
                    (s.mcp.confirm_remove, s.mcp.grok_edit) = (false, false);
                    s.bg.blocking(|| tensile_core::keychain::set(grok::ACCOUNT, None), |s, _| s.agents.retain(|a| a.id != grok::AGENT_ID));
                }
            } else if icons::button(ui, Ic::Trash, 32.0, false).on_hover_text("Disconnect").clicked() { s.mcp.confirm_remove = true; }
        });
    });
    w::wrap(ui, "Give Grok Bot work from any chat. It works on its own computer in the cloud and answers here.", t::ui(12.5), TEXT2);
    match agent {
        Some(a) => grok_ready(ui, s, &a),
        None => grok_steps(ui, s),
    }
    w::wrap(ui, "Each message sends Grok Bot your words, the chat so far, the project's file list and its main files. Runs count toward your Grok Bot usage.", t::ui(11.0), TEXT3);
}

fn grok_ready(ui: &mut Ui, s: &mut State, a: &tensile_core::AgentDescriptor) {
    let test = s.all_runs().filter(|r| r.kind == RunKind::Probe && r.agent.id == grok::AGENT_ID).max_by_key(|r| r.started_at).map(|r| (r.id.clone(), r.status, r.error.clone()));
    let testing = test.as_ref().is_some_and(|t| t.1.is_active());
    ui.horizontal_wrapped(|ui| {
        if w::primary(ui, "Start a chat", true).clicked() { s.new_chat(); s.actor_id = Some(a.id.clone()); s.section = Section::Home; }
        match &test {
            Some((id, ..)) if testing => { if w::quiet(ui, "Stop waiting", TEXT, true).clicked() { s.cancel_run(id); } }
            _ => { if w::quiet(ui, "Send a test", TEXT, true).clicked() { s.probe(a); } }
        }
        if w::quiet(ui, "Change webhook", TEXT, true).clicked() { s.mcp.grok_edit = !s.mcp.grok_edit; }
    });
    match &test {
        _ if testing => { ui.horizontal(|ui| { w::spinner(ui, 13.0); w::wrap(ui, "Waiting for its answer. If Grok Bot asks to use Tensile Studio, choose Always allow there.", t::ui(11.5), TEXT2); }); }
        Some((_, RunStatus::Succeeded, _)) => { w::text(ui, "The last test worked.", t::ui(11.5), MINT); }
        Some((_, RunStatus::Failed, Some(e))) => { w::wrap(ui, format!("The last test failed. {e}"), t::ui(11.5), EMBER); }
        _ => {}
    }
    if !s.cloud.online() {
        w::wrap(ui, "This Mac is offline in Tensile Cloud, so answers can't arrive.", t::ui(11.5), AMBER);
        if w::quiet_small(ui, "Open Cloud connect", TEXT, true).clicked() { s.section = Section::Cloud; }
    }
    if s.mcp.grok_edit { w::card(ui, 18, |ui| webhook_form(ui, s, "Save")); }
}

fn grok_steps(ui: &mut Ui, s: &mut State) {
    let on = s.cloud.online();
    let done = [on && s.mcp.grok_done[0], s.mcp.grok_done[1], false];
    let open = s.mcp.grok_open.unwrap_or_else(|| done.iter().position(|d| !d).unwrap_or(2));
    w::card(ui, 10, |ui| {
        ui.spacing_mut().item_spacing.y = 2.0;
        for (i, title) in ["Let Grok Bot reach this Mac", "Ask your Bot for a webhook", "Paste the webhook"].into_iter().enumerate() {
            let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 42.0), Sense::click());
            if i != open { row_fill(ui, r, &resp, false); }
            let c = pos2(r.left() + 20.0, r.center().y);
            if done[i] { ui.painter().circle_filled(c, 9.0, mix(RAISED, MINT, 0.25)); icons::at(ui.painter(), c, 14.0, Ic::Check, MINT); }
            else { ui.painter().circle_filled(c, 9.0, if i == open { WARM } else { LIFT }); }
            ui.painter().text(pos2(r.left() + 42.0, r.center().y), Align2::LEFT_CENTER, title, t::ui_m(13.0), if i == open { TEXT } else { TEXT2 });
            resp.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::Button, true, i == open, title));
            if resp.clicked() { s.mcp.grok_open = Some(i); }
            if i != open { continue; }
            egui::Frame::new().inner_margin(egui::Margin { left: 42, right: 14, top: 0, bottom: 16 }).show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 10.0;
                match i {
                    0 if !on => {
                        w::wrap(ui, "Its answers come through Tensile Cloud, and this Mac isn't online there yet.", t::ui(12.0), TEXT2);
                        if w::primary(ui, "Open Cloud connect", true).clicked() { s.section = Section::Cloud; }
                    }
                    0 => {
                        w::wrap(ui, "On the Tensile Cloud page, press Grok Bot next to this Mac and follow it. Skip this if your Bot can already use Tensile.", t::ui(12.0), TEXT2);
                        ui.horizontal_wrapped(|ui| {
                            if w::primary(ui, "Open Tensile Cloud", true).clicked() { let _ = open::that(tensile_core::cloud::dashboard_url()); }
                            if w::quiet(ui, "It's connected", TEXT, true).clicked() { s.mcp.grok_done[0] = true; s.mcp.grok_open = None; }
                        });
                    }
                    1 => {
                        w::wrap(ui, "Paste a ready-made message into a chat with your Bot. It sets up the routine that Tensile will start.", t::ui(12.0), TEXT2);
                        ui.horizontal_wrapped(|ui| {
                            if w::primary(ui, "Copy message and open Grok Bot", true).on_hover_text(grok::ROUTINE_REQUEST).clicked() {
                                ui.ctx().copy_text(grok::ROUTINE_REQUEST.into());
                                s.toast("Copied. Paste it in a chat with your Bot.", false);
                                let _ = open::that("grokbot://");
                                s.mcp.grok_done[1] = true;
                                s.mcp.grok_open = None;
                            }
                            if w::quiet(ui, "I have one", TEXT, true).clicked() { s.mcp.grok_done[1] = true; s.mcp.grok_open = None; }
                        });
                    }
                    _ => webhook_form(ui, s, "Connect"),
                }
            });
        }
    });
}

/// The webhook's address and key.
fn webhook_form(ui: &mut Ui, s: &mut State, action: &str) {
    ui.spacing_mut().item_spacing.y = 10.0;
    w::wrap(ui, "In Grok Bot, click the Bot's name at the top of the chat and open the routine. Copy both from its Webhook section.", t::ui(12.0), TEXT2);
    let wide = ui.available_width() - 20.0;
    let hook = &mut s.mcp.hook;
    w::label(ui, "POST to");
    let mut go = { let r = w::field(ui, &mut hook.0, "https://…/automations/webhook/…", t::mono(12.0), false, wide); entered(ui, &r) };
    w::label(ui, "Key");
    go |= { let r = w::field(ui, &mut hook.1, "Paste the key", t::mono(12.0), true, wide); entered(ui, &r) };
    if let Some(e) = &hook.2 { w::wrap(ui, e, t::ui(12.0), EMBER); }
    let ready = !hook.0.trim().is_empty() && !hook.1.trim().is_empty();
    if (w::primary(ui, action, ready).clicked() || go) && ready {
        match grok::Webhook::read(&hook.0, &hook.1) {
            Err(e) => hook.2 = Some(e),
            Ok(h) => s.bg.blocking(move || h.save(), |s, ok| {
                if ok != Some(true) { s.mcp.hook.2 = Some("The Keychain didn't save it. Try again.".into()); return; }
                (s.mcp.hook, s.mcp.grok_edit) = (Default::default(), false);
                if s.agent(Some(grok::AGENT_ID)).is_none() { s.agents.push(tensile_core::discovery::grok_bot_agent()); }
                s.toast("Grok Bot is connected. Send a test to see it answer.", false);
            }),
        }
    }
}

// MARK: one connector

fn one(ui: &mut Ui, s: &mut State, id: &str) {
    let Some(i) = s.settings.connectors.iter().position(|c| c.id == id) else { return };
    let c = s.settings.connectors[i].clone();
    let status = s.mcp.status.get(id).cloned().filter(|_| c.enabled);
    let running = s.mcp.running.as_ref().is_some_and(|r| r.0 == id);
    let signing = s.mcp.signing.as_ref().is_some_and(|x| x.0 == id);
    ui.spacing_mut().item_spacing.y = 10.0;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 14.0;
        let (r, _) = ui.allocate_exact_size(vec2(44.0, 44.0), Sense::hover());
        mark(ui.painter(), r, &c.name, c.enabled);
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 3.0;
            ui.add_space(3.0);
            w::text(ui, &c.name, t::display(22.0), TEXT);
            let (line, col) = status_line(&c, status.as_ref());
            w::text(ui, line, t::ui(11.0), col);
        });
        if matches!(status, Some(Status::Connecting)) || signing || running { w::spinner(ui, 14.0); }
        ui.spacing_mut().item_spacing.x = 8.0;
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let mut on = c.enabled;
            if w::switch(ui, &mut on).on_hover_text(if c.enabled { "Agents can use it. Click to turn it off." } else { "Agents can't use it. Click to turn it on." }).changed() {
                s.settings.connectors[i].enabled = on;
                s.mcp.status.remove(id);
                if on { s.connector_check(id); } else { mcp::disconnect(id); }
            }
            ui.add_space(6.0);
            if s.mcp.confirm_remove {
                if w::quiet_small(ui, "Keep", TEXT, true).clicked() { s.mcp.confirm_remove = false; }
                if w::quiet_small(ui, "Remove it and its keys", EMBER, true).clicked() { s.mcp.confirm_remove = false; let id = id.to_string(); s.later(move |s| s.connector_remove(&id)); }
            } else if icons::button(ui, Ic::Trash, 32.0, false).on_hover_text("Remove").clicked() { s.mcp.confirm_remove = true; }
            if let Some(p) = mcp::preset_of(&c) { if icons::button(ui, Ic::External, 32.0, false).on_hover_text(p.homepage).clicked() { let _ = open::that(p.homepage); } }
        });
    });
    w::trunc(ui, c.target(), t::mono(10.5), TEXT3).on_hover_text(c.target());

    match &status {
        Some(Status::SignIn) => sign_in(ui, s, &c, signing),
        Some(Status::Failed(m)) => {
            w::wrap(ui, m, t::ui(12.0), EMBER);
            ui.horizontal(|ui| {
                if w::quiet(ui, "Try again", TEXT, true).clicked() { mcp::disconnect(id); s.connector_check(id); }
                if matches!(c.transport, Transport::Http { .. }) && w::quiet(ui, "Sign in", TEXT, !signing).clicked() { s.connector_sign_in(id); }
            });
        }
        _ if signing => sign_in(ui, s, &c, true),
        _ => {}
    }
    ui.add_space(4.0);
    let across = ui.available_width() > 540.0;
    if !across { w::text(ui, "When an agent wants to change something with it", t::ui(12.0), TEXT2); }
    ui.horizontal(|ui| {
        ui.set_min_height(30.0);
        if across { w::text(ui, "When an agent wants to change something with it", t::ui(12.0), TEXT2); }
        let mut idx = (c.approval == Approval::Auto) as usize;
        if w::segment(ui, &["Ask me".to_string(), "Go ahead".to_string()], &mut idx, &[]) { s.settings.connectors[i].approval = if idx == 1 { Approval::Auto } else { Approval::Ask }; }
    });
    if let Some(Status::Ready(tools)) = &status { playground(ui, s, &c, tools); }
    else if !c.enabled { w::text(ui, "It is off, so agents don't see it.", t::ui(12.0), TEXT3); }
}

fn sign_in(ui: &mut Ui, s: &mut State, c: &Connector, signing: bool) {
    if signing {
        ui.horizontal(|ui| {
            w::spinner(ui, 14.0);
            w::text(ui, "Finish signing in in your browser.", t::ui(12.0), TEXT2);
            if w::quiet_small(ui, "Cancel", TEXT, true).clicked() { if let Some((_, h)) = s.mcp.signing.take() { h.abort(); } }
        });
        return;
    }
    let access = mcp::preset_of(c).map(|p| p.access);
    if !matches!(c.transport, Transport::Http { .. }) { w::wrap(ui, "It needs a key. Remove it and add it again with the key it asks for.", t::ui(12.0), AMBER); return; }
    if !matches!(access, Some(Access::Key(..))) {
        w::wrap(ui, format!("{} needs you to sign in. Its own page opens in your browser; Tensile keeps only the access it returns, in the Keychain.", c.name), t::ui(12.0), TEXT2);
        if w::primary(ui, "Sign in", true).clicked() { s.connector_sign_in(&c.id); }
        if access.is_some() { return; }
        w::text(ui, "Or use a key:", t::ui(11.5), TEXT3);
    }
    let (what, page) = match access { Some(Access::Key(what, page)) => (what, Some(page)), _ => ("Access token", None) };
    ui.horizontal(|ui| {
        let r = w::field(ui, &mut s.mcp.key, what, t::mono(12.0), true, (ui.available_width() - 220.0).clamp(100.0, 380.0));
        let ok = !s.mcp.key.trim().is_empty();
        if (w::quiet(ui, "Save key", TEXT, ok).clicked() || entered(ui, &r)) && ok {
            let key = std::mem::take(&mut s.mcp.key);
            s.connector_keys(&c.id, Secrets { headers: [("Authorization".to_string(), format!("Bearer {}", key.trim()))].into(), ..Default::default() });
        }
        if let Some(p) = page { if w::link(ui, "Get one", t::ui(11.5), TEXT2).on_hover_text(p).clicked() { let _ = open::that(p); } }
    });
}

// MARK: playground

fn playground(ui: &mut Ui, s: &mut State, c: &Connector, tools: &[Tool]) {
    ui.add_space(10.0);
    w::text(ui, "Try it", t::display(20.0), TEXT);
    if tools.is_empty() { w::text(ui, "It has no tools.", t::ui(12.0), TEXT3); return; }
    let preset = mcp::preset_of(c);
    let example = preset.and_then(|p| p.example);
    let name = s.mcp.tool.get(&c.id).cloned().filter(|n| tools.iter().any(|x| x.name == *n)).or_else(|| example.map(|e| e.0.to_string()).filter(|n| tools.iter().any(|x| x.name == *n))).unwrap_or_else(|| tools[0].name.clone());
    let Some(tool) = tools.iter().find(|x| x.name == name) else { return };
    let key = (c.id.clone(), name.clone());
    if !s.mcp.values.contains_key(&key) {
        let start = example.filter(|e| e.0 == name).and_then(|e| serde_json::from_str::<Value>(e.1).ok()).unwrap_or(Value::Null);
        s.mcp.values.insert(key.clone(), start_values(&tool.schema, &start));
    }
    let wide = ui.available_width() >= 620.0;
    let mut pick = None;
    let list = |ui: &mut Ui, h: f32, pick: &mut Option<String>| {
        egui::ScrollArea::vertical().id_salt(("tools", &c.id)).max_height(h).auto_shrink([false, true]).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 1.0;
            for x in tools {
                let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 28.0), Sense::click());
                row_fill(ui, r, &resp, x.name == name);
                // Bring the chosen tool into view when the list first shows it.
                let seen = Id::new(("tool-seen", &c.id));
                if x.name == name && ui.data(|d| d.get_temp::<String>(seen)).as_deref() != Some(name.as_str()) {
                    ui.scroll_to_rect(r, None);
                    ui.data_mut(|d| d.insert_temp(seen, x.name.clone()));
                }
                let g = ui.fonts_mut(|f| { let mut j = w::job(&x.label(), t::ui(11.5), if x.name == name { TEXT } else { TEXT2 }, 0.0); j.wrap.max_width = r.width() - 18.0; j.wrap.max_rows = 1; j.wrap.break_anywhere = true; j.wrap.overflow_character = Some('…'); f.layout_job(j) });
                ui.painter().galley(pos2(r.left() + 10.0, r.center().y - g.size().y / 2.0), g, TEXT);
                if resp.on_hover_text(&x.name).clicked() { *pick = Some(x.name.clone()); }
            }
        });
    };
    if wide {
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 20.0;
            ui.allocate_ui_with_layout(vec2(200.0, 2000.0), egui::Layout::top_down(egui::Align::Min), |ui| { ui.set_width(200.0); list(ui, 460.0, &mut pick); });
            let rest = ui.available_width();
            ui.allocate_ui_with_layout(vec2(rest, 2000.0), egui::Layout::top_down(egui::Align::Min), |ui| { ui.set_width(rest); try_tool(ui, s, c, tool, &key); });
        });
    } else {
        list(ui, 188.0, &mut pick);
        ui.add_space(14.0);
        try_tool(ui, s, c, tool, &key);
    }
    if let Some(n) = pick { s.mcp.tool.insert(c.id.clone(), n); }

    ui.add_space(14.0);
    let ask = preset.map(|p| p.ask.to_string()).unwrap_or_else(|| format!("Use the {} connector to ", c.name));
    w::text(ui, "In a chat", t::display(20.0), TEXT);
    w::wrap(ui, "Agents pick connectors up on their own. Ask for something that needs it, for example:", t::ui(12.0), TEXT2);
    egui::Frame::new().fill(RAISED).corner_radius(CornerRadius::same(14)).inner_margin(egui::Margin::same(14)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.spacing_mut().item_spacing.y = 10.0;
        w::wrap(ui, if preset.is_some() { ask.clone() } else { format!("{ask}…") }, t::ui(13.0), TEXT);
        if w::quiet(ui, "Write this in a new chat", TEXT, true).clicked() { s.new_chat(); s.composer = ask; s.section = Section::Home; }
    });
}

fn try_tool(ui: &mut Ui, s: &mut State, c: &Connector, tool: &Tool, key: &(String, String)) {
    ui.spacing_mut().item_spacing.y = 8.0;
    w::text(ui, tool.label(), t::ui_b(14.0), TEXT);
    let about = tool.description.trim();
    if !about.is_empty() { w::clamp(ui, about, t::ui(11.5), TEXT2, 4).on_hover_text(w::cut_hover(about)); }
    let mut vals = s.mcp.values.remove(key).unwrap_or_default();
    let running = s.mcp.running.as_ref().filter(|r| r.0 == key.0 && r.1 == key.1).map(|r| r.2);
    let mut go = false;
    for a in arguments(&tool.schema) {
        let v = vals.entry(a.name.clone()).or_default();
        ui.horizontal(|ui| {
            w::text(ui, &a.name, t::mono_m(11.0), TEXT);
            if !a.required { w::text(ui, "optional", t::ui(10.5), TEXT3); }
        });
        if !a.about.is_empty() { w::clamp(ui, &a.about, t::ui(10.5), TEXT3, 2).on_hover_text(w::cut_hover(&a.about)); }
        let width = ui.available_width() - 20.0;
        match &a.kind {
            Kind::Choice(opts) => {
                ui.horizontal_wrapped(|ui| for o in opts {
                    let on = v == o;
                    let g = w::galley(ui, o, t::ui_m(11.0), if on { INK } else { TEXT2 }, 0.0);
                    let (r, resp) = ui.allocate_exact_size(g.size() + vec2(18.0, 10.0), Sense::click());
                    ui.painter().rect_filled(r, soft(r.height(), 26.0), if on { ACCENT } else if resp.hovered() { LIFT } else { RAISED2 });
                    ui.painter().galley(r.center() - g.size() / 2.0, g, TEXT);
                    if resp.hovered() { ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand); }
                    if resp.clicked() { *v = if on && !a.required { String::new() } else { o.clone() }; }
                });
            }
            Kind::Bool => { let mut on = v == "true"; if w::switch(ui, &mut on).changed() { *v = on.to_string(); } }
            Kind::Json => {
                egui::Frame::new().fill(BASE).corner_radius(CornerRadius::same(9)).inner_margin(egui::Margin::symmetric(10, 7)).show(ui, |ui| {
                    ui.add(egui::TextEdit::multiline(v).font(t::mono(11.5)).text_color(TEXT).frame(false).desired_rows(2).desired_width(f32::INFINITY).hint_text(egui::RichText::new("JSON").font(t::mono(11.5)).color(TEXT4)));
                });
            }
            Kind::Text | Kind::Number => { let r = w::field(ui, v, if a.kind == Kind::Number { "Number" } else { "" }, t::mono(11.5), false, width); go |= entered(ui, &r); }
        }
    }
    let args = build(&tool.schema, &vals);
    s.mcp.values.insert(key.clone(), vals);
    ui.add_space(2.0);
    ui.horizontal(|ui| {
        if let Some(t0) = running {
            if w::quiet(ui, "Stop", EMBER, true).clicked() { if let Some(r) = s.mcp.running.take() { r.3.abort(); } }
            w::text(ui, format!("Running, {:.0} s", t0.elapsed().as_secs_f32()), t::ui(11.5), TEXT2);
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(250));
        } else {
            let free = s.mcp.running.is_none();
            let clicked = w::primary(ui, "Run", args.is_ok() && free).clicked();
            match &args {
                Err(e) => { w::text(ui, e, t::ui(11.5), TEXT3); }
                Ok(_) if !tool.read_only => { w::wrap(ui, "This runs the tool, and it may change something.", t::ui(11.5), TEXT3); }
                _ => {}
            }
            if (clicked || go) && free { if let Ok(a) = args { s.connector_run(&c.id, &tool.name, a); } }
        }
    });
    let Some(o) = s.mcp.results.get(key) else { return };
    ui.add_space(4.0);
    ui.horizontal(|ui| {
        w::text(ui, if o.failed { "It failed" } else { "It answered" }, t::ui_m(12.0), if o.failed { EMBER } else { MINT });
        w::text(ui, format!("in {:.1} s", o.ms as f32 / 1000.0), t::ui(11.5), TEXT3);
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| { if !o.text.is_empty() && w::link(ui, "Copy", t::ui(11.5), TEXT2).clicked() { ui.ctx().copy_text(o.text.clone()); } });
    });
    if let Some(tex) = &o.image {
        let sz = tex.size_vec2();
        let k = (ui.available_width() / sz.x).min(360.0 / sz.y).min(1.0);
        ui.add(egui::Image::new(tex).fit_to_exact_size(sz * k).corner_radius(CornerRadius::same(10)));
    }
    if o.text.trim().is_empty() { if o.image.is_none() { w::text(ui, "Nothing came back.", t::ui(12.0), TEXT3); } return; }
    let shown = views::cut(&o.text, 60_000);
    egui::Frame::new().fill(BASE).corner_radius(CornerRadius::same(10)).inner_margin(egui::Margin::same(12)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        egui::ScrollArea::vertical().id_salt(("result", key)).max_height(340.0).auto_shrink([false, true]).show(ui, |ui| {
            match serde_json::from_str::<Value>(shown).ok().filter(|v| v.is_object() || v.is_array()) {
                Some(v) => w::selectable(ui, serde_json::to_string_pretty(&v).unwrap_or_default(), t::mono(10.5), TEXT2),
                None => w::selectable(ui, shown, t::mono(10.5), TEXT2),
            };
            if shown.len() < o.text.len() { w::text(ui, "The rest is cut here. Copy gives you all of it.", t::ui(11.0), TEXT3); }
        });
    });
}

// MARK: a form from a tool's input schema

#[derive(Clone, Debug, PartialEq)]
enum Kind { Text, Number, Bool, Choice(Vec<String>), Json }
#[derive(Debug)]
struct Arg { name: String, about: String, required: bool, kind: Kind }

/// The arguments of a tool, required ones first.
fn arguments(schema: &Value) -> Vec<Arg> {
    let need: Vec<&str> = schema.get("required").and_then(|r| r.as_array()).map(|a| a.iter().filter_map(|x| x.as_str()).collect()).unwrap_or_default();
    let mut out: Vec<Arg> = schema.get("properties").and_then(|p| p.as_object()).map(|p| p.iter().map(|(k, v)| Arg {
        name: k.clone(), about: v.get("description").and_then(|d| d.as_str()).unwrap_or("").trim().to_string(), required: need.contains(&k.as_str()), kind: kind(v),
    }).collect()).unwrap_or_default();
    out.sort_by_key(|a| !a.required);
    out
}

fn kind(v: &Value) -> Kind {
    if let Some(e) = v.get("enum").and_then(|e| e.as_array()) {
        let opts: Vec<String> = e.iter().filter_map(|x| x.as_str().map(String::from)).collect();
        // Choices that aren't plain words are typed as JSON.
        return if opts.len() == e.iter().filter(|x| !x.is_null()).count() { Kind::Choice(opts) } else { Kind::Json };
    }
    // "string or null" in either of its spellings is just an optional string.
    if let Some(any) = v.get("anyOf").or_else(|| v.get("oneOf")).and_then(|a| a.as_array()) {
        let some: Vec<&Value> = any.iter().filter(|x| x.get("type").and_then(|t| t.as_str()) != Some("null")).collect();
        return if let [one] = some[..] { kind(one) } else { Kind::Json };
    }
    let ty = match v.get("type") {
        Some(Value::String(t)) => t.as_str(),
        Some(Value::Array(a)) => { let some: Vec<&str> = a.iter().filter_map(|x| x.as_str()).filter(|x| *x != "null").collect(); if let [one] = some[..] { one } else { "" } }
        _ => "",
    };
    match ty { "string" => Kind::Text, "number" | "integer" => Kind::Number, "boolean" => Kind::Bool, _ => Kind::Json }
}

/// What the form starts with: the example's values, else the schema's defaults.
fn start_values(schema: &Value, example: &Value) -> BTreeMap<String, String> {
    arguments(schema).into_iter().filter_map(|a| {
        let v = example.get(&a.name).or_else(|| schema.get("properties")?.get(&a.name)?.get("default")).filter(|v| !v.is_null())?;
        Some((a.name, v.as_str().map(String::from).filter(|_| a.kind != Kind::Json).unwrap_or_else(|| v.to_string())))
    }).collect()
}

/// The arguments to send, or what is missing. Optional fields left empty aren't sent.
fn build(schema: &Value, vals: &BTreeMap<String, String>) -> Result<Value, String> {
    let mut out = Map::new();
    for a in arguments(schema) {
        let raw = vals.get(&a.name).map(String::as_str).unwrap_or("");
        let v = match (&a.kind, raw.trim()) {
            (Kind::Bool, "") if a.required => json!(false),
            (_, "") if a.required => return Err(format!("Fill in {}.", a.name)),
            (_, "") => continue,
            (Kind::Text | Kind::Choice(_), _) => json!(raw),
            (Kind::Bool, b) => json!(b == "true"),
            (Kind::Number, n) => serde_json::from_str::<serde_json::Number>(n).map(Value::Number).map_err(|_| format!("{} must be a number.", a.name))?,
            (Kind::Json, j) => serde_json::from_str(j).map_err(|_| format!("{} must be JSON.", a.name))?,
        };
        out.insert(a.name, v);
    }
    Ok(Value::Object(out))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn schema() -> Value {
        json!({"type": "object", "required": ["q", "deep"], "properties": {
            "limit": {"type": ["integer", "null"], "default": 5}, "q": {"type": "string", "description": " What to find "},
            "sort": {"enum": ["new", "top"]}, "deep": {"type": "boolean"}, "tags": {"type": "array"}, "note": {"anyOf": [{"type": "string"}, {"type": "null"}]}}})
    }

    #[test]
    fn a_form_is_made_from_the_schema() {
        let a = arguments(&schema());
        assert!(a[0].required && a[1].required && !a[2].required);
        let k = |n: &str| a.iter().find(|x| x.name == n).unwrap().kind.clone();
        assert_eq!((k("limit"), k("q"), k("deep"), k("tags"), k("note")), (Kind::Number, Kind::Text, Kind::Bool, Kind::Json, Kind::Text));
        assert_eq!(k("sort"), Kind::Choice(vec!["new".into(), "top".into()]));
        assert!(arguments(&json!({"type": "object"})).is_empty() && arguments(&Value::Null).is_empty());
        let v = start_values(&schema(), &json!({"q": "rust", "tags": ["a"]}));
        assert_eq!((v["q"].as_str(), v["limit"].as_str(), v["tags"].as_str()), ("rust", "5", "[\"a\"]"));
    }

    #[test]
    fn arguments_are_typed_and_checked() {
        let mut v: BTreeMap<String, String> = [("limit", " 3 "), ("sort", ""), ("tags", "[1]")].iter().map(|(a, b)| (a.to_string(), b.to_string())).collect();
        assert_eq!(build(&schema(), &v), Err("Fill in q.".into()));
        v.insert("q".into(), "a b".into());
        assert_eq!(build(&schema(), &v), Ok(json!({"q": "a b", "deep": false, "limit": 3, "tags": [1]})));
        v.insert("limit".into(), "many".into());
        assert_eq!(build(&schema(), &v), Err("limit must be a number.".into()));
        v.insert("limit".into(), String::new());
        v.insert("tags".into(), "[".into());
        assert_eq!(build(&schema(), &v), Err("tags must be JSON.".into()));
    }

    #[test]
    fn your_own_connector_is_checked_and_its_keys_kept_apart() {
        let ok = Form { name: "Docs".into(), url: " https://docs.example.com/mcp ".into(), pairs: vec![("Authorization".into(), "Bearer abc".into()), Default::default()], ..Default::default() };
        let (c, k) = ok.read(&[]).ok().unwrap().remove(0);
        assert_eq!(c.id, "docs");
        assert_eq!(k.headers["Authorization"], "Bearer abc");
        assert!(!serde_json::to_string(&c).unwrap().contains("abc"));
        assert!(Form { name: "Docs".into(), url: "http://docs.example.com".into(), ..Default::default() }.read(&[]).is_err());
        assert!(Form { name: "Docs".into(), url: "https://a.example".into(), pairs: vec![(String::new(), "x".into())], ..Default::default() }.read(&[]).is_err());
        let (c, k) = Form { kind: 1, name: "Local".into(), command: "npx -y 'my server'".into(), pairs: vec![("KEY".into(), "v".into())], ..Default::default() }.read(&[]).ok().unwrap().remove(0);
        assert_eq!(c.transport, Transport::Stdio { command: "npx".into(), args: vec!["-y".into(), "my server".into()] });
        assert_eq!(k.env["KEY"], "v");
        let many = Form { kind: 2, config: r#"{"mcpServers":{"One":{"command":"a"},"one":{"url":"https://b.example"}}}"#.into(), ..Default::default() }.read(&[]).ok().unwrap();
        assert_eq!(many.iter().map(|x| x.0.id.as_str()).collect::<Vec<_>>(), ["one", "one-2"]);
        assert!(Form { kind: 2, config: "{}".into(), ..Default::default() }.read(&[]).is_err());
    }
}
