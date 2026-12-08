# Animation libraries: what, install, licence, size, correct usage

Sizes were **measured** (1 Dec 2026) by bundling a typical import with esbuild
(`--bundle --minify`, react/react-dom external) and gzip -9. They are the cost
of that import alone, not of the whole package. Versions: motion 14.14.0, gsap
3.15.1, @gsap/react 2.1.2, ogl 1.0.11, three 0.187.0, @react-three/fiber 9.8.2,
@react-three/drei 10.7.9, lenis 1.3.29, matter-js 0.20.0.

Always install with `npm i` as a **dependency** (not devDependency). In shells
that export `NODE_ENV=production`, run `env -u NODE_ENV npm install` or npm will
skip devDependencies such as vite.

| Library | Use it for | Install | Licence | Measured import cost (min / gzip) |
|---|---|---|---|---|
| motion (`motion/react`) | Default for React UI: hover/press/tap, springs, layout & shared-element (`layoutId`), presence (`AnimatePresence`), pointer-driven values | `npm i motion` | MIT | `motion.div` 148 KB / 51 KB; vanilla `animate` 77 KB / 28 KB |
| framer-motion | Old name of motion; only in projects that already use it | `npm i framer-motion` | MIT | ≈ motion |
| gsap | Timelines, text splitting (SplitText), precise sequencing, ScrollTrigger (but the Tensile rules ban scroll reveals) | `npm i gsap` | GSAP Standard "no charge" licence (all plugins free incl. SplitText; read https://gsap.com/standard-license — not MIT) | core 72 KB / 28 KB; + SplitText + ScrollTrigger 125 KB / 50 KB |
| @gsap/react | `useGSAP()` hook: scoped selectors + automatic revert on unmount | `npm i @gsap/react` | GSAP Standard licence | +1 KB over gsap |
| ogl | Light WebGL: full-screen shader backgrounds (hero signature) | `npm i ogl` | Unlicense (public domain) | Renderer+Program+Mesh+Triangle 45 KB / 13 KB |
| three | Real 3D scenes, models, particles | `npm i three` | MIT | renderer+scene+camera+mesh+material 536 KB / 134 KB |
| @react-three/fiber | three.js as React components | `npm i three @react-three/fiber` | MIT | `Canvas` 940 KB / 252 KB (pulls all of three) |
| @react-three/drei | Helpers for R3F (controls, text, environment) | `npm i @react-three/drei` | MIT | `OrbitControls` 459 KB / 118 KB on top of three |
| lenis | Smooth wheel scrolling (only when the site needs it; never scroll-jack) | `npm i lenis` | MIT | 22 KB / 6 KB |
| matter-js | 2D physics toys (FallingText-like moments) | `npm i matter-js` | MIT | 86 KB / 28 KB |
| @use-gesture/react | Drag/pinch/wheel gesture state for custom interactions | `npm i @use-gesture/react` | MIT | not measured |

Choosing: **motion** for every interactive component; **gsap + @gsap/react** for
the hero headline split and any multi-step timeline; **ogl** for the hero
background (13 KB gzip vs 134+ KB for three); **three/R3F** only when the page's
signature moment is genuinely 3D (product model, Lanyard-like badge), and then
lazy-load it (`React.lazy` / `next/dynamic` with `ssr: false`).
To cut motion's cost in a big app use `LazyMotion` + `m` + `domAnimation`
(not measured here).

---

## motion — minimal correct pattern

```jsx
'use client';
import { motion, useMotionValue, useSpring, useReducedMotion, MotionConfig } from 'motion/react';

// once at the root: every motion component follows the OS reduced-motion setting
<MotionConfig reducedMotion="user"><App /></MotionConfig>

function MagnetButton({ children }) {
  const reduce = useReducedMotion();
  const x = useSpring(useMotionValue(0), { stiffness: 320, damping: 22 });
  return (
    <motion.button
      style={reduce ? undefined : { x }}
      onPointerMove={e => { if (e.pointerType !== 'mouse') return; const r = e.currentTarget.getBoundingClientRect(); x.set((e.clientX - r.left - r.width / 2) * 0.3); }}
      onPointerLeave={() => x.set(0)}
      whileTap={{ scale: 0.97 }}
      transition={{ duration: 0.2 }}
    >{children}</motion.button>
  );
}
```

Rules: animate `x/y/scale/rotate/opacity` only; UI transitions ≤ 300 ms (springs
with stiffness ≥ 250); never `whileInView` / `useInView` reveals (banned); hover
effects must also run on `whileFocus` or `:focus-visible`.

## gsap + @gsap/react — minimal correct pattern

```jsx
'use client';
import { useRef } from 'react';
import gsap from 'gsap';
import { SplitText } from 'gsap/SplitText';
import { useGSAP } from '@gsap/react';
gsap.registerPlugin(SplitText, useGSAP);

export default function Headline({ text }) {
  const ref = useRef(null);
  useGSAP(() => {
    const mm = gsap.matchMedia();                        // reduced motion = no split, no tween
    mm.add('(prefers-reduced-motion: no-preference)', () => {
      const split = SplitText.create(ref.current, {
        type: 'words,chars', mask: 'words', autoSplit: true, // re-split after fonts load
        onSplit: self => gsap.from(self.chars, { yPercent: 115, duration: 0.9, ease: 'expo.out', stagger: 0.018 })
      });
      return () => split.revert();
    });
    return () => mm.revert();
  }, { scope: ref });                                     // selectors scoped, everything reverted on unmount
  return <h1 ref={ref}>{text}</h1>;
}
```

Rules: always `useGSAP` (never bare `useEffect` + gsap without cleanup); pass
`scope`; register plugins once at module level; for event-driven tweens created
later use `contextSafe`. Trigger hero tweens on mount, not with ScrollTrigger.

## ogl — minimal correct pattern (hero shader)

```jsx
useEffect(() => {
  const reduce = matchMedia('(prefers-reduced-motion: reduce)').matches;
  const renderer = new Renderer({ dpr: Math.min(devicePixelRatio, 1.5), alpha: false });
  const gl = renderer.gl; host.appendChild(gl.canvas);
  const program = new Program(gl, { vertex, fragment, uniforms: { uTime: { value: 0 }, uRes: { value: [1, 1] } } });
  const mesh = new Mesh(gl, { geometry: new Triangle(gl), program });
  const resize = () => { const r = host.getBoundingClientRect(); renderer.setSize(r.width, r.height);
    program.uniforms.uRes.value = [gl.canvas.width, gl.canvas.height]; renderer.render({ scene: mesh }); };
  const ro = new ResizeObserver(resize); ro.observe(host); resize();
  let raf = 0, on = false;
  const loop = t => { raf = requestAnimationFrame(loop); program.uniforms.uTime.value = t / 1000; renderer.render({ scene: mesh }); };
  const io = new IntersectionObserver(([e]) => { if (e.isIntersecting && !reduce && !on) { on = true; raf = requestAnimationFrame(loop); }
    else if (!e.isIntersecting) { on = false; cancelAnimationFrame(raf); } });
  io.observe(host);
  return () => { cancelAnimationFrame(raf); ro.disconnect(); io.disconnect();
    gl.getExtension('WEBGL_lose_context')?.loseContext(); gl.canvas.remove(); };
}, []);
```

ogl's `Renderer` uses WebGL2 when available: GLSL 1.00 shaders still compile,
but `fwidth()` needs either a `#version 300 es` prefix (WebGL2) or
`#extension GL_OES_standard_derivatives : enable` + `gl.getExtension(...)`
(WebGL1). `templates/ShaderBackground.jsx` shows the prefix trick.

## three / @react-three/fiber

```jsx
import { Canvas } from '@react-three/fiber';
<Canvas dpr={[1, 1.5]} frameloop={reduce ? 'demand' : 'always'} gl={{ antialias: false, powerPreference: 'low-power' }}>…</Canvas>
```
Pause offscreen with `frameloop="demand"` + `invalidate()` from an
IntersectionObserver; dispose geometries/materials you create manually; lazy
load the whole scene.

## lenis

```js
import Lenis from 'lenis';
const lenis = new Lenis({ autoRaf: true });          // skip entirely when prefers-reduced-motion
return () => lenis.destroy();
```
Only for long editorial pages; never combine with scroll reveals (banned) or
horizontal scroll sections (banned).

## matter-js

Create `Engine`, `Runner`, `Render` in an effect; on cleanup call
`Render.stop`, `Runner.stop`, `Composite.clear(engine.world)`, `Engine.clear`,
and remove the canvas. Start the simulation on a user action, not on load.

## Plain HTML (no React): CDN ESM

```html
<script type="module">
  import { animate, hover, press } from 'https://cdn.jsdelivr.net/npm/motion@14/+esm';
  import gsap from 'https://cdn.jsdelivr.net/npm/gsap@3/+esm';
  import { SplitText } from 'https://cdn.jsdelivr.net/npm/gsap@3/SplitText/+esm';
  gsap.registerPlugin(SplitText);
  if (!matchMedia('(prefers-reduced-motion: reduce)').matches) {
    const split = SplitText.create('h1', { type: 'words,chars', mask: 'words' });
    gsap.from(split.chars, { yPercent: 115, duration: 0.9, ease: 'expo.out', stagger: 0.018 });
    hover('.card', el => { animate(el, { y: -4 }, { duration: 0.2 }); return () => animate(el, { y: 0 }, { duration: 0.2 }); });
    press('.btn', el => { animate(el, { scale: 0.97 }, { duration: 0.12 }); return () => animate(el, { scale: 1 }); });
  }
</script>
```
`ogl` also works from `https://cdn.jsdelivr.net/npm/ogl@1/+esm`. Pin major
versions; `check-animation-deps.mjs` recognises jsdelivr/esm.sh/unpkg URLs.
