//! Pull requests (PullRequestsView.swift): gates for a missing gh, a signed-out gh and a project without a GitHub
//! remote (Publish), then the list with a state filter and the detail pane: title, author, branches, checks, review
//! decision, body, Checkout, Merge (squash/merge/rebase, confirmed), Approve/Request changes/Comment, and the diff.
//! The New pull request sheet and the merge confirmation are drawn by `sheets`.
use crate::bridge;
use crate::features::{MERGE_METHODS, PR_FILTERS};
use crate::state::{LibraryTab, Section, State};
use crate::theme::{self as t, *};
use crate::views::{self, library::open_in_terminal};
use crate::widgets as w;
use eframe::egui::{self, pos2, vec2, Align2, Color32, CornerRadius, Id, Sense, Ui};
use tensile_core::github::PullRequest;

fn state_color(pr: &PullRequest) -> Color32 {
    if pr.is_draft && pr.state == "OPEN" { return TEXT3; }
    match pr.state.as_str() { "OPEN" => MINT, "MERGED" => SKY, _ => EMBER }
}
fn state_label(pr: &PullRequest) -> String { if pr.is_draft && pr.state == "OPEN" { "draft".into() } else { pr.state.to_lowercase() } }

fn gate(ui: &mut Ui, title: &str, text: &str, actions: impl FnOnce(&mut Ui)) {
    egui::Frame::new().inner_margin(egui::Margin::same(40)).show(ui, |ui| {
        ui.set_max_width(560.0);
        ui.spacing_mut().item_spacing.y = 14.0;
        w::text(ui, title, t::display(22.0), TEXT);
        w::wrap(ui, text, t::ui(13.0), TEXT2);
        ui.horizontal(|ui| { ui.spacing_mut().item_spacing.x = 8.0; actions(ui); });
    });
}

pub fn show(ui: &mut Ui, s: &mut State) {
    if s.workspace.is_none() { return views::no_project(ui, s, "Pull requests"); }
    s.pulls_appeared();
    let repo = s.git_status.clone();
    match (&s.pr.gh_path, &s.pr.login) {
        (None, _) | (Some(Some(_)), None) => {
            ui.add_space(60.0);
            ui.vertical_centered(|ui| { w::thinking_orb(ui, 32.0, w::OrbState::Connecting, Some(ACCENT)); ui.add_space(6.0); w::text(ui, "Checking the GitHub CLI…", t::ui(12.0), TEXT3); });
            return;
        }
        (Some(None), _) => {
            ui.add_space(30.0);
            gate(ui, "Pull requests need the GitHub CLI", "Tensile uses gh for pull requests, so it works with the GitHub login you already have and never stores a token itself.", |ui| {
                if w::primary(ui, "Install GitHub CLI", true).clicked() { s.section = Section::Library; s.library_tab = LibraryTab::Tools; }
                if w::quiet(ui, "Check again", TEXT2, true).clicked() { s.pr.gh_path = None; s.check_github(); }
            });
            return;
        }
        (Some(Some(_)), Some(None)) => {
            ui.add_space(30.0);
            gate(ui, "Sign in to GitHub", "Run gh auth login once in Terminal, then come back and check again. Tensile uses the same login for pull requests and publishing.", |ui| {
                if w::primary(ui, "Sign in", true).on_hover_text("Opens Terminal with gh auth login").clicked() { open_in_terminal("gh auth login"); }
                if w::quiet(ui, if s.pr.checking { "Checking…" } else { "Check again" }, TEXT2, !s.pr.checking).clicked() { s.check_github(); }
            });
            return;
        }
        _ => {}
    }
    let Some(g) = repo else {
        ui.add_space(60.0);
        ui.vertical_centered(|ui| { w::spinner(ui, 16.0); ui.add_space(6.0); w::text(ui, "Reading the project's git status…", t::ui(12.0), TEXT3); });
        return
    };
    if !g.is_github() {
        ui.add_space(30.0);
        publish_gate(ui, s, &g);
        return;
    }
    let avail = ui.available_rect_before_wrap();
    let list_w = 420.0f32.min(avail.width() * 0.45);
    let lr = egui::Rect::from_min_size(avail.min, vec2(list_w, avail.height()));
    let dr = egui::Rect::from_min_max(pos2(avail.min.x + list_w + 1.0, avail.min.y), avail.max);
    ui.painter().rect_filled(lr, 0.0, SHELL);
    ui.painter().rect_filled(egui::Rect::from_min_size(pos2(lr.right(), avail.top()), vec2(1.0, avail.height())), 0.0, HAIRLINE);
    let mut l = ui.new_child(egui::UiBuilder::new().max_rect(lr));
    list(&mut l, s, &g);
    let mut d = ui.new_child(egui::UiBuilder::new().max_rect(dr));
    match s.pr.selected.and_then(|n| s.pr.list.iter().find(|p| p.number == n).cloned()) {
        Some(pr) => detail(&mut d, s, &pr),
        None => { d.add_space(avail.height() * 0.4); d.vertical_centered(|ui| { w::text(ui, if s.pr.loading { "Loading pull requests" } else { "No pull request selected" }, t::ui(13.0), TEXT3); }); }
    }
    ui.allocate_rect(avail, Sense::hover());
}

