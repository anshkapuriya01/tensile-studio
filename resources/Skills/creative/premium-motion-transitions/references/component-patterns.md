# Premium Component & Button Patterns

Gate every hover effect: `@media (hover:hover) and (pointer:fine)`. Press feedback (`:active`) applies everywhere.

## Buttons

### 1. Press (base for every button)
```css
.btn{ transition: transform 160ms var(--ease-out-quart), background-color 200ms ease; }
.btn:active{ transform: scale(.97); }
```

### 2. Text roll (label slides up, duplicate rolls in from below)
```html
<button class="roll"><span class="roll__clip"><span class="roll__inner" data-text="Get started">Get started</span></span></button>
```
```css
.roll__clip{ display:inline-block; overflow:hidden; vertical-align:top; }
.roll__inner{ display:inline-block; position:relative; transition: transform 500ms var(--ease-out-expo); }
.roll__inner::after{ content:attr(data-text); position:absolute; left:0; top:100%; }
.roll:hover .roll__inner{ transform: translateY(-100%); }
```
Per-letter variant: split letters, stagger 15–20ms — reads very "agency".

### 3. Fill sweep / liquid fill
Pseudo-element background rises from the pointer's entry edge: `::before{ inset:0; transform: translateY(101%); border-radius: 50% 50% 0 0 / 40% 40% 0 0 }` → hover `translateY(0); border-radius:0` (600ms expo-out). Radius change makes the fill edge look liquid. Direction-aware: compute entry side from `mouseenter` offset and set origin.

### 4. Magnetic button
Button (and slower, its label) drifts toward the cursor within its bounds; springs back on leave.
```js
el.addEventListener('pointermove', e => {
  const r = el.getBoundingClientRect(), x = e.clientX - r.left - r.width/2, y = e.clientY - r.top - r.height/2;
  el.style.transform = `translate(${x*.3}px, ${y*.4}px)`; label.style.transform = `translate(${x*.15}px, ${y*.2}px)`;
});
el.addEventListener('pointerleave', () => { el.style.transform = label.style.transform = ''; });
```
CSS: `transition: transform 600ms cubic-bezier(.16,1,.3,1)` on leave only (none while moving, or use gsap.quickTo with 0.4s power3 for smooth follow).

### 5. Arrow swap
Arrow exits right (translateX 150%) while a clone enters from left (−150% → 0), 400ms expo-out, overflow hidden. Same trick for ↗ (exit top-right, enter bottom-left).

### 6. Shine sweep
`::after{ background: linear-gradient(120deg, transparent 30%, rgba(255,255,255,.35) 50%, transparent 70%); transform: translateX(-100%) }` → hover translateX(100%) 900ms ease-out. Once per hover; not looping.

### 7. Spinning gradient border (conic + @property)
```css
@property --a { syntax:'<angle>'; initial-value:0deg; inherits:false; }
.glow{ border:1px solid transparent; background: linear-gradient(#0b0b0f,#0b0b0f) padding-box, conic-gradient(from var(--a), transparent 60%, #8b5cf6, #22d3ee, transparent) border-box; animation: spin 4s linear infinite; }
@keyframes spin{ to{ --a: 360deg } }
```

### 8. Spotlight / cursor-follow glow on cards
Set `--x/--y` from pointer on the card itself (not a parent): `background: radial-gradient(400px circle at var(--x) var(--y), rgba(255,255,255,.08), transparent 40%)`. Same on borders with mask for a "border light" (Linear/Vercel style).

### 9. Morphing button → loader → success
Width collapses to a circle (Motion `layout` or animate width with spring), label crossfades with blur to a spinner, then to a check whose SVG path draws (`stroke-dashoffset` length→0, 400ms ease-out). Return to idle after 1.5s. Keep the element the same — never swap DOM nodes visibly.
```jsx
<motion.button layout style={{borderRadius: 999}} transition={{type:'spring', visualDuration:.35, bounce:.15}}>
  <AnimatePresence mode="popLayout" initial={false}>
    <motion.span key={state} initial={{opacity:0, y:-20, filter:'blur(4px)'}} animate={{opacity:1, y:0, filter:'blur(0px)'}} exit={{opacity:0, y:20, filter:'blur(4px)'}} transition={{type:'spring', visualDuration:.3, bounce:0}}>{labels[state]}</motion.span>
  </AnimatePresence>
</motion.button>
```

### 10. Hold-to-confirm
Fill grows `clip-path: inset(0 100% 0 0) → inset(0 0 0 0)` over 1.5–2s linear while pressed; on release before end, snaps back 200ms ease-out. Complete → haptic-ish scale pulse.

