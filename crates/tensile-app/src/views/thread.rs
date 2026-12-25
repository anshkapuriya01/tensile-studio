//! One conversation: header, turns (your message, live thinking, tool steps, the answer with code blocks),
//! Needs input + Answer panel and the reply box with agent switch (ThreadsView.swift). While the agent works the reply
//! box talks to it without stopping it, or keeps the message for when the turn ends.
use crate::bridge;
use crate::state::{Section, State, ThreadInfo};
use crate::theme::{self as t, *};
use crate::views::{self, composer, home};
use crate::widgets as w;
use eframe::egui::{self, vec2, CornerRadius, Id, Ui};
use tensile_core::{compaction, FileChangeKind, FollowUpKind, Run, RunStatus};

pub fn show(ui: &mut Ui, s: &mut State, th: &ThreadInfo) {
    let runs: Vec<Run> = th.runs.iter().filter_map(|i| s.runs.get(*i).cloned()).collect();
    if runs.is_empty() { return; }
    let last = runs.last().unwrap().clone();
    let title = runs[0].title.clone();
    header(ui, s, th, &title, &runs);
    w::hairline(ui);

    // Everything below the header is laid out in fixed rectangles taken from the panel's rect now, so content that
    // grows wider or taller (a long chip row, a multi-line reply) can never push the reply box sideways or off screen.
    let full = ui.available_rect_before_wrap();
    let clip = ui.clip_rect();
    // The bottom (banner + reply box, or the answer panel) is pinned to the panel's bottom edge. Its height comes from
    // the previous pass; when it changes the pass is discarded and redrawn at once, so nothing visibly jumps.
    let bottom_id = Id::new(("thread-bottom-h", &th.id));
    let min_conversation = 140.0f32.min(full.height() * 0.4);
    let max_bottom = (full.height() - min_conversation).max(0.0);
    let bottom_h: f32 = ui.data(|d| d.get_temp(bottom_id)).unwrap_or(150.0f32).clamp(0.0, max_bottom);
    let split = (full.bottom() - bottom_h).round();
    let scroll_rect = egui::Rect::from_min_max(full.min, egui::pos2(full.right(), split));
    let bottom_rect = egui::Rect::from_min_max(egui::pos2(full.left(), split), full.max);

    let mut conv = ui.new_child(egui::UiBuilder::new().max_rect(scroll_rect).layout(egui::Layout::top_down(egui::Align::Min)));
    conv.set_clip_rect(scroll_rect.intersect(clip));
    let mut here = 0;
    let snapshot_top = ui.data(|d| d.get_temp::<bool>(Id::new("snapshot-scroll-top"))).unwrap_or(false);
    egui::ScrollArea::vertical().id_salt(("thread", &th.id)).stick_to_bottom(!snapshot_top).auto_shrink([false, false]).show(&mut conv, |ui| {
        w::centered(ui, 860.0, 28.0, |ui| {
            crate::widgets::snapshot_scroll_top(ui);
            ui.add_space(24.0);
            let jump: Option<usize> = ui.data_mut(|d| d.remove_temp(ruler_id(&th.id)));
            for (i, r) in runs.iter().enumerate() {
                if jump == Some(i) { ui.scroll_to_cursor(Some(egui::Align::TOP)); }
                let y = ui.cursor().top();
                if y <= scroll_rect.center().y { here = i; }
                turn(ui, s, r, i + 1 == runs.len());
                ui.add_space(26.0);
                // Where a fork's own turns begin.
                let copied = |r: &Run| r.environment.contains_key(tensile_core::board::FORK_COPY);
                if copied(r) && runs.get(i + 1).is_none_or(|n| !copied(n)) { forked_divider(ui, s, &runs[0]); ui.add_space(26.0); }
            }
        });
    });

    ruler(ui, s, &th.id, &runs, scroll_rect, here);

    // Laid out with room to grow (up to max_bottom) and measured; the clip keeps a one-pass overshoot invisible.
    let grow_rect = egui::Rect::from_min_size(bottom_rect.min, vec2(bottom_rect.width(), max_bottom.max(bottom_rect.height())));
    let mut bottom = ui.new_child(egui::UiBuilder::new().max_rect(grow_rect).layout(egui::Layout::top_down(egui::Align::Min)));
    bottom.set_clip_rect(bottom_rect.intersect(clip));
    w::centered(&mut bottom, 916.0, 28.0, |ui| {
        ui.add_space(8.0);
        let correcting = s.correction.as_ref().is_some_and(|c| c.thread_id == th.id);
        if correcting {
            correction_panel(ui, s);
        } else {
            if let (Some(q), false) = (&th.pending, th.live) { needs_input_banner(ui, s, th, q, &last.agent.short_name()); ui.add_space(10.0); }
            waiting(ui, s, th);
            follow_up_bar(ui, s, th, &last);
        }
        ui.add_space(18.0);
    });
    let used = bottom.min_rect().height().min(max_bottom);
    if (used - bottom_h).abs() > 0.5 {
        ui.data_mut(|d| d.insert_temp(bottom_id, used));
        ui.ctx().request_discard("thread reply box height changed");
        ui.ctx().request_repaint();
    }
    ui.advance_cursor_after_rect(full);
}

