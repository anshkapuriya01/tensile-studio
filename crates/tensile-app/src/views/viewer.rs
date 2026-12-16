//! Attachments you can see: preview cards (a picture of every attached file, under the composer and under your
//! sent messages) and the viewer that opens when one is clicked: photos, video and audio with playback, PDF pages,
//! documents with their text, and code with highlighting.
use crate::icons::{self, Ic};
use crate::media::{self, Player};
use crate::state::State;
use crate::theme::{self as t, *};
use crate::views;
use crate::widgets as w;
use eframe::egui::{self, pos2, vec2, Color32, CornerRadius, Id, Rect, Sense, Ui};
use std::path::{Path, PathBuf};
use tensile_core::model::AttachmentKind as K;

/// The open viewer: the files it can step through and which one is shown.
pub struct Viewer {
    pub items: Vec<PathBuf>,
    pub index: usize,
    player: Option<Player>,
    actual_size: bool,
    copied: Option<std::time::Instant>,
}

impl Viewer {
    pub fn new(items: Vec<PathBuf>, index: usize) -> Viewer { Viewer { index: index.min(items.len().saturating_sub(1)), items, player: None, actual_size: false, copied: None } }
    fn current(&self) -> Option<&PathBuf> { self.items.get(self.index) }
    /// Starts playing the shown video or audio (snapshot driver).
    pub fn play_current(&mut self) {
        if let Some(p) = self.current().cloned() {
            if matches!(media::kind(&p), K::Video | K::Audio) {
                let pl = self.player.get_or_insert_with(|| Player::new(p));
                pl.muted = true; // silent: nobody is listening to a snapshot run
                pl.play();
            }
        }
    }
    fn go(&mut self, d: isize) {
        let n = self.items.len() as isize;
        if n < 2 { return; }
        self.index = ((self.index as isize + d).rem_euclid(n)) as usize;
        self.player = None;
        self.actual_size = false;
    }
}

pub fn kind_icon(k: K) -> Ic {
    match k { K::Image => Ic::Image, K::Video => Ic::Film, K::Audio => Ic::Music, K::Pdf | K::Document | K::Text => Ic::FileText,
              K::Spreadsheet => Ic::Chart, K::Presentation => Ic::Image, K::Other => Ic::FileText }
}

fn kind_label(p: &Path) -> String {
    let k = media::kind(p);
    let ext = p.extension().map(|e| e.to_string_lossy().to_uppercase()).unwrap_or_default();
    match k { K::Other | K::Text | K::Pdf => if ext.is_empty() { k.title().to_string() } else { ext }, _ => format!("{} {}", ext, k.title()) }
}

#[derive(PartialEq)]
pub enum CardAction { None, Open, Remove }

