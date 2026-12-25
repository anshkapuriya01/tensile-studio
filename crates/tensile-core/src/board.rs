//! Chats that work together, after T3 Code, and chats that wait for another one. You reference a chat with `@[its title]`
//! and the agent reads it when it needs to; you fork a chat and merge the fork's work back into it. One small file per
//! project, `.tensile/board.json`, beside the runs (whose files stay as they are, so the Swift app reads them unchanged).
//!
//! Merges: a fork's work waits here until the next message to the chat it came from takes it along. Waiting chats: a
//! prompt that starts a new chat once the chat it follows finishes its work. It may follow another waiting chat, which
//! makes a queue; a chat that starts takes over the ones that were waiting for it. A waiting prompt can also go into the
//! chat it follows (`here`), as that chat's next message.
use crate::model::{Attachment, PermissionMode};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// The environment key under which a run started by another chat keeps that chat's id.
pub const STARTED_AFTER: &str = "startedAfter";
/// On a fork's first turn: the chat it was forked from.
pub const FORKED_FROM: &str = "forkedFrom";
/// On the turns a fork copied from that chat (they are not the fork's own work).
pub const FORK_COPY: &str = "forkCopy";
/// On the turn that carried a merged fork's work: that work, so later turns are still told about it.
pub const MERGED_CONTEXT: &str = "mergedContext";

/// A fork's work, on its way into the chat it was forked from.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Merge { pub from: String, pub into: String, pub context: String }

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Waiting {
    pub id: String,
    /// The chat this one follows, or another waiting chat's id.
    pub after: String,
    pub prompt: String,
    /// None = whatever agent the app picks when it starts.
    #[serde(default)]
    pub agent_id: Option<String>,
    /// The most this chat may do, as set when it was scheduled.
    pub permission: PermissionMode,
    #[serde(default)]
    pub attachments: Vec<Attachment>,
    /// The next message in the chat it follows, instead of a new chat.
    #[serde(default)]
    pub here: bool,
    pub created_at: DateTime<Utc>,
    /// The chat it follows is done; it starts as soon as there is room.
    #[serde(default)]
    pub due: bool,
    /// Why it hasn't started though the chat it follows ended ("stopped", "failed", "was deleted").
    #[serde(default)]
    pub held: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Board { pub merges: Vec<Merge>, pub waiting: Vec<Waiting> }

fn new_id() -> String { uuid::Uuid::new_v4().simple().to_string()[..12].to_string() }

impl Waiting {
    pub fn new(after: &str, prompt: &str, agent_id: Option<String>, permission: PermissionMode, attachments: Vec<Attachment>) -> Waiting {
        Waiting { id: format!("next-{}", new_id()), after: after.into(), prompt: prompt.into(), agent_id, permission, attachments, here: false, created_at: Utc::now(), due: false, held: None }
    }
}

impl Board {
    fn file(ws: &Path) -> PathBuf { ws.join(".tensile/board.json") }
    pub fn load(ws: &Path) -> Board {
        std::fs::read(Self::file(ws)).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
    }
    /// Writes the file whole, or removes it when there is nothing to keep.
    pub fn save(&self, ws: &Path) -> std::io::Result<()> {
        let file = Self::file(ws);
        if *self == Board::default() { return match std::fs::remove_file(&file) { Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e), _ => Ok(()) }; }
        crate::workspace::prepare(ws);
        let tmp = file.with_extension(format!("{}.tmp", new_id()));
        std::fs::write(&tmp, serde_json::to_vec_pretty(self)?)?;
        std::fs::rename(&tmp, &file)
    }

    // MARK: merges

    pub fn merge_into(&self, chat: &str) -> Option<&Merge> { self.merges.iter().find(|m| m.into == chat) }

    /// Keeps a fork's work for the next message of `into`. A newer merge from the same fork replaces the older one; false
    /// when another fork's work still waits there.
    pub fn merge(&mut self, m: Merge) -> bool {
        if self.merge_into(&m.into).is_some_and(|x| x.from != m.from) { return false; }
        self.merges.retain(|x| x.into != m.into);
        self.merges.push(m);
        true
    }

    // MARK: waiting chats

    pub fn waiting_for<'a>(&'a self, chat: &'a str) -> impl Iterator<Item = &'a Waiting> { self.waiting.iter().filter(move |w| w.after == chat) }

    /// The chat's next message, when one waits: it goes before anything that follows the chat.
    pub fn next_here(&self, chat: &str) -> Option<&Waiting> { self.waiting.iter().find(|w| w.here && w.after == chat) }
    /// The chat finished its work: the chats that wait for it may start. True when something does.
    pub fn finished(&mut self, chat: &str) -> bool {
        let mut any = false;
        for w in self.waiting.iter_mut().filter(|w| w.after == chat && !w.here) { w.due = true; w.held = None; any = true; }
        any
    }
    /// The chat ended without finishing: what waits for it keeps waiting, and says why.
    pub fn hold(&mut self, chat: &str, why: &str) -> bool {
        let mut any = false;
        for w in self.waiting.iter_mut().filter(|w| w.after == chat && !w.due) { w.held = Some(why.into()); any = true; }
        any
    }
    /// One waiting chat couldn't start: it stays, with the reason, until the user starts or removes it.
    pub fn hold_one(&mut self, id: &str, why: &str) {
        if let Some(w) = self.waiting.iter_mut().find(|w| w.id == id) { w.due = false; w.held = Some(why.into()); }
    }
    /// After a restart nothing starts by itself: chats whose predecessor isn't working any more wait for the user.
    pub fn reopened(&mut self, live: impl Fn(&str) -> bool) -> bool {
        let ids: Vec<String> = self.waiting.iter().map(|w| w.id.clone()).collect();
        let mut any = false;
        for w in self.waiting.iter_mut().filter(|w| !live(&w.after) && !ids.contains(&w.after) && (w.due || w.held.is_none())) {
            w.due = false; w.held = Some("ended while Tensile was closed".into()); any = true;
        }
        any
    }
    /// The next chat whose turn it is.
    pub fn next_due(&self) -> Option<&Waiting> { self.waiting.iter().find(|w| w.due) }
    /// A waiting chat started as `chat`: chats that waited for it now follow the real one.
    pub fn started(&mut self, id: &str, chat: &str) -> Option<Waiting> {
        let i = self.waiting.iter().position(|w| w.id == id)?;
        let gone = self.waiting.remove(i);
        for w in self.waiting.iter_mut().filter(|w| w.after == id) { w.after = chat.into(); }
        Some(gone)
    }
    /// Removes a waiting chat; the ones behind it move up.
    pub fn cancel(&mut self, id: &str) -> Option<Waiting> {
        let i = self.waiting.iter().position(|w| w.id == id)?;
        let gone = self.waiting.remove(i);
        for w in self.waiting.iter_mut().filter(|w| w.after == id) { w.after = gone.after.clone(); w.due = gone.due; w.held = gone.held.clone(); }
        Some(gone)
    }
    /// A chat was deleted: nothing is merged into it any more, and chats waiting for it are held until the user starts or
    /// removes them.
    pub fn forget(&mut self, chat: &str) { self.merges.retain(|m| m.into != chat); self.hold(chat, "was deleted"); }
}