/// Above the reply box: messages the agent hasn't read yet, and what goes ahead when this chat is done.
fn waiting(ui: &mut Ui, s: &mut State, th: &ThreadInfo) {
    let notes = s.unread_notes(&th.id);
    let next: Vec<_> = s.board().waiting_for(&th.id).cloned().collect();
    if s.board().merge_into(&th.id).is_some() {
        w::text(ui, "Context merged back. Your next message will include it.", t::ui(11.5), SKY);
        ui.add_space(8.0);
    }
    if notes.is_empty() && next.is_empty() { return; }
    const SHOWN: usize = 4;
    let wide = ui.available_width();
    ui.allocate_ui_with_layout(vec2(wide, 10.0), egui::Layout::top_down(egui::Align::Min), |ui| {
        ui.set_width(wide);
        ui.spacing_mut().item_spacing.y = 4.0;
        for n in notes.iter().take(SHOWN) {
            if views::tasks::row(ui, crate::icons::Ic::Pen, TEXT3, &crate::flow::first_line(&n.text), "not read yet", &["Take back"], false).is_some() { s.take_back(&th.id, n); }
        }
        for q in next.iter().take(SHOWN.saturating_sub(notes.len())) { views::tasks::waiting_row(ui, s, q, true); }
        let more = (notes.len() + next.len()).saturating_sub(SHOWN);
        if more > 0 && w::link(ui, &format!("{more} more"), t::ui_m(11.0), TEXT3).clicked() { s.ov.tasks = true; }
    });
    ui.add_space(8.0);
}

fn ruler_id(thread: &str) -> Id { Id::new(("ruler-jump", thread)) }

/// The chat as a ruler down its right edge: a mark per message, longer near the pointer, with the message's first words.
/// A click goes to it.
fn ruler(ui: &mut Ui, s: &State, thread: &str, runs: &[Run], area: egui::Rect, here: usize) {
    if runs.len() < 3 { return; }
    let step = ((area.height() - 60.0) / runs.len() as f32).min(16.0);
    if step < 3.0 { return; }
    let half = step * runs.len() as f32 / 2.0;
    let strip = egui::Rect::from_min_max(egui::pos2(area.right() - 40.0, area.center().y - half), egui::pos2(area.right() - 10.0, area.center().y + half));
    let resp = ui.interact(strip, Id::new(("ruler", thread)), egui::Sense::click());
    let power = if s.settings.magnify { 1.0 } else { 0.0 };
    let lens = crate::shapes::lens(ui, Id::new(("ruler-lens", thread)), strip, power);
    let hot = resp.hover_pos().map(|p| (((p.y - strip.top()) / step) as usize).min(runs.len() - 1));
    let p = ui.painter();
    for i in 0..runs.len() {
        let y = strip.top() + step * (i as f32 + 0.5);
        let near = (1.0 - ((y - lens.at.y) / 56.0).abs()).max(0.0);
        let long = 9.0 + 19.0 * near * near * (3.0 - 2.0 * near) * lens.power;
        let color = if i == here { WARM } else if hot == Some(i) { TEXT } else { mix(CANVAS, TEXT, 0.34) };
        p.rect_filled(egui::Rect::from_min_max(egui::pos2(strip.right() - long, y - 1.0), egui::pos2(strip.right(), y + 1.0)), 1.0, color);
    }
    let Some(i) = hot else { return };
    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    let line = runs[i].prompt.lines().find(|l| !l.trim().is_empty()).unwrap_or("Message").trim();
    let g = w::galley(ui, &if line.chars().count() > 52 { format!("{}…", line.chars().take(51).collect::<String>()) } else { line.to_string() }, t::ui_m(12.0), INK, 0.0);
    let y = strip.top() + step * (i as f32 + 0.5);
    let plate = egui::Rect::from_min_max(egui::pos2(strip.left() - 12.0 - g.size().x - 20.0, y - 13.0), egui::pos2(strip.left() - 12.0, y + 13.0));
    p.rect_filled(plate, CornerRadius::same(8), TEXT);
    p.galley(plate.min + vec2(10.0, 13.0 - g.size().y / 2.0), g, INK);
    if resp.clicked() { ui.data_mut(|d| d.insert_temp(ruler_id(thread), i)); ui.ctx().request_repaint(); }
}

fn header(ui: &mut Ui, s: &mut State, th: &ThreadInfo, title: &str, runs: &[Run]) {
    let last = runs.last().unwrap();
    egui::Frame::new().inner_margin(egui::Margin { left: 28, right: 28, top: 22, bottom: 14 }).show(ui, |ui| {
        ui.horizontal(|ui| {
            let lw = (ui.available_width() - 300.0).max(220.0);
            ui.allocate_ui_with_layout(vec2(lw, 10.0), egui::Layout::top_down(egui::Align::Min), |ui| {
                ui.set_width(lw);
                ui.spacing_mut().item_spacing.y = 6.0;
                w::trunc(ui, title, t::display(19.0), TEXT);
                // One quiet line: model and context (tokens, cost and the compaction point on hover).
                let prev = runs.iter().rev().find(|r| !compaction::is_compaction(r)).unwrap_or(last);
                let ctx_tokens = compaction::thread_tokens(runs.iter());
                let limit = compaction::threshold(&prev.agent, s.settings.compact_percent, ctx_tokens);
                let tokens: i64 = runs.iter().map(|r| r.usage.total()).sum();
                let cost: f64 = runs.iter().filter_map(|r| r.cost_usd).sum();
                let over = ctx_tokens >= limit;
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    w::text(ui, bridge::model_label(last), t::mono(9.5), TEXT4);
                    w::text(ui, format!("{} context", bridge::fmt_tokens(ctx_tokens)), t::mono(9.5), if over { AMBER } else { TEXT4 })
                        .on_hover_text(format!("{} tokens used in this chat{}. The next message carries about {} tokens of conversation. {} at {} ({}% of {}'s window, at most {}).",
                            bridge::fmt_tokens(tokens), if cost > 0.0 { format!(" ({})", bridge::fmt_cost(Some(cost))) } else { String::new() },
                            bridge::fmt_tokens(ctx_tokens), if s.settings.auto_compact { "Tensile compacts it first" } else { "Automatic compaction is off; it would compact" },
                            bridge::fmt_tokens(limit), s.settings.compact_percent, prev.agent.short_name(), bridge::fmt_tokens(compaction::MAX_BEFORE_COMPACT)));
                    // The chat that started this one by finishing.
                    if let Some((id, name)) = runs[0].environment.get(tensile_core::board::STARTED_AFTER).and_then(|id| Some((id.clone(), s.chat_name(id)?))) {
                        let short = if name.chars().count() > 34 { format!("{}…", name.chars().take(33).collect::<String>()) } else { name.clone() };
                        if w::link(ui, &format!("started after \"{short}\""), t::mono(9.5), TEXT3).on_hover_text(format!("Open \"{name}\"")).clicked() { s.selected_thread = Some(id); }
                    }
                });
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                if crate::icons::button(ui, crate::icons::Ic::Runs, 30.0, false).on_hover_text("Run details: tools, requests, tokens, raw output").clicked() {
                    s.selected_run = Some(last.id.clone());
                    s.section = Section::Runs;
                }
                let compactable = !th.live && runs.iter().rposition(|r| compaction::is_compaction(r) && r.status == RunStatus::Succeeded).map(|i| i + 1 < runs.len()).unwrap_or(true);
                if ui.add_enabled_ui(compactable, |ui| crate::icons::button(ui, crate::icons::Ic::Compact, 30.0, false)).inner
                    .on_hover_text("Compact: replace this chat's history with a summary so later messages use far fewer tokens (or type /compact)").clicked() {
                    s.compact_thread(&th.id, None);
                }
                views::tasks::fork_button(ui, s, &th.id);
                home::dev_server_control(ui, s);
                if th.live && w::quiet(ui, "Stop", EMBER, true).clicked() { s.stop_thread(&th.id); }
                if !th.live && s.parent_of(&th.id).is_some() && w::quiet(ui, "Merge back", TEXT, true).on_hover_text("Send this fork's work to the chat it came from").clicked() { s.merge_back(&th.id); }
            });
        });
    });
}

