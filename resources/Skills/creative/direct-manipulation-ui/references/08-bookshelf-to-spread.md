# Bookshelf to Spread

A shelf of cloth-bound hardcovers, each a CSS 3D box with spine and cover painted per pixel once at load. The row is a closed loop inside a fixed frame: drag or wheel spins it, and the page never scrolls sideways. Hovering a spine slides that book forward and turns its cover to the viewer while neighbours part. Clicking sends the same book across the screen into a single-book spread as a paper sheet swings open. Below 768 px the books lie flat in a vertical pile dragged up and down. Good fits: small publishers, binderies, labels, archives, any catalogue of 10 to 30 physical items.

## Result

A full-viewport warm paper hero: masthead, headline, subline, one pill CTA, and an endless 20-book shelf in the bottom 60% with one book pulled out. Opening a book turns the hero into a spread (details left, enlarged book right); the single CTA node travels from under the subline to under the description.

## Visual design

- Page: background `#F2EDE3`, text `#1B1915`. Fixed radial wash at 50% 40%: `#FBF8F1` 0%, `#EFE9DC` 70%, `#E2DACB` 100%, plus a `#3A3328` dot speckle (0.7 px dots, 5 px grid) at opacity 0.04 from a tiny repeating canvas.
- Fonts (Google): Libre Caslon Display 400 and Libre Caslon Text 400/700/italic for display and spine foil, Instrument Sans 400/500/600 for body, IBM Plex Mono 400/500 for labels.
- Hero element: `section.hero` with `height: 100svh`, `min-height: 620px`, `position: relative`, `overflow: hidden`. `html, body` get `overflow-x: clip`. Nothing may be wider than the viewport.
- Z-order, back to front: background wash (0), shelf stage (1), paper sheet (2), copy layer (3), masthead and controls (4), fake cursor (10).
- Copy (invented brand):
  - Masthead at top 22 px, centred: "HARROW BINDERY" in Libre Caslon Text 700, 15 px, letter-spacing 0.28em, `#1C1A16`.
  - Headline 18 px below: "Bound by hand, made to be reread." in Libre Caslon Display, `clamp(26px, 3.4vw, 46px)`, line-height 1.04, `#1A1814`.
  - Subline 10 px below: "Cloth spines, woodblock covers, a short list printed each season." in Instrument Sans 15 px / 1.5, `#1B1915` at 68% (`#5E5850`), max-width 46ch.
  - The one CTA, 18 px below: "Reserve this volume". IBM Plex Mono 500, 11 px, uppercase, 0.14em, padding 12 px 22 px, radius 999 px, solid `#1E1B17` fill with `#F4EFE5` text. Hover and focus: fill `#7A3B22` over 0.2 s. No border.
  - "Back" control (detail only), top 24 px, left 32 px: IBM Plex Mono 11 px uppercase, `#4A453D`, solid `#E6DFD1` pill, padding 6 px 12 px.
  - "Next volume" control (detail only): a text button with the same styling as Back, placed 12 px to the right of the CTA. It is navigation, not a second call to action.
- Shelf: groundY = round(H × 0.86). Spines touch each other edge to edge. Under them lies a 60 px shadow band in `#2A1F14`, fading in alpha from 0.28 at 0 px to 0.14 at 3 px, 0.05 at 12 px and 0 at 40 px.
- Pulled-book caption: the book title in Libre Caslon Text italic 17 px, `#4A453D`, centred 16u below the book.
- Spread (desktop): the copy column starts at left 8vw, width `min(460px, 38vw)`, vertically centred. Order: meta line (IBM Plex Mono 10 px uppercase 0.16em, `#7C766C`), 12 px gap, title (Libre Caslon Display, `clamp(42px, 5vw, 72px)`, line-height 1.0, letter-spacing -0.015em), 20 px gap, description (Instrument Sans 15 px / 1.65, `#4E4941`), 28 px gap, then the CTA row. The book stands centred at (0.70 W, 0.53 H).
- Meta format: `EDITION {roman} · {CATEGORY}`. No years, counts or prices anywhere in the hero.
- No purple, violet, indigo or pink; no gradient text; pills and panels are solid fills with no border, stroke or glass.