/// A preview card for an attached file. `small` for the cards under sent messages.
pub fn card(ui: &mut Ui, path: &Path, removable: bool, small: bool) -> CardAction {
    let (cw, ch, th) = if small { (128.0, 104.0, 62.0) } else { (150.0, 122.0, 76.0) };
    let (rect, resp) = ui.allocate_exact_size(vec2(cw, ch), Sense::click());
    let mut action = CardAction::None;
    if !ui.is_rect_visible(rect) { return action; }
    let ctx = ui.ctx().clone();
    let hover = resp.hovered();
    let lift = crate::anim::spring(&ctx, resp.id.with("card-lift"), if hover { -3.0 } else { 0.0 }, crate::anim::BOUNCY);
    let (sx, sy) = crate::anim::jelly(&ctx, resp.id, hover, resp.is_pointer_button_down_on(), true);
    if resp.clicked() { crate::anim::squish(&ctx, resp.id, -4.0); }
    let r = Rect::from_center_size(rect.center() + vec2(0.0, lift), vec2(cw * sx, ch * sy));
    let p = ui.painter();
    if hover { p.rect_filled(r.translate(vec2(0.0, 5.0)).shrink(4.0), CornerRadius::same(14), Color32::from_black_alpha(90)); }
    p.rect_filled(r, CornerRadius::same(12), if hover { LIFT } else { RAISED2 });
    let thumb = Rect::from_min_size(r.min + vec2(5.0, 5.0), vec2(r.width() - 10.0, th * sy));
    let k = media::kind(path);
    p.rect_filled(thumb, CornerRadius::same(8), BASE);
    match k {
        K::Audio => {
            let bars = 26;
            match media::waveform(&ctx, path, bars) {
                Some(wv) if !wv.is_empty() => paint_wave(p, thumb.shrink2(vec2(10.0, 12.0)), &wv, 0.0, TEXT3, TEXT3),
                _ => { icons::at(p, thumb.center(), 22.0, Ic::Music, TEXT3); }
            }
        }
        // Text and code: the first lines, like a tiny editor.
        K::Text => {
            let key = format!("snippet:{}", path.display());
            let pb = path.to_path_buf();
            let snippet = media::compute(&ctx, &key, move || {
                let data = std::fs::read(&pb).map(|d| d[..d.len().min(4000)].to_vec()).unwrap_or_default();
                String::from_utf8_lossy(&data).lines().filter(|l| !l.trim().is_empty()).take(9).map(|l| l.chars().take(60).collect::<String>()).collect::<Vec<_>>().join("\n")
            });
            let clip = p.with_clip_rect(thumb.shrink(1.0));
            match snippet {
                Some(t) if !t.is_empty() => {
                    let lang = crate::highlight::lang_of(&path.to_string_lossy());
                    let hl = crate::highlight::get(&ctx, crate::highlight::key_for(("card", &lang, &t)), &t, &lang);
                    for (i, line) in t.lines().enumerate() {
                        let job = crate::highlight::line_job(line, hl.as_ref().and_then(|h| h.lines.get(i)), t::mono(6.5), TEXT3);
                        let g = ui.fonts_mut(|f| f.layout_job(job));
                        clip.galley(thumb.min + vec2(7.0, 6.0 + i as f32 * 8.0), g, TEXT3);
                    }
                }
                _ => { icons::at(p, thumb.center(), 22.0, Ic::FileText, TEXT3); }
            }
        }
        _ => match media::thumbnail(&ctx, path, 320) {
            Some(Ok(tex)) => paint_cover(p, thumb, &tex, CornerRadius::same(8)),
            Some(Err(())) => { icons::at(p, thumb.center(), 22.0, kind_icon(k), TEXT3); }
            None => { icons::at(p, thumb.center(), 22.0, kind_icon(k), TEXT4); ctx.request_repaint_after(std::time::Duration::from_millis(120)); }
        },
    }
    // Video: a play disc; video and audio: their length.
    if k == K::Video {
        let c = thumb.center();
        let grow = crate::anim::spring(&ctx, resp.id.with("disc"), if hover { 1.18 } else { 1.0 }, crate::anim::WOBBLE);
        p.circle_filled(c, 13.0 * grow, Color32::from_black_alpha(170));
        icons::at(p, c + vec2(1.5, 0.0), 12.0 * grow, Ic::Play, TEXT);
    }
    if matches!(k, K::Video | K::Audio) {
        if let Some(d) = media::duration(&ctx, path) {
            let g = w::galley(ui, &media::fmt_time(d), t::mono_m(8.5), TEXT, 0.0);
            let br = Rect::from_min_size(pos2(thumb.right() - g.size().x - 10.0, thumb.bottom() - g.size().y - 8.0), g.size() + vec2(6.0, 3.0));
            p.rect_filled(br, CornerRadius::same(4), Color32::from_black_alpha(190));
            p.galley(br.min + vec2(3.0, 1.5), g, TEXT);
        }
    }
    // Name and kind · size.
    let name = path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
    let mut job = w::job(&name, t::ui_m(10.5), TEXT, 0.0);
    job.wrap.max_width = r.width() - 14.0;
    job.wrap.max_rows = 1;
    job.wrap.break_anywhere = true;
    job.wrap.overflow_character = Some('…');
    let ng = ui.fonts_mut(|f| f.layout_job(job));
    let ty = thumb.bottom() + 5.0;
    p.galley(pos2(r.left() + 7.0, ty), ng, TEXT);
    let size = std::fs::metadata(path).map(|m| m.len() as i64).unwrap_or(0);
    let meta = format!("{} · {}", kind_label(path), crate::bridge::fmt_bytes(size));
    p.with_clip_rect(r.shrink(2.0)).text(pos2(r.left() + 7.0, ty + 16.0), egui::Align2::LEFT_TOP, meta, t::mono(8.5), TEXT4);
    // Remove: a small disc in the corner, shown on hover.
    if removable {
        let k2 = crate::anim::pop(&ctx, resp.id.with("x"), hover);
        if k2 > 0.02 {
            let c = pos2(r.right() - 9.0, r.top() + 9.0);
            let xr = Rect::from_center_size(c, vec2(20.0, 20.0));
            let xresp = ui.interact(xr, resp.id.with("remove"), Sense::click());
            let p = ui.painter();
            p.circle_filled(c, 9.0 * k2, if xresp.hovered() { EMBER } else { Color32::from_black_alpha(200) });
            icons::at(p, c, 9.0 * k2, Ic::Close, TEXT);
            if xresp.hovered() { ctx.set_cursor_icon(egui::CursorIcon::PointingHand); }
            if xresp.on_hover_text("Remove").clicked() { action = CardAction::Remove; }
        }
    }
    if hover { ctx.set_cursor_icon(egui::CursorIcon::PointingHand); }
    if action == CardAction::None && resp.on_hover_text(format!("Open {name}")).clicked() { action = CardAction::Open; }
    action
}

