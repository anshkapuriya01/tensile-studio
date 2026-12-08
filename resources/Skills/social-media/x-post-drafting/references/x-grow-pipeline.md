# X-grow Grow feature: where things live

Project: `~/X-grow` (Hono server + React/Vite + SQLite `data/xgrow.sqlite`). Not a git repo, so back up `server/` and `web/` (`mkdir -p` the destination first) before big edits.

## Run / verify
- Prefix every npm/npx/tsx command with `env -u NODE_ENV`.
- Type check: `env -u NODE_ENV npx tsc --noEmit`.
- Build the UI: `env -u NODE_ENV npm run build`.
- Tests: `env -u NODE_ENV npm test` (tests in `tests/*.test.ts`; Grow tests in `tests/grow.test.ts`).
- Server: run `env -u NODE_ENV npx tsx server/index.ts` as a background process; it serves on :4777. It has no watch mode, so restart it after server edits.
- UI hash routes are read only on page load. Navigate with `goto_url('http://127.0.0.1:4777/?r=N#page')`, not `location.hash=`.

## Files
- `server/llm/claude.ts`: spawns `claude -p` with the prompt on stdin plus `--json-schema`, `--tools`, `--effort` and `--no-session-persistence --setting-sources ""`.
- `server/grow/algorithm.ts`: ACTIONS weights, ALGO_BRIEF, HOOK_PLAYBOOK, ONE_POINT_RULES, HUMAN_RULES (the writer rules live here).
- `server/grow/judge.ts`: simulator, audienceNotes, `perThousand` (no dwell), `judgeEnsemble`.
- `server/grow/compose.ts`: writer, mechanical gates (`overloaded`, `spaceLines`, `figures`, `repeats`, `alreadySaid`, `isNetworkingBait`), `benchmarks`, `runDraftJob`, `improve`, `refineCandidate`, `saveCandidate`, `scoreDrafts`.
- `server/grow/remix.ts`: idea mode. `ideaPosts` ranks unused creator posts by heat with a 36h half-life and takes turns between creators (heat is per 1k followers, so the smallest creator would otherwise fill the list). `pickIdea` is one cheap judge-model call. `runRemixJob` → `runDraftJob` with `params.source` (stored in batch params, shown on the result with a link to the original). Routes: `GET /api/grow/ideas`, `POST /api/grow/remix {sourceId?, checkNew?, angle?, casual?}`, `POST /api/grow/casual {level}`.
- `server/grow/lab.ts`: calibrate, `clearPairAccuracy`, strategy tournament.
- `server/grow/routes.ts`: long work runs as polled jobs. Start one with `POST /api/grow/<path>` (`/draft`, `/candidates/:id/refine`, `/candidates/:id/save`, `/drafts/score`, `/trends`, `/lab/calibrate`), then poll `GET /api/grow/jobs/:id`. Wrap new jobs with `jobOut(single(kind, steps, work))`.
- Draft scores are stored in the `drafts.sim_score/sim_text/sim_bench/sim_at` columns, shown by `ScoreChip` in `web/src/draft-card.tsx`.
- Automatic drafting was removed: `analytics.learnFromResults` no longer writes follow-ups, `tickAutopilot` only syncs metrics, and settings force `autopilot.enabled = false`.

## Checking a job by hand
A small poller script (start the job, poll, dump the result JSON) saves time. Watch for 404s from guessed route paths: grep `routes.ts` for the real path first.
