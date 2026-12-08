//! One conversation: header, turns (your message, live thinking, tool steps, the answer with code blocks),
//! Needs input + Answer panel and the reply box with agent switch (ThreadsView.swift).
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
    egui::ScrollArea::vertical().id_salt(("thread", &th.id)).stick_to_bottom(true).auto_shrink([false, false]).show(&mut conv, |ui| {
        w::centered(ui, 860.0, 28.0, |ui| {
            ui.add_space(24.0);
            for (i, r) in runs.iter().enumerate() {
                turn(ui, s, r, i + 1 == runs.len());
                ui.add_space(26.0);
            }
        });
    });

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

fn header(ui: &mut Ui, s: &mut State, th: &ThreadInfo, title: &str, runs: &[Run]) {
    let last = runs.last().unwrap();
    egui::Frame::new().inner_margin(egui::Margin { left: 28, right: 28, top: 22, bottom: 14 }).show(ui, |ui| {
        ui.horizontal(|ui| {
            let lw = (ui.available_width() - 300.0).max(220.0);
            ui.allocate_ui_with_layout(vec2(lw, 10.0), egui::Layout::top_down(egui::Align::Min), |ui| {
                ui.set_width(lw);
                ui.spacing_mut().item_spacing.y = 6.0;
                w::trunc(ui, title, t::display(20.0), TEXT);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    w::chip(ui, &bridge::model_label(last), agent_color(&last.agent.family), false);
                    w::chip(ui, last.permission.title(), TEXT3, false);
                    let tokens: i64 = runs.iter().map(|r| r.usage.total()).sum();
                    if tokens > 0 { w::text(ui, format!("{} tokens", bridge::fmt_tokens(tokens)), t::mono(9.0), TEXT3); }
                    let cost: f64 = runs.iter().filter_map(|r| r.cost_usd).sum();
                    if cost > 0.0 { w::text(ui, bridge::fmt_cost(Some(cost)), t::mono(9.0), TEXT3); }
                    // How much context the next message carries, against the point where it compacts.
                    let prev = runs.iter().rev().find(|r| !compaction::is_compaction(r)).unwrap_or(last);
                    let ctx_tokens = compaction::thread_tokens(runs.iter());
                    let limit = compaction::threshold(&prev.agent, s.settings.compact_percent, ctx_tokens);
                    let c = if ctx_tokens >= limit { AMBER } else { TEXT3 };
                    w::text(ui, format!("{} context", bridge::fmt_tokens(ctx_tokens)), t::mono(9.0), c)
                        .on_hover_text(format!("The next message carries about {} tokens of conversation. {} at {} ({}% of {}'s window, at most {}).",
                            bridge::fmt_tokens(ctx_tokens), if s.settings.auto_compact { "Tensile compacts it first" } else { "Automatic compaction is off; it would compact" },
                            bridge::fmt_tokens(limit), s.settings.compact_percent, prev.agent.short_name(), bridge::fmt_tokens(compaction::MAX_BEFORE_COMPACT)));
                });
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if w::icon(ui, "≋", 30.0, false).on_hover_text("Everything the last turn did: tools, requests, tokens, raw output").clicked() {
                    s.selected_run = Some(last.id.clone());
                    s.section = Section::Runs;
                }
                if th.live && w::quiet(ui, "Stop", EMBER, true).clicked() { s.stop_thread(&th.id); }
                let compactable = !th.live && runs.iter().rposition(|r| compaction::is_compaction(r) && r.status == RunStatus::Succeeded).map(|i| i + 1 < runs.len()).unwrap_or(true);
                if w::quiet_small(ui, "Compact", TEXT2, compactable).on_hover_text("Replace this chat's history with a summary so later messages use far fewer tokens (or type /compact)").clicked() {
                    s.compact_thread(&th.id, None);
                }
                home::dev_server_control(ui, s);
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
            match before { Some(b) => format!("Context compacted · {} → {} tokens", bridge::fmt_tokens(b), bridge::fmt_tokens(compaction::context_tokens(run))), None => "Context compacted".into() }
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
        if w::disclosure(ui, id, "Summary the agent continues from", &format!("{} · {}", run.agent.short_name(), if compaction::is_native(run) { "Claude Code /compact" } else { "written summary" })) {
            egui::Frame::new().fill(BASE).corner_radius(CornerRadius::same(10)).inner_margin(egui::Margin::same(12)).show(ui, |ui| {
                ui.set_width(ui.available_width());
                views::markdown(ui, id.with("md"), views::cut(&summary, 12_000));
            });
        }
    }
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
        let max_w = 620.0f32.min(ui.available_width());
        let g = ui.fonts_mut(|f| { let mut j = w::job(&run.prompt, t::ui(13.0), TEXT, 0.0); j.wrap.max_width = max_w - 28.0; f.layout_job(j) });
        let wdt = g.size().x + 28.0;
        ui.allocate_ui_with_layout(vec2(wdt, g.size().y + 22.0), egui::Layout::top_down(egui::Align::Min), |ui| {
            egui::Frame::new().fill(RAISED2).corner_radius(CornerRadius::same(12)).inner_margin(egui::Margin::symmetric(14, 11)).show(ui, |ui| {
                ui.set_max_width(max_w - 28.0);
                ui.add(egui::Label::new(egui::RichText::new(&run.prompt).font(t::ui(13.0)).color(TEXT)).wrap().selectable(true));
            });
        });
        if let Some(atts) = run.attachments.as_ref().filter(|a| !a.is_empty()) {
            ui.horizontal_wrapped(|ui| { for a in atts { w::chip(ui, &a.name, TEXT3, false); } });
        }
    });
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
        if !run.thinking.is_empty() && run.text.is_empty() {
            egui::Frame::new().fill(BASE).corner_radius(CornerRadius::same(10)).inner_margin(egui::Margin::same(10)).show(ui, |ui| {
                ui.set_width(ui.available_width());
                w::eyebrow_c(ui, "Thinking", TEXT3);
                w::wrap(ui, views::tail(&run.thinking, 900), t::mono(10.0), TEXT3);
            });
        }
        activity(ui, run);
        if !run.text.is_empty() { views::markdown(ui, Id::new(("live", &run.id)), views::tail(&run.text, 2400)); }
    } else {
        activity(ui, run);
        if !run.thinking.trim().is_empty() {
            let id = Id::new(("think", &run.id));
            if w::disclosure(ui, id, "Thinking", &format!("{} chars", run.thinking.len())) {
                egui::Frame::new().fill(BASE).corner_radius(CornerRadius::same(10)).inner_margin(egui::Margin::same(10)).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    w::selectable(ui, &run.thinking, t::mono(10.0), TEXT3);
                });
            }
        }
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
    if is_last && !run.status.is_active() {
        if w::quiet(ui, "Details", TEXT, true).clicked() { s.selected_run = Some(run.id.clone()); s.section = Section::Runs; }
    }
}

