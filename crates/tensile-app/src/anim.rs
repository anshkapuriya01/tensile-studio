//! Spring motion for the interface: damped springs kept per widget id in egui memory. Under-damped presets overshoot
//! and settle (the bouncy, wobbly feel Ansh asked for); every spring snaps when macOS asks for reduced motion, and a
//! spring only asks for repaints while it is still moving.
use eframe::egui::{self, Id};

/// Stiffness (pull toward the target) and damping (friction). Damping ratio = damping / (2·√stiffness).
#[derive(Clone, Copy, Debug)]
pub struct Spring { pub stiffness: f32, pub damping: f32 }

/// A lively wobble that overshoots about 30 % and rings twice (presses, icon wiggles). Ratio ≈ 0.31.
pub const WOBBLE: Spring = Spring { stiffness: 420.0, damping: 12.5 };
/// A bounce that overshoots ~15 % once (sliding pills, switches, hover lifts). Ratio ≈ 0.5.
pub const BOUNCY: Spring = Spring { stiffness: 340.0, damping: 18.0 };
/// Quick and nearly without overshoot (page offsets, bars growing). Ratio ≈ 0.8.
pub const SMOOTH: Spring = Spring { stiffness: 260.0, damping: 26.0 };

#[derive(Clone, Copy, Debug)]
struct State { x: f32, v: f32, t: f64, target: f32 }

fn step(st: &mut State, target: f32, sp: Spring, now: f64) {
    let mut dt = (now - st.t).clamp(0.0, 0.05) as f32;
    st.t = now;
    // Fixed sub-steps keep stiff springs stable at low frame rates.
    while dt > 0.0 {
        let h = dt.min(1.0 / 240.0);
        let a = -sp.stiffness * (st.x - target) - sp.damping * st.v;
        st.v += a * h;
        st.x += st.v * h;
        dt -= h;
    }
    st.target = target;
}

fn settled(st: &State) -> bool { (st.x - st.target).abs() < 0.0005 && st.v.abs() < 0.002 }

/// The spring's value this frame, moving toward `target`. The first call starts at the target (nothing animates
/// when a widget first appears); use `spring_from` to animate in.
pub fn spring(ctx: &egui::Context, id: Id, target: f32, sp: Spring) -> f32 { spring_from(ctx, id, target, target, sp) }

/// Like `spring`, but a spring seen for the first time starts at `from`.
pub fn spring_from(ctx: &egui::Context, id: Id, from: f32, target: f32, sp: Spring) -> f32 {
    let now = ctx.input(|i| i.time);
    let id = id.with("spring");
    let mut st = ctx.data(|d| d.get_temp::<State>(id)).unwrap_or(State { x: from, v: 0.0, t: now, target });
    if crate::widgets::reduced_motion() {
        st = State { x: target, v: 0.0, t: now, target };
    } else {
        step(&mut st, target, sp, now);
        if settled(&st) { st.x = target; st.v = 0.0; }
        else { ctx.request_repaint(); }
    }
    ctx.data_mut(|d| d.insert_temp(id, st));
    st.x
}

/// Gives a spring a push (velocity added), so it swings around its target and settles: a click wobble.
pub fn kick(ctx: &egui::Context, id: Id, velocity: f32) {
    if crate::widgets::reduced_motion() { return; }
    let id = id.with("spring");
    // Only a spring that exists (its widget drew this frame) can be pushed; a new one would start at 0.
    ctx.data_mut(|d| { if let Some(mut st) = d.get_temp::<State>(id) { st.v += velocity; d.insert_temp(id, st); } });
    ctx.request_repaint();
}

/// Moves a spring to `x` at once (it then springs back toward its target): e.g. a page that slides in.
pub fn set(ctx: &egui::Context, id: Id, x: f32) {
    if crate::widgets::reduced_motion() { return; }
    let now = ctx.input(|i| i.time);
    ctx.data_mut(|d| d.insert_temp(id.with("spring"), State { x, v: 0.0, t: now, target: x }));
    ctx.request_repaint();
}

