//! The screens. Each `show` takes the app state and an egui `Ui`; heavy work is started through `State` methods,
//! which run it on the tokio runtime and hand results back before the next frame.
pub mod changes;
pub mod cloud;
pub mod composer;
pub mod connectors;
pub mod explorer;
pub mod first_run;
pub mod guide;
pub mod home;
pub mod library;
pub mod overlays;
pub mod palette;
pub mod pulls;
pub mod quota;
pub mod runs;
pub mod settings;
pub mod sidebar;
pub mod slash;
pub mod tasks;
pub mod thread;
pub mod update;
pub mod viewer;
pub mod usage_chart;
pub mod video;

use crate::highlight as hl;
use crate::state::State;
use crate::theme::{self as t, *};
use crate::widgets::{self as w};
use eframe::egui::{self, vec2, Color32, CornerRadius, Id, RichText, Sense, Ui};
use tensile_core::exec::effort;
use tensile_core::{AgentDescriptor, AgentKind};

/// The left and right edge of every page: titles, lists, cards and the last control of a header all meet it.
pub const EDGE: i8 = 28;
/// What a list row's highlight reaches past its text, so the text itself stands on `EDGE`.
pub const ROW_PAD: i8 = 10;
/// Left inset of the pane right of a divider.
pub const PANE: i8 = 24;
/// The edge of the side panels (sidebar, files) and the bottom bar.
pub const SIDE: i8 = 18;
/// Height of the header of every screen and side panel, so their lines meet across the window.
pub const HEADER_H: f32 = 104.0;

/// The header band: `trailing` on the right edge, `lead` in what is left, both centred on one line; a line below.
/// `lead_h` is the height of what `lead` draws.
pub fn header_band(ui: &mut Ui, left: i8, right: i8, lead_h: f32, s: &mut State, trailing: impl FnOnce(&mut Ui, &mut State), lead: impl FnOnce(&mut Ui, &mut State)) {
    let (band, _) = ui.allocate_exact_size(vec2(ui.available_width(), HEADER_H), Sense::hover());
    ui.painter().rect_filled(egui::Rect::from_min_max(egui::pos2(band.left(), band.bottom() - 1.0), band.max), 0.0, HAIRLINE);
    // The top strip drags the window.
    let body = egui::Rect::from_min_max(egui::pos2(band.left() + left as f32, band.top() + 24.0), egui::pos2(band.right() - right as f32, band.bottom() - 10.0));
    let mut r = ui.new_child(egui::UiBuilder::new().id_salt("header-trailing").max_rect(body).layout(egui::Layout::right_to_left(egui::Align::Center)));
    r.spacing_mut().item_spacing.x = 8.0;
    trailing(&mut r, s);
    let used = r.min_rect();
    let end = if used.width() > 1.0 { used.left() - 16.0 } else { body.right() };
    let top = (body.center().y - lead_h / 2.0).round();
    let mut l = ui.new_child(egui::UiBuilder::new().id_salt("header-lead").max_rect(egui::Rect::from_min_max(egui::pos2(body.left(), top), egui::pos2(end.max(body.left() + 60.0), band.bottom()))).layout(egui::Layout::top_down(egui::Align::Min)));
    lead(&mut l, s);
    // The page starts on the line itself, so column dividers meet it.
    ui.add_space(-ui.spacing().item_spacing.y);
}

/// Section header used by every main view.
pub fn page_header(ui: &mut Ui, s: &mut State, title: &str, subtitle: Option<&str>, trailing: impl FnOnce(&mut Ui, &mut State)) {
    let (big, small) = ui.fonts_mut(|f| (f.row_height(&t::display(32.0)), f.row_height(&t::ui(12.0))));
    let h = big + if subtitle.is_some() { 4.0 + small } else { 0.0 };
    header_band(ui, EDGE, EDGE, h, s, trailing, |ui, _| {
        ui.spacing_mut().item_spacing.y = 4.0;
        w::trunc(ui, title, t::display(32.0), TEXT);
        if let Some(s) = subtitle { w::trunc(ui, s, t::ui(12.0), TEXT3); }
    });
}