/// Cards for files, wrapping to more rows; returns which was opened or removed.
pub fn cards(ui: &mut Ui, files: &[PathBuf], removable: bool, small: bool) -> (Option<usize>, Option<usize>) {
    let (mut open, mut remove) = (None, None);
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(8.0, 8.0);
        for (i, f) in files.iter().enumerate() {
            match card(ui, f, removable, small) { CardAction::Open => open = Some(i), CardAction::Remove => remove = Some(i), CardAction::None => {} }
        }
    });
    (open, remove)
}

/// Paints a texture filling `r` (cropped to fill, like CSS `object-fit: cover`) with rounded corners.
pub fn paint_cover(p: &egui::Painter, r: Rect, tex: &egui::TextureHandle, radius: CornerRadius) {
    let [tw, th] = tex.size();
    let (tw, th) = (tw as f32, th as f32);
    let s = (r.width() / tw).max(r.height() / th);
    let (uw, uh) = ((r.width() / (tw * s)).min(1.0), (r.height() / (th * s)).min(1.0));
    let uv = Rect::from_min_max(pos2((1.0 - uw) / 2.0, (1.0 - uh) / 2.0), pos2((1.0 + uw) / 2.0, (1.0 + uh) / 2.0));
    p.add(egui::epaint::RectShape::filled(r, radius, Color32::WHITE).with_texture(tex.id(), uv));
}

/// The largest rect of the texture's aspect ratio inside `area`, centred.
fn fit(area: Rect, size: [usize; 2], upscale: bool) -> Rect {
    let (tw, th) = (size[0] as f32, size[1] as f32);
    let mut s = (area.width() / tw).min(area.height() / th);
    if !upscale { s = s.min(1.0); }
    Rect::from_center_size(area.center(), vec2(tw * s, th * s))
}

/// Bars of a waveform in `r`; bars left of `played` (0…1) use `on`.
fn paint_wave(p: &egui::Painter, r: Rect, wv: &[f32], played: f32, on: Color32, off: Color32) {
    let n = wv.len().max(1);
    let step = r.width() / n as f32;
    let bw = (step * 0.62).max(1.0);
    for (i, v) in wv.iter().enumerate() {
        let x = r.left() + step * (i as f32 + 0.5);
        let h = (r.height() * v.clamp(0.04, 1.0)).max(2.0);
        let bar = Rect::from_center_size(pos2(x, r.center().y), vec2(bw, h));
        let c = if (i as f32 + 0.5) / n as f32 <= played { on } else { off };
        p.rect_filled(bar, CornerRadius::same((bw / 2.0).min(3.0) as u8), c);
    }
}

// MARK: the viewer

pub fn open(s: &mut State, items: Vec<PathBuf>, index: usize) {
    if items.is_empty() { return; }
    s.viewer = Some(Viewer::new(items, index));
}

