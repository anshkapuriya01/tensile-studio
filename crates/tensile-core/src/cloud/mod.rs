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
const KEYCHAIN_ACCOUNT: &str = "tensile-cloud-host-token";

/// The server (TENSILE_CLOUD_URL overrides it for local testing).
pub fn base_url() -> String {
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
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct HostInfo { pub id: String, pub name: String, #[serde(default)] pub online: bool, #[serde(default)] pub last_seen: Option<i64> }

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct Me { pub user: CloudUser, pub plan: Plan, #[serde(default)] pub hosts: Vec<HostInfo>, #[serde(default)] pub host: Option<HostRef> }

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
    /// The server answered with an error message.
    Server(u16, String),
    /// No answer (offline, DNS, TLS).
    Network(String),
}

impl std::fmt::Display for CloudError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            CloudError::Unlinked => write!(f, "This Mac isn't linked to a Tensile Cloud account any more."),
            CloudError::Server(_, m) => write!(f, "{m}"),
            CloudError::Network(m) => write!(f, "Couldn't reach Tensile Cloud: {m}"),
        }
    }
}

fn account_path() -> std::path::PathBuf { crate::paths::tensile_root().join("cloud.json") }

pub fn account() -> Option<Account> {
    let a: Account = serde_json::from_slice(&std::fs::read(account_path()).ok()?).ok()?;
    token().is_some().then_some(a)
}

pub fn token() -> Option<String> { crate::keychain::get(KEYCHAIN_ACCOUNT).filter(|t| t.starts_with("tch_")) }

pub fn save_account(token: &str, a: &Account) -> Result<(), String> {
    if !crate::keychain::set(KEYCHAIN_ACCOUNT, Some(token)) { return Err("Couldn't save the Tensile Cloud token in the Keychain.".into()); }
    let p = account_path();
    if let Some(d) = p.parent() { let _ = std::fs::create_dir_all(d); }
    std::fs::write(&p, serde_json::to_vec_pretty(a).unwrap_or_default()).map_err(|e| e.to_string())
}

pub fn forget_account() {
    crate::keychain::set(KEYCHAIN_ACCOUNT, None);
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
            token: v.get("token").and_then(|t| t.as_str()).unwrap_or_default().to_string(),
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

/// Dodo Payments customer portal (cancel, card, invoices).
pub async fn portal_url(token: &str) -> Result<String, CloudError> { url_of(call(reqwest::Method::POST, "/api/billing/portal", Some(token), None).await?) }

/// Unlinks this Mac on the server (its token stops working) and forgets it here.
pub async fn unlink(token: &str, host_id: &str) -> Result<(), CloudError> {
    let r = call(reqwest::Method::DELETE, &format!("/api/hosts/{host_id}"), Some(token), None).await;
    match r { Ok(_) | Err(CloudError::Unlinked) | Err(CloudError::Server(404, _)) => { forget_account(); Ok(()) } Err(e) => Err(e) }
}

/// The dashboard in the browser (your Macs, the plan, remote access).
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
mod tests {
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
    }
}
