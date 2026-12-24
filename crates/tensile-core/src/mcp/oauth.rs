//! Signing in to a remote connector in the browser: the MCP authorization flow (protected resource metadata, dynamic
//! client registration, PKCE with a loopback redirect, refresh tokens). The tokens go to the Keychain.
use super::client::{http_client, read_text, PROTOCOL};
use super::{check_url, fail, McpError};
use base64::{engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD}, Engine};
use reqwest::Url;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use tokio::io::{AsyncReadExt, AsyncWriteExt};

#[derive(Clone, PartialEq, Serialize, Deserialize)]
pub struct Tokens {
    pub access: String,
    pub refresh: Option<String>,
    /// Unix seconds; None when the server didn't say.
    pub expires: Option<i64>,
    pub token_url: String,
    pub client_id: String,
    pub client_secret: Option<String>,
    /// Send the client's id and secret in the Authorization header instead of the form.
    #[serde(default)] pub basic: bool,
    pub resource: String,
}
impl Tokens { pub fn expiring(&self) -> bool { self.refresh.is_some() && self.expires.is_some_and(|e| e - chrono::Utc::now().timestamp() < 60) } }

fn s(v: &Value, k: &str) -> Option<String> { v.get(k).and_then(|x| x.as_str()).filter(|x| !x.is_empty()).map(String::from) }
fn random() -> String {
    use ring::rand::SecureRandom;
    let mut b = [0u8; 32];
    ring::rand::SystemRandom::new().fill(&mut b).expect("system randomness");
    URL_SAFE_NO_PAD.encode(b)
}
/// `rest` on the site of `u`: `/.well-known/…`.
fn on_site(u: &Url, rest: &str) -> Url { let mut n = u.clone(); n.set_path(rest); n.set_query(None); n.set_fragment(None); n }

async fn get_json(url: Url) -> Option<Value> {
    let r = http_client(&url).ok()?.get(url).header("Accept", "application/json").header("MCP-Protocol-Version", PROTOCOL)
        .timeout(std::time::Duration::from_secs(20)).send().await.ok()?;
    if !r.status().is_success() { return None; }
    serde_json::from_str(&read_text(r, 1_000_000).await).ok()
}

/// `name="value"` (or an unquoted value) in a WWW-Authenticate header.
fn param(header: &str, name: &str) -> Option<String> {
    let i = header.find(&format!("{name}="))? + name.len() + 1;
    let rest = &header[i..];
    Some(match rest.strip_prefix('"') { Some(q) => q.split('"').next()?, None => rest.split([',', ' ']).next()? }.to_string())
}

