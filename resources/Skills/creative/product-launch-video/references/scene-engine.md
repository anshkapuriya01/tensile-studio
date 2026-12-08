# HTML scene engine: rules that survive art-direction QA

These are the defects strict vision QA kept finding in `scenes/<x>/scene.js`, each as a rule plus the reason.

## Frame loop

- **The render.mjs static server must read the file before calling `writeHead`.** If it writes the headers first, any 404 (e.g. a missing B-roll manifest or frame) throws ERR_HTTP_HEADERS_SENT and kills the render.
- **Let the scene render before the B-roll exists.** Fetch `manifest.json` with a fallback to `{}`, and draw a labelled placeholder for missing clips. Layout stills and QA can then start while the clips are still being picked.

- **Set `display` for every shot before calling any shot's `update()`.**
  - Overlapping shots measure each other, e.g. a logo flying into the next page's nav.
  - A rect measured on a not-yet-shown shot is all zeros.
- **Give overlapping shots an explicit `z-index`.**
  - A shot later in the DOM paints over an earlier one.
  - An opaque light page started early will hide the title card's exit transition.
- **Reset every piece of global overlay state when no shot or caption claims it.**
  - Examples: the caption class, the scrim, the grain.
  - Stills and video render sequentially in one page, so stale state leaks onto later shots. In one case a dark caption scrim greyed out the end card.

## Captions

- **Draw the scrim only for captions flagged `scrim`** (B-roll and busy UI). Use `#cap.scrim:not(:empty)::before`.
  - Use an eased gradient: 0, .18 at 30%, .5 at 65%, .7.
  - A linear gradient bands visibly on flat colour.
- **Keep trailing punctuation outside the accent span.** An orange "GitHub." or "project," looks careless.
- **Split a long VO line into two captions at the word time of the second sentence, not at the shot cut.** Otherwise the caption lags the voice by up to 0.5 s.
- **Mask scrolling lists before they reach the caption band.**
  - Use `mask-image: linear-gradient(... #000 calc(100% - 420px), transparent calc(100% - 250px))`.
  - Text over text is unreadable even with a scrim.

## Layout

- **Lay out kinetic phrases as one inline flow of `<span>`s and animate the inner spans.**
  - Absolute `left` per word gives uneven word gaps.
- **Put a monospace sentence-final period in its own span with `margin-left:-.32em`.**
- **Clip scrolling content inside its own `overflow:hidden` viewport under a header with a higher `z-index`.**
  - Translating a list freely draws it over the header.
- **Move the inner text, not the clipping box.**
  - Translating the masked element itself slides the text over its own heading.
- **Render a typed input as a `<span>` with the caret inline after it, not as `<input>` plus a measured caret.**
  - Canvas text measurement drifts from the input's real metrics.
- **Hide empty result panels (`display:none`) until their content arrives.**
  - Reserved min-heights read as an unfinished blank card.
- **Anchor corner tags to the corners** (`left/right/top/bottom`, `transform:none`), not to their centres.
  - Centre-anchored tags of different widths look misaligned.
- **Keep chrome consistent across a section.**
  - If the nav bar is on one light shot, put it on all of them except the end card.
- **Centre text beats horizontally** and keep the block near the vertical centre. Left-aligned ragged blocks look unbalanced in a centred film.
- **A push-in must keep the subject and its context in frame.**
  - Compose the typing beat as a centred mark plus a big field, rather than zooming into a header bar that leaves most of the frame empty.

## Transitions

- **Whip and zoom between shots, with a tail on the outgoing shot.**
  - When a shot is created with `tr: 'whip'|'zoom'` and starts exactly at the previous shot's end, give the previous shot `tail = TR` (about 0.24 s) and keep it visible until `end + tail`.
  - Incoming whip: translateX from 55% of W with blur 26 px down to 0. Outgoing: slide -30% with blur.
  - Without the tail, the incoming shot slides over black.
- **Drive energy from global FX lists, not per-shot code.**
  - Keep `FLASH`, `SHAKE` and `PUNCH` lists of `[t, amount]` and apply them in `renderFx(t)` to a `#world` wrapper and a `#flash` div.
  - Fire them on slam words, the reveal and montage cuts. The mixer can place impacts and whooshes at the same times.
- **Keep every shot moving.** Apply a slow push or drift to every camera. Parallax the background grid with `-lt*40px`. Make counters, typing and floating props time-based. A held still reads as dead in an "energetic" brief.

- **Zoom-through:**
  - Put the blur on an unscaled wrapper. CSS `filter` applies before the element's own `transform`, so a 3 px blur on a 140x-scaled camera becomes a 400 px smear.
  - Centre the target early (translate on `k^0.7`, scale on `k`).
  - Start the scale from 1.0 so there is no jump.
- **Brand card into the nav logo:** do a FLIP of the real logo.
  - Measure the title logo's rect and the nav logo's rect.
  - Translate and scale the logo uniformly from one to the other, and shift its colour to the accent.
  - At the same time, fade and shrink the card toward the same point.
  - Keep the nav logo hidden until the flying one lands.
  - Do not shrink an empty card with non-uniform scale; it lands as a squashed blob.

## B-roll in the scene

- **Grade per shot with a CSS `filter` option on `broll()`** (e.g. `saturate(.55) sepia(.18)` to kill RGB LEDs), alongside the ffmpeg grade.
- **Use `origin` + `push` to crop distractions** such as hot bokeh streaks or lamp arms.
- **Lift crushed close-ups** (`brightness(1.3) contrast(.92)`). The subject must be the brightest readable thing.

## Defects from the 2-min film (launch-video-2)

- **Scope scene CSS away from site classes.** site.css has `.light { background }`; putting `light` on the full-frame HUD painted an opaque sheet over every light shot (P0, ~40 s of blank frames). Use `.shot.light` and unique overlay class names (`onlight`).
- **`appear()` overwrites `transform`.** An element placed with an inline `transform: scale(1.82)` rendered at 1x. Put such base transforms in `data-base`, which appear/slamIn prepend.
- **Split captions at theme cuts.** When a VO line spans a cut between dark B-roll and a light page, split it (`split`, `until`, `start`) so the dark scrim never runs onto the light page. Start the next caption after the incoming whip finishes (start + 0.24 s).
- **Hide the HUD on shots with the site nav**, which it overlaps. Pick the active shot for HUD and grain only after its whip-in completes.
- **Never scale a full-bleed card below 1.0** with a breathing animation; it reveals the black stage edges.
- **Keep a beat filled.** If a scene swaps content (ladder -> big number), slam the new content within 0.3 s; an empty frame for over 1 s reads as broken.
- **Put 3D props behind UI windows** (z-index) and in empty corners; they otherwise cover table headers and touch the nav button.
- **render.mjs: read the file before `writeHead`**, or a single 404 crashes the server with ERR_HTTP_HEADERS_SENT.
- **The vision tool is unreliable for layout QA.** Brief QA children to confirm overlaps by measuring the DOM in Playwright and sampling pixels; that is how the real P0s were found.
