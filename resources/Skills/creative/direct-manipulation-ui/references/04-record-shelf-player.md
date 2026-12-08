# Record Shelf Player

A full-screen photo of a daylit living room becomes a playable record wall. Printed record spines stand on the empty floating shelf in the photo; one album sleeve hangs on the wall above, its vinyl disc half out of the right edge and turning under a chrome tonearm. Pointing at a spine lifts it and names it. Choosing one runs a short sequence: the arm lifts, the disc slides into its sleeve, that sleeve turns edge-on and flies into its shelf slot, the chosen sleeve rotates out of the shelf to face the visitor, its disc slides out and the arm drops. Good fits: record labels, music archives, playlist or radio products, audio hardware, any catalogue where picking one item from many should feel physical.

## Result

One `index.html`, no build step, no libraries: plain DOM, CSS 3D transforms for the sleeves, one Canvas 2D layer for disc and tonearm. The room photo is a fixed background, the page never scrolls, and the top bar holds the only call to action. At rest the record "Low Tide" hangs and plays, its spine sits 7 px above its neighbours, and the now-playing card shows a moving equaliser.

## Visual design

- Page `#EAE6DF`, ink `#141518`, `overflow: hidden` on html and body, `user-select: none`. Fonts: Inter 600/700/800/900 and IBM Plex Mono 500/600 (fallbacks `system-ui`, `ui-monospace`).
- Brand "Fernhall Pressings": a 16 px `#141518` disc with a 5 px `#F0ECE4` centre dot, 8 px gap, wordmark Inter 600 13 px, tracking -0.01em.
- Top bar: fixed, top 18 px, height 36 px, flex space-between, z 40. Left: brand, left padding `round(clamp(ox + frameX * sc, 28, 0.25 W))` so it clears the photo's window frame. Right (padding 28 px, 16 px below 600 px): the single CTA, an `<a>` "Join the listening list", solid `#141518`, text `#F7F4EE`, Inter 600 13 px, padding 9 px 16 px, radius 999 px, hover fill `#2A2C31`. Nothing else in the bar.
- Title block (z 30): kicker in IBM Plex Mono 600 9.5 px, tracking 0.12em, uppercase, `#6B6A66`, city and country only. 7 px below, the title in Inter 900 `clamp(26px, 2.75vw, 40px)`, tracking -0.045em, line-height 0.92, uppercase, broken at the first space, inside an `overflow: hidden` mask. Wide layout: left `0.10 W`, top `0.405 H`, width `0.21 W`. Narrow: centred, top = sleeve bottom + 0.06 S.
- Now-playing card (z 30): solid `#F7F4EE`, radius 12 px, padding 9 px 14 px, no border, shadow `0 14px 32px rgba(24,20,16,0.16), 0 2px 6px rgba(24,20,16,0.08)`. Row, gap 11 px: a 26 px round `#141518` button with a white pause or play glyph built in CSS; title (Inter 700 11.5 px) over side line (Plex Mono 500 9 px, `#77756F`); 4 equaliser bars (2.5 px wide, 2.5 px apart, radius 2 px, `#141518`, bottom-aligned in a 14 px box). Wide: left edge 22 px right of the slid-out disc, top at disc centre + 0.35 Rd. Narrow: centred, bottom 24 px. The play button is a media control, not a CTA.

Records (title / kicker / side line / label colour / code)
1. Low Tide / Porto, Portugal / Side A, house pressing / `#C4502E` / FH-LT
2. Cold Front / Tromso, Norway / Side A, house pressing / `#2A6496` / FH-CF
3. Terracotta Hours / Seville, Spain / Side B, house pressing / `#B8612F` / FH-TH
4. Copper Wire / Glasgow, Scotland / Side A, house pressing / `#9A5C2C` / FH-CW
5. Green Room / Wellington, New Zealand / Side B, house pressing / `#2E6A4C` / FH-GR
6. Dry Season / Marrakesh, Morocco / Side A, house pressing / `#A84A26` / FH-DS

