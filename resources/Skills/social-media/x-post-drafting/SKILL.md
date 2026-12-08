---
name: x-post-drafting
description: Use when drafting or scoring X posts for Ansh.
version: 1.0.0
author: Tensile
license: MIT
metadata:
  tensile:
    tags: [x, twitter, copywriting, ranking]
    related_skills: [humanizer, sales-fundamentals, xurl, premium-motion-transitions]
---

# Drafting X posts that rank (Ansh's standards)

## When to Use
Use this whenever you write, rewrite, score or rank an X/Twitter post for Ansh, or change the X-grow app's drafting, scoring or Drafts features.

This covers writing X posts for Ansh by hand or through code (his local X-grow app in `~/X-grow`, which uses Claude Code CLI Opus as the writer and as the ranker simulator). It pairs with `humanizer` (voice) and `sales-fundamentals` (when the post is selling). Depth lives in:
- `references/ranker-simulation.md`: X's open-source ranker weights, how to build and calibrate an LLM "For You" simulator, and the pitfalls that make its scores lie.
- `references/x-grow-pipeline.md`: how the X-grow Grow feature is wired (files, job API, test commands) for when you change it.

## Output rules (Ansh's standing preferences; every post)

1. **One post per request.** Don't hand over a batch of options. Generate candidates internally, pick and polish one, and deliver it ready to publish.
2. **One point and at most one concrete detail** (one number, or one name, or one moment). If he gives several facts, use the most striking one and drop the rest. No info-dumps, tips lists, step-by-steps or background. The reader should have something to add in the replies.
3. **Short.** 1–3 short sentences, about 60–160 characters, never over 200.
4. **A blank line between lines.** Each sentence goes on its own line with exactly one empty line between.
5. **No repeats.** Don't reuse a number, phrase or idea within the post, or from his recent posts and drafts (his own figures, such as his per-site price, otherwise show up in every post). The only exception is a number he supplies as a fact for this specific post.
6. **Human, not AI.** It should read like a real person typing fast: fragments, casual slang (ngl, lmao, wtf, rn, 👀, 💀), a blunt kicker or a question with named options. No em dashes, hashtags, links, placeholders, tidy "not X, it's Y" turns or summary lines. No strong swearing, because his clients read his feed. Never invent numbers, earnings or client stories.
8. **Write in his style creators' voice, never compare with his old posts.** Since 24 Nov 2026 the style creators are @cneuralnetwork, @TTrimoreau, @pmitu, @divvsaxena, @JamesMalsawm and @RyanEls4 (people who type their own posts; Theo was removed). Learn their moves, never their words: no catchphrases copied verbatim, and nothing copying 4+ words in a row from their posts. Don't use his own old posts as style examples, as the scoring bar or for lint habits.

## What makes the style creators go viral (learned Nov 2026 from 240 posts)
- They react to what the niche is arguing about *today* (a new model, a price change, a payout). The first line names the exact thing (model with version, company, $ figure, age).
- They pick a side in sentence one. Shapes: verdict + kicker (Theo: "It's hard to put into words how far ahead Anthropic is right now"), stake + binary question (TTrimoreau: "I'm 26, and I'd rather fail at 5 businesses than spend 40 years at one job. Am I wrong?"), head-to-head polls with full model names (JamesMalsawm: "GPT-6.2 Sol vs Claude Opus 5.5. Who's winning right now? 👀"), and public reversals ("I'll take the L").
- They use one-line beats with blank lines, under ~15 words a sentence. They end on a one-word kicker or a question with 2–3 named options, never "thoughts?".
- Their flops are sponsored feature lists, keyword CTAs, bare links, and explaining or defending themselves.
9. **Idea mode (added Nov 2026).** When Ansh has no topic, Grow takes the idea from a style creator's recent post (`server/grow/remix.ts`, `POST /api/grow/remix`) and restates that same idea in his words. Same take is allowed; same wording is not (4-word copy gate plus ≥30% trigram overlap with the source blocks it). Their personal stories/numbers become his reaction, never his claim. No tagging or crediting the source. Each source is used once (`grow_used_sources` kv), marked only after a post is saved.
10. **Loose grammar.** Perfect grammar is the main AI tell. `CASUAL_RULES` in the writer prompt drop subjects/articles/end periods and allow slang; `casualize()` in `slop.ts` then applies the saved typing level (`grow_casual`: clean / casual = no end-of-line periods / lowercase = also dont, im, i).
11. **Roasting is allowed** (`ROAST_RULES`): dunk on companies, products, launches, hype and public figures' public moves. Not on identity traits, private people or small accounts, and never false factual claims about real people. Strong swearing is still out (clients read his feed).
7. **Never auto-draft.** Drafts get written only when he asks. Don't add timers, cron jobs or "follow-up" generators that fill his Drafts queue.

## Procedure

