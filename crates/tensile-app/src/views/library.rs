//! Library: skills by category (enable, disable, read), tools to install (incl. Rust Anything), the models found on
//! this Mac, and today's usage (LibraryView.swift, SkillsView.swift, AgentsView.swift, UsageView.swift).
use crate::bridge;
use crate::state::{self, Cost, LibraryTab, Source, State, TOOLS, TOOL_GROUPS};
use crate::theme::{self as t, *};
use crate::views;
use crate::widgets as w;
use eframe::egui::{self, pos2, vec2, Color32, CornerRadius, Id, Sense, Ui};
use tensile_core::skills::SkillCategory;
use tensile_core::AgentKind;

pub fn show(ui: &mut Ui, s: &mut State) {
    let n_agents = s.available_agents().count();
    let sub = format!("{} skills, {} agents and models", s.skills.len(), n_agents);
    views::page_header(ui, "Library", Some(&sub), |ui| {
        let mut idx = LibraryTab::ALL.iter().position(|t| *t == s.library_tab).unwrap_or(0);
        let names: Vec<String> = LibraryTab::ALL.iter().map(|t| t.title().to_string()).collect();
        let badges = vec![Some(s.skills.len().to_string()), None, Some(n_agents.to_string()), None];
        if w::segment(ui, &names, &mut idx, &badges) { s.library_tab = LibraryTab::ALL[idx]; }
    });
    match s.library_tab {
        LibraryTab::Skills => skills(ui, s),
        LibraryTab::Tools => tools(ui, s),
        LibraryTab::Models => models(ui, s),
        LibraryTab::Usage => usage(ui, s),
    }
}

