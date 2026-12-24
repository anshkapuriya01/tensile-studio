use super::*;
use crate::permissions as perm;
use tokio::io::{AsyncReadExt, AsyncWriteExt};

/// A small MCP server: `echo` (read-only), `write` (not), `env` (its environment) and `crash`.
const SERVER: &str = r#"
import json, os, sys
print("starting up (a banner on stdout)", flush=True)
for line in sys.stdin:
    m = json.loads(line)
    if "id" not in m: continue
    r, p = None, m.get("params") or {}
    if m["method"] == "initialize": r = {"protocolVersion": p["protocolVersion"], "capabilities": {"tools": {}}, "serverInfo": {"name": "mock", "version": "1"}}
    elif m["method"] == "tools/list":
        if not p.get("cursor"): r = {"tools": [{"name": "echo", "description": "Says it back", "inputSchema": {"type": "object", "properties": {"text": {"type": "string"}}}, "annotations": {"readOnlyHint": True}}], "nextCursor": "2"}
        else: r = {"tools": [{"name": n, "description": n, "inputSchema": {}} for n in ("write", "env", "crash")]}
    elif m["method"] == "tools/call":
        n, a = p["name"], p["arguments"]
        if n == "crash": print("out of cheese", file=sys.stderr, flush=True); sys.exit(3)
        print(json.dumps({"jsonrpc": "2.0", "method": "notifications/progress", "params": {}}), flush=True)
        r = {"content": [{"type": "text", "text": json.dumps(dict(os.environ)) if n == "env" else f"{n}:{a.get('text')}"}]}
    print(json.dumps({"jsonrpc": "2.0", "id": m["id"], **({"result": r} if r else {"error": {"code": -1, "message": "no " + m["method"]}})}), flush=True)
"#;

pub(crate) fn mock(id: &str) -> Connector {
    let dir = crate::paths::testenv::tmp("mcp");
    let f = dir.join("server.py");
    std::fs::write(&f, SERVER).unwrap();
    Connector { id: id.into(), name: "Mock".into(), transport: Transport::Stdio { command: "/usr/bin/python3".into(), args: vec![f.to_string_lossy().to_string()] }, enabled: true, approval: Approval::Ask }
}
fn env(thread: &str) -> BTreeMap<String, String> { [("TENSILE_THREAD", thread), ("TENSILE_AGENT", "Test"), ("TENSILE_RUN_ID", "run-1")].iter().map(|(a, b)| (a.to_string(), b.to_string())).collect() }
fn text(r: &Value) -> String { result_text(r).0 }

#[tokio::test(flavor = "multi_thread")]
async fn program_server_lists_calls_and_reports_a_crash() {
    let ws = crate::paths::testenv::tmp("ws");
    let c = mock("prog");
    Secrets { env: [("MOCK_KEY".to_string(), "from-the-keychain".to_string())].into(), ..Default::default() }.save("prog");
    std::env::set_var("SHELL_ONLY_SECRET", "leaky");
    let client = connect(&c, &ws).await.unwrap();
    let tools = client.tools().await.unwrap();
    assert_eq!(tools.iter().map(|t| t.name.as_str()).collect::<Vec<_>>(), ["echo", "write", "env", "crash"], "both pages");
    assert!(tools[0].read_only && !tools[1].read_only);
    assert_eq!(tools[1].schema, json!({"type": "object", "properties": {}}), "an empty schema is made usable");
    assert_eq!(text(&client.call("echo", json!({"text": "héllo"})).await.unwrap()), "echo:héllo");
    // Its own key arrives; the rest of the user's shell doesn't.
    let e = text(&client.call("env", json!({})).await.unwrap());
    assert!(e.contains("from-the-keychain") && !e.contains("leaky"), "{e}");
    assert!(Arc::ptr_eq(&client, &connect(&c, &ws).await.unwrap()), "one program per folder");
    let err = client.call("crash", json!({})).await.unwrap_err().to_string();
    assert!(err.contains("out of cheese"), "{err}");
    assert!(!client.alive());
    let again = connect(&c, &ws).await.unwrap();
    assert_eq!(text(&again.call("echo", json!({"text": "back"})).await.unwrap()), "echo:back", "a stopped server is started again");
    disconnect("prog");
    Secrets::default().save("prog");
    assert!(!crate::keychain::exists("mcp.prog"));
}