/// Agent picker (T3 Code style): a capsule that opens a two-pane popup. The left rail lists providers (the agent
/// CLI or local model app: Claude Code, Codex CLI, OpenCode, LM Studio…), the right pane that provider's models.
/// Typing searches every provider at once. Returns the picked agent.
pub fn agent_menu(ui: &mut Ui, s: &State, id: Id, selected: Option<&str>, prompt: &str) -> Option<AgentDescriptor> {
    let sel = s.agent(selected).cloned();
    let label = sel.as_ref().map(|a| if a.model == "default" { a.family.clone() } else { a.model.clone() }).unwrap_or_else(|| prompt.to_string());
    let g = w::galley(ui, &label, t::ui_m(11.5), TEXT, 0.0);
    let glyph_w = if sel.is_some() { 24.0 } else { 0.0 };
    // Leaves room for the effort control beside it.
    let size = vec2((g.size().x + glyph_w + 38.0).min(280.0).min((ui.available_width() - 48.0).max(110.0)), 28.0);
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    let p = ui.painter().with_clip_rect(rect);
    let open = egui::Popup::is_id_open(ui.ctx(), id);
    p.rect_filled(rect, soft(rect.height(), 26.0), if resp.hovered() || open { LIFT } else { RAISED2 });
    let mut x = rect.left() + 9.0;
    if let Some(a) = &sel {
        provider_mark(&p, egui::Rect::from_min_size(egui::pos2(x, rect.center().y - 9.0), vec2(18.0, 18.0)), &a.family);
        x += glyph_w;
    }
    let fg = if sel.is_some() { TEXT } else { AMBER };
    p.galley_with_override_text_color(egui::pos2(x, rect.center().y - g.size().y / 2.0), g, fg);
    crate::icons::at(&p, egui::pos2(rect.right() - 15.0, rect.center().y), 15.0, crate::icons::Ic::ChevronDown, TEXT3);
    if resp.hovered() { ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand); }
    let resp = resp.on_hover_text(sel.as_ref().map(|a| a.name.clone()).unwrap_or_else(|| prompt.to_string()));
    let mut picked = None;
    let qid = id.with("q");
    let rid = id.with("rail");
    egui::Popup::from_toggle_button_response(&resp).id(id).width(560.0).gap(6.0)
        .align(egui::RectAlign::BOTTOM_END).align_alternatives(&[egui::RectAlign::TOP_END, egui::RectAlign::BOTTOM_START, egui::RectAlign::TOP_START])
        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
        .frame(egui::Frame::new().fill(RAISED).corner_radius(CornerRadius::same(14)).inner_margin(egui::Margin::same(0))
            .shadow(egui::epaint::Shadow { offset: [0, 12], blur: 32, spread: 0, color: Color32::from_black_alpha(170) }))
        .show(|ui| {
            ui.set_width(560.0);
            let providers = providers(s);
            let mut q: String = ui.data(|d| d.get_temp(qid)).unwrap_or_default();
            let mut rail: Option<String> = ui.data(|d| d.get_temp(rid));
            if rail.as_ref().is_none_or(|r| !providers.iter().any(|(f, _)| f == r)) {
                rail = sel.as_ref().map(|a| a.family.clone()).filter(|f| providers.iter().any(|(p, _)| p == f)).or_else(|| providers.first().map(|(f, _)| f.clone()));
            }
            // Search across every provider.
            egui::Frame::new().inner_margin(egui::Margin { left: 14, right: 14, top: 10, bottom: 9 }).show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    crate::icons::glyph(ui, crate::icons::Ic::Search, 18.0, TEXT3);
                    let r = ui.add(egui::TextEdit::singleline(&mut q).hint_text(RichText::new("Search models").color(TEXT4)).font(t::ui(12.5)).frame(false).desired_width(f32::INFINITY));
                    if !r.has_focus() && q.is_empty() { r.request_focus(); }
                });
            });
            ui.data_mut(|d| d.insert_temp(qid, q.clone()));
            let full = ui.available_rect_before_wrap();
            ui.painter().line_segment([egui::pos2(full.left(), full.top()), egui::pos2(full.right(), full.top())], egui::Stroke::new(1.0_f32, Color32::from_white_alpha(10)));
            let ql = q.trim().to_lowercase();
            let h = 380.0;
            if providers.is_empty() {
                egui::Frame::new().inner_margin(egui::Margin::same(16)).show(ui, |ui| {
                    let msg = if s.discovering { "Looking for agents on this Mac…" } else { "No agents found. Install one from Tools in the bottom bar." };
                    w::wrap(ui, msg, t::ui(12.0), TEXT3);
                });
                return;
            }
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 0.0;
                // Provider rail.
                egui::Frame::new().fill(BASE).corner_radius(CornerRadius { nw: 0, ne: 0, sw: 14, se: 0 }).inner_margin(egui::Margin::same(6)).show(ui, |ui| {
                    ui.set_width(178.0);
                    ui.set_height(h);
                    egui::ScrollArea::vertical().id_salt(id.with("rail-scroll")).max_height(h).auto_shrink([false, false]).show(ui, |ui| {
                      ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 2.0;
                        for (fam, n) in &providers {
                            let hits = if ql.is_empty() { *n } else { s.available_agents().filter(|a| &a.family == fam && agent_matches(a, &ql)).count() };
                            let active = ql.is_empty() && rail.as_deref() == Some(fam.as_str());
                            let r = rail_row(ui, fam, hits, active, !ql.is_empty() && hits == 0);
                            if r.clicked() { rail = Some(fam.clone()); q.clear(); ui.data_mut(|d| d.insert_temp(qid, String::new())); }
                        }
                      });
                    });
                });
                // Models.
                egui::Frame::new().inner_margin(egui::Margin { left: 6, right: 6, top: 6, bottom: 6 }).show(ui, |ui| {
                    ui.set_width(560.0 - 178.0 - 12.0 - 12.0);
                    ui.set_height(h);
                    egui::ScrollArea::vertical().id_salt(id.with("models-scroll")).max_height(h).auto_shrink([false, false]).show(ui, |ui| { ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 1.0;
                        if ql.is_empty() {
                            let fam = rail.clone().unwrap_or_default();
                            ui.add_space(8.0);
                            ui.horizontal(|ui| { ui.add_space(10.0); w::text(ui, &fam, t::ui_m(10.5), TEXT3); });
                            ui.add_space(4.0);
                            for a in s.available_agents().filter(|a| a.family == fam) {
                                if model_row(ui, a, Some(a.id.as_str()) == selected, false).clicked() { picked = Some(a.clone()); }
                            }
                        } else {
                            let mut any = false;
                            for (fam, _) in &providers {
                                let group: Vec<&AgentDescriptor> = s.available_agents().filter(|a| &a.family == fam && agent_matches(a, &ql)).collect();
                                if group.is_empty() { continue; }
                                if any { ui.add_space(10.0); } else { ui.add_space(4.0); }
                                any = true;
                                ui.horizontal(|ui| { ui.add_space(10.0); w::text(ui, fam, t::ui_m(10.5), TEXT3); });
                                ui.add_space(3.0);
                                for a in group { if model_row(ui, a, Some(a.id.as_str()) == selected, true).clicked() { picked = Some(a.clone()); } }
                            }
                            if !any { ui.add_space(10.0); w::text(ui, "No model matches.", t::ui(12.0), TEXT3); }
                        }
                    }); });
                });
            });
            ui.data_mut(|d| { if let Some(r) = &rail { d.insert_temp(rid, r.clone()); } });
        });
    if picked.is_some() { egui::Popup::close_id(ui.ctx(), id); }
    picked
}

