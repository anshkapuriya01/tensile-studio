# Pixel Globe Rift

A full-viewport Earth built from square pixel tiles turns slowly on a near-black field, with a few glowing harbour markers and dashed shipping lanes drawn over it. When the visitor scrolls (wheel, trackpad, swipe or keys), the globe is squeezed from both sides into a thin vertical strip with burning orange edges, the strip collapses into a white-hot seam, and the seam tears open onto a product console painted behind it. Scrolling back runs the same frames in reverse and seals the globe again. Good fits: logistics, monitoring, mapping, fleet or infrastructure products that want to pass from a "whole planet" idea into "here is the actual app".

## Result

One `index.html`, no framework, Canvas 2D only: a full-screen canvas of square tiles on one grid under a solid top bar. Scroll scrubs a 4.2 s timeline (globe, band, seam, tear, console); equal progress always gives the equal frame, and idle loops keep both rest ends alive.

## Visual design

Fictional brand: **Ferrowind**, product **Ferrowind Harbourdesk**, a sea-freight tracking console.

- Page: `html, body` 100% high, `overflow: hidden`, background `#0A0E0D`, text `#EEF2EF`. Google Fonts: Fraunces 400 (headline), Inter 400-700 (UI), IBM Plex Mono 400-600 (labels, glyphs). Title "Ferrowind Harbourdesk". Accent `#F2782B`, warm `#FFB46A`; greens stay between `#0F1A17` and `#D6E6DE`. No purple, violet, indigo or pink; no gradient text.
- Z-order: canvas (z 0, `aria-hidden`), visually hidden copy, hint chip (z 5), top bar (z 10).
- Top bar: fixed, top 16 px, centred, solid `#141A18`, radius 999 px, padding 6/8/6/16 px, gap 20 px, no border, no blur, no transparency. Left to right: an 8 px `#F2782B` square (radius 2) plus "Ferrowind" (Inter 600 13 px); a view switch of two text buttons "Globe" and "Console" (IBM Plex Mono 500 10 px, uppercase, 0.12em, inactive `#8C9A94`, active `#EEF2EF` on a solid `#25302C` pill, `aria-pressed`), which are controls, not calls to action; and the single CTA "Book a walkthrough" (solid `#F2782B` pill, text `#0A0E0D`, Inter 600 12 px, padding 7x14, links to `#walkthrough`). Below 560 px hide the brand word and use gap 12 px; below 360 px the CTA reads "Walkthrough". Bar width never exceeds `100vw - 16px`.
- Hint chip: bottom 20 px, centred, solid `#141A18` pill, IBM Plex Mono 10 px uppercase `#8C9A94`, "Scroll to open the console", shown only while progress < 0.02 (no fade).
- Tile grid: `CELL = max(9, round(0.0135 * min(W, H)))` CSS px (12 at 1440x900). Each tile has a 1.5 CSS px dark gap (at least 2 device px) on its right and bottom.
- Globe: orthographic, radius `R = min(0.40 W, 0.62 H)`, centre `(0.5 W, 0.56 H)`, cropped by the viewport top and bottom. View latitude 12 degrees, view longitude `-28 - 6 sin(0.2 clock)`, light `normalize(-0.40, 0.52, 0.75)`. Land: mix `rgb(48,84,70)` to `rgb(214,230,222)` by `clamp(0.1 + lambert)`, times `0.8 + 0.2 sqrt(z)`, times a hash factor in [0.95, 1.02]; 6 percent of land tiles 20 percent darker. Ocean: mix `rgb(12,20,18)` to `rgb(24,40,35)` by lambert plus rim `rgb(14,40,32) * 0.9 smoothstep(0.8, 1, rho)`. A fringe of `rgb(34,62,52)` tiles flickers at 4 Hz from rho 1.0 to 1.15, density falling to zero.
- Harbour markers: HALIFAX CAHAL (44.65, -63.57), LE HAVRE FRLEH (49.49, 0.11), LAGOS NGLOS (6.45, 3.39), MONTEVIDEO UYMVD (-34.90, -56.20). Each: 11 px `#0A0E0D` square around a 7 px accent square, a ring growing 5 to 18 px while fading 0.75 to 0 at 0.9 Hz (phase step 0.25), and a solid `#0E1412` label chip 12 px to the right (24 px tall, radius 4, no border, 6 px accent square, code `#8FA39A`, name `#F2F6F4`, IBM Plex Mono 600 `clamp(10px, 0.0074 W, 11.5px)`). Hidden when view-space z < 0.08.
- Lanes: HALIFAX to LE HAVRE, HALIFAX to MONTEVIDEO, LAGOS to MONTEVIDEO. 64 slerp samples lifted by `(0.025 + 0.07 angle/pi) sin(pi s)`, back-facing samples skipped. A 1 px `rgba(242,120,43,0.28)` base line, then a 1.7 px `#FF9A52` dash (5 on, 6 off, offset `-36 clock`). One `#FFE3C8` cargo dot per lane (radius 2.6, orange shadow blur 10) at 0.2 laps/s, phases 0, 0.4, 0.75.
- Console (what the tear reveals), painted once per resize into an offscreen canvas at device resolution:
  - Headline at `y = 0.12 H`, centred, Fraunces 400 `clamp(26px, 0.032 W, 46px)`, `#F1F5F2`: "Ferrowind. Every harbour you ship through, on one quiet desk." (two lines below 768 px). Sub-line, IBM Plex Mono 500 11 px, 0.12em, `#B7C6BF`: "LIVE VESSEL TRACKING FOR SMALL FREIGHT TEAMS". No numbers.
  - App window: white, inset 15 percent per side (5 percent below 768 px), top = headline top + 1.9 headline sizes, bottom 4 percent above the viewport bottom, radius 12, shadow `rgba(0,0,0,0.55)` blur 50 offset-y 18, no stroke. Contents laid out in a 1000x680 design space scaled by `min(w/1000, h/680)`.
  - Inside the window: a 34 px title bar (`#F0F2F5`, three window dots, caption "Harbourdesk / Open lanes"); an 18 percent sidebar (`#F5F7F9`) with brand, six icon rows (Open lanes selected on a solid `#E7EBF0` pill, Vessels, Weather, Port notices, Berths, Integrations) and a green "All feeds healthy" footer; a main area titled "Open lanes" with a solid segmented control Day / Week / Month; four borderless status cards (`#F8FAFB`, radius 9) each with a lane name, a status word (Steady `#16A34A`, Busy `#EA580C`, Watch `#D97706`) and a 15-point sparkline; a live chart card 62 percent wide ("Lane pace"); a bars card ("Ships under way", five unlabelled bars, first in accent, rest `#334155` on `#EEF1F5`); and a table (SHIP, ROUTE, LANE, STATUS) with 3 to 7 rows of invented ship names (Gannet Reach, Kestrel Bay, Orla Wren, Slate Heron, Tamsin Gale, Coppice Star, Brine Lark), routes as harbour codes, status pills ON TIME / AHEAD / HELD, first row tinted `#FFF4EA` with a 2.5 px accent bar. Text Inter, `#111827` / `#6B7280`. No figures, no badge counts.
  - Live chart, redrawn every frame inside its card clip: four faint `#EEF1F5` grid lines, x labels "Dawn", "Noon", "Dusk", "Now"; 48 points of `0.5 + 0.16 sin(0.19x + 0.4) + 0.075 sin(0.61x + 2.1) + 0.03 sin(1.73x + 0.9)`, `x = i + 0.6 clock`, joined by quadratic curves through segment midpoints; 2 px `#EA580C` line over an orange area fading alpha 0.22 to 0; head dot white r5 over orange r3.2 with a 1.1 Hz ring; a green "LIVE" tag whose dot alpha is `0.55 + 0.45 cos(4.2 clock)`.
  - Pixel dust: tiles outside the app window, never behind the headline or top bar. Density `(0.55 e^(-d/50) + 0.25 e^(-d/190)) (0.12 + 1.3 cluster)`, d = CSS px distance to the window, cluster = two-octave value noise through `smoothstep(0.3, 0.8)`. Mostly dark greens (r 24-42, g 46-78, b 39-64), rare pale `rgb(210,228,220)`, alpha 0.55-0.95, 40 percent twinkling as `0.72 + 0.28 sin(2.4 clock + phase)`, a quarter carrying a glyph.