### Catalogue (shelf order)

Columns: `title|cloth|material|foil|stamp cell|decoration|w|h|print|edition|category|description`. Spread title = Title Case of the spine title.

```
SALT MARSH|#2E5B57|cloth|gold|0|rules|78|0.92|tide|III|ESTUARY|Reed beds and mud creeks at slack water.
SLOW FERRY|#1F3355|cloth|gold|1|bands|90|0.97|tide|IX|RIVERS|Six river crossings drawn from the deck.
HONEY ROW|#C8973A|paper|ink|3|rules|76|0.90|orchard|V|APIARY|Straw skeps and the walls that shelter them.
HIGH PASTURE|#3F5A3A|cloth|gold|5|rules|84|0.95|ridge|VII|UPLAND|Summer grazing above the tree line.
STONE CROSSING|#9A4A28|cloth|cream|17|none|88|0.98|viaduct|II|BRIDGES|Rubble arches measured on foot.
NIGHT WATCH|#1D1D1F|cloth|silver|2|bands|82|0.94|ridge|XI|NOCTURNE|Moonlit ridgelines and the huts facing them.
QUINCE|#E5DBC4|paper|blue|4|rules|70|0.88|orchard|XIV|BOTANY|Old fruit varieties, branch by branch.
NORTH WIND|#284A8C|cloth|silver|22|bands|94|1.00|ridge|IV|WEATHER|Frost, snow and the shapes wind leaves.
MILL RACE|#6A2A22|cloth|gold|18|rules|80|0.93|viaduct|VIII|WATERWAYS|Weirs, sluices and turning wheels.
PEAR AND HIVE|#4D5E44|cloth|gold|25|rules|86|0.96|orchard|I|GARDENS|A walled orchard from blossom to harvest.  (rest book A)
GREY HARBOUR|#33475B|cloth|gold|7|bands|92|0.97|tide|XII|COAST|Breakwaters recorded at low water.
LIMEWORKS|#E8DFCA|paper|ink|16|rules|72|0.89|viaduct|VI|INDUSTRY|Kilns and quarry faces left to the ivy.
HERON LIGHT|#B23A24|cloth|cream|0|rules|90|0.98|tide|XV|MONOGRAPH|One estuary watched for a year from one reed hide, printed in vermilion on cotton rag.  (demo book B)
FERN HOLLOW|#1F5A40|cloth|gold|9|rules|78|0.92|ridge|X|WOODLAND|Shaded gullies and fern banks.
TOLL HOUSE|#B0612E|cloth|cream|19|bands|84|0.95|viaduct|XIII|ROADS|Small buildings on old turnpikes.
SNOWLINE|#1E3160|cloth|silver|23|rules|80|0.93|ridge|XVI|WINTER|Where the snow stops, month by month.
WHEAT SHEAF|#D2A441|paper|ink|26|rules|74|0.91|orchard|XVII|HARVEST|Threshing barns in late summer light.
DEEP WATER|#1F5B57|cloth|gold|15|bands|88|0.99|tide|XVIII|SEA|Drift nets and working hulls.
KEYSTONE|#E4DAC2|paper|ink|12|bands|76|0.94|viaduct|XIX|ARCHIVE|Locks and keys from a closed records office.
SEVEN STARS|#1B1B1E|cloth|gold|28|bands|90|0.97|ridge|XX|ASTRONOMY|Night skies over the high moor.
```

