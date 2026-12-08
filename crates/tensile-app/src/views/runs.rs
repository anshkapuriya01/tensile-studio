//! Runs: every recorded run with a detail pane: overview, output, thinking, timeline (events), requests, tools,
//! files with diffs, prompts, environment and raw lines (RunsView.swift).
use crate::bridge;
use crate::state::{RunTab, Section, State};
use crate::theme::{self as t, *};
use crate::views;
use crate::widgets as w;
use eframe::egui::{self, pos2, vec2, Align2, CornerRadius, Id, Sense, Ui};
use tensile_core::{FileChangeKind, Run, RunKind, RunStatus};

const FILTERS: [&str; 4] = ["All", "Live", "Failed", "Probes"];

pub fn show(ui: &mut Ui, s: &mut State) {
    if s.workspace.is_none() && s.runs.is_empty() { views::no_project(ui, s, "Runs"); return; }
    let total = s.runs.len();
    let tokens: i64 = s.runs.iter().map(|r| r.usage.total()).sum();
    let cost: f64 = s.runs.iter().filter_map(|r| r.cost_usd).sum();
    views::page_header(ui, "Observability", "Runs", Some(&format!("{total} run{} · {} tokens · {}", if total == 1 { "" } else { "s" }, bridge::fmt_tokens(tokens), bridge::fmt_cost(Some(cost)))), |ui| {
        let badges: Vec<Option<String>> = vec![Some(total.to_string()), Some(s.live_runs().to_string()), Some(s.runs.iter().filter(|r| r.status == RunStatus::Failed).count().to_string()), None];
        w::segment(ui, &FILTERS.iter().map(|x| x.to_string()).collect::<Vec<_>>(), &mut s.runs_filter, &badges);
    });
    let filtered: Vec<usize> = s.runs.iter().enumerate().filter(|(_, r)| match s.runs_filter {
        1 => r.status.is_active(), 2 => r.status == RunStatus::Failed, 3 => r.kind == RunKind::Probe, _ => true,
    }).map(|(i, _)| i).collect();
    if s.selected_run.as_ref().is_none_or(|id| !s.runs.iter().any(|r| &r.id == id)) { s.selected_run = filtered.first().map(|i| s.runs[*i].id.clone()); }

    let avail = ui.available_rect_before_wrap();
    let list_w = 290.0f32.min(avail.width() * 0.36);
    let list_rect = egui::Rect::from_min_size(avail.min, vec2(list_w, avail.height()));
    let detail_rect = egui::Rect::from_min_max(pos2(avail.min.x + list_w + 1.0, avail.min.y), avail.max);
    ui.painter().rect_filled(egui::Rect::from_min_size(pos2(list_rect.right(), avail.top()), vec2(1.0, avail.height())), 0.0, HAIRLINE);
    ui.painter().rect_filled(egui::Rect::from_min_size(avail.min, vec2(avail.width(), 1.0)), 0.0, HAIRLINE);

    let mut list_ui = ui.new_child(egui::UiBuilder::new().max_rect(list_rect.shrink2(vec2(0.0, 1.0))));
    egui::ScrollArea::vertical().id_salt("runs-list").auto_shrink([false, false]).show(&mut list_ui, |ui| {
        egui::Frame::new().inner_margin(egui::Margin::same(8)).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            if filtered.is_empty() { ui.add_space(10.0); w::text(ui, "  No runs here yet.", t::ui(12.0), TEXT3); }
            for i in filtered {
                let Some(r) = s.runs.get(i) else { continue };
                let sel = s.selected_run.as_deref() == Some(r.id.as_str());
                if run_row(ui, r, sel).clicked() { s.selected_run = Some(r.id.clone()); }
            }
        });
    });
    let mut d_ui = ui.new_child(egui::UiBuilder::new().max_rect(detail_rect.shrink2(vec2(0.0, 1.0))));
    if let Some(run) = s.selected_run.clone().and_then(|id| s.runs.iter().find(|r| r.id == id).cloned()) { detail(&mut d_ui, s, &run); }
    else { d_ui.add_space(40.0); d_ui.vertical_centered(|ui| { w::thinking_orb(ui, 64.0, w::OrbState::Breathing, None); ui.add_space(8.0); w::text(ui, "Pick a run.", t::ui(12.5), TEXT3); }); }
    ui.allocate_rect(avail, Sense::hover());
}

