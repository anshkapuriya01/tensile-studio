# 08 — Web craft: building distinctive designs in HTML/CSS

*Notes for Ansh, written 15 October 2026. They cover how to actually build non-template layouts that hold up on phones. Browser support comes from the live webstatus.dev API, checked today.[29] "Widely" means Baseline widely available (safe to use without thinking about it). "Newly" means it works in all current major browsers but older devices may lack it. "Limited" means at least one engine is still missing it, so only use it as an enhancement.*

---

## 0. The mindset in one page

- **Intrinsic web design.** Jen Simmons named the era after "responsive" in 2018. You combine Grid, Flexbox, multicolumn, flow and writing modes, choosing each for what it is good at, instead of hacking columns out of floats and percentages.[1][2] Her habit: picture the layout getting narrower "in your mind's eye" and decide what should shrink first.[1] Mixing fixed, `fr`, `minmax()` and `auto` tracks gives you several stages of squishing with no media queries. For example, the whitespace columns collapse first and the text column only starts shrinking after that.[1]
- **Be the browser's mentor, not its micro-manager.** Every Layout says to write rules ("axioms") like *"the measure should never exceed 60ch"* and let the browser work out the boxes. Don't fix widths.[4] Think of CSS as "programs for generating visual artefacts", not as fixed pictures.[4]
- **Progressive enhancement is what lets you use new CSS without fear.** Browsers ignore what they don't understand. So start from solid HTML and add new features on top, accepting that sites will not look identical everywhere.[3] "Support every browser, optimise for none."[3]
- **Look at print for ideas, then decide what's fixed and what's fluid.** Simmons rebuilds classic magazine and poster layouts by asking "which parts should be fixed, which parts should be fluid? Which things should line up with which things?"[1] She also points out that the web is a *frame that content scrolls through over time*, closer to film than a magazine spread.[1] This is the antidote to "AI-looking" sites: the composition comes from an idea, not from a component kit.

---

## 1. Intrinsic and fluid layout principles

### 1.1 Units: choose by "should this grow when the user bumps up their font size?"
- Use `rem` for type, so a user's default-font-size setting is respected. Use `px` for things like borders and some horizontal padding that shouldn't balloon.[12]
- **Use `rem` for media queries.** Someone with a 32px default font then gets the roomier "mobile" layout on a laptop, which is better than a cramped desktop layout with huge text.[12]
- Use `ch` for line length. It scales with font size, so a `max-inline-size: 60ch` measure stays correct at any size.[4] Josh Comeau aims for roughly 65 characters per line (45–85 is acceptable).[10]
- WCAG asks that sites work at 200% zoom.[12] Test at 200% zoom *and* with a bigger default font size. They are different mechanisms.

### 1.2 Fluid type and space with `clamp()`
Utopia's method: design a type scale for a small screen and one for a large screen, then let the browser interpolate between them.[7] The pre-calculated `clamp()` form is one line per step with no media queries. The middle value is unreadable, though, so generate it rather than hand-edit it.[8] Adrian Roselli warns that `clamp()` can limit text zoom, so test it.[8] My rule: always keep a `rem` term in the middle value, never `vw` alone.

Space works the same way. Take "step 0" as size **S**, multiply up and down into t-shirt sizes, and add "pairs" like `--space-s-l` that grow more steeply. These are useful for section padding.[9] Trys Mudford says that with a fluid space palette he rarely needs more than a large-screen mockup.[9] That matters for a solo freelancer.

```css
/* Generated: 16px@360 → 19px@1240, ratio 1.2 → 1.333 (Utopia-style) */
:root {
  --step--1: clamp(0.8333rem, 0.8098rem + 0.1046vw, 0.8908rem);
  --step-0:  clamp(1rem, 0.9233rem + 0.3409vw, 1.188rem);
  --step-1:  clamp(1.2rem, 1.043rem + 0.6962vw, 1.583rem);
  --step-2:  clamp(1.44rem, 1.166rem + 1.218vw, 2.11rem);
  --step-3:  clamp(1.728rem, 1.284rem + 1.972vw, 2.813rem);
  --step-4:  clamp(2.074rem, 1.388rem + 3.047vw, 3.749rem);
  --step-5:  clamp(2.488rem, 1.462rem + 4.563vw, 4.998rem); /* 40px → 80px display */

  --space-xs: clamp(0.5rem, 0.4616rem + 0.1705vw, 0.5938rem);
  --space-s:  clamp(1rem, 0.9233rem + 0.3409vw, 1.188rem);
  --space-m:  clamp(1.5rem, 1.385rem + 0.5114vw, 1.781rem);
  --space-l:  clamp(2rem, 1.847rem + 0.6818vw, 2.375rem);
  --space-xl: clamp(3rem, 2.77rem + 1.023vw, 3.562rem);
  --space-s-l:   clamp(1rem, 0.4375rem + 2.5vw, 2.375rem);   /* card padding */
  --space-m-2xl: clamp(1.5rem, 0.1705rem + 5.909vw, 4.75rem); /* section padding */
  --measure: 60ch;
}
```

