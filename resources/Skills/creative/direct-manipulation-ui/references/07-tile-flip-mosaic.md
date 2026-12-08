# Tile Flip Mosaic

A large portrait is cut into a 5 x 6 grid of square tiles, and five painted sitters share the same face geometry underneath. A tile the pointer crosses turns over in 3D like a stiff card and lands on the same square of another painting, so the face stays readable while its pieces come from different people. A click or tap turns every tile to the next sitter in a wave spreading from the touched square. Good fits: galleries, museums, auction houses, portrait studios, editorial features about identity or collections.

## Result

One file, `index.html`, no framework or build step, holding a full-viewport hero: a warm paper mat around a dark grain field, the mosaic right of centre (below the copy on narrow screens), drawn on one Canvas 2D context. DOM text carries the brand, headline, one call to action and a sitter caption that rolls when the page turns. Tiles flip under the pointer, an idle shimmer flips one face tile every 0.7 s, and a click sends a ripple across the grid.

## Visual design

Fictional client: **Ashgrove Hall**, a portrait gallery, promoting the exhibition **Borrowed Faces**.

Colours (solid fills only):
- Page behind the mat: `#1A1714`
- Paper mat band: `#E9E1D3`
- Grain field base: `#181513` (rendered as texture, see Rendering)
- Primary text: `#F3EDE2`; secondary text: `#A59C8F`; tertiary hint: `#7D756B`
- Call-to-action pill: fill `#C8642B`, label `#1A1714`, hover fill `#D9773C`, focus ring 3 px solid `#F3EDE2` offset 3 px
- Material accent tiles: slate `#2F4A57`, linen `#D8CBB6`

Frame geometry (CSS px, W and H are the viewport size):
- Mat inset `m = round(max(8, min(W,H) * 0.02))` from each viewport edge, filled with `#E9E1D3`.
- Field inset `b = round(max(10, min(W,H) * 0.022))` inside the mat, with a corner radius of 4 px. The field is the grain texture. Call the field rectangle `F = (fx, fy, fw, fh)`.

Wide layout (W >= 900 and fw/fh >= 1.05):
- Cell size `s = min(fh / 6, fw * 0.56 / 5)`. Grid size is `5s x 6s`, centred vertically in F. Its right edge sits at `fx + fw - colW`, where `colW = max(150, fw * 0.13)`.
- Left copy block at `x = fx + fw * 0.04`, `y = fy + fh * 0.06`, max width `gridLeft - x - 32`.
- Right caption column starts at `gridRight + max(16, fw * 0.016)`.
- Snap tile edges with `snap(v) = round(v * dpr) / dpr`; no gaps, outlines, shadows or glow.

Stacked layout (anything else, which covers 768 portrait, 390 and 320):
- Copy block on top, padded 20 px inside F. Below it sits the mosaic, centred horizontally, with `s = min(fw * 0.92 / 5, (fh - copyHeight - captionHeight - 48) / 6)`, floored at 44 px. Below the mosaic, the caption row shows the sitter title on the left and the medium on the right.
- If the 44 px floor makes content taller than the viewport, the hero grows and the page scrolls vertically. Never horizontally: `overflow-x: clip` on html and body, all widths derived from F.

Type (Google Fonts with system fallbacks):
- Eyebrow "ASHGROVE HALL": IBM Plex Mono 600, `clamp(11px, 0.85vw, 14px)`, letter-spacing 0.14em, `#A59C8F`.
- Headline "Borrowed Faces": Archivo 800, `clamp(34px, 6.6vw, 104px)`, line-height 0.92, letter-spacing -0.02em, `#F3EDE2`, wrapping onto two lines.
- Subline "Five sitters, painted to one pattern. Every square you see belongs to someone else.": Archivo 500, `clamp(15px, 1.15vw, 19px)`, line-height 1.45, `#A59C8F`, max width 34ch.
- Call to action (the only one): an `<a>` pill "Plan a visit", Archivo 700 16 px, padding 14 px 26 px, radius 999 px, 28 px below the subline.
- Hint, pinned to the bottom of the copy area: "Move across the portrait to swap a square. Click or tap to change sitter." IBM Plex Mono 500, `clamp(11px, 0.8vw, 13px)`, `#7D756B`. On touch-primary devices, swap it for "Drag across the portrait to swap squares. Tap to change sitter."
- Sitter title (rolls on change): Instrument Serif 400, `clamp(28px, 4.2vw, 64px)`, `#F3EDE2`. Medium line under it: IBM Plex Mono 500, 12 px, `#A59C8F`, uppercase. A solid `#A59C8F` rule 16 x 2 px sits between them.