Foil gradients (5 stops left to right, plus a shine factor that scales the highlights):
- gold: `#6B4E1F #D6B463 #F4E2A2 #A47F38 #7A5A25`, shine 1.0
- silver: `#7A7F83 #D8DBDA #FDFDFB #A6ABAD #7E8388`, shine 1.0
- cream: `#E8DBBE #F4EAD4 #EDE0C4 #F6EDDA #E5D6B6`, shine 0.35
- ink: `#1F1B16 #29231C #1D1914 #27211A #211C17`, shine 0
- blue: `#22408F #2C4AA4 #23419A #2E4EAB #22408F`, shine 0

## Assets

All files go in `assets/`. Each print is a single ink on pure white, so the code can multiply it onto paper colour.

- `print_tide.jpg`, 1024×1024 JPEG, books 1, 2, 11, 13, 18, cover ink `#B23A24`. Prompt: "Square hand-carved woodblock print: a grey heron in shallow reeds in the left foreground, two flat-bottomed fishing boats moored on a wide estuary behind, a low line of dunes, sky cut as long horizontal gouge lines with two rounded clouds. Edge to edge, no border. Crisp gouges, fine hatching on the water, slightly uneven ink pressure. One vermilion ink `#B8402A` on white `#FFFFFF`. No text, letters, signature or logo. Legible at 280 px wide."
- `print_ridge.jpg`, 1024×1024 JPEG, books 4, 6, 8, 14, 16, 20, ink `#233F7E`. Prompt: "Square woodblock print, mostly solid ink block: three layers of steep pine ridges, a full moon upper right, stars and far snow left as bare paper, carved hatching on the slopes. Edge to edge. One deep blue ink `#233F7E` on white `#FFFFFF`. No text, letters, border or signature. Legible at 280 px wide."
- `print_orchard.jpg`, 1024×1024 JPEG, books 3, 7, 10, 17, ink `#2F3A2A`. Prompt: "Square fine-line engraving with stipple: a fruiting pear branch arching from the lower left with four pears and broad leaves, three honeybees in the upper half, a small straw skep lower right. Dense dot shading, crisp contours. One olive-graphite ink `#2F3A2A` on white `#FFFFFF`. No border, text or signature. Legible at 280 px wide."
- `print_viaduct.jpg`, 1024×1024 JPEG, books 5, 9, 12, 15, 19, ink `#9A4E2A`. Prompt: "Square linocut: a five-arch stone railway viaduct over a slow river, seen straight on, arches reflected below, block masonry in short parallel strokes, a meadow strip along the bottom. Edge to edge. One terracotta ink `#9A4E2A` on white `#FFFFFF`. No text, letters, border or signature. Legible at 280 px wide."
- `stamps.png`, 1536×768 PNG, 8×4 cells of 192 px, black RGB with ink in alpha, each glyph centred with at least 16 px margin. Cells 0–31: heron, sailboat, crescent with two stars, honeybee, pear, pine, wave, anchor, compass star, fern frond, acorn, oil lamp, iron key, quill, carp, oak leaf, round arch, viaduct, windmill, hourglass, hand bell, owl, snowflake, rayed sun, scallop, straw skep, wheat sheaf, swan, five stars, twin peaks, hare, fox. Generate two 4×4 sheets, cut, convert darkness to alpha, pack. Prompt: "Specimen sheet of sixteen small linocut emblems in a strict 4 by 4 grid, equal size, each centred in its cell with wide blank gutters. Bold simple silhouettes with a few gouge lines, readable when stamped 40 px tall on a cloth spine. Black `#111111` on white `#FFFFFF`. No frames, text, numbers or logos. In order: [16 names]."
- Landmarks to check in each print: the main subject must sit inside the band the cover uses (cover rows 36% to 88% of the cover height; see Rendering). Measure the subject's bounding box in your own image, and if it falls outside that band after cover-fit, shift the crop centre `cropY` (default 0.5) per print so the subject stays fully visible. Store `cropY` in a per-print table.

## Rendering

