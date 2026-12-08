# Interactive Meadow

A full-screen hero set in a sunlit wildflower field under a clear blue sky. Photographic flower cut-outs grow up from the bottom of the screen. Most stand in front of a large serif headline and two rise from behind it, so the type sits inside the field. Dragging a cursor or finger through the flowers bends the stems along the stroke, and they spring back. A fast pass sends heads spinning and throws petals that tumble down. The single call to action shakes the whole field at once. Good fits: seed and garden brands, landscape studios, outdoor products, spring launches.

## Result

One viewport-high section that never scrolls. A sky-and-hills photo fills the background. About 50 bendable plants are drawn as textured ribbons on two transparent WebGL2 canvases, one behind the headline and one in front. A cream top bar, a two-line headline and one white pill button sit above them. Every plant sways in a seamless 4 s breeze loop. Pointer contact bends stems, a hard hit bursts a head, and the button bursts every plant, scaled by distance. The first and last letter of each headline line are never covered.

## Visual design

The section is `100svh` with `overflow: hidden`. Every layer is `position: fixed; inset: 0` unless noted. From back to front:

- **z 1, backdrop:** `assets/meadow_backdrop.jpg`, cover, positioned `50% 100%`. A top-down darkening gradient sits over the photo: `#0B3570` at alpha 0.28 at 0 %, alpha 0.06 at 40 %, transparent from 62 %.
- **z 2, `canvas#field-back`:** far plants plus the two that stand behind the type.
- **z 4, headline block:** centred at `left 50%`, `top 35%` with a -50 % translate, width `min(740px, 88vw)`, centred text.
- **z 6, `canvas#field-front`:** front plants, petals, grass and blurred foreground plants.
- **z 7, ground shade:** the bottom 22 %. Gradient from `#0E280A` alpha 0 to alpha 0.22 at 60 % to `#081A06` alpha 0.40.
- **z 25, top bar.**

Both canvases and the shade use `pointer-events: none`, and both canvases are `aria-hidden="true"`.

Colours: fallback `#1A5A9E`, text `#FFFFFF`, bar `#F3EEE2`, bar text and button text `#1F3A22`, button `#FFFFFF`, focus ring `#F2B33D` (3 px outline, 3 px offset). Do not use purple, violet, indigo or pink anywhere in the UI, and do not use gradient text.

Type: `Fraunces` 400 for the brand and headline; `Inter` 400/500/600 for the rest; antialiased.

Top bar: `top: 20px`, centred, width `min(560px, calc(100vw - 32px))`, height 48 px, radius 999 px, solid `#F3EEE2`, padding 0 22px, flex with space-between. It has no border, no blur and no translucency. Left: the brand "Hollowfield" (Fraunces 20 px). Right: the text links "Mixes", "Planting", "Journal" (Inter 500, 12.5 px, gap 22 px). Below 420 px wide, hide "Journal". The bar has no button.

Headline: the `h1` "Bare concrete is just" / "a meadow, waiting." in Fraunces 400, `clamp(36px, 6vw, 84px)`, line-height 0.98, letter-spacing -0.02em. Shadow: `0 4px 24px` `#062A60` at alpha 0.45, plus `0 1px 3px` at alpha 0.3. It may wrap to 3 or 4 lines below 480 px. Add a visually hidden line: "Native seed mixes sized for balconies and flat roofs."

Call to action (the only one): 24 px below the headline, `<a href="#mixes">Scatter the seeds</a>`. White pill, Inter 600 13.5 px, padding 13px 26px, shadow `0 12px 30px` `#062C5C` at alpha 0.28. On hover or focus-visible it moves up 2 px and scales to 1.03 over 250 ms with `cubic-bezier(0.22,1,0.36,1)`. Show no stats or numbers.

## Assets

All files live in `assets/`. The palette is warm and natural, and no species is pink or purple.

