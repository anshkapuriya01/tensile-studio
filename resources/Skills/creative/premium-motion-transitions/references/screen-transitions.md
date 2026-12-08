# Screen / Page Transition Catalog

Each pattern: **when** · **how it moves** · **code**. All VT snippets assume:
```js
function go(update, types = []) {
  if (!document.startViewTransition || matchMedia('(prefers-reduced-motion: reduce)').matches) return update();
  return document.startViewTransition({ update, types });   // types: Chrome 125+/Safari 18.2+; use a class on <html> as fallback
}
```

---
## A. Systematic (product UI)

### 1. Crossfade (baseline)
When: content refresh where nothing moves. Default VT. Upgrade with blur to hide ghosting:
```css
::view-transition-old(root){ animation: 180ms var(--ease-in-quart) both vt-out; }
::view-transition-new(root){ animation: 280ms var(--ease-out-quart) 60ms both vt-in; }
@keyframes vt-out { to { opacity:0; filter: blur(6px); } }
@keyframes vt-in  { from { opacity:0; filter: blur(6px); } }
```

### 2. Fade through (Material)
When: unrelated destinations (bottom nav). Old fades out 90ms; new fades in 210ms with scale .92→1, starting after old is gone.
```css
::view-transition-old(root){ animation: 90ms cubic-bezier(.4,0,1,1) both fade-out; }
::view-transition-new(root){ animation: 210ms cubic-bezier(0,0,.2,1) 90ms both fade-scale-in; }
@keyframes fade-out{ to{opacity:0} }
@keyframes fade-scale-in{ from{opacity:0; transform:scale(.92)} }
```

### 3. Shared axis X (direction-aware)
When: steps, tabs, pagination, carousels. Both move together 30px; fade-through between.
```css
html:active-view-transition-type(forward)::view-transition-old(root){ animation: 90ms cubic-bezier(.4,0,1,1) both fade-out, 300ms cubic-bezier(.4,0,.2,1) both to-left; }
html:active-view-transition-type(forward)::view-transition-new(root){ animation: 210ms cubic-bezier(0,0,.2,1) 90ms both fade-in, 300ms cubic-bezier(.4,0,.2,1) both from-right; }
html:active-view-transition-type(back)::view-transition-old(root){ animation: 90ms cubic-bezier(.4,0,1,1) both fade-out, 300ms cubic-bezier(.4,0,.2,1) both to-right; }
html:active-view-transition-type(back)::view-transition-new(root){ animation: 210ms cubic-bezier(0,0,.2,1) 90ms both fade-in, 300ms cubic-bezier(.4,0,.2,1) both from-left; }
@keyframes to-left{to{transform:translateX(-30px)}}  @keyframes from-right{from{transform:translateX(30px)}}
@keyframes to-right{to{transform:translateX(30px)}}  @keyframes from-left{from{transform:translateX(-30px)}}
@keyframes fade-in{from{opacity:0}}
```
JS: `go(render, [newIndex > oldIndex ? 'forward' : 'back'])`.
Shared axis **Y**: same with translateY. Shared axis **Z**: old `to{transform:scale(1.1);opacity:0}`, new `from{transform:scale(.8);opacity:0}`; reverse for back.

### 4. iOS push / stack navigator
When: drill-down on mobile-style apps. New page slides in 100% from right over the old; old moves −30% and dims; back reverses. Duration 450–500ms, `--ease-drawer`.
```css
::view-transition-old(root){ animation: 480ms var(--ease-drawer) both push-old; }
::view-transition-new(root){ animation: 480ms var(--ease-drawer) both push-new; box-shadow: -20px 0 40px rgba(0,0,0,.15); }
@keyframes push-old{ to{ transform:translateX(-30%); filter:brightness(.7);} }
@keyframes push-new{ from{ transform:translateX(100%);} }
/* back: swap — old slides to 100%, new comes from -30% and brightens; put old on top with z-index on ::view-transition-old */
```

### 5. Container transform / shared element (the premium workhorse)
When: card → detail, thumbnail → lightbox, list row → page, FAB → sheet, search pill → search screen.
Moves: the container morphs position/size/radius (expo-in-out 450–550ms); old content fades out in the first ~30%, new content fades in over the last ~60%; content pinned to the container's top edge.