/// The effort choices for an agent: each level with the agent it switches to (Antigravity lists a model once per
/// level), and which one is in use.
fn effort_choices(s: &State, a: &AgentDescriptor) -> (Vec<(String, Option<String>)>, Option<usize>) {
    if !a.efforts.is_empty() {
        let now = s.settings.effort_for(a);
        return (a.efforts.iter().map(|e| (e.clone(), None)).collect(), a.efforts.iter().position(|e| Some(e) == now.as_ref()));
    }
    let split = |m: &str| m.rsplit_once('-').filter(|(_, l)| effort::LEVELS.iter().any(|x| x.0 == *l)).map(|(b, l)| (b.to_string(), l.to_string()));
    let Some((base, level)) = split(&a.model).filter(|_| a.backend == tensile_core::Backend::Antigravity) else { return (vec![], None) };
    let mut all: Vec<(String, Option<String>)> = s.available_agents().filter(|x| x.backend == a.backend).filter_map(|x| split(&x.model).filter(|y| y.0 == base).map(|y| (y.1, Some(x.id.clone())))).collect();
    all.sort_by_key(|x| effort::LEVELS.iter().position(|l| l.0 == x.0));
    let now = all.iter().position(|x| x.0 == level);
    (all, now)
}

/// How hard the chosen model thinks: a capsule beside the model, and a staircase of its levels to pick from. The
/// choice is remembered per model. Returns the agent to switch to when a level is a model of its own. Nothing is
/// drawn for a model without levels.
pub fn effort_menu(ui: &mut Ui, s: &mut State, id: Id, agent: Option<&str>) -> Option<String> {
    let a = s.agent(agent).cloned()?;
    let (levels, now) = effort_choices(s, &a);
    if levels.len() < 2 { return None; }
    let n = levels.len();
    let g = w::galley(ui, now.map_or("Effort", |i| effort::title(&levels[i].0)), t::ui_m(11.5), TEXT, 0.0);
    let word = ui.available_width() > g.size().x + 50.0;
    let (rect, resp) = ui.allocate_exact_size(vec2(if word { g.size().x + 43.0 } else { 37.0 }, 28.0), Sense::click());
    let open = egui::Popup::is_id_open(ui.ctx(), id);
    let p = ui.painter();
    p.rect_filled(rect, soft(rect.height(), 26.0), if resp.hovered() || open { LIFT } else { RAISED2 });
    // Four steps, lit in proportion to the level.
    let lit = now.map_or(0, |i| ((i + 1) * 4).div_ceil(n));
    for i in 0..4 {
        let h = 4.0 + 2.5 * i as f32;
        p.rect_filled(egui::Rect::from_min_size(egui::pos2(rect.left() + 10.0 + 4.5 * i as f32, rect.center().y + 6.0 - h), vec2(3.0, h)), 1.0, if i < lit { WARM } else { TEXT4 });
    }
    if word { p.galley(egui::pos2(rect.left() + 33.0, rect.center().y - g.size().y / 2.0), g, TEXT); }
    if resp.hovered() { ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand); }
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, "Reasoning effort"));
    let resp = resp.on_hover_text(now.map_or("Reasoning effort: the model's default".to_string(), |i| format!("Reasoning effort: {}", effort::title(&levels[i].0))));
    let mut to = None;
    egui::Popup::from_toggle_button_response(&resp).id(id).width(280.0).gap(6.0)
        .align(egui::RectAlign::BOTTOM_END).align_alternatives(&[egui::RectAlign::TOP_END, egui::RectAlign::BOTTOM_START, egui::RectAlign::TOP_START])
        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).frame(popup_frame().fill(RAISED2).inner_margin(egui::Margin::same(16))).show(|ui| {
            ui.set_width(256.0);
            ui.spacing_mut().item_spacing.y = 6.0;
            let title = ui.allocate_exact_size(vec2(256.0, 24.0), Sense::hover()).0;
            let (stairs, _) = ui.allocate_exact_size(vec2(256.0, 58.0), Sense::hover());
            let col = stairs.width() / n as f32;
            let cells: Vec<_> = (0..n).map(|i| {
                let r = egui::Rect::from_min_size(stairs.min + vec2(col * i as f32, 0.0), vec2(col, stairs.height()));
                let c = ui.interact(r, id.with(("step", i)), Sense::click());
                c.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::RadioButton, true, now == Some(i), effort::title(&levels[i].0)));
                (r, c)
            }).collect();
            let hot = cells.iter().position(|c| c.1.hovered() || c.1.has_focus());
            let shown = hot.or(now);
            for (i, (r, c)) in cells.iter().enumerate() {
                let on = crate::anim::spring(ui.ctx(), c.id.with("on"), if shown.is_some_and(|s| i <= s) { 1.0 } else { 0.0 }, crate::anim::SMOOTH).clamp(0.0, 1.0);
                let h = 12.0 + (r.height() - 12.0) * i as f32 / (n - 1) as f32;
                ui.painter().rect_filled(egui::Rect::from_min_max(egui::pos2(r.left() + 2.0, r.bottom() - h), egui::pos2(r.right() - 2.0, r.bottom())), CornerRadius::same(4), mix(mix(LIFT, TEXT, 0.06), WARM, on));
                if c.hovered() { ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand); }
                if c.clicked() {
                    match &levels[i].1 { Some(x) => to = Some(x.clone()), None => { s.settings.efforts.insert(a.id.clone(), levels[i].0.clone()); } }
                }
            }
            ui.painter().text(title.left_center(), egui::Align2::LEFT_CENTER, shown.map_or("Model default", |i| effort::title(&levels[i].0)), t::display(19.0), TEXT);
            ui.horizontal(|ui| {
                w::text(ui, "Faster", t::ui(11.0), TEXT3);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| w::text(ui, "Thinks longer", t::ui(11.0), TEXT3));
            });
            w::wrap(ui, "Higher levels think longer and use more tokens.", t::ui(11.0), TEXT3);
            if now.is_some() && levels[0].1.is_none() && w::quiet_small(ui, "Use the model's default", TEXT, true).clicked() { s.settings.efforts.remove(&a.id); }
        });
    if to.is_some() { egui::Popup::close_id(ui.ctx(), id); }
    to
}

/// Providers in picker order (agent CLIs, then local apps, then on-device), with how many models each offers.
pub fn providers(s: &State) -> Vec<(String, usize)> {
    let mut out: Vec<(String, usize)> = vec![];
    for kind in AgentKind::ALL {
        for a in s.available_agents().filter(|a| a.kind == kind) {
            match out.iter_mut().find(|(f, _)| f == &a.family) { Some(e) => e.1 += 1, None => out.push((a.family.clone(), 1)) }
        }
    }
    out
}

