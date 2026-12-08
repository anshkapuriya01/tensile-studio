# Morphing: one thing becoming another

A morph keeps the eye on one object while it changes shape, size, position or content, so the user never
loses track. Use `--ease-in-out-strong` or `--spring-smooth` for morphs (they start and end gently in place).

## Layout morph (FLIP): an element changes size or position
First, Last, Invert, Play: measure before and after a DOM change, then animate the difference with a
transform (cheap, no layout thrash).
```js
function flip(el, change, { duration = 450, easing = "cubic-bezier(0.83, 0, 0.17, 1)" } = {}) {
  const first = el.getBoundingClientRect();
  change();                                             // apply the DOM/class change
  const last = el.getBoundingClientRect();
  const dx = first.left - last.left, dy = first.top - last.top;
  const sx = first.width / last.width, sy = first.height / last.height;
  el.animate([{ transformOrigin: "top left", transform: `translate(${dx}px, ${dy}px) scale(${sx}, ${sy})` },
              { transformOrigin: "top left", transform: "none" }], { duration, easing });
}
```
Children get distorted by the scale: counter-scale them, or cross-fade content during the morph.
Libraries: Motion's `layout` prop, SwiftUI `matchedGeometryEffect`, GSAP Flip (where allowed).

## Shared-element morph (View Transitions API)
A thumbnail grows into a full image, a card becomes a page.
```js
document.startViewTransition(() => updateTheDOM());    // same-document (SPA)
```
```css
.thumb, .detail-image { view-transition-name: product-photo; }     /* same name on both states, unique per page */
::view-transition-group(product-photo) { animation-duration: 450ms; animation-timing-function: cubic-bezier(0.83, 0, 0.17, 1); }
::view-transition-old(root), ::view-transition-new(root) { animation-duration: 250ms; }
@view-transition { navigation: auto; }                              /* multi-page sites: cross-document transitions */
@media (prefers-reduced-motion: reduce) { ::view-transition-group(*) { animation: none; } }
```
Support: same-document in Chrome 111+, Safari 18+, Firefox 144+; cross-document in Chrome 126+ and
Safari 18.2+. Without support the page just updates, so it's safe to add.

## Shape morph
- **Border radius:** a square to a circle or pill: transition `border-radius` (cheap on small elements).
- **clip-path polygon:** both shapes need the same number of points; then it animates in every browser.
  ```css
  .badge { clip-path: polygon(50% 0, 100% 50%, 50% 100%, 0 50%); transition: clip-path 450ms cubic-bezier(0.83, 0, 0.17, 1); }
  .badge.is-open { clip-path: polygon(0 0, 100% 0, 100% 100%, 0 100%); }
  ```
- **clip-path circle/inset** for reveals: `circle(0% at 30% 40%)` to `circle(150% at 30% 40%)`;
  `inset(0 0 100% 0 round 24px)` to `inset(0 round 24px)`.
- **SVG paths:** the two paths must have the same number and order of commands (draw both from one
  template, or normalise with a tool such as flubber). Then:
  - CSS `d` property: `path { transition: d 450ms cubic-bezier(0.83, 0, 0.17, 1); } .on path { d: path("M...") }`
    (Chromium and Firefox).
  - SMIL for Safari and everywhere: `<animate attributeName="d" dur="0.45s" fill="freeze" calcMode="spline"
    keySplines="0.83 0 0.17 1" keyTimes="0;1" values="M...;M..."/>`.
  - Icon morph (menu to close, play to pause): design both icons on the same grid with matching points.
- **Stroke drawing:** `pathLength="1"`, `stroke-dasharray: 1; stroke-dashoffset: 1` then to 0 with `--ease-in-out`.

## Colour and gradient morph
- Colours: transition `color`, `background-color` with `--ease-out` at micro/small duration; interpolate in
  OKLCH for clean midpoints (`transition: background-color 200ms; background: oklch(...)` and set
  `color-interpolation` where supported).
- Gradients can't transition directly; register their stops as properties:
  ```css
  @property --stop { syntax: "<color>"; inherits: false; initial-value: #0e0f11; }
  .hero { background: linear-gradient(160deg, var(--stop), #1b2430); transition: --stop 700ms cubic-bezier(0.65, 0, 0.35, 1); }
  .hero.is-dusk { --stop: #3a2a24; }
  ```
  (`@property` works in all current browsers.)

## Number and text morph
- Numbers that change because of live data (prices with a toggle, a timer): register an integer and count
  with `--ease-out`; `font-variant-numeric: tabular-nums` so width doesn't jump. House rule: no count-up on
  marketing stats.
  ```css
  @property --n { syntax: "<integer>"; inherits: false; initial-value: 0; }
  .price { counter-reset: n var(--n); transition: --n 500ms cubic-bezier(0.22, 1, 0.36, 1); }
  .price::after { content: counter(n); }
  ```
- Words: cross-fade old and new text in place (opacity plus a 2-4 px vertical shift, small duration);
  keep the box size stable. SwiftUI: `.contentTransition(.numericText())` / `.interpolate`.

## Choreography
- Morph the container first, then reveal its content (content fades in during the last 40%).
- Elements leaving finish before elements entering start, or overlap by about 30%.
- One lead element per transition; the rest follow with a 30-60 ms stagger.
- Reduced motion: replace morphs with a quick cross-fade.