fn run_row(ui: &mut Ui, r: &Run, sel: bool) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 52.0), Sense::click());
    let p = ui.painter();
    if sel { p.rect_filled(rect, soft(52.0, 10.0), RAISED2); } else if resp.hovered() { p.rect_filled(rect, soft(52.0, 10.0), RAISED); }
    let sc = status(r.status);
    if r.status.is_active() {
        let state = crate::bridge::g("orbs::OrbState::for_run", || w::OrbState::for_run(r)).unwrap_or(w::OrbState::Breathing);
        w::paint_orb(ui, egui::Rect::from_center_size(pos2(rect.left() + 14.0, rect.top() + 15.0), vec2(18.0, 18.0)), state, Some(agent_color(&r.agent.family)));
    } else { p.circle_filled(pos2(rect.left() + 14.0, rect.top() + 15.0), 3.5, sc); }
    let x = rect.left() + 26.0;
    let mut j = w::job(&r.title, t::ui_m(12.0), TEXT, 0.0);
    j.wrap.max_width = rect.right() - x - 10.0;
    j.wrap.max_rows = 1;
    j.wrap.overflow_character = Some('…');
    let g = ui.fonts_mut(|f| f.layout_job(j));
    let p = ui.painter();
    p.galley(pos2(x, rect.top() + 8.0), g, TEXT);
    p.text(pos2(x, rect.top() + 26.0), Align2::LEFT_TOP, bridge::model_label(r), t::mono(8.5), agent_color(&r.agent.family));
    let meta = format!("{} · {} · {}", r.status.title(), bridge::fmt_ms(if r.status.is_active() { Some(bridge::elapsed_ms(r.started_at)) } else { r.duration_ms }), bridge::fmt_relative(r.started_at));
    p.text(pos2(x, rect.top() + 38.0), Align2::LEFT_TOP, meta, t::mono(8.5), TEXT4);
    if r.kind == RunKind::Probe { p.text(pos2(rect.right() - 8.0, rect.top() + 9.0), Align2::RIGHT_TOP, "PROBE", t::ui(8.5), TEXT3); }
    if resp.hovered() { ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand); }
    resp
}