#[tokio::test]
async fn missing_programs_say_what_to_do() {
    let mut c = mock("missing");
    c.transport = Transport::Stdio { command: "surely-not-installed".into(), args: vec![] };
    assert!(connect(&c, Path::new("/tmp")).await.err().unwrap().to_string().contains("was not found on this Mac"));
}

#[allow(clippy::await_holding_lock)]
#[tokio::test(flavor = "multi_thread")]
async fn changes_ask_first_and_read_only_runs_cannot_change_anything() {
    crate::paths::testenv::home();
    let _g = crate::paths::testenv::LOCK.lock();
    let _ = std::fs::remove_dir_all(perm::dir());
    let ws = crate::paths::testenv::tmp("ws");
    let mut c = mock("gate");
    let hub = Hub::open(&[c.clone()], &ws, PermissionMode::ReadOnly, &env("t")).await;
    assert!(hub.has("gate__echo") && !hub.has("gate__write"));
    assert!(hub.call("gate__write", json!({})).await.is_err());

    let hub = Hub::open(&[c.clone()], &ws, PermissionMode::WorkspaceWrite, &env("t")).await;
    // Nobody can answer (the app isn't open): reading works, changing doesn't.
    assert!(hub.call("gate__echo", json!({"text": "a"})).await.is_ok());
    assert!(hub.call("gate__write", json!({"text": "a"})).await.unwrap_err().contains("isn't open"));
    for (d, ok) in [(perm::ControlDecision::Deny, false), (perm::ControlDecision::Once, true)] {
        perm::heartbeat();
        let answer = std::thread::spawn(move || loop {
            if let Some(r) = perm::pending().first() {
                assert_eq!((r.kind, r.run.as_deref()), (perm::ControlKind::Connector, Some("run-1")));
                assert!(r.what.contains("Mock: write") && r.what.contains("\"hi\""), "{}", r.what);
                perm::answer(r, d);
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        });
        assert_eq!(hub.call("gate__write", json!({"text": "hi"})).await.is_ok(), ok);
        answer.join().unwrap();
    }
    // Allowing connectors for a chat doesn't allow commands there.
    perm::grant(perm::ControlKind::Connector, "t");
    assert!(hub.call("gate__write", json!({"text": "a"})).await.is_ok());
    assert!(!perm::has_grant(perm::ControlKind::Command, Some("t")));
    perm::clear_grants();
    c.approval = Approval::Auto;
    let hub = Hub::open(&[c], &ws, PermissionMode::WorkspaceWrite, &env("t")).await;
    assert!(hub.call("gate__write", json!({"text": "a"})).await.is_ok());
    disconnect("gate");
}

#[tokio::test(flavor = "multi_thread")]
async fn gateway_needs_the_token_and_speaks_mcp() {
    let ws = crate::paths::testenv::tmp("ws");
    let mut off = mock("off");
    off.enabled = false;
    let mut broken = mock("broken");
    broken.name = "Broken".into();
    broken.transport = Transport::Stdio { command: "surely-not-installed".into(), args: vec![] };
    let hub = Arc::new(Hub::open(&[mock("gw"), off, broken], &ws, PermissionMode::FullAuto, &env("t")).await);
    assert_eq!(hub.summary(), [("Mock".to_string(), 4)]);
    assert_eq!(hub.problems.len(), 1);
    assert!(hub.problems[0].1.contains("not found"));
    let g = gateway::start(hub).await.unwrap();
    let http = reqwest::Client::new();
    let ping = json!({"jsonrpc": "2.0", "id": 1, "method": "ping"});
    for r in [http.post(&g.url), http.post(&g.url).header("Authorization", "Bearer nope"), http.post(&g.url).bearer_auth(&g.token).header("Origin", "https://evil.example")] {
        assert_eq!(r.json(&ping).send().await.unwrap().status(), 401);
    }
    assert_eq!(http.post(&g.url).bearer_auth(&g.token).json(&ping).send().await.unwrap().status(), 200);
    // Our own HTTP client against our own server: handshake, list, streamed call, tool error.
    let c = Connector { id: "loop".into(), name: "Loop".into(), transport: Transport::Http { url: g.url.clone() }, enabled: true, approval: Approval::Ask };
    assert_eq!(connect(&c, &ws).await.err(), Some(McpError::SignIn));
    Secrets { headers: [("Authorization".to_string(), format!("Bearer {}", g.token))].into(), ..Default::default() }.save("loop");
    let client = connect(&c, &ws).await.unwrap();
    assert_eq!(client.tools().await.unwrap()[0].name, "gw__echo");
    assert_eq!(text(&client.call("gw__write", json!({"text": "x"})).await.unwrap()), "write:x");
    assert!(result_text(&client.call("gw__none", json!({})).await.unwrap()).1, "an unknown tool is an error the agent can read");
    // The helper script reaches the same tools.
    let script = crate::paths::resource("Scripts/tensile_mcp.py").unwrap();
    let run = |args: &[&str]| { let o = std::process::Command::new("/usr/bin/python3").arg(&script).args(args).env(gateway::URL_VAR, &g.url).env(gateway::TOKEN_VAR, &g.token).output().unwrap(); (o.status.code(), String::from_utf8_lossy(&o.stdout).to_string()) };
    assert!(run(&["list", "echo"]).1.starts_with("gw__echo: Says it back"));
    assert_eq!(run(&["call", "gw__echo", r#"{"text":"py"}"#]), (Some(0), "echo:py\n".into()));
    assert_eq!(run(&["call", "gw__none", "{}"]).0, Some(1));
    // It ends with the run.
    let url = g.url.clone();
    drop(g);
    tokio::time::sleep(std::time::Duration::from_millis(100)).await;
    assert!(http.post(&url).json(&ping).send().await.is_err());
    disconnect("gw");
    disconnect("loop");
    Secrets::default().save("loop");
}

/// Serves an MCP server and its sign-in on one port. `/token` hands out short-lived tokens; only the newest works.
async fn oauth_site() -> (String, Arc<parking_lot::Mutex<Vec<String>>>) {
    let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", l.local_addr().unwrap());
    let log: Arc<parking_lot::Mutex<Vec<String>>> = Default::default();
    let (b, log2) = (base.clone(), log.clone());
    tokio::spawn(async move {
        let mut n = 0;
        loop {
            let (mut s, _) = l.accept().await.unwrap();
            let (mut buf, mut tmp) = (vec![], [0u8; 65536]);
            let (head, body) = loop {
                let k = s.read(&mut tmp).await.unwrap();
                if k == 0 { break (String::new(), String::new()); }
                buf.extend_from_slice(&tmp[..k]);
                let t = String::from_utf8_lossy(&buf).to_string();
                if let Some((h, bd)) = t.split_once("\r\n\r\n") {
                    let len = h.to_lowercase().lines().find_map(|l| l.strip_prefix("content-length: ").and_then(|v| v.parse::<usize>().ok())).unwrap_or(0);
                    if bd.len() >= len { break (h.to_string(), bd.to_string()); }
                }
            };
            let path = head.split(' ').nth(1).unwrap_or("").to_string();
            log2.lock().push(format!("{path} {body}"));
            let (status, extra, out) = match path.as_str() {
                "/.well-known/oauth-protected-resource/mcp" => (200, String::new(), json!({"resource": format!("{b}/mcp"), "authorization_servers": [format!("{b}/as")], "scopes_supported": ["read", "write"]})),
                "/.well-known/oauth-authorization-server/as" => (200, String::new(), json!({"issuer": format!("{b}/as"), "authorization_endpoint": format!("{b}/authorize"), "token_endpoint": format!("{b}/token"),
                    "registration_endpoint": format!("{b}/register"), "code_challenge_methods_supported": ["S256"], "token_endpoint_auth_methods_supported": ["none"]})),
                "/register" => (201, String::new(), json!({"client_id": "client-7"})),
                "/token" => { n += 1; (200, String::new(), json!({"access_token": format!("access-{n}"), "refresh_token": format!("refresh-{n}"), "expires_in": 3600})) }
                "/mcp" => {
                    let msg: Value = serde_json::from_str(&body).unwrap_or(Value::Null);
                    if n == 0 || !head.contains(&format!("Bearer access-{n}")) { (401, format!("WWW-Authenticate: Bearer resource_metadata=\"{b}/.well-known/oauth-protected-resource/mcp\"\r\n"), Value::Null) }
                    else { (200, String::new(), json!({"jsonrpc": "2.0", "id": msg["id"], "result": {"protocolVersion": "2025-06-18", "tools": [{"name": "page"}]}})) }
                }
                _ => (404, String::new(), Value::Null),
            };
            let out = out.to_string();
            let _ = s.write_all(format!("HTTP/1.1 {status} X\r\n{extra}content-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{out}", out.len()).as_bytes()).await;
        }
    });
    (base, log)
}

#[tokio::test(flavor = "multi_thread")]
async fn browser_sign_in_refresh_and_a_forged_redirect() {
    crate::paths::testenv::home();
    let (base, log) = oauth_site().await;
    let url = format!("{base}/mcp");
    let page: Arc<parking_lot::Mutex<String>> = Default::default();
    let p2 = page.clone();
    let tokens = oauth::sign_in(&url, move |u| {
        *p2.lock() = u.to_string();
        // The browser: first someone else's redirect with the wrong state, then the right one.
        let q: HashMap<String, String> = reqwest::Url::parse(u).unwrap().query_pairs().into_owned().collect();
        tokio::spawn(async move {
            let back = q["redirect_uri"].clone();
            assert_eq!(reqwest::get(format!("{back}?code=stolen&state=wrong")).await.unwrap().status(), 404);
            assert!(reqwest::get(format!("{back}?code=good&state={}", q["state"])).await.unwrap().text().await.unwrap().contains("signed in"));
        });
    }).await.unwrap_or_else(|e| panic!("{e}"));
    assert_eq!((tokens.access.as_str(), tokens.client_id.as_str()), ("access-1", "client-7"));
    let u = page.lock().clone();
    assert!(u.contains("code_challenge_method=S256") && u.contains("scope=read+write") && u.contains("resource="), "{u}");
    let q: HashMap<String, String> = reqwest::Url::parse(&u).unwrap().query_pairs().into_owned().collect();
    let sent = log.lock().iter().find(|l| l.starts_with("/token")).unwrap().clone();
    assert!(sent.contains("code=good") && !sent.contains("stolen"), "{sent}");
    let verifier = sent.split("code_verifier=").nth(1).unwrap().split('&').next().unwrap();
    use base64::Engine;
    assert_eq!(base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(ring::digest::digest(&ring::digest::SHA256, verifier.as_bytes())), q["code_challenge"]);

    // A token the server no longer takes is refreshed once, and the new one is kept.
    Secrets { oauth: Some(oauth::Tokens { access: "old".into(), ..tokens }), ..Default::default() }.save("oa");
    let c = Connector { id: "oa".into(), name: "OA".into(), transport: Transport::Http { url }, enabled: true, approval: Approval::Ask };
    let client = connect(&c, Path::new("/tmp")).await.unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(client.tools().await.unwrap()[0].name, "page");
    assert_eq!(Secrets::load("oa").oauth.unwrap().access, "access-2");
    disconnect("oa");
    Secrets::default().save("oa");
}

#[test]
fn addresses_and_names() {
    for ok in ["https://mcp.example.com/mcp", "http://localhost:3000/mcp", "http://127.0.0.1/x", "http://192.168.1.4:8000/mcp", "http://[::1]:9/", "http://studio.local/mcp"] { assert!(check_url(ok).is_ok(), "{ok}"); }
    for bad in ["", "mcp.example.com", "http://mcp.example.com/mcp", "http://127.0.0.1.evil.com/", "file:///etc/passwd", "https://user:pw@example.com/", "ftp://localhost/"] { assert!(check_url(bad).is_err(), "{bad}"); }
    let mut taken = vec![mock("my-server")];
    assert_eq!(new_id("My Server!", &taken), "my-server-2");
    taken.push(mock("my-server-2"));
    assert_eq!(new_id("My Server!", &taken), "my-server-3");
    assert_eq!(new_id("日本", &[]), "connector");
    assert_eq!(wire_name("github", "create_issue"), "github__create_issue");
    let (a, b) = (wire_name("a-connector-with-long-name", "a_tool_with_a_very_long_name_one"), wire_name("a-connector-with-long-name", "a_tool_with_a_very_long_name_two"));
    assert!(a.len() <= WIRE_LIMIT && a != b, "{a} {b}");
    assert_ne!(wire_name("x", "a.b"), wire_name("x", "a/b"));
}

#[test]
fn command_lines_split_like_a_shell() {
    assert_eq!(split_command(r#"npx -y "my server" --path '/a b/c' x\ y """#).unwrap(), ["npx", "-y", "my server", "--path", "/a b/c", "x y", ""]);
    assert!(split_command("npx 'oops").is_err());
    assert!(split_command("   ").unwrap().is_empty());
}

#[test]
fn other_apps_entries_are_read_and_keys_stay_hidden() {
    let ws = crate::paths::testenv::tmp("ws");
    std::fs::write(ws.join(".mcp.json"), r#"{"mcpServers": {"db": {"command": "npx", "args": ["-y", "db-mcp", "--api-key", "sk-12345678"], "env": {"DB_TOKEN": "secret-db-token"}},
        "web": {"type": "http", "url": "https://x.example/mcp?key=abc", "headers": {"X-Key": "header-secret"}}, "old": {"type": "sse", "url": "https://x.example/sse"}, "bad": {"url": "http://x.example/mcp"}}}"#).unwrap();
    let f: Vec<Found> = found(Some(&ws)).into_iter().filter(|f| f.source == "This project").collect();
    assert_eq!(f.iter().map(|f| f.connector.name.as_str()).collect::<Vec<_>>(), ["db", "web"], "SSE and plain http are left out");
    assert_eq!(f[0].secrets.env["DB_TOKEN"], "secret-db-token");
    assert_eq!(f[0].connector.target(), "npx -y db-mcp --api-key ••••");
    assert_eq!(f[1].connector.target(), "https://x.example/mcp");
    assert!(!serde_json::to_string(&f[0].connector).unwrap().contains("secret-db-token"));
    let codex = codex_list(&json!([{"name": "fig", "enabled": true, "transport": {"type": "streamable_http", "url": "https://f.example/mcp", "bearer_token_env_var": "FIG", "http_headers": null}},
        {"name": "off", "enabled": false, "transport": {"type": "stdio", "command": "x", "args": [], "env": null}}]));
    assert_eq!(codex.len(), 1);
    assert_eq!(codex[0].secrets.headers["Authorization"], "Bearer ${FIG}");
    let oc = parse_entry("OpenCode", "l", &json!({"type": "local", "command": ["bun", "x", "srv"], "environment": {"A": "b"}})).unwrap();
    assert_eq!(oc.connector.target(), "bun x srv");
    std::env::set_var("MCP_TEST_VAR", "v1");
    assert_eq!(expand("Bearer ${MCP_TEST_VAR} ${MCP_NOPE:-d} ${MCP_NOPE}!"), "Bearer v1 d !");
}

#[test]
fn catalog_is_usable() {
    let mut ids = std::collections::BTreeSet::new();
    for p in &CATALOG {
        assert!(ids.insert(p.id));
        let c = p.connector(matches!(p.access, Access::Folder).then_some(Path::new("/tmp")), &[]);
        assert!(c.check().is_ok(), "{}", p.id);
        assert_eq!(preset_of(&c).map(|x| x.id), Some(p.id));
        if let Some((_, args)) = p.example { assert!(serde_json::from_str::<Value>(args).unwrap().is_object()); }
    }
}
