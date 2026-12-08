# Scroll-based animated websites (studied 16 Oct 2026)

Sources: official docs and practitioners' own writing (Chrome for Developers, MDN, Josh
Comeau, GSAP's own docs and official skill, Lenis README, The Pudding, NN/g research, Codrops
maker tutorials, CSS-Tricks). Dated list at the end. Tools installed: GSAP's official
skills `gsap-core`, `gsap-timeline`, `gsap-scrolltrigger`, `gsap-performance`
(`~/.agents/skills/`, greensock/gsap-skills, 21 Apr 2026).

## 1. The two kinds of scroll animation

- **Scroll-triggered:** scrolling past a point starts a normal timed animation (fade a
  block in once). Time still drives it. IntersectionObserver, or GSAP `toggleActions`.
- **Scroll-driven (scrubbed):** scroll position IS the timeline. Scroll down and it plays,
  scroll up and it rewinds [1][3]. Progress bars, parallax, pinned stories, image sequences.

Pick per effect. Content entrances are triggered (once). Storytelling scenes are driven.

## 2. Native CSS scroll-driven animations (no library)

The newest and fastest option. The animation runs off the main thread, so it stays smooth
even when JavaScript is busy [1][11]. Tokopedia cut up to 80% of the scroll code and CPU use
while scrolling fell from 50% to 2% after moving to it [10].

Two timelines [1][2][3]:
- `animation-timeline: scroll()` maps the whole scroll of a container (default: nearest
  scroller; `scroll(root)` = the page) to 0-100%. Use: reading progress bar, page-wide effects.
- `animation-timeline: view()` tracks one element's trip through the viewport. Use: reveals,
  parallax on an image, anything tied to "this thing is on screen now".

Ranges decide when inside that trip the animation runs [1][3]:
- `cover` = first pixel enters until last pixel leaves (default)
- `contain` = while fully visible; `entry` = while entering; `exit` = while leaving
- percentages pick exact points: `animation-range: entry 25% cover 50%`
  (starts a quarter of the way in, done when the element is mid-screen) [1][3].
- one keyframe set can use several ranges by naming them inside the keyframes [1].

