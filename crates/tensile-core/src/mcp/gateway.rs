//! The local MCP server one run's agent talks to: `Hub` over HTTP on 127.0.0.1, at a random port, for the run's token
//! only. It ends with the run. The agent never sees the connectors' own keys.
use super::Hub;
use serde_json::{json, Value};
use std::sync::Arc;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};

/// The variables an agent's process gets; its config names the token's variable, so the token is never an argument.
pub const URL_VAR: &str = "TENSILE_MCP_URL";
pub const TOKEN_VAR: &str = "TENSILE_MCP_TOKEN";
/// The server's name in every agent's config.
pub const NAME: &str = "connectors";
/// How long agents may wait for one tool call, in seconds: the user may be reading the permission card.
pub const WAIT: u32 = 1800;

pub struct Gateway { pub url: String, pub token: String, task: tokio::task::JoinHandle<()> }
impl Drop for Gateway { fn drop(&mut self) { self.task.abort(); } }

pub async fn start(hub: Arc<Hub>) -> std::io::Result<Gateway> {
    let listener = TcpListener::bind("127.0.0.1:0").await?;
    let url = format!("http://127.0.0.1:{}/mcp", listener.local_addr()?.port());
    let token = format!("{}{}", uuid::Uuid::new_v4().simple(), uuid::Uuid::new_v4().simple());
    let want = format!("Bearer {token}");
    let task = tokio::spawn(async move {
        // Dropped with this task, which ends the calls in flight.
        let mut open = tokio::task::JoinSet::new();
        loop {
            tokio::select! {
                c = listener.accept() => { if let Ok((sock, _)) = c { let (hub, want) = (hub.clone(), want.clone()); open.spawn(async move { let _ = serve(sock, hub, want).await; }); } }
                Some(_) = open.join_next() => {}
            }
        }
    });
    Ok(Gateway { url, token, task })
}

const HEAD_LIMIT: usize = 64 * 1024;
const BODY_LIMIT: usize = 16 * 1024 * 1024;

