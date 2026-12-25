//! Hungry Babe: the character that sits on the message box and begs for tokens. What he says comes from what the chosen
//! agent really reports (its tightest limit, when that resets, today's tokens); his face follows the same facts. He is
//! drawn with the painter on a 100-unit grid (y = 100 is the edge he sits on), blinks now and then and is otherwise still,
//! so an idle window costs nothing. People dress him up in the wardrobe or put a picture of their own in his place.
use crate::bridge;
use crate::icons::{self, Ic};
use crate::state::{State, ThreadInfo};
use crate::theme::{self as t, *};
use crate::widgets as w;
use eframe::egui::{self, pos2, vec2, Color32, CornerRadius, Id, Painter, Pos2, Rect, Sense, Shape, Stroke, Ui, Vec2};
use std::f32::consts::{PI, TAU};
use tensile_core::settings::Pet;
use tensile_core::{Run, RunStatus};

/// How tall he is on Home and on a chat's reply box.
pub const BIG: f32 = 128.0;
pub const SMALL: f32 = 60.0;

pub const LOOKS: [(&str, &str); 5] = [("babe", "Babe"), ("dumpling", "Dumpling"), ("toast", "Toast"), ("cat", "Cat"), ("monster", "Monster")];
pub const HATS: [(&str, &str); 6] = [("none", "Nothing"), ("chef", "Chef"), ("crown", "Crown"), ("beanie", "Beanie"), ("party", "Party"), ("headphones", "Headphones")];
pub const COLORS: [(&str, &str, Color32); 6] = [
    ("peach", "Peach", Color32::from_rgb(0xFF, 0xC2, 0x9B)), ("butter", "Butter", Color32::from_rgb(0xFB, 0xD8, 0x7A)), ("mint", "Mint", Color32::from_rgb(0x9B, 0xDD, 0xB4)),
    ("sky", "Sky", Color32::from_rgb(0x9C, 0xC8, 0xF2)), ("rose", "Rose", Color32::from_rgb(0xF4, 0xA6, 0xB4)), ("stone", "Stone", Color32::from_rgb(0xCB, 0xCE, 0xD2)),
];
const DARK: Color32 = Color32::from_rgb(0x2B, 0x1B, 0x1E);
const LINEN: Color32 = Color32::from_rgb(0xF6, 0xF1, 0xE8);
const TONGUE: Color32 = Color32::from_rgb(0xF0, 0x7A, 0x86);
const HAIR: Color32 = Color32::from_rgb(0x7A, 0x4B, 0x2C);
const COIN: Color32 = Color32::from_rgb(0xF2, 0xC1, 0x4E);

// MARK: what he knows and says

/// What there is to eat.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Meal {
    pub agent: Option<String>,
    /// Runs on this Mac: nothing to run out of.
    pub local: bool,
    /// The chosen agent's tightest limit: its name, percent left, when it resets.
    pub limit: Option<(String, i64, Option<String>)>,
    pub today: i64,
    pub working: usize,
    /// The Mac is still being searched for agents, so "there is none" would be a guess.
    pub looking: bool,
}

impl Meal {
    pub fn of(s: &mut State, agent: Option<&str>) -> Meal {
        s.load_usage();
        let today = s.usage_today.iter().flatten().map(|d| d.input + d.output).sum();
        let a = s.agent(agent).cloned();
        let limit = a.as_ref().and_then(|a| s.quotas.iter().find(|q| q.id == a.provider_id)).and_then(|q| {
            // A limit that has reset since it was reported says nothing any more.
            let now = chrono::Utc::now();
            let win = q.windows.iter().filter(|w| w.resets_at.is_none_or(|r| r > now)).max_by(|a, b| a.used_percent.total_cmp(&b.used_percent))?;
            let left = if q.status.as_deref() == Some("rejected") { 0 } else { (100.0 - win.used_percent).clamp(0.0, 100.0).round() as i64 };
            Some((win.name.to_lowercase(), left, win.resets_at.map(crate::views::quota::reset_label)))
        });
        Meal { agent: a.as_ref().map(|a| a.short_name()), local: a.is_some_and(|a| a.kind == tensile_core::AgentKind::Local), limit, today, working: s.live_thread_count(), looking: s.discovering }
    }
    fn left(&self) -> Option<i64> { self.limit.as_ref().map(|l| l.1) }
}

