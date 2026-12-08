---
name: auth-implementation
description: "Use when adding login, sessions, tokens, OAuth/OIDC, roles or tenant isolation. Build auth from proven libraries and prove every denial with tests."
version: 1.0.0
author: Tensile (adapted from wshobson/agents auth-implementation-patterns)
license: MIT
category: backend
platforms: [linux, macos, windows]
metadata:
  tensile:
    category: backend
    tags: [backend, auth, authentication, authorization, sessions, jwt, oauth2, oidc, pkce, argon2id, rbac, abac, multi-tenant, rls]
    related_skills: [attacker-mindset-web-security, vibe-coded-app-audit, api-design, database-schema-and-migrations, test-driven-development]
---

# Auth Implementation

Authentication answers "who is this?". Authorization answers "may they do this
to this object?". Most breaches in real apps are authorization bugs: a logged-in
user reading someone else's data. Use proven libraries for authentication, and
make authorization an explicit, tested decision on every request.

## When to Use

- Adding sign-up, login, password reset, MFA, or social login
- Choosing sessions vs JWT, or integrating an identity provider (Auth0, Clerk,
  Cognito, Keycloak, Supabase Auth, Entra ID, Google)
- Adding roles, permissions, teams/organisations, or multi-tenancy
- Reviewing any route that reads or changes user-owned data

## The Rules

```
1. NEVER ROLL YOUR OWN CRYPTO OR PROTOCOL. Use the framework/IdP library.
2. AUTHORIZE EVERY REQUEST ON THE SERVER, per object, in the handler or data layer.
3. DENY BY DEFAULT: a new route is private until someone decides otherwise.
4. SECRETS STAY ON THE SERVER: signing keys, client secrets, service-role keys.
5. PROVE DENIALS: tests show the wrong user/tenant/role gets 401/403/404.
```

## Decision Tables

### Sessions or tokens

| Client | Use | Notes |
|---|---|---|
| Server-rendered or same-site SPA | Server-side session, opaque ID in a cookie | `HttpOnly; Secure; SameSite=Lax`, rotate on login, revocable instantly |
| SPA on a different domain | Backend-for-frontend (BFF) holding tokens, cookie to the SPA | Keeps tokens out of JS |
| Mobile / native apps | OAuth2 Authorization Code + PKCE via system browser; short access token + rotating refresh token | Store in Keychain / Keystore |
| Service-to-service | OAuth2 client credentials, mTLS, or workload identity | Scope tokens narrowly |
| Third-party developers | OAuth2 with scopes, or hashed API keys | Show keys once, store only a hash |

JWT access tokens are not a session replacement: they cannot be revoked before
expiry without extra state. If you use them, keep them short (5–15 min) and pair
with revocable refresh tokens.

### Authorization model

| Need | Model |
|---|---|
| A few fixed roles (admin, member) | RBAC: role → permissions map in code |
| "Owner can edit their own post" | Ownership checks (resource.owner_id == user.id) on top of RBAC |
| Rules by attributes (department, region, plan, time) | ABAC / policy engine (Cedar, OPA, Casbin, Oso) |
| Sharing, nested folders, Google-Docs-style | ReBAC (Zanzibar-style: OpenFGA, SpiceDB) |
| SaaS with organisations | Tenant ID on every row + membership/role per tenant + RLS as a second wall |

## Procedure

### 1. Pick the authentication building block

Prefer, in order: a managed IdP or your framework's auth (Django auth +
allauth, Auth.js / Better Auth, Lucia-style session code from the framework
docs, Passport strategies, FastAPI with Authlib) over custom code. Read its
security docs before wiring it.

### 2. Passwords, if you store them

- Hash with **argon2id** (OWASP minimum: m=19 MiB, t=2, p=1) or bcrypt
  (cost ≥ 10, mind the 72-byte limit). Never SHA-*, MD5, or reversible encryption.
- Allow long passphrases (at least 64 chars), check against breached-password
  lists (HIBP k-anonymity API), no composition rules.
