# Gravity Well Grid

The page background is a fine square wireframe grid that sags into a soft funnel under the pointer, like a rubber sheet holding a weight. The funnel chases the cursor on a slightly bouncy spring, overshoots when the pointer stops, then settles. When the pointer moves fast, the funnel tows the nearby lines behind it in a short wake. While the pointer is still, a slow ring ripples outward from the centre, so the funnel seems to breathe. In front of the grid sits a calm two-column portfolio layout: a headline and a short project list on the left, and a preview card on the right. The card swaps to whichever project row is hovered, focused or tapped. Good fits: designer or engineer portfolios, studio landing pages, developer-tool heroes, or any page where the background should react to the visitor without competing with the text.

## Result

One `index.html`, no build step, no libraries, plain Canvas 2D. A dark full-viewport canvas strokes one path of warped grid lines over a faint warm glow. Above it in the DOM: top bar, two-line headline, four project rows, one call-to-action button and a 16:10 preview card. Only the grid moves. With no input, the funnel rests lower left and breathes.

## Visual design

**Page.** Background `#0F1012`. Primary text `#F3F1EC` (warm off-white). Muted text `#8F8C86`. Dim text `#6B6964`. Font: Inter 400/500/600/800 from Google Fonts, plus "Instrument Serif" italic 400 for one accent word on the card. Antialiased. `overflow-x: hidden` on `html` and `body` at every width. At 1024 px and wider the page fits in one viewport and does not scroll vertically. Below 1024 px it scrolls vertically.

**Layers (z-order).**
- `canvas` is `position: fixed; inset: 0`, z-index 0, with `aria-hidden="true"`.
- The content shell is z-index 2, `max-width: 1280px`, centred, padding `28px clamp(20px, 4.2vw, 60px) 40px`, flex column, `min-height: 100svh`.
- Shell `pointer-events: none`; top bar, left column and card `auto`, so the window listener sees moves everywhere.

**Top bar.** Flex, space-between, align centre, 18 px gap. No border or rule under it.
- Left: wordmark "Orrin Vale" (14 px, 600, `#F3F1EC`, letter-spacing -0.01em), 14 px gap, "Interface designer, Lisbon" (12 px, `#8F8C86`, hidden below 520 px).
- Right: three text links, "Projects", "Writing" and "Studio" (12 px, `#8F8C86`, gap 22 px). They turn `#F3F1EC` on hover or focus over 180 ms. These are plain links, not buttons.

**Main.** CSS grid with columns `1.05fr 0.95fr`, gap `clamp(32px, 4vw, 56px)`, `align-items: center`, flex 1. Below 1024 px it becomes one column: the left column first, then the card, with a 36 px gap.

**Left column.**
- Headline `h1`, two lines: "Interfaces drawn by hand." and, on the next line in `#A8A49C`, "Shipped in working code." Inter 600, `font-size: clamp(34px, 4.4vw, 64px)`, line-height 1.05, letter-spacing -0.035em, solid colour only (no gradient text). At 320 px it must wrap onto at most four lines without overflowing.
- Project list, 34 px below: a `ul` of four `button` rows, with 6 px between rows and no rules, borders or numbers. Each row is a grid with columns `minmax(110px, 160px) 1fr`, padding 13 px 14 px, radius 10 px, solid fill `transparent`, text left-aligned. Column 1 is the project name (15 px, 500, `#A8A49C`). Column 2 is a one-line description (13 px, `#6B6964`, `white-space: nowrap; overflow: hidden; text-overflow: ellipsis`).
  - The active row gets solid fill `#1B1C1F`, name `#F3F1EC` 600, description `#A8A49C`. A hovered row that is not active gets fill `#151618`.
  - Rows, as name / description: "Tidewater" / "Harbour booking flow for ferry crews"; "Lumen Press" / "Reading app built around margins"; "Field Notes" / "Offline survey tool for ecologists"; "Copperline" / "Design system for a regional utility". The first row starts active.
- The single call to action, 28 px below the list: solid pill "Start a project" (Inter 500, 14 px, padding 13 px 22 px, fill `#E9DFCF`, text `#16130F`, hover `#F4ECDF`, focus-visible 2 px outline at 3 px offset). Nothing else looks like a button.

