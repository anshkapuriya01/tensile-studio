//! Chats that work together: what you tell an agent while it works, messages and new chats that wait for a chat to
//! finish, and links between chats. The links and the waiting chats are stored per project (`tensile_core::board`);
//! notes to a running agent live in its run (`tensile_core::exec::steer`).
use crate::bridge::{self, g};
use crate::state::{State, ThreadInfo};
use std::path::{Path, PathBuf};
use tensile_core as tc;
use tc::board::{Board, Waiting};
use tc::{compaction, FollowUpKind, Run, RunStatus};

/// The first line of a prompt, short enough for a row.
pub fn first_line(text: &str) -> String {
    let l = text.lines().find(|l| !l.trim().is_empty()).unwrap_or_default().trim();
    if l.chars().count() > 80 { format!("{}…", l.chars().take(79).collect::<String>()) } else { l.to_string() }
}

/// Why a chat that isn't working any more can't be followed yet; None = it finished its work.
fn unfinished(runs: &[Run]) -> Option<&'static str> {
    let last = runs.last()?;
    if last.status == RunStatus::Cancelled { return Some("was stopped"); }
    let last = runs.iter().rev().find(|r| !compaction::is_compaction(r)).unwrap_or(last);
    match last.status {
        RunStatus::Succeeded if bridge::needs_input(last.answer()).is_some() => Some("asked you something first"),
        RunStatus::Succeeded => None,
        RunStatus::Failed => Some("failed"),
        _ => Some("was stopped"),
    }
}

impl State {
    fn board_key(ws: &Path) -> PathBuf { ws.canonicalize().unwrap_or_else(|_| ws.to_path_buf()) }

    pub(crate) fn board_of(&mut self, ws: &Path) -> &mut Board {
        self.boards.entry(Self::board_key(ws)).or_insert_with(|| g("board::load", || Board::load(ws)).unwrap_or_default())
    }

    /// Changes a project's board and writes it when something changed. The file is tiny and changes only on a click, so
    /// it is written at once: two writes in a row can't land in the wrong order.
    pub(crate) fn change_board<R>(&mut self, ws: &Path, f: impl FnOnce(&mut Board) -> R) -> R {
        let b = self.board_of(ws);
        let before = b.clone();
        let r = f(b);
        let failed = (*b != before).then(|| b.save(ws)).and_then(|r| r.err());
        if let Some(e) = failed { self.toast(format!("Couldn't save this project's linked and waiting chats: {e}"), true); }
        r
    }

    /// The open project's links and waiting chats.
    pub fn board(&self) -> Board { self.workspace.as_deref().and_then(|w| self.boards.get(&Self::board_key(w))).cloned().unwrap_or_default() }

    pub(crate) fn board_reopened(&mut self, ws: &Path) {
        let live: Vec<String> = self.all_runs().filter(|r| r.status.is_active()).map(|r| r.thread().to_string()).collect();
        self.change_board(ws, |b| b.reopened(|c| live.iter().any(|l| l == c)));
    }

    /// The name of a chat, or the first words of one that waits.
    pub fn chat_name(&self, id: &str) -> Option<String> {
        self.all_runs().filter(|r| r.thread() == id).min_by_key(|r| r.started_at).map(|r| r.title.clone())
            .or_else(|| self.boards.values().flat_map(|b| &b.waiting).find(|w| w.id == id).map(|w| first_line(&w.prompt)))
    }

    /// Chats a new one can wait for: the ones working now, then the ones already waiting (which makes a queue).
    pub fn followable(&mut self) -> Vec<(String, String)> {
        if self.workspace.is_none() { return vec![]; }
        let mut ids: Vec<String> = self.threads().into_iter().filter(|t| t.live).map(|t| t.id).collect();
        ids.extend(self.board().waiting.into_iter().filter(|w| !w.here).map(|w| w.id));
        ids.into_iter().filter_map(|id| Some((id.clone(), self.chat_name(&id)?))).collect()
    }

