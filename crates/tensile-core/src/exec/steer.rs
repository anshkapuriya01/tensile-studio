//! Telling a model something while it works. The app puts notes in a `Steer`; the adapter hands each one to the model at
//! the next moment it can read (between tool calls) without stopping the turn. A note that never got in, because the
//! turn ended first or the agent takes no input mid-turn, is handed back by `finish` and goes out as the next message.
use crate::model::{AgentDescriptor, Backend};
use crate::recorder::RunRecorder;
use parking_lot::Mutex;
use std::collections::VecDeque;
use std::sync::Arc;
use tokio::sync::Notify;

/// The run event that holds a note the model has read (its body is the note).
pub const EVENT: &str = "steer";

#[derive(Clone, Debug, PartialEq)]
pub struct Note { pub id: String, pub text: String }

#[derive(Default, Debug)]
struct Inner {
    /// Not handed to the agent yet.
    queued: VecDeque<Note>,
    /// Handed to the agent's process, which hasn't said it read them.
    sent: Vec<Note>,
    closed: bool,
}

/// The notes for one run. Cheap to clone; shared by the app and the adapter.
#[derive(Clone, Default, Debug)]
pub struct Steer { inner: Arc<Mutex<Inner>>, wake: Arc<Notify> }

impl Steer {
    pub fn new() -> Steer { Steer::default() }

    /// Can this agent read a note in the middle of a turn? (Otherwise it gets the note as its next message.)
    pub fn live(agent: &AgentDescriptor) -> bool {
        matches!(agent.backend, Backend::ClaudeCode | Backend::Codex) || agent.supports_tools()
    }

    /// Leaves a note. False once the turn is over: send it as an ordinary message then.
    pub fn send(&self, text: &str) -> bool {
        let mut g = self.inner.lock();
        if g.closed { return false; }
        g.queued.push_back(Note { id: uuid::Uuid::new_v4().to_string(), text: text.to_string() });
        drop(g);
        self.wake.notify_one();
        true
    }

    /// Notes the model hasn't read yet, oldest first.
    pub fn waiting(&self) -> Vec<Note> {
        let g = self.inner.lock();
        g.sent.iter().chain(g.queued.iter()).cloned().collect()
    }
    /// Takes back a note the agent hasn't been handed yet.
    pub fn withdraw(&self, id: &str) -> bool {
        let mut g = self.inner.lock();
        let before = g.queued.len();
        g.queued.retain(|n| n.id != id);
        g.queued.len() != before
    }

    /// For loops Tensile runs itself: every waiting note, recorded as read.
    pub fn take(&self, rec: &RunRecorder) -> Vec<String> {
        let notes: Vec<Note> = self.inner.lock().queued.drain(..).collect();
        for n in &notes { read(rec, &n.text); }
        notes.into_iter().map(|n| n.text).collect()
    }

    /// For agent processes: the next note, now on its way to the agent. Waits until there is one.
    pub async fn next(&self) -> Note {
        loop {
            let woken = self.wake.notified();
            {
                let mut g = self.inner.lock();
                if let Some(n) = g.queued.pop_front() { g.sent.push(n.clone()); return n; }
            }
            woken.await;
        }
    }
    /// The agent read the note with this id (false when it isn't one of ours, such as the prompt).
    pub fn ack(&self, id: &str, rec: &RunRecorder) -> bool {
        let mut g = self.inner.lock();
        let Some(i) = g.sent.iter().position(|n| n.id == id) else { return false };
        let n = g.sent.remove(i);
        drop(g);
        read(rec, &n.text);
        true
    }
    /// The agent refused a note it was handed: it waits for the next message instead.
    pub fn refuse(&self, id: &str) {
        let mut g = self.inner.lock();
        if let Some(i) = g.sent.iter().position(|n| n.id == id) { let n = g.sent.remove(i); g.queued.push_front(n); }
    }
    /// Is a note on its way that the agent hasn't confirmed?
    pub fn in_flight(&self) -> bool { !self.inner.lock().sent.is_empty() }

    /// The turn is over: no more notes, and the ones the model never read come back in order.
    pub fn finish(&self) -> Vec<String> {
        let mut g = self.inner.lock();
        g.closed = true;
        let mut all: Vec<Note> = g.sent.drain(..).collect();
        all.extend(g.queued.drain(..));
        all.into_iter().map(|n| n.text).collect()
    }
}

fn read(rec: &RunRecorder, text: &str) { rec.event(EVENT, "You added", Some(text)); }

/// How a note is worded for a model that reads it as part of a running tool loop.
pub fn for_model(notes: &[String]) -> String {
    format!("The user added this while you were working. Take it into account and carry on; don't start over.\n\n{}", notes.join("\n\n"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::*;

    fn rec() -> RunRecorder {
        let a = AgentDescriptor::new("a", "a", "f", AgentKind::Local, Backend::OpenAiCompatible, "m", "x");
        RunRecorder::new(Run::new(RunKind::Task, "t", "p", "p", None, a, "/w", None, None, PermissionMode::WorkspaceWrite))
    }
    fn read_notes(r: &RunRecorder) -> Vec<String> { r.snapshot().events.iter().filter(|e| e.kind == EVENT).filter_map(|e| e.body.clone()).collect() }

    #[tokio::test]
    async fn a_note_is_read_once_or_comes_back() {
        let (s, r) = (Steer::new(), rec());
        for t in ["one", "two", "three"] { assert!(s.send(t)); }
        let n = s.next().await;
        assert_eq!(n.text, "one");
        assert!(s.in_flight() && read_notes(&r).is_empty());
        assert!(s.ack(&n.id, &r) && !s.ack(&n.id, &r) && !s.ack("prompt", &r));
        // "two" is handed over but never confirmed, "three" never left: both come back, in order.
        let two = s.next().await;
        assert_eq!(s.waiting().iter().map(|n| n.text.as_str()).collect::<Vec<_>>(), ["two", "three"]);
        assert!(!s.withdraw(&two.id), "it is with the agent already");
        assert_eq!(s.finish(), ["two", "three"]);
        assert_eq!(read_notes(&r), ["one"]);
        assert!(!s.send("late") && s.finish().is_empty());
    }

    #[tokio::test]
    async fn next_wakes_when_a_note_arrives() {
        let s = Steer::new();
        let s2 = s.clone();
        let h = tokio::spawn(async move { s2.next().await.text });
        tokio::time::sleep(std::time::Duration::from_millis(30)).await;
        s.send("hello");
        assert_eq!(tokio::time::timeout(std::time::Duration::from_secs(2), h).await.unwrap().unwrap(), "hello");
    }

    #[test]
    fn loops_take_everything_and_refused_notes_wait() {
        let (s, r) = (Steer::new(), rec());
        s.send("a"); s.send("b");
        assert_eq!(s.take(&r), ["a", "b"]);
        assert_eq!(read_notes(&r), ["a", "b"]);
        assert!(s.take(&r).is_empty());
        s.send("c");
        let id = s.waiting()[0].id.clone();
        assert!(s.withdraw(&id) && s.finish().is_empty());
    }
}
