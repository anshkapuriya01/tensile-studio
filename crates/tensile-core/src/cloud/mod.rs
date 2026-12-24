//! Tensile Cloud, Mac side: the account link (a code approved in the browser, like signing in a TV), the plan
//! (Dodo Payments, $5/month, decided by the server), and the relay connection that lets the owner reach this Mac from
//! any browser (`host`). Protocol: tensile-cloud/docs/protocol.md (private repository).
//!
//! Nothing secret ships in the app: the Mac's token is issued by the server when the owner approves the link, kept in
//! the Keychain, and only ever sent to the Tensile Cloud server.
pub mod host;
pub mod serve;
pub mod term;

use serde::{Deserialize, Serialize};
use std::time::Duration;

pub const DEFAULT_URL: &str = "https://tensile.amplfyd.com";
pub(crate) const KEYCHAIN_ACCOUNT: &str = "tensile-cloud-host-token";

#[cfg(test)]
thread_local! {
    /// Unit tests point one thread at a local mock server without touching the process-wide environment.
    static TEST_URL: std::cell::RefCell<Option<String>> = const { std::cell::RefCell::new(None) };
}

/// The server (TENSILE_CLOUD_URL overrides it for local testing).
pub fn base_url() -> String {
    #[cfg(test)]
    if let Some(u) = TEST_URL.with(|u| u.borrow().clone()) { return u; }
    std::env::var("TENSILE_CLOUD_URL").ok().filter(|u| u.starts_with("http")).map(|u| u.trim_end_matches('/').to_string())
        .unwrap_or_else(|| DEFAULT_URL.to_string())
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CloudUser { pub id: i64, pub login: String, #[serde(default)] pub name: Option<String>, #[serde(default)] pub avatar_url: Option<String> }

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct HostRef { pub id: String, pub name: String }

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Plan {
    pub active: bool,
    pub status: String,
    #[serde(default)] pub renews_at: Option<i64>,
    #[serde(default)] pub price: String,
    #[serde(default)] pub mode: String,
    #[serde(default)] pub manageable: bool,
    /// What gives access right now: "dodo" (web), "complimentary" (free access), "apple_iap" (the iPhone app's
    /// App Store subscription) or "none". Empty from a server that predates it.
    #[serde(default)] pub source: String,
    /// When free access ends (ms), if that's what gives access.
    #[serde(default)] pub comped_until: Option<i64>,
}

impl Plan {
    pub fn is_app_store(&self) -> bool { self.source == "apple_iap" }
    pub fn is_complimentary(&self) -> bool { self.source == "complimentary" }
    /// The Dodo customer portal only manages a web plan: an App Store subscription is managed on the iPhone, and a
    /// stale Dodo customer from an earlier web plan must not send an App Store subscriber there.
    pub fn web_billing_manageable(&self) -> bool { self.manageable && !self.is_app_store() && !self.is_complimentary() }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct HostInfo { pub id: String, pub name: String, #[serde(default)] pub online: bool, #[serde(default)] pub last_seen: Option<i64> }

/// This Mac as the server sees it (`/api/me` with the host token). `confirmed` is false until the owner allowed the
/// link on this Mac; None from a server that predates confirmation.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct MeHost { pub id: String, pub name: String, #[serde(default)] pub confirmed: Option<bool> }

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct Me { pub user: CloudUser, pub plan: Plan, #[serde(default)] pub hosts: Vec<HostInfo>, #[serde(default)] pub host: Option<MeHost> }

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LinkStart { pub code: String, pub poll_token: String, pub url: String, pub expires_in: u64, pub interval: u64 }

#[derive(Clone, Debug, PartialEq)]
pub enum LinkPoll { Pending, Expired, Approved { token: String, host: HostRef, user: CloudUser } }

/// What this Mac remembers about its link (not secret; the token is in the Keychain).
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct Account { pub host: HostRef, pub user: CloudUser }

#[derive(Debug, Clone, PartialEq)]
pub enum CloudError {
    /// The token was refused: the Mac was unlinked on the website.
    Unlinked,
    /// The link exists but the owner hasn't allowed it on this Mac yet (`code: "unconfirmed"`).
    Unconfirmed,
    /// The server answered with an error message.
    Server(u16, String),
    /// No answer (offline, DNS, TLS).
    Network(String),
}

impl std::fmt::Display for CloudError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            CloudError::Unlinked => write!(f, "This Mac isn't linked to a Tensile Cloud account any more."),
            CloudError::Unconfirmed => write!(f, "This link hasn't been allowed on this Mac yet."),
            CloudError::Server(_, m) => write!(f, "{m}"),
            CloudError::Network(m) => write!(f, "Couldn't reach Tensile Cloud: {m}"),
        }
    }
}

fn account_path() -> std::path::PathBuf { crate::paths::tensile_root().join("cloud.json") }

/// The macOS Keychain account that holds the host token. Isolated whenever `TENSILE_CLOUD_URL` points away from the
/// real server (`wrangler dev` while developing Tensile Cloud itself): that must never read, overwrite or erase the
/// user's real saved link, which lives under the plain `KEYCHAIN_ACCOUNT` name.
fn keychain_account() -> &'static str { if base_url() == DEFAULT_URL { KEYCHAIN_ACCOUNT } else { "tensile-cloud-host-token-test" } }

pub fn account() -> Option<Account> {
    let a: Account = serde_json::from_slice(&std::fs::read(account_path()).ok()?).ok()?;
    token().is_some().then_some(a)
}

pub fn token() -> Option<String> { crate::keychain::get(keychain_account()).filter(|t| valid_token(t)) }

/// A host token as the server issues it: `tch_` and URL-safe characters (it goes into an HTTP header).
fn valid_token(t: &str) -> bool {
    t.starts_with("tch_") && (8..=200).contains(&t.len()) && t.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'.'))
}

