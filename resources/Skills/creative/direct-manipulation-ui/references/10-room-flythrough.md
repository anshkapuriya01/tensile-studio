# Room-to-Room Fly-through

A full-viewport photograph of a house at dusk, with a giant headline word set in the sky so that its lower edge disappears behind the real roofline. When the visitor clicks the open doorway, taps a room tab or presses an arrow key, the camera dollies forward through the door into the living room and, on a second step, on through the back opening into the kitchen. The move is one continuous push-in built from about 120 pre-rendered video frames. Each pair of frames is aligned with a measured zoom transform before blending, and a radial zoom blur is added at speed. Every move also plays backwards. Good fits: holiday rentals, architecture studios, hotels, show homes, galleries, and any product with a physical space to walk through.

## Result

A page with no scrolling. The house photograph fills the window edge to edge using cover fit. A solid top bar sits over it with three room tabs, a centred wordmark and one call-to-action pill. On load the camera rests outside: the headline word HOLLOW sits behind the roof, the italic word "retreat" sits on the dark wall beside the glazing, and a one-line hint sits under the headline. A click starts a 1.2 to 1.7 s eased dolly. The headline lifts away during the first 8 frames of travel, and a solid room card rises in the bottom-left once the camera settles. Nothing moves at rest.

## Visual design

- Page background `#100D0A`. `html, body` use `overflow: hidden`, `user-select: none`, and white text `#F6F1E9`.
- Fonts from Google Fonts: Archivo 800 for the headline, Fraunces italic 400 and roman 500 for serif lines, IBM Plex Mono 500 and 600 for labels.
- Stacking order (z-index): frame canvas 1, headline and hint 8, occluder canvas 9, italic word 10, room card 20, top bar 30, fake cursor 40.

Top bar: `position: fixed`, top 20px, left and right 28px, flex row with `justify-content: space-between`.
- Left: three tab buttons, "Approach", "Living room", "Kitchen", with a 6px gap. Each is IBM Plex Mono 10px 500, uppercase, letter-spacing 0.14em, padding 8px 14px, radius 999px. Fill is solid `#1C1814` with text `#E9E1D4`. The active tab is solid `#F3ECE1` with text `#16120E`, weight 600. No border.
- Centre: wordmark "Calder Hollow", Fraunces roman 500, 17px, letter-spacing 0.16em, uppercase, `#F6F1E9`, `pointer-events: none`.
- Right: the only call to action, a pill reading "Check dates". IBM Plex Mono 10px 600, uppercase, padding 9px 16px, solid fill `#D9772B`, text `#140F0A`. Hover fill `#E8893D`, 160 ms colour transition.
- At widths of 640px and below, hide the wordmark. At 420px and below, the bar wraps into two rows: the tabs on row 1 (never scrolling), with tab padding cut to 7px 10px and font to 9px; the CTA right-aligned on row 2. At 320px, the full bar must still fit inside 100vw.

Exterior title. It is positioned in image space, so it keeps its relation to the house at every viewport. Let `k` = displayed image width / 2560, and map image points with `sx(x) = x0 + x·k` and `sy(y) = y0 + y·k`. The landmark values below (HL_X, HL_TOP and so on) are measured in your own frame 0; see Assets.
- `HOLLOW`: Archivo 800, letter-spacing -0.04em, line-height 0.8, colour `#F6F1E9`, one soft text-shadow `0 10px 40px rgba(10,6,2,0.3)`. Font size is `min(HL_SIZE·k, (W − 48) / 3.6)`. Left is `max(24, sx(HL_X))`, top is `max(72, sy(HL_TOP))`. Pick HL_SIZE so that roughly the bottom 30 to 40 percent of the cap height falls below the roofline.
- `retreat`: Fraunces italic 400, size `min(0.64·HL_SIZE·k, 0.64 × headline size)`, line-height 0.8. Left is `sx(WALL_X)`, clamped so that its right edge stays at least 24px inside the window; top is `sy(WALL_Y)`. It must sit on a dark, plain wall area, never over lit glass.
- Hint line: "Tap the open door to step inside". IBM Plex Mono 10.5px 500, uppercase, letter-spacing 0.14em, `#EDE5D8`. Left = headline left + 0.04 × headline size; top = `max(sy(HINT_Y), headline top + 0.88 × headline size)`.
- Put no numbers, coordinates, areas or other stats in the hero.