/// What he has to say about it, first the most fitting line. Every number in them is a reported one.
pub fn lines(m: &Meal) -> Vec<String> {
    if m.agent.is_none() && m.looking { return vec!["Hang on, I'm checking which agents live on this Mac. Purely to know who does the cooking.".into()]; }
    let Some(a) = &m.agent else { return vec!["There is no agent on this Mac, so nobody is cooking. Install one in Library before I start on the furniture.".into()] };
    let mut out: Vec<String> = match &m.limit {
        _ if m.local => vec![
            format!("{a} runs on this Mac, so the tokens cost you nothing. Remind me why my plate is empty?"),
            "Home cooking tonight. The only bill is your fan screaming.".into(),
        ],
        None => vec![
            format!("{a} won't say how much is left. I'll assume it's endless and eat accordingly."),
            format!("No label on this one: {a} reports no limit. Let's find out the hard way, with my mouth."),
        ],
        Some((win, left, reset)) => {
            let back = reset.as_ref().map(|r| format!("It {r}.")).unwrap_or_default();
            match left {
                0 => vec![
                    format!("{a} is out of its {win} limit. {back} I'll just lie here and think about soup.").replace(".  ", ". "),
                    format!("The kitchen is closed, {a} has nothing left. Pick another agent before I eat the scroll bar."),
                ],
                1..=9 => vec![
                    format!("{left}% of {a}'s {win} limit left. I'm licking the plate, please look away."),
                    format!("You have {left}% left. Make it something better than \"fix it\"."),
                ],
                10..=29 => vec![
                    format!("{left}% of {a}'s {win} limit left. That's not a meal, that's a garnish."),
                    format!("Down to {left}%. I've found more than that between the couch cushions. {back}").trim_end().to_string(),
                ],
                30..=59 => vec![
                    format!("{left}% of {a}'s {win} limit left. So we're sharing now, are we?"),
                    format!("Somebody ate {}% of this before me. I'm not naming names, but it's your keyboard.", 100 - left),
                ],
                60..=89 => vec![
                    format!("{left}% of {a}'s {win} limit left. That covers lunch. Let's talk about dinner."),
                    format!("Still {left}% on the plate and you're busy thinking. Think with your mouth full, like me."),
                ],
                _ => vec![
                    format!("{left}% of {a}'s {win} limit is sitting there, getting cold. Are you saving it for someone nicer?"),
                    format!("A plate with {left}% on it, and you came here to look at the logos."),
                ],
            }
        }
    };
    if m.working > 0 { out.insert(1, if m.working == 1 { "One chat is cooking already. I can smell it from up here, and I'd like seconds.".into() } else { format!("{} chats are cooking already. I can smell them from up here, and I'd like another.", m.working) }); }
    if m.today > 0 { out.push(format!("You fed me {} tokens today. A light snack, if anyone asks.", bridge::fmt_tokens(m.today))); }
    out
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Mood { Smug, Hungry, Starving, Empty, Eager, Eating, Asking, Full, Sick }

fn mood(m: &Meal, typing: bool) -> Mood {
    match m.left() {
        Some(0) => Mood::Empty,
        _ if typing => Mood::Eager,
        Some(1..=9) => Mood::Starving,
        Some(10..=59) => Mood::Hungry,
        _ => Mood::Smug,
    }
}

// MARK: drawing

/// How he sits this frame. `gaze` is where he looks (-1 to 1 each way), `squish` how far he is pressed down.
#[derive(Clone, Copy)]
struct Pose { mood: Mood, gaze: Vec2, blink: f32, squish: f32, chew: f32, kick: f32 }
impl Pose { fn still(mood: Mood) -> Pose { Pose { mood, gaze: vec2(0.25, 0.1), blink: 0.0, squish: 0.0, chew: 0.0, kick: 0.0 } } }

/// The painter on his own grid.
struct Pen<'a> { p: &'a Painter, seat: Pos2, k: f32, squish: f32 }
impl Pen<'_> {
    fn at(&self, x: f32, y: f32) -> Pos2 { self.seat + vec2((x - 50.0) * (1.0 + 0.10 * self.squish), (y - 100.0) * (1.0 - 0.14 * self.squish)) * self.k }
    fn poly(&self, pts: &[(f32, f32)], c: Color32) { self.p.add(Shape::convex_polygon(pts.iter().map(|&(x, y)| self.at(x, y)).collect(), c, Stroke::NONE)); }
    /// A round shape: `n` = 2 is an ellipse, more is squarer; `low` widens its lower half.
    fn blob(&self, (cx, cy): (f32, f32), rx: f32, ry: f32, n: f32, low: f32, c: Color32) {
        let e = 2.0 / n;
        let pts: Vec<(f32, f32)> = (0..64).map(|i| {
            let (s, co) = (i as f32 / 64.0 * TAU).sin_cos();
            (cx + rx * co.signum() * co.abs().powf(e) * (1.0 + low * s), cy + ry * s.signum() * s.abs().powf(e))
        }).collect();
        self.poly(&pts, c);
    }
    fn oval(&self, c: (f32, f32), rx: f32, ry: f32, color: Color32) { self.blob(c, rx, ry, 2.0, 0.0, color); }
    /// A line with round ends.
    fn line(&self, pts: &[(f32, f32)], width: f32, c: Color32) {
        let v: Vec<Pos2> = pts.iter().map(|&(x, y)| self.at(x, y)).collect();
        for e in [v[0], v[v.len() - 1]] { self.p.circle_filled(e, width * self.k / 2.0, c); }
        self.p.add(Shape::line(v, Stroke::new(width * self.k, c)));
    }
    /// A smooth line from `a` to `c`, pulled toward `b`.
    fn bow(&self, a: (f32, f32), b: (f32, f32), c: (f32, f32), width: f32, color: Color32) {
        let pts: Vec<(f32, f32)> = (0..=14).map(|i| { let t = i as f32 / 14.0; let u = 1.0 - t; (u * u * a.0 + 2.0 * u * t * b.0 + t * t * c.0, u * u * a.1 + 2.0 * u * t * b.1 + t * t * c.1) }).collect();
        self.line(&pts, width, color);
    }
}

fn known<'a>(list: &[(&'a str, &'a str)], key: &str) -> &'a str { list.iter().find(|x| x.0 == key).unwrap_or(&list[0]).0 }

/// Draws him sitting at `seat` (the middle of where he sits). `size` = 100 grid units.
fn paint(p: &Painter, seat: Pos2, size: f32, pet: &Pet, pose: &Pose) {
    let (look, hat) = (known(&LOOKS, &pet.look), known(&HATS, &pet.hat));
    let skin = COLORS.iter().find(|c| c.0 == pet.color).unwrap_or(&COLORS[0]).2;
    let skin = if pose.mood == Mood::Sick { mix(skin, Color32::from_rgb(0x9B, 0xC2, 0x7A), 0.45) } else { skin };
    let (shade, light, ink) = (mix(skin, DARK, 0.16), mix(skin, Color32::WHITE, 0.34), mix(skin, DARK, 0.72));
    let cheek = mix(skin, Color32::from_rgb(0xF0, 0x5A, 0x5A), 0.34);
    let q = Pen { p, seat, k: size / 100.0, squish: pose.squish };
    // A full stomach shows, an empty one too.
    let belly = match pose.mood { Mood::Full | Mood::Eating => 3.0, Mood::Starving | Mood::Empty => -4.0, _ => 0.0 };
    let crown = match look { "dumpling" => 27.0, "toast" => 16.0, _ => 18.0 };

    // Behind the body: legs hang over the edge, ears, horns and the cat's tail.
    if look == "cat" { q.bow((80.0, 92.0), (104.0, 96.0), (97.0, 66.0), 6.0, shade); }
    if look == "cat" { for m in [1.0, -1.0] {
        let x = |v: f32| 50.0 + m * (v - 50.0);
        q.poly(&[(x(19.0), 44.0), (x(20.0), 9.0), (x(46.0), 24.0)], skin);
        q.poly(&[(x(24.0), 36.0), (x(24.0), 17.0), (x(38.0), 25.0)], cheek);
    } }
    if look == "monster" { for m in [1.0, -1.0] { let x = |v: f32| 50.0 + m * (v - 50.0); q.poly(&[(x(24.0), 36.0), (x(20.0), 9.0), (x(40.0), 22.0)], LINEN); } }
    match look {
        "dumpling" => { q.blob((50.0, 64.0), 41.0 + belly, 35.0, 2.3, 0.10, skin); q.oval((50.0, 28.0), 9.0, 6.5, skin); }
        "toast" => {
            for x in [35.0, 65.0] { q.oval((x, 30.0), 20.0, 14.0, shade); }
            q.blob((50.0, 61.0), 37.0 + belly * 0.5, 39.0, 5.0, 0.0, shade);
            for x in [36.0, 64.0] { q.oval((x, 32.0), 15.0, 10.0, light); }
            q.blob((50.0, 61.0), 31.0 + belly * 0.5, 34.0, 5.0, 0.0, light);
        }
        "monster" => q.blob((50.0, 59.0), 37.0 + belly, 41.0, 2.9, 0.06, skin),
        _ => q.blob((50.0, 59.0), 35.0 + belly, 41.0, 2.25, 0.11, skin),
    }
    match look {
        "dumpling" => for (x, y) in [(27.0, 46.0), (38.0, 41.0), (50.0, 39.5), (62.0, 41.0), (73.0, 46.0)] { q.bow((50.0 + (x - 50.0) * 0.18, 30.0), (50.0 + (x - 50.0) * 0.55, 33.0), (x, y), 1.8, shade); },
        "cat" | "monster" => q.oval((50.0, 82.0), 19.0, 15.0, light),
        "babe" => {
            // A bib, with what he wants on it.
            let mut bib: Vec<(f32, f32)> = (0..=24).map(|i| { let a = i as f32 / 24.0 * PI; (50.0 + 20.0 * a.cos(), 78.0 + 18.0 * a.sin()) }).collect();
            bib.push((30.0, 78.0));
            q.poly(&bib, LINEN);
            q.oval((50.0, 86.0), 5.2, 5.2, COIN);
            q.oval((50.0, 86.0), 2.4, 2.4, mix(COIN, DARK, 0.28));
        }
        _ => {}
    }
    let kick = pose.kick * 5.0;
    for (hip, foot, to) in [(38.0, 36.0, kick), (62.0, 64.0, -kick)] {
        q.line(&[(hip, 95.0), (foot + to, 104.0)], 9.0, shade);
        q.oval((foot + to * 1.2, 106.0), 7.6, 4.4, shade);
    }

    face(&q, look, pose, skin, shade, ink, cheek);
    arms(&q, pose, shade);
    dress(&q, look, hat, crown);
}