1. **`meadow_backdrop.jpg`**, 1600x900. Measure the horizon (where the grass meets the sky) at x = 10/30/50/70/90 % and store it as `HORIZON[]` in image fractions. Map it with cover-fit: `s = max(W/1600, H/900)`, anchored bottom-centre. Far plant roots must land at least 4 % of H below that line.
   Prompt: "Photorealistic ground-level landscape photo, 16:9. A clear deep blue sky, darker at the top and lighter near the land, with no haze and no sun, filling the upper half. Two smooth grassy hills meet in a gentle dip right of centre; the right hill is higher. One white cumulus cloud sits low in the dip, its base hidden by the slopes. Warm afternoon light from the left. The lower 40 percent is long sharp grass with tiny white clover, small daisies and a few buttercups, and no large flowers. Keep the upper middle of the sky empty. No people, buildings, trees, text or watermark."
2. **`flora/<id>_stem.webp` and `flora/<id>_head.webp`** for `daisy`, `whitecosmos`, `poppy`, `goldpoppy`, `rudbeckia`, `buttercup`, `cornflower`, `calendula`, `chamomile`, `chicory`, `flax`, `coreopsis`. Generate each plant whole on a transparent 1024x1536 canvas, using the first species as a style reference so the light matches. Crop to the alpha bounds and scale to exactly 1000 px tall. Split the bloom from the stem by hue and connected regions. The stem sprite keeps the stem and leaves; the head sprite is cropped, with its offset recorded.
   Measure these landmarks in stem pixels and hard-code them in a `FLORA` table:
   - `w, h`
   - `root`: the mean x of the opaque pixels in the lowest 6 rows, and the lowest opaque y (about 985 to 990)
   - `pivot`: the highest stem pixel under the head
   - `headRect [x, y, w, h]`
   - `hub`: the centre of the bloom's disc, used as the spin axis
   The math needs the stem to start near bottom-centre and nothing to sit below the root.
   Prompt: "Photorealistic botanical cut-out of one single [PLANT], full length from the cleanly cut stem end at the very bottom of a tall portrait frame to the top of the bloom, filling nearly the full height, stem starting at bottom centre, a thin gently curving green stem with two or three typical leaves. Summer daylight from the upper left, crisp macro focus, true colours. The bloom is turned three-quarters to one side and tilted slightly up. Only the plant: no ground, pot, other flowers or shadow. No text or watermark."
   [PLANT] values: oxeye daisy, white cosmos, scarlet corn poppy, orange California poppy, black-eyed Susan, meadow buttercup, blue cornflower, golden-orange calendula, white chamomile cluster, sky-blue chicory, pale blue flax, yellow coreopsis.
3. **`flora/grassA_stem.webp` and `flora/grassB_stem.webp`**, about 660x1000, with no head. A has 8 to 10 arching blades and two seed heads; B has 6 to 8 flat blades, one folded at the tip. Measure `root` the same way.
   Prompt: "Photorealistic cut-out of one tuft of tall wild meadow grass, tapering blades in green to yellow-green arching in different directions from one narrow base at bottom centre, full length, filling a tall portrait frame. Daylight from the upper left, sharp focus. No soil, flowers, shadow or text."
4. **`flora/petal_01.webp` to `petal_12.webp`**, longest side 128 px: 3 white, 2 red, 2 orange, 3 gold and 2 blue. Cut them from one flat lay by connected regions.
   Prompt: "Photorealistic flat lay of exactly twelve loose single petals on transparency, in a loose 4 by 3 grid with wide gaps: three narrow white daisy petals, two crumpled scarlet poppy petals, two satin orange poppy petals, three golden-yellow petals, two blue cornflower florets. Slightly curled with fine veins, daylight from the upper left, macro focus. No stems, shadow or text."

Petal kind per species: daisy, whitecosmos and chamomile get white; poppy gets red; goldpoppy and calendula get orange; rudbeckia, buttercup and coreopsis get gold; cornflower, chicory and flax get blue.

## Rendering

**Context.** Give each canvas its own WebGL2 context, created with `{alpha: true, premultipliedAlpha: true, antialias: true}`. Use `DPR = min(devicePixelRatio, 2)` and a backing store of `round(W·DPR) x round(H·DPR)`. Vertices are `[x, y, u, v, fade]` in CSS px, converted to clip space with `uRes`, with y flipped. The fragment shader:

```
c = texture(tex, uv, bias)
c.rgb *= tint
c.rgb = mix(c.rgb, haze_rgb · c.a, haze)    // haze_rgb = (0.57, 0.69, 0.67)
out = c · alpha · fade
```