pub fn show(ctx: &egui::Context, s: &mut State) {
    let Some(mut v) = s.viewer.take() else { return };
    let Some(path) = v.current().cloned() else { return };
    let k = media::kind(&path);
    let mut close = false;
    // Keys: Esc closes, arrows step through the files, space plays.
    ctx.input_mut(|i| {
        if i.consume_key(egui::Modifiers::NONE, egui::Key::Escape) { close = true; }
        if i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowRight) { v.go(1); }
        if i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowLeft) { v.go(-1); }
        if matches!(k, K::Video | K::Audio) && i.consume_key(egui::Modifiers::NONE, egui::Key::Space) {
            v.player.get_or_insert_with(|| Player::new(path.clone())).toggle();
        }
    });
    let Some(path) = v.current().cloned() else { return };
    let k = media::kind(&path);
    let screen = ctx.content_rect();
    let size = vec2((screen.width() - 120.0).clamp(480.0, 1400.0), (screen.height() - 100.0).clamp(360.0, 1000.0));
    // Slides up into place with a little bounce (no fade).
    let rise = crate::anim::spring_from(ctx, Id::new("viewer-rise").with(&path), 40.0, 0.0, crate::anim::BOUNCY);
    let resp = egui::Modal::new(Id::new("attachment-viewer")).backdrop_color(Color32::from_black_alpha(205))
        .frame(egui::Frame::new().fill(BASE).corner_radius(CornerRadius::same(18)).inner_margin(egui::Margin::same(0))
            .shadow(egui::epaint::Shadow { offset: [0, 24], blur: 60, spread: 0, color: Color32::from_black_alpha(200) }))
        .show(ctx, |ui| {
            ui.set_width(size.x);
            ui.set_height(size.y);
            let full = ui.available_rect_before_wrap().translate(vec2(0.0, rise));
            let mut ui = ui.new_child(egui::UiBuilder::new().max_rect(full).layout(egui::Layout::top_down(egui::Align::Min)));
            let ui = &mut ui;
            ui.set_clip_rect(full.expand(30.0));
            header(ui, &mut v, &path, k, &mut close);
            w::hairline(ui);
            let body = ui.available_rect_before_wrap().shrink2(vec2(18.0, 14.0));
            let footer_h = if v.items.len() > 1 { 40.0 } else { 0.0 };
            let body = Rect::from_min_max(body.min, pos2(body.right(), body.bottom() - footer_h));
            let mut bui = ui.new_child(egui::UiBuilder::new().max_rect(body).layout(egui::Layout::top_down(egui::Align::Min)));
            bui.set_clip_rect(body);
            match k {
                K::Image => image_body(&mut bui, &mut v, &path, body),
                K::Video | K::Audio => player_body(&mut bui, &mut v, &path, body, k),
                K::Pdf => pdf_body(&mut bui, &path),
                K::Text => text_body(&mut bui, &path),
                _ => document_body(&mut bui, &path, body),
            }
            if v.items.len() > 1 { footer(ui, &mut v, full); }
        });
    if resp.should_close() { close = true; }
    if !close { s.viewer = Some(v); }
}

