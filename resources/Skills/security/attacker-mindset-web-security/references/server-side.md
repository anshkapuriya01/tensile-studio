# Server-side classes: SSRF, Path Traversal, File Upload, ReDoS, Race Conditions, Business Logic, DoS

---

## SSRF (CWE-918; in A01:2025, API7:2023)

The server fetches a URL the user controls (webhook URL, image import, link
preview, PDF renderer, "fetch this RSS"). Attackers aim it inward:
`http://169.254.169.254/latest/meta-data/iam/security-credentials/` (AWS IMDS),
`http://metadata.google.internal/computeMetadata/v1/` (GCP, needs `Metadata-Flavor: Google`),
`http://169.254.169.254/metadata/instance?api-version=2021-02-01` (Azure, needs `Metadata: true`),
`http://localhost:6379/` (Redis), `http://10.0.0.5/admin`.

**Attacker test (locally):** point the feature at a listener you run
(`python3 -m http.server 8009`) and at `http://127.0.0.1:<internal-port>`. Bypass
attempts: `http://2130706433/` (decimal 127.0.0.1), `http://[::1]/`,
`http://127.1/`, `http://0.0.0.0/`, a DNS name that resolves to 127.0.0.1, an
external URL that 302-redirects to the metadata IP, DNS rebinding (resolves
public at check-time, private at fetch-time).

```ts
// VULNERABLE
const r = await fetch(req.body.url);
// FIXED: scheme allow-list, resolve DNS, reject non-public IPs, pin the IP, no redirects, timeout, size cap
import { lookup } from "node:dns/promises"; import ipaddr from "ipaddr.js";
const u = new URL(req.body.url);
if (!["https:"].includes(u.protocol)) throw new Error("scheme");
const addrs = await lookup(u.hostname, { all: true });
if (addrs.some(a => ipaddr.parse(a.address).range() !== "unicast")) throw new Error("private address");
const r = await fetch(u, { redirect: "manual", signal: AbortSignal.timeout(5000) });
// Pin: connect to the vetted IP (custom http.Agent `lookup`) so a rebind can't swap it. Best: a host allow-list.
```

```python
# FIXED
import ipaddress, socket, urllib.parse
def assert_public(url: str) -> None:
    u = urllib.parse.urlsplit(url)
    if u.scheme != "https" or not u.hostname:
        raise ValueError("scheme")
    for info in socket.getaddrinfo(u.hostname, u.port or 443):
        ip = ipaddress.ip_address(info[4][0])
        if not ip.is_global:          # rejects private, loopback, link-local (169.254/16), CGNAT, reserved
            raise ValueError("non-public address")
requests.get(url, allow_redirects=False, timeout=5)
```

Infrastructure: require AWS IMDSv2 (`HttpTokens=required`) and a hop limit of 1,
egress firewall from app servers, least-privilege instance roles.

**Verify:** parametrised test over `http://169.254.169.254/`, `http://127.0.0.1/`,
`http://[::1]/`, `http://2130706433/`, `http://10.0.0.1/`, and a redirect-to-private → all rejected.

## Path traversal (CWE-22)

**Attacker test:** `../../../../etc/passwd`, URL-encoded `..%2f..%2f`, double
encoded `%252e%252e%252f`, absolute paths `/etc/passwd`, Windows `..\\`, null byte
(legacy), and zip-slip (archive entries named `../../x`).

```ts
// VULNERABLE
res.sendFile(path.join(__dirname, "uploads", req.query.name as string));
// FIXED: resolve then confirm containment (or map IDs to files in the DB)
const base = path.resolve(__dirname, "uploads");
const target = path.resolve(base, String(req.query.name));
if (!target.startsWith(base + path.sep)) return res.status(400).end();
res.sendFile(target);
```

```python
# VULNERABLE
return send_file(os.path.join(UPLOADS, name))
# FIXED
from werkzeug.utils import safe_join          # or Path.resolve() + is_relative_to
p = safe_join(UPLOADS, name)
if p is None: abort(400)
return send_file(p)
# Python 3.9+: if not Path(UPLOADS, name).resolve().is_relative_to(Path(UPLOADS).resolve()): abort(400)
```

**Verify:** test the payload list → 400/404, and a legit file still → 200.

## File upload abuse (CWE-434)

**Attacker test:** upload `shell.php`, `x.php.jpg`, `x.jpg` with PHP inside,
`.html`/`.svg` with script (stored XSS when served from your origin), huge files
(DoS), zip bombs, polyglots, filenames with `../`, wrong `Content-Type`.

Fix pattern (both stacks):
1. Allow-list extensions **and** sniff magic bytes (`file-type` npm / `python-magic` or Pillow `Image.open().verify()`).
2. Generate the stored name (`uuid4() + ext`); never use the client filename as a path.
3. Store outside the web root or in object storage with a separate domain; never execute.
4. Serve with `Content-Disposition: attachment` for non-images and `X-Content-Type-Options: nosniff`; serve SVG as attachment or sanitise.
5. Size limits at the proxy and the app (`multer({ limits: { fileSize: 5_000_000 } })`, Django `DATA_UPLOAD_MAX_MEMORY_SIZE`); re-encode images to strip payloads/EXIF.

