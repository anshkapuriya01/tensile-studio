//! Grok Bot as an agent. Tensile starts one of its routines through the routine's webhook, which only answers "accepted".
//! The result comes back over the Tensile Studio connector Grok Bot already has: it calls `tensile_send_message` with a
//! one-time code, the relay hands that to this Mac, and `deliver` gives it to the waiting run instead of starting an agent.
use super::{err, ExecResult, RunRequest};
use crate::recorder::RunRecorder;
use once_cell::sync::Lazy;
use parking_lot::Mutex;
use regex::Regex;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::oneshot;

pub const FAMILY: &str = "Grok Bot";
pub const AGENT_ID: &str = "grok-bot:default";
/// Keychain account, and the agent's provider id: runs get the saved webhook as their key.
pub const ACCOUNT: &str = "grok-bot";
const MARK: &str = "TENSILE-REPLY";
/// The most the connector accepts in one message is 100,000 characters.
const MAX_ANSWER: usize = 90_000;
/// A lost answer can't be noticed, so a run doesn't wait for ever.
const LONGEST: Duration = Duration::from_secs(6 * 3600);

/// What to send to a Bot once, so it makes the routine Tensile starts.
pub const ROUTINE_REQUEST: &str = "Create a routine called \"Tensile Studio\" that starts from a webhook, with no other trigger. Its instruction:\n\n\
This request comes from me, sent from Tensile Studio on my Mac. The webhook body is JSON. Do the work in `task`. `context` describes my project and `earlier` holds the messages before this one. \
When you are done, or if you can't finish, send the result back exactly once with the Tensile Studio connector's tensile_send_message tool, following `how_to_reply` in the body. \
Don't use that connector for anything else unless the task asks for it. Ask me before you send, buy, publish or delete anything.\n\n\
Leave the routine on, then tell me where to find its webhook URL and key.";

/// The routine's address and key, kept together in the Keychain.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Webhook { pub url: String, pub key: String }

impl Webhook {
    /// From the two fields as pasted; the key may still have the header around it.
    pub fn read(url: &str, key: &str) -> Result<Webhook, String> {
        let url = url.trim();
        let ok = reqwest::Url::parse(url).is_ok_and(|u| u.scheme() == "https" && u.path().contains("/automations/webhook/") && u.username().is_empty() && u.password().is_none());
        if !ok { return Err("That isn't a Grok Bot webhook address. Copy POST to from the routine's Webhook section.".into()); }
        let words: Vec<&str> = key.split_whitespace().filter(|w| !matches!(w.to_lowercase().as_str(), "authorization:" | "bearer")).collect();
        match words[..] {
            [k] if k.bytes().all(|b| b.is_ascii_graphic()) => Ok(Webhook { url: url.into(), key: k.into() }),
            _ => Err("That key doesn't look right. Copy key from the routine's Webhook section.".into()),
        }
    }
    pub fn save(&self) -> bool { serde_json::to_string(self).is_ok_and(|t| crate::keychain::set(ACCOUNT, Some(&t))) }
}

// MARK: the way back

static WAITING: Lazy<Mutex<HashMap<String, oneshot::Sender<String>>>> = Lazy::new(Default::default);
/// Whether this copy of Tensile holds the relay connection answers arrive on.
static RELAY: Lazy<Mutex<Arc<AtomicBool>>> = Lazy::new(Default::default);

pub(crate) fn set_relay(serving: Arc<AtomicBool>) { *RELAY.lock() = serving; }
fn reachable() -> bool { RELAY.lock().load(Ordering::SeqCst) }
/// A Grok Bot task is still out.
pub fn busy() -> bool { !WAITING.lock().is_empty() }

/// A run waiting for its answer; dropping it (Stop, a failure) means a late answer is refused.
struct Wait { code: String, answer: oneshot::Receiver<String> }
impl Wait {
    fn new() -> Wait {
        let code = uuid::Uuid::new_v4().simple().to_string();
        let (tx, answer) = oneshot::channel();
        WAITING.lock().insert(code.clone(), tx);
        Wait { code, answer }
    }
}
impl Drop for Wait { fn drop(&mut self) { WAITING.lock().remove(&self.code); } }

/// Looks at a message that arrived over the relay. None: an ordinary message. Otherwise it is an answer from Grok Bot,
/// which never starts an agent, even when nothing waits for it any more.
pub fn deliver(message: &str) -> Option<Result<Value, String>> {
    static REPLY: Lazy<Regex> = Lazy::new(|| Regex::new(&format!(r"{MARK}[\s:]*([0-9a-fA-F]{{32}})\b")).unwrap());
    let Some(m) = REPLY.captures(message) else {
        return message.trim_start().starts_with(MARK).then(|| Err(format!("The reply code is missing or wrong. Start the message with {MARK} and the reply_code from the webhook body.")));
    };
    let (whole, code) = (m.get(0).unwrap(), m[1].to_lowercase());
    let answer = match message[whole.end()..].trim() { "" => message[..whole.start()].trim(), a => a };
    if answer.is_empty() { return Some(Err("The result is empty. Put it after the reply code and send it again.".into())); }
    let sent = WAITING.lock().remove(&code).is_some_and(|tx| tx.send(answer.to_string()).is_ok());
    Some(if sent { Ok(json!({"thread": "delivered", "runId": "delivered"})) } else { Err("Tensile Studio isn't waiting for this any more: it was answered or stopped. Don't send it again.".into()) })
}