fn publish_gate(ui: &mut Ui, s: &mut State, g: &tensile_core::git::GitStatus) {
    let login = s.pr.login.clone().flatten();
    let text = if g.remote_url.is_some() { "This project's remote isn't on GitHub. Pull requests here work with GitHub repositories only." }
        else { "Publish it to create a repository under your account. After that you can open pull requests for your work, review them and merge them from here." };
    gate(ui, "This project isn't on GitHub yet", text, |ui| {
        if g.remote_url.is_none() && w::primary(ui, "Publish to GitHub", s.pr.busy.is_none()).clicked() {
            s.pr.publish_open = !s.pr.publish_open;
            if s.pr.publish_name.is_empty() { s.pr.publish_name = s.workspace.as_ref().and_then(|w| w.file_name()).map(|x| x.to_string_lossy().to_string()).unwrap_or_default(); s.pr.publish_private = true; }
        }
    });
    if s.pr.publish_open && g.remote_url.is_none() {
        egui::Frame::new().inner_margin(egui::Margin { left: 40, right: 40, top: 0, bottom: 0 }).show(ui, |ui| {
            egui::Frame::new().fill(RAISED).corner_radius(CornerRadius::same(16)).inner_margin(egui::Margin::same(18)).show(ui, |ui| {
                ui.set_width(460.0);
                ui.spacing_mut().item_spacing.y = 10.0;
                w::text(ui, "Publish to GitHub", t::ui_b(14.0), TEXT);
                w::text(ui, "Repository name", t::ui_m(12.0), TEXT2);
                w::field(ui, &mut s.pr.publish_name, "my-project", t::mono(12.0), false, 420.0);
                ui.horizontal(|ui| { w::switch(ui, &mut s.pr.publish_private); w::text(ui, "Private repository", t::ui(12.0), TEXT2); });
                let who = login.clone().unwrap_or_else(|| "you".into());
                let name = if s.pr.publish_name.trim().is_empty() { "…".to_string() } else { s.pr.publish_name.trim().to_string() };
                w::wrap(ui, format!("Creates {who}/{name}, commits any open changes and pushes."), t::ui(11.0), TEXT3);
                if g.files.len() > 500 {
                    w::wrap(ui, format!("⚠ {} uncommitted files would go into the first commit. Add build folders (target, node_modules, dist) to .gitignore first.", g.files.len()), t::ui(11.0), AMBER);
                }
                ui.horizontal(|ui| {
                    if let Some(b) = &s.pr.busy { w::spinner(ui, 12.0); w::text(ui, b, t::mono(10.0), WARM); }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if w::primary(ui, "Publish", s.pr.busy.is_none() && !s.pr.publish_name.trim().is_empty()).clicked() { s.publish_repo(); }
                        if w::quiet(ui, "Cancel", TEXT2, true).clicked() { s.pr.publish_open = false; }
                    });
                });
            });
        });
    }
}

