//! Remote terminals for the owner's browser (only when "Allow terminal" is on in Settings > Cloud): a login shell in a
//! pseudo-terminal, its output streamed back as `terminal.output` events to the browser that opened it.
use parking_lot::Mutex;
use portable_pty::{native_pty_system, CommandBuilder, MasterPty, PtySize};
use std::collections::HashMap;
use std::io::{Read, Write};
use std::sync::Arc;

pub struct Term {
    pub owner: String,
    master: Box<dyn MasterPty + Send>,
    writer: Box<dyn Write + Send>,
    child: Box<dyn portable_pty::Child + Send + Sync>,
}

/// Output and exit of a terminal: (term id, owner connection, event).
pub enum TermEvent { Output(String, String, String), Exit(String, String, Option<u32>) }

#[derive(Default, Clone)]
pub struct Terms { inner: Arc<Mutex<HashMap<String, Term>>> }

const MAX_TERMS: usize = 6;

impl Terms {
    pub fn open(&self, owner: &str, cwd: &std::path::Path, cols: u16, rows: u16, out: impl Fn(TermEvent) + Send + Sync + 'static) -> Result<String, String> {
        if self.inner.lock().len() >= MAX_TERMS { return Err("Too many terminals are open on this Mac. Close one first.".into()); }
        let pair = native_pty_system().openpty(PtySize { rows: rows.clamp(5, 300), cols: cols.clamp(20, 500), pixel_width: 0, pixel_height: 0 }).map_err(|e| e.to_string())?;
        let shell = std::env::var("SHELL").ok().filter(|s| s.starts_with('/')).unwrap_or_else(|| "/bin/zsh".into());
        let mut cmd = CommandBuilder::new(&shell);
        cmd.arg("-l");
        cmd.cwd(cwd);
        cmd.env("TERM", "xterm-256color");
        cmd.env("TENSILE_REMOTE", "1");
        let child = pair.slave.spawn_command(cmd).map_err(|e| e.to_string())?;
        drop(pair.slave);
        let mut reader = pair.master.try_clone_reader().map_err(|e| e.to_string())?;
        let writer = pair.master.take_writer().map_err(|e| e.to_string())?;
        let id = format!("t{}", &uuid::Uuid::new_v4().simple().to_string()[..10]);
        self.inner.lock().insert(id.clone(), Term { owner: owner.to_string(), master: pair.master, writer, child });
        let (tid, own, terms) = (id.clone(), owner.to_string(), self.clone());
        std::thread::Builder::new().name("tensile-remote-term".into()).spawn(move || {
            let mut buf = [0u8; 16 * 1024];
            let mut pending: Vec<u8> = Vec::new();
            loop {
                match reader.read(&mut buf) {
                    Ok(0) | Err(_) => break,
                    Ok(n) => {
                        pending.extend_from_slice(&buf[..n]);
                        // Send whole UTF-8 characters only; keep a split multi-byte tail for the next read.
                        let valid = match std::str::from_utf8(&pending) { Ok(_) => pending.len(), Err(e) => e.valid_up_to().max(if e.error_len().is_some() { pending.len() } else { 0 }) };
                        if valid == 0 { continue; }
                        let chunk: Vec<u8> = pending.drain(..valid).collect();
                        out(TermEvent::Output(tid.clone(), own.clone(), String::from_utf8_lossy(&chunk).to_string()));
                    }
                }
            }
            let code = terms.inner.lock().remove(&tid).and_then(|mut t| t.child.wait().ok()).map(|s| s.exit_code());
            out(TermEvent::Exit(tid, own, code));
        }).map_err(|e| e.to_string())?;
        Ok(id)
    }

    fn with<T>(&self, owner: &str, id: &str, f: impl FnOnce(&mut Term) -> Result<T, String>) -> Result<T, String> {
        let mut map = self.inner.lock();
        let t = map.get_mut(id).filter(|t| t.owner == owner).ok_or("That terminal is closed.")?;
        f(t)
    }

    pub fn input(&self, owner: &str, id: &str, data: &str) -> Result<(), String> {
        self.with(owner, id, |t| t.writer.write_all(data.as_bytes()).and_then(|_| t.writer.flush()).map_err(|e| e.to_string()))
    }

    pub fn resize(&self, owner: &str, id: &str, cols: u16, rows: u16) -> Result<(), String> {
        self.with(owner, id, |t| t.master.resize(PtySize { rows: rows.clamp(5, 300), cols: cols.clamp(20, 500), pixel_width: 0, pixel_height: 0 }).map_err(|e| e.to_string()))
    }

    pub fn close(&self, owner: &str, id: &str) -> Result<(), String> {
        let t = { let mut map = self.inner.lock(); match map.get(id) { Some(t) if t.owner == owner => map.remove(id), _ => None } };
        if let Some(mut t) = t { let _ = t.child.kill(); }
        Ok(())
    }

    /// A browser went away (or the terminal setting was turned off): its terminals end.
    pub fn close_owner(&self, owner: Option<&str>) {
        let gone: Vec<Term> = { let mut map = self.inner.lock(); let ids: Vec<String> = map.iter().filter(|(_, t)| owner.is_none_or(|o| t.owner == o)).map(|(k, _)| k.clone()).collect(); ids.iter().filter_map(|k| map.remove(k)).collect() };
        for mut t in gone { let _ = t.child.kill(); }
    }

    pub fn count(&self) -> usize { self.inner.lock().len() }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_terminal_runs_commands_and_belongs_to_its_browser() {
        let terms = Terms::default();
        let (tx, rx) = std::sync::mpsc::channel::<String>();
        let dir = tempfile::tempdir().unwrap();
        let id = terms.open("c1", dir.path(), 80, 24, move |e| { if let TermEvent::Output(_, _, s) = e { let _ = tx.send(s); } }).unwrap();
        assert!(terms.input("c2", &id, "ls\n").is_err(), "another browser can't type into it");
        terms.input("c1", &id, "echo TENSILE_$((40+2)); exit\n").unwrap();
        let mut seen = String::new();
        let end = std::time::Instant::now() + std::time::Duration::from_secs(15);
        while std::time::Instant::now() < end && !seen.contains("TENSILE_42") {
            if let Ok(s) = rx.recv_timeout(std::time::Duration::from_millis(200)) { seen.push_str(&s); }
        }
        assert!(seen.contains("TENSILE_42"), "{seen}");
        terms.close_owner(None);
        assert_eq!(terms.count(), 0);
    }
}