fn detail(ui: &mut Ui, s: &mut State, r: &Run) {
    egui::Frame::new().inner_margin(egui::Margin { left: 22, right: 22, top: 14, bottom: 8 }).show(ui, |ui| {
        ui.horizontal(|ui| {
            let lw = (ui.available_width() - 210.0).max(200.0);
            ui.allocate_ui_with_layout(vec2(lw, 10.0), egui::Layout::top_down(egui::Align::Min), |ui| {
                ui.set_width(lw);
                ui.spacing_mut().item_spacing.y = 5.0;
                if r.status.is_active() { w::activity_orb(ui, r, 40.0); }
                w::trunc(ui, &r.title, t::display(19.0), TEXT);
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = vec2(8.0, 6.0);
                    w::chip(ui, r.status.title(), status(r.status), false);
                    w::chip(ui, &bridge::model_label(r), agent_color(&r.agent.family), false);
                    w::chip(ui, r.permission.title(), TEXT3, false);
                });
                w::text(ui, &r.id, t::mono(9.0), TEXT4);
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if r.status.is_active() {
                    if w::quiet(ui, "Stop", EMBER, true).clicked() { s.cancel_run(&r.id); }
                } else if w::icon(ui, "🗑", 28.0, false).on_hover_text("Delete this run").clicked() { s.delete_run(&r.id); }
                if r.kind == RunKind::Task && w::quiet(ui, "Open chat", TEXT, true).clicked() { s.selected_thread = Some(r.thread().to_string()); s.section = Section::Home; }
                if w::icon(ui, "⊡", 28.0, false).on_hover_text("Copy the run as JSON").clicked() {
                    ui.ctx().copy_text(serde_json::to_string_pretty(r).unwrap_or_default());
                }
            });
        });
        ui.add_space(10.0);
        let names: Vec<String> = RunTab::ALL.iter().map(|t| t.title().to_string()).collect();
        let badges: Vec<Option<String>> = RunTab::ALL.iter().map(|t| match t {
            RunTab::Timeline => Some(r.events.len().to_string()), RunTab::Requests => Some(r.api_calls.len().to_string()), RunTab::Tools => Some(r.tool_calls.len().to_string()),
            RunTab::Files => Some(r.files.iter().filter(|f| f.kind != FileChangeKind::Read).count().to_string()), RunTab::Raw => Some(r.raw_lines.len().to_string()), _ => None,
        }).collect();
        // Tabs wrap onto a second line in narrow windows instead of scrolling out of sight.
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(4.0, 4.0);
            for (i, tab) in RunTab::ALL.iter().enumerate() {
                let active = *tab == s.run_tab;
                let label = match &badges[i] { Some(b) => format!("{}  {b}", names[i].to_uppercase()), None => names[i].to_uppercase() };
                let fg = if active { INK } else { TEXT3 };
                let g = w::galley(ui, &label, if active { t::ui_b(11.0) } else { t::ui_m(11.0) }, fg, 0.6);
                let (rect, resp) = ui.allocate_exact_size(g.size() + vec2(18.0, 10.0), Sense::click());
                ui.painter().rect_filled(rect, soft(rect.height(), 26.0), if active { ACCENT } else if resp.hovered() { RAISED2 } else { BASE });
                ui.painter().galley(rect.center() - g.size() / 2.0, g, fg);
                if resp.hovered() { ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand); }
                if resp.clicked() { s.run_tab = *tab; }
            }
        });
    });
    egui::ScrollArea::vertical().id_salt(("run-detail", &r.id, s.run_tab as u8)).auto_shrink([false, false]).show(ui, |ui| {
        egui::Frame::new().inner_margin(egui::Margin { left: 22, right: 22, top: 6, bottom: 24 }).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 8.0;
            let id = Id::new(("rd", &r.id));
            match s.run_tab {
                RunTab::Overview => overview(ui, r),
                RunTab::Output => {
                    let body = r.answer();
                    if body.trim().is_empty() { w::text(ui, "No output yet.", t::ui(12.0), TEXT3); } else { views::markdown(ui, id.with("out"), body); }
                    if let Some(e) = &r.error { w::eyebrow_c(ui, "Error", EMBER); w::selectable(ui, e, t::mono(10.5), EMBER); }
                }
                RunTab::Thinking => { if r.thinking.trim().is_empty() { w::text(ui, "This run reported no thinking.", t::ui(12.0), TEXT3); } else { views::mono_block(ui, id.with("th"), &r.thinking, 2000.0); } }
                RunTab::Timeline => {
                    if r.events.is_empty() { w::text(ui, "No events.", t::ui(12.0), TEXT3); }
                    for e in &r.events {
                        let c = match e.kind.as_str() { "error" => EMBER, "tool" => SKY, "file" => MINT, "request" => WARM, "stderr" => AMBER, _ => TEXT3 };
                        ui.horizontal_top(|ui| {
                            let (rr, _) = ui.allocate_exact_size(vec2(60.0, 16.0), Sense::hover());
                            ui.painter().text(rr.left_center(), Align2::LEFT_CENTER, format!("{:>7.2}s", e.t), t::mono(9.5), TEXT4);
                            let (rr, _) = ui.allocate_exact_size(vec2(56.0, 16.0), Sense::hover());
                            ui.painter().text(rr.left_center(), Align2::LEFT_CENTER, e.kind.to_uppercase(), t::ui(8.5), c);
                            ui.vertical(|ui| {
                                ui.spacing_mut().item_spacing.y = 2.0;
                                w::selectable(ui, &e.title, t::ui_m(11.5), TEXT);
                                if let Some(b) = &e.body { w::selectable(ui, views::cut(b, 4000), t::mono(10.0), TEXT3); }
                            });
                        });
                    }
                }
                RunTab::Requests => {
                    if r.api_calls.is_empty() { w::text(ui, "No API requests recorded (CLI agents report what they can).", t::ui(12.0), TEXT3); }
                    for c in &r.api_calls {
                        card(ui, |ui| {
                            ui.horizontal(|ui| {
                                w::text(ui, &c.label, t::ui_m(12.0), TEXT);
                                if c.inferred { w::chip(ui, "inferred", TEXT3, false); }
                                if let Some(st) = c.status { w::chip(ui, &st.to_string(), if st < 400 { MINT } else { EMBER }, false); }
                            });
                            views::kv(ui, "Endpoint", &format!("{} {}", c.method, c.url));
                            if let Some(m) = &c.model { views::kv(ui, "Model", m); }
                            views::kv(ui, "First byte", &bridge::fmt_ms(c.t_first_byte.map(|x| (x - c.t_start) * 1000.0)));
                            views::kv(ui, "First token", &bridge::fmt_ms(c.t_first_token.map(|x| (x - c.t_start) * 1000.0)));
                            views::kv(ui, "Duration", &bridge::fmt_ms(c.t_end.map(|x| (x - c.t_start) * 1000.0)));
                            if let Some(u) = &c.usage { views::kv(ui, "Tokens", &format!("in {} · out {} · cache {}", bridge::fmt_tokens(u.input), bridge::fmt_tokens(u.output), bridge::fmt_tokens(u.cache_read))); }
                            if let Some(sr) = &c.stop_reason { views::kv(ui, "Stop reason", sr); }
                            if let Some(e) = &c.error { views::kv(ui, "Error", e); }
                        });
                    }
                }
                RunTab::Tools => {
                    if r.tool_calls.is_empty() { w::text(ui, "No tool calls.", t::ui(12.0), TEXT3); }
                    for c in &r.tool_calls {
                        card(ui, |ui| {
                            ui.horizontal(|ui| {
                                w::text(ui, if c.t_end.is_none() { "…" } else if c.is_error { "✕" } else { "✓" }, t::ui_b(11.0), if c.is_error { EMBER } else { MINT });
                                w::text(ui, &c.name, t::mono_m(11.0), TEXT);
                                w::chip(ui, &c.kind, TEXT3, false);
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    w::text(ui, format!("at {:.1}s · {}", c.t_start, bridge::fmt_ms(c.t_end.map(|e| (e - c.t_start) * 1000.0))), t::mono(9.0), TEXT4);
                                });
                            });
                            w::wrap(ui, bridge::tool_summary(&c.input), t::mono(10.0), TEXT2);
                            let cid = Id::new(("rtool", &r.id, &c.id));
                            if w::disclosure(ui, cid, "Input and output", "") {
                                views::mono_block(ui, cid.with("i"), &c.input, 240.0);
                                if let Some(o) = &c.output { views::code_view(ui, cid.with("o"), o, &views::tool_lang(&c.input), 320.0); }
                            }
                        });
                    }
                }
                RunTab::Files => {
                    let files: Vec<_> = r.files.iter().collect();
                    if files.is_empty() { w::text(ui, "No files touched.", t::ui(12.0), TEXT3); }
                    for f in files {
                        card(ui, |ui| {
                            ui.horizontal(|ui| {
                                let (sym, c) = match f.kind { FileChangeKind::Created => ("+", MINT), FileChangeKind::Deleted => ("−", EMBER), FileChangeKind::Read => ("r", TEXT3), _ => ("~", WARM) };
                                w::text(ui, sym, t::mono_b(11.0), c);
                                if w::link(ui, &f.path, t::mono(10.5), TEXT).on_hover_text("Preview").clicked() { s.open_preview(std::path::Path::new(&r.workspace_path).join(&f.path)); }
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    w::text(ui, &f.source, t::mono(9.0), TEXT4);
                                    if let (Some(a), Some(b)) = (f.bytes_before, f.bytes_after) { w::text(ui, format!("{} → {}", bridge::fmt_bytes(a), bridge::fmt_bytes(b)), t::mono(9.0), TEXT3); }
                                    else if let Some(b) = f.bytes_after { w::text(ui, bridge::fmt_bytes(b), t::mono(9.0), TEXT3); }
                                });
                            });
                            if let Some(d) = &f.diff { let did = Id::new(("rdiff", &r.id, &f.path)); if w::disclosure(ui, did, "Diff", &format!("{} lines", d.lines().count())) { views::diff_view(ui, did.with("v"), d, 420.0); } }
                        });
                    }
                }
                RunTab::Prompt => {
                    w::eyebrow(ui, "Your message");
                    views::mono_block(ui, id.with("p"), &r.prompt, 200.0);
                    if let Some(sys) = &r.system_prompt { w::eyebrow(ui, &format!("System prompt · {} chars", sys.len())); views::mono_block(ui, id.with("sys"), sys, 420.0); }
                    w::eyebrow(ui, &format!("Full prompt sent · {} chars", r.full_prompt.len()));
                    views::mono_block(ui, id.with("full"), &r.full_prompt, 520.0);
                    if !r.skills_used.is_empty() { w::eyebrow(ui, "Skills used"); ui.horizontal_wrapped(|ui| { for k in &r.skills_used { w::chip(ui, k, TEXT2, false); } }); }
                }
                RunTab::Environment => {
                    views::kv(ui, "Agent id", &r.agent.id);
                    views::kv(ui, "Backend", &format!("{:?}", r.agent.backend));
                    views::kv(ui, "Workspace", &bridge::tilde(&r.workspace_path));
                    if let Some(c) = &r.command { views::kv(ui, "Command", c); }
                    if let Some(c) = r.exit_code { views::kv(ui, "Exit code", &c.to_string()); }
                    if let Some(sr) = &r.stop_reason { views::kv(ui, "Stop reason", sr); }
                    for (k, v) in &r.environment { views::kv(ui, k, v); }
                }
                RunTab::Raw => {
                    let streams = ["All", "stdout", "stderr", "sse", "ndjson"];
                    w::segment(ui, &streams.iter().map(|x| x.to_string()).collect::<Vec<_>>(), &mut s.raw_filter, &[]);
                    let want = streams[s.raw_filter.min(4)];
                    let text: String = r.raw_lines.iter().filter(|l| want == "All" || l.stream == want).map(|l| format!("{:>8.2} {:<6} {}", l.t, l.stream, l.text)).collect::<Vec<_>>().join("\n");
                    if r.raw_truncated { w::text(ui, "Raw output was truncated.", t::ui(11.0), AMBER); }
                    views::mono_block(ui, id.with(("raw", s.raw_filter)), &text, 2000.0);
                }
            }
        });
    });
}