fn header(ui: &mut Ui, v: &mut Viewer, path: &Path, k: K, close: &mut bool) {
    egui::Frame::new().inner_margin(egui::Margin { left: 18, right: 14, top: 14, bottom: 12 }).show(ui, |ui| {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 10.0;
            let (r, _) = ui.allocate_exact_size(vec2(32.0, 32.0), Sense::hover());
            ui.painter().rect_filled(r, soft(32.0, 26.0), RAISED2);
            icons::at(ui.painter(), r.center(), 16.0, kind_icon(k), TEXT2);
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 2.0;
                let name = path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
                w::text(ui, &name, t::ui_m(13.0), TEXT);
                let size = std::fs::metadata(path).map(|m| m.len() as i64).unwrap_or(0);
                let mut meta = vec![kind_label(path), crate::bridge::fmt_bytes(size)];
                if k == K::Image { if let Some((iw, ih)) = media::image_size(path) { meta.push(format!("{iw} × {ih}")); } }
                if matches!(k, K::Video | K::Audio) { if let Some(d) = media::duration(ui.ctx(), path) { meta.push(media::fmt_time(d)); } }
                if k == K::Pdf { if let Some((_, n)) = media::pdf_pages(ui.ctx(), path) { meta.push(format!("{n} page{}", if n == 1 { "" } else { "s" })); } }
                w::text(ui, meta.join(" · "), t::mono(9.5), TEXT3);
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                if icons::button(ui, Ic::Close, 30.0, false).on_hover_text("Close  esc").clicked() { *close = true; }
                if icons::labeled(ui, Ic::External, "Open", None).on_hover_text("Open in its default app").clicked() { let _ = open::that(path); }
                if icons::labeled(ui, Ic::Folder, "Show in Finder", None).clicked() {
                    let _ = std::process::Command::new("/usr/bin/open").arg("-R").arg(path).spawn();
                }
                let copied = v.copied.is_some_and(|t| t.elapsed().as_secs_f32() < 1.6);
                if icons::labeled(ui, Ic::Copy, "Copy path", copied.then_some("Copied")).clicked() {
                    ui.ctx().copy_text(path.to_string_lossy().to_string());
                    v.copied = Some(std::time::Instant::now());
                }
                if copied { ui.ctx().request_repaint_after(std::time::Duration::from_millis(200)); }
            });
        });
    });
}

fn footer(ui: &mut Ui, v: &mut Viewer, full: Rect) {
    let r = Rect::from_min_max(pos2(full.left(), full.bottom() - 44.0), full.max);
    let mut f = ui.new_child(egui::UiBuilder::new().max_rect(r).layout(egui::Layout::left_to_right(egui::Align::Center)));
    let total = v.items.len();
    let label = format!("{} of {}", v.index + 1, total);
    let g = w::galley(&f, &label, t::mono(10.0), TEXT3, 0.0);
    f.add_space(((r.width() - g.size().x - 80.0) / 2.0).max(0.0));
    if icons::button(&mut f, Ic::ChevronLeft, 28.0, false).on_hover_text("Previous  ←").clicked() { v.go(-1); }
    w::text(&mut f, label, t::mono(10.0), TEXT3);
    if icons::button(&mut f, Ic::ChevronRight, 28.0, false).on_hover_text("Next  →").clicked() { v.go(1); }
}

fn loading(ui: &mut Ui, what: &str) {
    ui.add_space(ui.available_height() * 0.4);
    ui.vertical_centered(|ui| {
        w::thinking_orb(ui, 28.0, w::OrbState::Breathing, Some(TEXT));
        ui.add_space(8.0);
        w::text(ui, what, t::ui(11.5), TEXT3);
    });
}

fn image_body(ui: &mut Ui, v: &mut Viewer, path: &Path, body: Rect) {
    match media::full_image(ui.ctx(), path) {
        None => loading(ui, "Opening the image…"),
        Some(Err(())) => { ui.add_space(30.0); w::text(ui, "This image can't be shown here. Use Open to see it in Preview.", t::ui(12.0), TEXT3); }
        Some(Ok(tex)) => {
            if v.actual_size {
                egui::ScrollArea::both().id_salt(("img-1x", path)).auto_shrink([false, false]).show(ui, |ui| {
                    let sz = tex.size_vec2() / ui.ctx().pixels_per_point();
                    let (r, resp) = ui.allocate_exact_size(sz.max(body.size()), Sense::click());
                    let ir = Rect::from_center_size(r.center(), sz);
                    ui.painter().image(tex.id(), ir, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
                    if resp.on_hover_text("Click to fit").clicked() { v.actual_size = false; }
                });
            } else {
                let (r, resp) = ui.allocate_exact_size(body.size(), Sense::click());
                let ir = fit(r, tex.size(), false);
                let pop = crate::anim::spring_from(ui.ctx(), Id::new("img-pop").with(path), 0.92, 1.0, crate::anim::BOUNCY);
                let ir = Rect::from_center_size(ir.center(), ir.size() * pop);
                ui.painter().add(egui::epaint::RectShape::filled(ir, CornerRadius::same(6), Color32::WHITE).with_texture(tex.id(), Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0))));
                let big = tex.size()[0] as f32 > ir.width() * ui.ctx().pixels_per_point() + 2.0;
                if big && resp.hovered() { ui.ctx().set_cursor_icon(egui::CursorIcon::ZoomIn); }
                if big && resp.on_hover_text("Click for actual size").clicked() { v.actual_size = true; }
            }
        }
    }
}