Sitters in order (title / medium), matching assets a to e: "The Lacemaker's Niece" / Oil on panel; "A Clerk of the Mint" / Oil on canvas; "Widow in a Linen Cap" / Oil on panel; "The Young Cartographer" / Oil on canvas; "Girl with a Coral Comb" / Oil on canvas.

Z-order, bottom to top: canvas (`position:absolute; inset:0`, holding the mat, field and tiles), DOM copy layer, capture cursor.

## Assets

Five images, all with the same contract: `assets/sitter-a.jpg`, `assets/sitter-b.jpg`, `assets/sitter-c.jpg`, `assets/sitter-d.jpg`, `assets/sitter-e.jpg`.

- Purpose: complete portraits; any cell of one replaces the same cell of another, so face geometry must agree.
- Format: 1400 x 1680 JPEG, quality 85, sRGB (5:6, so a prepared cell is 280 x 280 source px).
- Composition the math depends on: the canonical face sits on the grid in these cell units (column, row, 0-based, origin top-left). Left pupil at the centre of cell (1, 2). Right pupil at the centre of cell (2, 2). Mouth line inside row 3, between 0.15 and 0.85 of the row's height. Eyes level, head upright. Shoulders run off both sides and the bottom edge, so no edge cell is blank canvas.
- Landmarks to measure in each delivered image (in source px): left pupil centre `PL`, right pupil centre `PR`, and the vertical position of the mouth centre `ym`. Record them in a JS constant `ALIGN = [{pl:[x,y], pr:[x,y], ym:y}, ...]`. After an optional prep step (scale, shift, crop, and rotate only to remove tilt), aim for `|PR - PL| ≈ 280` and a level eye line (vertical difference under 4 px).
- How the code uses them: per image, grid unit `g = |PR - PL|` (source px per cell), origin `O = PL - (1.5g, 2.5g)`. Cell (c, r) samples the source rect `(O.x + c*g, O.y + r*g, g, g)`. At load, assert for each image that `O.x >= 0`, `O.y >= 0`, `O.x + 5g <= width` and `O.y + 6g <= height`, and that `(ym - O.y)/g` lies in [3.15, 3.85]. Log a console warning naming the file if any check fails, but keep rendering.

Workflow: generate A first, then B to E with A attached and told to copy its head size, angle, eye line, pupil spacing and mouth height. Then measure and prep all five.

Shared prompt (fill the bracketed fields per sitter):

```text
Photograph of an original oil portrait hanging in a museum, lit evenly with no glare. Sitter: [SITTER]. Behind the sitter: [BACKGROUND]. An invented person and an invented composition, not a copy of any known artwork.
Framing is strict because the picture will be sliced into a 5 by 6 grid and matched against other portraits: portrait orientation, 5:6 aspect, head and shoulders with the face filling much of the frame. Head upright with no tilt, turned about 15 degrees to the viewer's left, eyes meeting the viewer. Eye line perfectly level, about 42 percent down from the top. Bridge of the nose about 40 percent in from the left edge. Pupils about one fifth of the image width apart. Mouth about 54 percent down, chin about 61 percent down. Shoulders leave the frame on the left, right and bottom.
Rendering: [STYLE]. Colours: [PALETTE]. No lettering, signature, frame, mount or watermark. Maximum detail.
```

Variants (sitter / background / style / palette):
- A, framing anchor: young woman, early sixteenth-century Flemish manner, chestnut hair under a dark green velvet hood, russet square-necked gown, thin gold chain / flat warm black-brown / oil on oak panel, glazed skin, fine craquelure / `#1B1510 #7A3E1F #E4C4A2 #3C4A32`.
- B: middle-aged Dutch merchant, short greying beard that leaves the lips clear, high-set black hat, flat white linen collar / warm olive grey / oil on canvas, soft upper-left light / `#2C2B22 #141210 #ECE6DA #D2A684`.
- C: elderly woman in a starched white linen cap tied under the chin, brown wool shawl / deep umber / oil on panel, strong side light, thick paint in highlights / `#1E1610 #EDE7DC #5A3B24 #C99A7A`.
- D: young man with brown hair tied back by a black ribbon, mustard silk coat, white cravat / muted sage-grey sky / oil on canvas, loose brushwork / `#7D8574 #B88A2E #F0EBE1 #DDB497`.
- E: girl of about fourteen, dark hair held up by a red coral comb, ochre bodice, white chemise / warm terracotta wall / oil on canvas, smooth frontal light / `#8C4A2F #C3803A #EFE6D8 #C99272`.

