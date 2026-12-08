# AI coding workspace (Tensile Studio): product rules and engine recipes

Ansh's rules for the agent features, and the recipes that work. Code lives in `StudioCore` (engine) and the
app target; each feature has a `studioctl` subcommand for live checks.

## Prompts and threads (no plan mode)
- Plan mode was removed at Ansh's request. Never let a model craft the prompt another model executes: the user's
  request goes verbatim, fenced (`<<< >>>`) and labelled as the spec; skills/notes are labelled background that never
  overrides it (`TaskPrompt.direct`).
- Agents must stop with `Needs input: <question>` instead of guessing; the app shows the question with an Answer button
  opening a side-by-side panel (request verbatim left, model's words + user's answer right). There is no "Model
  misunderstood" button (removed at Ansh's request); corrections go through the normal reply box.
- Every prompt opens a thread; follow-ups resume the agent's own session (Claude `--resume <session id>`,
  `codex exec resume ... <id> -`), other agents get earlier turns as context. Show the agent and model on every
  thread row and turn. Several threads run at once (Settings limit).
- Usage limits: Claude Code streams `rate_limit_event` (unifiedWindows five_hour/seven_day utilization 0-1);
  Codex writes `rate_limits` (used_percent, window_minutes) into `~/.codex/sessions/**.jsonl`. Other CLIs report none:
  show Tensile's own per-model token/cost ledger.
- Design: seven bundled `design-*` skills (27 Nov 2026) replaced Frontend craft, Kill the AI slop, Photoshop design,
  Motion easing, Design references, Image generation and Accessibility: design-direction (main engine, Awwwards
  references), design-anti-slop, design-system (type/colour/layout + phone pass), design-imagery (`gen_image.py`,
  `imgfx.py`; OpenAI key passed as `TENSILE_OPENAI_API_KEY` plus an ON/OFF note), design-motion (tokens, React Bits
  verified names in references/react-bits.md), design-review (five widths, a11y, hostile critique), design-app-ui
  (not priority). Guidance budget is 28k so the six priority ones inline for chat models (a unit test guards it).
- @mentions: `@<skill-folder>` or `@<category>` (rawValue, title slug, aliases) in the composer/reply force those skills
  first, even disabled ones (`SkillMentions`, `guidance(forced:)`); strip mentions from the keywords used for automatic
  matching or `@design-review` makes a backend task look like UI work; resumed sessions get the skills only when the
  new message mentions some.
- Skills matching the prompt's job are added to the prompt automatically. Long skills become a pointer
  (`path=.../SKILL.md`, "read it first") for agents that can read files, plus `--add-dir` for the skills folders.

## Skills library
- Organised by job: Frontend, Backend, Security, Testing, Production checks, Bug fixing, Code review,
  Planning, DevOps, Docs. Each job shows installed skills and a curated "Recommended" list.
- Curated picks come from maintained public repos (stars + recent push via `gh api repos/<r>`), never from
  AI model providers. Verify every curated path exists with
  `gh api 'repos/<r>/git/trees/HEAD?recursive=1' --jq '[.tree[].path|select(endswith("SKILL.md"))]'` and
  unit-test that folder names are unique (installs are stored by folder name).
- List a collection with the git trees API (recursive), not the contents API: many repos nest skills
  (`plugins/<p>/skills/<s>/SKILL.md`). Skip hidden, `tests`, `fixtures` folders.
- Write a `.tensile-source` (`owner/repo/path`) into each installed copy so "installed?" and name collisions
  are decided by source, not folder name.
- Untagged third-party skills must still reach prompts: classify them into a job from name + description
  (word/stem keyword scores, name weighted 3x) and score by job, not only by frontmatter tags.
- The built-in frontend skill carries his AI-slop kill list and premium recipe; keep it in sync with
  `anti-slop-web-design/references/ansh-rules.md`.

## Model suggestions
- Small tasks go to a local model only when it is capable, fits and is fast; otherwise (and for medium/large,
  security and DevOps work) to his default agent CLI. Show the one-line reason under the composer and per plan
  task; never nag to swap one strong agent for another (any CLI/cloud agent "agrees" with a non-local suggestion).
- Capable: coding-grade recent families >= ~7B effective, general >= ~12B; mixture-of-experts effective =
  sqrt(total x active) x 1.6; 2-bit quants x0.5, 3-bit x0.7; exclude old families and image/audio/embedding models.
- Fits: weights x1.05 + context cache (0.6 + 0.08 GB per B params, cap 6 GB) + 0.6 GB must be under Metal's
  `recommendedMaxWorkingSetSize` AND under memory free now (total minus Activity Monitor "used"). When only
  free memory blocks it, say how many GB to free by closing apps.
- Fast: >= 12 tokens/s, measured median from earlier runs when available, else bandwidth x 0.6 / active
  weight bytes (Apple's published GB/s per chip tier).
- Never suggest layer-streaming (AirLLM), SSD-streaming (Colibri) or the on-device model; the user picks them.
- AirLLM only loads Hugging Face weights (`config.json` + `.safetensors`) or a repo id; validate when added and
  explain GGUF / MLX-quantised paths instead of accepting them silently.

## Run titles
- Short chat-style titles. Ask the agent to begin its report with `Title: <3-6 words>` and retitle from it;
  plan runs take the planner's title; meanwhile a heuristic title strips filler ("can you", "we have to",
  "this folder has the code for"), cuts at the first clause word after 3 words, caps at 7 words.
- Retitle old runs on load (in memory) rather than rewriting their files.

## Attachments
- Paperclip + drag and drop on the composer: photos, videos, PDF, Word, Excel, PowerPoint, text. Copy into
  `<workspace>/.tensile/attachments/<stamp>/` (git-ignored) so sandboxed agents can read them.
- Agent CLIs get workspace-relative paths and per-type instructions; video: extract 2 frames per second with
  `ffmpeg -vf fps=2` into `<name>-frames/` and look at every frame in order (include the ffprobe duration).
  Pre-approve the commands needed (`Bash(ffmpeg:*)`, `textutil`, `unzip`...) via the allowed-tools list,
  or a headless agent stalls on permission. Codex also gets images with `-i`.
- Chat models: Tensile extracts text itself (PDFKit, `NSAttributedString` for doc/docx/rtf, `unzip -p` of the
  XLSX shared strings + sheet XML and PPTX slide XML) and sends photos plus 2 fps frames (<= 60, sampled evenly)
  as inline JPEG images in each API's own shape (OpenAI `image_url` data URL, Ollama `images`, Anthropic
  `image` blocks, Gemini `inline_data`).
- Live check: `studioctl ask <cheap agent> <dir> "<question>" clip.mp4` with a generated two-colour clip
  (`ffmpeg -f lavfi -i color=c=red...concat`) and confirm the answer names both colours and the switch time.