fn agent_matches(a: &AgentDescriptor, ql: &str) -> bool {
    a.name.to_lowercase().contains(ql) || a.family.to_lowercase().contains(ql) || a.model.to_lowercase().contains(ql)
}

/// The provider's mark: its real logo (see `logos`), else its initials on a tile tinted with its colour.
pub fn provider_mark(p: &egui::Painter, r: egui::Rect, family: &str) {
    if crate::logos::paint(p, r, family) { return; }
    let c = agent_color(family);
    p.rect_filled(r, soft(r.height(), 26.0), mix(BASE, c, 0.18));
    let letters = provider_initials(family);
    p.text(r.center(), egui::Align2::CENTER_CENTER, letters, t::ui_b((r.height() * 0.45).round()), c);
}

/// Two letters that tell providers apart: the initials of a two-word name ("Claude Code" CC, "Grok Build" GB,
/// "LM Studio" LS), else the first two letters ("Codex CLI" Co, "OpenCode" Op). "CLI" never counts.
pub fn provider_initials(family: &str) -> String {
    let words: Vec<&str> = family.split([' ', '-', '.']).filter(|w| !w.is_empty() && !w.eq_ignore_ascii_case("cli")).collect();
    match words.as_slice() {
        [a, b, ..] => [a.chars().next(), b.chars().next()].into_iter().flatten().collect::<String>().to_uppercase(),
        [a] => { let mut c = a.chars(); let f = c.next().map(|x| x.to_uppercase().to_string()).unwrap_or_default(); f + &c.next().map(|x| x.to_lowercase().to_string()).unwrap_or_default() }
        [] => "?".into(),
    }
}

fn rail_row(ui: &mut Ui, family: &str, count: usize, active: bool, dim: bool) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 32.0), Sense::click());
    let p = ui.painter();
    let k = crate::anim::spring(ui.ctx(), resp.id.with("hl"), if active || resp.hovered() { 1.0 } else { 0.0 }, crate::anim::SMOOTH);
    if k > 0.01 { p.rect_filled(rect, CornerRadius::same(8), alpha(if active { LIFT } else { RAISED2 }, k)); }
    provider_mark(p, egui::Rect::from_center_size(egui::pos2(rect.left() + 18.0, rect.center().y), vec2(20.0, 20.0)), family);
    let fg = if dim { TEXT4 } else if active { TEXT } else { TEXT2 };
    let name = w::galley(ui, family, if active { t::ui_m(12.0) } else { t::ui(12.0) }, fg, 0.0);
    let clip = egui::Rect::from_min_max(rect.min, egui::pos2(rect.right() - 30.0, rect.bottom()));
    p.with_clip_rect(clip).galley(egui::pos2(rect.left() + 36.0, rect.center().y - name.size().y / 2.0), name, fg);
    p.text(egui::pos2(rect.right() - 10.0, rect.center().y), egui::Align2::RIGHT_CENTER, count.to_string(), t::mono(9.0), TEXT4);
    if resp.hovered() { ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand); }
    resp
}

fn model_row(ui: &mut Ui, a: &AgentDescriptor, chosen: bool, show_family: bool) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 30.0), Sense::click());
    let p = ui.painter();
    let k = crate::anim::spring(ui.ctx(), resp.id.with("hl"), if chosen || resp.hovered() { 1.0 } else { 0.0 }, crate::anim::SMOOTH);
    if k > 0.01 { p.rect_filled(rect, CornerRadius::same(8), alpha(if chosen { LIFT } else { RAISED2 }, k)); }
    let mut x = rect.left() + 10.0;
    if show_family { provider_mark(p, egui::Rect::from_min_size(egui::pos2(x, rect.center().y - 8.0), vec2(16.0, 16.0)), &a.family); x += 24.0; }
    let title = if a.model == "default" { "Default model".to_string() } else { a.model.clone() };
    let clip = egui::Rect::from_min_max(rect.min, egui::pos2(rect.right() - 28.0, rect.bottom()));
    p.with_clip_rect(clip).text(egui::pos2(x, rect.center().y), egui::Align2::LEFT_CENTER, title, t::mono(11.0), if chosen { TEXT } else { TEXT2 });
    if chosen { crate::icons::at(p, egui::pos2(rect.right() - 16.0, rect.center().y), 16.0, crate::icons::Ic::Check, TEXT); }
    if resp.hovered() { ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand); }
    resp.on_hover_text(&a.name)
}

/// A row in a popup menu: glyph, title, optional check.
pub fn menu_row(ui: &mut Ui, glyph: &str, title: &str, checked: bool) -> egui::Response {
    let width = ui.available_width().max(200.0);
    let (rect, resp) = ui.allocate_exact_size(vec2(width, 32.0), Sense::click());
    let p = ui.painter();
    if resp.hovered() { p.rect_filled(rect, CornerRadius::same(7), RAISED2); }
    match crate::icons::from_glyph(glyph) {
        Some(ic) => crate::icons::at(p, egui::pos2(rect.left() + 18.0, rect.center().y), 17.0, ic, TEXT2),
        None => { p.text(egui::pos2(rect.left() + 18.0, rect.center().y), egui::Align2::CENTER_CENTER, glyph, t::ui(13.0), TEXT2); }
    }
    let g = p.layout_job({ let mut j = w::job(title, t::ui(12.0), TEXT, 0.0); j.wrap = egui::text::TextWrapping::truncate_at_width(rect.width() - 36.0 - if checked { 30.0 } else { 10.0 }); j });
    p.galley(egui::pos2(rect.left() + 36.0, rect.center().y - g.size().y / 2.0), g, TEXT);
    if checked { crate::icons::at(p, egui::pos2(rect.right() - 18.0, rect.center().y), 16.0, crate::icons::Ic::Check, TEXT); }
    if resp.hovered() { ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand); }
    resp
}

pub fn popup_frame() -> egui::Frame {
    egui::Frame::new().fill(RAISED).corner_radius(CornerRadius::same(12)).inner_margin(egui::Margin::same(6))
        .shadow(egui::epaint::Shadow { offset: [0, 8], blur: 24, spread: 0, color: Color32::from_black_alpha(140) })
}