## Rendering

Context: `getContext('2d', { alpha: false })`, `dpr = min(devicePixelRatio || 1, 2)`, backing store `round(W*dpr) x round(H*dpr)`, `setTransform(dpr,0,0,dpr,0,0)`, `imageSmoothingQuality = 'high'`. No WebGL.

Seeded randomness: no `Math.random`. Use a 32-bit integer avalanche hash `h(n) -> [0,1)` for decisions (keyed by cell index, flip counter and a salt) and a 32-bit LCG for texture noise.

Built once at load (rebuild materials on resize, because dpr may change):
1. Material textures. For each pixel: `v = base + fine*(u1 + u2 - 1)*2 + mottle*N64 + 0.45*mottle*N16 + mid*N4`. Here u1 and u2 are LCG uniforms, and Nk is tileable smoothstep value noise with lattice spacing k px, in [-1, 1]. Add `+2.4*fine` when `u1 > 0.9985` (fibre flecks). Linen adds a weave term `weave * 0.5 * (sin(1.2x)*sin(1.2y) + sin(0.6x + 0.07y))`. Recommended values:
   - Field: 512 px, base (24, 21, 19), fine 6, mottle 3, mid 5. Use it as a repeat pattern with the transform `scale(1/dpr)`, so one texel equals one device pixel and the grain never swims.
   - Slate: 720 px, base (47, 74, 87), fine 5.5, mottle 4.5.
   - Linen: 720 px, base (216, 203, 182), fine 5, mottle 4, weave 1.6.
   A material tile samples a cell-sized window at a hash-chosen offset inside its texture.
2. Cell luminance table `Y[img][cell]`. Draw each image's 5x6 grid region into a 50 x 60 offscreen canvas, then average Rec.709 luma `(0.2126R + 0.7152G + 0.0722B)/255` over each 10 x 10 block.
3. Layout maps, three of them, picked by `base % 3`. Symbols: `.` empty (the field shows through), `s` slate, `l` linen, `o` the base sitter's own cell, a digit `k` the same cell of sitter `(base + k) % 5`.
   ```
   map 0        map 1        map 2
   .ool.        .loo.        ..oos
   sooo.        .ooos        looo.
   .oo2o        sooo.        .ooo3
   .3oos        .o1oo        soo2.
   looo.        .oo4.        .1ool
   ..ool        l.oo.        ..oo.
   ```
   The eye cells (1,2) and (2,2) are `o` in every map.

Per frame: fill the page colour, then the mat rectangle, then the field rounded rect with the grain pattern. Clip to the field and draw the tiles: all resting tiles first, then turning tiles on top, since a turning tile can overhang its cell.

Flip projection. A turning tile of side `L` rotates by angle φ about its vertical centre line (axis X) or its horizontal centre line (axis Y), with direction `d = ±1`. Split the tile into 16 strips across the turning direction. Camera distance `D = 3L`. For a strip edge at signed offset `u` from the centre:
`k(u) = D / (D + u * sin(φ) * d)`, screen offset `p(u) = u * cos(φ) * k(u)`.
Each strip draws its slice of the source rect between `p(u0)` and `p(u1)`, widened by 0.4 px to hide seams, with cross-extent `L * (k(u0) + k(u1)) / 2` centred on the tile's other axis. Then fill the projected quad (the four corners built from `p(±L/2)` and `k(±L/2)`) with `#070605` at alpha `0.6 * |sin φ|` to darken the card as it turns away. Skip projection when `|φ| < 0.004`.

Flip angle over progress `p ∈ [0,1]` with duration `T = 0.36 s` is a back-ease to π: `q = p - 1`, `θ = π * (1 + (1+β) q³ + β q²)` with `β = 0.55`. While `θ < π/2`, draw the old content at `φ = θ`. Otherwise draw the new content at `φ = π - θ` with `d` negated.