fn list(ui: &mut Ui, s: &mut State, g: &tensile_core::git::GitStatus) {
    egui::Frame::new().inner_margin(egui::Margin { left: 16, right: 16, top: 30, bottom: 12 }).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.spacing_mut().item_spacing.y = 10.0;
        ui.horizontal(|ui| {
            w::text(ui, "Pull requests", t::display(20.0), TEXT);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if s.pr.loading { w::spinner(ui, 14.0); } else if w::icon(ui, "⟳", 26.0, false).on_hover_text("Refresh").clicked() { s.pr.loaded_key = None; }
            });
        });
        if let Some(slug) = g.github_slug() {
            if w::link(ui, &slug, t::mono(10.0), TEXT3).on_hover_text("Open on GitHub").clicked() { let _ = open::that(format!("https://github.com/{slug}/pulls")); }
        }
        ui.horizontal(|ui| {
            let names: Vec<String> = PR_FILTERS.iter().map(|x| x.to_string()).collect();
            let mut idx = s.pr.filter;
            if w::segment(ui, &names, &mut idx, &[]) { s.pr.filter = idx; s.pr.list.clear(); }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if w::primary(ui, "+ New", s.pr.busy.is_none()).clicked() { s.open_new_pr(); }
            });
        });
    });
    w::hairline(ui);
    egui::ScrollArea::vertical().id_salt("pr-list").auto_shrink([false, false]).show(ui, |ui| {
        egui::Frame::new().inner_margin(egui::Margin::same(8)).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 2.0;
            if let Some(e) = &s.pr.error { w::wrap(ui, e, t::ui(12.0), EMBER); }
            if s.pr.list.is_empty() && !s.pr.loading && s.pr.error.is_none() {
                ui.add_space(6.0);
                w::wrap(ui, if s.pr.filter == 0 { "No open pull requests. Work on a branch, then open one with New." } else { "None." }, t::ui(12.0), TEXT3);
            }
            let list = s.pr.list.clone();
            for pr in &list { if pr_row(ui, pr, s.pr.selected == Some(pr.number)).clicked() { s.select_pr(pr.number); } }
        });
    });
}

fn pr_row(ui: &mut Ui, pr: &PullRequest, selected: bool) -> egui::Response {
    let width = ui.available_width();
    let title = ui.fonts_mut(|f| { let mut j = w::job(&pr.title, t::ui_m(13.0), TEXT, 0.0); j.wrap.max_width = width - 70.0; j.wrap.max_rows = 2; f.layout_job(j) });
    let h = title.size().y + 38.0;
    let (rect, resp) = ui.allocate_exact_size(vec2(width, h), Sense::click());
    let p = ui.painter().clone();
    if selected { p.rect_filled(rect, soft(h, 10.0), RAISED2); } else if resp.hovered() { p.rect_filled(rect, soft(h, 10.0), RAISED); }
    p.text(pos2(rect.left() + 10.0, rect.top() + 12.0), Align2::LEFT_CENTER, format!("#{}", pr.number), t::mono(10.0), TEXT3);
    p.galley(pos2(rect.left() + 56.0, rect.top() + 4.0), title, TEXT);
    let y = rect.bottom() - 14.0;
    let label = state_label(pr).to_uppercase();
    let c = state_color(pr);
    let lg = w::galley(ui, &label, t::ui(9.0), c, 0.8);
    let chip = egui::Rect::from_min_size(pos2(rect.left() + 10.0, y - 8.0), lg.size() + vec2(14.0, 4.0));
    p.rect_filled(chip, soft(chip.height(), 26.0), mix(BASE, c, 0.13));
    p.galley(chip.center() - lg.size() / 2.0, lg, c);
    let mut right = rect.right() - 10.0;
    if let Some(d) = pr.deletions { right = p.text(pos2(right, y), Align2::RIGHT_CENTER, format!("−{d}"), t::mono(9.0), EMBER).left() - 6.0; }
    if let Some(a) = pr.additions { right = p.text(pos2(right, y), Align2::RIGHT_CENTER, format!("+{a}"), t::mono(9.0), MINT).left() - 6.0; }
    let branches = format!("{} → {}", pr.head_ref, pr.base_ref);
    let maxw = (right - chip.right() - 16.0).max(20.0);
    let bg = ui.fonts_mut(|f| { let mut j = w::job(&branches, t::mono(9.0), TEXT3, 0.0); j.wrap.max_width = maxw; j.wrap.max_rows = 1; j.wrap.overflow_character = Some('…'); f.layout_job(j) });
    p.galley(pos2(chip.right() + 8.0, y - bg.size().y / 2.0), bg, TEXT3);
    if resp.hovered() { ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand); }
    resp
}