/// Minimal markdown: fenced code blocks (with language and Copy), headings, bullets and paragraphs.
pub fn markdown(ui: &mut Ui, id: Id, text: &str) {
    let mut in_code = false;
    let mut lang = String::new();
    let mut code = String::new();
    let mut para = String::new();
    let mut block = 0usize;
    let flush_para = |ui: &mut Ui, para: &mut String| {
        if para.trim().is_empty() { para.clear(); return; }
        for line in para.trim_end().lines() {
            let l = line.trim_end();
            if let Some(h) = l.strip_prefix("### ").or_else(|| l.strip_prefix("## ")).or_else(|| l.strip_prefix("# ")) {
                ui.add_space(4.0);
                ui.add(egui::Label::new(RichText::new(h.trim_matches('*')).font(t::ui_b(13.5)).color(TEXT)).wrap().selectable(true));
            } else if let Some(b) = l.trim_start().strip_prefix("- ").or_else(|| l.trim_start().strip_prefix("* ")) {
                let indent = (l.len() - l.trim_start().len()) as f32 * 4.0;
                ui.horizontal_top(|ui| {
                    ui.add_space(4.0 + indent);
                    w::text(ui, "•", t::ui(13.0), TEXT3);
                    inline(ui, b);
                });
            } else if l.is_empty() {
                ui.add_space(4.0);
            } else {
                inline(ui, l);
            }
        }
        para.clear();
    };
    for line in text.lines() {
        let tr = line.trim_start();
        if tr.starts_with("```") {
            if in_code {
                code_block(ui, id.with(block), &lang, code.trim_end_matches('\n'));
                block += 1;
                code.clear();
                in_code = false;
            } else {
                flush_para(ui, &mut para);
                lang = tr.trim_start_matches('`').trim().to_string();
                in_code = true;
            }
            continue;
        }
        if in_code { code.push_str(line); code.push('\n'); } else { para.push_str(line); para.push('\n'); }
    }
    if in_code { code_block(ui, id.with(block), &lang, code.trim_end_matches('\n')); }
    flush_para(ui, &mut para);
}

/// A paragraph line with **bold**, `code` spans and links. Links (`[text](url)`, `<url>`, bare `https://…`,
/// `www.…` and `mailto:`) are underlined and open in the default browser when clicked.
fn inline(ui: &mut Ui, s: &str) {
    let spans = inline_spans(s);
    if spans.iter().all(|sp| sp.link.is_none()) {
        let mut job = egui::text::LayoutJob::default();
        job.wrap.max_width = ui.available_width();
        for sp in &spans { job.append(&sp.text, 0.0, span_format(sp, false)); }
        ui.add(egui::Label::new(job).wrap().selectable(true));
        return;
    }
    // Mixed text and links: one label per run in a wrapping row; egui continues each label on the current line.
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
        let mut i = 0;
        while i < spans.len() {
            if let Some(url) = spans[i].link.clone() {
                let mut job = egui::text::LayoutJob::default();
                while i < spans.len() && spans[i].link.as_deref() == Some(url.as_str()) { job.append(&spans[i].text, 0.0, span_format(&spans[i], true)); i += 1; }
                let r = ui.add(egui::Label::new(job).wrap().selectable(false).sense(Sense::click()));
                if r.hovered() { ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand); }
                if r.on_hover_text(&url).clicked() { let _ = open::that(&url); }
            } else {
                let mut job = egui::text::LayoutJob::default();
                while i < spans.len() && spans[i].link.is_none() { job.append(&spans[i].text, 0.0, span_format(&spans[i], false)); i += 1; }
                ui.add(egui::Label::new(job).wrap().selectable(true));
            }
        }
    });
}

fn span_format(sp: &Span, link: bool) -> egui::TextFormat {
    let (font, color, bg) = if sp.code { (t::mono(12.0), TEXT, RAISED2) } else if sp.bold { (t::ui_b(13.0), TEXT, Color32::TRANSPARENT) } else { (t::ui(13.0), TEXT, Color32::TRANSPARENT) };
    let color = if link { SKY } else { color };
    let underline = if link { egui::Stroke::new(1.0_f32, color) } else { egui::Stroke::NONE };
    egui::TextFormat { font_id: font, color, background: bg, underline, line_height: Some(20.0), ..Default::default() }
}

#[derive(Debug, Clone, PartialEq)]
struct Span { text: String, bold: bool, code: bool, link: Option<String> }

