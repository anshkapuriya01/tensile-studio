//! Right explorer: project files as a lazy tree with a filter, and the file preview (WorkspaceViews.swift).
use crate::bridge;
use crate::state::State;
use crate::theme::{self as t, *};
use crate::widgets as w;
use eframe::egui::{self, pos2, vec2, Align2, Sense, Ui};
use std::path::{Path, PathBuf};

pub fn show(ui: &mut Ui, s: &mut State) {
    let Some(ws) = s.workspace.clone() else { return };
    let (band, _) = ui.allocate_exact_size(vec2(ui.available_width(), super::HEADER_H), Sense::hover());
    ui.painter().rect_filled(egui::Rect::from_min_max(pos2(band.left(), band.bottom() - 1.0), band.max), 0.0, HAIRLINE);
    w::drag_area(ui, band.with_max_y(band.top() + 26.0));
    let side = super::SIDE as f32;
    // The last button's icon, not its box, stands over the end of the filter.
    let top = egui::Rect::from_min_max(pos2(band.left() + side, band.top() + 27.0), pos2(band.right() - side + 5.0, band.top() + 55.0));
    let mut bar = ui.new_child(egui::UiBuilder::new().id_salt("explorer-bar").max_rect(top).layout(egui::Layout::right_to_left(egui::Align::Center)));
    {
        let ui = &mut bar;
        ui.spacing_mut().item_spacing.x = 2.0;
        if crate::icons::button(ui, crate::icons::Ic::PanelRight, 28.0, false).on_hover_text("Hide the files  ⌘B").clicked() { s.show_explorer = false; }
        if crate::icons::button(ui, crate::icons::Ic::Refresh, 28.0, false).on_hover_text("Reload the files").clicked() { s.refresh_workspace_info(); }
        if crate::icons::button(ui, crate::icons::Ic::Folder, 28.0, false).on_hover_text("Show the project in Finder").clicked() { let _ = open::that(&ws); }
        let name = ws.file_name().unwrap_or_default().to_string_lossy().to_string();
        let size = ui.available_size();
        ui.allocate_ui_with_layout(size, egui::Layout::left_to_right(egui::Align::Center), |ui| w::trunc(ui, name, t::ui_m(12.5), TEXT)).inner.on_hover_text(bridge::tilde(&ws.to_string_lossy()));
    }
    let mut filter = ui.new_child(egui::UiBuilder::new().id_salt("explorer-filter").max_rect(egui::Rect::from_min_max(pos2(band.left() + side, band.top() + 60.0), pos2(band.right() - side, band.bottom() - 9.0))).layout(egui::Layout::top_down(egui::Align::Min)));
    let fw = filter.available_width() - 20.0;
    w::field(&mut filter, &mut s.explorer_filter, "Filter files", t::ui(11.5), false, fw);
    ui.add_space(-ui.spacing().item_spacing.y);
    // Usage limits of every installed agent CLI, pinned to the bottom of the panel; the file tree scrolls above them.
    let full = ui.available_rect_before_wrap();
    let limits_id = egui::Id::new("explorer-limits-h");
    let limits_h: f32 = ui.data(|d| d.get_temp(limits_id)).unwrap_or(160.0f32).min(full.height() * 0.6);
    let split = (full.bottom() - limits_h).round();
    let tree_rect = egui::Rect::from_min_max(full.min, pos2(full.right(), split));
    let limits_rect = egui::Rect::from_min_max(pos2(full.left(), split), full.max);
    let mut lim = ui.new_child(egui::UiBuilder::new().max_rect(limits_rect.with_max_y(full.bottom() + 400.0)).layout(egui::Layout::top_down(egui::Align::Min)));
    lim.set_clip_rect(limits_rect.intersect(ui.clip_rect()));
    crate::views::quota::sidebar_limits(&mut lim, s);
    let used = lim.min_rect().height();
    if (used - limits_h).abs() > 0.5 { ui.data_mut(|d| d.insert_temp(limits_id, used)); ui.ctx().request_discard("explorer limits height"); }
    let mut tui = ui.new_child(egui::UiBuilder::new().max_rect(tree_rect).layout(egui::Layout::top_down(egui::Align::Min)));
    tui.set_clip_rect(tree_rect.intersect(ui.clip_rect()));
    let ui = &mut tui;
    egui::ScrollArea::vertical().id_salt("explorer").auto_shrink([false, false]).show(ui, |ui| {
        egui::Frame::new().inner_margin(egui::Margin { left: 8, right: 8, top: 8, bottom: 10 }).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            let q = s.explorer_filter.trim().to_lowercase();
            if q.is_empty() {
                tree(ui, s, &ws, 0);
            } else {
                s.ensure_all_files();
                let files: Vec<String> = s.all_files.as_ref().map(|x| x.1.iter().filter(|p| p.to_lowercase().contains(&q)).take(400).cloned().collect()).unwrap_or_default();
                if files.is_empty() { ui.add_space(8.0); w::text(ui, "  No matching files.", t::ui(11.5), TEXT3); }
                for f in files {
                    let full = ws.join(&f);
                    if row(ui, &f, false, false, 0, s.preview.as_ref().is_some_and(|p| p.0 == full)).clicked() { s.open_preview(full); }
                }
            }
        });
    });
}