fn player_body(ui: &mut Ui, v: &mut Viewer, path: &Path, body: Rect, k: K) {
    let ctx = ui.ctx().clone();
    let player = v.player.get_or_insert_with(|| Player::new(path.to_path_buf()));
    player.tick(&ctx);
    let controls_h = 64.0;
    let stage = Rect::from_min_max(body.min, pos2(body.right(), body.bottom() - controls_h));
    let p = ui.painter().clone();
    if k == K::Video {
        p.rect_filled(stage, CornerRadius::same(12), Color32::BLACK);
        match &player.texture {
            Some(tex) => { p.image(tex.id(), fit(stage, tex.size(), true), Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE); }
            None => { if let Some(Ok(t)) = media::thumbnail(&ctx, path, 1200) { p.image(t.id(), fit(stage, t.size(), true), Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE); } }
        }
        // Click the picture to play or pause; a disc pulses in the middle while paused.
        let sresp = ui.interact(stage, Id::new("video-stage"), Sense::click());
        if sresp.clicked() { player.toggle(); }
        let paused = !player.playing();
        let k2 = crate::anim::pop(&ctx, Id::new("video-disc"), paused);
        if k2 > 0.02 {
            let grow = crate::anim::spring(&ctx, Id::new("video-disc-hover"), if sresp.hovered() { 1.12 } else { 1.0 }, crate::anim::WOBBLE);
            p.circle_filled(stage.center(), 34.0 * k2 * grow, Color32::from_black_alpha(180));
            icons::at(&p, stage.center() + vec2(3.0, 0.0), 26.0 * k2 * grow, Ic::Play, TEXT);
        }
        if sresp.hovered() { ctx.set_cursor_icon(egui::CursorIcon::PointingHand); }
    } else {
        // Audio: a big waveform that fills as it plays; click anywhere on it to jump there.
        p.rect_filled(stage, CornerRadius::same(12), RAISED);
        let tile = Rect::from_center_size(pos2(stage.center().x, stage.top() + stage.height() * 0.22), vec2(64.0, 64.0));
        let beat = if player.playing() { 1.0 + 0.06 * ((ctx.input(|i| i.time) * 4.0).sin() as f32).abs() } else { 1.0 };
        p.rect_filled(Rect::from_center_size(tile.center(), tile.size() * beat), soft(64.0, 26.0), LIFT);
        icons::at(&p, tile.center(), 28.0 * beat, Ic::Music, TEXT);
        let wr = Rect::from_min_max(pos2(stage.left() + 40.0, stage.top() + stage.height() * 0.40), pos2(stage.right() - 40.0, stage.bottom() - stage.height() * 0.12));
        let played = player.duration.map(|d| (player.position() / d.max(0.001)) as f32).unwrap_or(0.0);
        match media::waveform(&ctx, path, 140) {
            Some(wv) if !wv.is_empty() => paint_wave(&p, wr, &wv, played, TEXT, mix(RAISED, TEXT, 0.22)),
            _ => { p.text(wr.center(), egui::Align2::CENTER_CENTER, "Reading the sound…", t::ui(11.0), TEXT3); }
        }
        let wresp = ui.interact(wr, Id::new("wave-seek"), Sense::click_and_drag());
        if let (Some(pos), Some(d)) = (wresp.interact_pointer_pos(), player.duration) {
            if wresp.clicked() || wresp.drag_stopped() { player.seek(((pos.x - wr.left()) / wr.width()).clamp(0.0, 1.0) as f64 * d); }
        }
        if wresp.hovered() { ctx.set_cursor_icon(egui::CursorIcon::PointingHand); }
    }
    // Controls: play/pause, time, scrubber, mute.
    let bar = Rect::from_min_max(pos2(body.left(), stage.bottom() + 12.0), body.max);
    let mut c = ui.new_child(egui::UiBuilder::new().max_rect(bar).layout(egui::Layout::left_to_right(egui::Align::Center)));
    c.spacing_mut().item_spacing.x = 10.0;
    let playing = player.playing();
    if play_button(&mut c, playing).clicked() { player.toggle(); }
    let pos = player.position();
    let dur = player.duration.unwrap_or(0.0);
    w::text(&mut c, media::fmt_time(pos), t::mono_m(10.5), TEXT);
    let sw = (c.available_width() - 90.0).max(60.0);
    let (sr, sresp) = c.allocate_exact_size(vec2(sw, 22.0), Sense::click_and_drag());
    let track = Rect::from_center_size(sr.center(), vec2(sr.width(), 6.0));
    let p = c.painter();
    p.rect_filled(track, CornerRadius::same(3), LIFT);
    let mut frac = if dur > 0.0 { (pos / dur) as f32 } else { 0.0 };
    if let (Some(pp), true) = (sresp.interact_pointer_pos(), sresp.is_pointer_button_down_on()) { frac = ((pp.x - track.left()) / track.width()).clamp(0.0, 1.0); }
    p.rect_filled(Rect::from_min_size(track.min, vec2(track.width() * frac, track.height())), CornerRadius::same(3), TEXT);
    let knob = crate::anim::spring(c.ctx(), Id::new("scrub-knob"), if sresp.hovered() || sresp.dragged() { 7.5 } else { 5.0 }, crate::anim::WOBBLE);
    p.circle_filled(pos2(track.left() + track.width() * frac, track.center().y), knob, TEXT);
    if (sresp.clicked() || sresp.drag_stopped()) && dur > 0.0 { player.seek(frac as f64 * dur); }
    if sresp.hovered() { c.ctx().set_cursor_icon(egui::CursorIcon::PointingHand); }
    w::text(&mut c, media::fmt_time(dur), t::mono(10.5), TEXT3);
    let muted = player.muted;
    if icons::button(&mut c, if muted { Ic::VolumeX } else { Ic::Volume }, 28.0, muted).on_hover_text(if muted { "Unmute" } else { "Mute" }).clicked() { player.set_muted(!muted); }
    if let Some(e) = &player.error {
        let r = Rect::from_min_size(pos2(stage.left() + 14.0, stage.bottom() - 34.0), vec2(stage.width() - 28.0, 24.0));
        ui.painter().rect_filled(r, CornerRadius::same(8), mix(BASE, AMBER, 0.15));
        ui.painter().text(r.left_center() + vec2(10.0, 0.0), egui::Align2::LEFT_CENTER, e, t::ui(11.0), AMBER);
    }
}