    // MARK: telling an agent something while it works

    /// The run of this chat that is working now.
    fn live_run(&self, thread_id: &str) -> Option<&Run> { self.all_runs().find(|r| r.thread() == thread_id && r.status.is_active()) }

    /// Can the working agent read a message now? Otherwise it gets it as its next message: when it takes no input
    /// mid-turn, when files go with the message, or when another agent is picked for it.
    pub fn can_tell(&self, thread_id: &str, agent: &str) -> bool {
        self.composer_attachments.is_empty() && self.live_run(thread_id).is_some_and(|r| r.agent.id == agent && self.steers.contains_key(&r.id))
    }

    /// Says something to the chat's agent without stopping it. True when the message left the box.
    pub fn tell(&mut self, thread_id: &str, text: &str, agent: &str) -> bool {
        let text = text.trim();
        if text.is_empty() { return false; }
        if self.live_run(thread_id).is_none() { return self.send_follow_up(thread_id, FollowUpKind::FollowUp, text, Some(agent.to_string())); }
        if self.can_tell(thread_id, agent) {
            // A skill named here is only its name to a working agent: say where its instructions are.
            let named = g("skills::parse_mentions", || tc::skills::parse_mentions(text, &self.skills)).map(|m| m.skills).unwrap_or_default();
            let mut note = text.to_string();
            if !named.is_empty() { note += &format!("\n\nRead these skills first:\n{}", named.iter().map(|k| format!("- {}/SKILL.md", k.path)).collect::<Vec<_>>().join("\n")); }
            let id = self.live_run(thread_id).map(|r| r.id.clone()).unwrap_or_default();
            if self.steers.get(&id).is_some_and(|n| n.send(&note)) { return true; }
        }
        self.queue(thread_id, text, true, Some(agent.to_string()))
    }

    /// Messages the working agent hasn't read yet.
    pub fn unread_notes(&self, thread_id: &str) -> Vec<tc::exec::steer::Note> {
        self.live_run(thread_id).and_then(|r| self.steers.get(&r.id)).map(|n| n.waiting()).unwrap_or_default()
    }

    /// Takes an unread message back into the reply box; it stays when the agent already has it.
    pub fn take_back(&mut self, thread_id: &str, note: &tc::exec::steer::Note) {
        let took = self.live_run(thread_id).and_then(|r| self.steers.get(&r.id)).is_some_and(|n| n.withdraw(&note.id));
        if took { self.give_back(thread_id, note.text.clone()); } else { self.toast("The agent already has that message.", false); }
    }

    /// Puts words back in a chat's reply box, before anything typed there since.
    pub(crate) fn give_back(&mut self, thread_id: &str, text: String) {
        let t = self.follow_text.entry(thread_id.to_string()).or_default();
        *t = if t.trim().is_empty() { text } else { format!("{text}\n\n{t}") };
    }

    // MARK: chats and messages that wait

    /// Keeps a prompt until `after` finishes: as its next message (`here`) or as a new chat.
    pub fn queue(&mut self, after: &str, text: &str, here: bool, agent: Option<String>) -> bool {
        let text = text.trim();
        let Some(ws) = self.workspace.clone().filter(|_| !text.is_empty()) else { return false };
        let Some(files) = self.stage_attachments(&ws) else { return false };
        let mut w = Waiting::new(after, text, agent, self.settings.permission, files);
        w.here = here;
        let name = self.chat_name(after).unwrap_or_else(|| "that chat".into());
        self.change_board(&ws, |b| b.waiting.push(w));
        self.toast(if here { "Your message goes out when this turn ends.".to_string() } else { format!("Scheduled: it starts by itself when \"{name}\" is done.") }, false);
        // The chat may have finished while this was being written.
        self.settle(&ws, after);
        self.start_due();
        true
    }

