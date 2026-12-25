//! The agents on Home: a row of logos above the message box that grow near the pointer, like the macOS Dock.
use crate::shapes::{self, Lens};
use crate::state::State;
use crate::theme::{self as t, *};
use eframe::egui::{self, pos2, vec2, CornerRadius, Id, Painter, Rect, Sense, Ui};

const GAP: f32 = 8.0;
/// How far from the pointer keys still grow.
const REACH: f32 = 130.0;

/// A row of keys standing on one line. The strip widens around the pointer; the key under it stays under it.
pub struct Row { pub lens: Lens, lo: f32, hi: f32, base: f32, size: f32 }
impl Row {
    /// `size`-wide keys with their feet on `base`, `n` of them centred on `mid`.
    pub fn new(ui: &Ui, s: &State, id: Id, n: usize, mid: f32, base: f32, size: f32) -> Row {
        let half = (n as f32 * (size + GAP)) / 2.0;
        let (lo, hi) = (mid - half, mid + half);
        // While keys are up the lens reaches as high as they do, so moving onto a grown key keeps it.
        let up: bool = ui.data(|d| d.get_temp(id.with("up"))).unwrap_or(false);
        // Never so tall that a logo reaches the title above the row.
        let power = if s.settings.magnify { (s.settings.magnify_percent as f32 / 100.0 * 1.5).min(0.8) } else { 0.0 };
        let area = Rect::from_min_max(pos2(lo, base - size * if up { 1.0 + power } else { 1.0 } - 4.0), pos2(hi, base + 8.0));
        let lens = shapes::lens(ui, id, area, power);
        ui.data_mut(|d| d.insert_temp(id.with("up"), lens.power > 0.05));
        Row { lens, lo, hi, base, size }
    }
    fn x(&self, u: f32) -> f32 { shapes::dock(u, self.lens.at.x, self.lens.power, REACH, self.lo, self.hi, f32::MAX) }
    /// Where key `i` stands.
    pub fn at(&self, i: usize) -> Rect {
        let l = self.lo + i as f32 * (self.size + GAP);
        let (a, b) = (self.x(l), self.x(l + self.size + GAP));
        let side = (b - a) * self.size / (self.size + GAP);
        Rect::from_min_max(pos2((a + b - side) / 2.0, self.base - side), pos2((a + b + side) / 2.0, self.base))
    }
}

/// The name of what the pointer is on, on a small solid plate above it.
pub fn plate(p: &Painter, foot: egui::Pos2, name: &str, more: &str) {
    let a = p.layout_no_wrap(name.to_string(), t::ui_m(12.0), INK);
    let b = p.layout_no_wrap(more.to_string(), t::ui(11.0), mix(TEXT, INK, 0.62));
    let gap = if more.is_empty() { 0.0 } else { 8.0 };
    let size = vec2(a.size().x + gap + b.size().x + 20.0, 26.0);
    let screen = p.ctx().content_rect().shrink(6.0);
    let left = (foot.x - size.x / 2.0).min(screen.right() - size.x).max(screen.left());
    let r = Rect::from_min_size(pos2(left, foot.y - size.y), size);
    p.rect_filled(r, CornerRadius::same(8), TEXT);
    let y = |g: &egui::Galley| r.center().y - g.size().y / 2.0;
    p.galley(pos2(r.left() + 10.0, y(&a)), a.clone(), INK);
    p.galley(pos2(r.left() + 10.0 + a.size().x + gap, y(&b)), b, INK);
}

