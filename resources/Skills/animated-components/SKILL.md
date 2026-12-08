---
name: animated-components
description: Use when building or redesigning any web UI section (hero, cards, footer, navbar, CTA, text, backgrounds) in React, Next.js or plain HTML. Enforces the Tensile animation standard - every UI component imports an animation library (motion, gsap + @gsap/react, ogl, three), the hero gets one library-driven signature (ogl shader background and/or split-text headline), cards react to the pointer - using vetted React Bits patterns, ready templates and a dependency checker.
category: frontend
tags: [frontend, animation, motion, gsap, ogl, three, react, hero, landing, components, design]
priority: high
---

# Animated components (Tensile standard)

Agents ship flat, generic UI by default. This skill fixes that with a hard
standard, working templates and a checker. React Bits (reactbits.dev) is the
pattern library; the Tensile design rules below override it and override any
component's defaults.

Files in this folder:

- `templates/`: working React components (JSX + plain CSS, no Tailwind needed), verified with a Vite build and in a browser at 1440 and 390 px: `AnimatedHero` (= `ShaderBackground` ogl + `SplitHeadline` gsap + `Magnet` motion), `SpotlightCard`, `TiltCard`, `BentoGrid`, `AnimatedNavbar`, `AnimatedFooter`, `CTASection` (+ `ClickSpark`), `tokens.css`, and `App.jsx` composing a full landing page.
- `references/catalog.md`: all 221 free React Bits components with parsed npm deps, the section each suits, and a verdict under these rules. Regenerate with `node scripts/build-catalog.mjs <react-bits-checkout>`.
- `references/dependencies.md`: each library's job, install command, licence, measured size and the correct minimal usage (useGSAP scope + cleanup, motion `useReducedMotion`, ogl lifecycle, plain-HTML CDN imports).
- `references/LICENSE-react-bits.md`: React Bits licence terms and how to credit.
- `scripts/check-animation-deps.mjs`: fails (exit 1) on any UI file without an animation library. Test: `node --test scripts/check-animation-deps.test.mjs`.

## 1. The hard standard

1. **Every UI component imports an animation library** and uses it for a real
   interaction: `motion` (default for React), `gsap` + `@gsap/react`, `ogl`,
   `three` / `@react-three/fiber`, `lenis`, `matter-js`. CSS-only transitions
   don't meet the standard on their own. Composition files (App, page) pass by
   importing components that do. Run the checker before you call the work done:
   `node <skill>/scripts/check-animation-deps.mjs src` must exit 0.
2. **The hero always has one library-driven signature**: a WebGL background
   (ogl, or three when the moment is truly 3D) and/or a split-text headline
   (gsap SplitText or motion), playing **on load**. Use `templates/AnimatedHero.jsx`
   as the starting point and change palette, copy and shader parameters.
3. **Cards respond to the pointer** (spotlight, tilt, magnet, lean), never to
   scroll. Touch and reduced motion get a still, complete card.
4. **One signature moment per page.** The hero carries it. Everything else
   answers the user (hover, focus, press, click) with short motion. Don't
   repeat the same fade-up on every section.

## 2. Tensile design rules (these override React Bits defaults)

- No horizontal scrolling, marquees, logo loops or carousels (including auto-rotating card decks).
- No bordered/stroked cards, no translucent/glass/rgba card surfaces (no `backdrop-filter`), no numbered cards (01/02/03, steppers).
- Hero: no stats, counters or count-ups; no testimonial showcase anywhere; no image + text split hero; **exactly one hero CTA**; no blur or glow behind the hero.
- No reveal-on-scroll (`whileInView`, `useInView`, ScrollTrigger reveals, AOS).
- No purple/indigo gradients, no gradient text. Retune every shader's default palette to the brand (most React Bits backgrounds default to purple).
- No Inter/Roboto/Arial by default. Load real fonts (tokens.css loads Bricolage Grotesque + Figtree as an example; pick per brand).
- UI transitions under 300 ms (hover, press, menus). Entrance choreography in the hero may run about 0.9 s, once.

## 3. Picking components per section