fn check_color(state: &str) -> Color32 {
    match state.to_uppercase().as_str() {
        "SUCCESS" | "PASS" | "NEUTRAL" | "SKIPPED" | "COMPLETED" => MINT,
        "FAILURE" | "FAIL" | "ERROR" | "CANCELLED" | "TIMED_OUT" | "ACTION_REQUIRED" => EMBER,
        _ => AMBER,
    }
}

fn detail(ui: &mut Ui, s: &mut State, summary: &PullRequest) {
    let pr = s.pr.full.clone().filter(|f| f.number == summary.number).unwrap_or_else(|| summary.clone());
    let busy = s.pr.busy.clone();
    egui::ScrollArea::vertical().id_salt(("pr-detail", pr.number)).auto_shrink([false, false]).show(ui, |ui| {
        egui::Frame::new().inner_margin(egui::Margin { left: 26, right: 26, top: 30, bottom: 40 }).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 14.0;
            ui.horizontal_wrapped(|ui| {
                ui.add(egui::Label::new(egui::RichText::new(&pr.title).font(t::display(22.0)).color(TEXT)).wrap().selectable(true));
                w::text(ui, format!("#{}", pr.number), t::display_m(22.0), TEXT4);
            });
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 10.0;
                w::chip(ui, &state_label(&pr), state_color(&pr), false);
                w::wrap(ui, format!("{} wants to merge {} into {}", pr.author.clone().unwrap_or_else(|| "someone".into()), pr.head_ref, pr.base_ref), t::ui(12.0), TEXT2);
                if let Some(u) = pr.updated_at.as_ref().and_then(|u| chrono::DateTime::parse_from_rfc3339(u).ok()) { w::text(ui, format!("updated {}", bridge::fmt_relative(u.with_timezone(&chrono::Utc))), t::ui(12.0), TEXT3); }
            });
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                if w::quiet(ui, "Open on GitHub ↗", TEXT, true).clicked() { let _ = open::that(&pr.url); }
                if pr.state == "OPEN" {
                    if w::quiet(ui, "Check out", TEXT, busy.is_none()).on_hover_text(format!("Switch this project to {}", pr.head_ref)).clicked() { s.checkout_pr(&pr); }
                    let conflicting = pr.mergeable.as_deref() == Some("CONFLICTING");
                    if w::primary(ui, "Merge…", busy.is_none() && !conflicting).clicked() { s.pr.confirm_merge = Some(pr.number); }
                    if conflicting { w::chip(ui, "has conflicts", EMBER, false); }
                }
                if let Some(r) = pr.review_decision.as_ref().filter(|r| !r.is_empty()) { w::chip(ui, &r.to_lowercase().replace('_', " "), if r == "APPROVED" { MINT } else { AMBER }, false); }
                if let Some(b) = &busy { w::spinner(ui, 12.0); w::text(ui, b, t::mono(10.0), WARM); }
            });
            if !pr.checks.is_empty() {
                egui::Frame::new().fill(RAISED).corner_radius(CornerRadius::same(14)).inner_margin(egui::Margin::same(14)).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.spacing_mut().item_spacing.y = 6.0;
                    let failing = pr.checks.iter().filter(|c| check_color(&c.1) == EMBER).count();
                    let pending = pr.checks.iter().filter(|c| check_color(&c.1) == AMBER).count();
                    let head = if failing > 0 { format!("{failing} of {} checks failing", pr.checks.len()) } else if pending > 0 { format!("{pending} of {} checks running", pr.checks.len()) } else { format!("All {} checks passed", pr.checks.len()) };
                    w::text(ui, head, t::ui_b(12.5), if failing > 0 { EMBER } else if pending > 0 { AMBER } else { MINT });
                    for (name, st) in &pr.checks {
                        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 18.0), Sense::hover());
                        let c = check_color(st);
                        let p = ui.painter();
                        p.circle_filled(pos2(rect.left() + 5.0, rect.center().y), 3.5, c);
                        let sr = p.text(pos2(rect.right(), rect.center().y), Align2::RIGHT_CENTER, st.to_lowercase().replace('_', " "), t::mono(9.5), c);
                        let g = ui.fonts_mut(|f| { let mut j = w::job(name, t::ui(12.0), TEXT2, 0.0); j.wrap.max_width = (sr.left() - rect.left() - 30.0).max(40.0); j.wrap.max_rows = 1; j.wrap.break_anywhere = true; j.wrap.overflow_character = Some('…'); f.layout_job(j) });
                        ui.painter().galley(pos2(rect.left() + 16.0, rect.center().y - g.size().y / 2.0), g, TEXT2);
                    }
                });
            }
            if let Some(body) = pr.body.as_ref().filter(|b| !b.trim().is_empty()) {
                egui::Frame::new().fill(RAISED).corner_radius(CornerRadius::same(14)).inner_margin(egui::Margin::same(16)).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    views::markdown(ui, Id::new(("pr-body", pr.number)), body);
                });
            } else if let Some(e) = &s.pr.full_error { w::wrap(ui, e, t::ui(11.5), TEXT3); }
            else if s.pr.full.is_none() { w::spinner(ui, 12.0); }
            if pr.state == "OPEN" { review_box(ui, s, pr.number, busy.is_none()); }
            files(ui, s, pr.number);
        });
    });
}