### 1.3 Grids and flex layouts that adapt without breakpoints
- **Auto grid.** `repeat(auto-fill, minmax(…, 1fr))`. Ahmad Shadeed prefers `auto-fill` over `auto-fit` so that a single item doesn't stretch across the whole row.[30] Wrap the minimum in `min(100%, …)` so a 320px phone can't overflow.
- **Flex-basis "quantum layouts".** `flex: 1 1 20rem` means "aim for about 20rem". Columns then appear according to the space available, not the viewport width.[5]
- **The Switcher** jumps straight from a row to a stack at a *container* width, skipping awkward 2+1 rows. A quantity query forces stacking when there are too many items.[5]
- **The Sidebar.** The sidebar keeps its natural width, and the main area takes the rest until it would drop below 50%, at which point it wraps.[6]

```css
.auto-grid {
  display: grid;
  gap: var(--space-s-l);
  grid-template-columns: repeat(auto-fill, minmax(min(100%, 16rem), 1fr));
}
.switcher { display: flex; flex-wrap: wrap; gap: var(--space-s); --threshold: 40rem; }
.switcher > * { flex-grow: 1; flex-basis: calc((var(--threshold) - 100%) * 999); }
.switcher > :nth-last-child(n+5),
.switcher > :nth-last-child(n+5) ~ * { flex-basis: 100%; }      /* 5+ items: always stack */

.with-sidebar { display: flex; flex-wrap: wrap; gap: var(--space-l); }
.with-sidebar > :first-child { flex-basis: 18rem; flex-grow: 1; }
.with-sidebar > :last-child  { flex-basis: 0; flex-grow: 999; min-inline-size: 55%; }
```

### 1.4 Container queries: components that respond to their slot
Media queries can't tell that a card sits in a narrow sidebar. Container queries can.[20] Their pitfalls:
- An `inline-size` container can't be sized by its own content, so it can collapse to zero inside a flex row.
- An element can't query itself.
- So you need an extra wrapper element.[20]

Ahmad wraps every article in a `.layout-item` for exactly this reason.[16] Container query units (`cqi`, `cqw`…) allow fluid type scaled to the component, e.g. `clamp(14px, 10px + 1.33cqw, 20px)`.[20] Support: size queries are **widely** available. Style queries (`@container style(--x: y)`) became **newly** available in May 2026 when Firefox 151 shipped them.[29]

```css
.card-slot { container: card / inline-size; }
@container card (inline-size > 30rem) {
  .card { display: grid; grid-template-columns: 2fr 3fr; align-items: center; }
  .card__title { font-size: clamp(var(--step-1), 0.8rem + 3cqi, var(--step-3)); }
}
```

---

## 2. Building non-generic layouts

### 2.1 The page grid: named breakout lines (one grid for every page)
Josh Comeau's full-bleed pattern is `1fr min(42rem, 100%) 1fr`. Every child goes in the middle column, and a `.full-bleed` child spans `1 / -1`.[10] Ryan Mulligan extends it with named lines (`content`, `popout`, `feature`, `full`). Each extra zone is a `minmax(0, Xrem)` track that collapses to nothing on small screens.[13] Rachel Andrew explains why `grid-column: content` works on its own: lines named `content-start` and `content-end` automatically create an area called `content`.[14] The trade-off is that children can't float.[13]