/// Tool steps (RunActivity): a row per tool call with status, name, summary and timing; click to see the output.
pub fn activity(ui: &mut Ui, run: &Run) {
    if run.tool_calls.is_empty() { return; }
    let id = Id::new(("steps", &run.id));
    let open_all = run.status.is_active() || run.tool_calls.len() <= 6;
    let show_all = open_all || w::flag(ui, id);
    egui::Frame::new().fill(BASE).corner_radius(CornerRadius::same(10)).inner_margin(egui::Margin::symmetric(10, 8)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.spacing_mut().item_spacing.y = 4.0;
        let calls: Vec<_> = if show_all { run.tool_calls.iter().collect() } else { run.tool_calls.iter().rev().take(4).collect::<Vec<_>>().into_iter().rev().collect() };
        if !show_all && w::link(ui, &format!("› {} earlier steps", run.tool_calls.len() - calls.len()), t::ui(10.5), TEXT3).clicked() { w::set_flag(ui, id, true); }
        for c in calls {
            let cid = Id::new(("tool", &run.id, &c.id));
            let open = w::flag(ui, cid);
            let r = ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 7.0;
                if c.t_end.is_none() { w::spinner(ui, 10.0); } else if c.is_error { w::text(ui, "✕", t::ui_b(10.0), EMBER); } else { w::text(ui, "✓", t::ui_b(10.0), MINT); }
                w::text(ui, &c.name, t::mono_m(10.0), TEXT);
                let dur = c.t_end.map(|e| bridge::fmt_ms(Some((e - c.t_start) * 1000.0))).unwrap_or_default();
                let avail = ui.available_width() - 60.0;
                ui.allocate_ui(vec2(avail.max(40.0), 16.0), |ui| { w::trunc(ui, bridge::tool_summary(&c.input), t::mono(9.5), TEXT3); });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| { w::text(ui, dur, t::mono(9.0), TEXT4); });
            }).response.interact(egui::Sense::click());
            if r.hovered() { ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand); }
            if r.clicked() { w::set_flag(ui, cid, !open); }
            if open {
                views::mono_block(ui, cid.with("in"), &c.input, 160.0);
                if let Some(o) = &c.output { views::code_view(ui, cid.with("out"), o, &views::tool_lang(&c.input), 220.0); }
            }
        }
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