| Section | Use (template first, then React Bits) | Never |
|---|---|---|
| Hero background | `ShaderBackground` (ogl contour threads). RB: Threads, Waves, LineWaves, Silk, Iridescence, Grainient, Beams, LiquidChrome, Ferrofluid, Dither, DotGrid, GridDistortion, all retuned off purple | Aurora, SoftAurora, Orb, LightRays, SideRays, LightPillar, Lightning, Prism, PrismaticBurst (glow behind hero) |
| Hero headline | `SplitHeadline` (gsap SplitText, mask rise on mount). RB: SplitText (set to play on mount), BlurText (once, on mount), RotatingText, Shuffle, DecryptedText, TextPressure, VariableProximity | GradientText, ShinyText, CountUp, ScrollReveal, ScrollFloat |
| Hero CTA | `Magnet` around one solid button. RB: Magnet, ClickSpark | StarBorder (glow outline), SpecularButton (glass) |
| Navbar | `AnimatedNavbar` (motion layoutId pill + animated mobile sheet). RB: PillNav, GooeyNav, CardNav, StaggeredMenu, BubbleMenu, Dock, all with solid backgrounds | Glass bars, FlowingMenu (marquee rows) |
| Feature cards | `SpotlightCard`, `TiltCard`, `BentoGrid` (solid tones). RB: SpotlightCard (remove border), TiltedCard, MagicBento (glow + particles off), PixelCard, DecayCard, GlareHover | BorderGlow, ElectricBorder, Stepper, ScrollStack, CardSwap, Stack |
| Work / gallery | `TiltCard` grid. RB: ChromaGrid (no backdrop), BounceCards, Masonry, DomeGallery, AccordionGallery | Carousel, CircularGallery, FlexCarousel, DepthCarousel, InfiniteSpiral, DriftWall, FlyingPosters |
| CTA section | `CTASection` (solid panel, underline draws on hover, magnetic + spark button) | Gradient panels, glow |
| Footer | `AnimatedFooter` (motion label-roll links, wordmark letters lift under pointer) | LogoLoop, CurvedLoop, TextLoop, ScrollVelocity |
| Signature 3D (optional, replaces the hero shader) | RB: Lanyard, ModelViewer, Ballpit, Hyperspeed (retuned) via three/R3F, lazy-loaded | More than one heavy WebGL scene per page |

For a physics or WebGL hero signature moment (an object the pointer swings,
liquefies, scatters, flips or flies through, then settles back), load the
`direct-manipulation-ui` skill: ten build specs for single-file components
(plain WebGL2/canvas with their own RAF loop, which meets section 1).

**Disallowed React Bits components and why** (full list in catalog.md, 53 total):
LogoLoop, CurvedLoop, TextLoop, ScrollVelocity, Carousel, CircularCarousel,
DepthCarousel, FlexCarousel, CircularGallery, MorphSlider, CardSwap, Stack,
InfiniteSpiral, DriftWall, FlyingPosters, FlowingMenu (horizontal motion,
marquees, carousels); AnimatedContent, FadeContent, ScrollReveal, ScrollFloat,
ScrollStack, ScrollExpand (reveal on scroll); GlassSurface, GlassIcons,
FluidGlass, SpecularButton, Strands, CrystalizedBall (glass/translucent);
GradientText, ShinyText (gradient text); BorderGlow, ElectricBorder,
StarBorder (stroked, glowing edges); GlowCursor, GhostCursor, NeonLogo,
ElectricLogo, LaserFlow, GradualBlur, Aurora, SoftAurora, Orb, LightRays,
SideRays, LightPillar, Lightning, Prism, PrismaticBurst, MagicRings, EvilEye,
NeonGlyphs, GhostFibers (glow or blur); Stepper (numbered). CountUp and Counter
are **never in the hero** and only for real live values elsewhere.

