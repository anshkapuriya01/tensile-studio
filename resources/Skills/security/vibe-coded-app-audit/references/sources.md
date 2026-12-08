# Sources — vibe-coded app failures (verified December 2026)

Every incident and number in this skill comes from these pages. Don't add claims
that aren't backed by a source here.

## Incidents

| Incident | What happened | Source |
|---|---|---|
| **CVE-2025-48757 — Lovable / Supabase RLS** | "An insufficient database Row-Level Security policy in Lovable through 2025-04-15 allows remote unauthenticated attackers to read or write to arbitrary database tables of generated sites." Disputed by Lovable (customers own their data protection). Published 2025-05-30, CVSS 3.1 9.3. | https://www.tenable.com/cve/CVE-2025-48757 · https://mattpalmer.io/posts/2025/05/CVE-2025-48757/ · https://mattpalmer.io/posts/2025/05/statement-on-CVE-2025-48757/ · https://nvd.nist.gov/vuln/detail/CVE-2025-48757 |
| **Tea app (July 2025)** | Unsecured Firebase storage bucket held driver's licences and verification selfies; ~72,000 images (≈13,000 selfies/IDs, ≈59,000 post/comment/DM images). A second database with ~1.1 million private messages was reported by 404 Media; a researcher said any user could access it with their own API key. | https://www.bleepingcomputer.com/news/security/tea-app-leak-worsens-with-second-database-exposing-user-chats/ · https://www.404media.co/a-second-tea-breach-reveals-users-dms-about-abortions-and-cheating/ |
| **Base44 auth bypass (Wiz, July 2025)** | Supplying only the non-secret `app_id` to undocumented registration and email-verification endpoints let an attacker create a verified account on private apps, bypassing SSO. Fixed in under 24 hours; Wix reported no evidence of abuse. | https://www.wiz.io/blog/critical-vulnerability-base44 |
| **Moltbook (Wiz, Jan/Feb 2026)** | Vibe-coded social network for AI agents. A Supabase key in client-side JavaScript plus missing RLS gave unauthenticated read **and write** to the production DB: 1.5M API tokens, 35,000 emails, private messages. No rate limit on agent registration. Fixed within hours. | https://www.wiz.io/blog/exposed-moltbook-database-reveals-millions-of-api-keys · https://www.infosecurity-magazine.com/news/moltbook-exposes-user-data-api/ |
| **Next.js middleware bypass CVE-2025-29927 (March 2025)** | Sending the internal `x-middleware-subrequest` header skipped middleware, bypassing auth implemented only in middleware. | https://nextjs.org/blog/cve-2025-29927 · https://github.com/vercel/next.js/security/advisories/GHSA-f82v-jwr5-mffw |

## Research at scale

| Study | Finding | Source |
|---|---|---|
| Escape.tech (Oct 2025) | Scanned 5,600+ publicly available vibe-coded apps (Lovable, Base44, Create.xyz, Bolt…): 2,000+ vulnerabilities, 400+ exposed secrets, 175 instances of PII. | https://escape.tech/blog/methodology-how-we-discovered-vulnerabilities-apps-built-with-vibe-coding/ · https://escape.tech/state-of-security-of-vibe-coded-apps |
| Veracode 2025 GenAI Code Security Report (July 2025) | 80 coding tasks, 100+ LLMs: generated code introduced security vulnerabilities in 45% of cases; security performance flat over time while syntax improved. | https://www.veracode.com/press-release/ai-generated-code-poses-major-security-risks-in-nearly-half-of-all-development-tasks-veracode-research-reveals |
| Spracklen et al., USENIX Security 2025 | Package hallucinations: 576,000 samples, 16 LLMs; ≥5.2% hallucinated packages (commercial), 21.7% (open-source); 205,474 unique hallucinated names → slopsquatting. | https://arxiv.org/abs/2406.10279 |

## Vendor documentation used for the fixes

- Supabase Row Level Security: https://supabase.com/docs/guides/database/postgres/row-level-security
- Supabase securing the Data API (grants + RLS, anon/authenticated/service_role): https://supabase.com/docs/guides/api/securing-your-api
- Firebase — avoid insecure rules (test mode / `if true`): https://firebase.google.com/docs/rules/insecure-rules
- Next.js environment variables (`NEXT_PUBLIC_` is inlined into the browser bundle): https://nextjs.org/docs/app/guides/environment-variables
- Next.js data security (Data Access Layer, server actions are public endpoints): https://nextjs.org/docs/app/guides/data-security
- Vite env variables (`VITE_` prefix is exposed to client code): https://vite.dev/guide/env-and-mode
- Stripe webhook signature verification (`constructEvent`, raw body): https://docs.stripe.com/webhooks
- OWASP Top 10 for LLM Applications 2025 — LLM01 Prompt Injection: https://genai.owasp.org/llmrisk/llm01-prompt-injection/
- OWASP Top 10:2025: https://owasp.org/Top10/2025/0x00_2025-Introduction/
- OWASP API Security Top 10:2023: https://owasp.org/API-Security/editions/2023/en/0x11-t10/