## Interaction

State per tile: `cur` (content id), `flip` ({from, to, t0, axis, d} or null), `busy` (time until which hover is ignored), and `n` (flip counter). The globals are `base` (current sitter), the simulation time `simT`, the label roll start, the last ripple time and the last hovered cell.

- Pointer move over the grid: compute the cell. If it differs from the last hovered cell and `simT >= busy`, flip it (axis and `d` come from hashes). Target choice, using one hash `r`:
  - If the tile shows neither base nor empty and `r < 0.2`, return to the base sitter.
  - Else, if the tile is on the grid rim and `r > 0.88`, show a material: slate, or linen if it is already slate.
  - Else, pick the same cell from another sitter whose luma there is at least `max(0.15, 0.6 * Y[base][cell])`, chosen by hash from those candidates. This prevents dark holes in the face. If no sitter qualifies, choose any sitter other than the current one.
  - Empty cells fill on hover too.
  - With probability 1/3 (by hash), the left or right neighbour also flips 0.07 s later, provided it is not empty and not busy.
- Chaining: a flip requested while the tile is turning starts at `max(now, prevT0 + 0.9T)`, and `cur` becomes the previous target. `busy = t0 + 0.85T`.
- Click or tap on the mosaic area (clamp the point to the nearest cell `(cr, cc)`): set `base = (base + 1) % 5`. Then every tile flips to `map[base % 3]` content, skipping tiles that are empty both before and after. Each tile gets `delay = 0.05 * hypot(dr, dc) + 0.02 * h(...)`, axis X if `|dc| >= |dr|` else axis Y, and `d = sign` of the dominant offset (1 when zero), so the wave travels outward. Each tile's `busy = start + T`. The caption roll starts 0.06 s after the click. Clicks on the copy block or the call to action never trigger a turn.
- Idle shimmer: an accumulator fires every 0.7 s. It tries up to 6 hash-picked tiles from rows 1 to 4 and columns 1 to 3, skipping the hovered tile and any busy or turning tile, and flips the first one that qualifies. Skip shimmer for 0.9 s after a ripple.
- Cursor: `pointer` over the grid, default elsewhere. Pointer leaving the window clears hover.
- Touch: the mosaic has `touch-action: pan-y`. On a touch `pointerdown`, flip the cell under the finger. During a touch `pointermove`, flip each newly entered cell. A tap (released within 250 ms after moving less than 10 px) triggers the page turn. `pointercancel` clears hover.
- No spring is needed; motion is the fixed sim clock plus the eased flip. Rest state: sitter A, map 0, every tile flat, shimmer running.

## Timeline

The tile state is a deterministic function of time. `sim(t)` resets to the rest state at `t0 = -0.6 s` and advances in fixed 1/60 s steps, applying scripted input at each step. The frame for any `t` is therefore `render(sim(t))` and is identical on every run. In live mode, the same `step(dt)` runs with `dt = min(frameDelta, 0.05)`.

Scripted demo, 4.0 s, cursor in cell units (x = column, y = row). It enters from the right during the -0.6 s pre-roll so frame 0 already moves, sweeps left along the eye line (0.1 to 0.9 s), drops to the mouth (0.9 to 1.8 s), clicks at 1.80 s (ripple to sitter B, caption roll 0.42 s), then remixes the new face until 4.0 s.
Keys: [-0.6, 5.2, 0.9], [-0.2, 4.3, 1.6], [0.1, 3.5, 2.4], [0.5, 2.6, 2.5], [0.9, 1.5, 2.45], [1.25, 1.3, 3.3], [1.55, 2.0, 3.6], [1.80, 2.5, 3.2], [2.05, 2.6, 3.1], [2.5, 3.3, 2.6], [2.9, 3.6, 1.9], [3.3, 2.6, 1.4], [3.7, 1.6, 2.1], [4.1, 1.2, 3.0]. Interpolate with a cubic Hermite whose tangents are `(k[i+1] - k[i-1]) / (t[i+1] - t[i-1])`, which keeps velocity smooth.

Caption roll as a function of `t`: `e = easeOutCubic(clamp((t - tRoll)/0.42, 0, 1))`. The old title translates up by `0.9em * e` at opacity `(1-e)^3`. The new title translates from `0.9em * (1-e)` below to 0 at opacity `e`. The medium line rolls the same way. Each label lives in an `overflow:hidden` box, and JS writes the transforms every frame so seeking works.