/// A compaction turn: a divider with the token counts and the summary behind a disclosure.
fn compaction_divider(ui: &mut Ui, run: &Run) {
    let live = run.status.is_active();
    let before = run.environment.get(compaction::BEFORE).and_then(|v| v.parse::<i64>().ok());
    let label = if live { "Compacting the conversation".to_string() }
        else if run.status == RunStatus::Succeeded && !compaction::summary_of(run).is_empty() {
            match before { Some(b) => format!("Context compacted, {} → {} tokens", bridge::fmt_tokens(b), bridge::fmt_tokens(compaction::context_tokens(run))), None => "Context compacted".into() }
        } else if run.status == RunStatus::Cancelled { "Compaction stopped".into() } else { format!("Compaction failed{}", run.error.as_ref().map(|e| format!(": {e}")).unwrap_or_default()) };
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 10.0;
        let line_w = ((ui.available_width() - w::galley(ui, &label, t::mono_m(10.0), TEXT3, 0.0).size().x - 60.0) / 2.0).max(10.0);
        let (r1, _) = ui.allocate_exact_size(vec2(line_w, 12.0), egui::Sense::hover());
        ui.painter().hline(r1.x_range(), r1.center().y, egui::Stroke::new(1.0_f32, HAIRLINE));
        if live { w::thinking_orb(ui, 14.0, w::OrbState::Working, Some(agent_color(&run.agent.family))); }
        w::text(ui, &label, t::mono_m(10.0), if run.status == RunStatus::Failed { EMBER } else { TEXT3 });
        let (r2, _) = ui.allocate_exact_size(vec2(line_w, 12.0), egui::Sense::hover());
        ui.painter().hline(r2.x_range(), r2.center().y, egui::Stroke::new(1.0_f32, HAIRLINE));
    });
    let summary = compaction::summary_of(run);
    if !live && !summary.is_empty() {
        let id = Id::new(("compact", &run.id));
        if w::disclosure(ui, id, "Summary the agent continues from", &format!("{}, {}", run.agent.short_name(), if compaction::is_native(run) { "Claude Code /compact" } else { "written summary" })) {
            egui::Frame::new().fill(BASE).corner_radius(CornerRadius::same(10)).inner_margin(egui::Margin::same(12)).show(ui, |ui| {
                ui.set_width(ui.available_width());
                views::markdown(ui, id.with("md"), views::cut(&summary, 12_000));
            });
        }
    }
}

/// The line between what a fork copied and what was said in it since.
fn forked_divider(ui: &mut Ui, s: &mut State, root: &Run) {
    let parent = root.environment.get(tensile_core::board::FORKED_FROM).cloned();
    let name = parent.as_deref().and_then(|p| s.chat_name(p));
    ui.vertical_centered(|ui| match (parent, name) {
        (Some(p), Some(n)) => {
            let short = if n.chars().count() > 48 { format!("{}…", n.chars().take(47).collect::<String>()) } else { n };
            if w::link(ui, &format!("Forked from \"{short}\""), t::mono_m(10.0), TEXT3).clicked() { s.selected_thread = Some(p); }
        }
        _ => { w::text(ui, "Forked from a deleted chat", t::mono_m(10.0), TEXT3); }
    });
}

/// Your words on their own plate, as wide as they are.
fn said(ui: &mut Ui, text: &str) {
    let max_w = 620.0f32.min(ui.available_width());
    let g = ui.fonts_mut(|f| { let mut j = w::job(text, t::ui(13.0), TEXT, 0.0); j.wrap.max_width = max_w - 28.0; f.layout_job(j) });
    let wdt = g.size().x + 28.0;
    ui.allocate_ui_with_layout(vec2(wdt, g.size().y + 22.0), egui::Layout::top_down(egui::Align::Min), |ui| {
        egui::Frame::new().fill(RAISED2).corner_radius(CornerRadius::same(12)).inner_margin(egui::Margin::symmetric(14, 11)).show(ui, |ui| {
            ui.set_max_width(max_w - 28.0);
            ui.add(egui::Label::new(egui::RichText::new(text).font(t::ui(13.0)).color(TEXT)).wrap().selectable(true));
        });
    });
}