```css
.page {
  --gutter: clamp(1rem, 6vw, 3rem);
  display: grid;
  grid-template-columns:
    [full-start] minmax(var(--gutter), 1fr)
    [feature-start] minmax(0, 6rem)
    [content-start] min(var(--measure), 100% - var(--gutter) * 2) [content-end]
    minmax(0, 6rem) [feature-end]
    minmax(var(--gutter), 1fr) [full-end];
}
.page > * { grid-column: content; }
.page > .feature { grid-column: feature; }
.page > .full    { grid-column: full; }   /* full-bleed bands: photo strips, tinted sections */
```

Full-bleed **bands** (a tinted reviews strip, an edge-to-edge photo, a dark "call us" band) set the rhythm of a small-business homepage much better than a stack of centred boxes. To keep a band's own content aligned with the page text, make the band a subgrid (see 2.4).

### 2.2 Asymmetric heroes and overlapping, broken-grid compositions
- Simmons' talk slides contrast equal `1fr 1fr 1fr` columns with deliberately uneven tracks like `1fr 3fr 3fr 1fr`, mixed with `min-content` and `minmax(100px, 400px)`.[2]
- **Overlap with Grid, not absolute positioning.** Put two items on shared lines and they stack in the same cell. Michelle Barker's and Stephanie Eckles' grid layering techniques do this without the brittleness of absolute positioning.[17] Use a real `<img>` with `object-fit: cover` as the bottom layer, not a CSS background, for better alt text and loading control.[17]
- **Keep DOM order equal to visual order.** Tab order follows the DOM, not grid placement.[11]

```html
<section class="hero">
  <div class="hero__text">
    <h1>Hand-finished cuts in Ealing since 1998</h1>
    <p>…</p><a class="button" href="/book">Book a chair</a>
  </div>
  <picture class="hero__media">…</picture>
</section>
```
```css
.hero { display: grid; gap: var(--space-m); }            /* phone: simple stack */
@media (width > 56rem) {
  .hero {
    grid-template-columns:
      [full-start] minmax(var(--gutter), 1fr)
      [text-start] minmax(0, 30rem)
      [media-start] minmax(0, 6rem)  /* the overlap zone */
      [text-end] minmax(0, 28rem)
      [media-end] minmax(var(--gutter), 0.5fr) [full-end];
    grid-template-rows: var(--space-xl) auto var(--space-2xl);
  }
  .hero__media { grid-column: media-start / full-end; grid-row: 1 / -1; }
  .hero__text  { grid-column: text; grid-row: 2; z-index: 1;
                 background: var(--paper); padding: var(--space-s-l); align-self: center; }
}
.hero__media img { inline-size: 100%; block-size: 100%; object-fit: cover; }
```
The text box hangs over the photo's edge and the photo bleeds off the right of the screen. That is an asymmetric composition with no magic numbers, and it collapses to a clean stack on phones.

### 2.3 Conditional, content-aware layouts with `grid-template-areas` + `:has()`
Ahmad's Time.com rebuild is the model for "feature + side items" sections. It redraws `grid-template-areas` at each container size, and uses `display: contents` to break a wrapper group apart so its children join the parent grid.[16] It also counts items with `:has(.item:nth-last-of-type(n + 3))` and switches to a different arrangement when there are three or more.[16] Another example, borrowed from Simmons: `.article:has(img) { grid-column: span 2; grid-row: span 2; }` makes any story with a photo larger automatically.[21]

```css
.news { display: grid; gap: var(--space-m); grid-template-areas: "featured" "group"; }
@container section (inline-size > 50rem) {
  .news { grid-template-columns: 1fr 2fr 1fr; grid-template-areas: "a featured b"; }
  .news__group { display: contents; }
}
.news:has(.news__item:nth-last-of-type(n + 3)) {      /* 3+ side items: regroup below */
  grid-template-areas: "featured featured featured" "group group group";
}
```

### 2.4 Subgrid: alignment that survives real content
With `grid-template-columns: subgrid` (or rows), a nested grid uses its parent's tracks. Parent line names pass down, line numbers restart inside the subgrid, and gaps are inherited but can be overridden. A subgridded dimension creates no implicit tracks, so use it only where you know the count.[15] Subgrid has been **widely** available since March 2026.[29] Rachel Andrew's named-column approach works especially well with it: deeply nested items still line up with `grid-column: content`.[14]

```css
/* Price/service cards: titles, text and buttons line up across the row */
.cards { display: grid; gap: var(--space-m);
         grid-template-columns: repeat(auto-fill, minmax(min(100%, 17rem), 1fr)); }
.card  { display: grid; grid-row: span 3; grid-template-rows: subgrid; row-gap: var(--space-xs); }
/* card children: h3, p, a.button — each sits on a shared row */
```

