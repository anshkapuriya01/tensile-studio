# The Attack Lifecycle (for defenders)

Attackers rarely "hack" in one step. They chain small weaknesses. Knowing the
chain tells you where a single fix breaks it. Use this to reason about the
user's own system only.

## Phases and what to check in your own project

| Phase | What the attacker does | Defender check in the user's project |
|---|---|---|
| **Reconnaissance** | Passive: read the JS bundle, `robots.txt`, `sitemap.xml`, source maps, GitHub repos, job posts, DNS / certificate-transparency logs (crt.sh) for subdomains. Active: crawl, fingerprint frameworks from headers (`X-Powered-By`, `Server`), error pages. | Ship no source maps to prod (or restrict them); strip `X-Powered-By` (`app.disable('x-powered-by')`); generic error pages; nothing sensitive in `robots.txt`; inspect your own production bundle for keys (`rg -n "sk_live|service_role|AKIA" .next/static dist build`). |
| **Attack-surface mapping** | Enumerate every route, parameter, API version, GraphQL schema (introspection), upload endpoint, webhook, admin path, storage bucket. | Build the route → auth → ownership table (SKILL.md Phase 2). Disable GraphQL introspection in prod; retire old API versions (OWASP API9 Improper Inventory Management). |
| **Enumeration** | Valid usernames via different login/reset messages or timing; sequential IDs; error-message differences; open buckets. | Identical response + similar timing for "no such user" and "wrong password"; non-guessable IDs (UUIDv4) **plus** ownership checks (IDs are not secrets). |
| **Initial access / exploitation** | Injection, broken access control, stolen/leaked credentials, default creds, unpatched dependency CVE, phishing. | Every class in the other reference files; `npm audit` / `pip-audit`; no default passwords; MFA for admins. |
| **Privilege escalation** | Horizontal (user A → user B data: IDOR) and vertical (user → admin: mass-assigning `role`, hitting admin routes without role check, JWT tampering). | Server-side role checks on every privileged function; allow-list writable fields; verify JWT signature with a pinned algorithm. |
| **Persistence** | Create a backdoor admin account, add an API key/OAuth app, plant a webshell via file upload, add an SSH key, modify a CI workflow. | Audit log for account/role/key creation; uploads stored outside the web root and never executed; branch protection + CODEOWNERS on `.github/workflows`. |
| **Lateral movement / discovery** | From the app box: read env vars, cloud metadata (169.254.169.254), internal services; reuse found creds. | Least-privilege IAM per service; IMDSv2 required; network egress restrictions; separate creds per environment. |
| **Exfiltration** | Bulk download via paginated API with no limits, DB dump, open bucket, DNS/HTTP tunnelling. | Rate limits + max page size; alerts on unusual export volume; private buckets with signed URLs; egress monitoring. |
| **Impact** | Ransom, defacement, fraud, LLM-credit burn, DoS. | Backups tested by restore; spending caps on paid APIs; per-user quotas. |

## MITRE ATT&CK (Enterprise) at a high level

ATT&CK is a knowledge base of real adversary behaviour, organised as **tactics**
(the "why") containing **techniques** (the "how"). Enterprise ATT&CK v17 lists 14
tactics (https://attack.mitre.org/tactics/enterprise/):

| ID | Tactic | Web-app example |
|---|---|---|
| TA0043 | Reconnaissance | Scraping JS bundles, CT logs for subdomains |
| TA0042 | Resource Development | Registering a typosquatted npm package or lookalike domain |
| TA0001 | Initial Access | T1190 Exploit Public-Facing Application; T1078 Valid Accounts |
| TA0002 | Execution | Command injection, SSTI, deserialization RCE |
| TA0003 | Persistence | Backdoor admin account, webshell, malicious CI step |
| TA0004 | Privilege Escalation | Mass-assigning `isAdmin`, container escape |
| TA0005 | Defense Evasion | Deleting logs, encoding payloads to bypass WAF |
| TA0006 | Credential Access | Credential stuffing, reading `.env`, metadata-service creds |
| TA0007 | Discovery | Enumerating internal services through SSRF |
| TA0008 | Lateral Movement | Reusing a leaked DB password on another host |
| TA0009 | Collection | Bulk scraping user records via IDOR |
| TA0011 | Command and Control | Beaconing from a compromised server |
| TA0010 | Exfiltration | Dumping data to attacker storage |
| TA0040 | Impact | Ransomware, data destruction, DoS |

Use ATT&CK to ask "if this one control fails, what's the next step, and do we
detect it?" — map logs/alerts to tactics (OWASP A09:2025 Security Logging &
Alerting Failures).

## Defender's chain-breaking heuristic

For each worst case in the threat model, write the chain an attacker needs
(e.g. *leaked anon key → table without RLS → read all users*). Fix the cheapest
link **and** the most fundamental link (here: enable RLS with policies; the anon
key is public by design). Two independent controls = defence in depth.
