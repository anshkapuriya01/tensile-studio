//! Motion for the interface: critically damped springs kept per widget id in egui memory. They arrive in about a fifth
//! of a second and never swing past, can be redirected midway, snap when macOS asks for reduced motion, and only ask
//! for repaints while they move.
use eframe::egui::{self, Id};

/// Stiffness (pull toward the target) and damping (friction). Damping ratio = damping / (2·√stiffness).
#[derive(Clone, Copy, Debug)]
pub struct Spring { pub stiffness: f32, pub damping: f32 }

/// Settles in about 200 ms without overshoot. Ratio ≈ 1.
pub const SMOOTH: Spring = Spring { stiffness: 620.0, damping: 48.0 };

#[derive(Clone, Copy, Debug, Default)]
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

/// Moves a spring to `x` at once (it then springs back toward its target): e.g. a page that slides in.
pub fn set(ctx: &egui::Context, id: Id, x: f32) {
    if crate::widgets::reduced_motion() { return; }
    let now = ctx.input(|i| i.time);
    ctx.data_mut(|d| d.insert_temp(id.with("spring"), State { x, v: 0.0, t: now, target: x }));
    ctx.request_repaint();
}

/// How large a pressed control is drawn: it gives a little under the pointer, the same in both directions.
pub fn press(ctx: &egui::Context, id: Id, pressed: bool) -> f32 { spring(ctx, id.with("press"), if pressed { 0.96 } else { 1.0 }, SMOOTH) }

/// 0 to 1, for things that appear (a badge, a check mark): call every frame with `shown`.
pub fn pop(ctx: &egui::Context, id: Id, shown: bool) -> f32 { spring_from(ctx, id.with("pop"), 0.0, if shown { 1.0 } else { 0.0 }, SMOOTH).max(0.0) }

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
    fn arrives_quickly_without_overshoot() {
        let (at, peak) = run(SMOOTH, 0.0, 1.0, 0.25);
        assert!(at > 0.97 && peak < 1.005, "{at} {peak}");
    }

    #[test]
    fn large_frame_gaps_stay_stable() {
        let mut st = State { x: 0.0, v: 0.0, t: 0.0, target: 1.0 };
        for i in 1..40 { step(&mut st, 1.0, SMOOTH, i as f64 * 0.25); }
        assert!(st.x.is_finite() && (st.x - 1.0).abs() < 0.5);
    }
}