### 2.5 Masonry ("Grid Lanes"): not yet
`display: grid-lanes` is in Safari 26.4 only ("limited").[29] Jen Simmons recommends progressive enhancement, either with a JS fallback or a plain grid fallback.[28] For client galleries in 2026, use a normal grid with consistent crops, or CSS multicolumn.

---

## 3. Responsive art direction

There are **two different problems**.[18]
1. **Resolution switching** is the same picture at different file sizes. Use `srcset` with `w` descriptors plus `sizes`. The browser uses the *first* matching condition in `sizes`, which can't take percentages, then picks the best file.[18] For images shown at one fixed CSS size, `x` descriptors are enough.[18]
2. **Art direction** is a *different crop* per layout: a wide shop-front on desktop, a tight portrait of the stylist on a phone. Use `<picture>` with `<source media>`. Always end with an `<img src alt>`. Use `media` only for art direction, and don't also put media conditions in `sizes`.[18]

This has to be done in HTML because the preload scanner starts fetching images before CSS or JS run. Swapping sources with JS would download twice.[18] Put format negotiation (AVIF → WebP → JPEG) in `type` sources. `width`, `height` and `alt` on the `<img>` apply whichever source wins.[19] AVIF became **widely** available in July 2026.[29] Every candidate in one `srcset` should share an aspect ratio, so that `width`/`height` reserve the right space.[35] When the crops differ, put `width`/`height` on each `<source>` too. Current browsers support this, but check caniuse for older iOS.

```html
<picture class="hero__media">
  <source media="(width < 40rem)" type="image/avif" width="800" height="1000"
          srcset="/img/salon-portrait-480.avif 480w, /img/salon-portrait-800.avif 800w"
          sizes="100vw">
  <source media="(width < 40rem)" width="800" height="1000"
          srcset="/img/salon-portrait-480.jpg 480w, /img/salon-portrait-800.jpg 800w" sizes="100vw">
  <source type="image/avif"
          srcset="/img/salon-wide-1200.avif 1200w, /img/salon-wide-2000.avif 2000w"
          sizes="(width > 56rem) 60vw, 100vw">
  <img src="/img/salon-wide-1200.jpg" width="1600" height="1000"
       srcset="/img/salon-wide-1200.jpg 1200w, /img/salon-wide-2000.jpg 2000w"
       sizes="(width > 56rem) 60vw, 100vw"
       alt="Stylist finishing a bob cut at the front window chair"
       fetchpriority="high">
</picture>
```

**Cropping in CSS.** Simmons' point is that the image's frame and the image itself are handled separately. Give the frame a flexible width and a `vh`/`fr` height, and let `object-fit: cover` crop without distorting.[1] Use `object-position` to keep the focal point (a face, a car badge) in view at every crop. Ahmad also adds a background colour behind images, so overlaid text stays readable if the image fails.[30]

```css
.frame { aspect-ratio: 4 / 5; }                 /* or block-size: min(70svh, 40rem) */
.frame img { inline-size: 100%; block-size: 100%; object-fit: cover;
             object-position: 30% 20%; background: var(--stone-200); }
@media (width > 56rem) { .frame { aspect-ratio: 16 / 10; } }
```

**Loading.** Never put `loading="lazy"` on the likely LCP image. Give it `fetchpriority="high"`, and use that on only one or two images.[34] Lazy-load everything below the fold.[19]

---

## 4. Modern CSS worth using in 2026 (with support)

