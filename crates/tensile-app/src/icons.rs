//! Line icons drawn with the painter on a 24-unit grid (Lucide's geometry: 2-unit strokes, round joins), so they stay
//! sharp at any size and match each other. `from_glyph` maps the old text glyphs, so every `widgets::icon` call
//! draws the new icon without touching its call site.
use crate::theme::{self as t, *};
use eframe::egui::{self, pos2, vec2, Color32, Painter, Pos2, Rect, Response, Sense, Shape, Stroke, Ui};
use std::f32::consts::{FRAC_PI_2, PI, TAU};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Ic {
    Pen, Diff, PullRequest, Runs, Library, Cloud, Gear, Refresh, Help, Command, PanelRight, PanelBottom, Paperclip, At,
    Play, Stop, Close, Popout, Copy, Trash, Plus, Minus, Clone, Terminal, Package, Folder, Branch, Compact,
    Search, ChevronDown, Check, Phone, Home, Sliders, Globe, Image, Mic,
    External, Key, BookOpen, Info, Download, Music, Film, FileText, Pause, Volume, VolumeX, Chart, Shield, Bot, Bulb,
    Expand, ChevronLeft, ChevronRight, Plug, Clock, Link, Unlink, Chat, Upload,
}

/// The old text glyph for an icon button, if it has a drawn icon.
pub fn from_glyph(g: &str) -> Option<Ic> {
    Some(match g.trim() {
        "✏" | "✎" => Ic::Pen,
        "±" => Ic::Diff,
        "⇄" => Ic::PullRequest,
        "≋" => Ic::Runs,
        "▤" => Ic::Library,
        "◎" => Ic::Cloud,
        "⧉" => Ic::Plug,
        "⚙" => Ic::Gear,
        "⟳" | "↻" => Ic::Refresh,
        "?" => Ic::Help,
        "⌘" => Ic::Command,
        "▥" => Ic::PanelRight,
        "⤴" => Ic::Paperclip,
        "@" => Ic::At,
        "▶" => Ic::Play,
        "■" => Ic::Stop,
        "✕" | "×" => Ic::Close,
        "↗" => Ic::External,
        "⎘" => Ic::Copy,
        "🗑" => Ic::Trash,
        "+" | "⊕" => Ic::Plus,
        "−" | "-" => Ic::Minus,
        "⊡" => Ic::Compact,
        "⌂" => Ic::Home,
        "⌥" => Ic::Branch,
        ">_" => Ic::Terminal,
        "▢" | "◷" => Ic::Folder,
        "⊞" => Ic::Plus,
        "⑂" => Ic::Clone,
        "📎" => Ic::Paperclip,
        "⏱" => Ic::Clock,
        "🔗" => Ic::Link,
        "⛓" => Ic::Unlink,
        "↩" => Ic::Pen,
        "🎬" => Ic::Film,
        "◌" => Ic::Chat,
        "◉" => Ic::Bot,
        "◆" | "#" => Ic::Library,
        "◔" => Ic::Chart,
        "⬇" | "↓" => Ic::Download,
        "↑" => Ic::Upload,
        "▣" => Ic::Image,
        "▫" => Ic::FileText,
        "!" | "⛨" => Ic::Shield,
        _ => return None,
    })
}

/// How an icon is drawn: rotated (radians, about its centre) and scaled.
#[derive(Clone, Copy, Debug)]
pub struct Xf { pub rot: f32, pub sx: f32, pub sy: f32 }
impl Xf { pub const NONE: Xf = Xf { rot: 0.0, sx: 1.0, sy: 1.0 }; }

/// Paints `ic` filling the square `rect` (the 24-unit grid maps onto it).
pub fn paint(p: &Painter, rect: Rect, ic: Ic, color: Color32) { paint_xf(p, rect, ic, color, Xf::NONE) }

/// Points of a rounded rectangle on the 24-unit grid, clockwise from the top-left corner's end.
fn rrect_pts(x: f32, y: f32, w: f32, h: f32, r: f32) -> Vec<(f32, f32)> {
    let r = r.min(w / 2.0).min(h / 2.0);
    let mut v = vec![];
    for (cx, cy, a0) in [(x + w - r, y + r, -FRAC_PI_2), (x + w - r, y + h - r, 0.0), (x + r, y + h - r, FRAC_PI_2), (x + r, y + r, PI)] {
        for i in 0..=6 { let a = a0 + FRAC_PI_2 * i as f32 / 6.0; v.push((cx + r * a.cos(), cy + r * a.sin())); }
    }
    v
}

