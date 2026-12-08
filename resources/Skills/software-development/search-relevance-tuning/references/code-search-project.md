# ~/code-search (Code Search: GitHub search for AI agents)

Remote: github.com/anshkapuriya01/code-search (push `main`). Cloudflare Worker + D1 + static assets. Pushing does NOT deploy; deploying is `npm run deploy` (wrangler, internal names `starscout`). Don't deploy unless asked.

## Where things live
- `public/lib/query.js`: the shared parser and ranker (pure code; runs in the Worker AND in the browser for the landing live demo, so keep it dependency-free). Holds parseQuery (rewrites, context, refs, CONCEPTS synonym map, altTerms), buildQuery (modes strict/core/alt/any), scoreRepo and rankResults.
- `src/search.js`: runSearch (strict → core → alt → any fallback, 100 candidates each, at most 4 GitHub calls), the cache (memory + edge, keyed without page; bump `CACHE_VERSION` when the ranking or cached shape changes), and local paging.
- `src/service.js`: the response `query` object (keyTerms, descriptiveWords, context...) and formatSearchText (agent text). `src/mcp.js`: tool descriptions.
- `public/js/app.js`: the dashboard results line. `public/js/landing.js`: the live parser chips.
- **Static HTML is generated.** Edit `scripts/build_pages.py`, then run `python3 scripts/build_pages.py` (it rewrites public/index.html, docs, privacy, terms, 404). Never hand-edit those HTML files. Also check `public/llms.txt`, `public/openapi.json` and `README.md` ("How search works") when behaviour changes.

## Commands
- Unit: `env -u NODE_ENV npm test` (node --test). The "network down" log line is expected output from a test.
- E2E: `env -u NODE_ENV npm run test:e2e` runs the real Worker under wrangler dev against a mock GitHub OAuth, with search forwarded to real unauthenticated GitHub (10/min, upstream cache). Takes about 1 min.
- Dashboard preview without OAuth: `node scripts/dev-mock.mjs` → http://127.0.0.1:8790 (fuzzy-answers from public/data/demo.json).
- Live quality harness: import `searchRepositories` + `parseSearchParams` (+ `scoreRepo`) from absolute repo paths in a scratch .mjs, and pass `{ token: process.env.GH_TOKEN, env: {}, origin: null }` (no edge cache in Node).

## Editing gotchas
- `write_file` refuses to overwrite a file you only read with offset/limit. Read the whole file first, or use patch.
- In Python heredoc edit scripts, use plain strings for JS regex literals. `r"\\."` inside `<<'EOF'` yields two backslashes, so the text never matches the file. For one-line regex edits, prefer the patch tool.
- Commits are authored by Ansh only (no co-author trailer).
