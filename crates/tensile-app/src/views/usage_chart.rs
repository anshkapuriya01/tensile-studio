//! Library > Usage: the activity chart. Stacked bars per agent family for tokens, cost or runs, by hour (last 24),
//! day (last 30) or month (last 12), from the usage ledger. Bars grow in as a wave when the range or measure changes;
//! hovering a bar shows its numbers.
use crate::bridge;
use crate::state::State;
use crate::theme::{self as t, *};
use crate::widgets as w;
use eframe::egui::{self, pos2, vec2, Color32, CornerRadius, Id, Rect, Sense, Ui};
use tensile_core::usage::{self as u, Bucket, Granularity};

#[derive(Clone, Copy, PartialEq)]
enum Measure { Tokens, Cost, Runs }
const MEASURES: [Measure; 3] = [Measure::Tokens, Measure::Cost, Measure::Runs];
fn measure_title(m: Measure) -> &'static str { match m { Measure::Tokens => "Tokens", Measure::Cost => "Cost", Measure::Runs => "Runs" } }

fn value(b: &Bucket, m: Measure) -> f64 { match m { Measure::Tokens => b.tokens() as f64, Measure::Cost => b.cost_usd, Measure::Runs => b.runs as f64 } }

fn fmt(v: f64, m: Measure) -> String {
    match m { Measure::Tokens => bridge::fmt_tokens(v.round() as i64), Measure::Cost => bridge::fmt_cost(Some(v)), Measure::Runs => format!("{}", v.round() as i64) }
}

/// Short axis labels: 0, 250k, 1.5M, $40, 12.
fn axis(v: f64, m: Measure) -> String {
    let trim = |x: f64| { let s = format!("{x:.1}"); s.trim_end_matches(".0").to_string() };
    let n = if v >= 1e9 { format!("{}B", trim(v / 1e9)) } else if v >= 1e6 { format!("{}M", trim(v / 1e6)) } else if v >= 1e3 { format!("{}k", trim(v / 1e3)) } else { trim(v) };
    if m == Measure::Cost { format!("${n}") } else { n }
}

/// A "nice" axis maximum (1, 2, 2.5, 5 × 10ⁿ) at or above `v`.
fn nice_max(v: f64) -> f64 {
    if v <= 0.0 { return 1.0; }
    let e = 10f64.powf(v.log10().floor());
    for k in [1.0, 2.0, 2.5, 5.0, 10.0] { if k * e >= v { return k * e; } }
    10.0 * e
}

/// Loads the ledger (last ~13 months) off the UI thread the first time the chart is shown.
pub fn ensure_entries(s: &mut State) {
    if s.usage_entries.is_some() { return; }
    s.usage_entries = Some(vec![]);
    s.bg.blocking(|| u::load(chrono::Utc::now() - chrono::Duration::days(400)), |s, r| { s.usage_entries = Some(r.unwrap_or_default()); });
}

pub fn show(ui: &mut Ui, s: &mut State) {
    ensure_entries(s);
    let mid = Id::new("usage-measure");
    let mut mi: usize = ui.data(|d| d.get_temp(mid)).unwrap_or(0);
    let mut gi = Granularity::ALL.iter().position(|g| *g == s.usage_range).unwrap_or(1);
    ui.horizontal(|ui| {
        ui.set_min_height(30.0);
        crate::icons::glyph(ui, crate::icons::Ic::Chart, 14.0, TEXT2);
        w::label(ui, "Activity");
        w::text(ui, s.usage_range.span(), t::mono(9.5), TEXT4);
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let names: Vec<String> = Granularity::ALL.iter().map(|g| g.title().to_string()).collect();
            if w::segment(ui, &names, &mut gi, &[]) { s.usage_range = Granularity::ALL[gi]; }
            ui.add_space(8.0);
            let names: Vec<String> = MEASURES.iter().map(|m| measure_title(*m).to_string()).collect();
            if w::segment(ui, &names, &mut mi, &[]) { ui.data_mut(|d| d.insert_temp(mid, mi)); }
        });
    });
    let m = MEASURES[mi.min(2)];
    let g = s.usage_range;
    let entries = s.usage_entries.clone().unwrap_or_default();
    let buckets = u::series(&entries, g, chrono::Utc::now());
    let total: f64 = buckets.iter().map(|b| value(b, m)).sum();
    let peak = buckets.iter().max_by(|a, b| value(a, m).total_cmp(&value(b, m)));
    ui.add_space(4.0);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        w::text(ui, fmt(total, m), t::display_m(22.0), TEXT);
        w::text(ui, format!("{} in the {}", measure_title(m).to_lowercase(), g.span()), t::ui(11.0), TEXT3);
        if let Some(p) = peak.filter(|p| value(p, m) > 0.0) { w::text(ui, format!("busiest {} ({})", p.label, fmt(value(p, m), m)), t::mono(9.5), TEXT4); }
    });
    ui.add_space(8.0);
    chart(ui, &buckets, m, g);
}