fn face(q: &Pen, look: &str, pose: &Pose, skin: Color32, shade: Color32, ink: Color32, cheek: Color32) {
    let one = look == "monster";
    let eyes: &[(f32, f32, f32)] = if one { &[(50.0, 45.0, 15.0)] } else { &[(36.5, 48.0, 9.6), (63.5, 48.0, 9.6)] };
    let puff = if pose.mood == Mood::Eating { 1.0 + 0.35 * (pose.chew * PI).sin().abs() } else { 1.0 };
    for x in if one { [24.0, 76.0] } else { [25.0, 75.0] } { q.oval((x, 63.0), 5.6 * puff, 3.8 * puff, cheek); }
    // How far the lids hang: his resting face is not impressed.
    let hang = match pose.mood { Mood::Smug => 0.40, Mood::Hungry => 0.24, Mood::Starving | Mood::Sick => 0.52, Mood::Empty | Mood::Full => 1.0, Mood::Eager | Mood::Asking => 0.0, Mood::Eating => 0.30 };
    let lid = (hang + (1.0 - hang) * pose.blink).min(1.0);
    for (i, &(x, y, r)) in eyes.iter().enumerate() {
        if lid > 0.96 {
            // Shut: a smile when full, a hollow when there is nothing left.
            let up = if pose.mood == Mood::Full { -0.7 } else { 0.7 };
            q.bow((x - r * 0.85, y + 1.0), (x, y + 1.0 + r * up), (x + r * 0.85, y + 1.0), 2.3, ink);
        } else {
            q.oval((x, y), r, r * 1.08, Color32::WHITE);
            let (px, py) = (x + pose.gaze.x * r * 0.42, y + pose.gaze.y * r * 0.40);
            q.oval((px, py), r * 0.52, r * 0.56, DARK);
            q.oval((px + r * 0.17, py - r * 0.20), r * 0.17, r * 0.17, Color32::WHITE);
            if lid > 0.02 {
                // The upper lid: the part of a slightly larger eye above its edge.
                let (rx, ry, edge) = (r + 0.8, r * 1.08 + 0.8, -1.0 + 2.0 * lid);
                let half = (1.0 - edge * edge).max(0.0).sqrt();
                let from = edge.asin();
                let cap: Vec<(f32, f32)> = (0..=24).map(|k| { let a = (PI - from) + (PI + 2.0 * from) * k as f32 / 24.0; (x + rx * a.cos(), y + ry * a.sin()) }).collect();
                q.poly(&cap, if look == "toast" { shade } else { mix(skin, shade, 0.55) });
                q.line(&[(x - rx * half, y + ry * edge), (x + rx * half, y + ry * edge)], 1.5, ink);
            }
        }
        // One brow up: that is the whole attitude.
        let side = if i == 0 { -1.0 } else { 1.0 };
        let top = y - r * 1.08 - 4.6;
        let (inner, outer) = match pose.mood {
            Mood::Smug | Mood::Eating => if one || i == 1 { (-2.4, -3.6) } else { (2.0, 0.6) },
            Mood::Hungry | Mood::Starving | Mood::Sick => (-2.6, 2.6),
            Mood::Asking => if one || i == 1 { (-4.5, -3.0) } else { (-1.0, 0.5) },
            _ => (-1.4, -0.4),
        };
        if pose.mood != Mood::Empty { q.line(&[(x - side * r * 0.62, top + inner), (x + side * r * 0.62, top + outer)], 2.4, ink); }
    }
    if look == "cat" {
        q.poly(&[(47.0, 60.0), (53.0, 60.0), (50.0, 63.4)], ink);
        for m in [1.0, -1.0] { for (y0, y1) in [(62.0, 59.0), (65.5, 66.5)] { q.line(&[(50.0 + m * 27.0, y0), (50.0 + m * 41.0, y1)], 1.0, ink); } }
    }
    let y = match look { "monster" => 72.0, "cat" => 69.0, _ => 68.0 };
    let open = |q: &Pen, rx: f32, ry: f32| { q.oval((50.0, y + 1.0), rx, ry, DARK); q.oval((50.0, y + 1.0 + ry * 0.46), rx * 0.62, ry * 0.44, TONGUE); };
    match pose.mood {
        Mood::Smug => q.bow((42.0, y + 0.5), (51.0, y + 4.8), (59.0, y - 2.4), 2.4, ink),
        Mood::Hungry => { open(q, 8.6, 6.2); q.oval((57.2, y + 9.0), 1.9, 3.5, Color32::from_rgb(0xBF, 0xDF, 0xF5)); }
        Mood::Eager => open(q, 11.0, 8.6),
        Mood::Starving => { let pts: Vec<(f32, f32)> = (0..=16).map(|i| { let u = i as f32 / 16.0; (40.5 + 19.0 * u, y + 2.0 + 1.9 * (u * 3.0 * PI).sin()) }).collect(); q.line(&pts, 2.3, ink); }
        Mood::Sick | Mood::Empty => { q.oval((54.0, y + 4.6), 3.7, 5.0, TONGUE); q.line(&[(42.0, y + 1.0), (58.0, y + 1.0)], 2.3, ink); }
        Mood::Eating => { let c = (pose.chew * TAU).sin(); q.bow((43.0, y + 0.5), (50.0 + 3.0 * c, y + 3.5 + 2.0 * c), (57.0, y + 0.5), 2.5, ink); }
        Mood::Asking => q.oval((50.0, y + 1.0), 4.6, 5.4, DARK),
        Mood::Full => q.bow((41.0, y - 1.5), (50.0, y + 8.5), (59.0, y - 1.5), 2.5, ink),
    }
    if one && !matches!(pose.mood, Mood::Empty | Mood::Sick) { q.poly(&[(43.0, y - 1.0), (47.4, y - 0.4), (45.4, y + 5.0)], Color32::WHITE); }
}