fn turn(ui: &mut Ui, s: &mut State, run: &Run, is_last: bool) {
    if compaction::is_compaction(run) { compaction_divider(ui, run); return; }
    // Your message, right-aligned.
    ui.with_layout(egui::Layout::top_down(egui::Align::Max), |ui| {
        ui.spacing_mut().item_spacing.y = 6.0;
        ui.horizontal(|ui| {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                w::text(ui, "You", t::ui_m(10.5), TEXT3);
                if let Some(f) = run.follow_up {
                    let (l, c) = match f { FollowUpKind::Correction => ("Correction", AMBER), FollowUpKind::Answer => ("Answer", TEXT2), FollowUpKind::FollowUp => ("Follow-up", TEXT2) };
                    w::chip(ui, l, c, false);
                }
            });
        });
        said(ui, &run.prompt);
        if let Some(atts) = run.attachments.as_ref().filter(|a| !a.is_empty()) {
            // Preview cards under your message; click one to see the file.
            let files: Vec<std::path::PathBuf> = atts.iter().map(|a| std::path::PathBuf::from(&a.path)).collect();
            let mut open = None;
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Min).with_main_wrap(true), |ui| {
                ui.spacing_mut().item_spacing = vec2(8.0, 8.0);
                for (i, f) in files.iter().enumerate().rev() {
                    if crate::views::viewer::card(ui, f, false, true) == crate::views::viewer::CardAction::Open { open = Some(i); }
                }
            });
            if let Some(i) = open { crate::views::viewer::open(s, files, i); }
        }
    });
    // What you added while it worked, as the agent read it.
    for e in run.events.iter().filter(|e| e.kind == tensile_core::exec::steer::EVENT) {
        ui.add_space(10.0);
        ui.with_layout(egui::Layout::top_down(egui::Align::Max), |ui| {
            ui.spacing_mut().item_spacing.y = 6.0;
            w::text(ui, format!("You added this {} in", bridge::fmt_ms(Some(e.t * 1000.0))), t::ui_m(10.5), TEXT3);
            said(ui, e.body.as_deref().unwrap_or_default());
        });
    }
    ui.add_space(14.0);

    // The agent's side.
    ui.spacing_mut().item_spacing.y = 10.0;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 9.0;
        w::agent_glyph(ui, &run.agent.family, 22.0);
        w::text(ui, bridge::model_label(run), t::ui_m(11.5), agent_color(&run.agent.family));
        if !run.status.is_active() {
            w::text(ui, bridge::fmt_ms(run.duration_ms), t::mono(9.0), TEXT4);
            if run.usage.total() > 0 { w::text(ui, format!("{} tok", bridge::fmt_tokens(run.usage.total())), t::mono(9.0), TEXT4); }
        }
    });
    if run.status.is_active() {
        w::activity_orb(ui, run, 26.0);
        if !run.thinking.trim().is_empty() { thinking_box(ui, run, true); }
        activity(ui, run);
        if !run.text.is_empty() { views::markdown(ui, Id::new(("live", &run.id)), views::tail(&run.text, 2400)); }
    } else {
        if !run.thinking.trim().is_empty() { thinking_box(ui, run, false); }
        activity(ui, run);
        let body = bridge::without_title_line(run.answer());
        if body.is_empty() {
            w::text(ui, if run.status == RunStatus::Cancelled { "Stopped before it answered." } else { "No answer." }, t::ui(12.5), TEXT3);
        } else {
            let id = Id::new(("full", &run.id));
            let expanded = w::flag(ui, id);
            let shown = if expanded || body.len() <= 7000 { body.clone() } else { format!("{}\n\n…", views::cut(&body, 7000)) };
            views::markdown(ui, Id::new(("ans", &run.id)), &shown);
            if body.len() > 7000 && !expanded && w::link(ui, "Show the whole answer", t::ui_m(11.0), TEXT2).clicked() { w::set_flag(ui, id, true); }
        }
    }
    let files: Vec<_> = run.files.iter().filter(|f| f.kind != FileChangeKind::Read).collect();
    if !files.is_empty() {
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
            for f in files.iter().take(24) {
                let (sym, c) = match f.kind { FileChangeKind::Created => ("+", MINT), FileChangeKind::Deleted => ("−", EMBER), _ => ("~", WARM) };
                // Painted at its measured size so the wrapping row can break before it (a Frame never wraps and
                // would stretch the whole column).
                let gs = w::galley(ui, sym, t::mono_b(10.0), c, 0.0);
                let gp = w::galley(ui, views::cut(&f.path, 60), t::mono(9.5), TEXT2, 0.0);
                let sym_w = gs.size().x;
                let h = gs.size().y.max(gp.size().y) + 8.0;
                let (rect, r) = ui.allocate_exact_size(vec2(16.0 + sym_w + 5.0 + gp.size().x, h), egui::Sense::click());
                let p = ui.painter();
                p.rect_filled(rect, CornerRadius::same(8), if r.hovered() { RAISED2 } else { RAISED });
                p.galley(egui::pos2(rect.left() + 8.0, rect.center().y - gs.size().y / 2.0), gs, c);
                p.galley(egui::pos2(rect.left() + 8.0 + sym_w + 5.0, rect.center().y - gp.size().y / 2.0), gp, TEXT2);
                if r.hovered() { ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand); }
                if r.on_hover_text(format!("Preview {}", f.path)).clicked() { s.open_preview(std::path::Path::new(&run.workspace_path).join(&f.path)); }
            }
            if files.len() > 24 { w::text(ui, format!("+{} more", files.len() - 24), t::mono(9.0), TEXT3); }
        });
    }
    if let (Some(e), RunStatus::Failed) = (run.error.as_ref().filter(|e| !e.is_empty()), run.status) {
        egui::Frame::new().fill(RAISED2).corner_radius(CornerRadius::same(10)).inner_margin(egui::Margin::same(10)).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal_top(|ui| { w::text(ui, "⊘", t::ui_b(12.0), EMBER); w::selectable(ui, e, t::mono(10.0), EMBER); });
        });
    }
    if !run.status.is_active() {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 10.0;
            if is_last && w::quiet(ui, "Details", TEXT, true).clicked() { s.selected_run = Some(run.id.clone()); s.section = Section::Runs; }
            if run.status == RunStatus::Succeeded && w::link(ui, "Fork from this reply", t::ui(11.0), TEXT3).clicked() { s.fork_chat(run.thread(), Some(run.id.clone())); }
        });
    }
}