fn chart(ui: &mut Ui, buckets: &[Bucket], m: Measure, g: Granularity) {
    let ctx = ui.ctx().clone();
    // Families by total, biggest at the bottom of each stack.
    let mut fams: Vec<(String, i64)> = vec![];
    for b in buckets { for (f, v) in &b.by_family { match fams.iter_mut().find(|x| &x.0 == f) { Some(x) => x.1 += v, None => fams.push((f.clone(), *v)) } } }
    fams.sort_by(|a, b| b.1.cmp(&a.1));
    let width = ui.available_width();
    let height = 230.0;
    let (rect, resp) = ui.allocate_exact_size(vec2(width, height + 26.0), Sense::hover());
    let p = ui.painter().clone();
    p.rect_filled(rect, CornerRadius::same(14), RAISED);
    let plot = Rect::from_min_max(pos2(rect.left() + 58.0, rect.top() + 16.0), pos2(rect.right() - 16.0, rect.top() + height - 6.0));
    let max = nice_max(buckets.iter().map(|b| value(b, m)).fold(0.0, f64::max));
    // Nothing to plot: say so, without an axis that measures nothing.
    if buckets.iter().all(|b| b.runs == 0) {
        p.text(rect.center(), egui::Align2::CENTER_CENTER, format!("No runs in the {}", g.span()), t::ui(12.0), TEXT3);
        return;
    }
    // Grid and the value axis.
    for i in 0..=4 {
        let y = plot.bottom() - plot.height() * i as f32 / 4.0;
        p.hline(plot.x_range(), y, egui::Stroke::new(1.0_f32, if i == 0 { HAIRLINE_STRONG } else { HAIRLINE }));
        p.text(pos2(plot.left() - 10.0, y), egui::Align2::RIGHT_CENTER, axis(max * i as f64 / 4.0, m), t::mono(8.5), TEXT4);
    }
    let n = buckets.len().max(1);
    let slot = plot.width() / n as f32;
    let bw = (slot * 0.62).clamp(3.0, 34.0);
    // A new range or measure regrows the bars from the left, one after another.
    let key = (g as u8, m as u8);
    let kid = Id::new("usage-chart-key");
    let now = ctx.input(|i| i.time);
    let (last_key, since): ((u8, u8), f64) = ctx.data(|d| d.get_temp(kid)).unwrap_or(((255, 255), now));
    let since = if last_key != key { ctx.data_mut(|d| d.insert_temp(kid, (key, now))); now } else { since };
    let hover = resp.hover_pos().filter(|h| plot.expand2(vec2(0.0, 8.0)).contains(*h)).map(|h| (((h.x - plot.left()) / slot).floor() as usize).min(n - 1));
    let label_every = match g { Granularity::Hours => 3, Granularity::Days => 5, Granularity::Months => 1 };
    for (i, b) in buckets.iter().enumerate() {
        let cx = plot.left() + slot * (i as f32 + 0.5);
        let v = value(b, m);
        let started = now - since > i as f64 * 0.018;
        let target = if started { (v / max) as f32 } else { 0.0 };
        let k = crate::anim::spring_from(&ctx, Id::new(("usage-bar", key, i)), 0.0, target, crate::anim::SMOOTH).max(0.0);
        let hot = hover == Some(i);
        if hot { p.rect_filled(Rect::from_center_size(pos2(cx, plot.center().y), vec2(slot - 2.0, plot.height() + 10.0)), CornerRadius::same(6), Color32::from_white_alpha(6)); }
        let full_h = plot.height() * k;
        if full_h > 0.5 {
            // Stacked by family for tokens; one colour for cost and runs (the ledger splits tokens only).
            let bar = Rect::from_min_max(pos2(cx - bw / 2.0, plot.bottom() - full_h), pos2(cx + bw / 2.0, plot.bottom()));
            if m == Measure::Tokens && b.tokens() > 0 {
                let mut y = bar.bottom();
                for (f, _) in &fams {
                    let fv = *b.by_family.get(f).unwrap_or(&0) as f32;
                    if fv <= 0.0 { continue; }
                    let h = full_h * fv / b.tokens() as f32;
                    let seg = Rect::from_min_max(pos2(bar.left(), y - h), pos2(bar.right(), y));
                    p.rect_filled(seg, CornerRadius::ZERO, if hot { crate::logos::brand_color(f) } else { mix(RAISED, crate::logos::brand_color(f), 0.82) });
                    y -= h;
                }
            } else {
                p.rect_filled(bar, CornerRadius::same(3), if hot { mix(WARM, TEXT, 0.35) } else { WARM });
            }
        }
        if i % label_every == (n - 1) % label_every {
            p.text(pos2(cx, plot.bottom() + 10.0), egui::Align2::CENTER_TOP, &b.label, t::mono(8.5), if hot { TEXT } else { TEXT4 });
        }
    }
    // Tooltip card for the hovered bar.
    if let Some(i) = hover {
        let b = &buckets[i];
        let mut lines: Vec<(String, String, Color32)> = vec![
            ("Runs".into(), b.runs.to_string(), TEXT),
            ("Tokens in".into(), bridge::fmt_tokens(b.input), TEXT),
            ("Tokens out".into(), bridge::fmt_tokens(b.output), TEXT),
            ("Cost".into(), bridge::fmt_cost(Some(b.cost_usd)), TEXT),
        ];
        for (f, _) in &fams { if let Some(v) = b.by_family.get(f) { lines.push((f.clone(), bridge::fmt_tokens(*v), crate::logos::brand_color(f))); } }
        let cw = 210.0;
        let chh = 30.0 + lines.len() as f32 * 17.0;
        let cx = plot.left() + slot * (i as f32 + 0.5);
        let x = if cx + 14.0 + cw > rect.right() { cx - 14.0 - cw } else { cx + 14.0 };
        let card = Rect::from_min_size(pos2(x, plot.top()), vec2(cw, chh));
        let pp = ctx.layer_painter(egui::LayerId::new(egui::Order::Tooltip, Id::new("usage-tip")));
        pp.rect_filled(card.translate(vec2(0.0, 6.0)), CornerRadius::same(12), Color32::from_black_alpha(120));
        pp.rect_filled(card, CornerRadius::same(12), LIFT);
        pp.text(card.min + vec2(12.0, 10.0), egui::Align2::LEFT_TOP, &b.title, t::ui_m(11.0), TEXT);
        for (j, (k2, v, c)) in lines.iter().enumerate() {
            let y = card.top() + 32.0 + j as f32 * 17.0;
            if j >= 4 { pp.circle_filled(pos2(card.left() + 15.0, y + 6.0), 3.5, *c); }
            pp.text(pos2(card.left() + if j >= 4 { 24.0 } else { 12.0 }, y), egui::Align2::LEFT_TOP, k2, t::ui(10.5), TEXT3);
            pp.text(pos2(card.right() - 12.0, y), egui::Align2::RIGHT_TOP, v, t::mono_m(10.0), TEXT);
        }
    }
    // Legend.
    if m == Measure::Tokens && !fams.is_empty() {
        ui.add_space(8.0);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(14.0, 6.0);
            for (f, v) in &fams {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    let (r, _) = ui.allocate_exact_size(vec2(10.0, 10.0), Sense::hover());
                    ui.painter().rect_filled(r, CornerRadius::same(3), crate::logos::brand_color(f));
                    w::text(ui, f, t::ui(10.5), TEXT2);
                    w::text(ui, bridge::fmt_tokens(*v), t::mono(9.0), TEXT4);
                });
            }
        });
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn axis_maximum_is_round() {
        assert_eq!(super::nice_max(0.0), 1.0);
        assert_eq!(super::nice_max(7.0), 10.0);
        assert_eq!(super::nice_max(180_000.0), 200_000.0);
        assert_eq!(super::nice_max(2.3), 2.5);
        assert_eq!(super::axis(125_000_000.0, super::Measure::Tokens), "125M");
        assert_eq!(super::axis(1_500_000.0, super::Measure::Tokens), "1.5M");
        assert_eq!(super::axis(0.0, super::Measure::Runs), "0");
        assert_eq!(super::axis(37.5, super::Measure::Cost), "$37.5");
    }
}