fn tree(ui: &mut Ui, s: &mut State, dir: &Path, depth: usize) {
    let Some(entries) = s.children(dir).cloned() else {
        ui.horizontal(|ui| { ui.add_space(12.0 + depth as f32 * 16.0); w::spinner(ui, 10.0); });
        return;
    };
    if entries.is_empty() && depth == 0 { w::text(ui, "  Empty folder.", t::ui(11.5), TEXT3); }
    for e in entries {
        let p = PathBuf::from(&e.path);
        let open = s.expanded.contains(&p);
        let selected = s.preview.as_ref().is_some_and(|x| x.0 == p);
        if row(ui, &e.name, e.is_dir, open, depth, selected).clicked() {
            if e.is_dir { if open { s.expanded.remove(&p); } else { s.expanded.insert(p.clone()); } } else { s.open_preview(p.clone()); }
        }
        if e.is_dir && open { tree(ui, s, &p, depth + 1); }
    }
}

fn row(ui: &mut Ui, name: &str, is_dir: bool, open: bool, depth: usize, selected: bool) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 26.0), Sense::click());
    let p = ui.painter();
    if selected { p.rect_filled(rect, soft(26.0, 8.0), RAISED2); } else if resp.hovered() { p.rect_filled(rect, soft(26.0, 8.0), RAISED); }
    let x = rect.left() + 10.0 + depth as f32 * 16.0;
    if is_dir { crate::icons::at(p, pos2(x + 4.0, rect.center().y), 16.0, if open { crate::icons::Ic::ChevronDown } else { crate::icons::Ic::ChevronRight }, TEXT3); }
    let color = if is_dir { TEXT } else { TEXT2 };
    p.text(pos2(x + 18.0, rect.center().y), Align2::LEFT_CENTER, name, if is_dir { t::ui_m(11.5) } else { t::ui(11.5) }, color);
    if resp.hovered() { ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand); }
    resp
}

/// The file preview with line numbers (CodePreview).
pub fn preview(ui: &mut Ui, s: &mut State) {
    let Some((path, content)) = s.preview.clone() else { return };
    let (big, small) = ui.fonts_mut(|f| (f.row_height(&t::ui_m(13.0)), f.row_height(&t::mono(9.5))));
    super::header_band(ui, super::SIDE, super::SIDE - 5, big + 3.0 + small, s, |ui, s| {
                ui.spacing_mut().item_spacing.x = 6.0;
                if crate::icons::button(ui, crate::icons::Ic::Close, 30.0, false).on_hover_text("Close  esc").clicked() { s.preview = None; }
                if crate::icons::labeled(ui, crate::icons::Ic::External, "Open", None).on_hover_text("Open in its default app").clicked() { let _ = open::that(&path); }
                if let Some(c) = &content {
                    let cid = egui::Id::new(("preview-copied", &path));
                    let at: Option<f64> = ui.data(|d| d.get_temp(cid));
                    let now = ui.input(|i| i.time);
                    let copied = at.is_some_and(|t| now - t < 1.6);
                    if copied { ui.ctx().request_repaint_after(std::time::Duration::from_millis(200)); }
                    if crate::icons::labeled(ui, crate::icons::Ic::Copy, "Copy", copied.then_some("Copied")).on_hover_text("Copy the whole file").clicked() {
                        ui.ctx().copy_text(c.clone());
                        ui.data_mut(|d| d.insert_temp(cid, now));
                    }
                }
    }, |ui, s| {
        ui.spacing_mut().item_spacing.y = 3.0;
        w::trunc(ui, path.file_name().unwrap_or_default().to_string_lossy(), t::ui_m(13.0), TEXT);
        let rel = s.workspace.as_ref().and_then(|w| path.strip_prefix(w).ok()).map(|p| p.to_string_lossy().to_string()).unwrap_or_else(|| bridge::tilde(&path.to_string_lossy()));
        w::trunc(ui, rel, t::mono(9.5), TEXT3);
    });
    match content {
        None => { ui.add_space(20.0); ui.vertical_centered(|ui| { w::spinner(ui, 16.0); }); }
        Some(text) => {
            let lines: Vec<&str> = text.lines().collect();
            let n = lines.len().max(1);
            let gutter = format!("{n}").len() as f32 * 7.0 + 14.0;
            let row_h = 16.0;
            // Highlighted per (file, mtime); files over 400 KB stay plain.
            let (mtime, size) = s.preview_meta.unwrap_or((0, text.len() as u64));
            let lang = crate::highlight::lang_of(&path.to_string_lossy());
            let hl = if size as usize > crate::highlight::MAX_BYTES { None } else {
                crate::highlight::get(ui.ctx(), crate::highlight::key_for(("file", &path, mtime, size)), &text, &lang)
            };
            if size as usize > crate::highlight::MAX_BYTES {
                egui::Frame::new().inner_margin(egui::Margin::symmetric(16, 6)).show(ui, |ui| { w::text(ui, format!("{} file: shown without highlighting{}", bridge::fmt_bytes(size as i64), if size > 400_000 { ", first 400 KB" } else { "" }), t::mono(9.0), TEXT4); });
            }
            egui::ScrollArea::both().id_salt(("preview", &path)).auto_shrink([false, false]).show_rows(ui, row_h, n, |ui, range| {
                ui.spacing_mut().item_spacing.y = 0.0;
                for i in range {
                    let l = lines.get(i).copied().unwrap_or("");
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 0.0;
                        let (r, _) = ui.allocate_exact_size(vec2(gutter, row_h), Sense::hover());
                        ui.painter().text(pos2(r.right() - 8.0, r.center().y), Align2::RIGHT_CENTER, (i + 1).to_string(), t::mono(9.5), TEXT4);
                        let job = crate::highlight::line_job(l, hl.as_ref().and_then(|h| h.lines.get(i)), t::mono(10.5), TEXT2);
                        ui.add(egui::Label::new(job).extend().selectable(true));
                    });
                }
            });
        }
    }
}