/// Soft yellow for the model's thinking, so it never reads like the answer.
const THINK: egui::Color32 = egui::Color32::from_rgb(0xF2, 0xD8, 0x8A);

/// The model's thinking in its own yellow box of fixed height: it scrolls inside (following the newest line while the
/// agent works) instead of pushing the conversation down. Finished turns show one line until you open it.
fn thinking_box(ui: &mut Ui, run: &Run, live: bool) {
    let id = Id::new(("think", &run.id));
    let open = live || w::flag(ui, id);
    let fill = mix(BASE, AMBER, 0.075);
    let resp = egui::Frame::new().fill(fill).corner_radius(CornerRadius::same(12)).inner_margin(egui::Margin { left: 12, right: 12, top: 9, bottom: if open { 10 } else { 9 } })
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 6.0;
            let head = ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 7.0;
                let ctx = ui.ctx().clone();
                // The bulb glows in and out while the model thinks.
                let glow = if live { 0.55 + 0.45 * ((ctx.input(|i| i.time) * 3.0).sin() as f32 * 0.5 + 0.5) } else { 1.0 };
                if live { ctx.request_repaint_after(std::time::Duration::from_millis(33)); }
                crate::icons::glyph(ui, crate::icons::Ic::Bulb, 13.0, mix(fill, AMBER, glow));
                w::text(ui, if live { "Thinking" } else { "Thought" }, t::ui_m(11.5), AMBER);
                w::text(ui, format!("{} words", run.thinking.split_whitespace().count()), t::mono(9.0), mix(fill, AMBER, 0.6));
                if !open {
                    let last = run.thinking.lines().rev().find(|l| !l.trim().is_empty()).unwrap_or("").trim();
                    let avail = ui.available_width() - 24.0;
                    ui.allocate_ui(vec2(avail.max(40.0), 16.0), |ui| { w::trunc(ui, last, t::mono(9.5), mix(fill, THINK, 0.7)); });
                }
                if !live {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let turn = crate::anim::spring(ui.ctx(), id.with("chev"), if open { 0.0 } else { -std::f32::consts::FRAC_PI_2 }, crate::anim::SMOOTH);
                        let (r, _) = ui.allocate_exact_size(vec2(14.0, 14.0), egui::Sense::hover());
                        crate::icons::paint_xf(ui.painter(), r, crate::icons::Ic::ChevronDown, AMBER, crate::icons::Xf { rot: turn, sx: 1.0, sy: 1.0 });
                    });
                }
            }).response.interact(egui::Sense::click());
            if !live {
                if head.hovered() { ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand); }
                if head.clicked() { w::set_flag(ui, id, !open); }
            }
            if open {
                // Opens to its full height with a spring; never taller than 132 px (live) / 220 px (done).
                let max_h = if live { 132.0 } else { 220.0 };
                let h = crate::anim::spring_from(ui.ctx(), id.with("h"), 0.0, max_h, crate::anim::SMOOTH).max(0.0);
                egui::ScrollArea::vertical().id_salt(id.with("scroll")).max_height(h).min_scrolled_height(h.min(max_h)).stick_to_bottom(live).auto_shrink([false, true]).show(ui, |ui| {
                    let text = if live { views::tail(&run.thinking, 6000) } else { views::cut(&run.thinking, 60_000) };
                    ui.add(egui::Label::new(egui::RichText::new(text).font(t::mono(10.5)).color(THINK)).wrap().selectable(true));
                });
            } else {
                let _ = crate::anim::spring(ui.ctx(), id.with("h"), 0.0, crate::anim::SMOOTH);
            }
        }).response;
    let _ = resp;
}

/// The shell command a tool call ran, when it is one (Bash, terminal, exec…).
fn shell_command(input: &str) -> Option<String> {
    let v: serde_json::Value = serde_json::from_str(input).ok()?;
    let c = v.get("command").or_else(|| v.get("cmd"))?;
    match c {
        serde_json::Value::String(s) => Some(s.clone()),
        serde_json::Value::Array(a) => Some(a.iter().filter_map(|x| x.as_str()).collect::<Vec<_>>().join(" ")),
        _ => None,
    }
}