**Preview card.**
- `aspect-ratio: 16/10`, width 100%, radius 8 px, `overflow: hidden`, fill `#18191C`, shadow `0 24px 56px rgba(0,0,0,0.5)`, no border.
- A cover-fit `img` (hover: scale 1.03 over 500 ms, `cubic-bezier(0.2, 0.9, 0.3, 1)`) under a vertical `#07090C` scrim: alpha 0.12 top, 0.03 at 50 %, 0.55 bottom.
- Label block at top 11 %, left 7 %:
  - Line 1, the project word in capitals: Inter 800, `clamp(32px, 4.2vw, 60px)`, line-height 0.9, letter-spacing -0.03em, `#FFFFFF`, text-shadow `0 6px 22px rgba(0,0,0,0.35)`.
  - Line 2, an accent word: Instrument Serif italic, `clamp(24px, 3vw, 44px)`, alpha 0.92, margin-top -6 px, indented 40 % from the left.
- Footer inset 16 px: 10 px uppercase, letter-spacing 0.12em, alpha 0.8; tag left, "View case" right.
- Card content per row, as word / accent / tag: TIDEWATER / harbour / "Service design"; LUMEN / press / "Product"; FIELD / notes / "Research tool"; COPPER / line / "Systems".
- The `img` alt text changes with the row, for example "Tidewater project preview".

**Grid look.** White hairlines at about 0.17 alpha far away, about 0.38 at the funnel centre, over a faint `#F2E4CC` glow. No other colours, particles or neon.

## Assets

Four landscape preview stills, one per row in row order: `assets/preview_tidewater.jpg`, `assets/preview_lumen.jpg`, `assets/preview_fieldnotes.jpg` and `assets/preview_copperline.jpg`. Each is 1200x750 px (16:10, matching the card, so cover-fit crops nothing), JPEG at quality 80, at most 140 KB. Preload all four at start.

**Composition the layout depends on.** The label sits over the upper-left 45 % x 40 % of the frame, and the footer sits over the bottom 12 %. Both areas must be low-detail and mid-to-dark, so white text keeps at least 4.5:1 contrast after the scrim. Nothing in these images feeds the grid math. Landmarks to measure in each generated image: mean luminance (0 to 1) of the label area and of the footer band. If either is above 0.55, raise that scrim alpha by 0.1 and measure again.

**Shared prompt base.** "Landscape photograph, 16:10, for a small preview card on a dark portfolio page. Quiet, natural light and a warm, muted palette: stone, sand, timber, slate and soft olive. The upper-left third must be calm, plain and fairly dark, because large white type will sit there. Keep the main subject in the right half. Keep the bottom strip plain. No text, no logos, no frames, no UI, no people's faces."

Variants to append:
- **tidewater:** "A small ferry moored at a concrete pier in morning haze, ropes and a bollard lower right, grey-green water, sky darkening toward the upper left."
- **lumen:** "An open hardcover book on a walnut desk, a brass lamp casting warm light on the right, the rest in soft brown shadow."
- **fieldnotes:** "A rugged tablet on a mossy boulder in a misty pine forest, a canvas bag beside it, a dark tree line filling the upper left."
- **copperline:** "Oxidised copper cable spools by a painted steel utility cabinet at dusk, warm sodium light on the right, deep shadow on the left."

## Rendering

**Context.** `canvas.getContext('2d', { alpha: false })`. Let `dpr = min(devicePixelRatio || 1, 2)`. The backing store is `round(W*dpr) x round(H*dpr)`, where W and H are `innerWidth` and `innerHeight`. Call `setTransform(dpr,0,0,dpr,0,0)` so all drawing is in CSS px. Recompute on `resize`.

**Constants (recommended values, with safe ranges).**
- Cell size `S = 50` (range 44 to 58 px). Polyline sample step `h = S/6`. Line width 1.3 to 1.5 px.
- Funnel radius `R = 220` (range 180 to 260). Wake radius `Rw = 250`.
- Pinch depth `k = 0.55`. Breathing amplitude `A = 0.12`, angular speed `omega = 4.6 rad/s`, wavenumber `q = 0.03 rad/px`.
- Wake gain `tau = 0.13 s`, wake clamp `Wmax = 70 px`.
- Alpha far `a0 = 0.17`, extra alpha near `a1 = 0.21`.
- Spring stiffness `K = 60 /s^2`, damping `C = 9.5 /s`. This gives a damping ratio of `C/(2*sqrt(K))`, about 0.61, which is underdamped with one visible overshoot.
- **No-fold rule.** Keep `k*(1+A) + 0.61*Wmax/Rw < 0.9`. Under this rule the warp stays monotonic, so lines never cross or tear. Check the chosen values against it at load and log a warning if it fails.

**Warp of a grid point p.** Inputs: funnel centre `c`, wake vector `w` and time `t`.
- `d = p - c`, `r = |d|`.
- If `r > 3.7*Rw`, return p unchanged. At that distance the displacement is under 0.2 px, so no seam is visible.
- `g = exp(-r^2 / (2R^2))`, `gw = exp(-r^2 / (2Rw^2))`.
- `b = 1 + A*sin(q*r - omega*t)`. This term is the ripple that travels outward.
- `p' = p - d*(k*g*b) + w*gw`.