/// The round play/pause button: squashes when pressed, and the glyph flips with a spin.
fn play_button(ui: &mut Ui, playing: bool) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(40.0, 40.0), Sense::click());
    let ctx = ui.ctx().clone();
    let (sx, sy) = crate::anim::jelly(&ctx, resp.id, resp.hovered(), resp.is_pointer_button_down_on(), true);
    if resp.clicked() { crate::anim::squish(&ctx, resp.id, -6.0); crate::anim::kick(&ctx, resp.id.with("spin"), 18.0); }
    let spin = crate::anim::spring(&ctx, resp.id.with("spin"), 0.0, crate::anim::WOBBLE);
    let r = Rect::from_center_size(rect.center(), vec2(40.0 * sx, 40.0 * sy));
    ui.painter().rect_filled(r, CornerRadius::same(20), ACCENT);
    icons::paint_xf(ui.painter(), Rect::from_center_size(rect.center() + vec2(if playing { 0.0 } else { 1.5 }, 0.0), vec2(18.0, 18.0)),
        if playing { Ic::Pause } else { Ic::Play }, INK, icons::Xf { rot: spin * 0.05, sx, sy });
    if resp.hovered() { ctx.set_cursor_icon(egui::CursorIcon::PointingHand); }
    resp.on_hover_text(if playing { "Pause  space" } else { "Play  space" })
}