- No WebGL. The build uses DOM, CSS 3D transforms and 2D canvases. `dpr = min(devicePixelRatio, 2)`.
- Geometry (desktop): `Hmax = min(0.56 H, 0.40 W)`, `u = Hmax / 580`. For each book: spine width `T = round(w·u)`, height `bh = round(Hmax·h)`, board depth `D = round(0.66·bh)`. Eye height `eyeY = groundY − Hmax − max(80, 0.12 H)`.
- DOM per book: an outer wrapper of size T × bh, positioned only by `translate3d`, with its own `perspective` and `perspective-origin: 50% (eyeY − (groundY − bh))px`, so every book shares one eye line. Inside it, a `preserve-3d` box with transform-origin (T/2, bh/2, −D/2). Faces, all with `backface-visibility: hidden`: spine canvas at z = 0; head (T × D, rotateX 90° about its bottom edge, page-line stripes from `#EDE5D3` to `#CEC3AB`); fore-edge (translateZ(−D) rotateY(180°), `#D7CCB5` with a striped page stack); cover canvas (D × bh, at left T, rotateY 90° about its left edge, created lazily).
- Seeded noise: `mulberry32(seed)` drives one tileable 256 px value-noise field. Derive grain (per pixel), fibre (fbm with cell 8 and 3 octaves) and mottle (fbm with cell 64 and 4 octaves). Seed each book's paint with `1000 + index`. Nothing in the render path calls `Math.random` or depends on time.
- Spine paint (once, at dpr):
  1. Foil layer (offscreen): at 4.5% bh a raised cord (7u: dark, light, dark) or double rule (12–88% of T, 1.1u and 0.7u, 3u apart); the stamp, `min(0.6 T, 54u)`, from its atlas cell, foil gradient applied with `source-in`; the title rotated 90° clockwise, Libre Caslon Text 700 at `min(0.66 T, 62u)`, tracking 3%, scaleX ≥ 0.5 (shrink font first); a second cord or rule at 84% bh; a keyline box 22u above the tail with "HB" (Instrument Sans 600, 6.5u) over the numeral (Libre Caslon Text 700, 12u).
  2. Pixel pass: cloth weave with ~1.1 px period, `v *= 1 + (weave − 0.85)·0.6`, threads varied by grain (paper instead: grain ±5%, fibre ±6%); mottle ±8%; deboss up to −30% where foil alpha 1 CSS px down-right is higher; wear within 3 px of edges and 10 px of corners toward `rgb(212,202,184)` (paper: darker), strength 0.75–1.25 per book; foil at its alpha, 35% in a noise speckle, fading with wear, brightness × weave × mottle × shine. Round-spine shade over column q ∈ [0,1]: `S(q) = 0.72 + 0.40·sin(πq)^0.85 + 0.10·exp(−((q − 0.3)/0.1)²) − 0.20·clamp((q − 0.76)/0.24)²`. Tail darkening over 14 px (to −30%), 2.5 px head-edge light, corner radius 2 px top, 1 px bottom.
- Cover paint (D × bh at 1.25·dpr): paper `#ECE4D1`, cloth strip `max(16u, 0.3 T)` in spine colour. Print multiplied and cover-fit into x ∈ [strip + 0.085 D, 0.925 D], y ∈ [0.36 bh, 0.88 bh]: `s = max(boxW, boxH)/1024`, centred, y offset `(cropY − 0.5)·(1024 s − boxH)`. Title in the print's ink, Libre Caslon Text 700 at 0.155 D (shrink to fit), last word on its own line, line-height 0.9, ending 4.5% bh above the print; 28u rule at 6% bh; imprint "HARROW BINDERY · {roman}" IBM Plex Mono 500 7.5u at 95% bh, `#3A3026` 55%. Pixel pass: grain, uneven ink, hinge groove 4–7 px right of the strip, yellowed edges, corners toward `rgb(196,186,168)`, light `L = 1.035 − 0.07·(0.55 x/D + 0.45 y/bh)`. Paint A and B covers at boot, others in `requestIdleCallback` (fallback `setTimeout` 60 ms).
- Per frame, only transforms and opacities change. For each book with pull amount e ∈ [0,1]:
  - `rotY = −107°·e` (17° past facing, so the board edge shows)
  - `tz = (D/2 − 0.45 T + 28u)·smoothstep(0, 0.7, e)`
  - lift `y = −11u·sin(πe)·(1 − 0.4e)`
  - perspective = `lerp(4200u, 1850u, smoothstep(0, 0.6, e))`