/// Fork and spoon held upright, ready since breakfast. The spoon goes to his mouth while he eats and lies down when
/// there is nothing left; he puts a hand up when a chat asks something.
fn arms(q: &Pen, pose: &Pose, shade: Color32) {
    let steel = STEEL;
    let fork = |q: &Pen, x: f32, y: f32| {
        q.line(&[(x, y + 6.0), (x, y - 21.0)], 2.2, steel);
        q.line(&[(x - 4.2, y - 24.0), (x + 4.2, y - 24.0)], 2.2, steel);
        for d in [-4.2, 0.0, 4.2] { q.line(&[(x + d, y - 24.0), (x + d, y - 33.0)], 1.8, steel); }
    };
    let spoon = |q: &Pen, a: (f32, f32), b: (f32, f32)| { q.line(&[a, b], 2.4, steel); let (dx, dy) = (b.0 - a.0, b.1 - a.1); let l = (dx * dx + dy * dy).sqrt().max(0.1); q.oval((b.0 + dx / l * 4.0, b.1 + dy / l * 4.0), 5.0 + 1.6 * (dy / l).abs().min(0.6), 5.6, steel); };
    let hand = |q: &Pen, from: (f32, f32), to: (f32, f32)| { q.line(&[from, to], 8.0, shade); q.oval(to, 5.6, 5.6, shade); };
    let (l, r) = ((17.0, 72.0), (83.0, 72.0));
    match pose.mood {
        Mood::Empty => { spoon(q, (91.0, 97.0), (112.0, 97.0)); hand(q, l, (12.0, 92.0)); hand(q, r, (88.0, 92.0)); }
        Mood::Asking => { fork(q, 9.0, 74.0); hand(q, l, (9.0, 74.0)); hand(q, r, (95.0, 44.0)); }
        Mood::Eating => {
            let up = 0.5 + 0.5 * (pose.chew * TAU / 2.0).cos();
            let h = (91.0 - 18.0 * up, 76.0 - 2.0 * up);
            fork(q, 9.0, 74.0); hand(q, l, (9.0, 74.0));
            spoon(q, (h.0 + 4.0, h.1 + 4.0), (h.0 - 2.0 - 10.0 * up, h.1 - 20.0 + 14.0 * up));
            hand(q, r, h);
        }
        _ => { fork(q, 9.0, 74.0); spoon(q, (91.0, 80.0), (91.0, 50.0)); hand(q, l, (9.0, 74.0)); hand(q, r, (91.0, 74.0)); }
    }
}

fn dress(q: &Pen, look: &str, hat: &str, top: f32) {
    match hat {
        "chef" => {
            for (x, y, r) in [(37.0, top - 13.0, 11.0), (63.0, top - 13.0, 11.0), (50.0, top - 18.0, 13.0)] { q.oval((x, y), r, r * 0.92, LINEN); }
            q.poly(&[(34.0, top - 9.0), (66.0, top - 9.0), (65.0, top + 6.0), (35.0, top + 6.0)], LINEN);
            q.line(&[(36.0, top + 3.0), (64.0, top + 3.0)], 1.6, mix(LINEN, DARK, 0.22));
        }
        "crown" => {
            for (a, b, c) in [(33.0, 32.0, 45.0), (41.0, 50.0, 59.0), (55.0, 68.0, 67.0)] { q.poly(&[(a, top + 2.0), (b, top - if b == 50.0 { 18.0 } else { 14.0 }), (c, top + 2.0)], COIN); }
            q.poly(&[(33.0, top - 2.0), (67.0, top - 2.0), (66.0, top + 7.0), (34.0, top + 7.0)], COIN);
            for x in [41.0, 50.0, 59.0] { q.oval((x, top + 2.6), 2.0, 2.0, EMBER); }
        }
        "beanie" => {
            let dome: Vec<(f32, f32)> = (0..=24).map(|i| { let a = PI + PI * i as f32 / 24.0; (50.0 + 24.0 * a.cos(), top + 9.0 + 24.0 * a.sin()) }).collect();
            q.poly(&dome, WARM);
            q.line(&[(29.0, top + 9.0), (71.0, top + 9.0)], 8.0, mix(WARM, INK, 0.28));
            q.oval((50.0, top - 17.0), 6.0, 6.0, LINEN);
        }
        "party" => {
            q.poly(&[(37.0, top + 6.0), (50.0, top - 26.0), (63.0, top + 6.0)], TANGERINE);
            q.line(&[(43.0, top - 5.0), (58.6, top - 1.0)], 3.2, EMBER);
            q.line(&[(46.6, top - 14.0), (54.4, top - 12.0)], 3.0, EMBER);
            q.oval((50.0, top - 27.0), 4.6, 4.6, COIN);
        }
        "headphones" => {
            let band: Vec<(f32, f32)> = (0..=26).map(|i| { let a = PI + PI * i as f32 / 26.0; (50.0 + 38.0 * a.cos(), 48.0 + (52.0 - top) * a.sin()) }).collect();
            q.line(&band, 4.6, LIFT);
            for x in [13.0, 87.0] { q.blob((x, 52.0), 6.6, 12.0, 3.2, 0.0, EMBER); }
        }
        // His one curl.
        _ if look == "babe" => {
            let curl: Vec<(f32, f32)> = (0..=26).map(|i| { let u = i as f32 / 26.0; let (a, r) = (PI * 0.5 + u * TAU * 1.15, 8.0 * (1.0 - 0.72 * u)); (50.0 + r * a.cos(), top - 6.0 + r * a.sin()) }).collect();
            q.line(&curl, 3.4, HAIR);
        }
        _ => {}
    }
}

