# Injection, XXE and Insecure Deserialization

Root cause for all of these: **untrusted data is interpreted as code/structure**.
Root fix: keep data and code separate (parameters, safe APIs, allow-lists),
never by escaping a blocklist of "bad" characters.

Test payloads below are for the user's own local/staging instance only.

---

## SQL injection (A05:2025, CWE-89)

**Attacker test:** put `'` in each parameter and look for a 500 / SQL error;
then boolean pairs `x' AND '1'='1` vs `x' AND '1'='2` (different responses =
injectable); time-based `'; SELECT pg_sleep(5)--` (Postgres) / `' OR SLEEP(5)-- `
(MySQL). Tools: sqlmap — local targets only.

```ts
// VULNERABLE
const rows = await db.query(`SELECT * FROM users WHERE email = '${req.query.email}'`);
// Also vulnerable: prisma.$queryRawUnsafe(`... ${input}`), knex.raw(`... ${input}`)
// FIXED
const rows = await db.query("SELECT * FROM users WHERE email = $1", [req.query.email]);
// Prisma: prisma.$queryRaw`SELECT * FROM users WHERE email = ${email}` (tagged template is parameterised)
```

```python
# VULNERABLE
cur.execute(f"SELECT * FROM users WHERE email = '{email}'")
cur.execute("SELECT * FROM users WHERE email = '%s'" % email)
# FIXED
cur.execute("SELECT * FROM users WHERE email = %s", (email,))   # psycopg / MySQLdb
cur.execute("SELECT * FROM users WHERE email = ?", (email,))    # sqlite3
User.objects.filter(email=email)                                 # Django ORM
```

Identifiers (column/table names, `ORDER BY`) cannot be parameterised — use an allow-list:
`sort = {"name": "name", "date": "created_at"}.get(req_sort, "created_at")`.

**Verify:** test that `' OR '1'='1` returns no rows / 400, and a grep shows no
string-built SQL remains: `rg -n "(execute|query|raw)\w*\(\s*(f[\"']|[\"'].*(\+|%s'|\$\{))"`.

## NoSQL injection (CWE-943)

**Attacker test:** send JSON operators instead of strings:
`{"email":"a@b.c","password":{"$ne":null}}` → logs in without the password. Also `$where`, `$regex`.

```ts
// VULNERABLE (Express + MongoDB): body fields may be objects
const user = await Users.findOne({ email: req.body.email, password: req.body.password });
// FIXED: validate types, compare hashes in code
const { email, password } = z.object({ email: z.string().email(), password: z.string() }).parse(req.body);
const user = await Users.findOne({ email });
if (!user || !(await bcrypt.compare(password, user.passwordHash))) return res.status(401).end();
// Plus: mongoose `sanitizeFilter: true`, or express-mongo-sanitize
```

```python
# VULNERABLE (pymongo)
users.find_one({"email": data["email"], "password": data["password"]})
# FIXED
if not isinstance(data.get("email"), str) or not isinstance(data.get("password"), str):
    abort(400)
u = users.find_one({"email": data["email"]})
ok = u and bcrypt.checkpw(data["password"].encode(), u["password_hash"])
```

**Verify:** test posting `{"password":{"$ne":null}}` gets 400/401.

## OS command injection (CWE-78)

**Attacker test:** `; id`, `| id`, `` `id` ``, `$(id)`, `&& sleep 5` in filenames,
hostnames, image-conversion options.

```ts
// VULNERABLE
exec(`convert ${req.query.file} out.png`);
// FIXED: no shell, argument array, validated input, "--" ends options
execFile("convert", ["--", safeName(req.query.file), "out.png"]);
```

```python
# VULNERABLE
os.system(f"ping -c 1 {host}")
subprocess.run(f"ping -c 1 {host}", shell=True)
# FIXED
ipaddress.ip_address(host)  # or strict hostname regex
subprocess.run(["ping", "-c", "1", "--", host], check=True, timeout=5)
```