Room card: bottom-left (left 28px, bottom 28px), width `min(340px, calc(100vw − 32px))`, solid fill `#17130F`, radius 16px, padding 20px 22px, shadow `0 20px 48px rgba(0,0,0,0.45)`, no border. It holds:
- a title in Fraunces 500, 30px, line-height 1.05;
- 8px below, a body line in Archivo 400, 13px, line-height 1.5, `#D8CFC1`;
- 14px below, two navigation pills with an 8px gap, IBM Plex Mono 9.5px 500, uppercase, padding 8px 14px. The forward pill is solid `#F3ECE1` with text `#16120E`. The back pill is solid `#2A241E` with text `#F6F1E9`. These are room navigation, styled smaller than and in a different colour from the CTA.

Card copy:
- Living room: "The living room" / "Lime-plaster walls, a low stone hearth, and a long window onto the valley." / "On to the kitchen" / "Back outside".
- Kitchen: "The kitchen" / "A walnut island under a brass pendant, with evening light across the hills." / "Back to the living room" / "Back outside".

## Assets

Folder `assets/frames/`, files `f000.webp` to `f119.webp`. Each is 1920x1080 WebP at quality about 80, roughly 9 MB in total. They are drawn into a virtual image space of 2560x1440, and every measured value below is in that space.

How to make them:
1. Generate the start frame (prompt A).
2. Animate it with an image-to-video model (prompt B), 16:9, about 5 s.
3. Upscale with Lanczos to 1920x1080 and add a light unsharp mask.
4. Export 120 frames.

Do not use 2560-wide WebP frames: decode cost drops frames at DPR 2.

Composition requirements the math depends on:
- The camera moves straight forward with no pan, tilt or roll. The vanishing point stays within 3% of the frame centre.
- The open doorway sits at the exact horizontal centre of frame 0.
- The roofline is a single straight, near-horizontal edge, with clear sky above it over at least the left 60% of the frame. That sky is where the headline goes.
- A plain dark wall panel sits to the right of the glazing, at least 12% of the frame wide. The italic word goes there.

Offline measurement. Run a Python and OpenCV script once; it is not shipped. Paste its output into the page as constants.
- For each adjacent pair i to i+1: detect AKAZE features, match with Hamming distance plus a 0.75 ratio test, then fit `estimateAffinePartial2D` with RANSAC. Keep the log scale `ls[i] = ln s` and the translation `(tx[i], ty[i])`, rescaled to the 2560 space. Ignore rotation. This gives 119 values per array.
- `travel[0] = 0` and `travel[i+1] = travel[i] + ls[i]`.
- Room stops: frame 0, the frame where the camera is centred in the living room (expect around 40 to 50 percent of the clip), and the last frame. Store these as `ROOM_FRAME`.
- Focus of expansion, sampled every 4th pair: `fp = t / (1 − s)` for each pair, normalised to 0..1, then smoothed with a 5-tap moving average. This gives `FOE_X[]` and `FOE_Y[]`.
- Silhouette keys for frames 0, 2, 4, 6, 8 and 10. At each one, measure: the roof y at the house centre; the left and right wall x; the roof slope (dy/dx); and, if there is a chimney, its left and right edges as fractions of the wall span and its height above the roof as a fraction of the wall span.
- Title landmarks in frame 0: HL_X (the sky start, left of the house), HL_TOP (sky clearance above the roof), WALL_X and WALL_Y (top-left corner of the dark wall panel), and HINT_Y (just below the roofline, left of the house).