| Feature | Status (15 Oct 2026)[29] | Use it for |
|---|---|---|
| `:has()` | Widely (Chrome 105, Firefox 121, Safari 15.4) | Parent/quantity-aware styling |
| Nesting | Widely (Chrome 120, Firefox 117, Safari 17.2) | Component-local readability |
| Cascade layers | Widely | Architecture without specificity fights |
| Container size queries | Widely | Components that fit any slot |
| Container style queries | Newly (May 2026) | Context variants (`--context: aside`) |
| Subgrid | Widely (since Mar 2026) | Aligned card internals, bands |
| `oklch()`, `color-mix()` | Widely | Palettes with even lightness steps |
| `light-dark()` | Newly | Dark mode tokens |
| `text-wrap: balance` | Newly (May 2024) | Headings, short blurbs |
| `text-wrap: pretty` | **Limited** (Chrome 117, Safari 26; no Firefox) | Body text polish, safe to add |
| Same-document view transitions | Newly (Oct 2025, Firefox 144) | SPA/React state changes |
| Cross-document view transitions | **Limited** (Chrome 126, Safari 18.2; no Firefox) | Page-to-page polish on MPAs |
| Scroll-driven animations | **Limited** (Chrome 115, Safari 26; no Firefox) | Progress bars, reveal effects |
| `@starting-style`, popover | Newly | Entry animations, menus |
| `dvh/svh/lvh`, logical properties | Widely | Mobile-safe heights, RTL-ready spacing |
| `field-sizing`, `interpolate-size`, anchor positioning, Grid Lanes | Newly (June 2026) / limited | Wait, or use as extras only |

**`:has()`** removes most "add a modifier class" chores. A figure with a caption gets padding (`figure:has(figcaption)`). A hero without an image centres itself (`.hero:not(:has(img))`). A submenu with 6+ links becomes two columns.[21]

**Cascade layers.** Layer precedence follows the order layers are *created*. **Unlayered styles beat all layered ones.** For `!important` the order flips.[22] Declare the order once at the top of the file.

**View transitions (MPA).** Add `@view-transition { navigation: auto; }` to *both* pages. It only works for same-origin navigations, and Chrome skips it if the navigation takes longer than 4 seconds.[23] Browsers without support just navigate normally, which makes it ideal progressive enhancement for a 5-page site. Give the logo and page heading a `view-transition-name` for a cheap "app-like" feel.

```css
@view-transition { navigation: auto; }
.site-logo { view-transition-name: logo; }
@media (prefers-reduced-motion: reduce) { @view-transition { navigation: none; } }
```

**Scroll-driven animations** run off the main thread. `animation-timeline: view()` ties an animation to an element crossing the viewport. `animation-range: entry 25% cover 50%` finishes the animation by the time it is halfway up.[24] Firefox still lacks this, so content must be visible by default:

```css
@supports (animation-timeline: view()) {
  @media (prefers-reduced-motion: no-preference) {
    .reveal { animation: reveal linear both; animation-timeline: view();
              animation-range: entry 25% cover 50%; }
  }
}
@keyframes reveal { from { opacity: 0; translate: 0 2rem; } }
```

**`text-wrap`.** Don't put `balance` on `*`. Chromium limits how many lines it will balance: Chrome's docs say six or fewer, while WebKit's post says Chromium balances four.[25][26] Balancing doesn't shrink the box, so balanced headings inside bordered cards can look lopsided.[25] Jen Simmons' rule: `pretty` can go on anything (body, headings, captions). Use `balance` only where you *want* equal-length lines and don't mind the block being narrower than its container.[26] WebKit's `pretty` adjusts the whole paragraph's rag, while Chromium only adjusts the last four lines.[26]

**OKLCH.** Lightness is perceptually even, so `oklch(62% 0.12 150)` and `oklch(62% 0.12 30)` actually look equally light. That makes tints, shades and accessible pairs predictable. The catch is that high chroma easily goes outside the screen's gamut.[27] Build a palette by fixing hue and chroma and stepping L, then derive hover states with `color-mix(in oklch, var(--brand), black 15%)`.

---

## 5. Defensive CSS checklist (run on every build)

**Content that breaks things**
- [ ] Long words, URLs and emails: `overflow-wrap: anywhere` on text, plus `min-width: 0` on flex items. The default `min-width: auto` stops flex items from shrinking.[30]
- [ ] Grid "blowouts": use `minmax(0, 1fr)` instead of bare `1fr` when a column holds carousels or code.[30] Put fixed-width columns (`250px 1fr`) inside a media/container query.[30]
- [ ] `flex-wrap: wrap` by default. Use `gap`, not `justify-content: space-between`, which spreads items oddly when the count changes.[30]
- [ ] Leave space between a title and its action button for when the title gets long. Truncate with an ellipsis only where losing text is acceptable.[30]
- [ ] `min-height`, not `height`, on heroes. `min-width`, not `width`, on buttons.[30]
- [ ] `var(--x, fallback)` wherever a value might come from JS.[30]