Spines, 46 in shelf order, as NAME colour record(0-based) style weight:
HARROW #1F2632 3 0 1 · LOW TIDE #C4502E 0 4 1.2 · BRASS #D9AE45 5 1 1 · BRACKEN #436B4F 4 0 1.1 · SKERRY #5D7EA3 1 3 1 · PATIO #DB7B4E 2 1 0.95 · HUSH #ECE6D8 4 2 0.85 · OXBLOOD #6E2A2A 3 4 1.2 · CURRENT #2C7E86 1 0 0.9 · COAL #19191C 0 2 1 · SHALE #D9D4C8 2 1 0.9 · COLD FRONT #2E6BA8 1 4 1.2 · LICHEN #708E5D 4 3 1 · ADOBE #B66949 2 0 0.85 · FROST #A2C1D8 1 2 1 · MUSTARD #C88F36 5 4 1 · COPPER WIRE #9A5C2C 3 1 1.15 · BEACON #33506C 1 0 1.1 · THYME #5A714A 4 2 0.9 · RUST #A6472C 5 3 1.05 · QUAY #2B323E 0 1 1 · GREEN ROOM #2F6B4E 4 4 1.2 · GRAVEL #CBBCA5 2 2 0.9 · SPRUCE #1E5F49 4 0 1 · CINDER #3A3A3E 0 1 0.95 · DRY SEASON #B85A2E 5 4 1.15 · SANDBAR #D7A26C 5 2 0.9 · INK #232428 3 0 0.85 · APRICOT #E3A06F 2 1 1 · OATMEAL #E8DFCC 4 4 0.95 · ESTUARY #6E9CAE 1 2 1 · LEMON #E6C240 2 0 0.9 · WALNUT #5A4431 4 3 1.1 · STORM #6C7A86 1 2 0.9 · MARMALADE #CF872F 5 1 1 · VAULT #393A3E 0 4 1.3 · BRINE #2E6E8C 1 0 0.9 · TERRACOTTA HOURS #B4562F 2 4 1.25 · PARCHMENT #EFE9DC 4 1 0.9 · NIGHTFALL #1B2B42 1 3 1.05 · TOFFEE #8A5B36 3 0 0.95 · HAYFIELD #C8A23F 5 4 1 · HOLLY #2F5947 4 2 0.9 · GARNET #9E2C33 0 1 1 · PEWTER #5E6A78 1 0 1.1 · CHALKBOARD #DAD2C2 2 3 0.9.
Initial active spine: LOW TIDE (index 1).