- Slot width: project the four bottom corners of the rotated box through its perspective (`x' = x·P/(P − z)`) and take max − min. Add `16u·e` on each side. Neighbours then part by exactly the space the turned book needs.
- Loop layout: state `(anchorIdx, anchorX)`. Place the anchor book's centre at anchorX, then walk right and left adding slot widths. Total row length is `L = Σ slots`. Wrap every centre into `[W/2 − L/2, W/2 + L/2)`. If `L < W + 2·maxSlot`, build a second copy of the DOM nodes that reuses the painted canvases through `drawImage`, and lay out 2N slots. Snap resting spines (e < 0.01) to whole device pixels.
- Active-book shadow: a blurred `rgb(30,21,12)` rectangle as wide as the projected width (opacity 0.42 e, offset 20u/10u, blur 15u; in the spread 0.27, 30u/30u, 42u), plus a radial contact shadow 18u tall along the projected bottom edge. Caption opacity is `smoothstep(0.55, 1, e)`.
- Detail pose for glide g: move the book centre to (0.70 W, 0.53 H), `rotY = −99° + sway`, scale up to `0.70 H / bh`, perspective 2300u. Shelf opacity is `1 − smoothstep(0.3, 0.8, det)`, and the shelf scales by `1 + 0.6·det^1.7` about the opened book. Headline and subline opacity is `1 − smoothstep(0, 0.35, det)`.
- Paper sheet: a div filled with a 100° gradient from `#F7F3EA` to `#EEE8DB`, with the speckle, a fold shadow on its right edge and box-shadow `−14px 6px 34px #2A1F1433`. It is hinged at the cover's left edge, swings from −92° to 0 by `smoothstep(0, 0.5, sheet)`, and grows to full height + 80 px and width `hingeX + 60` (never wider than W) by `smoothstep(0.22, 1, sheet)`. Shade it `#2A2016` at `0.13·(angle/92)^1.6`. Fade it out with `sheetFade`.
- Copy stagger driven by `copy`: meta and title at `smoothstep(0.10, 0.55)`, rising 16 px; description at `(0.30, 0.75)`, rising 14 px; CTA row at `(0.48, 0.95)`, rising 12 px. The CTA's position is `lerp(restSlot, spreadSlot, smoothstep(0.2, 0.9, det))`, measured from two invisible placeholder boxes.
- Stacked mode (W < 768): stack window starts 20 px below the subline, height `clamp(280px, 52svh, 500px)`, inset 16 px, `overflow: hidden`, `touch-action: none`. Wrappers get an extra `rotate(−90deg)`: spines become horizontal rows reading left to right, length `round(min(W − 32, 560)·h)`, thickness `round(0.44 w)`, centred; the loop runs along y with the same anchor model. Pull: translateX `+0.08 W`, scale 1.04, shadow, no cover turn. Opening lerps rotateZ −90° → 0 by g, so the same node stands and turns its cover at (0.5 W, 0.30 H), height `0.40 H`; copy runs full width below, 20 px side padding.

## Interaction