Blend with `ONE, ONE_MINUS_SRC_ALPHA`.

**Built once at load.**
- Textures: premultiply on upload, generate mipmaps, `LINEAR_MIPMAP_LINEAR` / `LINEAR`, clamp to edge. Upload to both contexts before `__ready()` turns true.
- Blurred near plants: draw the stem and head onto a half-resolution 2D canvas padded by `ceil(2.6·blur)`, apply `ctx.filter = blur()` once, and cache the result by species and blur. Convert the blur to sprite px by dividing by the draw scale. Never apply a canvas filter per frame.
- Layout: use a 1440x900 design frame with `kx = W/1440` for x and `ks = min(H/900, W/700)` for y and sizes. Jitter comes from mulberry32 seeded `4111 + 977·i`.
  - Far (back canvas, depth 0): 16 blooms with head width 22 to 36, spaced evenly across x 5 to 98 % with ±1.5 % jitter. Roots go on the photographed grass and heads sit 60 to 90 above them. Tilt ±0.05 to 0.3 rad, haze 0.2, mip bias 0.35.
  - Behind the type (back canvas, depth 1): 2 blooms with head width 74 to 86. Heads at about (44 % W, 30 % H) and (57 % W, 35 % H); roots just below the bottom edge.
  - Front mid (depth 1): 21 sharp blooms with head width 60 to 124, roots 9 to 18 % of H below the bottom edge.
    - Left cluster of 4: heads at x 5 to 23 %, y 13 to 48 %.
    - Right cluster of 4: heads at x 75 to 97 %, y 15 to 40 %.
    - Band of 13 under the button: heads at x 28 to 88 %, y 52 to 77 %.
    - Four blooms get a resting `turn` of 0.86 to 0.9.
    - Add 5 grass tufts 300 to 360 tall with shade 0.92.
  - Near (front canvas, depth 2): 4 blooms with head width 230 to 290 and blur 8 to 10, two at each bottom corner. Add 6 grass tufts 330 to 620 tall with blur 5 to 7 and shade 0.78 to 0.82, spread from -2 to 102 % of W.
  - Below 600 px wide, drop every second under-button bloom and 2 from each side cluster.
