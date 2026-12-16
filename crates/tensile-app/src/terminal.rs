//! The terminal drawer (T3 Code style): login shells in pseudo-terminals, drawn inside the app under the open
//! screen. ⌘J shows or hides it; tabs hold several shells, each starting in the open project (or the home folder).
//! A shell's output goes through a VT parser (`vt100`) into a cell grid that is painted every frame; keys and pastes
//! are written back to the shell. Wheel scrolls the scrollback; drag selects; ⌘C copies the selection.
use crate::icons::{self, Ic};
use crate::theme::{self as t, *};
use eframe::egui::{self, pos2, vec2, Color32, CornerRadius, Event, Key, Rect, Sense, Ui};
use portable_pty::{native_pty_system, CommandBuilder, MasterPty, PtySize};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

const SCROLLBACK: usize = 5000;
const FONT: f32 = 12.0;

pub struct TerminalPanel {
    tabs: Vec<Shell>,
    active: usize,
    next_id: u32,
    error: Option<String>,
    /// Keyboard focus was asked for (⌘J, a new tab) and the shell doesn't have it yet.
    want_focus: bool,
}

struct Shell {
    id: u32,
    cwd: PathBuf,
    parser: Arc<Mutex<vt100::Parser>>,
    writer: Box<dyn Write + Send>,
    master: Box<dyn MasterPty + Send>,
    child: Box<dyn portable_pty::Child + Send + Sync>,
    alive: Arc<AtomicBool>,
    size: (u16, u16),
    /// Rows scrolled back from the bottom.
    scroll: usize,
    /// Selection in grid cells, (row, col) start and end as dragged (rows relative to the visible screen).
    sel: Option<((u16, u16), (u16, u16))>,
}

impl Default for TerminalPanel { fn default() -> Self { Self::new() } }

impl TerminalPanel {
    pub fn new() -> Self { Self { tabs: vec![], active: 0, next_id: 1, error: None, want_focus: false } }

    /// Ends every shell (app quit).
    pub fn shutdown(&mut self) { for s in &mut self.tabs { let _ = s.child.kill(); } self.tabs.clear(); }

    fn open(&mut self, ctx: &egui::Context, cwd: &Path) {
        match Shell::spawn(ctx, self.next_id, cwd, (24, 100)) {
            Ok(s) => { self.next_id += 1; self.tabs.push(s); self.active = self.tabs.len() - 1; self.error = None; self.want_focus = true; }
            Err(e) => self.error = Some(e),
        }
    }

    /// Draws the tab strip and the active shell into `ui` (the whole drawer). Starts a first shell in `cwd` when there
    /// is none. `focus` asks for keyboard focus (just opened with ⌘J). Returns true when the user closed the drawer.
    pub fn show(&mut self, ui: &mut Ui, cwd: Option<&Path>, focus: bool) -> bool {
        let home = crate::bridge::home();
        let start = cwd.map(Path::to_path_buf).unwrap_or(home);
        if self.tabs.is_empty() && self.error.is_none() { self.open(ui.ctx(), &start); }
        let mut close_drawer = false;
        let mut close_tab: Option<usize> = None;
        // Tab strip.
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            ui.add_space(6.0);
            for (i, sh) in self.tabs.iter().enumerate() {
                let name = sh.cwd.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| "~".into());
                let label = if sh.alive.load(Ordering::Relaxed) { name } else { format!("{name} (ended)") };
                let g = crate::widgets::galley(ui, &label, t::ui(11.5), TEXT2, 0.0);
                let (rect, resp) = ui.allocate_exact_size(vec2(g.size().x + 54.0, 26.0), Sense::click());
                let active = i == self.active;
                let p = ui.painter();
                if active { p.rect_filled(rect, CornerRadius::same(7), RAISED2); } else if resp.hovered() { p.rect_filled(rect, CornerRadius::same(7), RAISED); }
                icons::at(p, pos2(rect.left() + 14.0, rect.center().y), 13.0, Ic::Terminal, if active { TEXT2 } else { TEXT4 });
                p.galley(pos2(rect.left() + 26.0, rect.center().y - g.size().y / 2.0), g, if active { TEXT } else { TEXT3 });
                let xr = Rect::from_center_size(pos2(rect.right() - 13.0, rect.center().y), vec2(16.0, 16.0));
                let xh = ui.rect_contains_pointer(xr);
                if xh { p.rect_filled(xr, CornerRadius::same(4), LIFT); }
                if active || resp.hovered() { icons::at(p, xr.center(), 10.0, Ic::Close, if xh { TEXT } else { TEXT3 }); }
                if resp.clicked() { if xh { close_tab = Some(i); } else { self.active = i; } }
                if resp.hovered() { ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand); }
            }
            if crate::widgets::icon(ui, "+", 24.0, false).on_hover_text("New terminal").clicked() { self.open(ui.ctx(), &start); }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.add_space(6.0);
                if icons::button(ui, Ic::Close, 24.0, false).on_hover_text("Hide terminal  ⌘J").clicked() { close_drawer = true; }
            });
        });
        if let Some(i) = close_tab {
            let mut sh = self.tabs.remove(i);
            let _ = sh.child.kill();
            if self.tabs.is_empty() { self.active = 0; return true; }
            self.active = self.active.min(self.tabs.len() - 1);
        }
        if let Some(e) = &self.error {
            ui.add_space(8.0);
            crate::widgets::wrap(ui, format!("Couldn't start a shell: {e}"), t::ui(12.0), EMBER);
            return close_drawer;
        }
        if focus { self.want_focus = true; }
        let Some(sh) = self.tabs.get_mut(self.active) else { return close_drawer };
        if sh.ui(ui, self.want_focus) { self.want_focus = false; }
        close_drawer
    }
}