/// Tool steps (RunActivity) in one box of fixed height that scrolls inside: a row per tool call with status, name and
/// summary; shell commands read as `$ command`. Click a row for its input and output, each in its own small
/// scrolling well. Finished turns fold the steps into one line until you open them.
pub fn activity(ui: &mut Ui, run: &Run) {
    if run.tool_calls.is_empty() { return; }
    let live = run.status.is_active();
    let id = Id::new(("steps", &run.id));
    let open = live || w::flag(ui, id);
    let n = run.tool_calls.len();
    let shells = run.tool_calls.iter().filter(|c| shell_command(&c.input).is_some()).count();
    let failed = run.tool_calls.iter().filter(|c| c.is_error).count();
    egui::Frame::new().fill(BASE).corner_radius(CornerRadius::same(12)).inner_margin(egui::Margin::symmetric(10, 8)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.spacing_mut().item_spacing.y = 4.0;
        let head = ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 7.0;
            crate::icons::glyph(ui, crate::icons::Ic::Terminal, 13.0, TEXT3);
            w::text(ui, format!("{n} step{}", if n == 1 { "" } else { "s" }), t::ui_m(10.5), TEXT2);
            if shells > 0 { w::text(ui, format!("{shells} command{}", if shells == 1 { "" } else { "s" }), t::mono(9.0), TEXT4); }
            if failed > 0 { w::text(ui, format!("{failed} failed"), t::mono(9.0), EMBER); }
            if !open {
                if let Some(c) = run.tool_calls.last() {
                    let avail = ui.available_width() - 24.0;
                    let last = shell_command(&c.input).map(|c| format!("$ {}", c.lines().next().unwrap_or(""))).unwrap_or_else(|| format!("{} {}", c.name, crate::bridge::tool_summary(&c.input)));
                    ui.allocate_ui(vec2(avail.max(40.0), 16.0), |ui| { w::trunc(ui, last, t::mono(9.5), TEXT4); });
                }
            }
            if !live {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let turn = crate::anim::spring(ui.ctx(), id.with("chev"), if open { 0.0 } else { -std::f32::consts::FRAC_PI_2 }, crate::anim::SMOOTH);
                    let (r, _) = ui.allocate_exact_size(vec2(14.0, 14.0), egui::Sense::hover());
                    crate::icons::paint_xf(ui.painter(), r, crate::icons::Ic::ChevronDown, TEXT3, crate::icons::Xf { rot: turn, sx: 1.0, sy: 1.0 });
                });
            }
        }).response.interact(egui::Sense::click());
        if !live {
            if head.hovered() { ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand); }
            if head.clicked() { w::set_flag(ui, id, !open); }
        }
        if !open { return; }
        let max_h = 230.0;
        let h = crate::anim::spring_from(ui.ctx(), id.with("h"), 0.0, max_h, crate::anim::SMOOTH).max(0.0);
        egui::ScrollArea::vertical().id_salt(id.with("scroll")).max_height(h).stick_to_bottom(live).auto_shrink([false, true]).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 3.0;
            for c in &run.tool_calls {
                let cid = Id::new(("tool", &run.id, &c.id));
                let row_open = w::flag(ui, cid);
                let cmd = shell_command(&c.input);
                let r = ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 7.0;
                    if c.t_end.is_none() { w::spinner(ui, 10.0); } else if c.is_error { w::text(ui, "✕", t::ui_b(10.0), EMBER); } else { w::text(ui, "✓", t::ui_b(10.0), MINT); }
                    let dur = c.t_end.map(|e| crate::bridge::fmt_ms(Some((e - c.t_start) * 1000.0))).unwrap_or_default();
                    let avail = ui.available_width() - 56.0;
                    match &cmd {
                        Some(command) => {
                            ui.allocate_ui(vec2(avail.max(40.0), 18.0), |ui| {
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = 0.0;
                                    w::text(ui, "$ ", t::mono_b(10.0), MINT);
                                    w::trunc(ui, command.lines().next().unwrap_or(""), t::mono(10.0), TEXT);
                                });
                            });
                        }
                        None => {
                            w::text(ui, &c.name, t::mono_m(10.0), TEXT);
                            ui.allocate_ui(vec2((avail - 80.0).max(40.0), 16.0), |ui| { w::trunc(ui, crate::bridge::tool_summary(&c.input), t::mono(9.5), TEXT3); });
                        }
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| { w::text(ui, dur, t::mono(9.0), TEXT4); });
                }).response.interact(egui::Sense::click());
                if r.hovered() {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                    ui.painter().rect_filled(r.rect.expand2(vec2(4.0, 1.0)), CornerRadius::same(6), egui::Color32::from_white_alpha(6));
                }
                if r.clicked() { w::set_flag(ui, cid, !row_open); }
                if row_open {
                    match &cmd {
                        Some(command) => terminal_well(ui, cid.with("cmd"), &format!("$ {command}"), 90.0, TEXT, true),
                        None => views::mono_block(ui, cid.with("in"), &c.input, 90.0),
                    }
                    if let Some(o) = &c.output {
                        if cmd.is_some() { terminal_well(ui, cid.with("out"), o, 150.0, TEXT2, false); }
                        else { views::code_view(ui, cid.with("out"), o, &views::tool_lang(&c.input), 150.0); }
                    }
                }
            }
        });
    });
}

/// A terminal-style well: near-black, monospaced, fixed height, scrolls inside.
fn terminal_well(ui: &mut Ui, id: Id, text: &str, max_h: f32, color: egui::Color32, wrap: bool) {
    egui::Frame::new().fill(mix(CANVAS, BASE, 0.4)).corner_radius(CornerRadius::same(8)).inner_margin(egui::Margin::symmetric(10, 8)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        let area = if wrap { egui::ScrollArea::vertical() } else { egui::ScrollArea::both() };
        area.id_salt(id).max_height(max_h).auto_shrink([false, true]).show(ui, |ui| {
            let shown = if text.len() > 60_000 { format!("{}\n… ({} more bytes)", views::cut(text, 60_000), text.len() - 60_000) } else { text.to_string() };
            let label = egui::Label::new(egui::RichText::new(if shown.is_empty() { "(no output)".into() } else { shown }).font(t::mono(10.0)).color(color)).selectable(true);
            ui.add(if wrap { label.wrap() } else { label.extend() });
        });
    });
}