pub fn save_account(token: &str, a: &Account) -> Result<(), String> {
    if !crate::keychain::set(keychain_account(), Some(token)) { return Err("Couldn't save the Tensile Cloud token in the Keychain.".into()); }
    let p = account_path();
    if let Some(d) = p.parent() { let _ = std::fs::create_dir_all(d); }
    std::fs::write(&p, serde_json::to_vec_pretty(a).unwrap_or_default()).map_err(|e| e.to_string())
}

pub fn forget_account() {
    crate::keychain::set(keychain_account(), None);
    let _ = std::fs::remove_file(account_path());
}

fn client() -> reqwest::Client {
    reqwest::Client::builder().timeout(Duration::from_secs(20)).user_agent(concat!("TensileStudio/", env!("CARGO_PKG_VERSION"))).build()
        .unwrap_or_else(|_| reqwest::Client::new())
}

async fn call(method: reqwest::Method, path: &str, token: Option<&str>, body: Option<serde_json::Value>) -> Result<serde_json::Value, CloudError> {
    let mut rb = client().request(method, format!("{}{path}", base_url()));
    if let Some(t) = token { rb = rb.bearer_auth(t); }
    if let Some(b) = body { rb = rb.json(&b); }
    let res = rb.send().await.map_err(|e| CloudError::Network(e.without_url().to_string()))?;
    let status = res.status().as_u16();
    let v: serde_json::Value = res.json().await.unwrap_or(serde_json::Value::Null);
    if (200..300).contains(&status) { return Ok(v); }
    if status == 401 && token.is_some() { return Err(CloudError::Unlinked); }
    if v.get("code").and_then(|c| c.as_str()) == Some("unconfirmed") { return Err(CloudError::Unconfirmed); }
    Err(CloudError::Server(status, v.get("error").and_then(|e| e.as_str()).unwrap_or("Tensile Cloud refused the request.").to_string()))
}

fn parse<T: serde::de::DeserializeOwned>(v: serde_json::Value) -> Result<T, CloudError> {
    serde_json::from_value(v).map_err(|e| CloudError::Server(200, format!("Unexpected reply from Tensile Cloud: {e}")))
}

/// Asks to link this Mac; the owner approves `code` at `url` in a signed-in browser.
pub async fn link_start(name: &str) -> Result<LinkStart, CloudError> {
    parse(call(reqwest::Method::POST, "/api/link/start", None, Some(serde_json::json!({ "name": name }))).await?)
}