/// What `@[...]` holds for a chat. A title another chat has too gets the end of the chat's id.
pub fn chat_token(title: &str, id: &str, shared: bool) -> String {
    let title = title.replace(['[', ']'], " ").split_whitespace().collect::<Vec<_>>().join(" ");
    if !shared { return format!("@[{title}]"); }
    let tail: String = id.chars().skip(id.chars().count().saturating_sub(4)).collect();
    format!("@[{title} #{tail}]")
}

/// A chat as text, oldest turn first: (what the user said, what the agent reported). Past `most` characters the start goes.
pub fn transcript(turns: &[(String, String)], most: usize) -> String {
    let all = turns.iter().map(|(you, it)| format!("User:\n{}\n\nAgent:\n{}", you.trim(), it.trim())).collect::<Vec<_>>().join("\n\n");
    let n = all.chars().count();
    if n <= most { return all; }
    format!("(earlier part cut)\n{}", all.chars().skip(n - most).collect::<String>())
}

/// What the chat is told when a fork is merged back into it.
pub fn merged(title: &str, turns: &[(String, String)]) -> String {
    format!("\n\n# Work merged back from a fork\nThe user forked this conversation as \"{title}\", worked there and merged it back. Treat it as work already done (the message above is the task).\n<fork>\n{}\n</fork>", transcript(turns, 24_000))
}