fn review_box(ui: &mut Ui, s: &mut State, n: i64, enabled: bool) {
    egui::Frame::new().fill(RAISED).corner_radius(CornerRadius::same(14)).inner_margin(egui::Margin::same(14)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.spacing_mut().item_spacing.y = 8.0;
        w::text(ui, "Review", t::ui_b(12.5), TEXT);
        egui::Frame::new().fill(BASE).corner_radius(CornerRadius::same(10)).inner_margin(egui::Margin::same(10)).show(ui, |ui| {
            ui.add(egui::TextEdit::multiline(&mut s.pr.review_text).id(Id::new(("pr-review", n))).font(t::ui(12.5)).text_color(TEXT).frame(false)
                .hint_text(egui::RichText::new("Leave a comment, or say what needs to change").font(t::ui(12.5)).color(TEXT4)).desired_rows(3).desired_width(f32::INFINITY));
        });
        let has_text = !s.pr.review_text.trim().is_empty();
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            if w::quiet(ui, "Approve", MINT, enabled).clicked() { s.review_pr(n, "approve"); }
            if w::quiet(ui, "Request changes", AMBER, enabled && has_text).on_hover_text("Needs a comment").clicked() { s.review_pr(n, "request-changes"); }
            if w::quiet(ui, "Comment", TEXT, enabled && has_text).clicked() { s.review_pr(n, "comment"); }
        });
    });
}