pub async fn link_poll(poll_token: &str) -> Result<LinkPoll, CloudError> {
    let v = call(reqwest::Method::POST, "/api/link/poll", None, Some(serde_json::json!({ "pollToken": poll_token }))).await?;
    Ok(match v.get("status").and_then(|s| s.as_str()) {
        Some("approved") => LinkPoll::Approved {
            token: v.get("token").and_then(|t| t.as_str()).filter(|t| valid_token(t)).map(String::from)
                .ok_or_else(|| CloudError::Server(200, "Tensile Cloud sent an unusable token.".into()))?,
            host: parse(v.get("host").cloned().unwrap_or_default())?,
            user: parse(v.get("user").cloned().unwrap_or_default())?,
        },
        Some("pending") => LinkPoll::Pending,
        _ => LinkPoll::Expired,
    })
}

pub async fn me(token: &str) -> Result<Me, CloudError> { parse(call(reqwest::Method::GET, "/api/me", Some(token), None).await?) }

fn url_of(v: serde_json::Value) -> Result<String, CloudError> {
    v.get("url").and_then(|u| u.as_str()).filter(|u| u.starts_with("https://") || u.starts_with("http://")).map(String::from)
        .ok_or_else(|| CloudError::Server(200, "Tensile Cloud didn't return a link.".into()))
}

/// Dodo Payments hosted checkout for the $5/month plan.
pub async fn checkout_url(token: &str) -> Result<String, CloudError> { url_of(call(reqwest::Method::POST, "/api/billing/checkout", Some(token), None).await?) }

/// Unlinks this Mac on the server (its token stops working) and forgets it here.
pub async fn unlink(token: &str, host_id: &str) -> Result<(), CloudError> {
    let r = call(reqwest::Method::DELETE, &format!("/api/hosts/{}", path_segment(host_id)), Some(token), None).await;
    match r { Ok(_) | Err(CloudError::Unlinked) | Err(CloudError::Server(404, _)) => { forget_account(); Ok(()) } Err(e) => Err(e) }
}

/// The owner allowed the link on this Mac: from now on the relay accepts it and browsers can reach it.
pub async fn confirm(token: &str) -> Result<(), CloudError> {
    call(reqwest::Method::POST, "/api/hosts/confirm", Some(token), Some(serde_json::json!({}))).await.map(|_| ())
}

/// The owner refused the link on this Mac: the token is wiped here whatever the server answers (an unconfirmed link
/// also lapses on the server by itself), then the server is asked to delete it.
pub async fn deny(token: &str, host_id: &str) -> Result<(), CloudError> {
    forget_account();
    match call(reqwest::Method::DELETE, &format!("/api/hosts/{}", path_segment(host_id)), Some(token), None).await {
        Ok(_) | Err(CloudError::Unlinked) | Err(CloudError::Server(404, _)) => Ok(()),
        Err(e) => Err(e),
    }
}