Printed spine (one builder, used on the shelf and on each sleeve's side face): spine colour, then a left-to-right shade (white 0.20 to black 0.30), a top-to-bottom shade (white 0.10 to black 0.16), a 64 px seeded noise tile in `soft-light` at 0.5, top corners 1.2 px, a 1 px dark inner line on the right and light on the left (print shading inside the fill, not a border), a 3 px top highlight and a contact shadow on the bottom 9 %. Ink `#16161A` at 0.84 when luma > 0.62, else white 0.9. Name rotated -90 deg, centred at 52 % height; a 4.3 px mono code ("FH" + first three letters) at 88 %, opacity 0.7. Styles: 0 Inter 800 6.2 px caps with a 4 px ring mark near the top; 1 Georgia italic 7.6 px; 2 mono 600 5.5 px caps, wide tracking, ring mark; 3 Inter 700 6 px caps at 57 % below a solid band over the top 17 % (`#1C1D22` on light spines, `#E9E2D2` on very dark ones, else white 0.86); 4 Inter 900 6.8 px caps with thin rules near the bottom.

Tooltip: 8 px above the spine, solid `#141518`, white Inter 600 10.5 px, padding 5 px 10 px, radius 5 px, shadow `0 8px 20px rgba(0,0,0,0.28)`, title case.

Z-order: photo, shelf shadow, shelf spines, deck canvas, sleeves (old 22, new 23), hovered spine with tooltip (25), text and card (30), top bar (40), fake cursor (50).

## Assets

`assets/room.jpg`, 2752 x 1536 JPEG, background.
- Required: one long, empty, level floating shelf across the middle of the wall, top surface at 55-62 % of image height; bare plaster above it at left of centre for the sleeve; a dark window frame in the left third.
- Measure and store: `shelfL`, `shelfR` (usable shelf ends, x), `shelfTop` (shelf top surface, y), `frameX` (window frame right edge, x).
- Prompt: "Interior photograph of a calm, bright living room, straight-on eye-level view of one wall, 35 mm lens, no tilt. On the left a tall window with a thick matte black frame, soft out-of-focus green trees outside. The main wall is smooth warm off-white lime plaster in diffuse late-morning daylight, gentle falloff to the right. Across the middle of the wall runs one long thin white floating shelf, perfectly level and completely empty. The wall above the shelf, left of centre, is bare. Below: a pale linen lounge chair at lower left, a low light-oak cabinet with two plants at lower right, honey oak floorboards. Cream, oak, sand and charcoal palette. Crisp detail, fine plaster texture, soft realistic shadows. No text, no logos, no people, no wall art. 2752 x 1536."

`assets/c1.jpg` to `assets/c6.jpg`, 1280 x 1280 JPEG, covers in record order, used on the sleeve and cropped into the disc label.
- Required: full bleed, no border, no text, no vinyl or sleeve mockup, main motif inside the central 60 %.
- Measure per cover: label crop `[cx, cy, zoom]` as fractions (default `[0.5, 0.5, 0.7]`).
- Prompt: "Square album cover artwork, full bleed edge to edge, printed-paper grain, no text, no lettering, no logo, no frame, no record shown. <VARIANT>"
  - c1: "Flat screen-print of a small fishing boat on a sea of horizontal slate-blue and sand bands, a large vermilion sun on the horizon, charcoal outlines."
  - c2: "Monochrome photograph of snow-loaded pines in fog, toned cold steel blue and white, heavy grain."
  - c3: "Flat minimal illustration of stacked clay roof tiles and one dark cypress against a pale ochre sky, terracotta and deep teal shadow planes."
  - c4: "Close-up photograph of a coiled copper cable on near-black, warm amber side light, shallow depth of field, film grain."
  - c5: "Paper-cut collage of overlapping fern fronds in forest green, moss and cream, soft shadows between layers."
  - c6: "Graphic landscape of sand dunes under a flat pale yellow sky, one dark acacia on the ridge, rust, ochre and sand."

## Rendering

Geometry (on resize, debounced 150 ms; baked textures rebuilt then, never per frame)
- `DPR = min(devicePixelRatio, 2)`. Cover fit: `sc = max(W/2752, H/1536)`, `ox = (W - 2752 sc)/2`, `oy = (H - 1536 sc)/2`. Narrow layout (W < 900 or W/H < 1.2): `ox = clamp(W/2 - sc (shelfL + shelfR)/2, W - 2752 sc, 0)`, applied as `background-position-x`, so the shelf is centred.
- Sleeve: wide `S = min(0.33 H, 300)` centred at `(0.43 W, 0.345 H)`; narrow `S = min(0.30 H, 300, (W - 40)/1.75)`, `L = (W - 1.75 S)/2`, `T = 0.13 H + 40`. `Rd = 0.475 S`. Disc centre `D(x) = (L + S/2 + 0.67 S x, T + S/2)`, x 0 inside, 1 out.
- Shelf row: x from `max(12, ox + shelfL sc)` to `min(W - 12, ox + shelfR sc)`, bottom at `oy + shelfTop sc`, height `rowH = 0.40 S`, no gaps, `flex-grow` = weight, spine height `rowH (0.92 + 0.012 ((7i + 3) mod 7))`. If row width / 46 < 9 px, show only even indices plus the six title spines (28). Below it a 12 px shadow strip, warm black 0.34 fading to 0, blur 3 px.
- Randomness: seeded 32-bit generator (mulberry-style), seed `1000 + record` for disc and cover, 77 for the noise tile. 1-D value noise = octaves at 7, 23, 83 cells weighted 0.5/0.3/0.2. No `Math.random` in any render path.

Baked per record (offscreen, `S * DPR`)
- Worn cover: image; overlay fine noise (0.14) and 1/16-scale blotches (0.12); soft-light diagonal light (white 0.55 top-left to black 0.45 bottom-right); ring wear as short pale `#F6F0E5` arcs at radii 0.47, 0.46, 0.16 of the size with strength `pow(max(0, 0.3 + 0.7 cos(a - phase)), 1.3)`, noise breaks and about 400 specks, composited `screen`; frayed pale edges deepening toward corners; one faint corner crease; multiply grime in the outer 5 %; a 1 px pale edge.
- Disc: radial `#121214` to `#0C0C0E`; one stroked circle per groove from 0.36 to 0.966 Rd every `max(0.5, Rd/300)` device px, randomly faint white (0.02-0.07) or faint black; dark track gaps at 0.47, 0.575, 0.68, 0.79, 0.895 Rd; about 46 brighter groove runs, 7 scratches, 30 dust specks so rotation reads; lead-in band at the rim, dead-wax ring at 0.346 Rd. Label `r = 0.333 Rd`: label colour, round cover crop at 0.72 r with a thin white ring, ring text "FERNHALL PRESSINGS · TITLE · SIDE · CODE ·" in mono 600 at 0.118 r, set glyph by glyph on radius 0.855 r over 97 % of the circle, grain, edge darkening, `#E2DCD1` spindle hole 0.075 r.
- Sheen source: rings of white grooves only (alpha 0.45-1), brighter lead-in and dead wax, gaps cut out. Disc shadow: blurred circle `rgba(38,28,18,0.42)`, blur 0.07 Rd.

Deck canvas (`aria-hidden`, at `(L - 0.08 S, T - 0.34 S)`, size `2.0 S x 1.66 S`), per frame:
1. Disc shadow at `D + (0.03 S, 0.05 S)`; disc texture rotated by angle.
2. Fixed sheen the disc turns under: mask the sheen source `destination-in` with a two-lobed conic gradient at `psi` (alpha 1 at lobe centre, about 0.4 at +-0.045 turn, 0 past +-0.19, second lobe half a turn away), draw `screen` at alpha `0.92 + 0.08 sin(1.3 t)`. `psi = -1.95 + 0.26 sin(0.85 t) + 0.10 sin(0.37 t + 1.3) + 0.55 (1 - x)`. Add a diffuse cool-white conic on the same lobes, peak 0.20, clipped to 0.34-0.985 Rd.
3. Sleeve-mouth shade clipped to the disc: from `x = L + S`, black 0.62 to 0 over 0.075 S.
4. Tonearm, units Rd, phi from +x with y down. Pivot `D(1) + (0.95, -0.95)`. Stylus = pivot + 1.01 (cos phi, sin phi) + 0.19 (cos(phi + 0.4), sin(phi + 0.4)). Bisect phi on [1.0, 2.4] once: `phiPlay` gives stylus distance 0.80 from D(1), `phiRest` 1.17. Parts: dark plinth r 0.17, steel counterweight from -0.15 to -0.38 (width 0.135), chrome tube width 0.05, chrome gimbal r 0.095 with screw cap, headshell with finger lift, black cartridge, two screws. Chrome = linear stops dark grey, light grey, white, light grey, dark grey; steel one step darker. Shadows are blurred black copies: base offset (0.02, 0.032), blur 0.018, alpha 0.4; arm offset `(0.034 + 0.05 lift, 0.05 + 0.07 lift)`, blur `0.02 + 0.02 lift`, alpha `0.36 - 0.1 lift`. Lift scales the arm `1 + 0.035 lift` about the pivot. Cache by quantised (phi, lift).

Sleeves, the key effect. Two DOM sleeves alternate. Each: root S x S, `perspective: 1500px`; a `preserve-3d` body with origin at left-middle holding the front face (canvas with the worn cover, radius 2 px, paper-edge shadows `1px 1px 0 #CEC4B4, 2px 2px 0 #A09686` plus three soft brown drops, max alpha 0.24) and a side face hinged on the front's left edge with `rotateY(-90deg)`, width d (5 px at rest), holding the printed spine.
- Progress u in [0, 1], `e = 0.5 - 0.5 cos(pi u)`. Shelf spine rect (x, y, w, h) including current lift: `s0 = h/S`, `d0 = w/s0`.
- Left-middle anchor on a cubic Bezier: `P0 = (x + w, y + h/2)`, `P1 = P0 - (0, 1.25 h)`, `P3 = (L, T + S/2)`, `P2 = P3 + (0.04 S, 0.5 S)`.
- `scale = lerp(s0, 1, smoothstep(0.06, 1, e))`, `theta = 90 (1 - smoothstep(0.14, 0.94, e))` deg, `d = lerp(d0, 5, smoothstep(0.06, 0.86, e))`; transform `translate3d(tx, ty, 0) scale(scale) rotateY(theta)`.
- Each frame set `perspective-origin` to `(tx + 0.5 S scale cos theta, S/2 + ty)` so an edge-on sleeve collapses onto its spine line instead of shearing over neighbours.
- The side face shows the shelf-size spine scaled `(d/w, S/h)`, so at u = 0 the sleeve matches the shelf spine exactly. The shelf spine stays in place beneath as the slot marker.

## Interaction

- Mouse or pen over a spine: hover target 1. Lift `= max(24 hover, 7 selected)` px; shadow with `a = lift/24`: `3a 13a 14a` alpha 0.34a and `7a 5a 12a` alpha 0.16a, warm brown. Tooltip opacity on its own spring, rising 5 px as it appears.
- Springs, semi-implicit Euler `v += (-k (x - target) - c v) dt; x += v dt`, dt capped at 0.05 s: hover k 260 c 32, selected k 180 c 27, tooltip k 900 c 60. Rest: all 0 except the active spine at 7 px, no tooltip.
- Click or tap a spine: if idle and not the active spine, swap to its record; the new sleeve leaves from that spine's rect, lift included, captured when its flight starts. Input during a swap is ignored.
- Touch: dragging along the shelf row (`touch-action: none` on the row only) hovers the spine under the finger; release on a spine selects it; a plain tap selects. Hit areas at least 44 px tall, extended upward.
- Keyboard: spines are `<button>`s in a `role="list"` row; focus = hover; Enter or Space selects; focus ring 2 px solid `#141518`, offset 2 px.
- Play button toggles playback, keeps `aria-pressed` in sync. Spin target 200 deg/s playing, 0 paused; `v += (target - v) min(1, 3 dt)`. Paused bars rest at 3 px.

## Timeline

Idle: angle advances by speed times dt; bar i height `4 + 9 (0.5 + 0.5 sin(8.2 t + 1.7 i))` px.

Swap, tau = seconds since click, 1.58 s total, each a pure function of tau:
- Arm lift `smoothstep(0, 0.07) (1 - smoothstep(0.22, 0.30))`; phi play to rest, easeInOutCubic 0.04-0.28.
- Disc x 1 to 0, easeInOutCubic 0.06-0.40; spin factor `1 - smoothstep(0.06, 0.34)`; disc hidden 0.30-1.08 and switched to the new record while hidden.
- Old sleeve u 1 to 0 over 0.30-0.74, then hidden; old spine's selected target 0 from 0.30.
- Title up 105 % over 0.30-0.46 (easeInOutCubic); at 0.52 all text switches and the new title rises from +105 % (easeOutCubic, 0.24 s).
- New sleeve u 0 to 1 over 0.48-1.08; new spine's selected target 1 from 0.48.
- New disc x 0 to 1, easeOutCubic 1.08-1.42; spin factor `smoothstep(1.08, 1.58)`.
- Arm back to play, easeInOutCubic 1.26-1.50; lift `smoothstep(1.24, 1.30) (1 - smoothstep(1.48, 1.56))`.
Any frame needs only tau, the two record indices and the two spine rects.

## Recording hooks

- `window.__ready()` is true once all seven images are decoded and all baked textures exist.
- `window.__seek(t)` stops the live loop and renders demo time t, fully determined by t.
- `?capture=1` shows a fake cursor (40 px SVG arrow, fill `#0B0C0E`, 2.5 px white outline, soft shadow) and plays a 4 s script through the same function:
  - Hovers: spine 17 (BEACON) 0.64-1.02 s, 19 (RUST) 1.02-1.24 s, 21 (GREEN ROOM) 1.24-1.98 s, amount `1 - (1 + k s) e^(-k s)`, k 16 rising, 14 falling.
  - Click at 1.50 s swaps Low Tide (spine 1) for Green Room (spine 21).
  - Cursor: `(0.56 W, 0.45 H)` to spine 17 at 42 % height (smoothstep 0.12-0.72), to spine 21 (0.72-1.44), press scale 0.88 over 1.44-1.66, then from 2.02 a 0.92 s easeInOutCubic glide with a 30 px arc to `D(1) + (0.10 Rd, 0.62 Rd)`.
  - Disc angle integrated from 0 in fixed 1/240 s steps of the speed function.

## Accessibility and resilience

- `prefers-reduced-motion: reduce` (listen for changes): no spin, sheen fixed at `psi = -1.95`, bars static at 3/7/5/9 px, swaps become a 200 ms opacity crossfade with the arm placed directly, hover lifts 6 px instantly. `__seek` still renders full motion.
- IntersectionObserver on the stage plus `visibilitychange` stop rAF when offscreen or hidden; reset the last timestamp on resume.
- No WebGL is used, so no WebGL2 path is needed. Without `createConicGradient`, draw a static radial highlight instead of the sheen. Without `preserve-3d` support or if an image fails, show the cover flat with the disc beside it and swap instantly; report with `console.warn` only.
- Deck canvas and decorative layers `aria-hidden="true"`. Visually hidden `<h1>`: "Fernhall Pressings: pick a record from the shelf and play it." Title and card text are DOM; a polite live region announces "Now playing: <title>" after each swap.

## Acceptance checks

1. 1440 x 900 rest: Low Tide sleeve on bare wall left of centre, disc half out and turning, stylus on vinyl, LOW TIDE spine up 7 px, card right of the disc, spines standing on the photo's shelf surface.
2. 768, 390, 320: narrow layout, shelf centred, 28 spines at 390 and 320, sleeve, disc and arm inside the viewport, no overlap between title, card, sleeve and shelf, CTA unclipped.
3. `scrollWidth === innerWidth` and no vertical scroll at every width.
4. Hover lifts a spine 24 px with tooltip; it settles back with under 2 px overshoot.
5. Clicking COLD FRONT completes in about 1.6 s; the sleeve meets the spine exactly at both ends of each flight with no pop or shear.
6. Clicks during a swap and on the active spine do nothing.
7. Pause spins the disc down within about 1 s; play spins it back.
8. 60 fps at DPR 2 at 1440 x 900; no texture rebuilds or `Math.random` calls during frames.
9. No console errors at any width; `__ready()` turns true; two `__seek(2.0)` calls give identical frames.
10. Reduced motion shows no spin and no flight.
11. Hidden tab or offscreen stage stops rAF.
12. Never present: purple, violet, indigo or pink, gradient text, translucent or blurred panels, borders on panels or chips, numbered rows, stats in hero text, a second CTA, scroll-triggered fades, a stylus off the disc, a disc in front of its sleeve.