**Images**
- [ ] `img, picture { max-width: 100%; display: block; }`[38] plus `object-fit: cover` where the frame ratio is fixed.[30]
- [ ] A background colour on images, so text over them survives a failed load.[30]
- [ ] `width`/`height` attributes or `aspect-ratio` on every image, video and embed (prevents layout shift).[35]
- [ ] `background-repeat: no-repeat` on big background images (they tile on wide screens).[30]

**Phones and sticky stuff**
- [ ] Sticky sidebar inside a grid needs `align-self: start`.[30] Only make it sticky above a minimum *height* (vertical media query) so it doesn't cover content on short landscape phones.[30]
- [ ] Sticky header: set `scroll-padding-top` on `html` equal to the header height. Andy Bell's reset adds `:target { scroll-margin-block: 5ex }`.[38]
- [ ] Mobile menu or modal: `overscroll-behavior: contain` so the page behind doesn't scroll.[30]
- [ ] `scrollbar-gutter: stable` on scroll areas that appear dynamically[30] (newly available Dec 2024).[29]
- [ ] `text-size-adjust: none` (with prefixes) to stop iOS landscape font inflation.[38] Andy Bell sticks with `min-height: 100vh` on `body` because `dvh` can cause more problems than it solves. Use `svh` for "fits the screen" heroes.[38]
- [ ] Hover effects only inside `@media (hover: hover)`, and inputs at 16px or more to avoid iOS zoom-on-focus. Both are in Ahmad's tips list.[31]

**Tap targets**
- [ ] WCAG 2.5.8 (AA): at least 24×24 CSS px, or enough spacing. WCAG 2.5.5 (AAA): 44×44. Ahmad recommends 44 as a floor, and Material uses 48.[32]
- [ ] Put padding on the `<a>`, not the `<li>`, so the whole visible area is clickable.[32] Grow small icon buttons with a pseudo-element: `a::after { content: ""; position: absolute; inset: -0.5rem; }`. Whole-card links can use `inset: 0`.[32]

**Test routine (about 10 minutes):** check at 320px wide and in landscape. Paste a 40-character German compound word and a long email into every heading. Delete an image. Turn off JS. Zoom to 200% and set a 24px default font.[12] Tab through the page and check focus moves in visual order.[11] Run Lighthouse on a throttled mobile profile.

---

## 6. Performance basics

**Targets** (field data, 75th percentile of visits, mobile and desktop separately): **LCP ≤ 2.5 s**, **INP ≤ 200 ms**, **CLS ≤ 0.1**.[33] LCP above 4 s and CLS above 0.25 count as "poor".[34][35]

**LCP (usually the hero photo or headline)**
- Split LCP into TTFB, resource load delay, resource load duration and render delay. On a healthy page the two "delay" parts are each under 10%.[34]
- The LCP image must be findable in the HTML. A CSS background or a lazy-loader's `data-src` hides it from the preload scanner. If it has to be a background, `<link rel="preload" fetchpriority="high">` it.[34]
- No `loading="lazy"` on it, and add `fetchpriority="high"`.[34] No synchronous scripts in `<head>`. Keep CSS small. Inline CSS only if it's tiny, because inlined CSS isn't cached between pages.[34] Static/pre-rendered HTML is generally best for performance.[34] Use a CDN and long cache lifetimes.[34]
- Images: AVIF/WebP, sensible `srcset` widths, and test compression levels (Squoosh, ImageOptim). There is no universal quality setting.[19]

**CLS**
- Reserve space for images (dimensions or `aspect-ratio`), embeds and maps (`min-height`), and cookie banners (overlay them rather than push content down).[35]
- Animate `transform`/`opacity`, not layout properties.[35]
- Keep pages bfcache-eligible so back/forward navigation restores instantly with no shifts.[35]

**Fonts**
- Use WOFF2 only. Subset with `unicode-range`. Use fewer families. Consider `system-ui` for body text, or one variable font when you need many weights.[36]
- Inline `@font-face` in `<head>` so it's found early. `preconnect` to third-party font hosts. Preload sparingly, because preloading takes bandwidth from other resources.[36]
- `font-display`: `swap` has a 0 ms block period and swaps whenever the font arrives. `optional` blocks for 100 ms and never swaps. Use `swap` for the brand display face and `optional` for body text.[36] Match the fallback with `size-adjust` and the override descriptors to cut swap shift.[35][36]