- Glyph tiles: IBM Plex Mono 500 at `0.62 CELL`, centred, characters from `0 1 4 7 9 + - = : ; / | < > [ ] { } ~ .`, coloured `rgba(150,204,182,0.62)`, `rgba(196,232,218,0.78)` or `rgba(120,170,150,0.5)`; at most 220 per frame.

## Assets

One image, `assets/land-mask.png`.

- Purpose: decides which globe tiles are land. Sampled 3x3 per tile through an inverse orthographic projection.
- Format: 2048x1024 PNG, equirectangular, longitude -180 at the left edge, latitude +90 at the top row. White land, black sea, 1-bit. No border, graticule, labels, margin or shading; the map fills the 2:1 frame edge to edge.
- Landmarks to verify: longitude 0 at column 1024, equator at row 512. Sample (lat 0, lon 0) in the Gulf of Guinea, which must be sea, and (5, 20) in central Africa, which must be land; otherwise the mask is shifted or flipped.
- Generation prompt (scripted, not an image model, which would distort coastlines): "Rasterise public-domain Natural Earth land polygons at 2x into a black 4096x2048 canvas with white fills, using x = (lon + 180) / 360 * width and y = (90 - lat) / 180 * height, then downsample to 2048x1024 and threshold at 50 percent." Any public-domain mask in this projection works.
- At load, read it once into a `Uint8Array` (red > 127 = land) and discard the canvas.