**Watch out:** 157 of the 221 React Bits components import **no** animation
library (they are hand-written WebGL/canvas/rAF). Installed as-is they fail
this standard. Either use the matching template, or put the component inside
a wrapper that drives a real interaction with motion/gsap (for example the
hero's headline and CTA). Retune palettes and remove borders, `backdrop-filter`
and glow layers after installing.

Installing a React Bits component (licence-clean, into the user's project only):

```bash
npx shadcn@latest add @react-bits/SplitText-JS-CSS     # JS|TS - CSS|TW
npx jsrepo@latest add https://reactbits.dev/r/SplitText-JS-CSS
npm i gsap @gsap/react                                  # the deps listed in catalog.md
```

Keep the React Bits credit header in installed files. Never copy React Bits Pro
blocks (paid heroes, footers, sections, templates). Never paste React Bits
source into a skill or a component pack: the Commons Clause forbids
redistributing the components (see references/LICENSE-react-bits.md).

## 4. Using the templates

React + Vite:

```bash
npm create vite@latest site -- --template react
cd site && npm i motion gsap @gsap/react ogl
cp <skill>/templates/*.{jsx,css} src/     # then render <App /> from main.jsx
node <skill>/scripts/check-animation-deps.mjs src
npm run build
```

Next.js (App Router): copy the templates into `components/`. Every template
starts with `'use client'`, so import them from a server `page.tsx` as normal.
Move the Google Fonts `@import` out of tokens.css into `next/font` and set
`--font-display` / `--font-body` from it. For a heavy three/R3F scene use
`next/dynamic(() => import('./Scene'), { ssr: false })`.

Customise in this order: palette in `tokens.css` and the hero's `palette` prop
(ground, line and accent hex for the shader), copy, then shader `density`/`speed`.
Use only the client's real content: the demo's work entries are placeholders.

Plain HTML / non-React sites: load gsap and motion as CDN ES modules and drive
the same moments (split headline on load, hover/press on cards and buttons).
The exact snippet, verified in a browser, is in references/dependencies.md,
"Plain HTML". ogl works the same way for a shader background. The checker
recognises jsdelivr/esm.sh/unpkg imports in `<script type="module">`.

## 5. Performance rules

- Animate `transform` and `opacity` only (motion `x/y/scale/rotate`, gsap `x/yPercent/autoAlpha`). Never animate width/height/top/left/box-shadow/filter.
- WebGL: cap the device pixel ratio at 1.5 (`Math.min(devicePixelRatio, 1.5)`), one full-screen triangle, no post-processing. Pause the loop with an IntersectionObserver when offscreen and on `visibilitychange`. Use `powerPreference: 'low-power'`.
- Clean up on unmount: `cancelAnimationFrame`, disconnect observers, remove listeners, `WEBGL_lose_context().loseContext()`, remove the canvas; `useGSAP` with a `scope` (reverts tweens and splits); `split.revert()`.
- Heavy libraries (three, R3F, matter-js) are lazy-loaded and used once per page. Sizes are in dependencies.md (ogl ~13 KB gzip vs three ~134 KB).
- Fonts: `autoSplit: true` on SplitText so lines re-split after web fonts load.

## 6. Accessibility rules

- `prefers-reduced-motion: reduce` gets a static, complete page: the shader renders one still frame, the headline is not split, cards don't tilt, magnets don't pull. Use `MotionConfig reducedMotion="user"` at the root, `useReducedMotion()` for custom values, `gsap.matchMedia()` for gsap, and the reduced-motion block in tokens.css.
- Pointer effects only for `pointerType === 'mouse'` / `(pointer: fine)`. Touch users get the plain control.
- Visible `:focus-visible` on every link and button. Anything that reacts to hover also reacts to keyboard focus (the nav pill follows focus; footer rolls run on `whileFocus`).
- Canvases are `aria-hidden`. Split headlines keep an `aria-label` with the full sentence (SplitText does this). Menus use `aria-expanded`/`aria-controls` and close on Escape.
- Text over a shader must keep contrast: thin the line ink under the copy (the template does) rather than adding a blur or glow behind it.

## 7. Done checklist

1. `node <skill>/scripts/check-animation-deps.mjs src` exits 0.
2. The build passes (`npm run build`; with `NODE_ENV=production` exported, install with `env -u NODE_ENV npm install`).
3. In a browser at 1440 and 390 px: no console errors; `document.documentElement.scrollWidth <= innerWidth`; one hero CTA; the shader animates and pauses offscreen; the page reads complete with reduced motion emulated.
4. Run through the section 2 rules again: no marquee, glass, border, numbering, stats, gradient text, purple, glow or scroll reveal.