/// The spring's current velocity (for squash and stretch while something slides).
pub fn velocity(ctx: &egui::Context, id: Id) -> f32 { ctx.data(|d| d.get_temp::<State>(id.with("spring"))).map(|s| s.v).unwrap_or(0.0) }

/// Press-and-hover feel for a button: `(scale_x, scale_y)`. Hover lifts it a little; pressing squashes it (wider and
/// shorter) and letting go springs it back past its size and wobbles, like jelly.
pub fn jelly(ctx: &egui::Context, id: Id, hovered: bool, pressed: bool, enabled: bool) -> (f32, f32) {
    if !enabled { return (1.0, 1.0); }
    let h = spring(ctx, id.with("jelly-lift"), if hovered { 1.04 } else { 1.0 }, BOUNCY);
    let p = spring(ctx, id.with("jelly-press"), if pressed { 0.84 } else { 1.0 }, WOBBLE);
    // Volume is kept roughly: squashed flatter it gets wider, stretched taller it gets narrower.
    (h * (1.0 + (1.0 - p) * 0.4), h * p)
}

/// A press wobble for something drawn with `jelly` (on click, so a quick tap still bounces).
pub fn squish(ctx: &egui::Context, id: Id, velocity: f32) { kick(ctx, id.with("jelly-press"), velocity) }

/// A hover wiggle for icons: a rotation (radians) that rings when the pointer arrives, and on click.
pub fn wiggle(ctx: &egui::Context, id: Id, hovered: bool, clicked: bool) -> f32 {
    let wid = id.with("wiggle");
    let v = spring(ctx, wid, 0.0, WOBBLE);
    let was: bool = ctx.data(|d| d.get_temp(wid.with("was"))).unwrap_or(false);
    if hovered && !was { kick(ctx, wid, 4.5); }
    if clicked { kick(ctx, wid, -6.0); }
    ctx.data_mut(|d| d.insert_temp(wid.with("was"), hovered));
    v
}

/// 0 → 1 with an overshoot, for things that pop in (a badge, a check mark): call every frame with `shown`.
pub fn pop(ctx: &egui::Context, id: Id, shown: bool) -> f32 { spring_from(ctx, id.with("pop"), 0.0, if shown { 1.0 } else { 0.0 }, BOUNCY).max(0.0) }

#[cfg(test)]
mod tests {
    use super::*;

    fn run(sp: Spring, from: f32, to: f32, secs: f32) -> (f32, f32) {
        let mut st = State { x: from, v: 0.0, t: 0.0, target: to };
        let mut peak = from;
        let mut t = 0.0f64;
        while t < secs as f64 { t += 1.0 / 60.0; step(&mut st, to, sp, t); peak = peak.max(st.x); }
        (st.x, peak)
    }

    #[test]
    fn presets_overshoot_then_settle() {
        let (end, peak) = run(WOBBLE, 0.0, 1.0, 2.0);
        assert!((end - 1.0).abs() < 0.01, "wobble settles: {end}");
        assert!(peak > 1.2, "wobble overshoots visibly: {peak}");
        let (end, peak) = run(BOUNCY, 0.0, 1.0, 2.0);
        assert!((end - 1.0).abs() < 0.01 && peak > 1.08 && peak < 1.3, "bouncy: {end} {peak}");
        let (end, peak) = run(SMOOTH, 0.0, 1.0, 2.0);
        assert!((end - 1.0).abs() < 0.01 && peak < 1.03, "smooth barely overshoots: {peak}");
    }

    #[test]
    fn large_frame_gaps_stay_stable() {
        let mut st = State { x: 0.0, v: 0.0, t: 0.0, target: 1.0 };
        for i in 1..40 { step(&mut st, 1.0, WOBBLE, i as f64 * 0.25); }
        assert!(st.x.is_finite() && (st.x - 1.0).abs() < 0.5);
    }
}