impl Shell {
    fn spawn(ctx: &egui::Context, id: u32, cwd: &Path, (rows, cols): (u16, u16)) -> Result<Shell, String> {
        let pty = native_pty_system().openpty(PtySize { rows, cols, pixel_width: 0, pixel_height: 0 }).map_err(|e| e.to_string())?;
        let shell = std::env::var("SHELL").ok().filter(|s| Path::new(s).exists()).unwrap_or_else(|| "/bin/zsh".into());
        let mut cmd = CommandBuilder::new(&shell);
        cmd.arg("-l");
        cmd.cwd(cwd);
        cmd.env("TERM", "xterm-256color");
        cmd.env("COLORTERM", "truecolor");
        cmd.env("TERM_PROGRAM", "Tensile");
        // The app's own environment from a Finder launch has no locale; shells print warnings without one.
        if std::env::var("LANG").is_err() { cmd.env("LANG", "en_US.UTF-8"); }
        let child = pty.slave.spawn_command(cmd).map_err(|e| e.to_string())?;
        drop(pty.slave);
        let mut reader = pty.master.try_clone_reader().map_err(|e| e.to_string())?;
        let writer = pty.master.take_writer().map_err(|e| e.to_string())?;
        let parser = Arc::new(Mutex::new(vt100::Parser::new(rows, cols, SCROLLBACK)));
        let alive = Arc::new(AtomicBool::new(true));
        let (p2, a2, ctx2) = (parser.clone(), alive.clone(), ctx.clone());
        std::thread::Builder::new().name(format!("tensile-term-{id}")).spawn(move || {
            let mut buf = [0u8; 16384];
            loop {
                match reader.read(&mut buf) {
                    Ok(0) | Err(_) => break,
                    Ok(n) => { if let Ok(mut p) = p2.lock() { p.process(&buf[..n]); } ctx2.request_repaint(); }
                }
            }
            a2.store(false, Ordering::Relaxed);
            ctx2.request_repaint();
        }).map_err(|e| e.to_string())?;
        Ok(Shell { id, cwd: cwd.to_path_buf(), parser, writer, master: pty.master, child, alive, size: (rows, cols), scroll: 0, sel: None })
    }

    fn write(&mut self, bytes: &[u8]) {
        if bytes.is_empty() { return; }
        let _ = self.writer.write_all(bytes);
        let _ = self.writer.flush();
        if self.scroll != 0 { self.scroll = 0; if let Ok(mut p) = self.parser.lock() { p.set_scrollback(0); } }
        self.sel = None;
    }

