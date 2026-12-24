//! Drawing shared by the screens: filled bars, and the lens that magnifies what is under the pointer.
use crate::theme::*;
use eframe::egui::{vec2, Color32, Id, Painter, Pos2, Rect, Ui};
use std::f32::consts::PI;

/// A filled bar for a share (0..1) of something.
pub fn gauge(p: &Painter, r: Rect, share: f32, color: Color32) {
    p.rect_filled(r, r.height() / 2.0, LIFT);
    let share = share.clamp(0.0, 1.0);
    if share > 0.0 { p.rect_filled(Rect::from_min_size(r.min, vec2((r.width() * share).max(r.height()), r.height())), r.height() / 2.0, color); }
}

/// The pointer's lens over an area: where it is and how strong it is right now. It swells when the pointer arrives
/// and lets go when it leaves.
#[derive(Clone, Copy)]
pub struct Lens { pub at: Pos2, pub power: f32 }

/// The lens over `area`, `power` at full strength (0 turns it off).
pub fn lens(ui: &Ui, id: Id, area: Rect, power: f32) -> Lens {
    let ctx = ui.ctx();
    let over = ctx.pointer_hover_pos().filter(|p| area.intersect(ui.clip_rect()).contains(*p) && ctx.layer_id_at(*p).is_none_or(|l| l.order <= ui.layer_id().order));
    // (Covered means a popup or dialog lies over it.) Without a pointer it fades out where it last was.
    let at = over.or_else(|| ctx.data(|d| d.get_temp(id.with("at")))).unwrap_or(area.center());
    ctx.data_mut(|d| d.insert_temp(id.with("at"), at));
    let on = over.is_some() && power > 0.0 && !crate::widgets::reduced_motion();
    Lens { at: at.clamp(area.min, area.max), power: crate::anim::spring(ctx, id.with("power"), if on { power } else { 0.0 }, crate::anim::SMOOTH) }
}

/// Dock magnification along a strip from `lo` to `hi`: where the point `u` goes. The strip grows around the pointer by
/// up to `power`, out to `reach` from it, and may spill `slack` past its ends; items further away give up the rest. What is under the pointer
/// stays under it, so clicks need no correction.
pub fn dock(u: f32, at: f32, power: f32, reach: f32, lo: f32, hi: f32, slack: f32) -> f32 {
    // The growth up to distance `d`: the integral of a raised cosine.
    let grown = |d: f32| { let x = (d / reach).min(1.0); power * reach * 0.5 * (x + (PI * x).sin() / PI) };
    let (d, side) = ((u - at).abs(), if u < at { at - lo } else { hi - at });
    if side <= 0.0 || power <= 0.0 { return u; }
    let k = (d / side).min(1.0);
    at + (u - at).signum() * (d + grown(d) - (grown(side) - slack).max(0.0) * k * k)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_lens_keeps_order_and_the_pointer_in_place() {
        for power in [0.2, 0.5, 1.0] { for at in [0.0f32, 14.0, 110.0, 216.0] {
            let mut last = f32::MIN;
            for i in 0..=216 {
                let y = dock(i as f32, at, power, 88.0, 0.0, 216.0, 8.0);
                assert!(y > last && (-8.01..=224.01).contains(&y), "{power} {at} {i}: {last} then {y}");
                last = y;
            }
            assert!((dock(at, at, power, 88.0, 0.0, 216.0, 8.0) - at).abs() < 1e-3);
        } }
        // A 30 px row under the pointer grows by about the chosen amount.
        let h = dock(123.0, 108.0, 0.5, 88.0, 0.0, 216.0, 8.0) - dock(93.0, 108.0, 0.5, 88.0, 0.0, 216.0, 8.0);
        assert!((42.0..=45.0).contains(&h), "{h}");
    }
}
