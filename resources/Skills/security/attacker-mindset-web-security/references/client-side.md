# Client-side classes: XSS, CSRF, Clickjacking, CORS, Open Redirect, Prototype Pollution

---

## Cross-site scripting — XSS (CWE-79, A05:2025)

- **Reflected:** input echoed in the response (`/search?q=<script>`).
- **Stored:** input saved and shown to others (comments, profile names, markdown).
- **DOM:** client JS moves a source (`location.hash`, `postMessage`, `URLSearchParams`) into a sink (`innerHTML`, `document.write`, `eval`, `href`).

**Attacker test:** a unique canary like `xss"'><svg onload=alert(1)>` in every
field; check where it lands unescaped. Try `javascript:alert(1)` in URL fields
(link `href`), and markdown `[x](javascript:alert(1))`.

```tsx
// VULNERABLE (React)
<div dangerouslySetInnerHTML={{ __html: comment.body }} />
<a href={user.website}>site</a>                     // javascript: URLs execute
el.innerHTML = `Hello ${new URLSearchParams(location.search).get("name")}`;
// FIXED
<div>{comment.body}</div>                            // React escapes text
<div dangerouslySetInnerHTML={{ __html: DOMPurify.sanitize(markdownToHtml(comment.body)) }} />
<a href={/^https?:\/\//i.test(user.website) ? user.website : "#"}>site</a>
el.textContent = `Hello ${name}`;
```

```python
# VULNERABLE (Flask / Django)
return f"<p>Results for {q}</p>"
{{ comment|safe }}   /   mark_safe(user_input)
# FIXED
return render_template("results.html", q=q)          # Jinja2 autoescape on for .html
{{ comment }}                                        # Django autoescapes
clean = bleach.clean(html, tags={"b","i","a","p"}, protocols={"http","https"})  # or nh3
```

Defence in depth: a CSP without `unsafe-inline`, e.g.
`Content-Security-Policy: default-src 'self'; script-src 'self' 'nonce-<random>'; object-src 'none'; base-uri 'none'; frame-ancestors 'none'`.
Session cookies `HttpOnly` so XSS can't read them.

**Verify:** test that stored `<img src=x onerror=alert(1)>` is rendered as text
(response contains `&lt;img`), and the CSP header is present.

## CSRF (CWE-352)

**Attacker test:** does a state-changing request succeed with only the cookie?
Create an HTML page on another origin that auto-submits a form to the local app
while logged in. Check for `SameSite`, CSRF tokens, Origin checks; check GET
endpoints that change state.

```ts
// VULNERABLE: cookie session, no token, SameSite=None, state change on GET
app.get("/account/delete", requireLogin, deleteAccount);
// FIXED
app.use(session({ cookie: { httpOnly: true, secure: true, sameSite: "lax" } }));
app.post("/account/delete", requireLogin, verifyCsrfToken, deleteAccount);
// Or check the Origin header against an allow-list for every non-GET request.
```

```python
# Django: keep CsrfViewMiddleware; never @csrf_exempt on cookie-authed views
# Flask: flask_wtf.csrf.CSRFProtect(app)
SESSION_COOKIE_SAMESITE = "Lax"; SESSION_COOKIE_SECURE = True
```

APIs authenticated only by `Authorization: Bearer` headers (not cookies) are not
CSRF-able, but a token kept in `localStorage` is readable by any XSS — so either
choice still needs the XSS defences above.

**Verify:** test a POST without the token / with `Origin: https://evil.example` → 403.

## Clickjacking (CWE-1021)

**Attacker test:** `<iframe src="http://localhost:3000/settings">` in a local HTML
file — if it renders, the page can be framed and users tricked into clicking.

```ts
// FIXED (Express)
app.use(helmet({ frameguard: { action: "deny" } }));   // X-Frame-Options: DENY
res.setHeader("Content-Security-Policy", "frame-ancestors 'none'");
```

```python
# Django: XFrameOptionsMiddleware (default DENY); Flask: response.headers["X-Frame-Options"] = "DENY"
```

**Verify:** `curl -sI http://localhost:3000/ | grep -iE "x-frame-options|frame-ancestors"` or `scripts/check_headers.py`.

## CORS misconfiguration (CWE-942, A01/A02)

**Attacker test:** `curl -si -H "Origin: https://evil.example" http://localhost:3000/api/me`
→ dangerous if the response has `Access-Control-Allow-Origin: https://evil.example`
(reflected) together with `Access-Control-Allow-Credentials: true`. Also test
`Origin: null` and suffix tricks like `https://yourapp.com.evil.example`.

```ts
// VULNERABLE
app.use(cors({ origin: true, credentials: true }));     // reflects any origin
app.use(cors({ origin: "*" }));                          // fine only for truly public, unauthenticated data
// FIXED
const allow = new Set(["https://app.example.com"]);
app.use(cors({ origin: (o, cb) => cb(null, !o || allow.has(o)), credentials: true }));
```

```python
# VULNERABLE (FastAPI)
app.add_middleware(CORSMiddleware, allow_origins=["*"], allow_credentials=True)
# FIXED
app.add_middleware(CORSMiddleware, allow_origins=["https://app.example.com"], allow_credentials=True)
```

CORS is not authentication: a server-to-server attacker ignores it. **Verify:**
test that `Origin: https://evil.example` gets no ACAO header.

## Open redirect (CWE-601)

**Attacker test:** `?next=https://evil.example`, `?next=//evil.example`,
`?next=/\evil.example`, `?next=https:evil.example`. Used for phishing and OAuth token theft.

```ts
// VULNERABLE
res.redirect(req.query.next as string);
// FIXED: only same-site relative paths
const next = String(req.query.next || "/");
const safe = next.startsWith("/") && !next.startsWith("//") && !next.startsWith("/\\") ? next : "/";
res.redirect(safe);
```

```python
# FIXED (Django)
from django.utils.http import url_has_allowed_host_and_scheme
nxt = request.GET.get("next", "/")
if not url_has_allowed_host_and_scheme(nxt, allowed_hosts={request.get_host()}, require_https=True):
    nxt = "/"
```

**Verify:** parametrised test over the payloads above → all redirect to `/`.

## Prototype pollution (CWE-1321)

**Attacker test:** JSON body `{"__proto__":{"isAdmin":true}}` or query
`?__proto__[isAdmin]=true` / `constructor[prototype][isAdmin]=true`, then see if
`{}.isAdmin` is truthy elsewhere (privilege checks, template options → RCE gadgets).

```ts
// VULNERABLE: naive deep merge
function merge(t: any, s: any) { for (const k in s) { if (typeof s[k] === "object") merge(t[k] ??= {}, s[k]); else t[k] = s[k]; } return t; }
// FIXED
const BAD = new Set(["__proto__", "constructor", "prototype"]);
function merge(t: any, s: any) { for (const k of Object.keys(s)) { if (BAD.has(k)) continue; /* ... */ } return t; }
// Also: Object.create(null) for maps, `new Map()`, schema validation (zod .strict()), node --disable-proto=delete
```

Python's equivalent risk is class pollution via recursive `setattr` merges — use
explicit fields (pydantic models) instead of generic attribute merges.

**Verify:** test merge of `JSON.parse('{"__proto__":{"polluted":1}}')` then assert `({} as any).polluted === undefined`.