    /// A turn is over: messages it never read go out now, then whatever waits for the chat moves on.
    pub(crate) fn go_on(&mut self, run: &Run, unread: Vec<String>) {
        let (ws, chat) = (PathBuf::from(&run.workspace_path), run.thread().to_string());
        if !unread.is_empty() {
            let text = unread.join("\n\n");
            if run.status == RunStatus::Succeeded && self.follow_up(&ws, &chat, FollowUpKind::FollowUp, &text, Some(run.agent.id.clone()), Some((vec![], run.permission))) { return self.start_due(); }
            self.give_back(&chat, text);
            self.toast("Your last message wasn't read before the turn ended. It's back in the reply box.", false);
        }
        self.settle(&ws, &chat);
        self.start_due();
    }

    /// What waits for this chat goes ahead, or is told why it can't, unless the chat is still working.
    fn settle(&mut self, ws: &Path, chat: &str) {
        if self.board_of(ws).waiting_for(chat).next().is_none() { return; }
        let Some((runs, false)) = self.thread_runs(ws, chat) else { return };
        if let Some(why) = unfinished(&runs) { self.change_board(ws, |b| b.hold(chat, why)); return; }
        match self.board_of(ws).next_here(chat).cloned() {
            Some(w) => { self.send_waiting(ws, &w); }
            None => { self.change_board(ws, |b| b.finished(chat)); }
        }
    }

    /// Starts every chat whose turn it is, while there is room under the limit in Settings. Called whenever a run ends.
    pub(crate) fn start_due(&mut self) {
        while self.live_thread_count() < self.settings.concurrency.max(1) as usize {
            let Some((ws, id)) = self.boards.iter().find_map(|(ws, b)| b.next_due().map(|w| (ws.clone(), w.id.clone()))) else { return };
            self.start_waiting(&ws, &id);
        }
    }

    fn send_waiting(&mut self, ws: &Path, w: &Waiting) -> bool {
        let sent = self.follow_up(ws, &w.after, FollowUpKind::FollowUp, &w.prompt, w.agent_id.clone(), Some((w.attachments.clone(), w.permission.least(self.settings.permission))));
        self.change_board(ws, |b| if sent { b.cancel(&w.id); } else { b.hold_one(&w.id, "couldn't take it") });
        sent
    }

    /// Starts a waiting chat (or sends a waiting message). Your screen stays as it is. When it can't start it keeps
    /// waiting and says why. The chat it follows is linked with it, and its report goes along as context.
    pub fn start_waiting(&mut self, ws: &Path, id: &str) -> bool {
        let Some(w) = self.board_of(ws).waiting.iter().find(|w| w.id == id).cloned() else { return false };
        if w.here { return self.send_waiting(ws, &w); }
        // The agent it was scheduled with, never another one behind your back.
        let agent = match &w.agent_id { Some(a) => self.agent(Some(a)).filter(|a| a.available).cloned(), None => self.agent_for(None, &w.prompt) };
        let Some(agent) = agent else {
            self.change_board(ws, |b| b.hold_one(id, "is done, but the agent picked for this isn't available"));
            self.toast(format!("\"{}\" can't start: its agent isn't available.", first_line(&w.prompt)), true);
            return false;
        };
        let before = self.thread_runs(ws, &w.after);
        let title = before.as_ref().map(|(r, _)| r[0].title.clone()).unwrap_or_default();
        let after = before.map(|(runs, live)| {
            let done = !live && unfinished(&runs).is_none();
            let report = runs.iter().rev().find(|r| !compaction::is_compaction(r)).filter(|_| done).map(|r| bridge::without_title_line(r.answer())).unwrap_or_default();
            (w.after.clone(), tc::board::handover(&title, &report))
        });
        let linked = after.is_some();
        let Some(chat) = self.launch_direct(ws.to_path_buf(), w.prompt.clone(), agent, (w.attachments.clone(), w.permission.least(self.settings.permission)), after) else {
            self.change_board(ws, |b| b.hold_one(id, "is done, but this couldn't start"));
            return false;
        };
        self.change_board(ws, |b| { b.started(id, &chat); if linked { b.link(&chat, &w.after, &title); } });
        self.toast(format!("Started \"{}\".", first_line(&w.prompt)), false);
        true
    }