## Recording hooks

- `window.__ready()` returns true once all five images have decoded, `document.fonts` has loaded the four families, and the material textures exist.
- `window.__seek(t)` stops the live loop. If `t` is earlier than the current simulated step, it resets to -0.6 s. It then steps at 1/60 s up to `t`, applying the scripted cursor and the 1.80 s click, and renders once.
- `?capture=1` hides the system cursor and shows a 36 px arrow pointer drawn as inline SVG: fill `#1A1714`, 2.5 px white stroke, a soft drop shadow, tip at the pointer position. While pressed, it scales by `1 - 0.12 * clamp(1 - |t - tClick - 0.05| / 0.11, 0, 1)`. The demo then plays live on the scripted path, looping every 4.0 s.

## Accessibility and resilience

- `prefers-reduced-motion: reduce` gives a complete reduced-motion version: no 3D turns, no ripple delays, no shimmer. Hover swaps a tile's content with a 150 ms opacity crossfade, and click crossfades the whole grid to the next sitter's map in 300 ms. The caption changes instantly. Seeking still works.
- Pausing: an IntersectionObserver on the hero stops `requestAnimationFrame` when it is under 1% visible, and `visibilitychange` stops it while the tab is hidden. On resume, reset the frame clock so the first dt is not huge (it is also capped at 0.05 s).
- Fallback: if `getContext('2d')` returns null or sitter A fails to load within 8 s, hide the canvas and show a static `<img src="assets/sitter-a.jpg" alt="Painted portrait of a young woman in a green hood">` cropped to the grid aspect with `object-fit: cover`. The copy and the call to action remain. A failure of any other image only removes that sitter from target selection. The page needs no WebGL, so a missing WebGL2 never blocks it.
- ARIA: the canvas is `aria-hidden="true"`. The mosaic hit area is a `<div role="button" tabindex="0" aria-label="Change sitter">`, and Enter or Space turns the page from the centre cell. The caption box has `aria-live="polite"` and announces the new title and medium. The headline is an `<h1>`, and the call to action is a real link with a visible focus ring. All meaningful text is DOM text.

## Acceptance checks

Check each at 1440x900, 768x1024, 390x844 and 320x568:
1. Rest state, within 1 s of load with no input: sitter A's face composed from map 0. Empty cells show grain, the five material cells match map 0 (slate and linen), the eyes line up across tile seams, and the caption reads "The Lacemaker's Niece / OIL ON PANEL".
2. `document.documentElement.scrollWidth <= innerWidth` at every width. Nothing is clipped off the right edge, and the call to action is fully visible without horizontal scroll.
3. At 1440 the grid sits right of the copy with the caption column to its right. At 768, 390 and 320 the layout stacks and every cell is at least 44 px.
4. Moving across a tile flips it within one frame. The flip lasts about 0.36 s, shows perspective and darkening, overshoots slightly and settles. No gaps, outlines or shadows appear between tiles.
5. A click on any cell turns all non-empty tiles to sitter B in a wave whose arrival time grows with distance from that cell. Five clicks return to sitter A.
6. Rapidly sweeping the pointer never leaves a tile stuck mid-turn, and the face never shows a cell darker than the luma floor beside a bright neighbour.
7. Touch emulation: dragging flips tiles, a tap turns the page, and vertical page scroll still works when the hero is taller than the viewport.
8. The grain does not shimmer or crawl at dpr 1 or 2. The backing store never exceeds 2x CSS size.
9. `__seek(2.4)` called twice, or after `__seek(3.5)`, produces pixel-identical frames.
10. A steady 60 fps in Chrome at 1440 with dpr 2 while the ripple runs. The rAF loop stops when the hero is scrolled out of view or the tab is hidden.
11. Reduced motion shows no 3D turns and no shimmer, only crossfades.
12. The console shows no errors and no alignment warnings with correctly prepared assets. If an image is removed, the page still renders without throwing. With the 2D context forced to null, the static image fallback appears.
13. Must not appear: purple, violet, indigo or pink; gradient text; translucent, blurred or bordered panels; numbered labels; a second call to action; figures in the hero; scroll-triggered fades.