async fn reply(sock: &mut TcpStream, status: &str, body: &str) -> std::io::Result<()> {
    sock.write_all(format!("HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len()).as_bytes()).await?;
    sock.shutdown().await
}

/// One request per connection.
async fn serve(mut sock: TcpStream, hub: Arc<Hub>, want: String) -> std::io::Result<()> {
    let (mut buf, mut tmp) = (Vec::new(), [0u8; 16 * 1024]);
    let end = loop {
        if let Some(i) = buf.windows(4).position(|w| w == b"\r\n\r\n") { break i; }
        if buf.len() > HEAD_LIMIT { return reply(&mut sock, "431 Request Header Fields Too Large", "").await; }
        let n = sock.read(&mut tmp).await?;
        if n == 0 { return Ok(()); }
        buf.extend_from_slice(&tmp[..n]);
    };
    let head = String::from_utf8_lossy(&buf[..end]).to_string();
    let header = |name: &str| head.lines().skip(1).find_map(|l| l.split_once(':').filter(|(k, _)| k.eq_ignore_ascii_case(name)).map(|(_, v)| v.trim().to_string()));
    // The token decides; a web page has no business here even if it had one.
    let given = header("authorization").unwrap_or_default();
    let same = given.len() == want.len() && given.bytes().zip(want.bytes()).fold(0u8, |a, (x, y)| a | (x ^ y)) == 0;
    if !same || header("origin").is_some() { return reply(&mut sock, "401 Unauthorized", r#"{"error":"This server belongs to one Tensile run."}"#).await; }
    let mut first = head.lines().next().unwrap_or("").split(' ');
    let (method, path) = (first.next().unwrap_or(""), first.next().unwrap_or(""));
    if path != "/mcp" { return reply(&mut sock, "404 Not Found", "").await; }
    match method { "POST" => {} "DELETE" => return reply(&mut sock, "200 OK", "").await, _ => return reply(&mut sock, "405 Method Not Allowed", "").await }
    let mut body = buf.split_off(end + 4);
    if header("transfer-encoding").is_some_and(|v| v.to_lowercase().contains("chunked")) {
        loop {
            if let Some(b) = unchunk(&body) { body = b; break; }
            if body.len() > BODY_LIMIT { return reply(&mut sock, "413 Content Too Large", "").await; }
            let n = sock.read(&mut tmp).await?;
            if n == 0 { return Ok(()); }
            body.extend_from_slice(&tmp[..n]);
        }
    } else {
        let len = header("content-length").and_then(|v| v.parse::<usize>().ok()).unwrap_or(0);
        if len > BODY_LIMIT { return reply(&mut sock, "413 Content Too Large", "").await; }
        while body.len() < len { let n = sock.read(&mut tmp).await?; if n == 0 { return Ok(()); } body.extend_from_slice(&tmp[..n]); }
        body.truncate(len);
    }
    let Ok(msg) = serde_json::from_slice::<Value>(&body) else { return reply(&mut sock, "400 Bad Request", r#"{"jsonrpc":"2.0","id":null,"error":{"code":-32700,"message":"Not JSON"}}"#).await };
    if msg.get("id").is_none_or(|i| i.is_null()) { return reply(&mut sock, "202 Accepted", "").await; }
    if msg.get("method").and_then(|m| m.as_str()) != Some("tools/call") { return reply(&mut sock, "200 OK", &answer(&hub, &msg).await.to_string()).await; }
    // A tool call can wait on the user: stream, with a comment every few seconds so no client gives up on silence.
    sock.write_all(b"HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n: working\n\n").await?;
    let result = answer(&hub, &msg);
    tokio::pin!(result);
    loop {
        tokio::select! {
            r = &mut result => { sock.write_all(format!("event: message\ndata: {r}\n\n").as_bytes()).await?; return sock.shutdown().await; }
            _ = tokio::time::sleep(std::time::Duration::from_secs(10)) => sock.write_all(b": working\n\n").await?,
        }
    }
}

/// The whole body once its last chunk is in.
fn unchunk(b: &[u8]) -> Option<Vec<u8>> {
    let (mut out, mut i) = (vec![], 0);
    loop {
        let e = i + b.get(i..)?.windows(2).position(|w| w == b"\r\n")?;
        let n = usize::from_str_radix(std::str::from_utf8(&b[i..e]).ok()?.split(';').next()?.trim(), 16).ok()?;
        if n == 0 { return Some(out); }
        let end = (e + 2).checked_add(n)?;
        out.extend_from_slice(b.get(e + 2..end)?);
        i = end + 2;
    }
}

async fn answer(hub: &Hub, msg: &Value) -> Value {
    let p = msg.get("params").cloned().unwrap_or(Value::Null);
    let result = match msg.get("method").and_then(|m| m.as_str()).unwrap_or("") {
        "initialize" => json!({"protocolVersion": p.get("protocolVersion").and_then(|v| v.as_str()).unwrap_or(super::client::PROTOCOL), "capabilities": {"tools": {}},
                               "serverInfo": {"name": "Tensile connectors", "version": env!("CARGO_PKG_VERSION")}}),
        "ping" => json!({}),
        "tools/list" => hub.list(),
        "tools/call" => {
            let args = p.get("arguments").filter(|a| a.is_object()).cloned().unwrap_or_else(|| json!({}));
            match hub.call(p.get("name").and_then(|n| n.as_str()).unwrap_or(""), args).await {
                Ok(r) => r,
                // A refusal or a failure is something the agent reads, not a protocol error.
                Err(e) => json!({"content": [{"type": "text", "text": e}], "isError": true}),
            }
        }
        m => return json!({"jsonrpc": "2.0", "id": msg["id"], "error": {"code": -32601, "message": format!("Unknown method {m}")}}),
    };
    json!({"jsonrpc": "2.0", "id": msg["id"], "result": result})
}