fn follow_up_bar(ui: &mut Ui, s: &mut State, th: &ThreadInfo, last: &Run) {
    let chosen = s.follow_agent.get(&th.id).cloned().unwrap_or_else(|| last.agent.id.clone());
    let input_id = Id::new(("reply", &th.id));
    egui::Frame::new().fill(RAISED).corner_radius(CornerRadius::same(16))
        .shadow(egui::epaint::Shadow { offset: [0, 6], blur: 18, spread: 0, color: egui::Color32::from_black_alpha(80) }).show(ui, |ui| {
        ui.set_width(ui.available_width());
        let mut text = s.follow_text.remove(&th.id).unwrap_or_default();
        egui::Frame::new().inner_margin(egui::Margin { left: 14, right: 14, top: 12, bottom: 4 }).show(ui, |ui| {
            let name = s.agent(Some(&chosen)).map(|a| a.short_name()).unwrap_or_else(|| last.agent.short_name());
            let hint = if th.live { format!("{} is working. You can type your next message now.", last.agent.short_name()) } else { format!("Reply to {name}") };
            let send = composer::chat_input(ui, input_id, &mut text, &hint, 13.5, 40.0, 180.0, false);
            composer::mention_strip(ui, s, &mut text, input_id);
            composer::mention_summary(ui, s, &text);
            if !s.composer_attachments.is_empty() { ui.add_space(4.0); composer::attachment_chips(ui, s); }
            if send && !th.live && !text.trim().is_empty() {
                let agent = s.follow_agent.get(&th.id).cloned();
                if s.send_follow_up(&th.id, FollowUpKind::FollowUp, &text, agent) { text.clear(); }
            }
        });
        egui::Frame::new().inner_margin(egui::Margin { left: 10, right: 10, top: 0, bottom: 10 }).show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                if w::icon(ui, "⎘", 26.0, false).on_hover_text("Attach files to this reply (or paste or drop them here)").clicked() { s.pick_attachments(); }
                composer::skill_picker(ui, s, Id::new(("reply-skills", &th.id)), &mut text);
                compact_chip(ui, s, th, last);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let can = !th.live && !text.trim().is_empty();
                    if w::primary(ui, "Send", can).on_hover_text("Return sends, Shift+Return adds a new line").clicked() {
                        let agent = s.follow_agent.get(&th.id).cloned();
                        if s.send_follow_up(&th.id, FollowUpKind::FollowUp, &text, agent) { text.clear(); }
                    }
                    if th.live && w::quiet(ui, "Stop", EMBER, true).clicked() { s.stop_thread(&th.id); }
                    let help = if chosen == last.agent.id { "The same agent continues its own session" } else { "A different agent gets this thread's earlier turns as context" };
                    if let Some(a) = views::agent_menu(ui, s, Id::new(("reply-agent", &th.id)), Some(&chosen), "Agent") { s.follow_agent.insert(th.id.clone(), a.id); }
                    let _ = help;
                });
            });
        });
        if !text.is_empty() { s.follow_text.insert(th.id.clone(), text); }
    });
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
    let (label, color) = if keep { (format!("Keep full history · {tokens}"), TEXT2) } else { (format!("Compact first · {tokens}"), AMBER) };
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
    egui::Frame::new().fill(RAISED).corner_radius(CornerRadius::same(16)).inner_margin(egui::Margin::same(16))
        .stroke(egui::Stroke::new(1.0_f32, alpha(AMBER, 0.4))).show(ui, |ui| {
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
                    w::eyebrow(ui, label);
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
