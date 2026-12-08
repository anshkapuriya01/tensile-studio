---
name: search-relevance-tuning
description: "Use when search returns irrelevant results for a query."
version: 1.0.0
author: Tensile
license: MIT
metadata:
  tensile:
    tags: [search, ranking, relevance, nlp, query-parsing, github-api]
    related_skills: [systematic-debugging, test-driven-development, github]
---

# Search relevance tuning

## When to Use

Use for keyword-backed search over an external API or index (GitHub search, web search fan-out, product catalogs) where users type plain sentences, and the complaint is "X returns something unrelated", "it drops my keywords" or "results are bad". The fix is usually query understanding plus local re-ranking. Use it alongside `systematic-debugging` (its quality-loop harness is step 1 here).

Ansh's search products: `~/code-search` (GitHub repo search for agents, Cloudflare Worker) and `~/web-search` (Fanout). Project specifics are in `references/code-search-project.md`.

## Procedure

1. **Build a live quality harness first** (scratch dir, not the repo). It calls the real pipeline entry point with a real token (`GH_TOKEN=$(gh auth token)`). For each query it prints the parsed terms (core/soft/context), the generated backend queries, and the top-N results with their score breakdown. Seed it with the user's failing query plus 5–8 other natural phrasings: self-hosted X, X for my business, alternative to Y, like Y, a library to do Z, and a long sentence. Run it BEFORE changing code to get the baseline. The same failure pattern almost always shows up in several of the queries.
2. **Classify each failure by the stage that caused it:**
   - *Parsing*: a requirement got split or made optional ("self hosted" became two weak words), context became a required term ("business" from "for my business"), or a contraction fragment ("I'm" → "m") became a keyword.
   - *Retrieval*: the right items never came back from the backend because they use different words ("mail server" vs "email").
   - *Ranking*: the right items were fetched but buried, e.g. a pure stars/popularity sort over a loose match set.
   Probe the backend directly (`gh api -X GET search/repositories -f q=... -f sort=stars --jq ...`) to see what the right items actually say about themselves.
3. **Fix parsing with deterministic rules.** There is no LLM in the hot path, and the parser must run in the browser too.
   - Phrase rewrites to canonical terms before tokenizing (self hosted / host on my own server / on-prem → `self-hosted`; e-mail → email).
   - Context patterns (audience: for my/our/a small business/team/company/website; cost: for free / free of charge). Remove them and **return them to the caller** as `context` so the API, UI and agent text show what was set aside.
   - Reference products: in "like X", "alternative to X" and "X alternative", X is a ranking hint when other key terms exist, and the subject when it is the only one. For two-word product names, only join known vendor prefixes (google, microsoft, adobe...).
   - Apply rewrites only to unquoted, non-qualifier text, so user-quoted phrases and `key:value` qualifiers stay exactly as typed.
4. **Fix retrieval with a few extra queries and a fixed call budget.** Run the strict query (all words), then the key terms alone when there are descriptive words, then one related-concept query (a small curated synonym map; plus a `hosted` form such as email → "mail server" when the user wants self-hosting), then an OR/best-match fallback only if too few results fit. Fetch the maximum page size (100) per call and re-rank locally.
5. **Fix ranking with field-weighted scoring plus log popularity.** Weight where a term appears: name ≈ topics ≈ opening sentence of the description, far above a mention buried later. Apply synonyms during matching. Give explicit requirements (self-hosted, the reference product) a bigger bonus than flavour words (simple, lightweight). Push down awesome-lists, integrations/plugins of X when an alternative was asked for, and libraries/test tools when a deployable service was asked for. Final score = relevance + small × log10(stars).
6. **Filter gate:** results must contain every key term or a synonym. Loosen to about 60% of key terms when fewer than ~10 results fit, and keep results the backend matched on every word ("trusted") eligible.
7. **Cache the full ranked list and page it locally.** Remove page/perPage from the cache key and bump a cache version constant, so old edge-cache entries in the previous shape are never served.
8. **Regression tests:** add the user's exact query as a parse test and as a pipeline test with a mocked backend. Assert that the generated queries don't contain context words, and that the right item outranks the bigger-but-wrong one. Then update user-facing copy that describes the ranking (API text, MCP tool description, docs, OpenAPI, llms.txt, landing page).
9. Re-run the harness on the full query set, then the unit and e2e suites, then commit and push.

## Pitfalls

- **Never rank by popularity alone over a loose match set.** The most popular repo that merely mentions the words anywhere will win every time.
- **Literal "self-hosted" is rare in real self-hosted projects.** Mail servers, password-manager servers and the like rarely say it. Score hint words (server, docker, smtp/imap for email) at about 60% of a literal hit; otherwise either they all tie, or they all lose to newsletters that do say "self-hosted".
- **Synonyms make full matches more common.** After adding them, re-check the loosening threshold. With a threshold of 5, adding synonyms filtered Tabula out of a pdf→excel query; raising it to about 10 brought it back.
- **Set the description "lead" cutoff at ≥60 characters.** A short first sentence like "Open source, privacy-first web analytics." otherwise pushes the real pitch into the low-weight remainder.
- **Split camelCase in repo names before matching** (BillionMail → billion mail), or name hits are missed.
- **Expect prefix matching to over-match short words** ("chat" hits "chatterbox"). Accept it, or require whole words for short terms, but don't break deliberate compound matches (todo → todolist) that existing tests rely on.
- **Write tests against intent, not fragile details.** Keyword order follows the input; "a result that really matches every word" means `all_keywords`, not a looser level.

## References

- `references/code-search-project.md`: layout, commands, generated pages, test/e2e and deploy notes for `~/code-search`.