## Navigation & selection

### 11. Sliding tab pill / underline (shared layout)
```jsx
{tabs.map(t => <button key={t} onClick={() => setActive(t)} className="relative">
  {active === t && <motion.span layoutId="pill" className="absolute inset-0 rounded-full bg-white/10" transition={{type:'spring', stiffness:400, damping:30}} />}
  <span className="relative">{t}</span></button>)}
```
Vanilla: measure `offsetLeft/offsetWidth` of the active tab and transition `transform: translateX() ` + `width` (or scaleX with origin left) on one indicator, 300ms expo-out. Bonus: pill stretches toward the destination first then catches up (animate left edge and right edge with different delays — the "gooey/elastic indicator").

### 12. Hover highlight that glides between items (Vercel nav)
One absolutely positioned highlight follows the hovered item; fades in on first enter, glides between items, fades out on leave from the group. Same as #11 but driven by hover.

### 13. Hamburger ↔ close morph
Two/three lines: top rotates 45° & moves to center, middle scales X to 0, bottom rotates −45°. Sequence: first converge (translate, 150ms), then rotate (200ms back-out) — two-step reads premium; one-step reads cheap.

### 14. Menu opening
Full-screen menu: overlay clip-path circle from the button or curtain; links rise from line masks with 60ms stagger; secondary info fades last. Closing reverses faster (60%).

### 15. Dynamic-Island-style morphing container
One black pill that morphs size/radius between states (idle → expanded notification → compact) with spring `visualDuration .5 bounce .25`; inner content crossfades with blur and slight scale. Motion `layout` on the container + `AnimatePresence mode="popLayout"` inside.

## Feedback & data

### 16. Toggle switch
Knob moves with spring (bounce .2); knob stretches horizontally while pressed (width +4px, "squash"); track color 200ms ease.

### 17. Number ticker / rolling digits
Each digit is a vertical strip 0–9 translated by `-digit * 10%`, 600ms expo-out, stagger right→left. Or Motion's NumberFlow / `@number-flow/react`.

### 18. Like / favorite burst
Icon scales .8 → 1.2 → 1 (spring bounce .5) + 6–8 particles radiating (translate 20px, fade) + ring that scales 0→1.6 and fades. Rare-tier delight only.

### 19. Toast stack (Sonner style)
Toasts stack with each behind scaled by `1 - i*0.05` and offset `-i*14px`; hover expands into a list (gap 14px). Enter from bottom translateY(100%) with `--ease-out-quart` 400ms; swipe to dismiss with velocity threshold.

### 20. Accordion (smooth height)
```css
.panel{ display:grid; grid-template-rows:0fr; transition: grid-template-rows 350ms var(--ease-out-quart); }
.open .panel{ grid-template-rows:1fr; } .panel > div{ overflow:hidden; }
/* or modern: interpolate-size: allow-keywords; height: auto transitions (Chrome 129+) */
```
Chevron rotates 180° in the same duration; content fades in 100ms delayed.

### 21. Skeleton → content
Crossfade with blur (skeleton out 150ms, content in 250ms blur 4px→0). Never pop.

## Text & imagery

### 22. Text scramble / decode — random glyphs settle into the final string left→right (30ms per char). Tech brands.
### 23. Blur-in words — each word from `opacity:0; filter:blur(10px); y:10px` stagger 40ms, expo-out 800ms. Hero headlines.
### 24. Highlight sweep — background-size 0%→100% on a `linear-gradient` behind inline text, 800ms expo-out, triggered in view.
### 25. Hover image reveal on list rows — floating image follows cursor with lerp (0.1 factor via rAF), clip-path inset reveal on enter, slight rotate based on velocity.
### 26. 3D tilt card — `rotateX(-y*8deg) rotateY(x*8deg)` with perspective 1000px, glare gradient that moves opposite; spring back on leave 600ms expo-out.
### 27. Parallax image inside mask — image 120% height inside overflow hidden, translateY −10%→10% with scroll scrub.
### 28. Custom cursor — dot (instant) + ring (lerp 0.15) that scales 2.5× and blends (`mix-blend-mode: difference`) on interactive elements. Desktop only, hide on touch.

## What makes these premium (checklist)
- Same element morphs, never swaps visibly.
- Blur bridges every crossfade.
- Two-step sequencing (converge, then transform).
- Springs on anything stateful; expo-out on anything entering.
- Follow-through: inner label lags its container slightly.
- Effects are subtle at rest; spectacle is earned by interaction.