Prompt A, start frame:
"Photorealistic architectural photograph, 16:9, late dusk in a dry hill valley. A single-storey house with a flat roof and a thin dark metal fascia, its lower walls in pale sandstone and its upper band in dark stained timber, with one square stone chimney near the right end of the roof. Eye-level camera, square to the front facade, wide lens, perfectly vertical lines. The house spans about a third to nine tenths of the frame width, with the roofline about a fifth of the way down and open sky above. On the left of the facade, a wide steel-framed glazed opening with a tall glass door standing open towards the camera, the doorway exactly at frame centre. Through it, a warm 2700 K interior: lime-plaster walls, a low stone hearth with a small fire on the left, a linen sofa and an oak side table on the right, and straight ahead, through an opening in the back wall, a kitchen with a walnut island, two stools and a brass dome pendant in front of a wide window. To the right of the glazing, a plain dark timber wall panel. Foreground: a gravel path, dry grasses and a low stone step. Background: soft layered hills, with a sky fading from deep amber at the horizon to dusky slate blue overhead. Warm interior against a cooler exterior, calm, high detail. No people, text, logos or watermark."

Prompt B, video:
"Image-to-video from the start frame. One continuous 5-second shot, no cuts. The camera glides straight forward on a stabiliser at constant eye height towards the open glass door, with no pan, tilt, roll or shake, and the vanishing point fixed at centre. It crosses the gravel and passes through the doorway, with the door frame sliding past the frame edges, into the living room: plaster walls, the stone hearth with a live fire, the linen sofa, warm concealed lighting. Without pausing, it continues through the back opening into the kitchen and eases to a stop close to the walnut island, under the brass pendant, facing the wide window with the dusk hills outside. Soft start, steady middle, slow settle. Only the fire moves. Lighting and furniture stay consistent and never morph. No people, text, logos or watermark."

## Rendering

Context setup:
- Main canvas: Canvas 2D with `{alpha:false}`, sized to `W×H×dpr`, where `dpr = min(devicePixelRatio, 2)`.
- Occluder canvas: same size, transparent, `pointer-events: none`.
- Two offscreen buffers, A (alpha false) and B, at half the main canvas resolution.
- All canvases get `aria-hidden="true"`.

Cover fit: let `ar = 2560/1440`. If `W/H > ar`, then `dw = W` and `dh = W/ar`; otherwise `dh = H` and `dw = H·ar`. Then `x0 = (W − dw)/2`, `y0 = (H − dh)/2` and `k = dw/2560`. Recompute on resize, then re-lay out the title.

Loading: create 120 `Image` objects with `decoding = 'async'` and call `img.decode()` when each loads. Draw only images that are complete and have non-zero width.

Camera state:
- `m` is the travel, in log-zoom units. It is not a frame index.
- `pair(m)`: binary-search `travel` for the index `p` with `travel[p] ≤ m < travel[p+1]`. Then `u = (m − travel[p]) / ls[p]`, and the fractional frame is `f = p + u`.

Zoom-aligned blend. The pair transform is `T(x) = s·x + t`, with `s = e^{ls[p]}`. Its fractional power is `T^u(x) = s^u·x + t·(s^u − 1)/(s − 1)`.
1. Draw frame p at scale `a = s^u`, offset by `t·(a − 1)/(s − 1)`, with alpha 1.
2. Draw frame p+1 at scale `b = s^{u−1}`, offset by `t·(b − 1)/(s − 1)`, with alpha `u`.

Offsets are in image units and multiplied by `k`; scales multiply `dw` and `dh`. Because both frames land in the same pose, the blend reads as camera motion with no double edges. Because `m` is log zoom, the on-screen zoom rate follows the ease even where the source clip speeds up, slows down or drops a frame.

Zoom blur, per frame, only while `v ≠ 0`, where `v` is travel per second:
- `span = 0.05·tanh(|v|/56 / 0.05)`. This models a 1/56 s shutter, softly capped at a 5% stretch.
- `mix = smoothstep(0.004, 0.022, span)`. Skip the blur when `mix < 0.002`.
- Focus point: interpolate `FOE_X` and `FOE_Y` at index `f/4`, then map to the screen with `x0 + fx·dw` and `y0 + fy·dh`.
- Steps:
  1. Fill buffer A with `#100D0A` and draw the blended pair into it at half scale.
  2. Copy A into B.
  3. For `j = 1 … n−1`, draw A scaled by `1 + span·j/(n−1)` about the focus, at alpha `1/(j+1)`. This keeps a running mean. Use `n = clamp(ceil(span·R/1.6), 3, 34)`, where R is the distance from the focus to the farthest corner, in buffer pixels.
  4. Apply `destination-in` with a radial alpha ramp centred on the focus, inner radius 0.05R and outer radius 0.7R, with stops (0, 0), (0.3, 0.42), (0.65, 0.9), (1, 1). This keeps the vanishing point sharp.
  5. Draw B over the main canvas at alpha `mix`.

