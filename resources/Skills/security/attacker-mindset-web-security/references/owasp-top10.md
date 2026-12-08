# OWASP Lists — what each item means in code

Verified against owasp.org (December 2026).

## OWASP Top 10:2025 (released Nov 2025, 8th edition)

Source: https://owasp.org/Top10/2025/0x00_2025-Introduction/

| ID | Category | What to look for in the user's code | Detail file |
|---|---|---|---|
| A01:2025 | Broken Access Control (now includes SSRF) | Missing ownership/role checks, IDOR, CORS misconfig, forced browsing, SSRF | auth-access.md, server-side.md, client-side.md |
| A02:2025 | Security Misconfiguration | Debug mode, default creds, verbose errors, missing headers, open buckets, permissive CORS, XXE-enabled parsers | client-side.md, injection.md |
| A03:2025 | Software Supply Chain Failures (expanded from A06:2021) | Unpinned/vulnerable deps, typosquats, install scripts, unprotected CI/CD, unsigned artifacts | supply-chain.md |
| A04:2025 | Cryptographic Failures | Plain HTTP, MD5/SHA1 passwords, hard-coded keys, weak JWT secrets, no TLS verification (`rejectUnauthorized:false`) | auth-access.md |
| A05:2025 | Injection (includes XSS) | SQL/NoSQL/command/LDAP/template injection, XSS | injection.md, client-side.md |
| A06:2025 | Insecure Design | Missing rate limits, business-logic flaws, no threat model | server-side.md |
| A07:2025 | Authentication Failures | Credential stuffing, weak password policy, session fixation, missing MFA | auth-access.md |
| A08:2025 | Software or Data Integrity Failures | Insecure deserialization, unsigned updates, unverified webhooks | injection.md |
| A09:2025 | Security Logging & Alerting Failures | No audit log for auth/role changes, no alerts | attack-lifecycle.md |
| A10:2025 | Mishandling of Exceptional Conditions (new) | Fail-open error handling, stack traces leaked, unchecked errors that skip auth | below |

**A10:2025 in code** — the classic fail-open:

```ts
// VULNERABLE: exception in the check falls through to "allowed"
let allowed = true;
try { allowed = await policy.can(user, "delete", doc); } catch (e) { console.error(e); }
if (allowed) await doc.delete();
// FIXED: default deny; errors deny
let allowed = false;
try { allowed = await policy.can(user, "delete", doc); } catch (e) { log.error(e); return res.status(503).end(); }
if (!allowed) return res.status(403).end();
```

```python
# VULNERABLE
try:
    ok = verify(token)
except Exception:
    ok = True  # "don't block users if the auth service is down"
# FIXED
try:
    ok = verify(token)
except Exception:
    log.exception("auth check failed")
    ok = False
```

Verify: a test that makes the policy/verify call raise and asserts 403/503.

## OWASP Top 10:2021 (previous edition, still widely referenced)

Source: https://owasp.org/Top10/2021/

A01 Broken Access Control · A02 Cryptographic Failures · A03 Injection (incl. XSS)
· A04 Insecure Design · A05 Security Misconfiguration · A06 Vulnerable and Outdated
Components · A07 Identification and Authentication Failures · A08 Software and Data
Integrity Failures · A09 Security Logging and Monitoring Failures · A10 Server-Side
Request Forgery.

Mapping 2021→2025: SSRF (A10:2021) folded into A01:2025; A06:2021 broadened into
A03:2025 Software Supply Chain Failures; A10:2025 is new.

## OWASP API Security Top 10:2023

Source: https://owasp.org/API-Security/editions/2023/en/0x11-t10/

| ID | Risk | Fix pattern |
|---|---|---|
| API1 | Broken Object Level Authorization (BOLA) | Scope every query by owner/tenant: `where: { id, ownerId: session.userId }` |
| API2 | Broken Authentication | Proven auth library; rate-limit login/reset; verify tokens fully |
| API3 | Broken Object Property Level Authorization | Allow-list readable fields (DTO/serializer) and writable fields (no mass assignment) |
| API4 | Unrestricted Resource Consumption | Rate limits, max page size, upload size limits, timeouts, spend caps on paid APIs (LLMs, SMS) |
| API5 | Broken Function Level Authorization | Role check on every admin function, not just hidden UI |
| API6 | Unrestricted Access to Sensitive Business Flows | Anti-automation on checkout, signup, voting, referral credit |
| API7 | Server-Side Request Forgery | Allow-list outbound hosts; block private/link-local ranges after DNS resolution |
| API8 | Security Misconfiguration | Headers, CORS allow-list, no debug, no verbose errors |
| API9 | Improper Inventory Management | Retire old versions (`/v1`), document every endpoint, no forgotten staging hosts |
| API10 | Unsafe Consumption of APIs | Validate and time-limit third-party responses; don't follow their redirects blindly |

## OWASP Top 10 for LLM Applications 2025

Source: https://genai.owasp.org/llm-top-10/ — LLM01:2025 Prompt Injection is #1.
If the app calls an LLM: treat model output as untrusted input (escape before
rendering, never pass to `eval`/shell/SQL), never give the model tools with more
privilege than the end user, keep secrets out of the prompt, and rate-limit /
cap spend per user. Details in `vibe-coded-app-audit/references/patterns.md`.