**Wake.** `w = v_c * tau`, where `v_c` is the funnel velocity. If `|w| > Wmax`, scale w down to length Wmax. Verify on screen that the lines visibly trail the motion; if they lead it, flip the sign.

**Built once (and on resize).** Grid origin. The grid is centred on the viewport and extends two cells past every edge, so lines pulled inward never leave a bare margin:
- `ox = round(W/2 - ceil(W/(2S) + 2)*S) + snap`, and the same for `oy` with H.
- `snap = 0.5` when dpr < 2 and `0` when dpr = 2, so undistorted 1.4 px lines land on whole device pixels.
- Lines run up to `W + 2S` and `H + 2S`.

**Per frame.**
1. Fill `#0F1012` over the full canvas.
2. Glow: a radial gradient at `c` with radius `1.5R`, colour `#F2E4CC`, alpha stops 0.09 at 0, 0.05 at 0.3, 0.015 at 0.65 and 0 at 1. Fill only its bounding square.
3. Grid: a single `beginPath()`. Draw each horizontal line as a `moveTo` followed by `lineTo` calls every h px, each point passed through warp. Then draw every vertical line the same way. Call `stroke()` once.
4. Stroke style: a radial gradient centred on `c` with radius `3R` and 11 evenly spaced stops. The stop at fraction f has alpha `a0 + a1*exp(-(3Rf)^2 / (2R^2))`, colour white. Use `lineJoin = 'round'`.
- No per-line gradients, `shadowBlur` or filters. No unseeded randomness in the render path: any added grain uses mulberry32 with a fixed seed.

## Interaction

| Input | Target | Response |
|---|---|---|
| Mouse or pen `pointermove` on `window` | funnel target `T` | `T = (clientX, clientY)` |
| Touch `pointerdown` | funnel target `T` | `T` jumps to the touch point; the funnel springs there |
| Touch `pointermove` (until `pointercancel` or `pointerup`) | funnel target `T` | follows the finger; vertical page scroll is still allowed (`touch-action: pan-y` on the body) |
| `pointerenter`, `focus` or `click` on a row | active project | swaps the card image, word, accent, tag and alt text at once (no fade); updates `aria-pressed` |
| Card hover | card image | scales to 1.03 (CSS only) |

**Integrator.** Semi-implicit Euler at a fixed step of `1/240 s`, driven by an accumulator. The frame dt is `min(now - last, 0.05)` in seconds. Each substep:
- `v += (K*(T - c) - C*v) * dt`
- `c += v * dt`

The fixed step makes the lag and overshoot feel identical at 60, 120 and 144 Hz.

**Rest state.** Before any input, `c = T = (0.30W, 0.80H)`, `v = 0`, ripple running. After touch ends, T stays where the finger left it. On resize before any input, re-place the funnel at those fractions.

## Timeline

Live mode uses a clock `t` that advances by the capped dt only while the loop runs. In capture and seek mode, every quantity is a pure function of t:

- **Cursor path `P(t)`.** Keys `[t, x/W, y/H]` as viewport fractions: `[-1.2, 1.04, 0.95]`, `[-0.6, 0.97, 0.91]`, `[0.0, 0.88, 0.88]`, `[0.8, 0.70, 0.90]`, `[1.5, 0.50, 0.89]`, `[2.2, 0.30, 0.86]`, `[2.7, 0.15, 0.82]`, `[3.05, 0.07, 0.72]`, `[3.4, 0.06, 0.60]`, `[3.7, 0.11, 0.51]`, `[4.0, 0.20, 0.49]`, `[4.4, 0.25, 0.49]`, `[5.0, 0.26, 0.49]`.
  - It sweeps right to left below the card and list, curls up past the content's left edge, and rests between the headline and the list.
  - Interpolate with a time-aware Catmull-Rom (cubic Hermite). The tangent at key i is `(x[i+1] - x[i-1]) / (t[i+1] - t[i-1])`, with end keys clamped.
  - At 1440x900, check that the path never enters a project row's bounding box. If your layout differs, nudge the y fractions until it does not.
- **Funnel track `c(t)`, `v(t)`.** Pre-integrate once from `t = -1.2`. Start with `c = P(-1.2)` and `v` equal to the path's finite-difference velocity there. Step at 1/240 s using `T = P(t)` and store `{c, v}` at every 1/60 s from t = 0 to 5.0. For any t, interpolate linearly between the two nearest stored frames. Rebuild on resize.
- **Ripple.** `b(r, t) = 1 + A*sin(q*r - omega*t)`. Always on.
- **Active row.** Row 1 for the whole clip.
- **Clip length.** 4.0 s. The time from 4.0 to 5.0 s only gives the settle tail something to interpolate against.