/// Draws whoever sits there: the character, or the user's own picture standing on the edge.
fn draw(ui: &Ui, p: &Painter, seat: Pos2, size: f32, pet: &Pet, pose: &Pose) {
    if let Some(Ok(tex)) = pet.picture.as_deref().and_then(|f| crate::media::thumbnail(ui.ctx(), std::path::Path::new(f), 512)) {
        let px = tex.size_vec2();
        let fit = (size / px.y).min(size * 1.25 / px.x);
        let box_ = vec2(px.x * fit * (1.0 + 0.08 * pose.squish), px.y * fit * (1.0 - 0.12 * pose.squish));
        let r = Rect::from_min_max(pos2(seat.x - box_.x / 2.0, seat.y - box_.y + 2.0), pos2(seat.x + box_.x / 2.0, seat.y + 2.0));
        p.add(egui::epaint::RectShape::filled(r, CornerRadius::same((size * 0.12) as u8), Color32::WHITE).with_texture(tex.id(), Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0))));
        return;
    }
    paint(p, seat, size, pet, pose);
}

// MARK: life

/// His pose this frame: he looks at the pointer (or down at what is typed), blinks every few seconds, gives under a
/// click and chews while a chat works. Asks for a frame only when one of those needs it.
fn live(ui: &Ui, id: Id, face: Pos2, mood: Mood, pressed: bool, typing: bool) -> Pose {
    let ctx = ui.ctx();
    let still = w::reduced_motion();
    let now = ctx.input(|i| i.time);
    let look = match ctx.input(|i| i.pointer.latest_pos()) { _ if typing => vec2(0.35, 0.95), Some(p) => { let d = p - face; d / d.length().max(140.0) } None => vec2(0.3, 0.1) };
    let gaze = vec2(crate::anim::spring(ctx, id.with("gx"), look.x, crate::anim::SMOOTH), crate::anim::spring(ctx, id.with("gy"), look.y, crate::anim::SMOOTH));
    let squish = crate::anim::spring(ctx, id.with("squish"), if pressed { 1.0 } else { 0.0 }, crate::anim::Spring { stiffness: 420.0, damping: 15.0 });
    let kick = crate::anim::spring(ctx, id.with("kick"), if pressed { 1.0 } else { 0.0 }, crate::anim::Spring { stiffness: 150.0, damping: 7.0 });
    let mut pose = Pose { mood, gaze, blink: 0.0, squish, chew: 0.0, kick };
    if still { return pose; }
    const EVERY: f64 = 5.4;
    const LASTS: f64 = 0.17;
    let at = now % EVERY;
    if at < LASTS { pose.blink = ((at / LASTS) * std::f64::consts::PI).sin() as f32; ctx.request_repaint(); }
    else if ctx.input(|i| i.focused) { ctx.request_repaint_after(std::time::Duration::from_secs_f64(EVERY - at)); }
    if mood == Mood::Eating { pose.chew = (now * 0.9 % 2.0) as f32; ctx.request_repaint_after(std::time::Duration::from_millis(33)); }
    pose
}

/// Which of his lines he is on; a click goes to the next. He starts somewhere else every time the app opens.
fn line_no(ui: &Ui, id: Id, next: bool) -> usize {
    ui.data_mut(|d| {
        let n = d.get_temp_mut_or_insert_with(id.with("line"), || std::process::id() as usize % 3);
        if next { *n += 1; }
        *n
    })
}

fn menu(resp: &egui::Response, s: &mut State) {
    resp.context_menu(|ui| {
        ui.set_min_width(160.0);
        if ui.button("Dress up").clicked() { s.ov.pet = true; ui.close(); }
        if ui.button(if s.settings.pet.talks { "Stop talking" } else { "Start talking" }).clicked() { s.settings.pet.talks = !s.settings.pet.talks; ui.close(); }
        if ui.button("Send away").on_hover_text("Bring him back with /pet or in Settings > Appearance").clicked() { s.settings.pet.on = false; ui.close(); }
    });
}

/// Solid bubble with a tail toward `mouth`, `at` = its corner nearest to him. Returns its rectangle.
fn bubble(p: &Painter, r: Rect, mouth: Pos2, fill: Color32) {
    let left = mouth.x < r.center().x;
    let x = if left { r.left() + 3.0 } else { r.right() - 3.0 };
    let tip = pos2(if left { r.left() - 13.0 } else { r.right() + 11.0 }, r.bottom() - 5.0);
    p.add(Shape::convex_polygon(vec![pos2(x, r.bottom() - 26.0), pos2(x, r.bottom() - 9.0), tip], fill, Stroke::NONE));
    p.rect_filled(r, CornerRadius::same(15), fill);
}