fn skills(ui: &mut Ui, s: &mut State) {
    // Something to read from the start: the first skill in the list.
    if s.selected_skill.is_none() {
        if let Some(k) = SkillCategory::ALL.into_iter().find_map(|c| s.skills.iter().find(|k| s.skill_category(k) == c)).cloned() { s.selected_skill = Some(k.id()); s.load_skill_body(&k); }
    }
    let avail = ui.available_rect_before_wrap();
    let list_w = (avail.width() * 0.5).clamp(320.0, 560.0);
    let lr = egui::Rect::from_min_size(avail.min, vec2(list_w, avail.height()));
    let dr = egui::Rect::from_min_max(pos2(avail.min.x + list_w + 1.0, avail.min.y), avail.max);
    ui.painter().rect_filled(egui::Rect::from_min_size(pos2(lr.right(), avail.top()), vec2(1.0, avail.height())), 0.0, HAIRLINE);
    // A skill folder or .zip dropped anywhere on this tab installs it (not a chat attachment, see main.rs's
    // drop handler) — the whole panel highlights while something is being dragged over the window, so it is
    // obvious this screen is a drop target at all, not just a list.
    let hovering_files = ui.ctx().input(|i| !i.raw.hovered_files.is_empty());
    if hovering_files {
        ui.painter().rect_stroke(avail.shrink(2.0), CornerRadius::same(14), egui::Stroke::new(2.0_f32, WARM), egui::StrokeKind::Inside);
        let pp = ui.ctx().layer_painter(egui::LayerId::new(egui::Order::Foreground, Id::new("skill-drop-hint")));
        let card = egui::Rect::from_center_size(avail.center(), vec2(280.0, 70.0));
        pp.rect_filled(card, CornerRadius::same(16), LIFT);
        pp.text(card.center() - vec2(0.0, 10.0), egui::Align2::CENTER_CENTER, "Drop to add as a skill", t::ui_m(13.0), TEXT);
        pp.text(card.center() + vec2(0.0, 12.0), egui::Align2::CENTER_CENTER, "A folder with a SKILL.md, or a .zip of one", t::ui(10.5), TEXT3);
    }
    let mut l = ui.new_child(egui::UiBuilder::new().max_rect(lr.shrink2(vec2(0.0, 1.0))));
    l.set_clip_rect(lr.shrink2(vec2(0.0, 1.0)).intersect(ui.clip_rect()));
    egui::ScrollArea::vertical().id_salt("skills").auto_shrink([false, false]).show(&mut l, |ui| {
        egui::Frame::new().inner_margin(egui::Margin { left: 20, right: 14, top: 12, bottom: 20 }).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
                if cat_pill(ui, "All", s.skills.len(), s.skill_filter.is_none(), TEXT).clicked() { s.skill_filter = None; }
                for c in SkillCategory::ALL {
                    let n = s.skills.iter().filter(|k| s.skill_category(k) == c).count();
                    if n == 0 { continue; }
                    if cat_pill(ui, &state::cat_title(c), n, s.skill_filter == Some(c), category(&state::cat_raw(c))).clicked() { s.skill_filter = Some(c); }
                }
            });
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 14.0;
                if w::link(ui, "⟳ Reload skills", t::ui(10.5), TEXT3).clicked() { s.reload_skills(); }
                if w::link(ui, "+ Add skill…", t::ui(10.5), WARM).on_hover_text("Pick a folder with a SKILL.md in it (or drag one, or a .zip, onto this screen)").clicked() {
                    if let Some(dir) = rfd::FileDialog::new().set_title("Choose a skill's folder (containing SKILL.md)").pick_folder() {
                        s.install_skill_paths(vec![dir]);
                    }
                }
                if w::link(ui, "↗ Open skills folder", t::ui(10.5), TEXT3).on_hover_text(bridge::tilde(&bridge::skills_dir().to_string_lossy())).clicked() { let _ = open::that(bridge::skills_dir()); }
            });
            ui.add_space(10.0);
            let mut cats: Vec<SkillCategory> = SkillCategory::ALL.into_iter().filter(|c| s.skill_filter.is_none_or(|f| f == *c)).collect();
            cats.dedup();
            if s.skills.is_empty() { w::wrap(ui, &format!("No skills in {} yet.", bridge::tilde(&bridge::skills_dir().to_string_lossy())), t::ui(12.0), TEXT3); }
            for c in cats {
                let list: Vec<_> = s.skills.iter().filter(|k| s.skill_category(k) == c).cloned().collect();
                if list.is_empty() { continue; }
                ui.add_space(8.0);
                w::text(ui, format!("{}  {}", state::cat_title(c), list.len()), t::ui_m(11.5), category(&state::cat_raw(c)));
                ui.add_space(4.0);
                for k in list {
                    let id = k.id();
                    let enabled = !s.settings.disabled_skills.contains(&id);
                    let sel = s.selected_skill.as_deref() == Some(id.as_str());
                    // The switch shows on the row in use and wherever a skill is off.
                    let row_id = Id::new(("skill-row", &id));
                    let near = ui.data(|d| d.get_temp::<bool>(row_id)).unwrap_or(false);
                    let resp = egui::Frame::new().fill(if sel { RAISED2 } else if near { BASE } else { Color32::TRANSPARENT }).corner_radius(CornerRadius::same(10)).inner_margin(egui::Margin::symmetric(12, 9)).show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal(|ui| {
                            let avail = ui.available_width() - 44.0;
                            ui.allocate_ui_with_layout(vec2(avail, 10.0), egui::Layout::top_down(egui::Align::Min), |ui| {
                                ui.spacing_mut().item_spacing.y = 3.0;
                                ui.horizontal(|ui| {
                                    w::text(ui, &k.name, t::ui_m(12.5), if enabled { TEXT } else { TEXT4 });
                                    if k.always { w::chip(ui, "always", WARM, false); }
                                    if k.origin.raw() != "core" { w::chip(ui, k.origin.raw(), TEXT3, false); }
                                });
                                w::clamp(ui, &k.description, t::ui(11.0), if enabled { TEXT3 } else { TEXT4 }, 2);
                            });
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                let mut on = enabled;
                                if (near || sel || !enabled) && w::switch(ui, &mut on).on_hover_text(if enabled { "Enabled: agents may load it" } else { "Disabled" }).changed() { s.toggle_skill(&k); }
                            });
                        });
                    }).response.interact(Sense::click());
                    ui.data_mut(|d| d.insert_temp(row_id, resp.contains_pointer()));
                    if resp.clicked() { s.selected_skill = Some(id.clone()); s.load_skill_body(&k); }
                }
            }
        });
    });
    let mut d = ui.new_child(egui::UiBuilder::new().max_rect(dr.shrink2(vec2(0.0, 1.0))));
    egui::ScrollArea::vertical().id_salt("skill-body").auto_shrink([false, false]).show(&mut d, |ui| {
        egui::Frame::new().inner_margin(egui::Margin { left: 20, right: 20, top: 14, bottom: 20 }).show(ui, |ui| {
            ui.set_width(ui.available_width());
            let Some(k) = s.selected_skill.clone().and_then(|id| s.skills.iter().find(|k| k.id() == id).cloned()) else {
                ui.add_space(20.0);
                w::wrap(ui, "Pick a skill to read it. Agents load enabled skills when a task needs them; @skill in a message forces one.", t::ui(12.0), TEXT3);
                return;
            };
            ui.horizontal(|ui| {
                w::text(ui, &k.name, t::display(20.0), TEXT);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if w::quiet_small(ui, "Reveal", TEXT2, true).clicked() { let _ = open::that(&k.path); }
                });
            });
            ui.add_space(4.0);
            ui.horizontal_wrapped(|ui| {
                w::chip(ui, &state::cat_title(s.skill_category(&k)), category(&state::cat_raw(s.skill_category(&k))), false);
                for tg in &k.tags { w::chip(ui, tg, TEXT3, false); }
                let tok = format!("@{}", k.folder);
                if w::link(ui, &tok, t::mono(10.0), WARM).on_hover_text("Insert into the composer").clicked() {
                    s.composer = format!("{} {tok} ", s.composer.trim_end()).trim_start().to_string();
                    s.section = state::Section::Home; s.selected_thread = None; s.focus_composer = true;
                }
            });
            ui.add_space(6.0);
            w::wrap(ui, &k.description, t::ui(12.5), TEXT2);
            ui.add_space(4.0);
            w::text(ui, bridge::tilde(&k.path), t::mono(9.5), TEXT4);
            if k.files.len() > 1 { w::text(ui, format!("{} files: {}", k.files.len(), k.files.iter().take(8).cloned().collect::<Vec<_>>().join(", ")), t::mono(9.0), TEXT4); }
            ui.add_space(10.0);
            match &s.skill_body { Some((id, body)) if *id == k.id() => {
                if body.is_empty() { w::spinner(ui, 14.0); } else { views::markdown(ui, Id::new(("skill", &k.path)), body); }
            } _ => {} }
        });
    });
    ui.allocate_rect(avail, Sense::hover());
}

