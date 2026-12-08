# Authentication & Access Control

Broken access control is A01 in OWASP 2021 and 2025, and BOLA is API1:2023.
Check this class first.

---

## IDOR / BOLA (CWE-639) and broken function-level authorization (CWE-285)

**Attacker test:** log in as user A, capture a request with an object ID
(`/api/orders/1042`, `{"projectId":"..."}`), replay it with user B's session or
change the ID. Try UUIDs leaked elsewhere (URLs, emails, list endpoints). For
function level: call `/api/admin/*`, `DELETE` verbs, or GraphQL mutations as a
normal user. Two test accounts are the whole toolkit.

```ts
// VULNERABLE: authenticated but no ownership check
export async function GET(req: Request, { params }: { params: { id: string } }) {
  const session = await auth();
  if (!session) return new Response(null, { status: 401 });
  return Response.json(await db.invoice.findUnique({ where: { id: params.id } }));
}
// FIXED: scope the query by owner (404, not 403, avoids confirming existence)
  const inv = await db.invoice.findFirst({ where: { id: params.id, ownerId: session.user.id } });
  if (!inv) return new Response(null, { status: 404 });
  return Response.json(inv);
// Function level:
  if (session.user.role !== "admin") return new Response(null, { status: 403 });
```

```python
# VULNERABLE (Django)
def invoice(request, pk):
    return JsonResponse(model_to_dict(Invoice.objects.get(pk=pk)))
# FIXED
@login_required
def invoice(request, pk):
    inv = get_object_or_404(Invoice, pk=pk, owner=request.user)
    return JsonResponse(InvoiceSerializer(inv).data)
```

Put the ownership rule in one data-access layer so new routes inherit it; with
Supabase/Postgres, enforce with Row Level Security policies (`using (auth.uid() = owner_id)`).

**Verify:** two-user test — B reading/updating/deleting A's object gets 404/403
for every verb; non-admin hitting admin routes gets 403.

## Mass assignment (CWE-915, API3:2023)

**Attacker test:** add fields to update requests: `{"name":"x","role":"admin","isVerified":true,"credits":99999,"ownerId":"<other>"}`.

```ts
// VULNERABLE
await db.user.update({ where: { id: me }, data: req.body });
// FIXED: allow-list
const Input = z.object({ name: z.string().max(80), bio: z.string().max(500) }).strict();
await db.user.update({ where: { id: me }, data: Input.parse(req.body) });
```

```python
# VULNERABLE
for k, v in request.json.items(): setattr(user, k, v)
# FIXED (DRF): fields = ["name", "bio"]; read_only_fields = ["role", "is_staff"]
class Update(BaseModel):
    model_config = ConfigDict(extra="forbid")
    name: str; bio: str
```

**Verify:** test PATCH with `role: "admin"` → 400 or role unchanged.

## Broken authentication (A07:2025, API2:2023)

Checklist an attacker runs: user enumeration through login/reset messages or
timing; no lockout/rate limit; weak password rules; password reset tokens that
are guessable, long-lived, or reusable; reset link host built from the `Host`
header (host header poisoning); missing MFA on admin; session not invalidated on
logout/password change; passwords hashed with MD5/SHA1/unsalted.