fn files(ui: &mut Ui, s: &mut State, n: i64) {
    let files = s.pr.files.clone();
    let count = files.as_ref().and_then(|f| f.as_ref().ok()).map(|f| f.len()).unwrap_or(0);
    ui.horizontal(|ui| {
        w::text(ui, "Files changed", t::ui_b(13.0), TEXT);
        w::text(ui, count.to_string(), t::mono(10.0), TEXT3);
        if count > 0 {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let all = s.pr.open_files.len() == count;
                if w::link(ui, if all { "Collapse all" } else { "Expand all" }, t::ui(11.5), TEXT3).clicked() {
                    s.pr.open_files = if all { Default::default() } else { files.as_ref().and_then(|f| f.as_ref().ok()).map(|f| f.iter().map(|x| x.path.clone()).collect()).unwrap_or_default() };
                }
            });
        }
    });
    match files {
        None => { w::spinner(ui, 14.0); }
        Some(Err(e)) => { w::wrap(ui, e, t::ui(12.0), EMBER); }
        Some(Ok(list)) => {
            ui.spacing_mut().item_spacing.y = 6.0;
            for f in &list {
                let open = s.pr.open_files.contains(&f.path);
                egui::Frame::new().fill(RAISED).corner_radius(CornerRadius::same(12)).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 34.0), Sense::click());
                    let p = ui.painter();
                    p.text(pos2(rect.left() + 14.0, rect.center().y), Align2::CENTER_CENTER, if open { "▾" } else { "▸" }, t::ui(10.0), TEXT3);
                    let pr_ = p.text(pos2(rect.right() - 12.0, rect.center().y), Align2::RIGHT_CENTER, format!("−{}", f.deletions()), t::mono(9.5), EMBER);
                    let ar = p.text(pos2(pr_.left() - 8.0, rect.center().y), Align2::RIGHT_CENTER, format!("+{}", f.additions()), t::mono(9.5), MINT);
                    let mut x = rect.left() + 26.0;
                    let maxw = ar.left() - x - 90.0;
                    let g = ui.fonts_mut(|fo| { let mut j = w::job(&f.path, t::mono_m(10.5), TEXT, 0.0); j.wrap.max_width = maxw.max(40.0); j.wrap.max_rows = 1; j.wrap.overflow_character = Some('…'); fo.layout_job(j) });
                    let gw = g.size().x;
                    ui.painter().galley(pos2(x, rect.center().y - g.size().y / 2.0), g, TEXT);
                    x += gw + 8.0;
                    for (on, label, c) in [(f.is_new, "NEW", MINT), (f.is_deleted, "DELETED", EMBER), (f.binary, "BINARY", TEXT3)] {
                        if on { let r = ui.painter().text(pos2(x, rect.center().y), Align2::LEFT_CENTER, label, t::ui(8.5), c); x = r.right() + 8.0; }
                    }
                    if resp.hovered() { ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand); }
                    if resp.clicked() { if open { s.pr.open_files.remove(&f.path); } else { s.pr.open_files.insert(f.path.clone()); } }
                    if open {
                        egui::Frame::new().inner_margin(egui::Margin { left: 8, right: 8, top: 0, bottom: 8 }).show(ui, |ui| {
                            views::file_diff_view(ui, Id::new(("prdiff", n, &f.path)), f, 520.0);
                        });
                    }
                });
            }
        }
    }
}