**My working budget for a small-business homepage** (rule of thumb, not from a source): hero image 150–250 KB AVIF at 1600px or under; 2 font families / 4 files or fewer (~100 KB); CSS under 40 KB unminified; JS under 20 KB (nav toggle, form enhancement); total transfer under 1 MB.

---

## 7. Starting structure for a 5-page small-business site

```
client-site/
├─ index.html  services.html  about.html  work.html  contact.html
├─ css/
│  └─ main.css            ← one cacheable file, layered (see below)
├─ js/
│  └─ main.js             ← <script type="module" src defer>; nav toggle only
├─ img/                   ← exported sizes only (hero-800.avif, hero-1600.avif, …)
├─ fonts/                 ← subsetted .woff2
├─ src-images/            ← originals, not deployed
└─ favicon.svg  robots.txt  sitemap.xml  404.html
```

**CSS architecture: CUBE CSS inside cascade layers.** Andy Bell's CUBE: let global styles do most of the work. **Composition** classes handle layout skeletons (flow, wrapper, switcher). **Utilities** do one job each and carry design tokens. **Blocks** are small components, which end up tiny because everything above them is already handled. **Exceptions** are state variants via `data-` attributes.[37] Wrap these in layers in the order you want them to win. Remember that anything left unlayered beats all layers.[22]

```css
@layer reset, tokens, global, composition, blocks, utilities, exceptions;

@layer reset {                       /* abridged from Andy Bell's reset */
  *, *::before, *::after { box-sizing: border-box; }
  html { -webkit-text-size-adjust: none; text-size-adjust: none; scroll-padding-top: 5rem; }
  body, h1, h2, h3, h4, p, figure, blockquote { margin-block-end: 0; }
  body { min-height: 100vh; line-height: 1.5; }
  h1, h2, h3, h4, button, input, label { line-height: 1.1; }
  img, picture { max-width: 100%; display: block; }
  input, button, textarea, select { font: inherit; }
}
@layer tokens { :root { /* --step-*, --space-*, oklch palette from §1.2 and §4 */ } }
@layer global {
  body { font-family: var(--font-body); font-size: var(--step-0); color: var(--ink); background: var(--paper); }
  h1, h2, h3 { font-family: var(--font-display); text-wrap: balance; }
  p, li { max-inline-size: var(--measure); text-wrap: pretty; }
  :focus-visible { outline: 3px solid var(--accent); outline-offset: 3px; }
}
@layer composition {
  .flow > * + * { margin-block-start: var(--flow-space, 1em); }
  .wrapper { max-inline-size: 75rem; margin-inline: auto; padding-inline: var(--gutter); }
  /* .page grid (§2.1), .auto-grid, .switcher, .with-sidebar (§1.3) */
}
@layer blocks { /* .site-header, .hero, .card, .review, .button, .site-footer */ }
@layer utilities { .visually-hidden { /* … */ } .bg-dark { background: var(--ink); color: var(--paper); } }
@layer exceptions { .card[data-state="featured"] { grid-column: span 2; } }
@view-transition { navigation: auto; }
```

**Page `<head>` order:** charset, viewport, title/description, `preconnect` (only for third-party fonts), the hero image preload (only when it's a CSS background), `main.css`, deferred `main.js`. Every page shares the same header, footer and `.page` grid. Only the middle composition changes, which keeps the five pages consistent while each gets one memorable layout move (overlap hero, full-bleed band, editorial split).

**React/Next.js variant:** use the same layers in `globals.css`, CSS Modules for blocks, and `next/image` (still pass `sizes` and set `priority` on the hero). Pre-render every page statically.[34]

---

## 8. Sources

All of these were read in full (or the relevant full sections) with web_extract or curl between 14 and 15 Oct 2026. No paywalled content was used.

[1] https://zeldman.com/2018/05/02/transcript-intrinsic-web-design-with-jen-simmons-the-big-web-show — Jen Simmons with Jeffrey Zeldman — Transcript: Intrinsic Web Design (The Big Web Show), 2 May 2018
[2] https://talks.jensimmons.com/OlkvV7/designing-intrinsic-layouts — Jen Simmons — Designing Intrinsic Layouts (An Event Apart Seattle talk slides), March 2019
[3] https://resilientwebdesign.com/chapter5 — Jeremy Keith — Resilient Web Design, Chapter 5: Layers (free online book), 2016