    /// Draws the shell and handles its input. Returns whether it has keyboard focus.
    fn ui(&mut self, ui: &mut Ui, focus: bool) -> bool {
        let font = t::mono(FONT);
        let cell = ui.fonts_mut(|f| vec2(f.glyph_width(&font, 'M'), f.row_height(&font))).max(vec2(4.0, 8.0));
        let outer = ui.available_rect_before_wrap();
        let area = outer.shrink2(vec2(12.0, 6.0));
        let cols = ((area.width() / cell.x).floor() as u16).max(10);
        let rows = ((area.height() / cell.y).floor() as u16).max(2);
        if (rows, cols) != self.size {
            self.size = (rows, cols);
            let _ = self.master.resize(PtySize { rows, cols, pixel_width: 0, pixel_height: 0 });
            if let Ok(mut p) = self.parser.lock() { p.set_size(rows, cols); }
        }
        let id = egui::Id::new(("tensile-term", self.id));
        let resp = ui.interact(outer, id, Sense::click_and_drag());
        ui.allocate_rect(outer, Sense::hover());
        if focus || resp.clicked() || resp.drag_started() { resp.request_focus(); }
        let focused = resp.has_focus();
        if focused {
            // Keep Tab, arrows and Escape for the shell instead of egui's focus movement.
            ui.memory_mut(|m| m.set_focus_lock_filter(id, egui::EventFilter { tab: true, horizontal_arrows: true, vertical_arrows: true, escape: true }));
        }
        let cell_at = |p: egui::Pos2| -> (u16, u16) {
            let c = ((p.x - area.left()) / cell.x).floor().clamp(0.0, (cols - 1) as f32) as u16;
            let r = ((p.y - area.top()) / cell.y).floor().clamp(0.0, (rows - 1) as f32) as u16;
            (r, c)
        };
        if resp.drag_started() { if let Some(p) = resp.interact_pointer_pos() { let c = cell_at(p); self.sel = Some((c, c)); } }
        if resp.dragged() { if let (Some(p), Some(s)) = (resp.interact_pointer_pos(), self.sel.as_mut()) { s.1 = cell_at(p); } }
        if resp.clicked() { self.sel = None; }
        // Wheel: scrollback.
        if resp.hovered() || resp.contains_pointer() {
            let dy = ui.input(|i| i.smooth_scroll_delta.y);
            if dy.abs() > 0.0 {
                let alt = self.parser.lock().map(|p| p.screen().alternate_screen()).unwrap_or(false);
                if alt {
                    // Full-screen programs (less, vim) get arrow keys instead.
                    let n = (dy.abs() / cell.y).ceil() as usize;
                    let seq: &[u8] = if dy > 0.0 { b"\x1b[A" } else { b"\x1b[B" };
                    for _ in 0..n.min(10) { let _ = self.writer.write_all(seq); }
                    let _ = self.writer.flush();
                } else {
                    let lines = (dy / cell.y).round() as i64;
                    let next = (self.scroll as i64 + lines).clamp(0, SCROLLBACK as i64) as usize;
                    if let Ok(mut p) = self.parser.lock() { p.set_scrollback(next); self.scroll = p.screen().scrollback(); }
                }
            }
        }
        if focused { self.input(ui); }

        // Paint.
        let painter = ui.painter_at(outer);
        painter.rect_filled(outer, 0.0, TERM_BG);
        let Ok(parser) = self.parser.lock() else { return focused };
        let screen = parser.screen();
        let sel = self.sel.map(|(a, b)| if a <= b { (a, b) } else { (b, a) });
        let in_sel = |r: u16, c: u16| sel.is_some_and(|(a, b)| (r, c) >= a && (r, c) <= b && a != b);
        for r in 0..rows {
            let y = area.top() + r as f32 * cell.y;
            let mut job = egui::text::LayoutJob::default();
            let mut c = 0u16;
            while c < cols {
                let Some(cl) = screen.cell(r, c) else { break };
                if cl.is_wide_continuation() { c += 1; continue; }
                let (mut fg, mut bg) = (color(cl.fgcolor(), true).unwrap_or(TERM_FG), color(cl.bgcolor(), false));
                if cl.bold() && matches!(cl.fgcolor(), vt100::Color::Idx(0..=7)) { if let vt100::Color::Idx(i) = cl.fgcolor() { fg = palette(i + 8); } }
                if cl.inverse() { let f = fg; fg = bg.unwrap_or(TERM_BG); bg = Some(f); }
                if in_sel(r, c) { bg = Some(SELECTION); }
                let w = if cl.is_wide() { 2.0 } else { 1.0 };
                if let Some(b) = bg { painter.rect_filled(Rect::from_min_size(pos2(area.left() + c as f32 * cell.x, y), vec2(cell.x * w, cell.y)), 0.0, b); }
                let s = if cl.has_contents() { cl.contents() } else { " ".to_string() };
                let mut fmt = egui::TextFormat { font_id: if cl.bold() { t::mono_b(FONT) } else { font.clone() }, color: fg, ..Default::default() };
                if cl.underline() { fmt.underline = egui::Stroke::new(1.0_f32, fg); }
                if cl.italic() { fmt.italics = true; }
                job.append(&s, 0.0, fmt);
                c += if cl.is_wide() { 2 } else { 1 };
            }
            job.wrap.max_width = f32::INFINITY;
            let g = ui.fonts_mut(|f| f.layout_job(job));
            painter.galley(pos2(area.left(), y), g, TEXT);
        }
        // Cursor (only on the live screen).
        if self.scroll == 0 && !screen.hide_cursor() {
            let (cr, cc) = screen.cursor_position();
            let r = Rect::from_min_size(pos2(area.left() + cc as f32 * cell.x, area.top() + cr as f32 * cell.y), cell);
            if focused { painter.rect_filled(r, 1.0, alpha(TEXT, 0.85)); } else { painter.rect_stroke(r.shrink(0.5), 1.0, egui::Stroke::new(1.0_f32, TEXT3), egui::StrokeKind::Inside); }
            if focused {
                if let Some(cl) = screen.cell(cr, cc) { if cl.has_contents() { painter.text(r.left_top(), egui::Align2::LEFT_TOP, cl.contents(), font.clone(), TERM_BG); } }
            }
        }
        if self.scroll > 0 {
            let tag = format!("{} lines up", self.scroll);
            let g = crate::widgets::galley(ui, &tag, t::mono(9.5), TEXT3, 0.0);
            let rr = Rect::from_min_size(pos2(outer.right() - g.size().x - 22.0, outer.top() + 6.0), g.size() + vec2(12.0, 6.0));
            painter.rect_filled(rr, CornerRadius::same(6), RAISED2);
            painter.galley(rr.min + vec2(6.0, 3.0), g, TEXT3);
        }
        // ⌘C with a selection copies it (handled here: we have the grid).
        if let Some((a, b)) = sel.filter(|_| focused && ui.input(|i| i.events.iter().any(|e| matches!(e, Event::Copy)))) {
            let mut out = String::new();
            for r in a.0..=b.0 {
                let (c0, c1) = (if r == a.0 { a.1 } else { 0 }, if r == b.0 { b.1 } else { cols - 1 });
                let line: String = (c0..=c1).filter_map(|c| screen.cell(r, c)).map(|cl| if cl.has_contents() { cl.contents() } else { " ".into() }).collect();
                out.push_str(line.trim_end());
                if r != b.0 { out.push('\n'); }
            }
            ui.ctx().copy_text(out);
        }
        focused
    }