fn overview(ui: &mut Ui, r: &Run) {
    let tiles: Vec<(&str, String, Option<&str>, egui::Color32)> = vec![
        ("Duration", bridge::fmt_ms(if r.status.is_active() { Some(bridge::elapsed_ms(r.started_at)) } else { r.duration_ms }), None, TEXT),
        ("First token", bridge::fmt_ms(r.first_token_ms), None, TEXT),
        ("Tokens in", bridge::fmt_tokens(r.usage.prompt_total()), None, TEXT),
        ("Tokens out", bridge::fmt_tokens(r.usage.output), if r.usage.estimated { Some("est.") } else { None }, TEXT),
        ("Speed", r.tokens_per_second().map(|v| format!("{v:.0}")).unwrap_or_else(|| "–".into()), Some("tok/s"), TEXT),
        ("Cost", bridge::fmt_cost(r.cost_usd), None, TEXT),
        ("Tools", r.tool_calls.len().to_string(), None, TEXT),
        ("Files", r.files.iter().filter(|f| f.kind != FileChangeKind::Read).count().to_string(), None, TEXT),
    ];
    let cols = if ui.available_width() > 760.0 { 4 } else { 2 };
    let tw = (ui.available_width() - (cols as f32 - 1.0) * 10.0) / cols as f32;
    for row in tiles.chunks(cols) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 10.0;
            for (l, v, u, c) in row {
                ui.allocate_ui_with_layout(vec2(tw, 60.0), egui::Layout::top_down(egui::Align::Min), |ui| { ui.set_width(tw); w::metric_tile(ui, l, v, *u, *c); });
            }
        });
    }
    ui.add_space(6.0);
    card(ui, |ui| {
        views::kv(ui, "Started", &r.started_at.with_timezone(&chrono::Local).format("%Y-%m-%d %H:%M:%S").to_string());
        if let Some(e) = r.ended_at { views::kv(ui, "Ended", &e.with_timezone(&chrono::Local).format("%Y-%m-%d %H:%M:%S").to_string()); }
        views::kv(ui, "Kind", &format!("{:?}", r.kind));
        views::kv(ui, "Thread", r.thread());
        if let Some(f) = r.follow_up { views::kv(ui, "Turn", &format!("{f:?}")); }
        views::kv(ui, "Thinking", &bridge::fmt_ms(r.thinking_ms));
        views::kv(ui, "Cache read", &bridge::fmt_tokens(r.usage.cache_read));
        if let Some(src) = &r.cost_source { views::kv(ui, "Cost source", src); }
        if let Some(e) = &r.error { views::kv(ui, "Error", e); }
    });
    w::eyebrow(ui, "Prompt");
    w::selectable(ui, views::cut(&r.prompt, 3000), t::ui(12.5), TEXT2);
}

fn card(ui: &mut Ui, add: impl FnOnce(&mut Ui)) {
    egui::Frame::new().fill(RAISED).corner_radius(CornerRadius::same(12)).inner_margin(egui::Margin::same(12)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.spacing_mut().item_spacing.y = 6.0;
        add(ui);
    });
}