/// The agents on this Mac in a row above the message box, with a mark under the chosen one like an open app in the Dock.
/// Beside the row: the agent under the pointer (else the chosen one) and what is left of its plan, in coins. `area` ends
/// at the box's top edge; in a narrow one the logos are smaller, so they all stay in it. Returns the family that was clicked.
pub fn agents(ui: &mut Ui, s: &State, families: &[(String, usize)], chosen: Option<&str>, area: Rect) -> Option<String> {
    let size = (area.width() / families.len().max(1) as f32 - GAP).clamp(24.0, 44.0);
    let id = Id::new("agent-dock");
    let base = area.bottom() - 18.0;
    let half = families.len() as f32 * (size + GAP) / 2.0;
    let row = Row::new(ui, s, id, families.len(), area.left() - GAP / 2.0 + half, base, size);
    let p = ui.painter().clone();
    // They come in one after another, once, when they are found.
    let now = ui.input(|i| i.time);
    let since: f64 = now - ui.data_mut(|d| *d.get_temp_mut_or_insert_with(id.with("since"), || now));
    let (mut hit, mut named) = (None, None);
    for (i, (fam, _)) in families.iter().enumerate() {
        let start = i as f64 * 0.035;
        if since < start { ui.ctx().request_repaint(); }
        let seen = crate::anim::spring_from(ui.ctx(), id.with(("in", fam)), 0.0, if since >= start { 1.0 } else { 0.0 }, crate::anim::SMOOTH).clamp(0.0, 1.0);
        let k = row.at(i);
        let resp = ui.interact(k, id.with(("agent", fam)), Sense::click());
        let press = crate::anim::press(ui.ctx(), resp.id, resp.is_pointer_button_down_on());
        let face = Rect::from_center_size(k.center() + vec2(0.0, 10.0 * (1.0 - seen)), k.size() * press);
        let mut q = p.clone();
        q.multiply_opacity(seen);
        crate::views::provider_mark(&q, face, fam);
        let on = crate::anim::pop(ui.ctx(), id.with(("on", fam)), chosen == Some(fam));
        if on > 0.01 { q.rect_filled(Rect::from_center_size(pos2(k.center().x, base + 8.0), vec2(16.0 * on, 3.0)), 1.5, WARM); }
        resp.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::RadioButton, true, chosen == Some(fam), fam));
        if resp.has_focus() { p.rect_stroke(k.expand(2.0), 13.0, egui::Stroke::new(2.0_f32, TEXT), egui::StrokeKind::Outside); }
        if resp.hovered() || resp.has_focus() { ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand); named = Some((k, i)); }
        if resp.clicked() { hit = Some(fam.clone()); }
    }
    let about = |i: usize| {
        let (fam, n) = &families[i];
        let quota = s.available_agents().find(|a| a.family == *fam).and_then(|a| s.quotas.iter().find(|q| q.id == a.provider_id)).and_then(|q| q.highest());
        match quota {
            Some(w) => (format!("{:.0}% of the {} limit left", (100.0 - w.used_percent).max(0.0), w.name.to_lowercase()), if w.used_percent >= 70.0 { crate::views::quota::level_color(w.used_percent) } else { TEXT3 }, Some(100.0 - w.used_percent)),
            None => (format!("{n} model{}", if *n == 1 { "" } else { "s" }), TEXT3, None),
        }
    };
    // Room for the words once the row has grown, else a small plate over the key.
    let from = area.left() + 2.0 * half + 44.0;
    if area.right() - from >= 170.0 {
        if let Some(i) = named.map(|n| n.1).or_else(|| families.iter().position(|f| Some(f.0.as_str()) == chosen)) {
            let (more, color, left) = about(i);
            let y = base - size / 2.0;
            // Name, coins and words, or name and words when the agent reports no limit.
            let up = if left.is_some() { 17.0 } else { 9.0 };
            p.text(pos2(area.right(), y - up), egui::Align2::RIGHT_CENTER, &families[i].0, t::ui_m(13.0), TEXT);
            if let Some(l) = left { crate::views::babe::coins(&p, pos2(area.right(), y), l); }
            p.text(pos2(area.right(), y + up), egui::Align2::RIGHT_CENTER, more, t::ui(11.0), color);
        }
    } else if let Some((k, i)) = named { plate(&p, pos2(k.center().x, k.top() - 8.0), &families[i].0, &about(i).0); }
    hit
}