/// The New pull request sheet and the merge confirmation.
pub fn sheets(ctx: &egui::Context, s: &mut State) {
    if let Some(n) = s.pr.confirm_merge {
        let pr = s.pr.list.iter().find(|p| p.number == n).cloned().unwrap_or_default();
        let mut go = false;
        let resp = egui::Modal::new(Id::new("merge-confirm")).backdrop_color(Color32::from_black_alpha(120))
            .frame(egui::Frame::new().fill(RAISED).corner_radius(CornerRadius::same(18)).inner_margin(egui::Margin::same(22))).show(ctx, |ui| {
            ui.set_width(460.0);
            ui.spacing_mut().item_spacing.y = 12.0;
            w::text(ui, format!("Merge #{n}?"), t::display(20.0), TEXT);
            let mut idx = s.pr.merge_method;
            let names: Vec<String> = ["Squash", "Merge", "Rebase"].iter().map(|x| x.to_string()).collect();
            if w::segment(ui, &names, &mut idx, &[]) { s.pr.merge_method = idx; }
            let (_, _, what) = MERGE_METHODS[s.pr.merge_method];
            w::wrap(ui, format!("{} {}", pr.head_ref, what.replace("{base}", &pr.base_ref)), t::ui(12.5), TEXT2);
            ui.horizontal(|ui| {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if w::primary(ui, MERGE_METHODS[s.pr.merge_method].0, true).clicked() { go = true; }
                    if w::quiet(ui, "Cancel", TEXT2, true).clicked() { s.pr.confirm_merge = None; }
                });
            });
        });
        if go { s.pr.confirm_merge = None; let m = s.pr.merge_method; s.merge_pr(n, m); }
        else if resp.should_close() { s.pr.confirm_merge = None; }
    }
    if s.pr.new_open {
        let g = s.git_status.clone();
        let on_base = s.pr.new_head == s.pr.new_base;
        let resp = egui::Modal::new(Id::new("new-pr")).backdrop_color(Color32::from_black_alpha(120))
            .frame(egui::Frame::new().fill(RAISED).corner_radius(CornerRadius::same(18))).show(ctx, |ui| {
            ui.set_width(560.0);
            egui::Frame::new().inner_margin(egui::Margin::same(22)).show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 4.0;
                w::text(ui, "New pull request", t::display(20.0), TEXT);
                let from = if on_base { "a new branch".to_string() } else { s.pr.new_head.clone() };
                w::wrap(ui, format!("Pushes {from} and opens a pull request into {}.", s.pr.new_base), t::ui(12.5), TEXT2);
            });
            w::hairline(ui);
            egui::Frame::new().inner_margin(egui::Margin::same(22)).show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 8.0;
                if let Some(g) = g.as_ref().filter(|g| !g.files.is_empty()) {
                    egui::Frame::new().fill(mix(BASE, AMBER, 0.08)).corner_radius(CornerRadius::same(10)).inner_margin(egui::Margin::same(10)).show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        w::text(ui, format!("⚠ {} uncommitted file{} won't be included. Commit them in Changes first.", g.files.len(), if g.files.len() == 1 { "" } else { "s" }), t::ui(12.0), TEXT2);
                    });
                }
                w::text(ui, "Title", t::ui_m(12.0), TEXT2);
                w::field(ui, &mut s.pr.new_title, "What this changes", t::ui(13.0), false, 490.0);
                ui.horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing.x = 14.0;
                    ui.vertical(|ui| {
                        w::text(ui, "Into (base)", t::ui_m(12.0), TEXT2);
                        let r = w::quiet_small(ui, &format!("{}  ⇕", s.pr.new_base), TEXT, true);
                        let mut branches = s.pr.branches.clone();
                        if !branches.contains(&s.pr.new_base) { branches.insert(0, s.pr.new_base.clone()); }
                        egui::Popup::from_toggle_button_response(&r).id(Id::new("pr-base")).width(220.0).frame(views::popup_frame())
                            .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
                                ui.set_width(210.0);
                                for b in branches { if views::menu_row(ui, "⌥", &b, b == s.pr.new_base).clicked() { s.pr.new_base = b; egui::Popup::close_id(ui.ctx(), Id::new("pr-base")); } }
                            });
                    });
                    ui.vertical(|ui| {
                        w::text(ui, "From (head)", t::ui_m(12.0), TEXT2);
                        w::field(ui, &mut s.pr.new_head, "branch", t::mono(11.5), false, 150.0);
                    });
                    if on_base {
                        ui.vertical(|ui| {
                            w::text(ui, "On a new branch", t::ui_m(12.0), TEXT2);
                            w::field(ui, &mut s.pr.new_branch, "tensile/feature", t::mono(11.5), false, 150.0);
                        });
                    }
                });
                w::text(ui, "Description", t::ui_m(12.0), TEXT2);
                egui::Frame::new().fill(BASE).corner_radius(CornerRadius::same(10)).inner_margin(egui::Margin::same(10)).show(ui, |ui| {
                    egui::ScrollArea::vertical().id_salt("pr-body-edit").max_height(170.0).show(ui, |ui| {
                        ui.add(egui::TextEdit::multiline(&mut s.pr.new_body).font(t::mono(11.0)).text_color(TEXT2).frame(false).desired_rows(8).desired_width(f32::INFINITY));
                    });
                });
                ui.horizontal(|ui| { w::switch(ui, &mut s.pr.new_draft); w::text(ui, "Open as draft", t::ui(12.0), TEXT2); });
            });
            w::hairline(ui);
            egui::Frame::new().inner_margin(egui::Margin::same(16)).show(ui, |ui| {
                ui.horizontal(|ui| {
                    if let Some(b) = &s.pr.busy { w::spinner(ui, 12.0); w::text(ui, b, t::mono(10.0), WARM); }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let ok = !s.pr.new_title.trim().is_empty() && (!on_base || !s.pr.new_branch.trim().is_empty()) && s.pr.busy.is_none() && g.as_ref().is_some_and(|g| g.has_commits);
                        if w::primary(ui, if s.pr.busy.as_deref() == Some("Opening pull request") { "Opening…" } else { "Open pull request" }, ok).clicked() { s.create_pr(); }
                        if w::quiet(ui, "Cancel", TEXT2, true).clicked() { s.pr.new_open = false; }
                    });
                });
            });
        });
        if resp.should_close() && s.pr.busy.is_none() { s.pr.new_open = false; }
    }
}