- Pointer enter on a spine (desktop, no drag in progress, detail closed): that book becomes `hover`, `anchorIdx = i` and `anchorX = its current centre`. It stays under the cursor while the row opens around it.
- Drag: pointerdown on the stage plus more than 8 px of movement starts a drag (call `setPointerCapture`). The hovered book's pull target drops to 0. `anchorX += dx` (or `anchorY += dy` when stacked). On release, keep the release velocity v (px/s, averaged over the last 80 ms) and let it decay as `v *= exp(−dt/0.32)` until |v| < 5. A pointerup with under 8 px of travel counts as a click.
- Wheel over the stage element only: `anchorX −= (deltaX || deltaY)·0.9` (wheel delta mode 1 = 16 px per line), then call `preventDefault`. Wheel input elsewhere in the hero scrolls the page as usual. The stage covers only the shelf band, so the masthead area always scrolls the page.
- Click on a book: write its meta, title and description into the copy layer and set `detailOpen = true`. Next volume = `(selected + 1) mod N`, re-anchored at the screen centre. Back or Escape closes. While `det > 0.4` the shelf ignores pointer and wheel input.
- Touch: there is no hover. The first tap on a book that is not pulled pulls it. A tap on the pulled book opens it. A vertical drag in the stack window (or a horizontal drag on the desktop layout at tablet widths) spins the loop with the same inertia.
- Keyboard: every book wrapper is a `button` with `aria-label="{Title}, edition {roman}"`. Left/Right (Up/Down when stacked) moves hover to the next book and centres it. Enter opens it.
- Springs: semi-implicit Euler, 4 substeps per frame, `dt = min(frameDt, 0.05)`. `a = −k(x − target) − c·v`, then `v += a·h`, then `x += v·h`. Pull: k 160, c 20. Glide: k 100, c 18. Detail: k 72, c 17. Derived values: `sheet = clamp(1.15·det)`, `sheetFade = 1 − smoothstep(0.8, 0.99, det)`, `copy = smoothstep(0.3, 1, det)`.
- Rest state: book 10 "Pear and Hive" fully pulled (e = 1) and centred at W/2. Every other book has e = 0, det = 0, and the CTA sits under the subline.
- Resize: rebuild geometry after a 160 ms debounce, keep hover and selection, and re-anchor hover at W/2.

## Timeline

Closed-form spring for capture: `σ(τ; ω, ζ) = 0` for τ ≤ 0. Otherwise, with `ωd = ω·√(1 − ζ²)`, `σ = 1 − e^(−ζωτ)(cos ωdτ + (ζω/ωd) sin ωdτ)`; for ζ ≥ 1 use `1 − e^(−ωτ)(1 + ωτ)`. Landed version: `Σ(τ; ω, ζ, end) = lerp(σ, 1, smoothstep(0.55·end, end, τ))`. A = rest book 10, B = book 13. One loop is 5.0 s. Every value below is a pure function of t:

- 0.00–0.40: rest. Cursor on A's cover.
- Drag: cursor presses on A at 0.45 s and moves 2.2 average slot widths left by 1.15 s. `anchorX = W/2 − 2.2·slotAvg·smoothstep(0.45, 1.15, t)`. A's pull `eA = 1 − Σ(t − 0.45; 9.5, 0.86, 0.6)`.
- 1.15–1.40: cursor lifts and moves onto B's spine along a 14 px upward arc, `smoothstep(1.15, 1.40)`.
- Pull B: `eB = Σ(t − 1.40; 9.0, 0.70, 0.78)`. Anchor moves from B's current centre to W/2 by `Σ(t − 1.40; 8.6, 1.0, 0.70)`.
- Press at 2.05 s: `press = exp(−((t − 2.05)/0.045)²/2)`, cursor scale `1 − 0.16·press`.
- Glide `g = Σ(t − 2.12; 6.2, 0.84, 1.0)`; `det = smoothstep(2.2, 2.95)`; `sheet = easeInOutCubic((t − 2.08)/0.8)`; `sheetFade = 1 − smoothstep(2.86, 3.30)`; `copy = smoothstep(2.45, 3.40)`; zoom = `smoothstep(2.12, 2.86)`; `sway = −2.2°·smoothstep(3.0, 4.4)`.
- Cursor glides to the CTA's spread slot along a 26 px downward arc, `smoothstep(2.2, 3.4)`. CTA hover fill `smoothstep(3.5, 3.75)`.
- 3.75–5.0: hold. Record 4.6 s at 60 fps.