```ts
// VULNERABLE
const storage = multer.diskStorage({ destination: "public/uploads", filename: (_r, f, cb) => cb(null, f.originalname) });
// FIXED
const upload = multer({ storage: multer.memoryStorage(), limits: { fileSize: 5_000_000 } });
const type = await fileTypeFromBuffer(req.file.buffer);
if (!type || !["image/png", "image/jpeg", "image/webp"].includes(type.mime)) return res.status(400).end();
await s3.putObject({ Bucket, Key: `${randomUUID()}.${type.ext}`, Body: req.file.buffer, ContentType: type.mime });
```

**Verify:** tests uploading a `.php`, an HTML-in-JPG, an SVG with `<script>`, and a 50 MB file → all rejected.

## ReDoS — regular-expression denial of service (CWE-1333)

Nested/overlapping quantifiers backtrack exponentially: `^(a+)+$`, `(\w+\s?)*$`,
`^(([a-z])+.)+[A-Z]([a-z])+$`. **Attacker test:** feed `"a"*30 + "!"` to the
validator and time it.

```ts
// VULNERABLE
const ok = /^([a-zA-Z0-9]+\s?)*$/.test(req.body.name);
// FIXED: linear pattern + length cap first; or RE2 (`re2` package) which can't backtrack
if (req.body.name.length > 100) return res.status(400).end();
const ok = /^[a-zA-Z0-9]+(?: [a-zA-Z0-9]+)*$/.test(req.body.name);
```

```python
# FIXED: cap length; use the `re2`/`google-re2` module for user-supplied or complex patterns; Python 3.11+ supports possessive quantifiers/atomic groups
if len(name) > 100: abort(400)
```

**Verify:** test that a 50 kB adversarial string validates in < 50 ms.

## Race conditions / TOCTOU (CWE-362, CWE-367)

**Attacker test:** fire 20–50 identical requests concurrently (e.g. redeem
coupon, withdraw balance, accept invite, like) against the local instance:
`seq 30 | xargs -P30 -I{} curl -s -X POST localhost:3000/api/redeem -H 'Cookie: ...' -d code=WELCOME`.
More than one success = race.

```ts
// VULNERABLE: check-then-act
const c = await db.coupon.findUnique({ where: { code } });
if (c.used) throw new Error("used");
await db.coupon.update({ where: { code }, data: { used: true } });
await credit(user, c.amount);
// FIXED: atomic conditional update (or a unique constraint / SELECT ... FOR UPDATE in a transaction)
const { count } = await db.coupon.updateMany({ where: { code, used: false }, data: { used: true, usedBy: user.id } });
if (count !== 1) throw new Error("used");
await credit(user, amount);
```

```python
# FIXED (Django)
with transaction.atomic():
    c = Coupon.objects.select_for_update().get(code=code)
    if c.used: raise ValidationError("used")
    c.used = True; c.save()
# or: Coupon.objects.filter(code=code, used=False).update(used=True) == 1
```

Filesystem TOCTOU: don't `exists()` then `open()`; open with `O_CREAT|O_EXCL` / `open(p, "x")`.

**Verify:** a test that runs N concurrent redemptions (`Promise.all` / `ThreadPoolExecutor`) and asserts exactly one success.

## Business-logic flaws (A06:2025 Insecure Design, API6:2023)

No payload signature — find them by reasoning about invariants. Attacker probes:
negative quantities/prices (`qty:-5`), price or total sent from the client,
skipping workflow steps (call `/checkout/confirm` without `/pay`), reusing
one-time things, changing currency, applying the same discount twice, referral
self-invites, trial resets with `+alias` emails, integer overflow, rounding abuse.

```ts
// VULNERABLE
await charge(user, req.body.total);
// FIXED: server recomputes from trusted data; validate ranges; enforce state machine
const Line = z.object({ sku: z.string(), qty: z.number().int().min(1).max(100) });
const total = lines.reduce((s, l) => s + PRICES[l.sku] * l.qty, 0);
if (order.status !== "PAID") throw new Error("invalid transition");
```

**Verify:** tests per invariant: negative qty → 400; client `total` ignored; out-of-order step → 409.

## Denial of service (A06/API4)

Application-level DoS is usually unbounded work per request: no pagination cap
(`?limit=1000000`), GraphQL depth/complexity, huge JSON bodies, ReDoS, expensive
crypto on unauthenticated paths, image decompression bombs, LLM calls without
quotas (cost DoS). Fix: body size limits (`express.json({ limit: "100kb" })`),
max page size, GraphQL depth/cost limits, timeouts on every outbound call, rate
limits/quotas, queue heavy work. Volumetric/network floods are handled at the
edge (CDN/WAF/provider) — see `networking-fundamentals`.

**Verify:** tests that `limit=100000` is clamped and an oversized body returns 413.