```css
@keyframes reveal { from { opacity: 0; clip-path: inset(0 60% 0 50%); } to { opacity: 1; clip-path: inset(0); } }
.reveal-img { animation: reveal linear both; animation-timeline: view(); animation-range: entry 25% cover 50%; }

@keyframes grow { from { transform: scaleX(0); } }
.progress { transform-origin: left; animation: grow linear both; animation-timeline: scroll(root); }
```
(The image-reveal and progress-bar patterns are from Chrome's guide [1][11].)

Useful details:
- **Easing still works.** Any timing function applies, and `linear()` gives spring-like curves
  on scroll [3].
- **Animate one element from another element's position:** name the timeline with
  `view-timeline: --x` on the tracked element. Declare `timeline-scope: --x` on a shared
  ancestor so a sibling can use `animation-timeline: --x` [3].
- **JavaScript version:** `el.animate(keyframes, { timeline: new ScrollTimeline({ source }) })`,
  or `new ViewTimeline({ subject })` with `rangeStart`/`rangeEnd` [1][11].
- **Duration:** use `animation-duration: auto` (or leave it out). The scroll range is the duration.

**Browser support (caniuse, Oct 2026)** [4]:
- Chrome/Edge 115+, Safari and iOS Safari 26+, Samsung 23+: supported.
- **Firefox: not by default** (up to 161).

So treat it as progressive enhancement. Wrap it in `@supports (animation-timeline: view())`
and make sure the page reads fine without it. Use a JavaScript fallback only where the effect
carries meaning. Bramus's polyfill exists for demos [5].

## 3. GSAP + ScrollTrigger (the cross-browser workhorse)

GSAP has been 100% free, including every former paid plugin, since April 2025 (Webflow) [12].
Its own skill says: recommend GSAP + ScrollTrigger when a user asks for scroll animation
without naming a library [7].

Core ideas [6][7]:
- `start`/`end` are written as "trigger-position viewport-position": `"top center"`,
  `"bottom 80%"`, `"+=1000"` (1000px after start), `"+=100%"` (one screen).
- **scrub:** `true` locks progress to scroll; a number (e.g. `1`) adds that many seconds of
  catch-up, which feels smoother. **toggleActions** plays/reverses at the edges instead.
  Never use both on one trigger [7].
- **pin:** holds the section while its range scrolls. GSAP adds a spacer so the layout doesn't
  jump. Animate the pinned element's children, not the pinned element itself [7].
- **One timeline per scene:** put the ScrollTrigger on the timeline, never on a child tween.
  Sequence the steps inside with `.to()` and labels; `snap: "labels"` settles on a step [7].
- **Fake horizontal scroll:** pin the section and move an inner strip on `x`. That tween must use
  `ease: "none"`. Then use `containerAnimation` for triggers inside the strip [7].
- **`ScrollTrigger.batch()`:** staggered entrances for many items. A good stand-in for
  IntersectionObserver [7].
- **`gsap.matchMedia()`:** separate setups for phone and desktop, and for
  `(prefers-reduced-motion: reduce)`. Everything reverts automatically when the query
  changes [6].
- **Housekeeping:** call `ScrollTrigger.refresh()` after fonts, images or new content change the
  layout (resize is handled for you). Create triggers top to bottom, or set `refreshPriority`.
  Use `markers: true` while building and remove it before launch. `anticipatePin` stops a
  one-frame flash when pinning big sections during fast scrolls [6][7].
- No scroll-jacking by default; works alongside native CSS scroll-snap [6].

```js
gsap.registerPlugin(ScrollTrigger);
const tl = gsap.timeline({ scrollTrigger: { trigger: ".scene", start: "top top", end: "+=2000", pin: true, scrub: 1 } });
tl.to(".a", { x: 100 }).to(".b", { y: 50 }).to(".c", { opacity: 0 });   // pattern from GSAP's skill [7]
```

## 4. Smooth scrolling (Lenis): optional, with care

Lenis smooths wheel scrolling and drives GSAP and WebGL from one loop. It is the usual
pairing in Codrops tutorials [8][13][14]. Wiring it to ScrollTrigger [8]:
`lenis.on('scroll', ScrollTrigger.update); gsap.ticker.add(t => lenis.raf(t * 1000));
gsap.ticker.lagSmoothing(0);`

Its README lists real limits [8]:
- no native CSS scroll-snap (needs `lenis/snap`)
- capped at 60 fps on Safari and 30 fps in low-power mode
- stops working over iframes
- nested scrollers need `data-lenis-prevent` or `allowNestedScroll`

Codrops uses it lightly (`lerp: 0.08`) "not to transform the experience, but to make it more
stable" [13].

My rule: don't add it to small-business sites by default. Native scroll plus `scrub: 1` is
smooth enough. Use it only on a showcase or portfolio piece, and test on a phone and with a
trackpad.

## 5. The scrollytelling patterns

- **Sticky stage, steps scroll past (The Pudding)** [9]:
  - The graphic is `position: sticky` inside a tall container.
  - The step text blocks scroll normally beside it or over it.
  - JavaScript only detects which step is in the middle of the screen and updates the graphic.
  - Less code, fewer bugs, and the visitor always sees the page moving with their thumb.
  - Remember: sticky only sticks inside its parent, and any `overflow: hidden` on an ancestor
    breaks it.
- **Fixed stage, scroll advances time (Codrops sticky grid)** [13]:
  - A tall block (425vh) holds a sticky wrapper.
  - "Scrolling does not move the scene, it advances time inside it."
  - Plan the phases first as a table of scroll % against what is on screen
    (0-45% grid enters, 45-90% grid opens, 90-95% text settles, 95-100% stable).
  - Then build one master timeline. The block's height is tuned to the number of phases.
- **Image sequence (Apple product pages)** [15]:
  - A `<canvas>` draws frame N of a numbered image set, picked from scroll progress.
  - Preload the frames (or fast scrolls stutter).
  - Draw in `requestAnimationFrame`.
  - Heavy on bandwidth, so use it only when you have real rendered or filmed frames.
- **Common building blocks** from the demo gallery [5]: progress bar, image reveal, cover card
  turning into the header, stacking cards, cover flow, reverse-scrolling columns, fly-in lists.

## 6. When scroll animation hurts (NN/g research, 2023) [16]

Usability tests across industries found:
- **Most people were at least mildly disoriented by scrolljacking** (pages that change the
  speed or direction of scrolling).
- **It was tolerated best when it had a job:** revealing relevant information step by step
  (BBC before/after), not decoration.
- **Fewer scroll movements per change worked better.** When one or two swipes visibly changed
  something, people engaged. Long pins where nothing seems to happen lost them.
- **Task-oriented visitors were "highly annoyed".** The ones who came to compare, price or
  book had no patience for it.
- Conclusion: "risky"; keep user control and efficiency.

Rules that follow for my builds:
1. Never change scroll speed or direction on a business site. Pin, don't hijack.
2. Every pinned scene explains something. Something must change on every screen of scroll.
   Keep it to 2-3 screens per idea.
3. Let text scroll naturally past a sticky graphic (the Pudding pattern) rather than swapping
   captions inside a frozen screen.
4. Phone, prices, booking and contact never sit behind an animation. Task visitors must be able
   to skip the story (nav links, a skip link).
5. Reduced motion: show the final state of every scene, with no travel. Respect
   `prefers-reduced-motion` in CSS and in `gsap.matchMedia()`.

## 7. Performance checklist

- Animate `transform` and `opacity` (and `clip-path` where needed). Never animate `width`,
  `top` or `height` on scroll. Chrome's case study compares a JS version that animates width
  with a CSS version that animates scale [11].
- Prefer CSS scroll timelines. They keep running when the main thread is busy [11].
- For JavaScript, use one passive scroll listener with `requestAnimationFrame` batching, or
  GSAP (it already debounces and syncs to the frame) [6]. Read layout once per frame and write
  after.
- Preload images used in a scene, or start the scene after load (Codrops waits for
  `preloadImages()`) [13][15].
- Clip the pinned stage with `overflow: clip`, never `overflow: hidden` on the stage or any
  ancestor of a sticky element (hidden creates a scroll container, so sticky stops sticking).
- Test on a mid-range phone with the browser's 4x CPU throttling. Watch for jank in the
  DevTools Animations and Performance panels.

## 8. Which tool when (my decision table)

| Effect | Use |
| --- | --- |
| Content fades/slides in once | CSS `view()` + `animation-range: entry`, inside `@supports`; or IntersectionObserver class toggle |
| Reading progress bar, parallax of one image | CSS `scroll()` / `view()` only |
| Pinned story with several phases, counters, class changes | GSAP timeline + ScrollTrigger (`pin`, `scrub: 1`, labels + `snap`), or my small JS progress engine for zero-dependency pages |
| Horizontal gallery driven by vertical scroll | GSAP `containerAnimation` (`ease: "none"`) |
| Product turning or opening with real frames | canvas image sequence, frames preloaded |
| Page-to-page transitions | View Transitions API (same-document is Baseline in 2026) |
| Smooth scroll feel | native first; Lenis only on showcase pieces |

## 9. Worked recipe: sticky card + scrolling captions (built and browser-checked)

Used on Ansh's portfolio story; reuse for any "one object changes while the explanation
scrolls" scene.
- **Desktop (min-width 901px):** stage is a normal 12-col grid with `overflow: clip`
  (`hidden` would make it a scroll container and kill sticky). Card column:
  `position: sticky; top: 0; height: 100svh; align-self: start`. Each caption:
  `min-height: 100svh`, dimmed to ~0.18 opacity until its phase is active.
- **Phone:** there's no room side by side, so keep a pinned stage (`position: sticky` stage
  in a ~340vh section) that swaps captions above a card scaled with `--fit`.