**View Transitions (vanilla):**
```js
card.onclick = () => {
  card.style.viewTransitionName = 'hero';          // unique at snapshot time
  card.querySelector('img').style.viewTransitionName = 'hero-img';
  const t = go(() => { renderDetail(id); card.style.viewTransitionName = ''; card.querySelector('img').style.viewTransitionName=''; });
};
/* detail page: .detail{view-transition-name:hero} .detail img{view-transition-name:hero-img} */
```
```css
::view-transition-group(hero), ::view-transition-group(hero-img){ animation-duration: 500ms; animation-timing-function: var(--ease-in-out-expo); }
::view-transition-old(hero-img), ::view-transition-new(hero-img){ height:100%; object-fit:cover; overflow:clip; }   /* avoid stretch */
::view-transition-old(hero){ animation: 150ms ease-out both fade-out; }
::view-transition-new(hero){ animation: 300ms ease-out 200ms both fade-in; }
```
**Motion (React):**
```jsx
<motion.article layoutId={`card-${id}`} onClick={() => setOpen(id)} style={{ borderRadius: 20 }}>
  <motion.img layoutId={`img-${id}`} />  <motion.h3 layoutId={`title-${id}`} layout="position" />
</motion.article>
<AnimatePresence>{open && (
  <motion.div layoutId={`card-${open}`} style={{ borderRadius: 28 }} transition={{ type:'spring', visualDuration:.45, bounce:.12 }}>
    <motion.img layoutId={`img-${open}`} />
    <motion.p initial={{opacity:0, y:12}} animate={{opacity:1, y:0, transition:{delay:.15}}} exit={{opacity:0, transition:{duration:.08}}} />
  </motion.div>)}</AnimatePresence>
```
(Set `borderRadius` via `style` so Motion corrects it during scale; add a dim backdrop that fades in parallel.)
**GSAP Flip:** `const s = Flip.getState(el); moveIntoDetail(el); Flip.from(s, { duration:.6, ease:'expo.inOut', absolute:true, nested:true, scale:true });`

### 6. Sheet / modal with background push-back (iOS card modal)
Sheet slides up 100%→0 (`--ease-drawer`, 500ms); page behind scales to .93, translateY 10px, border-radius 12px, brightness .8. Drag-to-dismiss with spring and velocity: dismiss if `offset > 30% height || velocity > 500px/s`. (Vaul does this.)

### 7. Theme toggle / circular reveal from the click point
```js
btn.onclick = (e) => {
  const x = e.clientX, y = e.clientY, r = Math.hypot(Math.max(x, innerWidth-x), Math.max(y, innerHeight-y));
  const t = document.startViewTransition(() => document.documentElement.classList.toggle('dark'));
  t.ready.then(() => document.documentElement.animate(
    { clipPath: [`circle(0 at ${x}px ${y}px)`, `circle(${r}px at ${x}px ${y}px)`] },
    { duration: 650, easing: 'cubic-bezier(.76,0,.24,1)', pseudoElement: '::view-transition-new(root)' }));
};
```
```css
::view-transition-old(root), ::view-transition-new(root){ animation:none; mix-blend-mode:normal; }
```
Also use for "open project" from a button: reveal the next page through a growing circle.

---
## B. Editorial (portfolios, agency sites, launches)

Two-phase rule: **cover (in) → swap DOM at full cover → reveal (out)**. Use a fixed overlay `position:fixed; inset:0; z-index:9999; pointer-events:none`.

### 8. Curtain wipe (single panel)
Panel `scaleY 0→1` from bottom (origin bottom, expo-in 500ms) → swap → `scaleY 1→0` from top (origin top, expo-out 600ms). Variant: translateY 100%→0→−100% — continuous direction reads as "passing through".

### 9. Multi-layer stacked reveal
3 colored layers (brand palette dark→accent→bg) sweep across with 80–120ms stagger; on the way out, reverse stagger order. Codrops "Multi-Layer Page Reveal".
```js
const tl = gsap.timeline();
tl.to('.layer', { yPercent: -100, duration: .8, ease: 'power4.inOut', stagger: .1 })   // layers start at yPercent:0 off-screen below (top:100%)
  .add(swapContent)
  .to('.layer', { yPercent: -200, duration: .8, ease: 'power4.inOut', stagger: { each:.1, from:'end' } });
```

### 10. SVG curved wipe (liquid / organic edge)
A full-screen SVG path whose leading edge is a curve; morph `d` from flat → bulging curve → flat while it travels. Gives a "fluid sheet" feel.
```js
const flat = 'M 0 100 V 100 Q 50 100 100 100 V 100 z', curve = 'M 0 100 V 50 Q 50 0 100 50 V 100 z', full = 'M 0 100 V 0 Q 50 0 100 0 V 100 z';
gsap.timeline()
  .set(path, { attr: { d: flat } })
  .to(path, { attr: { d: curve }, duration: .5, ease: 'power4.in' })
  .to(path, { attr: { d: full }, duration: .3, ease: 'power2' })
  .add(swapContent)   // then reverse with mirrored paths (curve bulging downward) to reveal
```
(viewBox `0 0 100 100`, `preserveAspectRatio="none"`. Paths must have identical command structure.)

### 11. Clip-path wipes (no overlay needed)
Reveal the new view itself:
- Horizontal: `inset(0 100% 0 0)` → `inset(0 0 0 0)`
- Diagonal: `polygon(0 0, 0 0, 0 100%, 0 100%)` → `polygon(0 0, 130% 0, 100% 100%, 0 100%)` (keep 4 points)
- Iris/circle: `circle(0% at 50% 50%)` → `circle(75% at 50% 50%)`
- Blinds/shutters: N strips each with `scaleY` or inset, stagger 40ms.
With VT: animate `clip-path` on `::view-transition-new(root)` while old does a slight `scale(.95)` + darken → depth.