- Pose solve: `scale = headWidth / headRect.w`. Solve for the straight extension `E` below the sprite and the rest curvature `k0` so the pivot lands on the target. Run 40 iterations: compute the pivot error `(ex, ey)`, then `k0 += 0.9·ex/L` and `E = max(0, E - 0.9·ey)`. For grass, `scale = height/root.y` and `E = 0`.
- Rows: every 28 px through E (all sampling the sprite's bottom row), then 27 rows evenly spaced from the root to the sprite top.

**Bend.** `L = E + (root.y - pivot.y)·scale`. The spine angle is `θ(s) = K·(2σ - σ²) + Bw·σ²`, with `σ = min(s/L, 1)` and `K = k0 + A`. Walk up in midpoint steps of at most 14 px: `x += sin θ·ds`, `y -= cos θ·ds`. Each row emits two vertices along the normal `(cos θ, sin θ)`, at the sprite's left and right edges measured from `root.x`, times scale. Set `fade = smoothstep(0, F, s)`: far plants use `F = min(0.42·length, 70·ks)` so their stems melt into the photo; others use `F = 26·ks`. Tint stems `(sh, sh, 0.96sh)`; heads are untinted.

**Head quad.** Rotate about the pivot by `θ(pivot) + hinge + tilt`. Around `hub`, squash x by `turn·cos T`, rotate by the spin S, scale by `1 + 0.12P`, and offset by `(ox, oy)`.

**Per frame.** Build one Float32Array per canvas with one strip per item, upload it with one `bufferData`, and issue one `drawArrays` per strip, rebinding the texture only when it changes. Draw order on the back canvas: depth, then flowers before grass, then root y. On the front canvas: mid items, then petals, then near items. A petal overlapping a guard box or the button goes to the back canvas so it passes behind the type.

## Interaction

**Velocity.** On each `pointermove`, `v = 0.45v + 0.55·Δp/Δt` with `Δt >= 1/240`. After 60 ms still, multiply v by 0.6 every frame. `pointerleave`, `pointerup` (touch) and `pointercancel` turn contact off.

**Contact** (speed > 30 px/s). For a bloom, take the segment from 38 % up the stem to the hub; for grass, 45 to 75 % up. Let d be the distance from the pointer to the segment and u its position along it. Reach is `80·ks + 0.8·headPx` (grass `80·ks`).
- `wgt = (1 - d/reach)²·(0.45 + 0.55u)`, with no u term for grass.
- `drive = 0.85vx + 0.35·speed·side`, where side = sign(hub.x - pointer.x).
- `push = 0.03·drive·min(speed, 2600)·wgt / max(L, 60)`, times 1.4 for grass and 0.45 for near plants.

**Integrator.** Fixed step `h = 1/120`, at most 12 steps per frame, fed by `min(frameDt, 0.05)`. Semi-implicit Euler.
- `A'' = -ωA²(A - wind) - 0.44·ωA·(A' - wind') + push + guard`
- `Bw'' = -ωB²·Bw - 0.52·ωB·Bw' - 0.3A'' + 1.2·push`
- `ωA = 9.5g` and `ωB = 15g`, with `g = (100/size)^0.28`. size is the head width, or 0.35·height for grass.
- Clamp `|A| <= 1.05` and `|Bw| <= 0.95`, bouncing the velocity at -0.3×.

**Head springs** (ω, ζ):
- hinge (18, 0.3), driven by `-0.0175(A'' + Bw'')`, clamped ±0.5
- spin (6.5, 0.5), pulling toward `sTarget`
- turn (9, 0.25), clamped ±1.15
- offset (8, 0.42)
- pop (14, 0.3)

Rest state: every spring at 0, with A following the breeze.

**Burst.** `hit = hit·e^(-3h) + |push·h|`. When `hit > 2.6` and at least 1.2 s have passed since that plant's last burst, a non-near bloom bursts with `m = clamp(speed/1700, 0.45, 1)` (r comes from the plant's own seeded stream):
- `sTarget` = nearest whole turn + side·2π (two turns for mid blooms when m > 0.72).
- `S' += side(12 + 6r)m`, `T' += ±(7 + 5r)m`.
- Offset velocity `+= (0.8·side, -0.55)·k·m`, with k = 150 (far) or 380 + 200r (mid).
- `P' += 3.2m`.
- Petals: 1 + round(2rm) for far blooms, round((6 + 4r)m) for mid.

**Button.** For each plant, `m = clamp(1.15 - d/(0.75·max(W, H)), 0.3, 1)`, with d the hub's distance to the button centre. Then `A' += 7·side·m` (×0.4 for near plants), `Bw' += 6·side·m`, and burst.

**Headline guard.** On load, resize and `fonts.ready`, measure the first and last letter of each rendered line (skipping trailing punctuation) with DOM Ranges. Trim the line box 14 % from the top and 12 % from the bottom, then pad 10 px across and 8 px vertically. For mid and near blooms, predict the hub 0.06 s ahead with a box of ±0.55·headPx. On overlap, add ±420 to A'' away from the guard's centre, and scale velocities pointing toward it by 0.6 (offset velocity by 0.5).

**Petals.**
- Size: length = headPx·(0.4 for far, 0.27 otherwise)·(0.75 to 1.25).
- Launch: angle `-π/2 + 0.75·side + (r - 0.5)·2.4`, speed `(150 to 450)(0.55 + 0.45m)`, halved for far blooms, plus 0.35/0.25 of the head velocity.
- Each step: `vy += (300 - 1.7vy)h`, `vx -= 1.36vx·h`, plus a sway of 20 to 65 px/s at 2.5 to 6 rad/s.
- Spin is ±4.5 rad/s, decaying by `e^(-0.6t)`. Flip runs at 4 to 10 rad/s and is drawn as a y-squash `cos(flip)` (magnitude at least 0.16), shaded `0.72 + 0.28|cos|`.
- Life: 2.1 to 2.8 s, fade in over 0.06 s, fade out over the last 0.55 s.
- Inside a guard box grown by `0.7·size + 22`: a sideways push of 5200 px/s², with the fall damped by `e^(-3h)`.
- Cap at 220 live petals, dropping the oldest first.

