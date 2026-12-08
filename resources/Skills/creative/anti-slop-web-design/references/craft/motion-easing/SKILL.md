---
name: Motion easing
description: Use for any UI with motion or transitions. Every easing curve (ease-in, ease-out, sine to expo, back, circ, spring, bounce, elastic, steps) and morphs, with default tokens to use instead of linear or the browser's plain ease.
tags: [frontend, design, animation, motion]
category: frontend
priority: high
always: false
version: 1
---
# Motion easing

Motion feels premium when every movement has the right curve and duration for what it means. Nothing in
real life starts or stops instantly, so **never ship `linear`, plain `ease`, `ease-in-out` or
`transition: all` for interface motion**. Use the tokens below by default in every project.

## Default tokens (paste into every UI, then use only these)
```css
:root {
  /* Curves (cubic-bezier values from easings.net) */
  --ease-out: cubic-bezier(0.22, 1, 0.36, 1);        /* quint out: things entering, UI answering a tap */
  --ease-out-expo: cubic-bezier(0.16, 1, 0.3, 1);    /* expo out: big reveals, page and panel entrances */
  --ease-in: cubic-bezier(0.64, 0, 0.78, 0);         /* quint in: things leaving (keep exits short) */
  --ease-in-out: cubic-bezier(0.65, 0, 0.35, 1);     /* cubic in-out: moving or resizing on screen */
  --ease-in-out-strong: cubic-bezier(0.83, 0, 0.17, 1); /* quint in-out: shared-element and morph transitions */
  --ease-back-out: cubic-bezier(0.34, 1.56, 0.64, 1);   /* back out: small pop with overshoot (toggles, badges) */
  /* Springs (--spring-snappy, --spring-smooth, --spring-bouncy as linear() with paired durations),
     bounce and elastic: copy them from references/tokens.css into the same :root. */
  /* Durations */
  --dur-micro: 120ms;   /* hover, press, colour, focus ring */
  --dur-small: 200ms;   /* toggles, chips, tooltips, small menus */
  --dur-medium: 300ms;  /* dropdowns, cards, tabs, drawers on small screens */
  --dur-large: 450ms;   /* modals, panels, page transitions */
  --dur-hero: 700ms;    /* the one hero moment, shared-element morphs */
}
@media (prefers-reduced-motion: reduce) {
  :root { --dur-small: 1ms; --dur-medium: 1ms; --dur-large: 1ms; --dur-hero: 1ms; }
}
```
Spring, bounce and elastic tokens: `references/tokens.css` (paste with the block above). Custom springs:
`python3 scripts/easing.py spring --stiffness 260 --damping 20` (prints `linear(...)` and its duration).
`linear()` works in Chrome 113+, Firefox 112+, Safari 17.2+; older browsers fall back to the next value in
a `transition-timing-function` list, so write `transition-timing-function: var(--ease-out); transition-timing-function: var(--spring-snappy);`.

## Which curve for what (the default choices)
| What happens | Curve | Duration |
| --- | --- | --- |
| Element enters (menu opens, toast appears, card mounts) | `--ease-out` | small/medium |
| Element leaves | `--ease-in` | 20-30% shorter than its entrance |
| Element moves or resizes while visible | `--ease-in-out` | medium |
| Hover / press / colour change | `--ease-out` | micro |
| Drag released, sheet snaps, item reorders | `--spring-snappy` | its paired duration |
| Panel or large surface slides in | `--ease-out-expo` or `--spring-smooth` | large |
| Shared element or shape morph | `--ease-in-out-strong` or `--spring-smooth` | large/hero |
| Playful confirmation on a small thing (like, toggle knob) | `--ease-back-out` | small |
| Error shake, attention nudge | keyframes with `--spring-snappy`, 3 short swings | 300-400ms |
| Spinner, progress bar, marquee, rotating loader | `linear` (constant motion is the one place it belongs) | per loop |
| Typewriter, sprite sheet, ticking clock | `steps(n, jump-end)` | per step |
| Scroll-linked animation | `linear` on the timeline (the scroll is the easing) | scroll range |

## Rules
- Animate `transform` and `opacity` (and `clip-path`, `filter` on small elements). Never `width`,
  `height`, `top`, `left` for motion: use `scale`/`translate` or FLIP (references/morph.md).
- Name the properties: `transition: transform var(--dur-small) var(--ease-out), opacity var(--dur-small) var(--ease-out);`.
- Bigger distance or bigger element: longer duration (up to the hero value). Small things move fast.
- Exits faster than entrances; interruptible: hover-out must not wait for hover-in to finish.
- Stagger groups 30-60 ms per item, max ~6 items, then the rest together.
- One orchestrated hero moment per page; most content is present on load (house rule: no fade-in on
  every section while scrolling).
- Respect `prefers-reduced-motion`: keep opacity/colour changes, drop movement, parallax and springs.
- Same curves everywhere: CSS, Web Animations API (`easing: "cubic-bezier(...)"` or a `linear(...)` string),
  Motion/Framer (`ease: [0.22, 1, 0.36, 1]` or `type: "spring"`), SwiftUI (references/curves.md).

## Read when
| Task | File |
| --- | --- |
| The full catalogue: every named curve with its cubic-bezier, what it feels like, GSAP / Motion / SwiftUI names | references/curves.md |
| Morphing: shapes, SVG paths, clip-path, layout (FLIP), shared elements (View Transitions), colour and gradient, numbers and text | references/morph.md |
| Spring, bounce and elastic tokens ready to paste | references/tokens.css |