/// Paints `ic` in `rect` with a transform.
pub fn paint_xf(p: &Painter, rect: Rect, ic: Ic, color: Color32, xf: Xf) {
    let s = rect.width().min(rect.height()) / 24.0;
    let c0 = rect.center();
    let (sin, cos) = xf.rot.sin_cos();
    let at = |x: f32, y: f32| -> Pos2 {
        let (dx, dy) = ((x - 12.0) * s * xf.sx, (y - 12.0) * s * xf.sy);
        c0 + vec2(dx * cos - dy * sin, dx * sin + dy * cos)
    };
    let w = (1.75 * s).max(1.15);
    let st = Stroke::new(w, color);
    let line = |pts: &[(f32, f32)]| { p.add(Shape::line(pts.iter().map(|&(x, y)| at(x, y)).collect(), st)); };
    let seg = |a: (f32, f32), b: (f32, f32)| { p.line_segment([at(a.0, a.1), at(b.0, b.1)], st); };
    let ring = |c: (f32, f32), rx: f32, ry: f32| -> Vec<Pos2> { (0..=40).map(|i| { let a = i as f32 / 40.0 * TAU; at(c.0 + rx * a.cos(), c.1 + ry * a.sin()) }).collect() };
    let circle = |c: (f32, f32), r: f32| { p.add(Shape::line(ring(c, r, r), st)); };
    let dot = |c: (f32, f32), r: f32| { p.circle_filled(at(c.0, c.1), r * s * (xf.sx + xf.sy) / 2.0, color); };
    let arc = |c: (f32, f32), r: f32, a0: f32, a1: f32| {
        let n = (((a1 - a0).abs() / TAU) * 36.0).ceil().max(4.0) as usize;
        let pts = (0..=n).map(|i| { let a = a0 + (a1 - a0) * i as f32 / n as f32; at(c.0 + r * a.cos(), c.1 + r * a.sin()) }).collect();
        p.add(Shape::line(pts, st));
    };
    let rrect = |x: f32, y: f32, ww: f32, hh: f32, r: f32| {
        let mut pts: Vec<Pos2> = rrect_pts(x, y, ww, hh, r).into_iter().map(|(a, b)| at(a, b)).collect();
        pts.push(pts[0]);
        p.add(Shape::line(pts, st));
    };
    match ic {
        Ic::Pen => {
            // square-pen
            line(&[(12.0, 3.0), (5.0, 3.0), (3.0, 5.0), (3.0, 19.0), (5.0, 21.0), (19.0, 21.0), (21.0, 19.0), (21.0, 12.0)]);
            line(&[(18.4, 2.6), (21.4, 5.6), (12.0, 15.0), (8.0, 16.0), (9.0, 12.0), (18.4, 2.6)]);
        }
        Ic::Diff => {
            // file-diff: plus over minus
            seg((12.0, 4.0), (12.0, 12.0)); seg((8.0, 8.0), (16.0, 8.0)); seg((8.0, 17.0), (16.0, 17.0));
            rrect(3.5, 1.5, 17.0, 21.0, 2.5);
        }
        Ic::PullRequest => {
            circle((6.0, 6.0), 2.6); circle((6.0, 18.0), 2.6); circle((18.0, 18.0), 2.6);
            seg((6.0, 8.6), (6.0, 15.4));
            line(&[(18.0, 15.4), (18.0, 9.0), (16.5, 6.6), (13.0, 6.0)]);
            line(&[(15.0, 3.6), (12.6, 6.0), (15.0, 8.4)]);
        }
        Ic::Runs => {
            // activity
            line(&[(2.0, 12.0), (6.0, 12.0), (9.0, 3.0), (15.0, 21.0), (18.0, 12.0), (22.0, 12.0)]);
        }
        Ic::Library => {
            // library: two books and a leaning one
            seg((5.0, 4.0), (5.0, 20.0)); seg((9.5, 4.0), (9.5, 20.0));
            line(&[(14.0, 6.0), (17.6, 4.8), (21.6, 18.8), (18.0, 20.0), (14.0, 6.0)]);
            seg((3.0, 20.5), (11.5, 20.5));
        }
        Ic::Cloud => {
            // Lucide "cloud": a big lobe over a base line with rounded ends.
            arc((8.0, 14.5), 5.5, PI * 0.5, PI * 1.4);
            arc((14.0, 11.0), 7.0, PI * 1.15, PI * 1.95);
            arc((17.5, 15.0), 5.0, -PI * 0.5, PI * 0.5);
            seg((8.0, 20.0), (17.5, 20.0));
        }
        Ic::Gear => {
            circle((12.0, 12.0), 3.0);
            // eight teeth around a ring
            let n = 8;
            let mut pts = vec![];
            for i in 0..n {
                let a = i as f32 / n as f32 * TAU - FRAC_PI_2;
                let half = TAU / n as f32 / 2.0;
                for (da, r) in [(-half * 0.95, 7.2), (-half * 0.5, 9.6), (half * 0.5, 9.6), (half * 0.95, 7.2)] {
                    pts.push(at(12.0 + r * (a + da).cos(), 12.0 + r * (a + da).sin()));
                }
            }
            pts.push(pts[0]);
            p.add(Shape::line(pts, st));
        }
        Ic::Refresh => {
            // Lucide "rotate-cw": an open circle with a bold corner arrowhead at the top right.
            arc((12.0, 12.0), 8.5, -PI * 0.22, PI * 1.5);
            line(&[(21.0, 3.0), (21.0, 8.5), (15.5, 8.5)]);
        }
        Ic::Help => {
            circle((12.0, 12.0), 9.5);
            arc((12.0, 9.5), 2.8, PI * 1.05, PI * 2.3);
            line(&[(13.3, 12.0), (12.0, 13.2), (12.0, 14.0)]);
            dot((12.0, 17.2), 1.2);
        }
        Ic::Command => {
            seg((9.0, 6.0), (9.0, 18.0)); seg((15.0, 6.0), (15.0, 18.0)); seg((6.0, 9.0), (18.0, 9.0)); seg((6.0, 15.0), (18.0, 15.0));
            arc((6.0, 6.0), 3.0, 0.0, -1.5 * PI);
            arc((18.0, 6.0), 3.0, PI, 2.5 * PI);
            arc((6.0, 18.0), 3.0, -FRAC_PI_2, -2.0 * PI);
            arc((18.0, 18.0), 3.0, -FRAC_PI_2, PI);
        }
        Ic::PanelRight => { rrect(3.0, 3.0, 18.0, 18.0, 3.0); seg((15.0, 3.0), (15.0, 21.0)); }
        Ic::PanelBottom => { rrect(3.0, 3.0, 18.0, 18.0, 3.0); seg((3.0, 15.0), (21.0, 15.0)); }
        Ic::Paperclip => {
            line(&[(20.0, 11.2), (11.6, 19.6)]);
            arc((8.4, 16.4), 4.5, PI * 0.25, PI * 1.25);
            line(&[(5.2, 13.2), (14.6, 3.8)]);
            arc((16.8, 6.0), 3.1, PI * 1.25, PI * 2.25);
            line(&[(19.0, 8.2), (10.6, 16.6)]);
            arc((9.2, 15.2), 2.0, PI * 0.25, PI * 1.25);
            line(&[(7.8, 13.8), (15.4, 6.2)]);
        }
        Ic::At => {
            circle((12.0, 12.0), 4.0);
            seg((16.0, 8.0), (16.0, 13.0));
            arc((19.0, 13.0), 3.0, PI, 0.0);
            seg((22.0, 13.0), (22.0, 12.0));
            arc((12.0, 12.0), 10.0, 0.0, -(TAU - 0.927));
        }
        Ic::Play => {
            p.add(Shape::closed_line(vec![at(7.0, 4.5), at(19.5, 12.0), at(7.0, 19.5)], st));
        }
        Ic::Stop => { p.add(Shape::convex_polygon(rrect_pts(6.0, 6.0, 12.0, 12.0, 2.0).into_iter().map(|(a, b)| at(a, b)).collect(), color, Stroke::NONE)); }
        Ic::Close => { seg((6.0, 6.0), (18.0, 18.0)); seg((18.0, 6.0), (6.0, 18.0)); }
        Ic::Popout => {
            // app-window with a raised corner: opens in its own window (no arrow)
            line(&[(10.0, 4.0), (5.0, 4.0), (3.0, 6.0), (3.0, 19.0), (5.0, 21.0), (18.0, 21.0), (20.0, 19.0), (20.0, 14.0)]);
            rrect(13.0, 3.0, 8.0, 8.0, 1.6);
        }
        Ic::Copy => { rrect(8.0, 8.0, 13.0, 13.0, 2.5); line(&[(16.0, 8.0), (16.0, 5.0), (14.0, 3.0), (5.0, 3.0), (3.0, 5.0), (3.0, 14.0), (5.0, 16.0), (8.0, 16.0)]); }
        Ic::Trash => {
            seg((3.0, 6.0), (21.0, 6.0));
            line(&[(19.0, 6.0), (18.0, 20.0), (16.5, 21.5), (7.5, 21.5), (6.0, 20.0), (5.0, 6.0)]);
            line(&[(8.5, 6.0), (8.5, 3.5), (9.5, 2.5), (14.5, 2.5), (15.5, 3.5), (15.5, 6.0)]);
            seg((10.0, 11.0), (10.0, 17.0)); seg((14.0, 11.0), (14.0, 17.0));
        }
        Ic::Plus => { seg((12.0, 5.0), (12.0, 19.0)); seg((5.0, 12.0), (19.0, 12.0)); }
        Ic::Minus => { seg((5.0, 12.0), (19.0, 12.0)); }
        Ic::Clone => {
            // git-fork
            circle((12.0, 18.0), 2.6); circle((6.0, 6.0), 2.6); circle((18.0, 6.0), 2.6);
            line(&[(6.0, 8.6), (6.0, 10.0), (7.5, 12.0), (16.5, 12.0), (18.0, 10.0), (18.0, 8.6)]);
            seg((12.0, 12.0), (12.0, 15.4));
        }
        Ic::Terminal => { rrect(2.5, 3.5, 19.0, 17.0, 3.0); line(&[(7.0, 9.0), (10.5, 12.0), (7.0, 15.0)]); seg((12.5, 15.5), (17.0, 15.5)); }
        Ic::Package => {
            line(&[(12.0, 2.5), (20.5, 7.0), (20.5, 17.0), (12.0, 21.5), (3.5, 17.0), (3.5, 7.0), (12.0, 2.5)]);
            line(&[(3.8, 7.2), (12.0, 11.6), (20.2, 7.2)]); seg((12.0, 11.6), (12.0, 21.3));
            seg((7.8, 4.8), (16.2, 9.4));
        }
        Ic::Folder => {
            line(&[(3.0, 7.0), (3.0, 18.0), (5.0, 20.0), (19.0, 20.0), (21.0, 18.0), (21.0, 9.0), (19.0, 7.0), (12.0, 7.0), (10.0, 4.0), (5.0, 4.0), (3.0, 6.0), (3.0, 7.0)]);
        }
        Ic::Branch => {
            circle((6.0, 18.0), 2.6); circle((18.0, 6.0), 2.6);
            seg((6.0, 3.0), (6.0, 15.4));
            line(&[(18.0, 8.6), (18.0, 9.5), (15.0, 12.5), (9.0, 12.5), (6.0, 15.4)]);
        }
        Ic::Compact => {
            // fold: two chevrons pointing at a line
            line(&[(8.0, 3.5), (12.0, 7.5), (16.0, 3.5)]); line(&[(8.0, 20.5), (12.0, 16.5), (16.0, 20.5)]);
            seg((4.0, 12.0), (20.0, 12.0));
        }
        Ic::Search => { circle((10.5, 10.5), 6.5); seg((15.3, 15.3), (20.5, 20.5)); }
        Ic::ChevronDown => { line(&[(6.0, 9.0), (12.0, 15.0), (18.0, 9.0)]); }
        Ic::Check => { line(&[(4.5, 12.5), (9.5, 17.5), (19.5, 6.5)]); }
        Ic::Phone => { rrect(6.0, 2.0, 12.0, 20.0, 2.5); seg((10.5, 18.0), (13.5, 18.0)); }
        Ic::Home => { line(&[(3.0, 10.0), (12.0, 3.0), (21.0, 10.0)]); line(&[(5.0, 8.5), (5.0, 20.0), (19.0, 20.0), (19.0, 8.5)]); line(&[(10.0, 20.0), (10.0, 14.0), (14.0, 14.0), (14.0, 20.0)]); }
        Ic::Sliders => {
            seg((4.0, 7.0), (20.0, 7.0)); seg((4.0, 17.0), (20.0, 17.0));
            p.circle_filled(at(9.0, 7.0), 2.6 * s, t::RAISED2); circle((9.0, 7.0), 2.6);
            p.circle_filled(at(15.0, 17.0), 2.6 * s, t::RAISED2); circle((15.0, 17.0), 2.6);
        }
        Ic::Globe => { circle((12.0, 12.0), 9.5); seg((2.5, 12.0), (21.5, 12.0)); p.add(Shape::line(ring((12.0, 12.0), 4.0, 9.5), st)); }
        Ic::Image => { rrect(3.0, 3.0, 18.0, 18.0, 3.0); circle((9.0, 9.0), 1.8); line(&[(21.0, 15.0), (16.0, 10.0), (5.0, 21.0)]); }
        Ic::Mic => { rrect(9.0, 2.5, 6.0, 12.0, 3.0); arc((12.0, 11.0), 6.5, 0.0, PI); seg((12.0, 17.5), (12.0, 21.5)); }
        Ic::External => {
            // square-arrow-out-up-right: open in another app
            line(&[(21.0, 13.0), (21.0, 19.0), (19.0, 21.0), (5.0, 21.0), (3.0, 19.0), (3.0, 5.0), (5.0, 3.0), (11.0, 3.0)]);
            line(&[(15.0, 3.0), (21.0, 3.0), (21.0, 9.0)]); seg((10.0, 14.0), (21.0, 3.0));
        }
        Ic::Key => { circle((7.5, 15.5), 4.5); seg((10.7, 12.3), (21.0, 2.0)); seg((15.5, 7.5), (18.5, 10.5)); seg((18.5, 4.5), (21.0, 7.0)); }
        Ic::BookOpen => {
            line(&[(12.0, 7.0), (10.6, 4.3), (8.0, 3.0), (3.0, 3.0), (2.0, 4.0), (2.0, 17.0), (3.0, 18.0), (9.0, 18.0), (11.0, 19.0), (12.0, 21.0)]);
            line(&[(12.0, 7.0), (13.4, 4.3), (16.0, 3.0), (21.0, 3.0), (22.0, 4.0), (22.0, 17.0), (21.0, 18.0), (15.0, 18.0), (13.0, 19.0), (12.0, 21.0)]);
            seg((12.0, 7.0), (12.0, 21.0));
        }
        Ic::Info => { circle((12.0, 12.0), 9.5); seg((12.0, 16.5), (12.0, 11.5)); dot((12.0, 7.8), 1.2); }
        Ic::Chat => { line(&[(7.5, 20.0), (3.0, 21.0), (4.2, 16.7), (3.0, 12.0), (4.5, 7.2), (8.2, 4.0), (12.0, 3.0), (16.5, 4.2), (19.8, 7.4), (21.0, 12.0), (19.8, 16.5), (16.5, 19.8), (12.0, 21.0), (7.5, 20.0)]); }
        Ic::Upload => { seg((12.0, 3.0), (12.0, 15.0)); line(&[(7.0, 8.0), (12.0, 3.0), (17.0, 8.0)]); line(&[(3.0, 15.0), (3.0, 19.0), (5.0, 21.0), (19.0, 21.0), (21.0, 19.0), (21.0, 15.0)]); }
        Ic::Download => { seg((12.0, 3.0), (12.0, 15.0)); line(&[(7.0, 10.0), (12.0, 15.0), (17.0, 10.0)]); line(&[(3.0, 15.0), (3.0, 19.0), (5.0, 21.0), (19.0, 21.0), (21.0, 19.0), (21.0, 15.0)]); }
        Ic::Music => { circle((6.0, 18.0), 3.0); circle((18.0, 16.0), 3.0); line(&[(9.0, 18.0), (9.0, 5.0), (21.0, 3.0), (21.0, 16.0)]); }
        Ic::Film => {
            rrect(3.0, 3.0, 18.0, 18.0, 2.5); seg((7.5, 3.0), (7.5, 21.0)); seg((16.5, 3.0), (16.5, 21.0)); seg((3.0, 12.0), (21.0, 12.0));
            seg((3.0, 7.5), (7.5, 7.5)); seg((3.0, 16.5), (7.5, 16.5)); seg((16.5, 7.5), (21.0, 7.5)); seg((16.5, 16.5), (21.0, 16.5));
        }
        Ic::FileText => {
            line(&[(14.0, 2.0), (6.0, 2.0), (4.0, 4.0), (4.0, 20.0), (6.0, 22.0), (18.0, 22.0), (20.0, 20.0), (20.0, 8.0), (14.0, 2.0)]);
            line(&[(14.0, 2.0), (14.0, 8.0), (20.0, 8.0)]); seg((8.0, 13.0), (16.0, 13.0)); seg((8.0, 17.0), (16.0, 17.0)); seg((8.0, 9.0), (10.0, 9.0));
        }
        Ic::Pause => {
            for x in [6.0, 14.0] { p.add(Shape::convex_polygon(rrect_pts(x, 4.0, 4.0, 16.0, 1.2).into_iter().map(|(a, b)| at(a, b)).collect(), color, Stroke::NONE)); }
        }
        Ic::Volume | Ic::VolumeX => {
            line(&[(11.0, 5.0), (6.0, 9.0), (2.0, 9.0), (2.0, 15.0), (6.0, 15.0), (11.0, 19.0), (11.0, 5.0)]);
            if ic == Ic::Volume { arc((12.0, 12.0), 5.0, -PI / 4.0, PI / 4.0); arc((12.0, 12.0), 9.0, -PI / 4.0, PI / 4.0); }
            else { seg((22.0, 9.0), (16.0, 15.0)); seg((16.0, 9.0), (22.0, 15.0)); }
        }
        Ic::Chart => { line(&[(3.0, 3.0), (3.0, 21.0), (21.0, 21.0)]); seg((8.0, 17.0), (8.0, 13.0)); seg((13.0, 17.0), (13.0, 7.0)); seg((18.0, 17.0), (18.0, 10.5)); }
        Ic::Shield => { line(&[(12.0, 22.0), (5.5, 18.8), (4.0, 16.0), (4.0, 6.0), (12.0, 2.5), (20.0, 6.0), (20.0, 16.0), (18.5, 18.8), (12.0, 22.0)]); }
        Ic::Bot => {
            rrect(4.0, 8.0, 16.0, 12.0, 2.5); line(&[(12.0, 8.0), (12.0, 4.0), (8.0, 4.0)]);
            seg((2.0, 14.0), (4.0, 14.0)); seg((20.0, 14.0), (22.0, 14.0)); seg((9.0, 13.0), (9.0, 15.0)); seg((15.0, 13.0), (15.0, 15.0));
        }
        Ic::Bulb => {
            arc((12.0, 8.5), 6.0, PI * 0.75, PI * 2.25);
            line(&[(16.24, 12.74), (15.0, 14.5), (15.0, 15.5)]); line(&[(7.76, 12.74), (9.0, 14.5), (9.0, 15.5)]);
            seg((9.0, 18.5), (15.0, 18.5)); seg((10.0, 21.5), (14.0, 21.5));
        }
        Ic::Plug => {
            seg((9.0, 2.0), (9.0, 8.0)); seg((15.0, 2.0), (15.0, 8.0)); seg((12.0, 17.0), (12.0, 22.0));
            line(&[(6.0, 13.0), (6.0, 8.0), (18.0, 8.0), (18.0, 13.0)]); arc((14.0, 13.0), 4.0, 0.0, PI * 0.5); arc((10.0, 13.0), 4.0, PI * 0.5, PI); seg((10.0, 17.0), (14.0, 17.0));
        }
        Ic::Clock => { arc((12.0, 12.0), 10.0, 0.0, TAU); line(&[(12.0, 6.0), (12.0, 12.0), (16.0, 14.0)]); }
        Ic::Link => {
            line(&[(9.0, 17.0), (7.0, 17.0)]); arc((7.0, 12.0), 5.0, PI * 0.5, PI * 1.5); line(&[(7.0, 7.0), (9.0, 7.0)]);
            line(&[(15.0, 7.0), (17.0, 7.0)]); arc((17.0, 12.0), 5.0, -PI * 0.5, PI * 0.5); line(&[(17.0, 17.0), (15.0, 17.0)]); seg((8.0, 12.0), (16.0, 12.0));
        }
        Ic::Unlink => {
            line(&[(9.0, 17.0), (7.0, 17.0)]); arc((7.0, 12.0), 5.0, PI * 0.5, PI * 1.5); line(&[(7.0, 7.0), (9.0, 7.0)]);
            line(&[(15.0, 7.0), (17.0, 7.0)]); arc((17.0, 12.0), 5.0, -PI * 0.5, PI * 0.5); line(&[(17.0, 17.0), (15.0, 17.0)]); seg((12.0, 4.0), (12.0, 20.0));
        }
        Ic::Expand => { line(&[(15.0, 3.0), (21.0, 3.0), (21.0, 9.0)]); line(&[(9.0, 21.0), (3.0, 21.0), (3.0, 15.0)]); seg((21.0, 3.0), (14.0, 10.0)); seg((3.0, 21.0), (10.0, 14.0)); }
        Ic::ChevronLeft => { line(&[(15.0, 18.0), (9.0, 12.0), (15.0, 6.0)]); }
        Ic::ChevronRight => { line(&[(9.0, 18.0), (15.0, 12.0), (9.0, 6.0)]); }
    }
}