## Recording hooks

- `window.__ready()` returns true once fonts, the four prints and `stamps.png` have loaded, the shelf is built and the A and B covers are painted.
- `window.__seek(t)` sets a flag that stops the live loop and draws exactly the timeline frame for t. Repeated calls with the same t give identical pixels.
- `?capture=1`: plays the timeline in a loop of `(now/1000) mod 5.0`, disables CSS transitions on the CTA, and shows a fake cursor: a 40 px SVG arrow with path `M5 3.5 L26 16.5 L16.5 18.8 L12.2 27.5 Z`, fill `#0B0C0E`, white stroke 2.6 px, hotspot at (4, 4). In capture mode the stacked layout scales all cursor waypoints from book and CTA rects measured at runtime.

## Accessibility and resilience

- Reduced motion (`prefers-reduced-motion: reduce`): no springs and no inertia. Pull is either 0 or 1, crossfading over 120 ms. Drag moves the loop 1:1 and stops on release. Each wheel notch steps exactly one book. Opening shows the book in its spread pose at once, skips the sheet and fades the copy in over 150 ms. Capture and `__seek` still work.
- Loop control: `requestAnimationFrame` runs only while the hero intersects the viewport (IntersectionObserver, threshold 0) and `document.visibilityState === 'visible'`. Within that, stop scheduling once every spring has |x − target| < 1e−4 and |v| < 1e−3 and inertia has ended, and resume on input. Reset the frame timestamp on resume so the first dt is not huge.
- No WebGL is used, so WebGL2 is never needed. Fallback for the CSS 3D path: if `CSS.supports('transform-style', 'preserve-3d')` is false or `getContext('2d')` returns null, render flat spines as solid-colour divs with the title in DOM text, and open the detail as a simple swap with no 3D.
- Canvases and the sheet carry `aria-hidden="true"`. Titles, meta and descriptions live in the DOM. The copy layer has `aria-live="polite"`. Focus moves to the spread title when the detail opens and back to the book's button when it closes. Focus rings: 2 px solid `#7A3B22` outline, offset 3 px.
- If an image fails to load, paint that cover as plain paper with title and rule only, and use foil rules instead of the stamp. Never throw an error.

## Acceptance checks

1. At 1440×900, after `__ready()`: "Pear and Hive" is pulled and centred at x = 720 ± 1 px, its cover faces the viewer turned about 17° past square, the caption shows below it, and every other spine stands flush on the ground line.
2. At 1440, 768, 390 and 320 px wide: `document.documentElement.scrollWidth === innerWidth`, and dragging or wheeling the shelf never changes `scrollX`.
3. At 390 and 320 px the books lie as horizontal rows in the stack window with readable left-to-right titles. A vertical drag spins the pile, and the page still scrolls when the drag starts outside the window.
4. Exactly one element with the CTA role exists in the DOM at every det value, and it moves rather than duplicates.
5. Hovering any spine pulls it out under the cursor with no jump in its x position. Neighbours part, with no overlap and no gap between box faces.
6. Dragging the loop past 3 × L never shows a seam, a missing book or a doubled book in one frame.
7. Opening a book shows the same node travelling to the spread with no crossfade between copies. Back returns it to the shelf.
8. Frame rate stays at or above 58 fps at dpr 2 during drag and while opening, and no canvas painting happens after boot apart from idle cover painting.
9. No console errors or warnings, including with an asset blocked and with `?capture=1`.
10. `__seek(2.6)` called twice gives identical screenshots. `__seek(0)` matches the rest state.
11. With reduced motion turned on, nothing moves unless the user acts, and every state can still be reached.
12. Failures that must not appear: purple or pink colours, gradient text, borders on pills, horizontal scrollbars, text cut off by the stage edge, a blurred spine at rest, the loop running while the tab is hidden, or the sheet wider than the viewport.