fn cat_pill(ui: &mut Ui, label: &str, n: usize, active: bool, color: egui::Color32) -> egui::Response {
    let text = format!("{label} {n}");
    let fg = if active { INK } else { color };
    let g = w::galley(ui, &text, t::ui_m(11.0), fg, 0.0);
    let (rect, resp) = ui.allocate_exact_size(g.size() + vec2(18.0, 9.0), Sense::click());
    ui.painter().rect_filled(rect, soft(rect.height(), 26.0), if active { ACCENT } else if resp.hovered() { LIFT } else { RAISED2 });
    ui.painter().galley(rect.center() - g.size() / 2.0, g, fg);
    if resp.hovered() { ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand); }
    resp
}

fn tools(ui: &mut Ui, s: &mut State) {
    if s.tool_installed.is_empty() && !ui.data(|d| d.get_temp::<bool>(Id::new("tools-asked")).unwrap_or(false)) {
        ui.data_mut(|d| d.insert_temp(Id::new("tools-asked"), true));
        s.refresh_tools();
    }
    egui::ScrollArea::vertical().id_salt("tools").auto_shrink([false, false]).show(ui, |ui| {
        crate::widgets::snapshot_scroll_top(ui);
        egui::Frame::new().inner_margin(egui::Margin { left: 28, right: 28, top: 14, bottom: 24 }).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.allocate_ui(vec2(ui.available_width() - 130.0, 10.0), |ui| {
                    w::wrap(ui, "Tools Tensile can drive. Installing runs the command shown, in the background. Each card says what it costs and whether its code is open.", t::ui(12.0), TEXT3);
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| { if w::quiet_small(ui, "Check again", TEXT2, true).clicked() { s.refresh_tools(); } });
            });
            ui.add_space(10.0);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                for c in [Cost::Free, Cost::FreeTier, Cost::Paid] {
                    let n = TOOLS.iter().filter(|t| t.cost == c).count();
                    w::chip(ui, &format!("{}, {n}", c.label()), cost_color(c), false);
                }
                let open = TOOLS.iter().filter(|t| matches!(t.source, Source::Open(_))).count();
                w::chip(ui, &format!("Open source, {open}"), TEXT2, false);
            });
            for group in TOOL_GROUPS {
                ui.add_space(14.0);
                w::label(ui, group);
                ui.add_space(6.0);
                for (i, tool) in TOOLS.iter().enumerate().filter(|(_, t)| t.group == group) {
                    let installed = s.tool_installed.get(tool.id).cloned();
                    let busy = s.tool_busy.contains(tool.id);
                    egui::Frame::new().fill(RAISED).corner_radius(CornerRadius::same(14)).inner_margin(egui::Margin::same(14)).show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal(|ui| {
                            w::agent_glyph(ui, tool.name, 30.0);
                            let avail = ui.available_width() - 140.0;
                            ui.allocate_ui_with_layout(vec2(avail, 10.0), egui::Layout::top_down(egui::Align::Min), |ui| {
                                ui.spacing_mut().item_spacing.y = 3.0;
                                ui.horizontal_wrapped(|ui| {
                                    w::text(ui, tool.name, t::ui_m(13.0), TEXT);
                                    let ver = s.cli_versions.get(tool.id).filter(|_| matches!(installed, Some(Some(_))));
                                    match &installed {
                                        Some(Some(p)) => {
                                            let label = ver.and_then(|v| v.installed.as_ref()).map(|v| format!("installed {v}")).unwrap_or_else(|| "installed".into());
                                            w::chip(ui, &label, MINT, false).on_hover_text(bridge::tilde(p));
                                        }
                                        Some(None) => { w::chip(ui, "not installed", TEXT3, false); }
                                        None => {}
                                    }
                                    if let Some(v) = ver.filter(|v| v.update_available()) {
                                        w::chip(ui, &format!("{} available", v.latest.as_deref().unwrap_or("")), WARM, false)
                                            .on_hover_text("A newer release is out. Newer releases bring newer models and fixes.");
                                    }
                                    w::chip(ui, tool.cost.label(), cost_color(tool.cost), false).on_hover_text(tool.price);
                                    w::chip(ui, &tool.source.label(), TEXT3, false);
                                });
                                w::wrap(ui, tool.blurb, t::ui(11.5), TEXT3);
                                w::wrap(ui, tool.price, t::ui(11.0), cost_color(tool.cost));
                                w::text(ui, format!("$ {}", state::install_line(tool)), t::mono(9.5), TEXT4);
                            });
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                let outdated = matches!(installed, Some(Some(_))) && s.cli_versions.get(tool.id).is_some_and(|v| v.update_available());
                                if busy { w::text(ui, "Working…", t::mono(10.0), WARM); w::thinking_orb(ui, 22.0, w::OrbState::Working, Some(ACCENT)); }
                                else if matches!(installed, Some(None)) { if w::primary(ui, "Install", true).clicked() { s.install_tool(i); } }
                                else if outdated { if w::primary(ui, "Update", true).clicked() { s.update_tool(i); } }
                                else if let (Some(Some(_)), Some(cmd)) = (&installed, tool.sign_in) {
                                    if w::quiet_small(ui, "Sign in", TEXT, true).on_hover_text(format!("Runs `{cmd}` in Terminal")).clicked() { open_in_terminal(cmd); }
                                }
                                if w::icon(ui, "↗", 26.0, false).on_hover_text(tool.homepage).clicked() { let _ = open::that(tool.homepage); }
                            });
                        });
                        if let Some(log) = s.tool_logs.get(tool.id).filter(|l| !l.is_empty()) {
                            let id = Id::new(("toollog", tool.id));
                            if busy || w::disclosure(ui, id, "Log", &format!("{} lines", log.len())) {
                                views::mono_block(ui, id.with("t"), &log[log.len().saturating_sub(200)..].join("\n"), 180.0);
                            }
                        }
                    });
                    ui.add_space(8.0);
                }
            }
            crate::widgets::snapshot_scroll_end(ui);
        });
    });
}

