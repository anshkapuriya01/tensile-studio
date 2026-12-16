# Product / developer-tool site recipes

For SaaS and dev-tool marketing sites with an app behind login (landing + docs + dashboard).
Every recipe here was run end to end and worked.

## 1. Study reference sites before designing (when the user names sites to copy)

1. Named browser session (`session="redesign"`), `Emulation.setDeviceMetricsOverride` 1440x900,
   `Page.bringToFront` + focus emulation, then capture one JPEG per 900px of scroll into
   `~/.tensile/cache/scratch/<project>-ref/`.
2. DOM probe in the same call: computed fonts on h1/h2/p/code, top background colours
   (count `backgroundColor` over `main *`), `document.getAnimations()` names, sticky elements,
   canvas count, h1/h2 sizes + weights + letter-spacing, section outline (tag, offsetTop, height, text).
3. One `vis.py` call per site with ~10 screenshots and a request for copyable detail (hex, px,
   per-screenshot layout, inferred effects). Run both sites as `&` jobs inside a .sh file started
   with `terminal(background=true, notify=true)`; save notes to `<site>-notes.md` and read from disk.
4. Pick the effects to copy per site and name them in the plan (e.g. hairline grid + plus marks +
   `[ 01 / 07 ]` mono strips + ASCII fields from one; ticket cards + notched buttons + hand notes +
   word-by-word reading highlight from the other).

## 2. Logo PNG on white -> transparent PNG + SVG

- Alpha from the channel the ink is darkest in (orange ink: blue channel):
  `a = clamp((235 - b) * 255 / 195)`; fill a solid image with the sampled ink colour and `putalpha(a)`.
- SVG: threshold alpha to a 1-bit `.pbm`, `potrace in.pbm -s --flat -t 8 -a 1.0 -O 0.4 -o logo.svg`
  (`brew install potrace`); potrace writes `fill="#000000"`, so replace it with the brand hex.
- Favicon: nested `<svg>` of the mark centred on a white rounded rect; PIL squares for
  apple-touch-icon (180), 192/512 manifest icons and a multi-size favicon.ico.

## 3. Preview signed-in screens without real OAuth

The dashboard is where alignment bugs hide, and it can't be seen on a static server. Write a
~80-line `http.server` mock that serves `public/` and fakes the app's JSON endpoints (`/api/me` ->
user, `/api/keys` GET/POST/DELETE, `/v1/search` answered from the site's demo data,
`/auth/login` -> 302 to the dashboard). Then per view (each hash route) at 1440 and 390:
screenshot + probe `scrollWidth` and elements whose rect passes the viewport, and trigger the
stateful bits (submit a search, create a key) before capturing.

When the bug may be in the backend ("X is not working"), the fake-API mock can't show it: run the
real Worker with `wrangler dev` + local D1 against a fake upstream instead (in the Code Search repo:
`env -u NODE_ENV node scripts/dev-mock.mjs`, auto sign-in, upstream answered from demo data). Reproduce
the failure first (e.g. drop a table with `wrangler d1 execute <db> --local --persist-to <dir>
--command "DROP TABLE x"` to mimic a deploy that skipped its migration), then fix and re-run the
same browser steps, including API-key calls made with `fetch` from the page (REST + `/mcp` tools/call).

## 4. Visuals for technical sites: brand marks, not photos

Build visuals from the real marks (an SVG `<symbol>` sprite of GitHub + tool logos, coloured with
`color:` in each brand hex) and the product's own logo:
- **Orbit:** core tile with the platform mark, two dashed rings (`animation: spin`), tiles placed with
  `transform: rotate(var(--a)) translateY(calc(var(--d) / -2)) rotate(calc(var(--a) * -1))` and an
  inner span spinning the opposite way so logos stay upright. Set `--a` per tile with `:nth-child`
  (inline `style` is blocked by a strict CSP). Ring size from one `--size: min(400px, 78vw)`;
  shrink to ~66vw on phones or the outer tiles clip.
- **Before/after windows:** two browser-chrome cards (dots + URL title), the raw tool's behaviour
  above, the product's real result rows below, slightly rotated in opposite directions.
- **Ranking bars / filter stamp / per-user quota rows / flow diagram** (nodes joined by an
  animated dashed line, vertical on phones). Use real numbers from the product's recorded data.
- Keep them in one `viz.py` module imported by the page generator and the dashboard edit script.

## 5. Strict-CSP static sites (`default-src 'none'; style-src 'self'; img-src 'self'`)

