---
name: premium-motion-transitions
description: Use when building screen/page transitions, shared-element morphs, motion curves, or premium button/hover effects. Pattern catalog + motion-graph theory + working code.
---

# Premium Motion & Transitions

The "art" layer on top of `animate` (Emil Kowalski's craft rules — gate, purpose, durations for everyday UI). This skill covers what makes motion feel *premium*: screen-to-screen transitions, shared-element morphs, motion graphs (value/speed curves, springs), choreography, and showpiece micro-interactions for buttons and components.

Load the references for code:
- `references/motion-graphs.md` — reading value/speed graphs, the curve library (exact cubic-beziers), springs, generated `linear()` spring curves, overshoot/anticipation, GSAP ease mapping.
- `references/screen-transitions.md` — catalog of ~22 view/page transition patterns with code (View Transitions API, Motion, GSAP Flip, clip-path, SVG morph, overlays).
- `references/component-patterns.md` — premium buttons, hovers, tabs, toggles, morphing controls, text effects.
- `templates/motion-lab.html` — single-file working demo of the core patterns (curve graphs, buttons, spring tab pill + shared-axis panel, accordion, card→detail VT morph, circular theme reveal, multi-layer/SVG-curve/fade-through wipes). Copy pieces from it; show it to clients/the user as a pattern menu.
- `scripts/spring_linear.py <zeta> [stops]` — prints a CSS `linear()` spring curve; run it instead of hand-typing stops.

See also `direct-manipulation-ui` for physics-driven transition specs: the room-to-room fly-through (zoom-compensated frame blending plus radial zoom blur), the tile-flip mosaic's ripple spreading from the click point, and the bookshelf-to-spread glide of one book into a detail spread as a shared element.

## Workflow

1. **Gate with `animate`** (frequency + purpose). Frequent UI stays ≤250ms and quiet; only rare/brand moments get editorial transitions.
2. **Pick the pattern** with the decision tree below, then pick tool (table below) based on the project's stack — reuse existing motion tokens.
3. **Start from code, not a blank file:** copy the closest block from `templates/motion-lab.html` or the references; take curves only from `references/motion-graphs.md` (never invent beziers).
4. **Ship the guards with it:** feature-detect `startViewTransition`, `prefers-reduced-motion` variant, hover gating, unique `view-transition-name`s.
5. **Verify in a real browser before reporting done** (browser_exec, named session):
   - Make the tab visible first: `cdp('Page.bringToFront')` + `cdp('Emulation.setFocusEmulationEnabled', enabled=True)` — hidden tabs abort view transitions (`InvalidStateError`) and freeze WAAPI so `.finished` never resolves, which looks like your code is broken.
   - Install `window.__errs` listeners for `error` + `unhandledrejection`, click each trigger via `js(...)`, wait longer than the animation, then assert end state (classes, text, overlay removed) and zero errors. Pointer-position effects need `dispatchEvent(new MouseEvent('click',{clientX,clientY,bubbles:true}))`.
   - `capture_screenshot()` (it overwrites one path — inspect each with vision_analyze before taking the next) to confirm the end state has no ghosting/broken layout.
   - For feel, recommend the user scrub at 10% in DevTools → Animations; you can't judge feel from code.

## The mental model: motion is a graph

Every animation is a **value-over-time curve**. Premium vs. cheap is almost entirely the shape of that curve.

- **Value graph** (position vs time): steep = fast, flat = still. A premium entrance is steep at the start and has a long flat tail ("fast out, long settle").
- **Speed graph** (velocity vs time): the derivative. A good ease-out is a tall spike at frame 1 that decays smoothly to zero. A linear move is a flat plateau with hard cliffs at both ends — that is what reads as "robotic".
- **Influence** (After Effects term) = how far the bezier handle reaches. High influence (70–90%) on the landing keyframe = that long luxurious settle. Premium motion design usually uses ~80–100% incoming influence on the end key and low (0–33%) outgoing on the start.
- Nothing in the real world starts or stops instantly, and nothing moves at constant speed — except things that are *meant* to feel mechanical (marquees, progress, loaders → linear).

Premium signature = **asymmetric exponential curves**: `cubic-bezier(0.16, 1, 0.3, 1)` (expo-out) / `cubic-bezier(0.87, 0, 0.13, 1)` (expo-in-out). Weak built-ins (`ease`, `ease-in-out`) are the #1 tell of amateur motion.

## Choosing a screen transition (decision tree)

Ask in order; take the first match (Material motion system, extended):

1. **Does a persistent element survive the change?** (card → detail, thumbnail → lightbox, FAB → sheet, search pill → search page, button → modal)
   → **Container transform / shared element.** The element morphs position+size+radius; content crossfades inside it. This is the single most premium transition — use it whenever it applies.
2. **Is there a spatial/navigational relationship?**
   - Peers in a sequence (onboarding steps, carousel, tabs, pagination) → **Shared axis X** (direction-aware: forward slides left, back slides right).
   - Vertical sequence (stepper, feed, sections) → **Shared axis Y**.
   - Parent ↔ child (list → settings page, drilling in) → **Shared axis Z** (new scales up from 0.8–0.92 + fade; old scales up to 1.1 + fade; reverse on back) or **iOS push** (new slides over from right, old shifts −30% with dim).
3. **Unrelated destinations** (bottom-nav tabs, account switch) → **Fade through** (old fades out fast ~90ms, new fades in + scales 0.92→1). Never slide — it falsely implies swipeable siblings.
4. **Something enters/leaves over the current screen** (dialog, sheet, menu) → **Fade + scale** from 0.95 (modal centered; popover from trigger) or **sheet slide** with the background scaling to ~0.94 and rounding corners (iOS card-modal "push back").
5. **Brand/storytelling moment** (portfolio project open, page change on an agency site, intro → site) → **Editorial transitions**: curtain/overlay wipe, multi-layer reveal, SVG curve wipe, clip-path circle from the click point, image-expands-to-hero, split-text line reveals. These are allowed to be long (700–1400ms) because they are rare and *are* the content.

## Ten principles that make it feel premium

1. **One hero per transition.** Pick the single element the eye should follow; everything else is supporting (fades, small shifts). Two competing motions = chaos.
2. **Continuity over cuts.** If an element exists in both states, it must travel — never fade out and fade in again (the "header slides out just to slide back in" bug). Give it a `view-transition-name` / `layoutId` / `data-flip-id`.
3. **Exponential, asymmetric easing.** Enter with expo/quint-out; move on-screen with expo-in-out; exit with a quick accelerate (exits are 20–35% shorter than entrances).
4. **Choreograph, don't synchronize.** Outgoing content leaves first (~90–150ms), the container moves, incoming content arrives last. Stagger groups 30–80ms (cap total stagger ~400ms; for long lists stagger only the first ~8).
5. **Small distances.** Content shifts 8–40px, scales from 0.92–0.97, not from 0. Big distances are for containers and overlays only.
6. **Mask, don't fade, text.** Premium text reveals slide lines up from behind an `overflow:hidden` mask (or clip-path inset). Fading text in place is the generic version.
7. **Add depth cues during motion:** a touch of blur (2–8px) on fast-moving/crossfading layers, a dim scrim on what's going behind, a slight scale-down on the receding layer. Blur hides crossfade ghosting.
8. **Direction carries meaning.** Forward = left/up/in, back = right/down/out. Reverse transitions must mirror (set a transition *type* / direction flag).
9. **Interruptible & physical for gestures.** Anything draggable uses springs with velocity hand-off and rubber-banding past bounds (resistance ≈ `offset * 0.55` falloff); release projects momentum (`v * 0.2s`) to choose the snap point.
10. **Restraint.** Premium sites animate *less* than template sites. Rare moments get spectacle; frequent UI stays fast (≤250ms) and quiet. Always ship `prefers-reduced-motion` (swap movement for opacity).

## Timing cheat sheet

| Thing | Duration | Curve |
| --- | --- | --- |
| Press / hover feedback | 100–180ms | ease-out quart |
| Small component state (toggle, tab pill) | 200–300ms or spring 0.3s bounce 0–0.15 | expo-out / spring |
| Shared axis / fade through screen change | 300–400ms (old out 90ms) | emphasized / expo-in-out |
| Container transform / hero morph | 400–550ms | expo-in-out or spring 0.45s bounce 0.1 |
| Sheet / drawer | 400–500ms | `cubic-bezier(0.32, 0.72, 0, 1)` |
| Editorial page wipe (cover + reveal) | 700–1400ms total, split in two halves | expo-in-out / power4 |
| Text line reveal | 600–1000ms per line, 60–100ms stagger | expo-out |
| Exit | ~70% of the entrance | accelerate (ease-in only on exits that leave the screen) |

Mobile: ~20–30% shorter than desktop (smaller travel distance). Large travel = longer duration; scale duration with distance.

## Tool choice for transitions

| Need | Tool |
| --- | --- |
| SPA route change / DOM swap, shared element, zero deps | **View Transitions API** `document.startViewTransition` (Chrome/Edge 111+, Safari 18+, Firefox 144+); always feature-detect |
| MPA (separate HTML pages, e.g. static portfolio) | **Cross-document VT**: `@view-transition { navigation: auto; }` on both pages, same origin |
| React, interruptible, gesture-driven, shared layout | **Motion** `layout` / `layoutId` / `AnimatePresence` |
| Complex DOM reparenting, timelines, scrubbing | **GSAP Flip** + timelines (GSAP is free incl. plugins since 2025) |
| Next.js App Router | `next-view-transitions` or React's `<ViewTransition>` (canary/experimental channel — check current status) |
| Astro | `<ClientRouter />` + `transition:name` |
| WebGL distortions (displacement, liquid, ripple between images) | three.js / OGL shader with a displacement map; only for hero/portfolio moments |

VT caveat: it's a snapshot — non-interruptible and blocks pointer events during the run. Keep VT ≤ 500ms for UI; use Motion/GSAP when the user may interrupt.

## Pitfalls (learned)

- `view-transition-name` must be **unique on the page at snapshot time** — set it only on the clicked card (inline style before `startViewTransition`, removed after) or use `view-transition-name: match-element` / per-item names.
- Shared elements with changing aspect ratio stretch: put `object-fit: cover; height:100%` on `::view-transition-old/new(name)` and let the group animate size, or use Motion `layout="position"` on the inner image.
- Default VT group uses the old/new crossfade with `mix-blend-mode: plus-lighter`; for solid shapes that look ghosty, give old `animation: none; opacity: 0` and let new fill.
- Animating `clip-path` needs the same number of points in both polygons; `circle()` / `inset()` are cheaper and safe.
- Line-mask text reveals break on resize — re-split on resize (SplitText `autoSplit`) or use `clip-path: inset(0 0 100% 0)` on the line.
- Scroll position: on route change, scroll to top *inside* the update callback, or the old snapshot jumps.
- Fixed headers inside a VT root slide with the page — give them their own `view-transition-name`.
- Test transitions at 5–10× slow-mo (DevTools → Animations panel → 10%) — ghosting, double-motion and jumps are invisible at full speed.
- In production, skip VT when `document.hidden` (it throws `InvalidStateError`), and never `await` WAAPI `.finished` for critical state changes without a fallback — background tabs pause the animation timeline (see Workflow step 5 for testing).
- Animating SVG `d` with WAAPI (`{d: 'path("...")'}`) works in Chromium; for Safari/Firefox reliability use GSAP `attr:{d}` or MorphSVG.
- Sticky/glass headers over scrolling content: use an opaque background (or ≥97% plus blur). Semi-transparent bars let scrolled headlines and numbers bleed through behind the title, which reads as a rendering bug in screenshots.
- Bar/meter rows that can go negative: render no bar for ≤0 (or use a centered zero axis), never a minimum-width stub. Identical stubs for −2 and −48 make the chart lie. Also keep every bar growing from the same origin, so a mirrored bar doesn't show up as a lone dot at the far end.
- Comparison labels like "beats X by N%" break when the baseline is near zero or negative (they produce "2515%"). Below a small baseline, show both raw values instead.
- Reduced motion: `@media (prefers-reduced-motion: reduce) { ::view-transition-group(*), ::view-transition-old(*), ::view-transition-new(*) { animation-duration: .01ms !important; } }` or swap to a 150ms crossfade.