Edge darkening while moving: `g = smoothstep(0.008, 0.045, span)`. Fill a radial gradient from the focus, running from 0.18 to 0.62 of the canvas diagonal, going from `rgba(8,5,2,0)` to `rgba(8,5,2,0.3·g)`.

Occluder: run this while title opacity is above 0.001 and `f ≤ 10`; otherwise clear the canvas.
1. Interpolate the silhouette keys at `f`.
2. Build a path: left wall top, along the roof using the measured slope about the centre, up and over the chimney notch, along to the right wall top, down to the image bottom, across, and close.
3. Clip to the path and draw the finished main canvas into the occluder.

The real roof pixels then cover the bottom of HOLLOW with no halo. The path coordinates are image space converted through `sx`/`sy` and multiplied by dpr.

Redraw only when the state has changed (a dirty flag).

## Interaction

- Tabs jump to rooms 0, 1 and 2.
- A click or tap on the canvas goes to `(target + 1) mod 3`, so from the kitchen it flies back outside.
- Card pills go to their labelled rooms.
- Keyboard: ArrowRight or ArrowDown moves to the next room, ArrowLeft or ArrowUp to the previous one, and Home goes outside. Listen on `window`, and ignore the keys when focus is in an input.
- Touch: a tap acts as a click. A vertical swipe of more than 48px with a duration under 600 ms counts as one step: swiping up moves forward, swiping down moves back. Set `touch-action: none` on the canvas only. There are no hover-only effects; the pointer cursor is the only hover cue.

Move integrator. A room change starts a tween from the current `m` to `travel[ROOM_FRAME[target]]`.
- Duration: `1000·clamp(0.5 + 0.78·|Δframes| / F1, 0.55, 1.7)` ms, where F1 is the living-room frame.
- Ease: `cubic-bezier(0.45, 0, 0.18, 1)`, solved for x by 28 bisection steps so the result is deterministic.
- Progress advances by `dt / duration`, with `dt = min(frameDelta, 0.05)` s. A stall therefore slows the move instead of skipping it.
- Velocity comes from a central difference of the ease at x ± 1/120, scaled by Δm / duration.
- At x = 1, snap `m` to the target and set `v = 0`.
- Retargeting mid-move starts the new tween from the current `m`.

Rest state: `m` is exactly on a room stop and `v = 0`, so the blur and edge darkening are both zero.

UI coupling:
- Title opacity: `α = smoothstep(8, 0.4, f)` when the target is room 0, otherwise 0. The headline and hint translate by `−28·(1 − α)` px; "retreat" by `−18·(1 − α)` px.
- Card: hidden when the target is room 0. Otherwise it shows the target room's copy with opacity `smoothstep(6, 0.6, |ROOM_FRAME[target] − f|)` and translate `14·(1 − opacity)` px. It accepts pointer events only when opacity is above 0.5.
- The active tab always marks the target room.

## Timeline

The scripted demo runs 4.4 s, and every value is a pure function of t. `E` is the camera ease, `ss` is smoothstep, `M0, M1, M2` are the room travels and `F1` is the living-room frame.
- `m(t)`:
  - `M0` for `t < 0.5`;
  - `M0 + (M1 − M0)·E((t − 0.5)/1.25)` for `t < 2.5`;
  - `M1 + (M2 − M1)·E((t − 2.5)/1.3)` after that.
- `v(t) = (m(t + h) − m(max(0, t − h))) / (span of the interval)`, with `h = 1/240`.
- Active tab: 0 for `t < 0.5`, 1 for `t < 2.5`, then 2.
- Title opacity: 1 until 0.5, then `1 − ss(0.5, 0.7, t)`, and 0 after 2.5.
- Card:
  - living-room copy with opacity `ss(1.55, 1.85, t)·(1 − ss(2.42, 2.56, t))` for `t < 2.5`;
  - kitchen copy with opacity `ss(3.55, 3.85, t)` after that.