/// What a chat started by another is told about it, after the user's own prompt.
pub fn handover(title: &str, answer: &str) -> String {
    const MOST: usize = 12_000;
    let mut a: String = answer.trim().chars().take(MOST).collect();
    if a.len() < answer.trim().len() { a.push_str("\n… (cut)"); }
    if a.is_empty() { return String::new(); }
    format!("\n\n# The chat before this one\nThis chat was scheduled to start when the chat \"{title}\" finished. Its closing report, for context (the message above is the task):\n<previous_chat>\n{a}\n</previous_chat>")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn w(after: &str, prompt: &str) -> Waiting { Waiting::new(after, prompt, None, PermissionMode::WorkspaceWrite, vec![]) }

    #[test]
    fn one_forks_work_waits_at_a_time() {
        let m = |from: &str, context: &str| Merge { from: from.into(), into: "a".into(), context: context.into() };
        let mut b = Board::default();
        assert!(b.merge(m("fork", "one")));
        assert!(b.merge(m("fork", "two")), "the same fork again replaces it");
        assert!(!b.merge(m("other", "x")));
        assert_eq!((b.merges.len(), b.merge_into("a").unwrap().context.as_str()), (1, "two"));
        b.forget("a");
        assert!(b.merges.is_empty());
        // A board from a build with chat groups still loads.
        let old: Board = serde_json::from_str(r#"{"groups":[{"id":"g","name":"n","chats":["a","b"]}],"waiting":[]}"#).unwrap();
        assert_eq!(old, Board::default());
    }

    #[test]
    fn a_chat_is_named_and_written_out() {
        assert_eq!(chat_token("Fix [the]  header", "20261226-000000-abc123", false), "@[Fix the header]");
        assert_eq!(chat_token("Fix", "20261226-000000-abc123", true), "@[Fix #c123]");
        let t = [("do it".to_string(), "done".to_string()), ("again".into(), "é".repeat(50))];
        assert_eq!(transcript(&t[..1], 100), "User:\ndo it\n\nAgent:\ndone");
        let cut = transcript(&t, 20);
        assert!(cut.starts_with("(earlier part cut)") && cut.ends_with('é') && cut.chars().count() == 39);
        assert!(merged("Spike", &t[..1]).contains("\"Spike\""));
        assert!(crate::skills::mention_tokens("see @[Fix the header]").is_empty(), "a chat is not a skill");
    }

    #[test]
    fn waiting_chats_follow_in_order() {
        let mut b = Board::default();
        let (one, two) = (w("chat1", "write tests"), w("", "then docs"));
        let two = Waiting { after: one.id.clone(), ..two };
        b.waiting = vec![one.clone(), two.clone(), w("other", "x")];
        assert!(b.next_due().is_none() && !b.finished("nobody"));
        assert!(b.hold("chat1", "stopped") && b.waiting[0].held.as_deref() == Some("stopped"));
        assert!(b.finished("chat1"));
        assert_eq!(b.next_due().map(|x| (x.id.as_str(), x.held.is_none())), Some((one.id.as_str(), true)));
        b.started(&one.id, "chat2").unwrap();
        assert!(b.next_due().is_none(), "the second waits for the first's own work");
        assert_eq!(b.waiting_for("chat2").map(|x| x.prompt.as_str()).collect::<Vec<_>>(), ["then docs"]);
        b.forget("chat2");
        assert_eq!(b.waiting[0].held.as_deref(), Some("was deleted"));
        // Removing one from the middle keeps the queue together.
        let mut b = Board { waiting: vec![one.clone(), two], ..Default::default() };
        b.finished("chat1");
        b.cancel(&one.id);
        assert_eq!((b.waiting[0].after.as_str(), b.waiting[0].due), ("chat1", true));
        // Reopening the app starts nothing by itself, and leaves chats behind a working one alone.
        b.waiting.push(w("live", "z"));
        assert!(b.reopened(|c| c == "live"));
        assert_eq!(b.waiting.iter().map(|w| (w.due, w.held.is_some())).collect::<Vec<_>>(), [(false, true), (false, false)]);
        assert!(!b.reopened(|c| c == "live"), "nothing left to change");
    }

    #[test]
    fn the_next_message_goes_before_the_next_chat() {
        let mut b = Board { waiting: vec![w("chat", "a new chat"), Waiting { here: true, ..w("chat", "same chat") }], ..Default::default() };
        assert_eq!(b.next_here("chat").map(|w| w.prompt.clone()).as_deref(), Some("same chat"));
        b.finished("chat");
        assert_eq!(b.waiting.iter().map(|w| w.due).collect::<Vec<_>>(), [true, false], "a message is sent, never started as a chat");
        let id = b.waiting[0].id.clone();
        b.hold_one(&id, "no agent");
        assert!(b.next_due().is_none() && b.waiting[0].held.as_deref() == Some("no agent"));
    }

    #[test]
    fn saved_per_project_and_gone_when_empty() {
        let d = tempfile::tempdir().unwrap();
        assert_eq!(Board::load(d.path()), Board::default());
        let mut b = Board::default();
        b.merge(Merge { from: "b".into(), into: "a".into(), context: "c".into() });
        b.waiting.push(w("a", "next"));
        b.save(d.path()).unwrap();
        assert_eq!(Board::load(d.path()), b);
        assert!(!std::fs::read_dir(d.path().join(".tensile")).unwrap().any(|e| e.unwrap().file_name().to_string_lossy().ends_with(".tmp")), "no temporary file left");
        Board::default().save(d.path()).unwrap();
        Board::default().save(d.path()).unwrap();
        assert!(!d.path().join(".tensile/board.json").exists());
        std::fs::write(d.path().join(".tensile/board.json"), "{ broken").unwrap();
        assert_eq!(Board::load(d.path()), Board::default());
    }

    #[test]
    fn the_handover_is_cut_and_never_empty() {
        assert_eq!(handover("T", "  "), "");
        let h = handover("Login", &"é".repeat(20_000));
        assert!(h.contains("\"Login\"") && h.contains("(cut)") && h.chars().count() < 12_400);
    }
}