    /// Keys and text to the shell.
    fn input(&mut self, ui: &mut Ui) {
        let (app_cursor, bracketed) = self.parser.lock().map(|p| (p.screen().application_cursor(), p.screen().bracketed_paste())).unwrap_or((false, false));
        let events = ui.input(|i| i.events.clone());
        let mut out: Vec<u8> = vec![];
        for e in events {
            match e {
                Event::Text(s) => out.extend_from_slice(s.as_bytes()),
                Event::Paste(s) => {
                    if bracketed { out.extend_from_slice(b"\x1b[200~"); }
                    out.extend_from_slice(s.replace("\r\n", "\r").replace('\n', "\r").as_bytes());
                    if bracketed { out.extend_from_slice(b"\x1b[201~"); }
                }
                Event::Key { key, pressed: true, modifiers, .. } => {
                    if let Some(b) = key_bytes(key, modifiers, app_cursor) { out.extend_from_slice(&b); }
                }
                _ => {}
            }
        }
        self.write(&out);
    }
}

impl Drop for Shell {
    fn drop(&mut self) { let _ = self.child.kill(); }
}

/// The bytes a key sends (keys that don't produce `Event::Text`).
fn key_bytes(key: Key, m: egui::Modifiers, app_cursor: bool) -> Option<Vec<u8>> {
    // ⌘ shortcuts belong to the app (⌘C/⌘V arrive as Copy/Paste events).
    if m.mac_cmd || m.command && !m.ctrl { return None; }
    if m.ctrl {
        let name = key.name();
        if name.len() == 1 {
            let ch = name.chars().next()?.to_ascii_lowercase();
            if ch.is_ascii_lowercase() { return Some(vec![(ch as u8) & 0x1f]); }
        }
        return match key { Key::OpenBracket => Some(vec![0x1b]), Key::Backslash => Some(vec![0x1c]), Key::CloseBracket => Some(vec![0x1d]), Key::Space => Some(vec![0]), _ => None };
    }
    let arrow = |c: u8| -> Vec<u8> {
        if m.alt { return match c { b'D' => b"\x1bb".to_vec(), b'C' => b"\x1bf".to_vec(), _ => vec![0x1b, b'[', c] }; }
        if app_cursor { vec![0x1b, b'O', c] } else { vec![0x1b, b'[', c] }
    };
    Some(match key {
        Key::Enter => b"\r".to_vec(),
        Key::Backspace => if m.alt { b"\x1b\x7f".to_vec() } else { b"\x7f".to_vec() },
        Key::Tab => if m.shift { b"\x1b[Z".to_vec() } else { b"\t".to_vec() },
        Key::Escape => b"\x1b".to_vec(),
        Key::ArrowUp => arrow(b'A'),
        Key::ArrowDown => arrow(b'B'),
        Key::ArrowRight => arrow(b'C'),
        Key::ArrowLeft => arrow(b'D'),
        Key::Home => b"\x1b[H".to_vec(),
        Key::End => b"\x1b[F".to_vec(),
        Key::PageUp => b"\x1b[5~".to_vec(),
        Key::PageDown => b"\x1b[6~".to_vec(),
        Key::Delete => b"\x1b[3~".to_vec(),
        Key::Insert => b"\x1b[2~".to_vec(),
        Key::F1 => b"\x1bOP".to_vec(), Key::F2 => b"\x1bOQ".to_vec(), Key::F3 => b"\x1bOR".to_vec(), Key::F4 => b"\x1bOS".to_vec(),
        _ => return None,
    })
}