- Cursor, as fractions of W and H:
  - from (0.47, 0.86) to (0.50, 0.50) by `ss(0.06, 0.46, t)`, with a click at 0.5;
  - to the card's forward pill at (0.12, 0.90) by `ss(1.8, 2.4, t)`, with a click at 2.5;
  - drifting to (0.28, 0.82) by `ss(2.6, 3.7, t)`.
- On each click, scale the cursor to 0.88 and back over 120 ms, computed from t.

## Recording hooks

- `window.__ready()` returns true when all 120 frames have decoded and the three fonts have loaded via `document.fonts.load`. After 6 s, treat fonts as loaded.
- `window.__seek(t)` sets a manual flag that stops the live tween. It then renders `m(t)`, `v(t)`, the tab, the title, the card and the cursor exactly as in Timeline, synchronously.
- `?capture=1` shows a 40px SVG arrow cursor (fill `#0E0B08`, white 2.6px stroke, drop shadow), disables all CSS transitions, and plays the 4.4 s script from a clock that advances by capped dt. Record at 1440x900.
- The render path uses no `Math.random`. If any jitter is ever added, draw it from a mulberry32 generator seeded with 1097.

## Accessibility and resilience

- Reduced motion (`prefers-reduced-motion: reduce`): room changes become an instant cut to the room frame. There is no tween, no blur and no edge darkening. The title and card switch opacity immediately and do not translate. Capture mode ignores this setting.
- Pausing: start the rAF loop only while a tween is running or the dirty flag is set. Also stop it while an IntersectionObserver reports the hero offscreen, or while `document.hidden` is true. On resume, reset the last-frame timestamp so the first dt is 0.
- WebGL2: not used; Canvas 2D is the only path. If `getContext('2d')` returns null, or frame 0 fails to load within 8 s, hide the canvases and show `frames/f000.webp` as a CSS cover background. The tabs and card then work as plain text: the card shows the selected room's copy with no motion.
- If later frames fail to load, clamp travel to the last contiguous loaded frame.
- ARIA:
  - The tabs are `role="tablist"` with `role="tab"` and `aria-selected`, plus an `aria-controls` pointing to the card.
  - The card is a `<section aria-live="polite">` whose title changes on settle.
  - The canvas click target is duplicated by a visually hidden button, "Step inside", for keyboard users.
  - The headline, italic word and hint are real DOM text.
  - Focus rings: 2px solid `#D9772B` outline with a 2px offset, on buttons only.

## Acceptance checks

1. At 1440x900, after `__ready()`, the rest state is: the Approach tab active, HOLLOW with its lower part hidden exactly by the roof and chimney edge, "retreat" fully on the dark wall panel, the hint visible, the card hidden, and no blur.
2. At 1440, 768, 390 and 320 px, `document.documentElement.scrollWidth === innerWidth`. The top bar and card stay inside the viewport, and the image is never stretched or letterboxed.
3. A click on the doorway reaches the living room in about 1.28 s. The card fades in on the settle. During the move there are no double edges, no speed pulses, and the vanishing point stays fixed near the centre.
4. From the kitchen, a click on the canvas flies back outside along the same path, and the title returns only in the last 8 frames.
5. The blur is visible at mid-move and is exactly zero at rest. Check this by comparing `__seek(1.0)` with `__seek(2.0)`.
6. `__seek(t)` gives identical pixels for the same t across two calls.
7. Moves hold 60 fps at DPR 2 on a recent laptop, and blur copies never exceed 34.
8. The console shows no errors or warnings, and there are no 404s.
9. With reduced motion on, every room change is a cut with no blur frames.
10. Switching tabs away mid-move and returning finishes the move without a jump. With the hero scrolled offscreen in an embedding page, no rAF callbacks run.
11. With the canvas context forced to null, the static poster and working text controls appear.
12. Tap and vertical swipe both work on a 390px touch emulation, and the page does not scroll.
13. Failures that must not appear: a halo around the occluded headline, purple or pink colours, gradient text, glass or blurred panels, borders on chips or cards, more than one CTA, stats in the hero, or a plain crossfade or CSS scale used in place of the aligned blend.