/// Square icon button (the drawn icon), filled when active: the same look as `widgets::icon`. The tile fades in
/// on hover and the button gives a little when pressed.
/// How much of an icon button its icon fills.
pub const FILL: f32 = 0.64;

pub fn button(ui: &mut Ui, ic: Ic, size: f32, active: bool) -> Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(size, size), Sense::click());
    if ui.is_rect_visible(rect) {
        let hover = resp.hovered();
        let ctx = ui.ctx().clone();
        let fill = crate::anim::spring(&ctx, resp.id.with("fill"), if hover || active { 1.0 } else { 0.0 }, crate::anim::SMOOTH);
        let k = crate::anim::press(&ctx, resp.id, resp.is_pointer_button_down_on());
        if fill > 0.01 { ui.painter().rect_filled(Rect::from_center_size(rect.center(), rect.size() * k), soft(size, 26.0), alpha(if active { LIFT } else { RAISED2 }, fill)); }
        let fg = if active || hover { TEXT } else { TEXT3 };
        paint(ui.painter(), Rect::from_center_size(rect.center(), vec2(size, size) * FILL * k), ic, fg);
    }
    if resp.hovered() { ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand); }
    resp
}

/// An icon with a word next to it ("Copy", "Open"): for actions whose icon alone could be misread.
/// `done` swaps the icon for a check (e.g. "Copied").
pub fn labeled(ui: &mut Ui, ic: Ic, label: &str, done: Option<&str>) -> Response {
    let text = done.unwrap_or(label);
    let g = crate::widgets::galley(ui, text, t::ui_m(11.0), TEXT, 0.0);
    let size = vec2(g.size().x + 42.0, 28.0);
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    if ui.is_rect_visible(rect) {
        let ctx = ui.ctx().clone();
        let hover = resp.hovered();
        let r = Rect::from_center_size(rect.center(), rect.size() * crate::anim::press(&ctx, resp.id, resp.is_pointer_button_down_on()));
        ui.painter().rect_filled(r, soft(r.height(), 26.0), if hover { LIFT } else { RAISED2 });
        let ix = r.left() + 18.0;
        if done.is_some() {
            let k = crate::anim::pop(&ctx, resp.id.with("done"), true);
            paint_xf(ui.painter(), Rect::from_center_size(pos2(ix, r.center().y), vec2(16.0, 16.0)), Ic::Check, MINT, Xf { rot: 0.0, sx: k, sy: k });
        } else {
            let _ = crate::anim::pop(&ctx, resp.id.with("done"), false);
            at(ui.painter(), pos2(ix, r.center().y), 16.0, ic, if hover { TEXT } else { TEXT2 });
        }
        ui.painter().galley_with_override_text_color(pos2(r.left() + 31.0, r.center().y - g.size().y / 2.0), g, if done.is_some() { MINT } else if hover { TEXT } else { TEXT2 });
    }
    if resp.hovered() { ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand); }
    resp
}

