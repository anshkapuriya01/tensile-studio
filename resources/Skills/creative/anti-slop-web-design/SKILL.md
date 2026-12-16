---
name: anti-slop-web-design
description: Use when designing, building or redesigning a website.
version: 1.0.0
author: Tensile
license: MIT
metadata:
  tensile:
    tags: [web-design, frontend, anti-slop, redesign]
    related_skills: [frontend-design, design-taste-frontend, redesign-existing-projects, avoid-ai-design, impeccable, animate]
---

# Anti-slop web design (notes, learned 14 Oct 2026)

## When to Use

Any website, landing page, preview redesign or page review for the user or his
clients, and whenever a page "looks AI-made".

My own map of what to use where when building a website that must not look
AI-generated. Sources are all from 14 Aug 2026 or later (The user's rule: no data
older than 2 months); dated list in `references/sources.md`. Ready-to-paste
prompts in `references/prompt-templates.md`.

## Gate (The user's rule)

**Before designing any website: visit Awwwards references (mandatory, every time).** See
`references/house-rules.md` "Mandatory for every website".

**The user's hard frontend rules beat everything** (top of `references/house-rules.md`): no horizontal scrolling,
no stroked cards, no translucent/opacity cards, no numbered cards, no claims or stats in the hero, no
testimonial showcase or reveal-on-scroll, no hero split into image + text halves, exactly one hero CTA.

**His AI-slop kill list and premium recipe apply to every site and app he builds** (20 named bans plus
premium moves: monumental sans, cutout over the type, one light with one real shadow, Swiss grid with
~60% empty space, one living hero moment; the old corner stats and glass dock are banned by the hard rules). Read the top section of
`references/house-rules.md` before the plan pass and put the bans in every build prompt.

**The user's own apps and tools take their dashboard theme** (palette, fonts, radius read live from
the running dashboard), not a direction I invent. See `references/house-rules.md` "Own apps".

When learning more design, use sources with real content (practitioners' own
essays and free books, research groups, free university courses, maker-written
case studies), not pages that just rank for the topic (listicles, agency blogs,
content farms). The user's rule.

**Study runs, done economically (The user: limits are tight):**
- One batched round of ~10 searches, then read the 10–15 best pages; save every
  extract to `~/.tensile/cache/scratch/<topic>/` with an `index.json` and re-read
  from disk instead of fetching again. Prefer the HTML version or abstract over a
  large PDF: one slow PDF extract can stall a run until it is killed.
- Write the notes as the next numbered file in `references/learning/` (dated sources
  list at the end, then a "what this changes in the user's work" section), and add a row
  to the Deep notes table below.
- Long studies run as one-shot cron jobs scheduled away from the outreach slots
  (13:30, 15:00, 19:30, 21:00, 23:30 IST), never in parallel with them, and never
  as many parallel subagents (that tripped the AI rate limit).