const TERM_BG: Color32 = Color32::from_rgb(9, 9, 9);
const SELECTION: Color32 = Color32::from_rgb(52, 58, 70);

fn color(c: vt100::Color, fg: bool) -> Option<Color32> {
    match c {
        vt100::Color::Default => if fg { Some(TERM_FG) } else { None },
        vt100::Color::Idx(i) => Some(palette(i)),
        vt100::Color::Rgb(r, g, b) => Some(Color32::from_rgb(r, g, b)),
    }
}

const TERM_FG: Color32 = Color32::from_rgb(214, 214, 214);

/// xterm-256 palette; the 16 base colours tuned for the dark ground.
fn palette(i: u8) -> Color32 {
    const BASE16: [(u8, u8, u8); 16] = [
        (40, 40, 40), (240, 98, 98), (110, 210, 140), (230, 196, 100), (110, 160, 240), (200, 140, 230), (100, 200, 210), (200, 200, 200),
        (110, 110, 110), (255, 130, 130), (140, 235, 165), (250, 220, 130), (145, 185, 255), (220, 170, 245), (135, 225, 235), (245, 245, 245),
    ];
    match i {
        0..=15 => { let (r, g, b) = BASE16[i as usize]; Color32::from_rgb(r, g, b) }
        16..=231 => {
            let n = i - 16;
            let v = |x: u8| if x == 0 { 0 } else { 55 + x * 40 };
            Color32::from_rgb(v(n / 36), v((n / 6) % 6), v(n % 6))
        }
        _ => { let g = 8 + (i - 232) * 10; Color32::from_rgb(g, g, g) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_map_to_terminal_bytes() {
        let none = egui::Modifiers::NONE;
        assert_eq!(key_bytes(Key::Enter, none, false), Some(b"\r".to_vec()));
        assert_eq!(key_bytes(Key::ArrowUp, none, false), Some(b"\x1b[A".to_vec()));
        assert_eq!(key_bytes(Key::ArrowUp, none, true), Some(b"\x1bOA".to_vec()));
        assert_eq!(key_bytes(Key::C, egui::Modifiers::CTRL, false), Some(vec![3]));
        assert_eq!(key_bytes(Key::C, egui::Modifiers::MAC_CMD, false), None);
        assert_eq!(key_bytes(Key::A, none, false), None, "letters come as text events");
    }

    #[test]
    fn palette_covers_the_cube_and_greys() {
        assert_eq!(palette(16), Color32::from_rgb(0, 0, 0));
        assert_eq!(palette(231), Color32::from_rgb(255, 255, 255));
        assert_eq!(palette(255), Color32::from_rgb(238, 238, 238));
    }

    /// A real shell in a PTY: what it prints lands in the grid.
    #[test]
    fn a_shell_runs_and_its_output_reaches_the_grid() {
        let ctx = egui::Context::default();
        let dir = std::env::temp_dir();
        let mut sh = Shell::spawn(&ctx, 1, &dir, (24, 80)).expect("spawn");
        sh.write(b"echo tensile-$((40+2))\r");
        let mut found = false;
        for _ in 0..100 {
            std::thread::sleep(std::time::Duration::from_millis(50));
            if sh.parser.lock().unwrap().screen().contents().contains("tensile-42") { found = true; break; }
        }
        assert!(found, "{}", sh.parser.lock().unwrap().screen().contents());
        sh.write(b"exit\r");
        for _ in 0..100 { if !sh.alive.load(Ordering::Relaxed) { break; } std::thread::sleep(std::time::Duration::from_millis(50)); }
        assert!(!sh.alive.load(Ordering::Relaxed), "the shell ended");
    }
}
