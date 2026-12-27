//! Changes: git status, per-file diff, stage/unstage, commit (and push), pull, push, recent commits (ChangesView.swift).
use crate::bridge;
use crate::state::State;
use crate::theme::{self as t, *};
use crate::views;
use crate::widgets as w;
use eframe::egui::{self, pos2, vec2, Align2, Id, Sense, Ui};

pub fn show(ui: &mut Ui, s: &mut State) {
    if s.workspace.is_none() { views::no_project(ui, s, "Changes"); return; }
    let Some(gs) = s.git_status.clone() else {
        views::page_header(ui, s, "Changes", Some("Reading git status…"), |ui, _| { w::spinner(ui, 14.0); });
        return;
    };
    if !gs.is_repo {
        views::page_header(ui, s, "Changes", Some("This folder is not a git repository yet."), |_, _| {});
        egui::Frame::new().inner_margin(egui::Margin { left: views::EDGE, right: views::EDGE, top: 20, bottom: 0 }).show(ui, |ui| {
            w::wrap(ui, "Initialise git to review what agents change, commit their work and push it to GitHub.", t::ui(12.5), TEXT2);
            ui.add_space(12.0);
            if w::primary(ui, "Initialise git", s.git_busy.is_none()).clicked() { s.git_init(); }
        });
        return;
    }
    let mut sub = gs.branch.clone();
    if let Some(u) = &gs.upstream { sub.push_str(&format!(" → {u}")); }
    if gs.ahead > 0 { sub.push_str(&format!("  ↑{}", gs.ahead)); }
    if gs.behind > 0 { sub.push_str(&format!("  ↓{}", gs.behind)); }
    if let Some(r) = &gs.remote_url { sub.push_str(&format!(", {}", gs.github_slug().unwrap_or_else(|| r.clone()))); }
    let busy = s.git_busy.clone();
    views::page_header(ui, s, "Changes", Some(&sub), |ui, s| {
        let can = busy.is_none();
        if w::quiet(ui, &format!("Push{}", if gs.ahead > 0 { format!(" ↑{}", gs.ahead) } else { String::new() }), TEXT, can && gs.remote_url.is_some()).clicked() { s.push(); }
        if w::quiet(ui, &format!("Pull{}", if gs.behind > 0 { format!(" ↓{}", gs.behind) } else { String::new() }), TEXT, can && gs.remote_url.is_some()).clicked() { s.pull(); }
        if w::icon(ui, "⟳", 32.0, false).on_hover_text("Refresh").clicked() { s.refresh_git(); }
        if let Some(b) = &busy { w::text(ui, b, t::mono(10.0), ACCENT); w::spinner(ui, 12.0); }
    });

    let avail = ui.available_rect_before_wrap();
    let list_w = 360.0f32.min(avail.width() * 0.42);
    let list_rect = egui::Rect::from_min_size(avail.min, vec2(list_w, avail.height()));
    let diff_rect = egui::Rect::from_min_max(pos2(avail.min.x + list_w + 1.0, avail.min.y), avail.max);
    ui.painter().rect_filled(egui::Rect::from_min_size(pos2(list_rect.right(), avail.top()), vec2(1.0, avail.height())), 0.0, HAIRLINE);

    let mut l = ui.new_child(egui::UiBuilder::new().max_rect(list_rect.shrink2(vec2(0.0, 1.0))));
    egui::Frame::new().inner_margin(egui::Margin { left: views::EDGE, right: views::SIDE, top: 16, bottom: 12 }).show(&mut l, |ui| {
        ui.set_width(ui.available_width());
        // Commit box
        let n_staged = gs.files.iter().filter(|f| f.staged).count();
        w::label(ui, &format!("Commit, {}", if n_staged > 0 { format!("{n_staged} staged") } else { format!("all {} files", gs.files.len()) }));
        ui.add_space(4.0);
        egui::Frame::new().fill(BASE).corner_radius(egui::CornerRadius::same(10)).inner_margin(egui::Margin::same(10)).show(ui, |ui| {
            ui.add(egui::TextEdit::multiline(&mut s.commit_message).font(t::ui(12.0)).text_color(TEXT).frame(false).desired_rows(2).desired_width(f32::INFINITY)
                .hint_text(egui::RichText::new("Commit message").color(TEXT4).font(t::ui(12.0))));
        });
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            let can = busy.is_none() && !gs.files.is_empty() && !s.commit_message.trim().is_empty();
            if w::primary(ui, "Commit", can).clicked() { s.commit(false); }
            if w::quiet(ui, "Commit & push", TEXT, can).clicked() { s.commit(true); }
        });
        ui.add_space(12.0);
        ui.horizontal(|ui| {
            w::label(ui, &format!("Files, {}", gs.files.len()));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if !gs.files.is_empty() {
                    if n_staged > 0 { if w::link(ui, "Unstage all", t::ui(10.5), TEXT3).clicked() { s.stage_all(false); } }
                    else if w::link(ui, "Stage all", t::ui(10.5), TEXT3).clicked() { s.stage_all(true); }
                }
            });
        });
        ui.add_space(4.0);
        let log_h = if s.git_log.is_empty() { 0.0 } else { 170.0 };
        let files_h = (ui.available_height() - log_h).max(80.0);
        egui::ScrollArea::vertical().id_salt("changes-files").max_height(files_h).auto_shrink([false, true]).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 1.0;
            if gs.files.is_empty() { w::text(ui, "Nothing to commit. Working tree clean.", t::ui(12.0), TEXT3); }
            for f in &gs.files {
                let sel = s.selected_change.as_deref() == Some(f.path.as_str());
                let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 28.0), Sense::click());
                let p = ui.painter();
                let fill = rect.expand2(vec2(views::ROW_PAD as f32, 0.0)).intersect(ui.clip_rect());
                if sel { p.rect_filled(fill, soft(28.0, 8.0), RAISED2); } else if resp.hovered() { p.rect_filled(fill, soft(28.0, 8.0), RAISED); }
                // stage box
                let bx = egui::Rect::from_center_size(pos2(rect.left() + 7.5, rect.center().y), vec2(15.0, 15.0));
                let partially = f.staged && f.unstaged;
                p.rect_stroke(bx, 3.0, egui::Stroke::new(1.0_f32, HAIRLINE_STRONG), egui::StrokeKind::Inside);
                if f.staged { p.rect_filled(bx.shrink(2.5), 2.0, if partially { TEXT3 } else { ACCENT }); }
                let lc = match f.label.as_str() { "new" | "added" => MINT, "deleted" => EMBER, "conflict" => AMBER, "renamed" | "copied" => SKY, _ => WARM };
                let letter = match f.label.as_str() { "new" => "U", "added" => "A", "deleted" => "D", "conflict" => "!", "renamed" => "R", "copied" => "C", _ => "M" };
                p.text(pos2(rect.left() + 28.0, rect.center().y), Align2::CENTER_CENTER, letter, t::mono_b(10.0), lc);
                let name = f.path.rsplit('/').next().unwrap_or(&f.path);
                let dir = f.path.strip_suffix(name).unwrap_or("").trim_end_matches('/');
                let stat = match (f.additions, f.deletions) { (Some(a), Some(d)) => format!("+{a} −{d}"), _ => String::new() };
                let sr = p.text(pos2(rect.right(), rect.center().y), Align2::RIGHT_CENTER, stat, t::mono(9.0), TEXT3);
                let mut job = egui::text::LayoutJob::simple_singleline(name.to_string(), t::ui(11.5), TEXT);
                job.wrap = egui::text::TextWrapping::truncate_at_width((sr.left() - rect.left() - 41.0 - 8.0).max(24.0));
                let g = p.layout_job(job);
                let nr = egui::Align2::LEFT_CENTER.anchor_size(pos2(rect.left() + 41.0, rect.center().y), g.size());
                p.galley(nr.min, g, TEXT);
                // The folder takes what is left between the name and the counts.
                let room = sr.left() - nr.right() - 14.0;
                if !dir.is_empty() && room > 24.0 {
                    let mut job = egui::text::LayoutJob::simple_singleline(dir.to_string(), t::mono(9.0), TEXT4);
                    job.wrap = egui::text::TextWrapping::truncate_at_width(room);
                    let g = p.layout_job(job);
                    p.galley(pos2(nr.right() + 6.0, rect.center().y - g.size().y / 2.0), g, TEXT4);
                }
                if resp.hovered() { ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand); }
                if resp.clicked() {
                    if ui.input(|i| i.pointer.interact_pos()).is_some_and(|pt| bx.expand(5.0).contains(pt)) { s.toggle_stage(f); } else { s.select_change(Some(f.path.clone())); }
                }
            }
        });
        if !s.git_log.is_empty() {
            ui.add_space(10.0);
            w::label(ui, "Recent commits");
            ui.add_space(4.0);
            egui::ScrollArea::vertical().id_salt("changes-log").max_height(140.0).show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 3.0;
                for c in s.git_log.clone() {
                    ui.horizontal(|ui| {
                        w::text(ui, &c.short, t::mono(9.5), WARM);
                        ui.allocate_ui(vec2(ui.available_width() - 70.0, 16.0), |ui| { w::trunc(ui, &c.subject, t::ui(11.0), TEXT2).on_hover_text(format!("{}\n{}, {}", c.subject, c.author, c.date)); });
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| { w::text(ui, views::cut(&c.date, 10), t::mono(8.5), TEXT4); });
                    });
                }
            });
        }
    });

    let mut d = ui.new_child(egui::UiBuilder::new().max_rect(diff_rect.shrink2(vec2(0.0, 1.0))));
    egui::Frame::new().inner_margin(egui::Margin { left: views::PANE, right: views::EDGE, top: 16, bottom: 16 }).show(&mut d, |ui| {
        ui.set_width(ui.available_width());
        match (s.selected_change.clone(), s.change_diff.clone()) {
            (Some(p), Some((dp, diff))) if p == dp => {
                let p = &p;
                let f = gs.files.iter().find(|f| &f.path == p).cloned();
                w::bar(ui, 28.0, |ui| {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if let Some(f) = &f {
                            if w::quiet_small(ui, if f.staged && !f.unstaged { "Unstage" } else { "Stage" }, TEXT, busy.is_none()).clicked() { s.toggle_stage(f); }
                            if w::quiet_small(ui, "Preview", TEXT2, true).clicked() { if let Some(ws) = s.workspace.clone() { s.open_preview(ws.join(&f.path)); } }
                            ui.add_space(6.0);
                            if f.staged { w::chip(ui, "staged", MINT, false); }
                            w::chip(ui, &f.label, TEXT3, false);
                        }
                        // The path takes what the controls leave.
                        ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| { w::trunc(ui, p, t::mono_m(11.5), TEXT).on_hover_text(p); });
                    });
                });
                ui.add_space(8.0);
                let h = ui.available_height();
                views::diff_view(ui, Id::new(("diff", p)), &diff, h - 20.0);
            }
            (Some(_), _) => { ui.add_space(20.0); w::spinner(ui, 14.0); }
            _ => { ui.add_space(30.0); w::text(ui, if gs.files.is_empty() { "No changes." } else { "Pick a file to see its diff." }, t::ui(12.5), TEXT3); }
        }
    });
    ui.allocate_rect(avail, Sense::hover());
    let _ = bridge::tilde;
}