// MARK: a run

pub async fn grok_bot(req: &RunRequest, rec: &RunRecorder) -> ExecResult<()> {
    let hook: Webhook = req.api_key.as_deref().and_then(|k| serde_json::from_str(k).ok()).ok_or_else(|| err("Grok Bot isn't connected. Set it up in Connectors > Grok Bot."))?;
    rec.add_secrets(vec![hook.key.clone()]);
    if !reachable() { return Err(err("Grok Bot sends its answer back through Tensile Cloud, and this Mac isn't online there. Open Cloud connect, turn on remote access, then try again.")); }
    run(&hook, req, rec, LONGEST).await
}

async fn run(hook: &Webhook, req: &RunRequest, rec: &RunRecorder, longest: Duration) -> ExecResult<()> {
    if !req.images.is_empty() { rec.event("note", "Pictures weren't sent", Some("Grok Bot's webhook takes text only.")); }
    let mut wait = Wait::new();
    let body = json!({
        "source": "Tensile Studio",
        "task": req.prompt,
        "earlier": req.history.iter().map(|t| json!({"role": t.role, "text": t.text})).collect::<Vec<_>>(),
        "context": req.system,
        "reply_code": wait.code,
        "how_to_reply": format!("Call the Tensile Studio connector's tool tensile_send_message once, with project set to \"grok-bot\" and message set to \"{MARK} {}\", a new line, then your complete result as Markdown, under {MAX_ANSWER} characters. \
Leave chat and agent out. That delivers the result; don't read the chat afterwards. If it says the Mac is offline, try again every minute for ten minutes. Tensile only shows what you put in that message, so include everything the user needs, with links to files or pages you made.", wait.code),
    });
    let call = rec.api_start("Start the routine", "POST", &hook.url, None);
    // Redirects would carry the task to another address.
    let client = reqwest::Client::builder().redirect(reqwest::redirect::Policy::none()).timeout(Duration::from_secs(60)).build()?;
    let sent = client.post(&hook.url).bearer_auth(&hook.key).json(&body).send().await;
    let res = match sent {
        Ok(r) => r,
        Err(e) => {
            // The address is in reqwest's message; the reason is enough.
            let why = if e.is_timeout() { "Grok Bot didn't confirm the task in a minute. It may still have started: look in Grok Bot before you send it again." } else { "Couldn't reach Grok Bot. Check your internet connection." };
            rec.api_end(call, None, None, None, Some(why));
            return Err(err(why));
        }
    };
    let status = res.status().as_u16();
    if status != 200 {
        let why = match status {
            401 | 403 => "Grok Bot refused the key. Copy the current one from the routine and save it in Connectors > Grok Bot.".to_string(),
            404 | 410 => "Grok Bot has no such routine. It may have been deleted; copy the address again in Connectors > Grok Bot.".into(),
            413 => "That's more than Grok Bot accepts at once. Start a new chat or send less.".into(),
            429 => "Grok Bot's hourly limit for routines is used up. Try again later.".into(),
            s => format!("Grok Bot didn't start the task (HTTP {s}). Check that the routine is on."),
        };
        rec.api_end(call, Some(status as i64), None, None, Some(&why));
        return Err(err(why));
    }
    rec.api_end(call, Some(200), None, None, None);
    rec.event("status", "Grok Bot is working", Some("Follow it in the Grok Bot app. If it asks to use Tensile Studio, choose Always allow. Stop ends the wait here, not the work there."));
    let answer = tokio::time::timeout(longest, &mut wait.answer).await
        .map_err(|_| err("Grok Bot hasn't answered in six hours. Look in the Grok Bot app for the result."))?
        .map_err(|_| err("The wait for Grok Bot ended unexpectedly."))?;
    rec.append_text(&answer);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cloud::tests::mock;
    use crate::model::{ChatTurn, PermissionMode, Run, RunKind};

    fn setup() -> (RunRequest, RunRecorder) {
        let agent = crate::discovery::grok_bot_agent();
        let mut req = RunRequest::new(agent.clone(), "Find three venues".into(), Some("the project".into()), "/tmp".into(), PermissionMode::WorkspaceWrite);
        req.history = vec![ChatTurn { role: "user".into(), text: "hello".into() }];
        let rec = RunRecorder::new(Run::new(RunKind::Task, "t", "p", "p", None, agent, "/tmp", None, None, PermissionMode::WorkspaceWrite));
        rec.start();
        (req, rec)
    }

    #[test]
    fn a_webhook_is_read_as_it_is_pasted() {
        let url = "https://api2.cursor.sh/automations/webhook/abc";
        for key in ["k_1", " Bearer k_1 ", "Authorization: Bearer k_1"] { assert_eq!(Webhook::read(url, key).unwrap(), Webhook { url: url.into(), key: "k_1".into() }); }
        for (u, k) in [("http://api2.cursor.sh/automations/webhook/abc", "k"), ("https://example.com/", "k"), ("https://a:b@x.com/automations/webhook/1", "k"), ("", "k"), (url, ""), (url, "Bearer"), (url, "two words")] {
            assert!(Webhook::read(u, k).is_err(), "{u} {k}");
        }
    }

    #[test]
    fn only_a_reply_is_taken_and_only_once() {
        assert!(deliver("Fix the login page").is_none());
        assert!(deliver("What does TENSILE-REPLY mean?").is_none());
        assert!(deliver("TENSILE-REPLY nope\nhi").unwrap().is_err(), "a wrong code never starts an agent");
        let mut w = Wait::new();
        assert!(deliver(&format!("TENSILE-REPLY {}", w.code)).unwrap().is_err(), "an empty answer can be sent again");
        assert!(deliver(&format!("```\nTENSILE-REPLY: {}\nDone", w.code.to_uppercase())).unwrap().is_ok());
        assert_eq!(w.answer.try_recv().unwrap(), "Done");
        assert!(deliver(&format!("TENSILE-REPLY {}\nDone", w.code)).unwrap().is_err());
        let gone = Wait::new().code.clone();
        assert!(deliver(&format!("TENSILE-REPLY {gone}\nLate")).unwrap().is_err(), "a stopped run takes no answer");
    }

    #[tokio::test]
    async fn a_task_goes_out_and_its_answer_comes_back() {
        let (base, seen) = mock(vec![(200, "{}")]).await;
        let (req, rec) = setup();
        let hook = Webhook { url: format!("{base}/automations/webhook/1"), key: "secret-key".into() };
        let log = seen.clone();
        let bot = async move {
            loop {
                let body: Option<String> = log.lock().first().map(|r| r.3.clone());
                if let Some(b) = body {
                    let v: Value = serde_json::from_str(&b).unwrap();
                    assert_eq!((v["task"].as_str(), v["context"].as_str(), v["earlier"][0]["text"].as_str()), (Some("Find three venues"), Some("the project"), Some("hello")));
                    let first = v["how_to_reply"].as_str().unwrap().split('"').nth(3).unwrap().to_string();
                    return deliver(&format!("{first}\n# Venues")).unwrap();
                }
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
        };
        let (done, replied) = tokio::join!(run(&hook, &req, &rec, Duration::from_secs(5)), bot);
        done.unwrap();
        assert!(replied.is_ok());
        assert_eq!(rec.snapshot().text, "# Venues");
        assert_eq!(seen.lock()[0].2, "Bearer secret-key");
    }

    /// The whole way through a local Tensile Cloud (`wrangler dev`), with a stand-in for Grok Bot at GROK_HOOK that answers
    /// through the connector: TENSILE_CLOUD_URL, GROK_HOST_TOKEN and GROK_HOOK say where they are.
    #[tokio::test]
    #[ignore = "needs a local Tensile Cloud"]
    async fn live_round_trip_through_a_local_cloud() {
        let var = |k: &str| std::env::var(k).unwrap();
        let (app_tx, mut app_rx) = tokio::sync::mpsc::unbounded_channel();
        let opts = crate::cloud::host::Options { token: var("GROK_HOST_TOKEN"), name: "Test Mac".into(), version: "1".into(), allow_terminal: Default::default(), wake: None };
        let host = crate::cloud::host::spawn(&tokio::runtime::Handle::current(), opts, app_tx, |_| {});
        let (mut req, rec) = setup();
        req.api_key = Some(json!({"url": var("GROK_HOOK"), "key": "hook-key"}).to_string());
        for _ in 0..100 { if reachable() { break; } tokio::time::sleep(Duration::from_millis(100)).await; }
        crate::exec::execute(req, rec.clone()).await;
        let run = rec.snapshot();
        assert_eq!((run.error.as_deref(), run.text.as_str()), (None, "# Venues\n\nThree of them."));
        assert!(!serde_json::to_string(&run).unwrap().contains("hook-key"), "the key isn't in the run's record");
        assert!(app_rx.try_recv().is_err(), "the answer never reached the app as a message");
        host.stop();
    }

    #[tokio::test]
    async fn a_refusal_or_silence_ends_the_run() {
        let (req, rec) = setup();
        for (status, says) in [(401, "refused the key"), (404, "no such routine"), (429, "hourly limit"), (302, "HTTP 302"), (500, "HTTP 500")] {
            let (base, _) = mock(vec![(status, "{}")]).await;
            let e = run(&Webhook { url: base, key: "k".into() }, &req, &rec, Duration::from_secs(5)).await.unwrap_err().to_string();
            assert!(e.contains(says), "{e}");
        }
        let (base, _) = mock(vec![(200, "{}")]).await;
        assert!(run(&Webhook { url: base, key: "k".into() }, &req, &rec, Duration::from_millis(50)).await.unwrap_err().to_string().contains("hasn't answered"));
    }
}