fn cost_color(c: Cost) -> Color32 { match c { Cost::Free => MINT, Cost::FreeTier => Color32::from_rgb(0x7D, 0xB8, 0xF0), Cost::Paid => AMBER } }

fn applescript_escape(s: &str) -> String { s.replace('\\', "\\\\").replace('"', "\\\"").replace(['\n', '\r'], " ") }

pub fn open_in_terminal(cmd: &str) {
    // AppleScript string: escape backslashes before quotes, so the command can't end the string early.
    let script = format!("tell application \"Terminal\" to do script \"{}\"\ntell application \"Terminal\" to activate", applescript_escape(cmd));
    let _ = std::process::Command::new("osascript").arg("-e").arg(script).spawn();
}

fn models(ui: &mut Ui, s: &mut State) {
    s.ensure_assessments();
    egui::ScrollArea::vertical().id_salt("models").auto_shrink([false, false]).show(ui, |ui| {
        egui::Frame::new().inner_margin(egui::Margin { left: 28, right: 28, top: 14, bottom: 24 }).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.allocate_ui(vec2(ui.available_width() - 110.0, 10.0), |ui| {
                    w::wrap(ui, "Everything Tensile found on this Mac: agent CLIs, local model servers, cloud APIs with a key.", t::ui(12.0), TEXT3);
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if s.discovering { w::thinking_orb(ui, 16.0, w::OrbState::Searching, Some(ACCENT)).on_hover_text("Looking for agents…"); } else if w::quiet_small(ui, "Refresh", TEXT, true).clicked() { s.refresh_agents(); }
                });
            });
            machine_line(ui, s);
            if s.agents.is_empty() {
                ui.add_space(20.0);
                w::wrap(ui, if s.discovering { "Looking for agents…" } else { "No agents found yet. Install Claude Code, Codex or Ollama in Tools, or add a cloud key in Settings." }, t::ui(12.5), TEXT3);
            }
            let default = s.settings.default_agent_id.clone();
            for kind in AgentKind::ALL {
                let list: Vec<_> = s.agents.iter().filter(|a| a.kind == kind).cloned().collect();
                if list.is_empty() { continue; }
                ui.add_space(14.0);
                let er = w::label(ui, &format!("{}, {}", kind.title(), list.iter().filter(|a| a.available).count()));
                // The snapshot driver asks for the local models to be scrolled into view once.
                if kind == AgentKind::Local && ui.data_mut(|d| d.remove_temp::<bool>(Id::new("scroll-local-models"))).unwrap_or(false) { er.scroll_to_me(Some(egui::Align::TOP)); }
                ui.add_space(6.0);
                for a in list {
                    egui::Frame::new().fill(RAISED).corner_radius(CornerRadius::same(12)).inner_margin(egui::Margin::symmetric(12, 10)).show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal(|ui| {
                            w::agent_glyph(ui, &a.family, 26.0);
                            let avail = ui.available_width() - 230.0;
                            ui.allocate_ui_with_layout(vec2(avail, 10.0), egui::Layout::top_down(egui::Align::Min), |ui| {
                                ui.spacing_mut().item_spacing.y = 2.0;
                                ui.horizontal(|ui| {
                                    w::text(ui, a.short_name(), t::ui_m(12.5), if a.available { TEXT } else { TEXT4 });
                                    if default.as_deref() == Some(a.id.as_str()) { w::chip(ui, "default", WARM, false); }
                                    if !a.available { w::chip(ui, "unavailable", AMBER, false); }
                                    if let Some(p) = &a.params { w::chip(ui, p, TEXT3, false); }
                                });
                                let mut sub = format!("{}, {}", a.family, if a.model == "default" { "default model" } else { &a.model });
                                if let Some(b) = a.size_bytes { sub.push_str(&format!(", {}", bridge::fmt_bytes(b as i64))); }
                                w::trunc(ui, sub, t::mono(9.0), TEXT3);
                                if let Some(n) = a.status_note.as_ref().or(a.detail.as_ref()) { w::wrap(ui, n, t::ui(10.5), TEXT4); }
                                if a.kind == AgentKind::Local { assessment_line(ui, s, &a.id); }
                            });
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if a.available {
                                    if w::quiet_small(ui, "Probe", TEXT2, true).on_hover_text("Send a one-line test prompt").clicked() { s.probe(&a); }
                                    if default.as_deref() != Some(a.id.as_str()) && w::quiet_small(ui, "Make default", TEXT, true).clicked() { s.settings.default_agent_id = Some(a.id.clone()); }
                                }
                            });
                        });
                    });
                    ui.add_space(6.0);
                }
            }
        });
    });
}