Argument injection still exists without a shell (`-o/etc/passwd`): validate and
use `--`. **Verify:** test with `host="127.0.0.1; touch /tmp/pwned"` → 400 and file absent.

## LDAP injection (CWE-90)

**Attacker test:** `*`, `*)(uid=*))(|(uid=*`, `admin)(&)` in username fields.

```ts
// VULNERABLE
const filter = `(&(uid=${username})(objectClass=person))`;
// FIXED: RFC 4515 escaping
const esc = (s: string) => s.replace(/[\\*()\0]/g, c => "\\" + c.charCodeAt(0).toString(16).padStart(2, "0"));
const filter = `(&(uid=${esc(username)})(objectClass=person))`;
```

```python
# FIXED (ldap3)
from ldap3.utils.conv import escape_filter_chars
flt = f"(&(uid={escape_filter_chars(username)})(objectClass=person))"
```

**Verify:** username `*` must not match all users.

## Server-side template injection — SSTI (CWE-1336)

**Attacker test:** `{{7*7}}`, `${7*7}`, `<%= 7*7 %>`, `#{7*7}` → if `49` comes back,
the template engine evaluated input. In Jinja2 that escalates to RCE.

```python
# VULNERABLE (Flask): user input becomes the template
return render_template_string(f"<h1>Hello {name}</h1>")
# FIXED: input is a variable passed to a fixed template (auto-escaped)
return render_template_string("<h1>Hello {{ name }}</h1>", name=name)
# If users must author templates: jinja2.sandbox.SandboxedEnvironment
```

```ts
// VULNERABLE (EJS / Handlebars / Pug): compiling user-provided strings
const html = ejs.render(req.body.template, data);
// FIXED: only render templates from disk; user input only as data
const html = await ejs.renderFile("views/greeting.ejs", { name: req.body.name });
```

**Verify:** test that `name="{{7*7}}"` renders literally as `{{7*7}}`.

## XXE — XML External Entities (CWE-611, A02:2025)

**Attacker test:** upload XML / SVG / DOCX containing
`<!DOCTYPE x [<!ENTITY e SYSTEM "file:///etc/passwd">]><x>&e;</x>`. Also
billion-laughs (entity expansion DoS).

```python
# VULNERABLE: lxml with entity resolution
etree.fromstring(data, etree.XMLParser(resolve_entities=True))
# FIXED
import defusedxml.ElementTree as ET
root = ET.fromstring(data)          # forbids DTDs/entities
```

```ts
// VULNERABLE (libxmljs)
libxmljs.parseXml(xml, { noent: true });
// FIXED
libxmljs.parseXml(xml, { noent: false, nonet: true });  // or fast-xml-parser (no DTD processing); or accept JSON instead
```

**Verify:** test that the payload above yields a parse error or an empty entity, never file contents.

## Insecure deserialization (CWE-502, A08:2025)

**Attacker test:** look for base64 blobs in cookies/params starting with `gASV`
(Python pickle protocol 4+), `rO0` (Java serialized), `O:` (PHP), or YAML with
`!!python/object`. Crafted payloads execute code on load.

```python
# VULNERABLE
obj = pickle.loads(base64.b64decode(request.cookies["session"]))
cfg = yaml.load(body)                        # full loader can build objects
# FIXED
obj = json.loads(signed_serializer.loads(request.cookies["session"]))  # itsdangerous / Django signing
cfg = yaml.safe_load(body)
```

```ts
// VULNERABLE: node-serialize unserialize() evaluates IIFEs; eval-based parsers
const obj = serialize.unserialize(req.cookies.profile);
// FIXED: JSON + schema validation; signed cookies (express-session / iron-session)
const obj = Profile.parse(JSON.parse(req.cookies.profile));
```

**Verify:** grep shows no `pickle.loads|yaml.load\(|unserialize\(` on request
data; test that a tampered cookie is rejected (signature mismatch → 401).