struct Site { authorize: Url, token: Url, register: Url, issuer: String, auth_method: &'static str, scope: Option<String>, resource: String }

/// Where and how to sign in to the server at `url`.
async fn discover(url: &Url) -> Result<Site, McpError> {
    let hello = json!({"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {"protocolVersion": PROTOCOL, "capabilities": {}, "clientInfo": {"name": "Tensile Studio", "version": env!("CARGO_PKG_VERSION")}}});
    let r = http_client(url)?.post(url.clone()).header("Accept", "application/json, text/event-stream").json(&hello).timeout(std::time::Duration::from_secs(20)).send().await
        .map_err(|_| McpError::Failed(format!("Couldn't reach {}.", url.host_str().unwrap_or("the server"))))?;
    let www = r.headers().get("www-authenticate").and_then(|v| v.to_str().ok()).unwrap_or("").to_string();
    drop(r);
    let path = url.path().trim_end_matches('/');
    let mut places: Vec<Url> = param(&www, "resource_metadata").and_then(|u| check_url(&u).ok()).filter(|u| u.origin() == url.origin()).into_iter().collect();
    places.push(on_site(url, &format!("/.well-known/oauth-protected-resource{path}")));
    places.push(on_site(url, "/.well-known/oauth-protected-resource"));
    let mut about = Value::Null;
    for p in places { if let Some(v) = get_json(p).await { about = v; break; } }
    // Older servers have no resource metadata and sign in on their own site.
    let issuer = about.get("authorization_servers").and_then(|a| a.as_array()).and_then(|a| a.first()).and_then(|a| a.as_str()).map(String::from)
        .unwrap_or_else(|| url.origin().ascii_serialization());
    let iu = check_url(&issuer).map_err(McpError::Failed)?;
    let ip = iu.path().trim_end_matches('/').to_string();
    let mut meta = Value::Null;
    for p in [format!("/.well-known/oauth-authorization-server{ip}"), format!("/.well-known/openid-configuration{ip}"), format!("{ip}/.well-known/openid-configuration")] {
        if let Some(v) = get_json(on_site(&iu, &p)).await.filter(|v| s(v, "authorization_endpoint").is_some()) { meta = v; break; }
    }
    if meta.is_null() { return fail("This server doesn't offer a browser sign-in. Add a key instead."); }
    let endpoint = |k: &str| s(&meta, k).ok_or(()).and_then(|u| check_url(&u).map_err(|_| ()));
    let (Ok(authorize), Ok(token)) = (endpoint("authorization_endpoint"), endpoint("token_endpoint")) else { return fail("This server's sign-in is set up in a way Tensile can't use.") };
    let Ok(register) = endpoint("registration_endpoint") else { return fail("This service doesn't let new apps sign in by themselves. Add a key instead.") };
    let has = |k: &str, v: &str| meta.get(k).and_then(|a| a.as_array()).is_some_and(|a| a.iter().any(|x| x.as_str() == Some(v)));
    if !has("code_challenge_methods_supported", "S256") { return fail("This server's sign-in lacks a protection Tensile requires (PKCE)."); }
    let m = "token_endpoint_auth_methods_supported";
    let auth_method = if has(m, "none") { "none" } else if has(m, "client_secret_post") { "client_secret_post" } else { "client_secret_basic" };
    let scope = param(&www, "scope").or_else(|| about.get("scopes_supported").and_then(|a| a.as_array()).map(|a| a.iter().filter_map(|x| x.as_str()).collect::<Vec<_>>().join(" "))).filter(|x| !x.is_empty());
    Ok(Site { authorize, token, register, issuer: s(&meta, "issuer").unwrap_or(issuer), auth_method, scope, 
        // Tokens are asked for this server only, whatever its metadata claims.
        resource: s(&about, "resource").filter(|r| Url::parse(r).is_ok_and(|r| r.origin() == url.origin())).unwrap_or_else(|| url.to_string()) })
}

/// Signs in to the server at `url`; `open` shows the sign-in page. Waits up to five minutes for the user.
pub async fn sign_in(url: &str, open: impl FnOnce(&str)) -> Result<Tokens, McpError> {
    let url = check_url(url).map_err(McpError::Failed)?;
    let site = discover(&url).await?;
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.map_err(|e| McpError::Failed(format!("Couldn't wait for the sign-in: {e}")))?;
    let redirect = format!("http://127.0.0.1:{}/callback", listener.local_addr().map_err(|e| McpError::Failed(e.to_string()))?.port());
    let mut reg = json!({"client_name": "Tensile Studio", "redirect_uris": [redirect], "grant_types": ["authorization_code", "refresh_token"], "response_types": ["code"],
                         "token_endpoint_auth_method": site.auth_method, "application_type": "native"});
    if let Some(sc) = &site.scope { reg["scope"] = json!(sc); }
    let r = http_client(&site.register)?.post(site.register.clone()).json(&reg).timeout(std::time::Duration::from_secs(20)).send().await
        .map_err(|_| McpError::Failed("The sign-in service didn't answer.".into()))?;
    let ok = r.status().is_success();
    let client: Value = serde_json::from_str(&read_text(r, 1_000_000).await).unwrap_or(Value::Null);
    let Some(client_id) = s(&client, "client_id").filter(|_| ok) else {
        return fail(format!("The service didn't accept Tensile as an app. {}", s(&client, "error_description").unwrap_or_default()).trim().to_string());
    };
    let (state, verifier) = (random(), random());
    let challenge = URL_SAFE_NO_PAD.encode(ring::digest::digest(&ring::digest::SHA256, verifier.as_bytes()));
    let mut page = site.authorize.clone();
    {
        let mut q = page.query_pairs_mut();
        q.append_pair("response_type", "code").append_pair("client_id", &client_id).append_pair("redirect_uri", &redirect).append_pair("state", &state)
            .append_pair("code_challenge", &challenge).append_pair("code_challenge_method", "S256").append_pair("resource", &site.resource);
        if let Some(sc) = &site.scope { q.append_pair("scope", sc); }
    }
    open(page.as_str());
    let code = tokio::time::timeout(std::time::Duration::from_secs(300), wait_for_code(listener, &state, &site.issuer)).await
        .unwrap_or_else(|_| fail("The sign-in wasn't finished within five minutes. Try again."))?;
    let t = Tokens { access: String::new(), refresh: None, expires: None, token_url: site.token.to_string(), client_id, client_secret: s(&client, "client_secret"),
                     basic: s(&client, "token_endpoint_auth_method").as_deref().unwrap_or(site.auth_method) == "client_secret_basic", resource: site.resource };
    grant(&t, &[("grant_type", "authorization_code"), ("code", &code), ("redirect_uri", &redirect), ("code_verifier", &verifier)]).await
}

pub async fn refresh(t: &Tokens) -> Result<Tokens, McpError> {
    let Some(r) = &t.refresh else { return Err(McpError::SignIn) };
    grant(t, &[("grant_type", "refresh_token"), ("refresh_token", r)]).await
}

async fn grant(t: &Tokens, fields: &[(&str, &str)]) -> Result<Tokens, McpError> {
    let url = check_url(&t.token_url).map_err(McpError::Failed)?;
    let mut form = reqwest::Url::parse("http://f/").unwrap();
    {
        let mut q = form.query_pairs_mut();
        for (k, v) in fields { q.append_pair(k, v); }
        q.append_pair("resource", &t.resource);
        if !t.basic { q.append_pair("client_id", &t.client_id); if let Some(sec) = &t.client_secret { q.append_pair("client_secret", sec); } }
    }
    let mut r = http_client(&url)?.post(url).header("Content-Type", "application/x-www-form-urlencoded").header("Accept", "application/json")
        .body(form.query().unwrap_or("").to_string()).timeout(std::time::Duration::from_secs(30));
    if t.basic { r = r.header("Authorization", format!("Basic {}", STANDARD.encode(format!("{}:{}", t.client_id, t.client_secret.as_deref().unwrap_or(""))))); }
    let r = r.send().await.map_err(|_| McpError::Failed("The sign-in service didn't answer.".into()))?;
    let (status, v) = (r.status().as_u16(), serde_json::from_str::<Value>(&read_text(r, 1_000_000).await).unwrap_or(Value::Null));
    let Some(access) = s(&v, "access_token").filter(|_| status < 300) else {
        // A refresh token that ran out or was taken back: only a new sign-in helps.
        if status < 500 && fields[0].1 == "refresh_token" { return Err(McpError::SignIn); }
        return fail(format!("The sign-in didn't go through. {}", s(&v, "error_description").or_else(|| s(&v, "error")).unwrap_or_default()).trim().to_string());
    };
    let expires = v.get("expires_in").and_then(|e| e.as_i64().or_else(|| e.as_str()?.parse().ok())).map(|e| chrono::Utc::now().timestamp() + e);
    Ok(Tokens { access, refresh: s(&v, "refresh_token").or_else(|| t.refresh.clone()), expires, ..t.clone() })
}

/// Serves the redirect page until the browser comes back with our `state`; anything else is turned away.
async fn wait_for_code(listener: tokio::net::TcpListener, state: &str, issuer: &str) -> Result<String, McpError> {
    loop {
        let Ok((mut sock, _)) = listener.accept().await else { continue };
        let mut buf = vec![0u8; 16_384];
        let mut n = 0;
        // One connection can't hold up the sign-in.
        let _ = tokio::time::timeout(std::time::Duration::from_secs(5), async {
            while n < buf.len() { match sock.read(&mut buf[n..]).await { Ok(k) if k > 0 => { n += k; if buf[..n].windows(4).any(|w| w == b"\r\n\r\n") { break; } } _ => break } }
        }).await;
        let head = String::from_utf8_lossy(&buf[..n]).to_string();
        let target = head.split_whitespace().nth(1).unwrap_or("").to_string();
        let q: std::collections::HashMap<String, String> = Url::parse(&format!("http://127.0.0.1{target}")).map(|u| if u.path() == "/callback" { u.query_pairs().into_owned().collect() } else { Default::default() }).unwrap_or_default();
        let ours = head.starts_with("GET ") && q.get("state").map(String::as_str) == Some(state) && q.get("iss").is_none_or(|i| i.trim_end_matches('/') == issuer.trim_end_matches('/'));
        let result = if !ours { None } else if let Some(c) = q.get("code") { Some(Ok(c.clone())) } else { Some(fail(match q.get("error").map(String::as_str) {
            Some("access_denied") => "You cancelled the sign-in.".to_string(), e => format!("The service refused the sign-in ({}).", e.unwrap_or("no reason given")) })) };
        let (status, title, line) = match &result {
            Some(Ok(_)) => ("200 OK", "You're signed in", "You can close this tab and go back to Tensile Studio."),
            Some(Err(_)) => ("200 OK", "Not signed in", "Go back to Tensile Studio to try again."),
            None => ("404 Not Found", "Nothing here", ""),
        };
        let body = format!("<!doctype html><meta charset=utf-8><title>{title}</title><body style=\"font:17px -apple-system,sans-serif;background:#11161a;color:#eef3f3;display:grid;place-content:center;min-height:90vh;margin:0\"><h1 style=\"font-size:28px;margin:0 0 8px\">{title}</h1><p style=\"margin:0\">{line}</p>");
        let _ = sock.write_all(format!("HTTP/1.1 {status}\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n{body}", body.len()).as_bytes()).await;
        let _ = sock.shutdown().await;
        if let Some(r) = result { return r; }
    }
}