fn usage(ui: &mut Ui, s: &mut State) {
    s.load_usage();
    egui::ScrollArea::vertical().id_salt("usage").auto_shrink([false, false]).show(ui, |ui| {
        egui::Frame::new().inner_margin(egui::Margin { left: 28, right: 28, top: 14, bottom: 24 }).show(ui, |ui| {
            ui.set_width(ui.available_width().min(980.0));
            ui.horizontal(|ui| {
                ui.allocate_ui(vec2(ui.available_width() - 110.0, 10.0), |ui| {
                    w::wrap(ui, "Limits come from the CLIs themselves: Tensile asks Claude Code, Codex and Grok Build each time it opens, and they report again during runs. Tokens and cost are what Tensile measured, for every model.", t::ui(12.0), TEXT3);
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if s.quotas_loading { w::spinner(ui, 12.0); } else if w::quiet_small(ui, "Refresh", TEXT2, true).clicked() { s.refresh_quotas_live(); s.usage_today = None; s.usage_entries = None; }
                });
            });
            ui.add_space(14.0);
            w::label(ui, "Plan limits");
            ui.add_space(8.0);
            views::quota::cards(ui, s);
            ui.add_space(18.0);
            views::usage_chart::show(ui, s);
            ui.add_space(22.0);
            let rows = s.usage_today.clone().unwrap_or_default();
            let (runs, input, output, cost) = rows.iter().fold((0, 0, 0, 0.0), |a, r| (a.0 + r.runs, a.1 + r.input, a.2 + r.output, a.3 + r.cost_usd));
            let tw = (ui.available_width() - 30.0) / 4.0;
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 10.0;
                for (l, v) in [("Runs today", runs.to_string()), ("Tokens in", bridge::fmt_tokens(input)), ("Tokens out", bridge::fmt_tokens(output)), ("Cost", bridge::fmt_cost(Some(cost)))] {
                    ui.allocate_ui_with_layout(vec2(tw, 60.0), egui::Layout::top_down(egui::Align::Min), |ui| { ui.set_width(tw); w::metric_tile(ui, l, &v, None, TEXT); });
                }
            });
            ui.add_space(16.0);
            w::label(ui, "Usage by model, today");
            ui.add_space(6.0);
            if rows.is_empty() { w::text(ui, "No runs recorded today.", t::ui(12.0), TEXT3); return; }
            let cols = [0.44, 0.12, 0.15, 0.15, 0.14];
            let wdt = ui.available_width();
            let header = ["Model", "Runs", "In", "Out", "Cost"];
            row(ui, wdt, &cols, &header.map(String::from), true);
            w::hairline(ui);
            for r in rows { row(ui, wdt, &cols, &[r.model.clone(), r.runs.to_string(), bridge::fmt_tokens(r.input), bridge::fmt_tokens(r.output), bridge::fmt_cost(Some(r.cost_usd))], false); }
        });
    });
}