- **Length:** ~2.5–3 screens for 3 phases. Phase thresholds in JS from section progress
  `p = -rect.top / (height - innerHeight)`.
- **Continuous decoration** (spinning reels, progress fills): `view-timeline: --story block` on
  the section and `animation-timeline: --story; animation-range: contain 0% contain 100%` on
  the child, inside `@supports (animation-timeline: view())`; the JS `--p` variable stays as
  the Firefox fallback.
- **State classes from JS:** prefix `is-` so they can't collide with component classes.
- GSAP labels + `snap: "labels"` remain the upgrade path if phases need to settle cleanly.

## Sources

- [1] Chrome for Developers (Bramus Van Damme), "Animate elements on scroll with Scroll-driven
  animations", developer.chrome.com/docs/css-ui/scroll-driven-animations (living doc).
- [2] MDN, "Scroll-driven animation timelines", developer.mozilla.org/.../Scroll-driven_animations/Timelines.
- [3] Josh W. Comeau, "Scroll-Driven Animations", joshwcomeau.com/animation/scroll-driven-animations/,
  28 Apr 2026, updated 19 Jun 2026.
- [4] caniuse, "Scroll-driven animations" (web-features data), caniuse.com/wf-scroll-driven-animations, checked 16 Oct 2026.
- [5] Bramus, scroll-driven-animations.style (demos, tools, polyfill).
- [6] GSAP docs, ScrollTrigger, gsap.com/docs/v3/Plugins/ScrollTrigger/.
- [7] GreenSock, official gsap-scrolltrigger skill, github.com/greensock/gsap-skills (Mar-Apr 2026).
- [8] darkroom.engineering, Lenis README, github.com/darkroomengineering/lenis (v1.3.27, Oct 2026).
- [9] Elaina Natario and Russell Samora, "Easier scrollytelling with position sticky", The Pudding, Jun 2018 (timeless pattern).
- [10] Chrome for Developers, "Scroll-driven animations case studies" (Tokopedia, redBus, Policybazaar).
- [11] Yuriko Hirota, "A case study on scroll-driven animations performance", Chrome for Developers blog.
- [12] GSAP pricing page, "Now free" (Webflow), gsap.com/pricing/.
- [13] Codrops, "Sticky Grid Scroll: Building a Scroll-Driven Animated Grid", 2 Mar 2026.
- [14] Manoela Ilic, "Exploring 3D Image Rotations on Scroll", Codrops, 18 Jun 2026.
- [15] CSS-Tricks, "Let's Make One of Those Fancy Scrolling Animations Used on Apple Product Pages".
- [16] Sara Paul, "Scrolljacking 101", Nielsen Norman Group, 6 Aug 2023.