- Check the official vendor skill exists before writing your own notes on a library
  (`npx -y skills@latest add <org>/<repo> -l` lists them; GSAP's are installed).

Learning phase. **Never build or send a client site or preview without the user's
explicit permission.** Practice pages go in `~/.tensile/cache/scratch/design-lab/`.
When the user sends his own redesign / interaction rules, save them to
`references/house-rules.md`; they override everything in this file.

## What "AI slop" is

Defaults used without a reason. The model reaches for the same few looks on every
brief, so different businesses get the same page [A1][A2]. Two facts drive the
whole method:

1. **"Avoid a generic AI look" does not work.** It only swaps one default for
   another. Name the exact patterns to avoid, check what the first result used
   instead, and extend the list [A1].
2. **The fix is decisions, not bans alone.** Too few rules gives slop; too many
   gives safe, boring pages. Keep a human approval gate on direction [B1].
   Removing an ornament leaves space: fill it with scale, real content or a real
   picture, never with another ornament [S1].

## The tells (check every page against these)

From Anthropic's own calibration list [A2], plus the taste-skill house rules [S1]
and the Opus 5.5 designer guide [M2]:

- Warm cream ground (about #F4F1EA) + big serif + terracotta/clay accent (about
  #D97757). This is Claude's own look, so on a client page it is a tell.
- Near-black (#0B0B0B, #111) + one acid-green or vermilion accent.
- Broadsheet look: hairline rules, zero radius, dense newspaper columns.
- SaaS card kit: identical rounded cards, one radius everywhere, soft grey shadow
  rgba(0,0,0,.1), gradient washes, icon-topped feature cards in rows of three.
- Purple/indigo gradients, gradient text, glassmorphism, glows, blobs.
- Template chrome: tracked ALL-CAPS eyebrow over every heading, pill badge over a
  centred hero, "A · B · C" meta strings, "WORD — fragment" labels, monospace
  data labels, a "→" welded to buttons, decorative 01/02/03 numbering.
- One accented word in the headline (italic, coloured, underlined).
- Default fonts (Inter, Roboto, Arial) or a font declared but never loaded.
- Same fade-and-slide-up on every section, hover effects on every card.
- Vague copy: "Elevate your workflow", "Seamless. Powerful. Effortless."
- Big stat number + small label + gradient accent as the default hero.
- Launch tells: no custom domain, no favicon, a "Made with AI" or builder badge, no privacy or
  terms page, fake counters ("2,847 viewing now"), pill buttons, emoji icons.
- His named bans not covered above: sparkle icons, everything in a card, coloured left borders,
  pulsing green dots, a blur behind a split hero, Instrument Serif, dithered photos, sections fading
  on scroll, two-word sentences, the words "quiet" and "real", made-up stats. For a longer audit list
  (~100 tells by category: type, colour, surfaces, layout, components, imagery, icons, copy, motion) read
  claudiusararu/unslop-ui-skill `TELLS.md`.

Any of these is fine when the brief asks for it (the brief always wins [A2]).
They are slop only when nobody chose them.

## The method (do it in this order)

1. **Brief first.** Business, audience, the page's one job (call, book, visit),
   real content (services, prices, hours, phone, photos), constraints, likes and
   dislikes. A one-line prompt makes the model guess [B1][M1].
2. **Ground it in the subject.** Distinct choices come from the business's own
   world: its trade, materials, place, artefacts (menu, ticket, invoice) [A2][S1].
   For the user's clients: the salon's chairs, the garage's bays, the clinic's street.
3. **References, not adjectives.** "Premium" and "modern" mean nothing. Give 3–6
   reference images, each captioned with the ONE thing to take from it, plus a
   rough layout sketch [M1][M2].
4. **Plan pass, no code.** 4–6 named hex colours, 1–2 typefaces with roles, a
   type scale, an ASCII wireframe, alignment, 2–3 principles. Then review the plan:
   would a similar prompt land here anyway? Revise those parts and say why [A2].
5. **Named bans in the build prompt** (Opus 5.5 technique [A1]). See templates.
6. **Build the hero first**, check it in a real browser at 1440 / 768 / 390 / 360 / 320 wide,
   then the sections [M1][S1]. Write tokens to a DESIGN.md as you go so later
   sections stay consistent [M1].
7. **Separate builder and judge.** After building, run a hostile-critic pass:
   score it, list the 10 weakest decisions, fix only those [M2]. Then run the
   detectors (below). If no image-viewing tool is available, or `vision_analyze` answers with
   generic "I can't see the image" advice (it does on large Retina captures), review screenshots with
   `python3 scripts/vis.py "question" shot.png` (OpenAI vision; one shot per call, downscale
   Retina captures to <= 1600 px wide first with `sips -Z 1600`), and ask targeted questions
   ("transcribe the first 6 code lines; is any cut off at the left?") rather than "any bugs?".
   Crop close-ups at the element's true edges (points x backing scale): a crop that starts mid-panel
   reads as clipped text. Then confirm each claimed defect with DOM measurements. For close-ups (a logo, a hook, a
   letter), take a full screenshot at `deviceScaleFactor=2` and crop it with PIL using the
   element's viewport rect x2; CDP `captureScreenshot` clips taken from viewport rects after
   scrolling come back blank.
8. **Motion last, and little.** One orchestrated moment beats effects everywhere;
   motion that answers a click is welcome [A2]. Respect reduced-motion.
9. **Accessibility and real-journey pass:** contrast, focus states, keyboard,
   tap targets, forms with bad input, phone and desktop [M1][M2].
10. **Honesty:** never invent reviews, awards, prices or availability [M1]. Same
    rule as the outreach copy.

## Which skill to use where

One main style engine per page. Stacking design skills gives clashing rules
[M1][M3]. The user's rules beat every skill.

| Job | Use | Notes |
| --- | --- | --- |
| Any web design work | `frontend-design` (Anthropic, 3 Sep 2026) | Short, always-on thinking: subject grounding, the tells list, plan then review then build. |
| New marketing site, landing page, one-pager (main engine) | `design-taste-frontend` (taste-skill v2, 13 Oct 2026) | Strictest. `scripts/draw.mjs --sector <x>` deals a direction sheet; follow its 10-step run. |
| Redesign of an existing business site (free previews) | `redesign-existing-projects` + `design-taste-frontend` | Audit first. Keep the real logo, phone, services, hours and photos. |
| Scan a finished page for slop | `avoid-ai-design` detect + taste `lint.mjs` / `inspect.mjs` + `impeccable detect` | Commands below. Fix every P0 and FAIL. |
| Critique, polish, single-axis fixes | `impeccable` (v4.5.2) commands: critique, audit, polish, typeset, layout, adapt, clarify, bolder, quieter, distill | Use for review and refinement, not as a second main engine. |
| Motion and interactivity | `animate`, `find-animation-opportunities`, `review-animations` (Emil Kowalski) | After layout is final. |
| Client gives a mockup image | `image-to-code` | |
| Mood board or reference images | `imagegen-frontend-web` | Caption each image with what to take from it. |
| Design tokens file | `design-md` | |
| Client asks for one specific look | `minimalist-ui`, `industrial-brutalist-ui`, `high-end-visual-design`, `popular-web-designs` | Only on request. Never stack with taste-skill. |
| Older or overlapping, avoid by default | `design-taste-frontend-v1`, `gpt-taste`, `stitch-design-taste` | Superseded by taste-skill v2. |

## Deep notes: what to read when (studied 15 Oct 2026)

Long study notes in `references/learning/`, each with numbered sources (practitioners'
own writing, NN/g, GOV.UK, W3C, free courses, maker-written case studies). Read the
matching file before the job, not all of them.

| Job | Read |
| --- | --- |
| Starting any client redesign: the process, approval points, research without meeting the owner, 5 owner questions | `04-design-thinking.md` §4, §7 |
| Finding the site's idea (concept, not style); worked concepts for salon, garage, clinic, landscaper | `05-creativity.md` §2, §5 |
| What the first screen must answer, trust signals, WhatsApp/phone, prices, niche must-haves, legal display rules | `07-local-business-ux.md` (start with "The short version") |
| Hierarchy, spacing scale, grids, palette from the business's real world, OKLCH, shadows, photos | `02-visual-design.md` |
| Usability, mobile, forms and booking, accessibility numbers, microcopy; 50-item review checklist (also for auditing prospects) | `03-ux-usability.md` §8 |
| Interactive touches, motion timings and easing, reduced motion, signature interactions (before/after slider, booking drawer, price estimator) | `06-interaction-motion.md` §2, §4, §7 |
| Building it: intrinsic/fluid layout, broken-grid CSS, art-directed images, modern CSS, defensive CSS, speed targets, file structure | `08-web-craft.md` |
| Typography | `01-typography.md` (faces by role, pairing, Utopia scale tokens, tracking/leading, placement, loading, 20 mistakes) |
| Colour formula with real hex palettes, client style menu, vibe-coded ban list + launch checklist, poster moves, free design archives | `10-reels.md` (6 Instagram reels studied) |
| SaaS / dev-tool site with docs and a dashboard: studying reference sites, logo PNG -> SVG, previewing signed-in screens with a mock API, brand-mark visuals (orbit, before/after windows, flow), strict-CSP rules, page generator, example cards, key rows, per-key usage analytics (D1 counters + dashboard charts) | `../product-site-recipes.md` (in `references/`, not `learning/`) |
| Every page (26 Nov 2026: use always): image and type craft (one light, real contact/cast shadows, cutouts over type, blend modes, masks, perspective warps, retouching, exposure/WB/grade, matching a photo set) | `../craft/photoshop-design/SKILL.md` + its `references/`; Pillow tool `scripts/imgfx.py` (wb, tone, curve, denoise, sharpen, grain, vignette, dodgeburn, harden, shadow, warp, blend, palette; re-runs itself via `uv` if Pillow is missing) |
| Every page with motion (use always): curve and duration tokens, the full easing catalogue (sine to expo, back, circ, springs, bounce, elastic, steps), morphs (FLIP, View Transitions, clip-path, SVG path, @property gradients) | `../craft/motion-easing/SKILL.md` + its `references/` (curves catalogue, morphs, `tokens.css`); custom springs: `scripts/easing.py spring --stiffness N --damping N` |
| Scroll-based animation: CSS scroll/view timelines and support, GSAP ScrollTrigger (pin, scrub, snap, batch, matchMedia), Lenis, sticky scrollytelling, image sequences, NN/g scrolljacking rules, which tool when, worked sticky-card + scrolling-captions recipe (§9) | `11-scroll-animation.md` + GSAP's official skills `gsap-scrolltrigger`, `gsap-timeline`, `gsap-core`, `gsap-performance` |

Key lessons that change how I work:

- **Concept before style.** Find one true sentence about the business (e.g. a
  garage site as an honest job card, a landscaper's site drawn as a site plan),
  then let it set type, colour, layout, one interaction and the copy voice. Drop
  any concept that can't set all of them (`05` §5). A deliberate concept may break a
  house rule (a job-card garage can use typewriter type); a default may not.
- **Clarity floor beats creativity.** Phone, booking, prices, hours and normal
  navigation must work the way people expect, whatever the concept.
- **Evidence from the client's customers.** Mine their Google reviews for the words
  and worries; use those words in headings and FAQs (`04` §4).
- **Motion budget:** no entrance animation on every section; spend it on one
  interaction that does a job; UI transitions under 300 ms (`06`).
- **Time reality:** the full process is about 10–14 h per site (`04` §7). For the
  $40 free-first offer, ask the user how lean to go before building previews.

## Detector commands (all tested 14 Oct 2026 on a deliberately sloppy page)

```bash
T=~/.agents/skills/design-taste-frontend/scripts
node ~/.agents/skills/avoid-ai-design/scripts/detect.mjs page.html     # P0/P1/P2 tells
node $T/lint.mjs page.html                                            # source bans
node $T/inspect.mjs page.html --widths 1440,768,390 --out shots/      # real-browser measure + screenshots
sh ~/.tensile/skills/creative/impeccable/scripts/impeccable detect page.html   # incl. contrast
node $T/draw.mjs --sector restaurant                                  # direction sheet (sectors: health, hospitality, ecommerce, other...)
```

All four also accept a URL, so they can audit a prospect's live site too.

## Pitfalls

- Before changing a working page, copy index.html/styles.css/main.js to a backup folder
  outside the site root (e.g. `~/.tensile/cache/scratch/design-lab/<name>-backup`); a backup
  folder inside the root gets scanned by the detectors and doubles every finding.
- Use a named browser session (`session="redesign"`) for design checks. The default session is
  shared with the outreach cron jobs, and navigating or emulating a phone there breaks their run.
- Browser-harness tabs can report `document.hidden = true`, which freezes requestAnimationFrame and
  blocks any timer gated on visibility (live refresh, autoplay), so they look broken in tests. Call
  `cdp('Page.bringToFront')` and  `cdp('Emulation.setFocusEmulationEnabled', enabled=True)` before
  judging any animated or self-refreshing page. Also call `cdp('Network.setCacheDisabled',
  cacheDisabled=True)` before re-shooting after a CSS change: the first page of a new run can render
  with the cached old stylesheet, and vision then "confirms" defects you already fixed. Verify every
  claimed layout defect with computed styles/rects (`getComputedStyle(el).gridTemplateColumns`).
- "Header goes dark over dark sections" checks (`rect.top <= y && rect.bottom >= y`) break with a sticky
  curtain footer taller than the phone screen: its rect always spans the header line, so the header stays
  dark on every page. Count the footer only once `main.getBoundingClientRect().bottom` is above the header.
- Lenis `scrollTo(el)` already subtracts the html `scroll-padding-top`; adding a header offset as
  well (or a section `scroll-margin-top`) lands anchors a header-height too low.
- Live pixel effects over photos: draw the full-resolution photo and put blocks/particles on top.
  A photo downsampled to cells and scaled back up reads as blur (The user rejected it).
- Pinned scroll scenes: scale the pinned object to fit the screen (`scale: var(--fit)`, computed in
  JS from the height left after the caption, and from a fixed design width on phones). Otherwise
  the card is cut off on short laptops and phones.
- Screenshots right after an instant scroll can catch reveal transitions half-faded; wait ~1 s.
- A fade-in keyframe ending at `opacity: 1` overrides a layer's own low `opacity` (a .07 tint band rendered as solid colour). Give tints `fill-opacity`/rgba and let the animation own `opacity`.
- GPT Image runs: before a batch, one test call; a 429 `credit_balance_exhausted` is not billed and can't be retried, so stop and ask the user to top up. Keep a reusable `gen.py` (generate + edit, logs every call to calls.log) and run parallel jobs from a .sh with `background=true, notify=true`. For a before/after pair (intact vs broken part), generate one and make the second with `/v1/images/edits` from it: framing stays identical (mean pixel diff ~4 on unchanged areas), so a crossfade reads as the object changing.
- Placing hotspots/targets on generated photos: `vision_analyze` refuses coordinate questions. Find a uniquely coloured object with a PIL HSV mask centroid; for the rest, draw a labelled 10% grid with PIL and ask `scripts/vis.py`.
- Snow/particles over a hero photo read as "dust" to reviewers when scattered across the sky. Keep them to the band where the scene has wind (ridge, cloud sea), draw short streaks along the motion, and fade them out toward the copy.
- Real product UIs inside a generated photo: never let the image model draw the UI. Ask it (an edit of
  the approved scene) for screens that are "flat, uniform, pure green (#00FF00) edge to edge, crisp
  bezels", find each screen as a connected green component, take its corners (min/max of x+y and x-y),
  warp real browser screenshots in with PIL `Image.PERSPECTIVE`, grow the mask 2px, damp white UIs to
  ~0.65 brightness with a warm tint, blur 0.45px, add a soft glow and grain, and desaturate leftover
  green spill (keep the script as `composite.py` next to the source images). Ask the edit for any wall
  text with the exact strings; gpt-image-2.6 spelled ML terms and formulas correctly. A later
  time-of-day edit must say "keep the four green screens unchanged", then composite again.
- Screens in a wide hero photo are too small to read: add annotation polygons from the same corner
  coordinates (mapped through the object-fit: cover crop in JS), small mono tags, and a hover/tap card
  with the full screenshot and a leader line; size the card from the room above the screen so it never
  runs under the header on 1280x720.
- SVG charts in a hero: size the viewBox from the measured container (ResizeObserver) so labels stay real px, then probe each label's `getBBox()` end against the next riser at 320/375; drop a segment and shrink labels below ~560/400 px wide.
- Name JS state classes `is-*` (`is-back`, `is-out`). A plain state class (`back`) collided with the
  footer's `.back { position: sticky; padding }` and silently shifted the whole story section.
  When a scene's numbers look wrong, list `main > *` with offsetTop + computed position first.
- IntersectionObserver never fires for an element hidden by its own `clip-path: inset(... 100% ...)`
  (zero visible area), and probe elements drift after fonts load or get skipped on fast scroll.
  Reveal clip-path elements from a scroll check instead: `getBoundingClientRect().top < 0.92 * innerHeight`.
- A sticky full-screen background inside a section with a negative margin-bottom spills past the
  section's end and shows through the next section's rounded corners: give that section `overflow: clip`.
- Edit a working page with a Python script of exact-match replacements that exits unless each old
  string matches exactly once, run after a backup; a half-applied edit is worse than none. Guard
  "removed" checks with word boundaries (`re.search(r'\.ch\b', css)`), since a bare `'.ch' in css`
  also matches `.chip` and aborts the script.
- GPT Image transparent cutouts carry a baked soft shadow/halo in the alpha channel that reads as
  a glow on the page. Harden alpha before exporting (`a<70 -> 0, a>200 -> 255`, linear between, then
  a 3px MinFilter to pull the edge in) and re-sync every `<img>` width/height after re-cropping.
- The browser-harness Chrome renders with SwiftShader (software GPU): a full-viewport canvas redrawn every
  frame drops to ~8 fps there while idle pages hit 60. Judge canvas cost by the JS time, not that frame rate;
  still keep big canvases cheap (dpr <= 1.5, soft effects like steam at half resolution, redraw only while moving).
- GPT Image calls at quality high take 1-3 min and this network drops some (reset/timeouts). Use a 600 s
  timeout, max 3 parallel, and count only delivered images; tell the user dropped requests may still be billed.
  Generate one test image before spending the rest of a budget. Transparent cutouts: send
  `background: "transparent"` + png and describe ONLY the isolated object (any backdrop in the prompt
  overrides the parameter); restate one shared look (hanger, light, lens, scale, hook at top centre)
  in every prompt of a set so the pieces line up on the page.
- Fly-through-a-letter reveal (huge word, image behind, ivory overlay with `mix-blend-mode: screen`):
  a transformed element becomes its children's offsetParent, so the letter's offsetLeft is already
  relative to the word; aim at the glyph's ink centre (canvas `measureText` actualBoundingBox) and
  translate that point to the screen centre while scaling, or the zoom lands in the gap next to it.
  Measure with layout offsets inside the pinned box, never getBoundingClientRect (it changes with scroll).
- Pinned scroll stages: one JS loop writing unitless `--p/--e/--v` (0..1) onto sections, and CSS
  `clamp(0, (var(--p) - a) / len, 1)` sub-ranges driving transforms and clip-paths, keeps each
  section's transition in CSS and cheap. A photo that "grows out of" a small UI element (chat
  thumbnail) works best as a full-screen layer clipped to that element's live rect.
- Sticky card beside scrolling captions: stage `overflow: clip`, never `hidden` (it kills sticky).
  Full recipe in `references/learning/11-scroll-animation.md` §9.
- Autoplaying muted video that works in Safari/iOS too: set `v.muted = v.defaultMuted = true;
  v.playsInline = true` as properties (plus `muted playsinline webkit-playsinline` attributes); call
  `play()` from an IntersectionObserver and push rejected videos to a pending list that replays on the
  first `pointerdown/touchstart/keydown/click` (capture, passive) and on `visibilitychange`; on a video
  `error` from an `.av1.mp4` source, switch to the `.mp4` H.264 file and replay (`canPlayType` can say
  "probably" and still fail). Test the blocked path by overriding `HTMLMediaElement.prototype.play` to
  reject until a pointerdown via `Page.addScriptToEvaluateOnNewDocument`.
- Python slice edits (`s[s.index(A):s.index(B)]`): search the end marker AFTER the start
  (`s.index(B, i)`); if B also occurs earlier, the slice inverts and silently duplicates a block. Run
  `node -e "new Function(fs.readFileSync(f,'utf8'))"` and check line counts after every JS edit.
- Hero transforms driven by entry progress `(vh - top)/(vh + h)` start at ~0.5 when the page loads, so the hero
  part is already shifted and overlaps the copy. Drive hero/page-hero motion by exit progress
  `clamp(-top/height, 0, 1)` (a separate `--q`).
- Small source product photos (500 px): Real-ESRGAN ncnn macOS binary (`realesrgan-x4plus`, run with `-m models`
  from its folder) blended 60/40 with a Lanczos upscale stays faithful; reuse the rembg alpha from the original,
  upscaled, rather than re-segmenting. `vision_analyze` refuses frame contact sheets; use `scripts/vis.py`.
- To check a 3 s intro, poll `cdp('Page.captureScreenshot', format='jpeg', quality=45)` in a loop with the
  page's class list in the filename; `capture_screenshot()` is too slow to land mid-transition.
- Photos sized larger than their card (`inset: -4%; width: 108%` for pointer parallax) get capped by a
  global `img { max-width: 100% }` reset, so they sit shifted left and the card background shows on the
  right. Give such images `max-width: none; max-height: none`, then probe the image rect against the
  frame rect (all four gaps must be negative) at 1440/390/320 and with the pointer in a far corner.
- Centre product cutouts in cards by their alpha-weighted centroid (re-pad the canvas so the centroid
  is the middle) and place them `position: absolute; inset: X%; object-fit: contain`; flex centring of
  a bbox-cropped cutout still looks off because the shape's mass is not the box centre.
- Decorative overlays on photo cards (a diagonal glass streak, a progress bar inside the frame) read as a
  "strap"/defect to the user. Keep card glass to one faint top-left highlight; put progress outside or drop it.
- Homebrew ffmpeg has no WebP encoder; use `~/.tensile/tools/ffmpeg-9.0.1-darwin-arm64/ffmpeg -c:v libwebp`.
- taste `lint.mjs` flags `mask`/`radial-gradient` used for zigzag, scallop and notch edges and dot
  leaders as gradients. Add `/* taste-skill-ignore */` on those lines only.
- taste `inspect.mjs` treats any small text above a heading as an eyebrow, even a folder note.
  Put such notes after the content.
- Curtain footer: wrap only the last section + footer in one wrapper (footer `position: sticky;
  bottom: 0; z-index: 0`, last section `z-index: 1` with a solid ground), or the inspector reports
  the footer pinned and covered across the whole page. The reveal itself still trips
  `covered-text`; run with `--allow covered-text` and say so.
- Preview for the user's phone: `python3 -m http.server 5173 --bind 0.0.0.0` (background) and give
  `http://<ipconfig getifaddr en0>:5173` plus localhost.

- Watching a video (The user sends Instagram reels to learn from): `yt-dlp --write-info-json`
  (installed with `uv tool install yt-dlp`) downloads public reels without login; read the
  caption/uploader/date from the info JSON. ffmpeg `fps=2` frames, tile 8 per sheet
  (`tile=4x2`) for the overview, then pull the key moments at FULL resolution
  (`-ss <t> -frames:v 1 -vf crop=...`, `vstack` 4 into one image): 360px sheets can't read
  UI text. Speech: `uv run --with faster-whisper --with numpy` on raw f32 audio
  (`ffmpeg -f f32le -ac 1 -ar 16000`), because faster-whisper's own decoder crashed on wav
  with the installed PyAV; an empty transcript means music only.
  Report a site-concept reel as: the beats in order, the one idea worth stealing, what's
  weak (placeholder content, unreadable text, an intro that hides prices/search), and how
  we'd build it (scroll-driven, see `11-scroll-animation.md`). Append it to `10-reels.md`.

- Vite + React SPA with case-study URLs: prerender every route at build time (`vite build --ssr
  src/entry-server.tsx` + a small node script that renders each route into `dist/<route>.html`,
  writes sitemap.xml, robots.txt, llms.txt) and hydrate. Vercel `cleanUrls: true` serves
  `/work/x` from `work/x.html` and 404.html with a real 404. Tag the root with the page key and
  only hydrate when it matches `location.pathname`; `vite preview` falls back to index.html for
  unknown paths and causes React error #418 otherwise.
- Hidden-until-revealed content (a chat that plays out on tap) must still be in the static HTML
  for crawlers: render it all, then hide unsent bubbles with `hidden="until-found"` set from the
  client (React 19 can't render that attribute value). A `beforematch` listener opens it all.
- Lenis: after a client-side route change, call `lenis.resize()` before `scrollTo`, or it clamps
  to the old page height and lands short.
- Two copies of the same skill name: `frontend-design` lives in
  `~/.tensile/skills/creative/`; the `npx skills` ones live in `~/.agents/skills/`.
  Update with `tensile skills update` and `npx -y skills@latest update -g`.
- `npx skills add ... -g -y` prints "PromptScript does not support global
  install" errors. Harmless; the files still land in `~/.agents/skills/`.
- `impeccable` launcher came without execute permission. Run it with `sh` or
  `chmod +x scripts/impeccable scripts/bin/*/impeccable`.
- taste `inspect.mjs` needs Node 22+ and Chrome (found at /Applications/Google
  Chrome.app; set CHROME_PATH if not).
- taste-skill bans every gradient, shadow and thin rule; `frontend-design` allows
  them when chosen. When they disagree, follow the main engine for that page and
  the user's rules above both.
- Images: use the client's own photos and logo for previews. Any found image must
  be licensed for use. Technical/dev-tool sites use the tools' real brand marks and
  diagrams built from them, not generated photos (`references/product-site-recipes.md` §4).
- Grid tracks declared `1fr` grow to the min-content of a `pre`, `code` or nowrap key field and push
  the page wider than a phone. Use `minmax(0, 1fr)` for single-column breakpoints and give grid
  cards `min-width: 0` (also nested `display: grid` cards: their own columns need `minmax(0, 1fr)`).
- Cards in a grid row stretch to the tallest card (`align-items: stretch`), and a card that is itself
  `display: grid` then spreads its rows over the extra height, so text and buttons float apart. Give
  card grids `align-content: start` (or the row `align-items: start`).
- Browser `js()` calls on the same page share one global scope: a top-level `const s` in a second
  call throws "already declared". Wrap multi-statement snippets in `(() => { ... })()`.
- A site behind login: review the signed-in screens too, through a mock API server
  (`references/product-site-recipes.md` §3); a static server only ever shows the signed-out view.
- Strict CSP drops inline `style=""` attributes and `data:` images; see recipes §5 before using either.
- `write_file` refuses to overwrite a file not fully read this session; for a planned full rewrite,
  back up the folder first, delete the file, then write it.