/// Clickable text with its icon in front.
pub fn link(ui: &mut Ui, ic: Ic, label: &str, color: Color32) -> Response {
    let g = crate::widgets::galley(ui, label, t::ui_m(11.0), color, 0.0);
    let (rect, resp) = ui.allocate_exact_size(vec2(g.size().x + 22.0, 24.0), Sense::click());
    let c = if resp.hovered() { TEXT } else { color };
    at(ui.painter(), pos2(rect.left() + 8.0, rect.center().y), 16.0, ic, c);
    ui.painter().galley_with_override_text_color(pos2(rect.left() + 22.0, rect.center().y - g.size().y / 2.0), g, c);
    if resp.hovered() { ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand); }
    resp
}

/// A button that opens a list: the choice, then a chevron.
pub fn dropdown(ui: &mut Ui, label: &str) -> Response {
    let g = crate::widgets::galley(ui, label, t::ui_m(11.0), TEXT, 0.0);
    let (rect, resp) = ui.allocate_exact_size(vec2(g.size().x + 38.0, 28.0), Sense::click());
    ui.painter().rect_filled(rect, soft(rect.height(), 9.0), if resp.hovered() { mix(LIFT, TEXT, 0.07) } else { LIFT });
    ui.painter().galley(pos2(rect.left() + 10.0, rect.center().y - g.size().y / 2.0), g, TEXT);
    at(ui.painter(), pos2(rect.right() - 16.0, rect.center().y), 15.0, Ic::ChevronDown, TEXT2);
    if resp.hovered() { ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand); }
    resp
}