fn pdf_body(ui: &mut Ui, path: &Path) {
    let Some((pages, count)) = media::pdf_pages(ui.ctx(), path) else { return loading(ui, "Rendering pages…") };
    if pages.is_empty() { return document_body(ui, path, ui.available_rect_before_wrap()); }
    egui::ScrollArea::vertical().id_salt(("pdf", path)).auto_shrink([false, false]).show(ui, |ui| {
        let w = ui.available_width().min(900.0);
        for (i, pg) in pages.iter().enumerate() {
            ui.vertical_centered(|ui| {
                match media::full_image(ui.ctx(), pg) {
                    Some(Ok(tex)) => {
                        let [tw, th] = tex.size();
                        let h = w * th as f32 / tw as f32;
                        let (r, _) = ui.allocate_exact_size(vec2(w, h), Sense::hover());
                        ui.painter().rect_filled(r.translate(vec2(0.0, 4.0)), CornerRadius::same(4), Color32::from_black_alpha(120));
                        ui.painter().image(tex.id(), r, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
                    }
                    _ => { let (r, _) = ui.allocate_exact_size(vec2(w, w * 1.3), Sense::hover()); ui.painter().rect_filled(r, CornerRadius::same(4), RAISED); }
                }
                ui.add_space(4.0);
                w::text(ui, format!("{} / {count}", i + 1), t::mono(9.0), TEXT4);
                ui.add_space(12.0);
            });
        }
        if count > pages.len() { ui.vertical_centered(|ui| { w::text(ui, format!("The first {} of {count} pages. Use Open to read the rest.", pages.len()), t::ui(11.5), TEXT3); }); }
    });
}

fn text_body(ui: &mut Ui, path: &Path) {
    let key = format!("viewer-text:{}", path.display());
    let p = path.to_path_buf();
    let Some(text) = media::compute(ui.ctx(), &key, move || {
        let data = std::fs::read(&p).unwrap_or_default();
        let cut = data.len() > 400_000;
        let mut s = String::from_utf8_lossy(&data[..data.len().min(400_000)]).to_string();
        if cut { s.push_str("\n… (shown up to 400 KB)"); }
        s
    }) else { return loading(ui, "Reading…") };
    let lang = crate::highlight::lang_of(&path.to_string_lossy());
    let h = ui.available_height();
    views::code_view(ui, Id::new(("viewer-code", path)), &text, &lang, h);
}

fn document_body(ui: &mut Ui, path: &Path, body: Rect) {
    let ctx = ui.ctx().clone();
    let side = (body.width() * 0.42).min(460.0);
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = 18.0;
        // The first page as Quick Look draws it.
        let (r, _) = ui.allocate_exact_size(vec2(side, body.height()), Sense::hover());
        match media::thumbnail(&ctx, path, 900) {
            Some(Ok(tex)) => {
                let ir = fit(Rect::from_min_size(r.min, vec2(r.width(), r.height().min(r.width() * 1.5))), tex.size(), true);
                let ir = Rect::from_min_size(pos2(ir.left(), r.top()), ir.size());
                ui.painter().rect_filled(ir.translate(vec2(0.0, 4.0)), CornerRadius::same(6), Color32::from_black_alpha(120));
                ui.painter().add(egui::epaint::RectShape::filled(ir, CornerRadius::same(6), Color32::WHITE).with_texture(tex.id(), Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0))));
            }
            Some(Err(())) => { icons::at(ui.painter(), r.center(), 48.0, kind_icon(media::kind(path)), TEXT3); }
            None => { icons::at(ui.painter(), r.center(), 48.0, kind_icon(media::kind(path)), TEXT4); }
        }
        // Its text (MarkItDown's Markdown when it made one).
        ui.vertical(|ui| {
            ui.set_width(ui.available_width());
            w::eyebrow(ui, "Text");
            ui.add_space(6.0);
            match media::document_text(&ctx, path) {
                None => { w::text(ui, "Reading the text…", t::ui(11.5), TEXT3); }
                Some(None) => { w::wrap(ui, "No text could be read from this file. Use Open to see it in its app.", t::ui(11.5), TEXT3); }
                Some(Some(text)) => {
                    egui::ScrollArea::vertical().id_salt(("doc-text", path)).auto_shrink([false, false]).max_height(body.height() - 30.0).show(ui, |ui| {
                        views::markdown(ui, Id::new(("doc-md", path)), views::cut(&text, 60_000));
                    });
                }
            }
        });
    });
}