## Rendering

- Context: Canvas 2D (no WebGL), backing store `W*DPR x H*DPR`, `DPR = min(devicePixelRatio, 2)`. Start when the mask decodes and fonts load (font wait capped at 3 s).
- Grid: `COLS = ceil(W / CELL)`, `ROWS = ceil(H / CELL)` (about 120x75). Per-tile work only in two `Uint32Array` views (tile RGBA, glow RGBA) over `COLS x ROWS` ImageData.
- Built once per resize: globe precompute (per tile: view-space `x, y, z`, lambert, lit colours, rim, and 9 sub-sample lat/lon offsets via `lat = asin(z sin(lat0) + y cos(lat0))`, `dlon = atan2(x, z cos(lat0) - y sin(lat0))`); the console canvas; dust arrays (colour, alpha, twinkle phase, glyph); a device-size tile layer; a one-cell gap pattern for `destination-out`; glow canvases at full, half and quarter grid size.
- Seeded noise: `hash(x, y) = fract(sin(127.1 x + 311.7 y) * 43758.5453)`, 1D value noise, two-octave fbm (weights 0.62, 0.38). Flicker hashes time quantised to 4, 6, 10 or 20 Hz. Never call `Math.random` in render.
- Per frame `render(t, clock)`:
  1. Clear both buffers and the glyph list.
  2. Globe (only while t < 1.82): for each tile, sample the mask at the 9 offsets shifted by the current view longitude, count land hits f, colour = mix(ocean, land, smoothstep(0.30, 0.64, f/9)).
  3. Spine: per row with `ny = (row + 0.5) / ROWS`, `sx(ny) = W * (0.5 + a * (0.058 sin(5.4 ny - 2) + 0.022 fbm(4.2 ny + 1.3) + 0.006 sin(13 ny - 2.2 clock)))`, `a = 0.45 + 0.55 smoothstep(0.25, 1.1, t)`. The band, seam and tear all centre on this wavy line.
  4. Band, seam, tear and dust per the Timeline, writing into the buffers. Record the tile runs that reveal the console.
  5. Compose: fill `#0A0E0D`; clip to revealed runs and draw the console plus live chart; bloom = glow buffer downscaled (smoothed) to half then quarter, drawn with `lighter` at alpha 0.55 (full) and 0.7 (quarter); tile buffer scaled up nearest-neighbour into the tile layer, gaps punched with `destination-out`, layer drawn; then glyphs; then markers and lanes (clipped to the band while it narrows).