/// A server-supplied id made safe to put in a URL path (it can't add segments or a query).
fn path_segment(id: &str) -> String {
    id.chars().filter(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_')).take(100).collect()
}

/// What to do with a stored link after asking the server about it.
#[derive(Clone, Debug, PartialEq)]
pub enum Gate {
    /// Confirmed (or a server without confirmation): the relay may run.
    Serve,
    /// Approved in a browser but not allowed on this Mac yet: ask the owner before anything is served.
    AskOwner,
    /// The token is dead: forget the link.
    Forget,
    /// Couldn't tell (offline, server error): change nothing.
    Unknown,
}

pub fn gate(r: &Result<Me, CloudError>) -> Gate {
    match r {
        Ok(me) if me.host.as_ref().and_then(|h| h.confirmed) == Some(false) => Gate::AskOwner,
        Ok(_) => Gate::Serve,
        Err(CloudError::Unconfirmed) => Gate::AskOwner,
        Err(CloudError::Unlinked) => Gate::Forget,
        Err(_) => Gate::Unknown,
    }
}

/// Text from the server shown in the confirmation, with control and bidirectional-override characters removed (so a
/// display name can't fake or reorder what the owner reads) and its length capped.
pub fn display_text(s: &str, max: usize) -> String {
    let clean: String = s.chars().filter(|c| !matches!(*c as u32, 0x200B..=0x200F | 0x202A..=0x202E | 0x2060..=0x2069 | 0xFEFF))
        .map(|c| if c.is_control() { ' ' } else { c }).collect();
    let clean = clean.split_whitespace().collect::<Vec<_>>().join(" ");
    if clean.chars().count() <= max { clean } else { format!("{}…", clean.chars().take(max).collect::<String>()) }
}

/// The question asked before a new link may reach this Mac.
pub fn confirm_question(user: &CloudUser) -> String {
    let login = display_text(&user.login, 39);
    match user.name.as_deref().map(|n| display_text(n, 60)).filter(|n| !n.is_empty() && *n != login) {
        Some(name) => format!("Allow @{login} ({name}) to reach this Mac remotely?"),
        None => format!("Allow @{login} to reach this Mac remotely?"),
    }
}

/// The dashboard in the browser (your Macs, the plan, remote access, billing). Billing is managed only there: the
/// server refuses the customer portal to a Mac's token, so a Mac linked by mistake can't reach the account's billing.
pub fn dashboard_url() -> String { format!("{}/app", base_url()) }

/// The relay address for this Mac (wss:// for https://).
pub fn relay_url() -> String {
    let b = base_url();
    let ws = b.strip_prefix("https://").map(|r| format!("wss://{r}")).or_else(|| b.strip_prefix("http://").map(|r| format!("ws://{r}"))).unwrap_or(b);
    format!("{ws}/relay/host")
}

/// A readable name for this Mac ("Ansh's MacBook Pro").
pub fn default_host_name() -> String {
    std::process::Command::new("/usr/sbin/scutil").arg("--get").arg("ComputerName").output().ok()
        .and_then(|o| String::from_utf8(o.stdout).ok()).map(|s| s.trim().to_string()).filter(|s| !s.is_empty())
        .unwrap_or_else(|| "My Mac".into())
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    #[test]
    fn relay_url_follows_the_server_scheme() {
        std::env::set_var("TENSILE_CLOUD_URL", "http://localhost:8790/");
        assert_eq!(relay_url(), "ws://localhost:8790/relay/host");
        std::env::set_var("TENSILE_CLOUD_URL", "https://tensile.amplfyd.com");
        assert_eq!(relay_url(), "wss://tensile.amplfyd.com/relay/host");
        std::env::remove_var("TENSILE_CLOUD_URL");
        assert_eq!(base_url(), DEFAULT_URL);
    }

    /// A one-shot HTTP server per canned reply; records (method, path, authorization, body) of each request.
    pub(crate) async fn mock(replies: Vec<(u16, &'static str)>) -> (String, std::sync::Arc<parking_lot::Mutex<Vec<(String, String, String, String)>>>) {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}", l.local_addr().unwrap());
        let seen = std::sync::Arc::new(parking_lot::Mutex::new(vec![]));
        let s2 = seen.clone();
        tokio::spawn(async move {
            for (status, body) in replies {
                let Ok((mut sock, _)) = l.accept().await else { return };
                let mut buf = vec![];
                let mut tmp = [0u8; 8192];
                let (head, len) = loop {
                    let n = sock.read(&mut tmp).await.unwrap();
                    if n == 0 { return; }
                    buf.extend_from_slice(&tmp[..n]);
                    if let Some(p) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
                        let h = String::from_utf8_lossy(&buf[..p]).to_string();
                        let len = h.lines().find_map(|x| x.to_lowercase().strip_prefix("content-length:").map(|v| v.trim().parse::<usize>().unwrap())).unwrap_or(0);
                        break (p + 4, len);
                    }
                };
                while buf.len() < head + len { let n = sock.read(&mut tmp).await.unwrap(); if n == 0 { break; } buf.extend_from_slice(&tmp[..n]); }
                let h = String::from_utf8_lossy(&buf[..head]).to_string();
                let mut first = h.lines().next().unwrap_or("").split(' ');
                let (m, path) = (first.next().unwrap_or("").to_string(), first.next().unwrap_or("").to_string());
                let auth = h.lines().find_map(|x| x.to_lowercase().starts_with("authorization:").then(|| x[14..].trim().to_string())).unwrap_or_default();
                s2.lock().push((m, path, auth, String::from_utf8_lossy(&buf[head..head + len]).to_string()));
                let resp = format!("HTTP/1.1 {status} X\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}", body.len());
                let _ = sock.write_all(resp.as_bytes()).await;
            }
        });
        (url, seen)
    }

    pub(crate) fn use_server(url: &str) { TEST_URL.with(|u| *u.borrow_mut() = Some(url.to_string())); }

    const TOKEN: &str = "tch_abcdefghijklmnop";

    #[tokio::test]
    async fn allow_posts_the_confirmation_with_the_host_token() {
        let (url, seen) = mock(vec![(200, r#"{"ok":true}"#)]).await;
        use_server(&url);
        confirm(TOKEN).await.unwrap();
        let s = seen.lock();
        assert_eq!((s[0].0.as_str(), s[0].1.as_str(), s[0].2.as_str(), s[0].3.as_str()), ("POST", "/api/hosts/confirm", "Bearer tch_abcdefghijklmnop", "{}"));
    }

    #[tokio::test]
    async fn the_server_decides_whether_to_serve_ask_or_forget() {
        let me_json = |confirmed: &str| format!(r#"{{"user":{{"id":1,"login":"ansh","name":"Ansh"}},"plan":{{"active":true,"status":"active"}},"hosts":[],"host":{{"id":"h1","name":"Mac"{confirmed}}}}}"#);
        let (unconf, conf, old) = (me_json(r#","confirmed":false"#), me_json(r#","confirmed":true"#), me_json(""));
        let (url, _) = mock(vec![
            (200, Box::leak(unconf.into_boxed_str())), (200, Box::leak(conf.into_boxed_str())), (200, Box::leak(old.into_boxed_str())),
            (403, r#"{"error":"Not confirmed on the Mac yet","code":"unconfirmed"}"#), (409, r#"{"error":"x","code":"unconfirmed"}"#),
            (401, r#"{"error":"unlinked","code":"unlinked"}"#), (500, r#"{"error":"boom"}"#),
        ]).await;
        use_server(&url);
        let mut gates = vec![];
        for _ in 0..7 { gates.push(gate(&me(TOKEN).await)); }
        assert_eq!(gates, vec![Gate::AskOwner, Gate::Serve, Gate::Serve, Gate::AskOwner, Gate::AskOwner, Gate::Forget, Gate::Unknown]);
        use_server("http://127.0.0.1:9");
        assert_eq!(gate(&me(TOKEN).await), Gate::Unknown, "offline changes nothing");
    }

    #[tokio::test]
    async fn deny_wipes_the_token_even_when_the_server_fails() {
        let _env = crate::paths::testenv::home();
        let _g = crate::paths::testenv::LOCK.lock();
        let acc = Account { host: HostRef { id: "h1".into(), name: "Mac".into() }, user: CloudUser { id: 1, login: "ansh".into(), ..Default::default() } };
        for (status, body) in [(200, r#"{"ok":true}"#), (500, r#"{"error":"boom"}"#), (404, r#"{"error":"gone"}"#)] {
            save_account(TOKEN, &acc).unwrap();
            assert!(account().is_some() && token().is_some());
            let (url, seen) = mock(vec![(status, body)]).await;
            use_server(&url);
            let r = deny(TOKEN, "h1/../../api/link/approve?x=1").await;
            assert_eq!(r.is_ok(), status != 500);
            assert_eq!((token(), account()), (None, None), "status {status}: nothing of the link is left on this Mac");
            assert!(!account_path().exists());
            let s = seen.lock();
            assert_eq!((s[0].0.as_str(), s[0].1.as_str(), s[0].2.as_str()), ("DELETE", "/api/hosts/h1apilinkapprovex1", "Bearer tch_abcdefghijklmnop"), "the id can't change the path");
        }
        // Offline: still wiped.
        save_account(TOKEN, &acc).unwrap();
        use_server("http://127.0.0.1:9");
        assert!(matches!(deny(TOKEN, "h1").await, Err(CloudError::Network(_))));
        assert_eq!(token(), None);
    }

    #[tokio::test]
    async fn an_approval_without_a_usable_token_is_refused() {
        let (url, _) = mock(vec![
            (200, r#"{"status":"approved","token":"","host":{"id":"h","name":"M"},"user":{"id":1,"login":"a"}}"#),
            (200, r#"{"status":"approved","token":"tch_ok\r\nX-Evil: 1","host":{"id":"h","name":"M"},"user":{"id":1,"login":"a"}}"#),
            (200, r#"{"status":"approved","host":{"id":"h","name":"M"},"user":{"id":1,"login":"a"}}"#),
            (200, r#"{"status":"approved","token":"tch_abcdefghijklmnop","host":{"id":"h","name":"M"},"user":{"id":1,"login":"a"}}"#),
        ]).await;
        use_server(&url);
        for _ in 0..3 { assert!(link_poll("p").await.is_err()); }
        assert!(matches!(link_poll("p").await, Ok(LinkPoll::Approved { .. })));
    }

    #[test]
    fn the_question_names_the_account_and_cant_be_spoofed() {
        let u = |login: &str, name: Option<&str>| CloudUser { id: 1, login: login.into(), name: name.map(String::from), avatar_url: None };
        assert_eq!(confirm_question(&u("ansh", Some("Ansh Kapuriya"))), "Allow @ansh (Ansh Kapuriya) to reach this Mac remotely?");
        assert_eq!(confirm_question(&u("ansh", None)), "Allow @ansh to reach this Mac remotely?");
        assert_eq!(confirm_question(&u("ansh", Some("  "))), "Allow @ansh to reach this Mac remotely?");
        // Right-to-left override, zero-width and control characters, newlines that would push text out of view.
        let q = confirm_question(&u("evil\u{202E}hsna", Some("Ansh\u{200B}\nKapuriya\u{2066}\u{0007}")));
        assert_eq!(q, "Allow @evilhsna (Ansh Kapuriya) to reach this Mac remotely?");
        for bad in ["\u{202A}", "\u{202B}", "\u{202C}", "\u{202D}", "\u{202E}", "\u{2066}", "\u{2067}", "\u{2068}", "\u{2069}", "\u{200E}", "\u{200F}", "\u{FEFF}", "\u{0000}", "\u{001B}[31m", "\r"] {
            let t = display_text(&format!("a{bad}b"), 60);
            assert!(t.chars().all(|c| !c.is_control() && !matches!(c as u32, 0x200B..=0x200F | 0x202A..=0x202E | 0x2060..=0x2069 | 0xFEFF)), "{bad:?} -> {t:?}");
        }
        assert_eq!(display_text(&"x".repeat(500), 60).chars().count(), 61);
    }

    #[test]
    fn plan_and_me_parse_the_servers_json() {
        let v = serde_json::json!({"user": {"id": 5, "login": "ansh", "name": null, "avatarUrl": "https://a"},
            "plan": {"active": true, "status": "active", "renewsAt": 1796659518670i64, "price": "$5/month", "mode": "test_mode", "manageable": true},
            "hosts": [{"id": "h1", "name": "Mac", "online": true, "lastSeen": null, "createdAt": 1}], "host": {"id": "h1", "name": "Mac"}});
        let me: Me = parse(v).unwrap();
        assert!(me.plan.active && me.plan.manageable);
        assert_eq!(me.user.avatar_url.as_deref(), Some("https://a"));
        assert_eq!(me.host.unwrap().id, "h1");
        assert!(me.hosts[0].online);
        assert!(me.plan.web_billing_manageable(), "an older server without `source`: the web plan is managed on the web");
    }

    #[test]
    fn app_store_and_free_plans_are_not_sent_to_the_web_portal() {
        // An App Store subscriber who once had a Dodo customer: active, manageable on the server, but not on the web.
        let apple: Plan = serde_json::from_value(serde_json::json!({"active": true, "status": "cancelled", "renewsAt": 1796659518670i64,
            "compedUntil": null, "price": "$5/month", "mode": "live_mode", "manageable": true, "source": "apple_iap"})).unwrap();
        assert!(apple.active && apple.is_app_store() && !apple.web_billing_manageable());
        let free: Plan = serde_json::from_value(serde_json::json!({"active": true, "status": "active", "renewsAt": null,
            "compedUntil": 1796659518670i64, "price": "$5/month", "mode": "live_mode", "manageable": true, "source": "complimentary"})).unwrap();
        assert!(free.is_complimentary() && free.comped_until == Some(1796659518670) && !free.web_billing_manageable());
        let web: Plan = serde_json::from_value(serde_json::json!({"active": true, "status": "active", "renewsAt": 1, "price": "$5/month",
            "manageable": true, "source": "dodo"})).unwrap();
        assert!(web.web_billing_manageable());
    }
}