- Login and reset responses are identical for unknown and known accounts.
- Rate-limit and add progressive delays per account and per IP.
- Reset tokens: random 32+ bytes, stored hashed, single use, expire in under an hour.
- Offer MFA (TOTP, WebAuthn/passkeys). Passkeys are the strongest common option.

```ts
import argon2 from "argon2";
const hash = await argon2.hash(password, { type: argon2.argon2id, memoryCost: 19456, timeCost: 2, parallelism: 1 });
const ok = await argon2.verify(user.passwordHash, password);
```

```python
from argon2 import PasswordHasher   # argon2-cffi; Django: PASSWORD_HASHERS = ["django.contrib.auth.hashers.Argon2PasswordHasher", ...]
ph = PasswordHasher()               # argon2id with safe defaults
ph.verify(user.password_hash, password)
if ph.check_needs_rehash(user.password_hash): user.password_hash = ph.hash(password)
```

### 3. Sessions

- Generate IDs with a CSPRNG (≥128 bits). Store server-side (DB/Redis) with
  user, created, last-seen, expiry.
- Regenerate the session ID on login and privilege change (prevents fixation).
- Idle and absolute timeouts. Logout deletes the server record.
- CSRF protection for cookie-authenticated state-changing requests
  (SameSite=Lax plus a CSRF token or Origin check for unsafe methods).

### 4. OAuth2 / OIDC login

Authorization Code flow with PKCE for every client type, `state` to bind the
callback, `nonce` for OIDC ID tokens, exact redirect URI matching. Validate ID
tokens fully (signature via JWKS, `iss`, `aud`, `exp`, `nonce`). Details,
including token validation code and refresh rotation: `references/tokens-and-oauth.md`.

### 5. Authorization on every request

Put the check where it cannot be skipped: the use case or the data query.

```ts
// Next.js route handler: authenticate, then scope the query to the caller
export async function GET(_req: Request, { params }: { params: Promise<{ id: string }> }) {
  const session = await getSession();                  // server-side lookup
  if (!session) return problem(401, "Not authenticated");
  const { id } = await params;
  const doc = await db.document.findFirst({ where: { id, orgId: session.orgId } });  // ownership in the query
  if (!doc) return problem(404, "Not found");            // same answer for missing and forbidden
  if (!can(session, "document:read", doc)) return problem(403, "Forbidden");
  return Response.json(toPublicDocument(doc));         // explicit output shape
}
```

```python
# Django REST Framework: scope the queryset, not just the permission class
class InvoiceViewSet(viewsets.ModelViewSet):
    permission_classes = [IsAuthenticated, HasOrgRole]
    serializer_class = InvoiceSerializer               # read_only_fields for owner/org/role
    def get_queryset(self):
        return Invoice.objects.filter(org_id=self.request.user.active_org_id)
    def perform_create(self, serializer):
        serializer.save(org_id=self.request.user.active_org_id)   # never from the request body
```

Centralise the policy (`can(user, action, resource)`) so it is testable and
reviewable in one place.

### 6. Multi-tenant isolation with Row Level Security

App-level filters are the first wall; Postgres RLS is the second, catching the
query someone forgot to scope.

```sql
ALTER TABLE invoices ENABLE ROW LEVEL SECURITY;
ALTER TABLE invoices FORCE ROW LEVEL SECURITY;        -- applies to the table owner too
CREATE POLICY tenant_isolation ON invoices
  USING (tenant_id = current_setting('app.tenant_id')::uuid)
  WITH CHECK (tenant_id = current_setting('app.tenant_id')::uuid);
-- per request, inside the transaction:
SELECT set_config('app.tenant_id', $1, true);         -- true = local to this transaction
```

The app role must not be a superuser or have `BYPASSRLS`. With Supabase, every
exposed table needs RLS enabled and policies using `auth.uid()`; the
service-role key never reaches the browser.

## Security Baseline