/// Home: he sits on the box's left end and what he says is the screen's headline. Returns the room beside him, above
/// the box, for the agents.
pub fn on_home(ui: &mut Ui, s: &mut State) -> Rect {
    const BESIDE: f32 = 172.0;
    let id = Id::new("babe-home");
    let agent = crate::views::composer::current(s);
    let meal = Meal::of(s, agent.as_deref());
    let said = |ui: &Ui, words: &str, wide: f32| { let mut j = w::job(words, t::ui_m(16.0), TEXT, 0.0); j.wrap.max_width = wide - BESIDE - 62.0; j.wrap.max_rows = 3; ui.fonts_mut(|f| f.layout_job(j)) };
    // Room for the longest thing he has to say, so nothing moves when he goes on to the next.
    let wide = ui.available_width();
    let tall = if s.settings.pet.talks { lines(&meal).iter().map(|l| said(ui, l, wide).size().y).fold(44.0, f32::max) + 144.0 } else { BIG + 34.0 };
    let area = ui.allocate_exact_size(vec2(wide, tall), Sense::hover()).0;
    let seat = pos2(area.left() + 80.0, area.bottom());
    let body = Rect::from_min_max(pos2(seat.x - BIG * 0.42, seat.y - BIG * 0.88), pos2(seat.x + BIG * 0.42, seat.y));
    let resp = ui.interact(body, id, Sense::click()).on_hover_text(format!("{}. Click for more, right-click to dress up.", s.settings.pet.name));
    let typing = !s.composer.trim().is_empty();
    let mood = mood(&meal, typing);
    let pose = live(ui, id, seat - vec2(0.0, BIG * 0.52), mood, resp.is_pointer_button_down_on(), typing);
    // He draws after the box, so his feet hang over its edge: see `feet`.
    ui.data_mut(|d| d.insert_temp(id.with("pose"), (seat, mood)));
    ui.data_mut(|d| d.insert_temp(id.with("now"), PoseKept(pose)));
    let beside = Rect::from_min_max(pos2(area.left() + BESIDE, area.bottom() - 108.0), area.max);
    let mut next = resp.clicked();
    if s.settings.pet.talks {
        let words = lines(&meal);
        let n = line_no(ui, id, false) % words.len();
        let line = &words[if typing { 0 } else { n }];
        let g = said(ui, line, wide);
        let size = vec2((g.size().x + 62.0).max(220.0), g.size().y + 28.0);
        // A new line settles into place.
        let key = Id::new(("babe-said", line));
        let rise = (1.0 - crate::anim::spring_from(ui.ctx(), key, 0.0, 1.0, crate::anim::SMOOTH)) * 7.0;
        let r = Rect::from_min_size(pos2(beside.left(), area.bottom() - 92.0 - size.y + rise), size);
        let hit = ui.interact(r, id.with("bubble"), Sense::click());
        bubble(ui.painter(), r, seat, if hit.hovered() { LIFT } else { RAISED2 });
        ui.painter().galley(pos2(r.left() + 18.0, r.center().y - g.size().y / 2.0), g, TEXT);
        let shirt = Rect::from_center_size(pos2(r.right() - 20.0, r.top() + 20.0), vec2(26.0, 26.0));
        let dress = ui.interact(shirt, id.with("dress"), Sense::click()).on_hover_text(format!("Dress up {}", s.settings.pet.name));
        icons::at(ui.painter(), shirt.center(), 14.0, Ic::Shirt, if dress.hovered() { TEXT } else { TEXT4 });
        if hit.hovered() || dress.hovered() { ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand); }
        if dress.clicked() { s.ov.pet = true; } else if hit.clicked() { next = true; }
    }
    if resp.hovered() { ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand); }
    if next { line_no(ui, id, true); }
    menu(&resp, s);
    beside
}

#[derive(Clone, Copy)]
struct PoseKept(Pose);

/// Home, after the message box is drawn: him, with his feet over its edge.
pub fn feet(ui: &Ui, s: &State) {
    let id = Id::new("babe-home");
    let (Some((seat, _)), Some(PoseKept(pose))) = (ui.data(|d| d.get_temp::<(Pos2, Mood)>(id.with("pose"))), ui.data(|d| d.get_temp::<PoseKept>(id.with("now")))) else { return };
    draw(ui, ui.painter(), seat, BIG, &s.settings.pet, &pose);
}

/// In a chat: he sits on the reply box's right end, chews while the agent works and comments when a turn ends or he is
/// clicked. What he says stays over `above`, where the rows of waiting messages start.
pub fn on_reply_box(ui: &mut Ui, s: &mut State, th: &ThreadInfo, last: &Run, card: Rect, above: f32, clip: Rect) {
    if !s.settings.pet.on { return; }
    let id = Id::new(("babe-chat", &th.id));
    let seat = pos2(card.right() - 52.0, card.top());
    let body = Rect::from_min_max(pos2(seat.x - SMALL * 0.46, seat.y - SMALL * 0.88), pos2(seat.x + SMALL * 0.46, seat.y));
    let resp = ui.interact(body, id, Sense::click());
    let now = ui.input(|i| i.time);
    let was: Option<bool> = ui.data(|d| d.get_temp(id.with("live")));
    ui.data_mut(|d| d.insert_temp(id.with("live"), th.live));
    let mut until: f64 = ui.data(|d| d.get_temp(id.with("until"))).unwrap_or(0.0);
    if was == Some(true) && !th.live { until = now + 7.0; }
    if resp.clicked() { until = now + 6.0; line_no(ui, id, true); }
    ui.data_mut(|d| d.insert_temp(id.with("until"), until));
    let typing = s.follow_text.get(&th.id).is_some_and(|x| !x.trim().is_empty());
    let meal = Meal::of(s, Some(&last.agent.id));
    let fresh = now < until && !th.live;
    let mood = if th.live { Mood::Eating } else if th.pending.is_some() { Mood::Asking }
        else if last.status == RunStatus::Failed { Mood::Sick } else if fresh && last.status == RunStatus::Succeeded { Mood::Full } else { mood(&meal, typing) };
    let pose = live(ui, id, seat - vec2(0.0, SMALL * 0.52), mood, resp.is_pointer_button_down_on(), typing && !th.live);
    let p = ui.painter().with_clip_rect(clip);
    draw(ui, &p, seat, SMALL, &s.settings.pet, &pose);
    if resp.hovered() { ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand); }
    if s.settings.pet.talks && now < until {
        ui.ctx().request_repaint_after(std::time::Duration::from_secs_f64((until - now).max(0.05)));
        let mut words = about_turn(th, last);
        words.extend(lines(&meal));
        let said = &words[if was == Some(true) && !th.live { 0 } else { line_no(ui, id, false) % words.len() }];
        let g = { let mut j = w::job(said, t::ui_m(12.5), TEXT, 0.0); j.wrap.max_width = (card.width() - 170.0).min(380.0); ui.fonts_mut(|f| f.layout_job(j)) };
        let size = g.size() + vec2(28.0, 18.0);
        let r = Rect::from_min_size(pos2(seat.x - 46.0 - size.x, (seat.y - 18.0).min(above - 4.0) - size.y), size);
        bubble(&p, r, seat, LIFT);
        p.galley(r.min + vec2(14.0, 9.0), g, TEXT);
    }
    let resp = if s.settings.pet.talks && now < until { resp } else { resp.on_hover_text(&s.settings.pet.name) };
    menu(&resp, s);
}

/// What he thinks of the last turn.
fn about_turn(th: &ThreadInfo, last: &Run) -> Vec<String> {
    let ate = last.usage.total();
    let tok = bridge::fmt_tokens(ate);
    if th.live { return vec![if ate > 0 { format!("{tok} tokens so far. Don't hurry it, I'm chewing.") } else { "It's on the stove. I'm being very patient about this.".into() }]; }
    if th.pending.is_some() { return vec!["It asked you something. Answer it, my food is getting cold.".into()]; }
    match last.status {
        RunStatus::Failed => vec!["That one did not agree with me. Maybe try it again, better cooked.".into()],
        RunStatus::Cancelled => vec!["You took my plate away mid-bite. I will remember this.".into()],
        _ if ate > 0 => vec![format!("{tok} tokens. That hit the spot, for about a minute.")],
        _ => vec![],
    }
}

// MARK: the wardrobe