/// Splits a line into styled spans, resolving markdown links, autolinks and bare URLs.
fn inline_spans(s: &str) -> Vec<Span> {
    let chars: Vec<char> = s.chars().collect();
    let mut out: Vec<Span> = Vec::new();
    let (mut bold, mut code) = (false, false);
    let mut buf = String::new();
    let flush = |out: &mut Vec<Span>, buf: &mut String, bold: bool, code: bool| {
        if !buf.is_empty() { out.push(Span { text: std::mem::take(buf), bold, code, link: None }); }
    };
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c == '`' {
            flush(&mut out, &mut buf, bold, code);
            // A code span that is exactly a URL becomes a link (models often wrap URLs in backticks).
            if !code {
                if let Some(end) = chars[i + 1..].iter().position(|&x| x == '`').map(|p| i + 1 + p) {
                    let inner: String = chars[i + 1..end].iter().collect();
                    if let Some(url) = link_target(inner.trim()).filter(|_| !inner.trim().contains(char::is_whitespace)) {
                        out.push(Span { text: inner, bold, code: true, link: Some(url) });
                        i = end + 1;
                        continue;
                    }
                }
            }
            code = !code;
            i += 1;
            continue;
        }
        if code { buf.push(c); i += 1; continue; }
        if c == '*' && chars.get(i + 1) == Some(&'*') { flush(&mut out, &mut buf, bold, code); bold = !bold; i += 2; continue; }
        // [label](target)
        if c == '[' {
            if let Some((label, target, next)) = md_link(&chars, i) {
                if let Some(url) = link_target(&target) {
                    flush(&mut out, &mut buf, bold, code);
                    for sp in inline_spans(&label) { out.push(Span { link: Some(url.clone()), bold: sp.bold || bold, ..sp }); }
                    i = next;
                    continue;
                }
            }
        }
        // <https://…>
        if c == '<' {
            if let Some(end) = chars[i + 1..].iter().position(|&x| x == '>').map(|p| i + 1 + p) {
                let inner: String = chars[i + 1..end].iter().collect();
                if !inner.contains(char::is_whitespace) {
                    if let Some(url) = link_target(&inner) {
                        flush(&mut out, &mut buf, bold, code);
                        out.push(Span { text: inner, bold, code: false, link: Some(url) });
                        i = end + 1;
                        continue;
                    }
                }
            }
        }
        // Bare URL at a word start.
        if (i == 0 || !chars[i - 1].is_alphanumeric()) && starts_url(&chars[i..]) {
            let mut end = i;
            while end < chars.len() && !chars[end].is_whitespace() && !matches!(chars[end], '<' | '>' | '"' | '`') { end += 1; }
            // Trailing punctuation belongs to the sentence; a closing bracket only if it is unbalanced.
            while end > i {
                let last = chars[end - 1];
                let url_so_far: String = chars[i..end].iter().collect();
                let unbalanced = |o: char, cl: char| url_so_far.matches(cl).count() > url_so_far.matches(o).count();
                let strip = matches!(last, '.' | ',' | ';' | ':' | '!' | '?' | '\'' | '*' | '_')
                    || (last == ')' && unbalanced('(', ')')) || (last == ']' && unbalanced('[', ']')) || (last == '}' && unbalanced('{', '}'));
                if strip { end -= 1; } else { break; }
            }
            let text: String = chars[i..end].iter().collect();
            if let Some(url) = link_target(&text) {
                flush(&mut out, &mut buf, bold, code);
                out.push(Span { text, bold, code: false, link: Some(url) });
                i = end;
                continue;
            }
        }
        buf.push(c);
        i += 1;
    }
    flush(&mut out, &mut buf, bold, code);
    out
}

fn starts_url(c: &[char]) -> bool {
    let head: String = c.iter().take(8).collect::<String>().to_lowercase();
    head.starts_with("https://") || head.starts_with("http://") || head.starts_with("www.") || head.starts_with("mailto:") || head.starts_with("file://")
}

/// The URL a link target opens, or None when it isn't something a browser can open.
fn link_target(t: &str) -> Option<String> {
    let t = t.trim().trim_start_matches('<').trim_end_matches('>');
    let l = t.to_lowercase();
    let host_ok = |rest: &str| rest.split(['/', '?', '#']).next().is_some_and(|h| !h.is_empty());
    if let Some(rest) = l.strip_prefix("https://").or_else(|| l.strip_prefix("http://")) { return host_ok(rest).then(|| t.to_string()); }
    if l.starts_with("mailto:") && t.len() > 7 { return Some(t.to_string()); }
    if l.starts_with("file://") && t.len() > 7 { return Some(t.to_string()); }
    if let Some(rest) = l.strip_prefix("www.") { return (rest.contains('.') && host_ok(rest)).then(|| format!("https://{t}")); }
    None
}

/// `[label](target)` starting at `i`: the label, the target and the index after the closing parenthesis.
fn md_link(chars: &[char], i: usize) -> Option<(String, String, usize)> {
    let mut depth = 0;
    let mut j = i;
    let close = loop {
        match chars.get(j)? { '[' => depth += 1, ']' => { depth -= 1; if depth == 0 { break j; } } _ => {} }
        j += 1;
    };
    if chars.get(close + 1) != Some(&'(') { return None; }
    let mut depth = 0;
    let mut k = close + 1;
    let end = loop {
        match chars.get(k)? { '(' => depth += 1, ')' => { depth -= 1; if depth == 0 { break k; } } _ => {} }
        k += 1;
    };
    let label: String = chars[i + 1..close].iter().collect();
    // Drop an optional title: [x](url "title").
    let target: String = chars[close + 2..end].iter().collect::<String>().split_whitespace().next().unwrap_or("").to_string();
    Some((label, target, end + 1))
}

#[cfg(test)]
mod link_tests {
    use super::*;
    fn links(s: &str) -> Vec<(String, String)> { inline_spans(s).into_iter().filter_map(|sp| sp.link.map(|l| (sp.text, l))).collect() }

    #[test]
    fn markdown_links() {
        assert_eq!(links("see [the docs](https://example.com/a_(b)) now"), vec![("the docs".into(), "https://example.com/a_(b)".into())]);
        assert_eq!(links("[**bold** link](https://x.io \"t\")").len(), 2);
        assert!(links("[file](src/main.rs)").is_empty());
    }
    #[test]
    fn bare_and_auto_links() {
        assert_eq!(links("Open http://localhost:5173/. Then"), vec![("http://localhost:5173/".into(), "http://localhost:5173/".into())]);
        assert_eq!(links("(see https://en.wikipedia.org/wiki/Rust_(language))"), vec![("https://en.wikipedia.org/wiki/Rust_(language)".into(), "https://en.wikipedia.org/wiki/Rust_(language)".into())]);
        assert_eq!(links("go to www.anshkapuriya.in, ok"), vec![("www.anshkapuriya.in".into(), "https://www.anshkapuriya.in".into())]);
        assert_eq!(links("<https://a.b/c>"), vec![("https://a.b/c".into(), "https://a.b/c".into())]);
        assert_eq!(links("run `https://x.dev/p` here"), vec![("https://x.dev/p".into(), "https://x.dev/p".into())]);
        assert!(links("`let u = \"https://x\"`").is_empty());
        assert!(links("not a link: https:// or www.").is_empty());
    }
    #[test]
    fn plain_text_kept() {
        let sp = inline_spans("a **b** `c` d");
        assert_eq!(sp.iter().map(|s| s.text.as_str()).collect::<String>(), "a b c d");
        assert!(sp.iter().any(|s| s.bold && s.text == "b"));
        assert!(sp.iter().any(|s| s.code && s.text == "c"));
    }
}