    /// The user starts a waiting chat now. Queued to the next frame: it adds a run, and views draw from run indices.
    pub fn start_now(&self, id: &str) {
        let id = id.to_string();
        self.later(move |s| {
            let Some(ws) = s.workspace.clone() else { return };
            let here = s.board_of(&ws).waiting.iter().any(|w| w.id == id && w.here);
            if here || s.room_for_another_thread() { s.start_waiting(&ws, &id); }
        });
    }
    pub fn remove_waiting(&mut self, id: &str) {
        let Some(ws) = self.workspace.clone() else { return };
        if self.start_after.as_deref() == Some(id) { self.start_after = None; }
        self.change_board(&ws, |b| b.cancel(id));
        self.start_due();
    }

    // MARK: links

    pub fn link_chats(&mut self, chat: &str, other: &str) {
        let Some(ws) = self.workspace.clone() else { return };
        let name = self.chat_name(other).unwrap_or_else(|| "Linked chats".into());
        self.change_board(&ws, |b| b.link(chat, other, &name));
    }
    pub fn unlink_chat(&mut self, chat: &str) { if let Some(ws) = self.workspace.clone() { self.change_board(&ws, |b| b.unlink(chat)); } }
    pub fn join_group(&mut self, chat: &str, group: &str) { if let Some(ws) = self.workspace.clone() { self.change_board(&ws, |b| b.join(chat, group)); } }
    pub fn ungroup(&mut self, group: &str) { if let Some(ws) = self.workspace.clone() { self.change_board(&ws, |b| b.ungroup(group)); } }
    pub fn rename_group(&mut self, group: &str, name: &str) { if let Some(ws) = self.workspace.clone() { self.change_board(&ws, |b| b.rename(group, name)); } }
    pub fn new_chat_in(&mut self, group: &str) { self.new_chat(); self.start_group = Some(group.to_string()); }

    /// What a chat is doing, in a word.
    pub fn chat_state(&self, th: &ThreadInfo) -> &'static str {
        if th.live { return "Working"; }
        if th.pending.is_some() { return "Needs your input"; }
        match th.runs.last().and_then(|i| self.runs.get(*i)).map(|r| r.status) { Some(RunStatus::Succeeded) => "Done", Some(RunStatus::Failed) => "Failed", Some(RunStatus::Cancelled) => "Stopped", Some(s) => s.title(), None => "" }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tc::{AgentDescriptor, AgentKind, Backend, PermissionMode, RunKind};

    fn run(status: RunStatus, text: &str) -> Run {
        let a = AgentDescriptor::new("a", "a", "f", AgentKind::Local, Backend::OpenAiCompatible, "m", "x");
        let mut r = Run::new(RunKind::Task, "t", "p", "p", None, a, "/w", None, None, PermissionMode::ReadOnly);
        r.status = status;
        r.text = text.into();
        r
    }

    #[test]
    fn a_chat_is_done_only_when_its_last_turn_worked_and_asks_nothing() {
        assert_eq!(unfinished(&[run(RunStatus::Failed, ""), run(RunStatus::Succeeded, "All done.")]), None);
        assert_eq!(unfinished(&[run(RunStatus::Succeeded, "ok"), run(RunStatus::Failed, "")]), Some("failed"));
        assert_eq!(unfinished(&[run(RunStatus::Cancelled, "half")]), Some("was stopped"));
        assert_eq!(unfinished(&[run(RunStatus::Succeeded, "I stopped.\nNeeds input: which database?")]), Some("asked you something first"));
    }

    #[test]
    fn rows_show_the_first_words() {
        assert_eq!(first_line("\n  Fix the header \nand more"), "Fix the header");
        assert!(first_line(&"x".repeat(200)).chars().count() == 80 && first_line("").is_empty());
    }
}