fn row(ui: &mut Ui, wdt: f32, cols: &[f32], cells: &[String], head: bool) {
    let (rect, _) = ui.allocate_exact_size(vec2(wdt, 26.0), Sense::hover());
    let mut x = rect.left();
    for (i, c) in cells.iter().enumerate() {
        let font = if head { t::ui(10.5) } else if i == 0 { t::ui(12.0) } else { t::mono(10.5) };
        ui.painter().text(pos2(x, rect.center().y), egui::Align2::LEFT_CENTER, c, font, if head { TEXT3 } else { TEXT });
        x += wdt * cols[i];
    }
}

/// "Apple M3 Max, 64 GB, 48 GB free now, ~400 GB/s" above the model list (from the advisor's MachineInfo).
fn machine_line(ui: &mut Ui, s: &State) {
    let Some((Some(m), _)) = &s.assessments else { if s.assessing { ui.add_space(6.0); w::text(ui, "Measuring this Mac…", t::mono(9.5), TEXT4); } return };
    let gb = |b: f64| format!("{:.0} GB", b / 1e9);
    let bw = crate::bridge::g("advisor::MachineInfo::bandwidth_gbs", || m.bandwidth_gbs()).map(|x| format!(", ~{x:.0} GB/s")).unwrap_or_default();
    ui.add_space(6.0);
    w::text(ui, format!("{}, {} memory, {} free now, {} for models{bw}", m.chip, gb(m.total_bytes), gb(m.available_bytes), gb(m.gpu_budget_bytes)), t::mono(9.5), TEXT3);
}