**Touch.** Set `touch-action: none` on the section (it is one screen). A drag acts as a sweep. A tap with under 8 px of travel bursts the nearest non-near bloom within reach, with m = 0.7.

## Timeline

For capture, the state at t is fully determined: reset, then step at 120 Hz from 0 to t with the scripted cursor. Get cursor velocity by central difference over ±h/2.

- **Breeze:** `wind_i(t) = amp·(0.7 sin(2πt/4 + 3.1x/W + 2.39996i) + 0.3 sin(2πt/2 + 1.7137i))`. amp is 0.05 far, 0.028 mid, 0.02 near, 0.045 grass. Both periods divide 4 s, so the loop is seamless.
- **Reset at t = 0:** `A = wind(0)`, `A' = wind'(0)`, all other state 0, RNGs re-seeded, no petals.
- **Cursor** (q = smootherstep clamped to [0, 1]):
  - 0 to 0.66 s: at (0.16W, 0.50H), plus `(0.012W, 0.010H)·q(t/0.66)`.
  - 0.66 to 1.51 s: a sweep to (0.88W, 0.555H) with a trapezoid speed profile (0.16 s cosine ease-in, 0.30 s cosine ease-out) and a sag of `0.06H·sin(π·progress)`.
  - 1.51 to 3.11 s: `+(-0.008W, -0.010H)·q((t - 1.51)/1.6)`.
  - 3.11 to 4.0 s: hold.

## Recording hooks

- `window.__ready()` is true once every image, both fonts and all texture uploads are done and one frame has been drawn.
- `window.__seek(t)` stops the loop, replays from reset if t is less than the current step (otherwise steps forward), moves the fake cursor, and renders synchronously.
- `?capture=1` shows a 40 px SVG arrow (fill `#0B0C0E`, 2.6 px white outline, drop shadow, z 40, `aria-hidden`) and loops the 4 s script. Record at 1440x900.

## Accessibility and resilience

- **Reduced motion:** no loop, no breeze, no bursts, and input is ignored. Draw one static frame at rest with A = 0 and redraw it on resize. The link has no hover transform.
- **Pausing:** an IntersectionObserver stops the loop at 0 % visibility, and `visibilitychange` stops it while the tab is hidden. On resume, reset the timestamp so the first dt is 0.
- **No WebGL2 or a shader failure:** switch to 2D canvases and draw one static frame at rest. Draw each stem as 27 bands placed with `drawImage` and `setTransform` at the row angle, then the head. Skip haze and blur and turn interaction off. Log no console errors.
- **ARIA:** canvases are `aria-hidden`. The headline, the hidden line and the link stay as real DOM text, and the link is keyboard reachable with a visible focus ring.
- **Determinism:** randomness comes only from seeded mulberry32 streams.

## Acceptance checks

1. At 1440x900 with no input after 2 s: the cream bar is at the top; two headline lines and one white pill are centred at about 35 % of the height. About 50 plants sway, two blooms rise behind the middle of the words, and no bloom covers the first or last letter of either line.
2. At 768, 390 and 320 px wide: `scrollWidth === innerWidth`, the headline fits inside 88vw, the bar does not overflow, and the reduced plant set is active below 600 px.
3. A fast sweep under the headline bends stems as one smooth curve with the leaves following. Heads stay on their pivots, at least three heads spin and shed petals, and everything is back at rest within 2.5 s.
4. The button bursts every plant, stronger near the button. Petals pass behind the letters and the button and never cover them.
5. `__seek(1.2)` called twice gives identical pixels, and the plant pose at `__seek(4.0)` matches `__seek(0)`.
6. 60 fps at DPR 2 with all plants and 200 petals, with one buffer upload per canvas per frame.
7. Reduced motion: one static frame, no rAF after load, no petals.
8. WebGL2 disabled: a static 2D meadow, a working link, no console errors.
9. After a 10 s tab switch, motion resumes with no jump.
10. Never: stems drawn as lines, gaps between a head and its stem, petals with no flip, horizontal scrollbars, translucent or bordered panels, purple or pink UI, console errors at any of the four widths.