- No inline `style=""` attributes: they are dropped. Use classes or `:nth-child`; setting
  `el.style.setProperty()` from JS (CSSOM) is allowed.
- `data:` SVGs in CSS (checkmarks, icons) need `img-src 'self' data:` in `_headers`.
- JSON-LD `<script type="application/ld+json">` is fine; executable inline scripts are not.
- Vendor libraries (Lenis) and fonts (fontsource woff2 via jsDelivr) into `public/` instead of a CDN.

## 6. Static page generator

One Python script (`scripts/build_pages.py` in the repo) emits landing, docs, privacy, terms and
404 from shared `head()/nav()/footer()` parts and one FAQ list that feeds both the visible HTML and
the FAQPage JSON-LD. Edit the script, never the generated HTML; tell the user in the README.
Cloudflare Workers assets: `not_found_handling = "404-page"` under `[assets]` serves `404.html`.

## 7. Product-site content that worked

- Hero search widget running the product's real parser in the browser; submitting stores the
  query in `sessionStorage` and the dashboard runs it after sign-in.
- Limits section with the upstream API's published numbers (fetch the official docs page, cite it
  with the date checked) plus a small interactive quota simulator labelled "Simulation".
- Dashboard empty state = clickable example cards (category, query, filters, one-line tip) that fill
  the form and run; keep them below results as "More examples". Agent pages get copyable example prompts.
- Give each example card its own treatment in a 4-column bento (two `span 2`): dark card with the
  parsed-word chips, orange card with one big display number (`★ 1,000+`), white card with a filter
  badge, grid-paper card with a mini terminal line for a qualifier, notebook-lines card with a hand
  note, pale green "still maintained" card with a pulsing dot. Six identical cards read as a template.
- Key list row: `grid-template-columns: icon minmax(0,1fr) usage action`; name + prefix chip on line 1,
  created / last-used meta on line 2, revoke button `align-self: center`. Verify with a DOM probe that
  each button's and icon's vertical centre equals the row's (difference 0), not by eye.

## 8. Per-key usage analytics (Worker + D1 dashboard)

- Table keyed `PRIMARY KEY (user_id, key_id, hour, endpoint)` with counters `calls, ok, errors,
  limited, cached`; `hour` = start of the UTC hour in ms. Dashboard (cookie) calls use `key_id = 'web'`.
  Never store query text; prune rows past retention (90 days) in the read endpoint.
- Write with one `INSERT ... ON CONFLICT (...) DO UPDATE SET calls = calls + 1, ok = ok + excluded.ok ...`
  inside `ctx.waitUntil` after every authenticated call, success AND failure (outcome from the error:
  status 429 -> limited, else error), so the response path never waits on D1. Declare `caller` before
  the `try` so the `catch` can still record. Delete usage rows in account deletion; keep revoked keys'
  rows and label them "Revoked key".
- `GET /api/usage?days=1|7|30|90` returns `{days, since, now, keys, rows}`; the client regroups hourly
  rows into local-time buckets (hourly for 24 h, daily otherwise), stats tiles (calls, success %,
  rate-limited, cached %, busiest bucket, last call), stacked bar chart (heights via
  `style.setProperty('--h')`, labels positioned below the plot's padding, tooltip on pointerover/focus),
  by-key and by-endpoint bars, a weekday x hour heatmap, and a 7-day spark on each key row.
- Never let a new table depend on someone running the migration: deploys skip it, and then the
  background writes fail silently and the read endpoint 500s. Wrap every query on the table in a
  helper that catches `no such table`, runs the same `CREATE TABLE/INDEX IF NOT EXISTS` statements once
  per isolate (`DB.batch`, memoised promise, reset on failure) and retries; write the migration with
  `IF NOT EXISTS` too so running it later stays safe. Unit-test it with a fake DB that throws first.
- Analytics views refresh themselves: reload every ~20 s while the view is visible and on
  `visibilitychange`, with an in-flight guard, an "Updated hh:mm:ss" label and a Refresh button;
  a view that only loads on navigation looks broken while an agent is calling.
- Ship a migration, say `db:migrate:remote` before deploy in the README, update the privacy page,
  and add unit tests with a fake `DB.prepare().bind().run/all`. Check the upsert SQL against real
  SQLite (`sqlite3 t.db < migrations/*.sql`, then run it twice) when the e2e suite can't reach GitHub.
- Mock server: generate seeded random hourly rows (busier 9-19 h, quieter weekends, one revoked key)
  so every chart state can be screenshotted.