/// A local model's fit on this Mac: fits or not, expected tokens/s, and the problem when it can't be suggested.
fn assessment_line(ui: &mut Ui, s: &State, id: &str) {
    let Some((_, map)) = &s.assessments else { return };
    let Some(x) = map.get(id) else { return };
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        let (fit, c) = if !x.fits_machine { ("too big for this Mac", EMBER) } else if !x.fits_now { ("fits, memory busy now", AMBER) } else { ("fits", MINT) };
        w::chip(ui, fit, c, false);
        if x.tokens_per_second > 0.0 { w::text(ui, format!("{}{:.0} tok/s", if x.measured_speed { "" } else { "~" }, x.tokens_per_second), t::mono_m(9.5), TEXT2).on_hover_text(if x.measured_speed { "Measured from earlier runs" } else { "Estimated from size and memory bandwidth" }); }
        if x.need_bytes > 0.0 { w::text(ui, format!("needs {:.1} GB", x.need_bytes / 1e9), t::mono(9.0), TEXT3); }
        if x.code_grade { w::text(ui, "code-capable", t::mono(9.0), TEXT3); }
    });
    if let Some(p) = &x.problem { w::wrap(ui, p, t::ui(10.5), AMBER); }
}

#[cfg(test)]
mod tests {
    use super::applescript_escape;

    #[test]
    fn a_command_cant_break_out_of_the_applescript_string() {
        for cmd in [r#"gh auth login" & do shell script "touch /tmp/x"#, r#"x\" & do shell script "id"#, "a\nb", r#"\\""#] {
            let e = applescript_escape(cmd);
            // Every quote in the result is escaped by an odd run of backslashes.
            let b = e.as_bytes();
            for (i, &c) in b.iter().enumerate() {
                if c == b'"' { let run = b[..i].iter().rev().take_while(|&&x| x == b'\\').count(); assert!(run % 2 == 1, "{cmd:?} -> {e:?}"); }
            }
            assert!(!e.contains('\n') && !e.contains('\r'));
        }
        assert_eq!(applescript_escape("gh auth login"), "gh auth login");
    }
}