1. **Context first.** Before writing, give the writer:
   - his profile and niche (topics only);
   - the style creators' learned style guide and their top text-only viral posts;
   - this week's niche arguments (the Trending results);
   - the ranker brief;
   - an **ALREADY SAID** block: his recent post/draft texts plus the figures they use, which the post must not reuse.

   It may name only products and facts found in the topic, his facts, the trend notes or the creators' posts.
2. **Write about 4 candidates** with different points and hooks.
3. **Gate them mechanically before scoring.** Normalise line spacing, then reject anything with more than 2 figures, a list of 3 or more items, more than 5 lines, more than 200 characters, a link, a `[placeholder]`, a repeated line or number, a reused figure, or ≥40% word-trigram overlap with an earlier post. Send the rejects back once with the list of problems.
4. **Score in the same simulator run as yardsticks:** the style creators' top viral posts, never his own. Average 2 parallel simulator runs. Calibration anchors also come from the creators' and niche posts, not his.
5. **The post is finished when it's at least as strong as the creators' best viral post in that run AND the simulator rates it ≤3/10 on sounding AI.** If the first candidate is finished, **keep it exactly as written, with no forced rewrite round.** Otherwise, do up to 3 rounds of 3 rewrites driven by the critique (plus a humanise note when the AI rating is >3). A rewrite replaces the post only if it wins *in the same run*. If nothing wins, leave the stored post and its score untouched.
6. **Show the score wherever the post lives** (Grow result *and* the Drafts page): the score next to the viral bar from the same run, with a rescore option once edited.
7. **Report honestly.** The simulator is a stand-in. On his history it picks the better of two posts only about 63–66% of the time and can't predict views. Say so whenever you quote scores.

## Pitfalls

- **Ansh judges "human" himself, and the simulator's sounds_ai number is not reliable.** It rated "...is wild / let me hide my .env and my 2am commits bro 💀" 2/10 AI; he called it 100% AI. AI fakes casual with stock dev jokes (2am, .env, Friday deploys), decorative slang/emoji ("bro 💀", "is wild"), neat punchlines and wordplay. These are blocked in `lintGrow` (`AI_TROPES`). Never hand the writer a generic slang list: measured habits show the creators barely use slang (`typingHabitsBlock`).
- Human humor in this style is format and delivery, not wit: fake "🚨 Breaking:", greentext ending in a one-word reaction, a repeated-item list, "(derogatory)", a poll whose last option is a self-own, deadpan exaggeration, CAPS confusion with "??". Real slips too (missing apostrophes, "What I need ?", "26,and").
- The blind lineup (`aiLineup` in judge.ts) hides each draft among 4 real creator posts; picked with confidence >0.3 = caught (soundsAi forced to 8, so it gets rewritten). Calibrated on the flagged post: picked 3/3 at only 0.40-0.45 confidence, so don't raise the threshold to 0.5.
- Jokes are rationed (Ansh's choice): `humor` 'auto' makes every 4th post a joke (`grow_joke_count` kv), 'plain'/'joke' force it. Joke mode (`jokeBlock`) makes every candidate use one of the creators' formats, delivered flat. Plain posts pass the lineup more often, so joke posts tend to drift toward the mildest format (CAPS + "??????").
- Default strategy is `imitate` (write as one specific creator would type it, using a real post's shape). The Lab tournament can overwrite `grow_strategy`; check it before blaming the prompts.
- The X daily budget ($2) can block a creator fetch mid-run; `fetchStylePosts` now skips that creator and continues.

- Never compare scores from different simulator runs (e.g. "improved 89 → 64"). LLM scores drift 20–40% between calls, so only compare within a single run.
- A forced "always do one rewrite round" makes good posts worse: the re-judged original drifts down and gets replaced. Gate rewrites on being below the bar.
- Networking-bait posts ("let's connect", "what are you building", "I'm 20, a solo founder", #connect roll calls) top his engagement stats because follow-seekers reply to them. Excluding them from yardsticks and prompts as examples of what works sets a fair bar.
- His own posts used to feed the writer as voice examples, so the writer copied their figures and his weaker style. Don't use them for style; keep them only for the ALREADY SAID repeat ban.
- His older lint rules banned "unpopular opinion:", "hot take:" and "nobody is talking about", but the style creators use these in viral posts. Grow uses `lintGrow` (no old-post habits, those openers allowed).
- The writer copies the creators' catchphrases ("I'm genuinely curious.") when given their posts. Block 4-word overlaps in code and push the AI rating down.
- One creator's viral post can score negative in the simulator (identity questions), so a median bar is too easy. Use the max.
- Fetch style creators' posts once and keep them in `style_posts`. Ansh doesn't want them re-read each time. A new creator gets read in full once (80 posts). After that, "Check for new posts" reads only posts newer than the newest saved ID (use `since_id`; compare IDs as text, because they overflow JS numbers). Relearning the guide works from saved posts at no X cost. Skip the Claude analysis when a check finds nothing new.
- When `claude -p` hits the plan's 5-hour limit, every Claude-backed feature fails with a "hit your limit" error. Run large calibration experiments sparingly and stagger them.