### 12. Image-expands-to-hero (project open)
Clicked thumbnail flies + scales to full-bleed hero (Flip / layoutId / VT name), rest of grid fades and drops 20px, then title lines rise from masks. Back: hero shrinks into its grid slot. The #1 portfolio transition.

### 13. Reveal/unreveal (counter-translate mask)
Outer `overflow:hidden` translates one way while inner translates the opposite by the same amount → content appears stationary while a hard edge sweeps across it. Cheap "mask" without clip-path; works with rotation too (Codrops rotated overlays).
```js
gsap.fromTo(outer, { yPercent: 100 }, { yPercent: 0, duration: 1, ease: 'expo.inOut' });
gsap.fromTo(inner, { yPercent: -100 }, { yPercent: 0, duration: 1, ease: 'expo.inOut' });
```

### 14. Split-text line reveal (pair with any page transition)
```css
.line{ overflow:hidden; display:block } .line > span{ display:block; transform:translateY(110%) }
```
`gsap.to('.line > span', { y: 0, duration: .9, ease: 'expo.out', stagger: .08 })` — or per-char with `rotate: 6deg → 0` for flair. GSAP SplitText with `mask: 'lines'` + `autoSplit:true` handles wrapping & resize.

### 15. Zoom-through / scale portal
Old page scales up to ~1.2 and fades/blur (camera flies forward), new page starts at .9 and settles to 1. Expo-in-out 700ms. Great for "enter site" after a loader.

### 16. Stacked cards / scale-down-behind
Old page scales to .9, rounds corners, dims; new page slides up over it with a shadow (feels like papers stacking). Reverse on back.

### 17. Pixel / grid dissolve
Overlay grid of N×M tiles (e.g. 12×8) that `scale 0→1` with `stagger: { grid:[8,12], from: clickIndex, amount: .5 }`, swap, then scale out from the opposite side. Retro/tech brands.

### 18. Slice / split-screen
Page splits into 2–5 vertical slices that slide out alternately up/down (stagger 60ms, power4.inOut) revealing the next page. Use VT snapshots or duplicate the page in clipped strips.

### 19. Marquee/text-fill cover
The overlay contains giant brand text or the next page's title that slides through while covering — the transition doubles as a title card.

### 20. 3D flip / cube
`perspective: 1200px`; old rotateY(0→-90deg) origin right, new rotateY(90→0) origin left. Use sparingly (feels 2012 unless very fast and subtle, ~15–25deg rotations + translateZ).

### 21. Gooey / metaball morph
SVG filter `feGaussianBlur stdDeviation=10` + `feColorMatrix values="1 0 0 0 0 0 1 0 0 0 0 0 1 0 0 0 0 0 20 -8"` on a group of blobs → blobs merge as they move. Menus that ooze out of a button, tab bars, loaders.

### 22. WebGL displacement transition
Shader mixes texture A→B using a displacement map: `uv + disp * progress * strength` for A, `uv - disp * (1-progress) * strength` for B, `mix(a, b, progress)`. Liquid/ripple/noise dissolves between hero images. Use OGL/three.js; tween `progress` 0→1 with expo.inOut 1.2s.

---
## C. Scroll-linked transitions

- **Section pin + crossfade/scale:** pin a section; scrub old content out (scale .9, opacity .3) while next slides up over it (`ScrollTrigger` scrub, or CSS `animation-timeline: view()`).
- **Native CSS scroll-driven:** `animation: reveal linear both; animation-timeline: view(); animation-range: entry 0% cover 40%;` (Chrome 115+, Safari 26+).
- **Horizontal scroll section:** pin + translateX the track by `-(scrollWidth - innerWidth)`.
- **Image scale-in on scroll:** image starts `clip-path: inset(15% 15% round 24px)`, scrubs to `inset(0 round 0)`.

## D. Framework hookups
- Next.js App Router: `next-view-transitions` (`<Link>` from it) or React canary `<ViewTransition>`; Motion: wrap page in `AnimatePresence mode="wait"` keyed by pathname (needs a frozen router context for exits).
- React Router 7: `<Link viewTransition>` / `useViewTransitionState(to)` to set names only on the clicked card.
- Astro: `<ClientRouter />` + `transition:name="hero-1"` + `transition:animate="slide"`.
- Vue/Nuxt: `<Transition mode="out-in">` / Nuxt `experimental.viewTransition: true`.
- Plain multi-page sites: `@view-transition { navigation: auto; }` + `pageswap`/`pagereveal` events to set names or direction from `navigation.activation.from/entry` URLs.
- Barba.js (+GSAP) for MPA sites needing full control in older browsers.