- Server-side authorization on every request; client-side checks are UX only.
- Parameterised queries everywhere, including login lookups.
- Secrets (JWT signing keys, OAuth client secrets, service keys) only in
  server env/secret stores; rotate if they ever reached a client or git.
- Validate all input with schemas; reject unknown fields so `role`, `orgId`,
  `isAdmin` cannot be mass-assigned.
- Rate-limit login, sign-up, reset, MFA verification and token endpoints.
- Log auth events (login, failure, MFA, role change) without passwords or tokens.
- Run `attacker-mindset-web-security` (references/auth-access.md) and, for
  AI-generated apps, `vibe-coded-app-audit` before shipping.

## Pitfalls

- Trusting `userId`, `orgId` or `role` from the request body or a client-readable
  token claim that the client can choose.
- Auth only in middleware (bypass bugs exist, e.g. Next.js CVE-2025-29927).
- JWT `alg: none` or HS/RS confusion: pin the expected algorithm.
- Long-lived JWTs in `localStorage`: any XSS steals them.
- Comparing secrets with `==`; use constant-time compare.
- Forgetting non-HTTP entry points: websockets, GraphQL resolvers, background
  jobs, admin scripts, file download URLs.
- Email-based account linking from an IdP without checking `email_verified`.

## Verification Checklist

Run these locally and include real output:

```bash
curl -si localhost:3000/api/invoices                                         # 401
curl -si localhost:3000/api/invoices/$ID_OF_A -H "Cookie: session=$SESSION_B" # 404 (or 403)
curl -si -X PATCH localhost:3000/api/me -H "Cookie: session=$SESSION_B" \
  -H 'Content-Type: application/json' -d '{"role":"admin","orgId":"other"}'  # 422 or ignored; re-read shows unchanged
for i in $(seq 1 30); do curl -s -o /dev/null -w '%{http_code} ' -X POST localhost:3000/api/login \
  -H 'Content-Type: application/json' -d '{"email":"a@example.com","password":"wrong"}'; done; echo  # 429s appear
curl -si -X POST localhost:3000/api/login -H 'Content-Type: application/json' \
  -d '{"email":"a@example.com","password":"correct"}' | grep -i set-cookie   # HttpOnly; Secure; SameSite
```

- [ ] Automated tests: anonymous → 401; other tenant → 404; insufficient role → 403; owner → 200
- [ ] Session ID changes after login; logout invalidates it server-side
- [ ] Passwords stored as `$argon2id$...` (or bcrypt) — check one row
- [ ] JWT validation rejects wrong `aud`, wrong `iss`, expired, and `alg: none` tokens (tests)
- [ ] RLS: a query with another tenant's `app.tenant_id` returns zero rows (test as the app role)
- [ ] No secrets in the client bundle: `rg -n "service_role|JWT_SECRET|CLIENT_SECRET" .next/static dist build` returns nothing

## Sources

- OWASP Authentication Cheat Sheet: https://cheatsheetseries.owasp.org/cheatsheets/Authentication_Cheat_Sheet.html
- OWASP Password Storage Cheat Sheet: https://cheatsheetseries.owasp.org/cheatsheets/Password_Storage_Cheat_Sheet.html
- OWASP Session Management Cheat Sheet: https://cheatsheetseries.owasp.org/cheatsheets/Session_Management_Cheat_Sheet.html
- OWASP Authorization Cheat Sheet: https://cheatsheetseries.owasp.org/cheatsheets/Authorization_Cheat_Sheet.html
- RFC 9700 OAuth 2.0 Security Best Current Practice: https://www.rfc-editor.org/rfc/rfc9700
- RFC 7636 PKCE: https://www.rfc-editor.org/rfc/rfc7636
- PostgreSQL Row Security Policies: https://www.postgresql.org/docs/current/ddl-rowsecurity.html
- Structure informed by wshobson/agents `auth-implementation-patterns`
  (https://github.com/wshobson/agents/tree/main/plugins/developer-essentials/skills/auth-implementation-patterns),
  MIT License, Copyright (c) 2024 Seth Hobson.