pub fn code_block(ui: &mut Ui, id: Id, lang: &str, code: &str) {
    egui::Frame::new().fill(BASE).corner_radius(CornerRadius::same(10)).inner_margin(egui::Margin::same(0)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        egui::Frame::new().inner_margin(egui::Margin { left: 12, right: 8, top: 6, bottom: 4 }).show(ui, |ui| {
            ui.horizontal(|ui| {
                w::text(ui, if lang.is_empty() { "code" } else { lang }, t::mono(9.0), TEXT3);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if w::link(ui, "Copy", t::ui(10.0), TEXT3).clicked() { ui.ctx().copy_text(code.to_string()); }
                });
            });
        });
        egui::Frame::new().inner_margin(egui::Margin { left: 12, right: 12, top: 2, bottom: 10 }).show(ui, |ui| {
            egui::ScrollArea::horizontal().id_salt(id).show(ui, |ui| {
                let lang = lang.split_whitespace().next().unwrap_or("");
                let hl = hl::get(ui.ctx(), hl::key_for(("block", lang, code)), code, lang);
                let job = hl::block_job(code, hl.as_deref(), t::mono(11.0), TEXT2);
                ui.add(egui::Label::new(job).extend().selectable(true));
            });
        });
    });
}

/// Like `mono_block`, highlighted as `lang` (a file extension or fence name) when it is known.
pub fn code_view(ui: &mut Ui, id: Id, text: &str, lang: &str, max_h: f32) {
    if lang.is_empty() || text.len() > hl::MAX_BYTES { return mono_block(ui, id, text, max_h); }
    egui::Frame::new().fill(BASE).corner_radius(CornerRadius::same(10)).inner_margin(egui::Margin::same(12)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        egui::ScrollArea::both().id_salt(id).max_height(max_h).auto_shrink([false, true]).show(ui, |ui| {
            let hl = hl::get(ui.ctx(), hl::key_for(("view", lang, text)), text, lang);
            let job = hl::block_job(if text.is_empty() { "(empty)" } else { text }, hl.as_deref(), t::mono(10.5), TEXT2);
            ui.add(egui::Label::new(job).extend().selectable(true));
        });
    });
}

/// Language of the file a tool call worked on (its `file_path`/`path` input), for highlighting its output.
pub fn tool_lang(input: &str) -> String {
    let v = serde_json::from_str::<serde_json::Value>(input).ok();
    let path = v.as_ref().and_then(|v| ["file_path", "path", "notebook_path"].iter().find_map(|k| v.get(*k).and_then(|x| x.as_str()).map(String::from)));
    path.map(|p| hl::lang_of(&p)).unwrap_or_default()
}

/// A monospaced, selectable block for long text (prompts, raw output), scrolling inside a fixed height.
pub fn mono_block(ui: &mut Ui, id: Id, text: &str, max_h: f32) {
    egui::Frame::new().fill(BASE).corner_radius(CornerRadius::same(10)).inner_margin(egui::Margin::same(12)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        egui::ScrollArea::both().id_salt(id).max_height(max_h).auto_shrink([false, true]).show(ui, |ui| {
            let shown: String = if text.len() > 200_000 { format!("{}\n… ({} more bytes)", cut(text, 200_000), text.len() - 200_000) } else { text.to_string() };
            ui.add(egui::Label::new(RichText::new(if shown.is_empty() { "(empty)".into() } else { shown }).font(t::mono(10.5)).color(TEXT2)).extend().selectable(true));
        });
    });
}

/// Colours unified diff lines, with the code itself syntax-highlighted for the file's language.
pub fn diff_view(ui: &mut Ui, id: Id, diff: &str, max_h: f32) { diff_view_lang(ui, id, diff, max_h, None) }

pub fn diff_view_lang(ui: &mut Ui, id: Id, diff: &str, max_h: f32, lang: Option<&str>) {
    egui::Frame::new().fill(BASE).corner_radius(CornerRadius::same(10)).inner_margin(egui::Margin::same(10)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        egui::ScrollArea::both().id_salt(id).max_height(max_h).auto_shrink([false, true]).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            if diff.trim().is_empty() { w::text(ui, "No textual changes.", t::ui(12.0), TEXT3); return; }
            let lines: Vec<&str> = diff.lines().take(4001).collect();
            let is_meta = |l: &str| l.starts_with("+++") || l.starts_with("---") || l.starts_with("diff ") || l.starts_with("index ") || l.starts_with("@@") || l.starts_with('\\');
            let lang = lang.map(String::from).unwrap_or_else(|| {
                lines.iter().find_map(|l| l.strip_prefix("+++ b/").or_else(|| l.strip_prefix("--- a/")).or_else(|| l.strip_prefix("diff --git a/").map(|r| r.split(' ').next().unwrap_or(r))))
                    .map(hl::lang_of).unwrap_or_default()
            });
            // The code of every line (prefix dropped; meta lines blank) highlighted as one text, so spans line up.
            let code: String = lines.iter().map(|l| if is_meta(l) || l.is_empty() { "" } else { &l[1..] }).collect::<Vec<_>>().join("\n");
            let spans = if lang.is_empty() { None } else { hl::get(ui.ctx(), hl::key_for(("diff", &lang, &code)), &code, &lang) };
            for (i, l) in lines.iter().enumerate() {
                if i >= 4000 { w::text(ui, "… (diff truncated)", t::mono(10.0), TEXT3); break; }
                let meta = is_meta(l);
                let (fg, bg) = if l.starts_with("@@") { (SKY, Color32::TRANSPARENT) } else if meta { (TEXT3, Color32::TRANSPARENT) }
                    else if l.starts_with('+') { (MINT, alpha(MINT, 0.08)) } else if l.starts_with('-') { (EMBER, alpha(EMBER, 0.08)) }
                    else { (TEXT2, Color32::TRANSPARENT) };
                let job = if meta || l.is_empty() || spans.is_none() { hl::line_job(if l.is_empty() { " " } else { l }, None, t::mono(10.5), fg) } else {
                    let mut j = hl::line_job(&l[..1], None, t::mono(10.5), fg);
                    let rest = hl::line_job(&l[1..], spans.as_ref().and_then(|s| s.lines.get(i)), t::mono(10.5), TEXT2);
                    for s in rest.sections { j.append(&rest.text[s.byte_range.clone()], 0.0, s.format); }
                    j
                };
                let g = ui.fonts_mut(|f| f.layout_job(job));
                let wdt = g.size().x.max(ui.available_width());
                let (rect, _) = ui.allocate_exact_size(vec2(wdt, g.size().y + 2.0), Sense::hover());
                if !ui.is_rect_visible(rect) { continue; }
                if bg != Color32::TRANSPARENT { ui.painter().rect_filled(rect, 0.0, bg); }
                ui.painter().galley(rect.min + vec2(2.0, 1.0), g, fg);
            }
        });
    });
}