fn needs_input_banner(ui: &mut Ui, s: &mut State, th: &ThreadInfo, q: &str, agent: &str) {
    egui::Frame::new().fill(RAISED2).corner_radius(CornerRadius::same(14)).inner_margin(egui::Margin::same(14)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal_top(|ui| {
            w::text(ui, "?", t::ui_b(15.0), AMBER);
            let avail = ui.available_width() - 110.0;
            ui.allocate_ui_with_layout(vec2(avail, 10.0), egui::Layout::top_down(egui::Align::Min), |ui| {
                ui.spacing_mut().item_spacing.y = 4.0;
                w::text(ui, format!("{agent} stopped to ask instead of guessing"), t::ui_m(12.0), TEXT);
                w::selectable(ui, q, t::ui(12.0), TEXT2);
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Min), |ui| {
                if w::primary(ui, "Answer", true).clicked() { s.open_correction(&th.id, FollowUpKind::Answer); }
            });
        });
    });
}

/// Sends what is in the reply box: as the next message, or to the agent that is working.
fn submit(s: &mut State, th: &ThreadInfo, text: &mut String, chosen: &str) {
    if text.trim().is_empty() { return; }
    let sent = if th.live { s.tell(&th.id, text, chosen) } else { let agent = s.follow_agent.get(&th.id).cloned(); s.send_follow_up(&th.id, FollowUpKind::FollowUp, text, agent) };
    if sent { text.clear(); }
}

fn follow_up_bar(ui: &mut Ui, s: &mut State, th: &ThreadInfo, last: &Run) {
    let chosen = s.follow_agent.get(&th.id).cloned().unwrap_or_else(|| last.agent.id.clone());
    let input_id = Id::new(("reply", &th.id));
    // Can the working agent read a message right now?
    let tell = th.live && s.can_tell(&th.id, &chosen);
    let mut menu = vec![];
    let card = egui::Frame::new().fill(RAISED).corner_radius(CornerRadius::same(16))
        .shadow(egui::epaint::Shadow { offset: [0, 6], blur: 18, spread: 0, color: egui::Color32::from_black_alpha(80) }).show(ui, |ui| {
        ui.set_width(ui.available_width());
        let mut text = s.follow_text.remove(&th.id).unwrap_or_default();
        egui::Frame::new().inner_margin(egui::Margin { left: 14, right: 14, top: 12, bottom: 4 }).show(ui, |ui| {
            let name = s.agent(Some(&chosen)).map(|a| a.short_name()).unwrap_or_else(|| last.agent.short_name());
            let hint = if tell { format!("Tell {name} something while it works  (/ for commands)") } else if th.live { format!("Write {name}'s next message, it goes out when this turn ends") } else { format!("Reply to {name}  (/ for commands)") };
            menu = views::slash::keys(ui, s, &mut text, input_id, Some(&th.id));
            let send = composer::chat_input(ui, input_id, &mut text, &hint, 13.5, 40.0, 180.0, false);
            composer::mention_strip(ui, s, &mut text, input_id, Some(&th.id));
            composer::mention_summary(ui, s, &text);
            if !s.composer_attachments.is_empty() { ui.add_space(4.0); composer::attachment_chips(ui, s); }
            if send { submit(s, th, &mut text, &chosen); }
        });
        egui::Frame::new().inner_margin(egui::Margin { left: 10, right: 10, top: 0, bottom: 10 }).show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                if w::icon(ui, "📎", 26.0, false).on_hover_text("Attach files to this reply (or paste or drop them here)").clicked() { s.pick_attachments(); }
                composer::skill_picker(ui, s, Id::new(("reply-skills", &th.id)), &mut text);
                compact_chip(ui, s, th, last);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let can = !text.trim().is_empty() && menu.is_empty();
                    let (label, tip) = if !th.live { ("Send", "Return sends, Shift+Return adds a new line".to_string()) }
                        else if tell { ("Tell it now", format!("{} reads this between two steps and keeps working. Return sends it.", last.agent.short_name())) }
                        else if !s.composer_attachments.is_empty() { ("Send after this", "Files go with a new message, so this waits until the turn ends.".to_string()) }
                        else if chosen != last.agent.id { ("Send after this", "The agent you picked gets this when the turn ends.".to_string()) }
                        else { ("Send after this", format!("{} takes no messages while it works, so this goes out when the turn ends.", last.agent.short_name())) };
                    if w::primary(ui, label, can).on_hover_text(tip).clicked() { submit(s, th, &mut text, &chosen); }
                    if th.live {
                        later_menu(ui, s, th, &mut text, &chosen, tell);
                        if w::quiet(ui, "Stop", EMBER, true).clicked() { s.stop_thread(&th.id); }
                    }
                    let help = if chosen == last.agent.id { "The same agent continues its own session" } else { "A different agent gets this thread's earlier turns as context" };
                    if let Some(a) = views::agent_menu(ui, s, Id::new(("reply-agent", &th.id)), Some(&chosen), "Agent") { s.follow_agent.insert(th.id.clone(), a.id); }
                    if let Some(a) = views::effort_menu(ui, s, Id::new(("reply-effort", &th.id)), Some(&chosen)) { s.follow_agent.insert(th.id.clone(), a); }
                    let _ = help;
                });
            });
        });
        if !text.is_empty() { s.follow_text.insert(th.id.clone(), text); }
    }).response;
    // A chat dragged here from the sidebar is referenced.
    if let Some(held) = card.dnd_release_payload::<views::sidebar::Held>().filter(|h| h.0 != th.id) {
        let mut text = s.follow_text.remove(&th.id).unwrap_or_default();
        s.reference_chat(&held.0, &mut text);
        s.follow_text.insert(th.id.clone(), text);
    }
    let card = card.rect;
    if !menu.is_empty() {
        let mut text = s.follow_text.remove(&th.id).unwrap_or_default();
        views::slash::show(ui, s, &menu, &mut text, input_id, Some(&th.id), card, true);
        if !text.is_empty() { s.follow_text.insert(th.id.clone(), text); }
    }
}