- Only these final steps touch full resolution. The bloom is the only blur.

## Interaction

- State: `target` in [0, 1] and `progress` in [0, 1]. The frame is `render(progress * 4.2, clock)`.
- Wheel or trackpad: `target = clamp(target + deltaY * 0.0007)` (multiply line-mode deltas by 16), non-passive listener with `preventDefault`.
- Touch: canvas has `touch-action: none`; each `touchmove` does `target = clamp(target - dy * 0.0025)`, dy in CSS px since the last event, so a swipe up opens.
- Keys: ArrowDown, PageDown and Space add 0.25; ArrowUp and PageUp subtract 0.25; End sets 1; Home sets 0.
- "Globe" sets target 0; "Console" sets target 1. The CTA navigates and does not touch the timeline.
- Integrator: constant-rate chase, `progress += sign(target - progress) * min(|target - progress|, 0.3 dt)` (full open in about 3.3 s). No spring, no overshoot, no damping term, so a given progress always shows the same frame.
- Clock: real time with `dt = min(frameDelta, 0.05)`; it drives idle loops only.
- Rest: target 0 (default) is the turning globe; target 1 is the console. `aria-pressed` flips when progress crosses 0.5.

## Timeline

Total length 4.2 s; every quantity below is a function of t (and of clock for idle loops only).

- 0 to 0.22 s, globe hold: full globe, markers, lanes.
- Marker labels fade out over 0.24 to 0.40 s; lanes over 0.45 to 1.25 s; the globe stops drawing after 1.82 s.
- 0.22 to 1.80 s, band: only a vertical band of globe tiles survives around the spine. Half-width `HW(t)` as a fraction of W follows a monotone cubic (Fritsch-Carlson tangents) through (0.22, 0.66), (0.34, 0.27), (0.50, 0.12), (0.78, 0.065), (1.10, 0.040), (1.50, 0.020), (1.80, 0): fast close, then steady thinning with no plateau. Row half-width `HW * (1 - k (2 ny - 1)^2)` with `k = 0.36 (1 - smoothstep(0.26, 0.95, t))`, giving a lens shape that straightens. Each edge is ragged by `fbm(6.5 ny +/- 1.2 t) * (0.5 + min(3.4, 0.05 hw_cells))` cells plus a per-row jitter of up to 0.45 cell at 20 Hz.
  - Edges: each is one unbroken orange staircase (fill every column between this row's edge and the previous row's). `rgb(255,134,40)`, 12 percent `rgb(255,186,92)`, 6 percent `rgb(122,62,22)`; a second inner edge tile half the time when the band exceeds 3 cells. Glow `0.42 + 0.2 heat`, `heat = smoothstep(1.38, 1.80, t)`, which also lerps edge colour toward the core.
  - Strays (0.23 to 1.62 s): up to 4 tiles per row outside each edge, rarer with distance: dark green `rgb(34,60,50)`, globe tiles at 60 percent alpha, or ember `rgb(214,110,34)`.
- From 1.50 s, seam: spine core 0.5 to 1.1 cells half-width (fbm-varied), alpha `smoothstep(1.66, 1.80, t)`, 14 percent flicker to 45 percent alpha at 10 Hz. Colour runs `rgb(255,126,32)` to `rgb(255,150,48)` to `rgb(255,172,72)` by row heat `smoothstep(1.70, 2.20, t + 0.3 (1 - min(1, 2.2 |ny - 0.5|)))` (middle heats first); white-hot `rgb(255,250,240)` on the middle 10 percent of rows over 1.98 to 2.22 s. Halo `0.9 + 2.7 smoothstep(1.6, 2.1, t)` tiles per side: dark greens, 42 percent with glyphs reshuffled at 6 Hz, ember `rgb(240,128,40)` beside the core, rare pale sparks, 12 percent dropped at 10 Hz.
- 2.22 to 3.55 s, tear: `u = (t - 2.22) / 1.33`, `snap = smoothstep(0.7, 1, u)^1.5`, half-width `A = (0.004 + 0.14 u^1.5 + 0.66 snap) W`, reach `E = 0.03 + 0.42 u^1.2 + 1.2 snap` (fraction of H from centre), row half-width `A (1 - (dy/E)^2)^0.55` ragged by `(1 + 4u)` cells of fbm plus hash jitter. Inside tiles reveal the console; the outer 1.6 cells flash pale (`rgb(238,243,240)` / `rgb(166,184,177)`, 16 percent, 10 Hz); dust weight `smoothstep(0.5, 3.5, depth)`. Fire cools toward `rgb(60,112,92)` by `smoothstep(0.12, 0.55, u)`.
- 3.30 to 3.85 s: all rim, halo and core effects fade to zero.
- 3.85 to 4.2 s: console rest; only dust twinkle and the live chart move.