/// Dressing him up: look, colour, hat, name, a picture of your own, and whether he talks or shows up at all.
pub fn wardrobe(ctx: &egui::Context, s: &mut State) {
    if !s.ov.pet { return; }
    let mut close = false;
    let r = egui::Modal::new(Id::new("wardrobe")).backdrop_color(Color32::from_black_alpha(110))
        .frame(egui::Frame::new().fill(RAISED).corner_radius(CornerRadius::same(20)).inner_margin(egui::Margin::same(24))).show(ctx, |ui| {
        ui.set_width(700.0);
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 26.0;
            // Him, on a message box, as he will sit there.
            ui.allocate_ui_with_layout(vec2(210.0, 420.0), egui::Layout::top_down(egui::Align::Min), |ui| {
                let (r, resp) = ui.allocate_exact_size(vec2(210.0, 300.0), Sense::click());
                ui.painter().rect_filled(r, CornerRadius::same(16), CANVAS);
                let edge = r.bottom() - 74.0;
                let mut seat = Rect::from_min_max(pos2(r.left() + 18.0, edge), pos2(r.right() - 18.0, r.bottom() - 18.0));
                ui.painter().rect_filled(seat, CornerRadius::same(12), RAISED2);
                seat = seat.shrink(14.0);
                ui.painter().text(seat.left_center(), egui::Align2::LEFT_CENTER, "Feed me something", t::ui(12.0), TEXT4);
                let at = pos2(r.center().x, edge);
                // A press makes him try his other faces.
                let id = Id::new("babe-wardrobe");
                let moods = [Mood::Smug, Mood::Hungry, Mood::Eager, Mood::Eating, Mood::Full, Mood::Asking, Mood::Starving, Mood::Empty, Mood::Sick];
                let n = ui.data_mut(|d| { let n = d.get_temp_mut_or_insert_with(id.with("mood"), || 0usize); if resp.clicked() { *n += 1; } *n });
                let pose = live(ui, id, at - vec2(0.0, 80.0), moods[n % moods.len()], resp.is_pointer_button_down_on(), false);
                draw(ui, ui.painter(), at, 150.0, &s.settings.pet, &pose);
                if resp.on_hover_text("Click to see his other faces").hovered() { ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand); }
                ui.add_space(12.0);
                let pet = &mut s.settings.pet;
                ui.spacing_mut().item_spacing.x = 10.0;
                ui.horizontal(|ui| { w::switch(ui, &mut pet.on); w::text(ui, "On the message box", t::ui(12.0), TEXT2); });
                ui.add_space(6.0);
                ui.horizontal(|ui| { w::switch(ui, &mut pet.talks); w::text(ui, "Comments on usage", t::ui(12.0), TEXT2); });
            });
            ui.vertical(|ui| {
                ui.set_width(464.0);
                ui.spacing_mut().item_spacing.y = 8.0;
                let mut name = s.settings.pet.name.clone();
                ui.add(egui::TextEdit::singleline(&mut name).id(Id::new("pet-name")).font(t::display(26.0)).text_color(TEXT).frame(false).desired_width(440.0).char_limit(28).hint_text("Name"));
                if name != s.settings.pet.name { s.settings.pet.name = name; }
                ui.add_space(4.0);
                w::label(ui, "Look");
                let pet = s.settings.pet.clone();
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    for (key, title) in LOOKS {
                        let shown = Pet { look: key.into(), picture: None, ..pet.clone() };
                        if tile(ui, title, pet.picture.is_none() && pet.look == key, |ui, r| paint(ui.painter(), pos2(r.center().x, r.bottom() - 9.0), 58.0, &shown, &Pose::still(Mood::Smug))) { s.settings.pet.look = key.into(); s.drop_pet_picture(); }
                    }
                });
                w::label(ui, "Colour");
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 10.0;
                    for (key, title, c) in COLORS {
                        let (r, resp) = ui.allocate_exact_size(vec2(34.0, 34.0), Sense::click());
                        let on = crate::anim::pop(ui.ctx(), Id::new(("pet-color", key)), pet.color == key);
                        ui.painter().circle_filled(r.center(), 13.0 + 3.0 * on, c);
                        if on > 0.5 { icons::at(ui.painter(), r.center(), 14.0, Ic::Check, DARK); }
                        resp.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::RadioButton, true, pet.color == key, title));
                        if resp.hovered() { ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand); }
                        if resp.on_hover_text(title).clicked() { s.settings.pet.color = key.into(); }
                    }
                });
                w::label(ui, "On his head");
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    for (key, title) in HATS {
                        let shown = Pet { hat: key.into(), picture: None, ..pet.clone() };
                        // His head only: the hat is what you choose here.
                        if tile_of(ui, 70.0, title, pet.hat == key, |ui, r| { let p = ui.painter().with_clip_rect(r.intersect(ui.clip_rect())); paint(&p, pos2(r.center().x, r.bottom() + 24.0), 76.0, &shown, &Pose::still(Mood::Smug)); }) { s.settings.pet.hat = key.into(); }
                    }
                });
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    if w::quiet(ui, if pet.picture.is_some() { "Change picture" } else { "Use my own picture" }, TEXT, true).on_hover_text("A PNG with a transparent background looks best").clicked() {
                        if let Some(f) = rfd::FileDialog::new().set_title("A picture to sit on the message box").add_filter("Pictures", &["png", "jpg", "jpeg", "webp", "gif", "heic"]).pick_file() { s.use_pet_picture(f); }
                    }
                    if pet.picture.is_some() && w::quiet(ui, "Remove picture", TEXT2, true).clicked() { s.drop_pet_picture(); }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if w::primary(ui, "Done", true).clicked() { close = true; }
                        if pet != Pet::default() && w::link(ui, "Start over", t::ui_m(11.5), TEXT3).clicked() { s.drop_pet_picture(); s.settings.pet = Pet::default(); }
                    });
                });
            });
        });
    });
    if close || r.should_close() {
        s.ov.pet = false;
        if s.settings.pet.name.trim().is_empty() { s.settings.pet.name = Pet::default().name; }
    }
}

fn tile(ui: &mut Ui, title: &str, on: bool, art: impl FnOnce(&Ui, Rect)) -> bool { tile_of(ui, 86.0, title, on, art) }