/// For words that should wait: this chat's next message, or a new chat that starts when this one is done.
fn later_menu(ui: &mut Ui, s: &mut State, th: &ThreadInfo, text: &mut String, chosen: &str, tell: bool) {
    let id = Id::new(("reply-later", &th.id));
    let r = w::quiet(ui, "Later", TEXT, !text.trim().is_empty()).on_hover_text("Keep this until the turn ends");
    if text.trim().is_empty() { return; }
    let mut to = None;
    egui::Popup::from_toggle_button_response(&r).id(id).width(300.0).gap(6.0).align(egui::RectAlign::TOP_END).frame(views::popup_frame())
        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
            ui.set_width(290.0);
            if tell && views::menu_row(ui, "↩", "Send here when this turn ends", false).clicked() { to = Some(true); }
            if views::menu_row(ui, "⏱", "Start a new chat when this one is done", false).clicked() { to = Some(false); }
        });
    if let Some(here) = to {
        if s.queue(&th.id, text, here, Some(chosen.to_string())) { text.clear(); }
        egui::Popup::close_id(ui.ctx(), id);
    }
}

/// T3 Code's Compact chip: shown when the next message will compact the chat first; click to keep the full history
/// for that one message.
fn compact_chip(ui: &mut Ui, s: &mut State, th: &ThreadInfo, last: &Run) {
    if th.live || !s.settings.auto_compact { return; }
    let runs: Vec<&Run> = th.runs.iter().filter_map(|i| s.runs.get(*i)).collect();
    let agent = runs.iter().rev().find(|r| !compaction::is_compaction(r)).map(|r| r.agent.clone()).unwrap_or_else(|| last.agent.clone());
    if !compaction::should_compact_thread(runs.iter().copied(), &agent, true, s.settings.compact_percent) { return; }
    let tokens = bridge::fmt_tokens(compaction::thread_tokens(runs.iter().copied()));
    let keep = s.keep_full.contains(&th.id);
    let (label, color) = if keep { (format!("Keep full history, {tokens}"), TEXT2) } else { (format!("Compact first, {tokens}"), AMBER) };
    let g = w::galley(ui, &label, t::mono_m(9.5), color, 0.0);
    let (rect, resp) = ui.allocate_exact_size(g.size() + vec2(16.0, 8.0), egui::Sense::click());
    ui.painter().rect_filled(rect, soft(rect.height(), 26.0), if resp.hovered() { LIFT } else { RAISED2 });
    ui.painter().galley(rect.center() - g.size() / 2.0, g, color);
    if resp.hovered() { ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand); }
    let tip = if keep { "Your next message goes with the whole history. Click to compact first instead." } else { "Your next message compacts the chat first (fewer tokens from now on). Click to send it with the whole history instead." };
    if resp.on_hover_text(tip).clicked() { if keep { s.keep_full.remove(&th.id); } else { s.keep_full.insert(th.id.clone()); } }
}

/// "Answer": the agent's question next to your request, and your answer.
fn correction_panel(ui: &mut Ui, s: &mut State) {
    let Some(mut c) = s.correction.clone() else { return };
    let (title, button, hint) = match c.kind {
        FollowUpKind::Answer => (format!("Answer {}", c.agent_name), "Send answer", "Your answer, in your own words"),
        _ => (format!("Tell {} what it got wrong", c.agent_name), "Send correction", "What should it have done instead?"),
    };
    let mut send = false;
    let mut cancel = false;
    egui::Frame::new().fill(RAISED).corner_radius(CornerRadius::same(16)).inner_margin(egui::Margin::same(16)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.spacing_mut().item_spacing.y = 10.0;
        ui.horizontal(|ui| {
            w::text(ui, &title, t::ui_b(13.0), TEXT);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| { if w::icon(ui, "✕", 24.0, false).clicked() { cancel = true; } });
        });
        let col = (ui.available_width() - 12.0) / 2.0;
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 12.0;
            for (label, body) in [("You asked", c.request.clone()), (if c.kind == FollowUpKind::Answer { "It asked" } else { "It said" }, c.question.clone().unwrap_or(c.model_said.clone()))] {
                ui.allocate_ui_with_layout(vec2(col, 10.0), egui::Layout::top_down(egui::Align::Min), |ui| {
                    ui.set_width(col);
                    w::label(ui, label);
                    egui::Frame::new().fill(BASE).corner_radius(CornerRadius::same(10)).inner_margin(egui::Margin::same(10)).show(ui, |ui| {
                        ui.set_width(col - 20.0);
                        egui::ScrollArea::vertical().id_salt(label).max_height(120.0).show(ui, |ui| { w::selectable(ui, views::cut(&bridge::without_title_line(&body), 6000), t::ui(11.5), TEXT2); });
                    });
                });
            }
        });
        egui::Frame::new().fill(BASE).corner_radius(CornerRadius::same(10)).inner_margin(egui::Margin::same(10)).show(ui, |ui| {
            ui.set_width(ui.available_width());
            if composer::chat_input(ui, Id::new("correction-input"), &mut c.text, hint, 13.0, 50.0, 160.0, false) { send = true; }
        });
        ui.horizontal(|ui| {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if w::primary(ui, button, !c.text.trim().is_empty()).clicked() { send = true; }
                if w::quiet(ui, "Cancel", TEXT2, true).clicked() { cancel = true; }
            });
        });
    });
    if cancel { s.correction = None; return; }
    if send && !c.text.trim().is_empty() {
        let (tid, kind, text) = (c.thread_id.clone(), c.kind, c.text.clone());
        s.correction = Some(c);
        s.send_follow_up(&tid, kind, &text, None);
        return;
    }
    s.correction = Some(c);
}