/// The icon alone at `size`, inline in a layout.
pub fn glyph(ui: &mut Ui, ic: Ic, size: f32, color: Color32) -> Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(size, size), Sense::hover());
    if ui.is_rect_visible(rect) { paint(ui.painter(), rect, ic, color); }
    resp
}

/// Paints `ic` centred on `c` at `size` (for rows painted by hand).
pub fn at(p: &Painter, c: Pos2, size: f32, ic: Ic, color: Color32) { paint(p, Rect::from_center_size(c, vec2(size, size)), ic, color); }

#[allow(dead_code)]
pub const ALL: [Ic; 61] = [Ic::Pen, Ic::Diff, Ic::PullRequest, Ic::Runs, Ic::Library, Ic::Cloud, Ic::Gear, Ic::Refresh, Ic::Help, Ic::Command, Ic::PanelRight,
    Ic::PanelBottom, Ic::Paperclip, Ic::At, Ic::Play, Ic::Stop, Ic::Close, Ic::Popout, Ic::Copy, Ic::Trash, Ic::Plus, Ic::Minus, Ic::Clone, Ic::Terminal,
    Ic::Package, Ic::Folder, Ic::Branch, Ic::Compact, Ic::Search, Ic::ChevronDown, Ic::Check, Ic::Phone, Ic::Home,
    Ic::Sliders, Ic::Globe, Ic::Image, Ic::Mic, Ic::External, Ic::Key, Ic::BookOpen, Ic::Info, Ic::Download, Ic::Music, Ic::Film, Ic::FileText,
    Ic::Pause, Ic::Volume, Ic::VolumeX, Ic::Chart, Ic::Shield, Ic::Bot, Ic::Bulb, Ic::Expand, Ic::ChevronLeft, Ic::ChevronRight, Ic::Plug,
    Ic::Clock, Ic::Link, Ic::Unlink, Ic::Chat, Ic::Upload];

/// Snapshot helper: every icon on a grid, to check them by eye.
#[allow(dead_code)]
pub fn sheet(ui: &mut Ui) {
    egui::Grid::new("icon-sheet").spacing(vec2(18.0, 14.0)).show(ui, |ui| {
        for (i, ic) in ALL.iter().enumerate() {
            ui.vertical(|ui| {
                ui.set_width(80.0);
                glyph(ui, *ic, 28.0, TEXT);
                ui.label(egui::RichText::new(format!("{ic:?}")).size(9.0).color(TEXT3));
            });
            if i % 8 == 7 { ui.end_row(); }
        }
    });
    let _ = pos2(0.0, 0.0);
}