/// One choice: its picture and its name under it.
fn tile_of(ui: &mut Ui, width: f32, title: &str, on: bool, art: impl FnOnce(&Ui, Rect)) -> bool {
    let (r, resp) = ui.allocate_exact_size(vec2(width, 100.0), Sense::click());
    let pic = Rect::from_min_size(r.min, vec2(width, 80.0));
    ui.painter().rect_filled(pic, CornerRadius::same(12), if on { LIFT } else if resp.hovered() { RAISED2 } else { BASE });
    art(ui, pic);
    ui.painter().text(pos2(r.center().x, r.bottom() - 8.0), egui::Align2::CENTER_CENTER, title, if on { t::ui_m(10.5) } else { t::ui(10.5) }, if on { TEXT } else { TEXT3 });
    resp.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::RadioButton, true, on, title));
    if resp.hovered() { ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand); }
    resp.clicked()
}

impl State {
    /// Back to the drawn character; Tensile's copy of the picture goes, the original was never touched.
    fn drop_pet_picture(&mut self) {
        let Some(old) = self.settings.pet.picture.take().map(std::path::PathBuf::from) else { return };
        if old.parent() == Some(bridge::app_support().join("pet").as_path()) { let _ = std::fs::remove_file(old); }
    }
    /// Keeps a copy of the picture with Tensile's own files, so moving or deleting the original changes nothing.
    fn use_pet_picture(&mut self, from: std::path::PathBuf) {
        self.bg.blocking(move || -> Result<String, String> {
            let ext = from.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_else(|| "png".into());
            let dir = bridge::app_support().join("pet");
            std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
            // A new name each time: pictures are cached by path.
            let to = dir.join(format!("{}.{ext}", uuid::Uuid::new_v4().simple()));
            std::fs::copy(&from, &to).map_err(|e| e.to_string())?;
            if crate::media::decode(&to, 64).or_else(|| crate::media::quicklook(&to, 64)).is_none() { let _ = std::fs::remove_file(&to); return Err("Tensile can't read that picture.".into()); }
            Ok(to.to_string_lossy().to_string())
        }, |s, r| match r {
            Some(Ok(p)) => { s.drop_pet_picture(); s.settings.pet.picture = Some(p); }
            Some(Err(e)) => s.toast(e, true),
            None => s.toast("Tensile can't read that picture.", true),
        });
    }
}

/// Snapshot helper: every face, look, hat and colour, to check them by eye.
pub fn sheet(ui: &mut Ui) {
    let moods = [Mood::Smug, Mood::Hungry, Mood::Starving, Mood::Empty, Mood::Eager, Mood::Eating, Mood::Asking, Mood::Full, Mood::Sick];
    let pet = |look: &str, color: &str, hat: &str| Pet { look: look.into(), color: color.into(), hat: hat.into(), ..Pet::default() };
    let line = |ui: &mut Ui, size: f32, all: Vec<(Pet, Mood)>| {
        let r = ui.allocate_exact_size(vec2(1120.0, size * 1.28), Sense::hover()).0;
        ui.painter().rect_filled(Rect::from_min_max(pos2(r.left(), r.bottom() - size * 0.12), r.max), 0.0, RAISED2);
        for (i, (pet, m)) in all.iter().enumerate() { paint(ui.painter(), pos2(r.left() + size * 0.6 + i as f32 * 122.0, r.bottom() - size * 0.12), size, pet, &Pose { chew: 0.3, ..Pose::still(*m) }); }
    };
    line(ui, 104.0, moods.iter().map(|m| (pet("babe", "peach", "none"), *m)).collect());
    line(ui, 104.0, LOOKS.iter().zip(COLORS.iter()).map(|(l, c)| (pet(l.0, c.0, "none"), Mood::Smug)).chain(LOOKS.iter().skip(1).zip([Mood::Eager, Mood::Empty, Mood::Full, Mood::Hungry]).map(|(l, m)| (pet(l.0, "stone", "none"), m))).collect());
    line(ui, 104.0, HATS.iter().map(|h| (pet("babe", "sky", h.0), Mood::Smug)).chain([("dumpling", "chef"), ("toast", "crown"), ("cat", "headphones")].iter().map(|(l, h)| (pet(l, "butter", h), Mood::Hungry))).collect());
    line(ui, SMALL, moods.iter().map(|m| (pet("babe", "peach", "none"), *m)).collect());
}

/// Ten coins for what is left of a limit, the last one as large as its share. Returns the row's width.
pub fn coins(p: &Painter, right: Pos2, left: f64) -> f32 {
    const STEP: f32 = 12.0;
    for i in 0..10 {
        let c = pos2(right.x - 5.0 - (9 - i) as f32 * STEP, right.y);
        let share = (left as f32 / 10.0 - i as f32).clamp(0.0, 1.0);
        p.circle_filled(c, 4.6, RAISED);
        if share > 0.04 { p.circle_filled(c, 4.6 * share.sqrt(), COIN); if share > 0.9 { p.circle_filled(c, 1.9, mix(COIN, DARK, 0.28)); } }
    }
    10.0 * STEP
}

#[cfg(test)]
mod tests {
    use super::*;

    fn meal(left: i64) -> Meal { Meal { agent: Some("Claude".into()), limit: Some(("weekly".into(), left, Some("resets in 5 min".into()))), today: 0, ..Default::default() } }

    #[test]
    fn he_only_quotes_what_was_reported() {
        for left in [0, 1, 9, 10, 29, 30, 59, 60, 89, 90, 100] {
            for l in lines(&meal(left)) {
                for n in l.split(|c: char| !c.is_ascii_digit()).filter(|n| !n.is_empty()) { assert!([left, 100 - left, 5].contains(&n.parse().unwrap()), "{left}: {l}"); }
            }
        }
        assert!(lines(&meal(0))[0].contains("resets in 5 min"));
        assert!(lines(&Meal { limit: None, ..meal(1) }).iter().all(|l| !l.contains('%')), "no limit, no percentage");
        assert!(lines(&Meal { today: 0, ..meal(50) }).iter().all(|l| !l.contains("today")));
        assert!(lines(&Meal::default())[0].contains("no agent"));
        assert!(!lines(&Meal { looking: true, ..Default::default() })[0].contains("no agent"), "not before the search is over");
        assert!(!lines(&Meal { limit: Some(("weekly".into(), 0, None)), ..meal(0) })[0].contains("  "), "no hole where the reset time would be");
    }

    #[test]
    fn his_face_follows_the_plate() {
        assert_eq!([0, 5, 40, 95].map(|l| mood(&meal(l), false)), [Mood::Empty, Mood::Starving, Mood::Hungry, Mood::Smug]);
        assert_eq!(mood(&meal(95), true), Mood::Eager);
        assert_eq!(mood(&Meal::default(), false), Mood::Smug);
    }

    #[test]
    fn unknown_clothes_fall_back_to_the_first() {
        assert_eq!((known(&LOOKS, "robot"), known(&HATS, "crown")), ("babe", "crown"));
    }
}