```ts
// VULNERABLE
const hash = crypto.createHash("md5").update(pw).digest("hex");
if (!user) return res.status(404).json({ error: "No such user" });   // enumeration
const link = `https://${req.headers.host}/reset?t=${token}`;          // host header poisoning
// FIXED
const hash = await argon2.hash(pw);                                    // or bcrypt cost >= 12
if (!user || !(await argon2.verify(user.hash, pw))) return res.status(401).json({ error: "Invalid email or password" });
const link = `${process.env.APP_URL}/reset?t=${crypto.randomBytes(32).toString("hex")}`;  // single-use, 15-60 min expiry, store a hash
```

```python
# FIXED
from argon2 import PasswordHasher; ph = PasswordHasher(); ph.verify(user.hash, pw)
token = secrets.token_urlsafe(32)   # store sha256(token), expire, single-use
```

**Verify:** tests for identical error for unknown user vs wrong password; reset
token rejected after first use and after expiry; old session invalid after password change.

## JWT flaws (RFC 7519; best practices RFC 8725)

**Attacker tests:**
- `alg: none` — strip the signature, set header `{"alg":"none"}`; accepted = critical.
- **Algorithm confusion** — server expects RS256; attacker signs HS256 using the *public key* as the HMAC secret.
- **Weak secret** — offline brute force of HS256 secrets (`hashcat -m 16500` against a token from the user's own app) — `secret`, `changeme`, the app name.
- **`kid` injection** — `kid` used as a file path (`../../../../dev/null` → empty key) or in SQL to fetch the key.
- **`jku`/`x5u`** pointing at attacker-hosted keys; no `exp` check; decoding with `jwt.decode()` without verification.

```ts
// VULNERABLE
const payload = jwt.decode(token);                         // no verification at all
jwt.verify(token, key);                                    // older libs: algorithm taken from the token
const key = fs.readFileSync(`keys/${header.kid}`);         // kid path traversal
// FIXED
const payload = jwt.verify(token, process.env.JWT_SECRET!, { algorithms: ["HS256"], issuer: "app", audience: "app-web" });
const key = KEYS.get(header.kid); if (!key) throw new Error("unknown kid");   // kid is an allow-list lookup
// HS256 secret: >= 32 random bytes (openssl rand -base64 48), from env, never in code
```

```python
# VULNERABLE
jwt.decode(token, options={"verify_signature": False})
jwt.decode(token, key, algorithms=["HS256", "RS256", "none"])
# FIXED (PyJWT)
jwt.decode(token, PUBLIC_KEY, algorithms=["RS256"], audience="app-web", issuer="app",
           options={"require": ["exp", "iat", "sub"]})
```

**Verify:** tests that a token with `alg:none`, a token re-signed with HS256 using
the public key, an expired token, and a token with tampered payload are all 401.

## Session fixation (CWE-384)

**Attacker test:** note the session ID before login; log in; if the ID is
unchanged, an attacker who planted that ID (via a URL parameter or a subdomain
cookie) now owns the logged-in session.

```ts
// FIXED (express-session)
req.session.regenerate(err => { if (err) return next(err); req.session.userId = user.id; res.redirect("/"); });
// Cookies: httpOnly, secure, sameSite: "lax"; never accept session IDs from the URL
```

```python
# Django rotates on auth.login() automatically. Flask-Login: session.clear() before login_user(); set
SESSION_COOKIE_HTTPONLY = True; SESSION_COOKIE_SECURE = True
```

**Verify:** test that the session cookie value differs before/after login and that logout invalidates it server-side.

## Brute force, credential stuffing, missing rate limiting (CWE-307, API4/API6)

**Attacker test:** credential stuffing replays breached email/password pairs;
check whether 50 rapid failed logins (against the local instance) are throttled,
whether limits are per-IP only (bypassed by rotating IPs or spoofing
`X-Forwarded-For`), and whether OTP/reset/coupon/LLM endpoints are limited.

```ts
// FIXED (express-rate-limit) — key on account AND IP; trust proxy set correctly
app.set("trust proxy", 1);
app.use("/auth/login", rateLimit({ windowMs: 15 * 60_000, limit: 10, standardHeaders: true }));
// Per-account failure counter with exponential backoff; MFA; check passwords against known-breached lists (k-anonymity HIBP API)
```

```python
# FIXED (Flask-Limiter / django-ratelimit / slowapi for FastAPI)
@limiter.limit("10/15minute", key_func=lambda: f"{get_remote_address()}:{request.form.get('email','')}")
def login(): ...
```

**Verify:** test that request N+1 within the window returns 429, and that
changing `X-Forwarded-For` doesn't reset the counter.

## Cryptographic failures that show up next to auth (A04:2025)

- `rejectUnauthorized: false` / `verify=False` / `NODE_TLS_REJECT_UNAUTHORIZED=0` → MITM. Fix: remove; add the CA properly.
- `Math.random()` / `random.random()` for tokens → use `crypto.randomBytes` / `secrets`.
- Comparing secrets with `===` → `crypto.timingSafeEqual` / `hmac.compare_digest`.
