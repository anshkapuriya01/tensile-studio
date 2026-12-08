# Tokens, OAuth 2.0 and OIDC

Reference for `auth-implementation`. Use a maintained library for every step
here (openid-client / jose in Node, Authlib / PyJWT in Python, your IdP's SDK).
The code shows what correct use looks like, not a reason to hand-roll.

## Authorization Code + PKCE (login with an IdP)

1. Client creates `code_verifier` (43–128 random URL-safe chars) and
   `code_challenge = BASE64URL(SHA256(code_verifier))`.
2. Redirect to the authorize endpoint with `response_type=code`, `client_id`,
   exact `redirect_uri`, `scope=openid email profile`, random `state`, random
   `nonce`, `code_challenge`, `code_challenge_method=S256`.
3. Store `state`, `nonce`, `code_verifier` server-side (or in an encrypted,
   HttpOnly, short-lived cookie).
4. On callback: reject if `state` does not match. Exchange `code` +
   `code_verifier` at the token endpoint (confidential clients also send their
   client secret from server env).
5. Validate the ID token, then create **your own** session. Do not use the IdP
   access token as your app session.

Do not use the implicit flow or the resource owner password grant; RFC 9700
deprecates both.

## Validating a JWT (access or ID token)

Check, every time: signature against the issuer's JWKS, pinned algorithm list,
`iss` exact match, `aud` contains your client/API ID, `exp` in the future (small
clock skew allowed), `nbf`/`iat` sane, `nonce` (ID tokens, matches the stored one).

```ts
import { createRemoteJWKSet, jwtVerify } from "jose";
const JWKS = createRemoteJWKSet(new URL("https://issuer.example.com/.well-known/jwks.json"));
export async function verifyAccessToken(token: string) {
  const { payload } = await jwtVerify(token, JWKS, {
    issuer: "https://issuer.example.com/",
    audience: "https://api.example.com",
    algorithms: ["RS256"],          // pin; never accept "none" or switch to HS256
    clockTolerance: 30,
  });
  return payload;                   // then authorize using sub + your own DB roles
}
```

```python
import jwt   # PyJWT
from jwt import PyJWKClient
jwks = PyJWKClient("https://issuer.example.com/.well-known/jwks.json")
def verify_access_token(token: str) -> dict:
    key = jwks.get_signing_key_from_jwt(token).key
    return jwt.decode(token, key, algorithms=["RS256"],
                      audience="https://api.example.com", issuer="https://issuer.example.com/",
                      options={"require": ["exp", "iss", "aud", "sub"]}, leeway=30)
```

Load roles and tenant membership from your database by `sub`, or only trust
custom claims your own authorization server sets. Never trust claims a client
can edit.

## Refresh tokens

- Store hashed server-side, bound to the client and user.
- Rotate on every use: issue a new refresh token, invalidate the old one.
- Reuse detection: if an already-used refresh token appears, revoke the whole
  token family (it was probably stolen).
- Absolute lifetime (e.g. 30–90 days) and idle lifetime.

## Signing your own JWTs

Only do this if you must issue tokens (for example a BFF minting short tokens
for internal services):

- Asymmetric keys (EdDSA or ES256/RS256) so verifiers never hold the signing key.
- `kid` header and a JWKS endpoint so keys can rotate.
- Short `exp` (5–15 minutes), specific `aud`, minimal claims, no PII or secrets
  (JWTs are encoded, not encrypted).

## API keys

- Generate 32+ random bytes, prefix for identification (`sk_live_...`).
- Show once; store a SHA-256 hash (high-entropy keys do not need a slow hash)
  plus the prefix for lookup.
- Scope keys (read-only, per-project), support multiple active keys for
  rotation, record `last_used_at`.
- Accept only in a header (`Authorization: Bearer` or `X-API-Key`), never in the
  URL (it ends up in logs).

## Webhook authentication

- Sign with HMAC-SHA256 over `timestamp + "." + raw_body`, send both in headers.
- Receivers verify with constant-time compare against the raw bytes (before JSON
  parsing) and reject timestamps older than ~5 minutes to stop replays.

## Cookie settings summary

| Attribute | Value | Why |
|---|---|---|
| HttpOnly | always for session cookies | JS cannot read it (limits XSS impact) |
| Secure | always outside localhost | HTTPS only |
| SameSite | Lax (default), Strict for sensitive apps, None only with Secure for cross-site needs | CSRF mitigation |
| Path | / | |
| Domain | omit unless sharing across subdomains | Narrowest scope |
| Name prefix | `__Host-` | Forces Secure, Path=/, no Domain |
| Max-Age | match the session lifetime | |

## Sources

- RFC 9700 OAuth 2.0 Security BCP: https://www.rfc-editor.org/rfc/rfc9700
- RFC 7636 PKCE: https://www.rfc-editor.org/rfc/rfc7636
- RFC 8725 JWT Best Current Practices: https://www.rfc-editor.org/rfc/rfc8725
- OpenID Connect Core 1.0: https://openid.net/specs/openid-connect-core-1_0.html
- OAuth 2.0 for Browser-Based Apps (BFF pattern): https://datatracker.ietf.org/doc/draft-ietf-oauth-browser-based-apps/
- jose (Node): https://github.com/panva/jose
- PyJWT: https://pyjwt.readthedocs.io/