/// A parsed file diff (PR diffs) with old/new line numbers and syntax highlighting.
pub fn file_diff_view(ui: &mut Ui, id: Id, f: &tensile_core::git::FileDiff, max_h: f32) {
    use tensile_core::git::DiffLineKind as K;
    egui::Frame::new().fill(BASE).corner_radius(CornerRadius::same(10)).inner_margin(egui::Margin::same(8)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        if f.binary { w::text(ui, "Binary file.", t::ui(12.0), TEXT3); return; }
        if f.lines.is_empty() { w::text(ui, "No textual changes.", t::ui(12.0), TEXT3); return; }
        let lang = hl::lang_of(&f.path);
        let n = f.lines.len().min(5000);
        let code: String = f.lines[..n].iter().map(|l| if matches!(l.kind, K::Hunk | K::Meta) { "" } else { l.text.as_str() }).collect::<Vec<_>>().join("\n");
        let spans = hl::get(ui.ctx(), hl::key_for(("fdiff", &f.path, &code)), &code, &lang);
        let row_h = 17.0;
        egui::ScrollArea::both().id_salt(id).max_height(max_h).auto_shrink([false, true]).show_rows(ui, row_h, n, |ui, range| {
            ui.spacing_mut().item_spacing.y = 0.0;
            for i in range {
                let l = &f.lines[i];
                let (sign, fg, bg) = match l.kind { K::Add => ("+", MINT, alpha(MINT, 0.08)), K::Del => ("-", EMBER, alpha(EMBER, 0.08)),
                    K::Hunk => ("", SKY, alpha(SKY, 0.05)), K::Meta => ("", TEXT3, Color32::TRANSPARENT), K::Context => (" ", TEXT2, Color32::TRANSPARENT) };
                let job = if matches!(l.kind, K::Hunk | K::Meta) { hl::line_job(&l.text, None, t::mono(10.5), fg) }
                    else { hl::line_job(&l.text, spans.as_ref().and_then(|s| s.lines.get(i)), t::mono(10.5), TEXT2) };
                let g = ui.fonts_mut(|fo| fo.layout_job(job));
                let wdt = (g.size().x + 96.0).max(ui.available_width());
                let (rect, _) = ui.allocate_exact_size(vec2(wdt, row_h), Sense::hover());
                if bg != Color32::TRANSPARENT { ui.painter().rect_filled(rect, 0.0, bg); }
                let p = ui.painter();
                let num = |v: Option<i64>| v.map(|x| x.to_string()).unwrap_or_default();
                p.text(egui::pos2(rect.left() + 34.0, rect.center().y), egui::Align2::RIGHT_CENTER, num(l.old_no), t::mono(9.0), TEXT4);
                p.text(egui::pos2(rect.left() + 70.0, rect.center().y), egui::Align2::RIGHT_CENTER, num(l.new_no), t::mono(9.0), TEXT4);
                p.text(egui::pos2(rect.left() + 80.0, rect.center().y), egui::Align2::LEFT_CENTER, sign, t::mono(10.5), fg);
                p.galley(egui::pos2(rect.left() + 92.0, rect.center().y - g.size().y / 2.0), g, fg);
            }
        });
    });
}

/// "No project open" placeholder for Changes and Runs.
pub fn no_project(ui: &mut Ui, s: &mut State, what: &str) {
    ui.add_space(ui.available_height() * 0.28);
    w::centered(ui, 460.0, 28.0, |ui| {
        ui.vertical_centered(|ui| {
            w::text(ui, what, t::display(22.0), TEXT);
            ui.add_space(6.0);
            w::wrap(ui, "Open a project folder first. Tensile keeps its runs in the project's .tensile folder.", t::ui(12.5), TEXT3);
            ui.add_space(14.0);
            if w::primary(ui, "Open folder…", true).clicked() { s.choose_workspace(); }
        });
    });
}

pub fn kv(ui: &mut Ui, k: &str, v: &str) {
    ui.horizontal(|ui| {
        let (rect, _) = ui.allocate_exact_size(vec2(130.0, 16.0), Sense::hover());
        ui.painter().text(rect.left_center(), egui::Align2::LEFT_CENTER, k, t::ui(11.0), TEXT3);
        ui.add(egui::Label::new(RichText::new(v).font(t::mono(10.5)).color(TEXT)).wrap().selectable(true));
    });
}

/// The longest prefix of `s` at most `n` bytes long, on a char boundary.
pub fn cut(s: &str, n: usize) -> &str {
    if s.len() <= n { return s; }
    let mut i = n;
    while !s.is_char_boundary(i) { i -= 1; }
    &s[..i]
}
/// The longest suffix of `s` at most `n` bytes long, on a char boundary.
pub fn tail(s: &str, n: usize) -> &str {
    if s.len() <= n { return s; }
    let mut i = s.len() - n;
    while !s.is_char_boundary(i) { i += 1; }
    &s[i..]
}

#[cfg(test)]
mod picker_tests {
    #[test]
    fn provider_initials_tell_providers_apart() {
        use super::provider_initials as pi;
        assert_eq!(pi("Claude Code"), "CC");
        assert_eq!(pi("Codex CLI"), "Co");
        assert_eq!(pi("Grok Build"), "GB");
        assert_eq!(pi("Gemini CLI"), "Ge");
        assert_eq!(pi("LM Studio"), "LS");
        assert_eq!(pi("OpenCode"), "Op");
        assert_eq!(pi("llama.cpp"), "LC");
    }
}