## Recording hooks

- `window.__ready()` returns `true` once all four images have loaded and `document.fonts.ready` has resolved.
- `window.__seek(t)` sets a `seeking` flag (the rAF callback then returns early), moves the fake cursor to `P(t)`, forces row 1 active and draws the frame from `c(t)`, `v(t)` and t. The same t must give pixel-identical output.
- `?capture=1` shows a fake cursor: a 36 px SVG arrow with fill `#0E0F11`, a 2.5 px `#FFFFFF` round-joined outline and a soft dark drop shadow. It is `position: fixed`, `pointer-events: none`, z-index 50, and its hotspot is at the arrow tip. The page then plays `P(t)` and `c(t)` from t = 0 to 4.0 in real time and loops. Real pointer input is ignored in this mode.

## Accessibility and resilience

- **Reduced motion** (`prefers-reduced-motion: reduce`, re-checked on `change`): no rAF loop. Draw one static frame with `c` at rest, `v = 0`, `A = 0` and no wake; redraw only on resize. The pointer does not move the funnel. Row swapping still works; the card hover scale is off.
- **Pausing.** An IntersectionObserver on the hero shell stops the rAF loop below 1 % visibility (narrow screens scroll). A `visibilitychange` listener stops it when `document.hidden`. On resume, reset `last = performance.now()` so the funnel does not jump.
- **Rendering fallback.** Canvas 2D only; no WebGL or WebGL2 is required. If `getContext('2d')` returns null, hide the canvas and give `body` a static CSS grid (two `repeating-linear-gradient` layers, `rgba(255,255,255,0.08)`, S px spacing, over `#0F1012`).
- **Touch.** This follows the table above. Tapping a row activates it. No information is available only on hover.
- **ARIA and semantics.**
  - The canvas has `aria-hidden="true"`. All copy is real DOM text.
  - The rows are `button` elements inside a list with `aria-label="Selected projects"`. Each has `aria-pressed`, and `aria-controls` pointing at the card.
  - The card region has `aria-live="polite"`.
  - Visible focus rings on all interactive elements. Tab order: nav links, rows, the call to action.
- **Errors.** A failed image keeps the card's fill and text and logs one warning. Never throw.

## Acceptance checks

Check each item at 1440x900, 768x1024, 390x844 and 320x640, at DPR 1 and 2.

1. **Rest state on load with no input.** The funnel is centred at (0.30W, 0.80H) with a visible ripple. Row "Tidewater" is active and the card shows TIDEWATER / harbour. Exactly one pill button, "Start a project", is visible.
2. No console errors or warnings (the no-fold warning must not fire with the recommended constants).
3. `document.documentElement.scrollWidth <= innerWidth` at all four widths; headline, list and card fit inside the padding.
4. At 1024 px and above: two columns, no vertical scroll. At 768 px and below: one column, card below the list, touch-drag scroll works.
5. Over 10 s of continuous pointer motion at 1440x900 and DPR 2, the median frame time is 16.7 ms or less, with no frame over 33 ms. Each frame makes exactly one `stroke()` call for the grid.
6. Stopping the pointer abruptly gives exactly one visible overshoot of the funnel, which settles within about 0.8 s. A fast horizontal flick visibly drags nearby lines along the trailing side.
7. The following must never appear: lines crossing, folding or tearing; a visible ring at the cutoff radius; gaps at the viewport edges when the funnel sits in a corner; blurry hairlines away from the funnel at DPR 1.
8. Hover, focus or tap on each row swaps image, word, accent, tag and alt on the same frame. Only one row is ever active.
9. With reduced motion on, one static frame is drawn and no rAF callbacks run (check with a Performance recording). Rows still swap the card.
10. Hiding the tab, or scrolling the hero offscreen at 390 px, stops rAF; returning resumes with no funnel jump.
11. With `getContext('2d')` forced to null, the CSS grid fallback shows and all controls work.
12. `__ready()` becomes true once images and fonts have loaded. `__seek(2.0)` called twice gives identical canvas pixels (compare `toDataURL`). With `?capture=1` the fake cursor never enters a project row and never triggers a row swap.
13. **Palette and style audit.**
    - No purple, violet, indigo or pink anywhere, and no gradient text.
    - No `backdrop-filter`, no translucent glass panels, and no 1 px borders on rows, card or button.
    - No numbered rows and no stats in the hero.
    - No scroll-triggered fades.