## Recording hooks

- `window.__ready()` returns true once the mask and fonts (or the 3 s font timeout) are done and the first frame is drawn.
- `window.__seek(t)` cancels the animation loop, sets progress to `clamp(t / 4.2)`, and calls `render(clamp(t, 0, 4.2), t)`. The output depends only on t. A 4.2 s capture at 60 fps is 252 seeks.
- `?capture=1` plays a scripted demo with a fake cursor (14 px white arrow, fixed DOM element, `pointer-events: none`, `aria-hidden`): 0 to 0.8 s it drifts to the globe centre; 0.8 to 4.6 s target ramps 0 to 1 under it; 1.5 s hold on the console; it then presses "Globe" (160 ms scale 0.94) and the rift closes. The script runs on its own clock, not real input.

## Accessibility and resilience

- Meaningful text lives in the DOM: a visually hidden `<h1>` with the headline, a `<p>` with the sub-line, and a short description of the console. The canvas has `aria-hidden="true"` and `role="presentation"`.
- `prefers-reduced-motion: reduce`: no idle loops (clock frozen at 0), no flicker (quantised hashes use a fixed step), no tear animation. Scroll, swipe, keys and the switch snap between two still frames, `render(0, 0)` and `render(4.2, 0)`, flipping when target crosses 0.5. The live chart is drawn once, static.
- Pausing: IntersectionObserver plus `visibilitychange` stop the rAF loop when offscreen or hidden; on resume reset the last timestamp so dt does not jump.
- WebGL2: not used, so a missing WebGL2 never blanks the page. If `getContext('2d')` returns null or the mask fails to load, hide the canvas and show a static fallback: background `#0A0E0D`, the headline and sub-line made visible in the DOM centred at 30 percent of the height, the top bar unchanged.
- Touch: swipe replaces the wheel; control hit areas at least 40x40 px.
- Focus rings: 2 px solid `#FFB46A` outline, 2 px offset. No horizontal scrolling at any width.

## Acceptance checks

Test at 1440x900, 768x1024, 390x844 and 320x640.

1. Rest state at load: globe cropped by the top and bottom edges, swaying slowly, four markers and three dashed lanes visible at 1440, hint chip shown.
2. Tiles stay square, on one grid, with crisp gaps at DPR 1 and 2.
3. Scrolling down plays band, seam and tear in order; each band edge is one continuous orange staircase with no breaks between rows.
4. Scrolling back closes the rift through the same frames; no pop or jump when reversing mid-way.
5. At target 1 the console is readable and sharp, no tiles cover the app window, and no dust sits behind the headline or under the top bar.
6. The headline and sub-line contain no numbers; the top bar has exactly one accent-filled CTA.
7. `__seek(2.0)` twice in a row produces pixel-identical frames.
8. No JavaScript errors at any width; with `land-mask.png` missing, the static fallback appears instead of a blank canvas.
9. `scrollWidth <= innerWidth` at all four widths; the top bar fits at 320 px.
10. 60 fps at 1440x900 DPR 2 in Chrome; frame time stays under 12 ms during the tear.
11. Swipe up opens, swipe down closes; no page rubber-banding.
12. With reduced motion on, only the two still frames ever appear and nothing moves at rest.
13. Switching tabs or scrolling the canvas out of view stops the loop (no rAF callbacks); returning resumes without a jump.
14. Must not appear: purple or pink, gradient text, translucent or outlined panels, numbered rows, scroll fades, shifted or stretched continents.
