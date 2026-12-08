# Liquid Poster

The visitor lands on a full-screen printed poster: a greyscale studio portrait, one saturated accent object (an amber visor), a giant wordmark and a few small typeset captions. When they move the pointer (or a finger) across the poster, photo and lettering behave like a single sheet of viscous liquid. The patch under the pointer is carried along, the accent colour pulls out into a ribbon, letters bend into smooth curves, and the moment the pointer stops the whole sheet glides back to the exact original poster in about half a second with no overshoot. Good fits: fashion and eyewear launches, editorial campaigns, type foundries, gallery and exhibition landing pages, any brand whose hero is a single strong photograph.

## Result

One viewport-filling section (100svh, full width). Behind everything is a single WebGL2 canvas showing a poster texture that was painted once in 2D: paper colour, cover-fit photo, wordmark, four caption blocks. A CPU fluid grid turns pointer strokes into a displacement field, and one fragment shader samples the poster through that field. A single DOM call-to-action pill sits on top, bottom-left. Nothing moves until the visitor moves. Everything returns to the pixel-exact poster.

## Visual design

Placeholder brand: OSTRAN Eyeworks. Product: the Ember visor.

- Page and paper colour `#D9D6D0` (warm light grey). Ink `#121110`. Secondary ink `#4A4744` (solid, no alpha). Accent, present only inside the photo: burnt amber around `#E2581E`. CTA fill `#121110`, CTA text `#F2EFEA`, CTA hover fill `#2B2826`.
- Fonts from Google Fonts: Archivo (weights 500, 800) and IBM Plex Mono (500). The wordmark uses Archivo 800 and the captions use IBM Plex Mono 500.
- Everything below is painted into the poster texture (z = 0) except the CTA and the hidden heading, so it all bends with the liquid.
  - Wordmark `OSTRAN`: Archivo 800, size `F = round(min(0.125*W, 0.21*H))` px, uppercase, ink colour. Draw it glyph by glyph with tracking `-0.05*F`. Left edge at `0.034*W`, alphabetic baseline at `0.045*H + 0.74*F` (the visual top sits roughly 4.5% down). If the measured text width is wider than `0.93*W`, scale F down until it fits.
  - Caption size `c = max(10, round(0.0078*W))` px, line pitch `1.6*c`, uppercase, letter-spacing `0.06em`. The first line of each block uses ink. The second line uses secondary ink.
  - Top-right block, right-aligned at `0.966*W`, top at `0.048*H`: "OSTRAN EYEWORKS" / "STUDIO EDITION".
  - Bottom-right block, right-aligned at `0.966*W`, last baseline at `0.948*H`: "EMBER VISOR, MOULDED SINGLE LENS" above "MOVE ACROSS THE POSTER".
  - Mid-left block, left-aligned at `0.034*W`, top at `0.045*H + 1.05*F`: "AUTUMN COLLECTION" / "MATTE FRAME, AMBER LENS".
  - Do not use any numbers, coordinates or specs in the captions.
- DOM overlay (z = 2): one CTA `<a href="#collection">Explore the Ember visor</a>`, fixed inside the section at `left: max(16px, 3.4vw); bottom: max(20px, 5.2vh)`. Style: Archivo 500, 15px (14px under 480px), padding 14px 22px, border-radius 999px, solid fill, no border, no shadow, no blur. At widths of 600px and under, move the bottom-right caption block up by `c*4` px in the painted layout so it clears the CTA. Focus ring: `outline: 3px solid #E2581E; outline-offset: 3px`.
- A visually hidden `<h1>` reads "OSTRAN Ember visor" and a visually hidden `<p>` repeats the captions, so screen readers get all the text.
- Cursor: `grab` over the canvas. The CTA keeps `pointer`. Set `user-select: none` on the section. Set `overflow-x: hidden` on html and body. The canvas is `position:absolute; inset:0; width:100%; height:100%; display:block`.
- Purple, violet, indigo and pink are not allowed. Do not use gradient text, glass panels, `backdrop-filter`, hairline borders or numbered items. Only one CTA is allowed.

## Assets

`assets/poster-photo.jpg`: 1600x900 JPEG, quality 85, sRGB.
- Purpose: the photograph painted into the poster texture.
- Requirements the math depends on: the backdrop is flat and even with no vignette, and the top rows of pixels are pure backdrop (the strip above the image is filled by stretching row 0). The subject sits between 50% and 70% of the width, so cover-fit cropping on portrait phones keeps the face. Leave clear backdrop above the head so the wordmark has room.
- Landmarks to measure in your own image, stored as fractions of image width and height in a `LANDMARKS` constant:
  - `hairTop.y`: the topmost hair pixel. The layout uses it for vertical placement.
  - `lens.x, lens.y`: the centre of the visor lens. The layout uses it as the horizontal focal point, and the capture script uses it as the start point.
  - `chin.y`: the lowest point of the jaw. Use it only to check that the chin stays visible at 390px.
- Prompt: "Greyscale editorial studio portrait, landscape 16:9, photographed on medium format. A man in his late twenties with close-cropped dark hair, seen in three-quarter profile facing toward the right of the frame, head tilted very slightly up, neutral composed expression. He is placed a little right of centre and cropped at mid-chest, with the top of his head roughly 6 percent below the upper edge. He wears a wraparound single-lens sport visor in deep burnt amber orange: a glossy moulded frame and a tinted translucent lens through which his eye is faintly visible, with one small crisp white reflection on the lens. The visor is the only coloured object. Everything else is strictly neutral black and white. He wears a heavy black merino roll-neck with visible rib knit. The background is a seamless paper sweep in flat warm light grey, evenly lit edge to edge, with no gradient, no vignette, no cast shadow, and plenty of empty space above and to the left. Large soft key light from camera right, gentle shadow fall-off across the far cheek, sharp skin and hair detail, fine natural film grain. No text, no logos, no jewellery, no props."
- After generation, desaturate everything except the visor if the model leaked colour, and check that row 0 is uniform backdrop.

`assets/poster-matte.png`: 800x450, 8-bit greyscale PNG.
- Purpose: white = backdrop paper, black = subject. The shader uses it only to keep the paper grain off the person.
- Do not generate this with an image model. Run a background-removal model (for example rembg) on `poster-photo.jpg`, invert it so the backdrop is white, apply a 2px feather, and save it at half size. It must align with the photo when both are stretched to the same rectangle.

## Rendering

Setup
- `DPR = min(devicePixelRatio, 2)`. Canvas backing size is `W*DPR x H*DPR`, where W and H are the section's CSS size.
- `getContext('webgl2', {antialias:false, alpha:false, premultipliedAlpha:false, preserveDrawingBuffer:true})`. If this returns null, use the fallback described below.
- Wait for both images and `document.fonts.load('800 120px Archivo')` and `document.fonts.load('500 12px "IBM Plex Mono"')` (with a 3 s timeout, after which paint with the fallback fonts).

Layout of the photo (computed for both the poster and the matte)
- `s = max(W/iw, H/ih) * 1.05`, `dw = iw*s`, `dh = ih*s`.
- Horizontal: `ox = 0.58*W - lens.x*dw`, clamped to `[W - dw, 0]`.
- Vertical: `oy = 0.12*H - hairTop.y*dh`, clamped to `[H - dh, 0.22*H]`. If `oy > 0`, draw the 1px-tall top row of the image stretched over `[0, oy]` so the backdrop has no seam.

Built once at load, and again on resize (debounced by 150 ms)
1. Poster texture: an offscreen 2D canvas at device pixels. Fill it with the paper colour, draw the photo, then the wordmark and the captions. Upload it as RGBA8 with mipmaps, `LINEAR_MIPMAP_LINEAR` / `LINEAR`, `CLAMP_TO_EDGE`, and anisotropic filtering of up to 8 when `EXT_texture_filter_anisotropic` exists.
2. Matte texture: a CSS-size 2D canvas. Fill it white, draw the matte using the same layout and the same top-row stretch, and upload it as R8 (or RGBA8) with LINEAR filtering.
3. Grain tile: 256x256 R8 with REPEAT. Seed a mulberry32 PRNG with `0x5EED02`. Make white noise and blur it with a separable [1,2,1]/4 kernel. Add `0.4x` of a 16x16-lattice value noise with smoothstep interpolation. Rescale to a mean of 128 and a standard deviation of about 36. This is the only randomness, and it is seeded.
4. Flow texture: RG32F of size `GW x GH`, NEAREST, `CLAMP_TO_EDGE`.
5. Fluid grid: `GW = clamp(round(W/6), 48, 320)` and `GH = max(32, round(GW*H/W))`. Float32Arrays for velocity `u, v` (cells/s), displacement `p, q` (cells), divergence, pressure and scratch copies.

Fluid step (fixed `h = 1/60` s, CPU)
1. `relax += (target - relax) * (1 - exp(-12h))`, where target is 0 while engaged and 1 otherwise.
2. Viscosity: one Jacobi blend, `vel += 0.22 * (mean of the 4 neighbours - vel)`, for interior cells. Then apply the wall rule: normal velocity is 0 at each edge and tangential velocity copies the neighbouring interior cell.
3. Projection: `div = -0.5*(du/dx + dv/dy)` using central differences. Reset pressure to 0 every step (a cold start, so no far-field drift remains after release). Run 12 red-black Gauss-Seidel sweeps of `P = (div + sum of 4 neighbours)/4` with Neumann edges, then `vel -= 0.5 * grad P`. Apply the wall rule again.
4. Brush, applied after projection so the gripped patch truly travels with the pointer. The input is a segment A to B in normalised viewport coordinates. Pointer velocity is `(B - A)/h`, with its aspect-corrected speed clamped to 2.6 viewport widths per second, then converted to cells per second. Brush radius: `sigma = 0.052*H` in CSS px, converted to cells, cut off at `3*sigma`. For each cell, take the distance d to the capsule AB and set `w = exp(-d^2/(2*sigma^2)) * (1 - exp(-60h))`, then `vel += (pointerVel - vel) * w`. The fluid can never outrun the pointer.
5. Semi-Lagrangian advection with bilinear sampling, source point `x - vel*h` clamped to the grid:
   - `vel' = vel(src) * exp(-h*(1.6 + 7.4*relax))`
   - `disp' = (disp(src) + vel*h) * exp(-h*(0.55 + 7.95*relax))`
   - Soft cap on aspect-corrected displacement length m: `cap = 0.34*GW` and `knee = 0.6*cap`. If `m > knee`, rescale to `knee + (cap-knee)*tanh((m-knee)/(cap-knee))`.
6. Idle detection: if `max(|p|+|q|+0.05(|u|+|v|)) < 0.002` and `relax > 0.98`, zero every field and mark the system idle. Nothing is simulated until the next stroke.

Per drawn frame
- Upload `(p/GW, q/GH)` to the flow texture.
- Draw one full-screen triangle. In the fragment shader:
  - `uv = gl_FragCoord.xy / res` with y flipped to match the 2D canvas.
  - Sample the flow with a 4x4 cubic B-spline (16 `texelFetch` taps, basis `[(1-t)^3, 3t^3-6t^2+4, -3t^3+3t^2+3t+1, t^3]/6` on each axis). This makes the warp C2-smooth, so bent letters show no grid kinks.
  - `src = clamp(uv - flow, 0.5/res, 1 - 0.5/res)`, then `col = texture(poster, src, -0.4)`.
  - Grain is fixed to the screen: `g = (grain(gl_FragCoord.xy/(256*DPR)) - 0.502) * 7.08`, then `col *= 1 + 0.013*g*matte(src)`. Grain appears only where paper currently is.
- Do not add glow, colour grading or a second pass.

## Interaction

- Input: `pointermove` on the section for mouse, pen and touch. Store the latest position in normalised coordinates and a timestamp. The surface is engaged while the last move was less than 90 ms ago and the pointer is inside the section.
- Each rAF frame: `dt = min(frameDelta, 0.05)`. Add it to an accumulator, run whole `h` steps (at most 4 per frame) and drop any remainder above that. Split the segment from last frame's position to the current one evenly across the frame's steps, and queue one brush sub-segment per step.
- Release: `pointerleave`, `pointercancel`, `pointerup` for touch, window `blur` and `document` `mouseleave` all make the surface disengaged at once. `relax` then rises toward 1 at a rate of 12/s, which raises velocity damping from 1.6/s to 9.0/s and recovery from 0.55/s to 8.5/s. The sheet settles in about 0.5 s with no overshoot.
- Rest state: all fields are zero, the screen equals the painted poster exactly, and the rAF loop is stopped. Restart the loop on the next `pointermove`.
- Touch: set `touch-action: pan-y` on the canvas, so a vertical swipe still scrolls the page while horizontal and diagonal finger drags deform the poster. A `pointercancel` from a scroll counts as a release. Do not use hover-only effects. The CTA is a normal tap target at least 44px tall.
- The CTA is excluded from brushing: ignore moves whose target is the CTA.
- Resize: rebuild the grid, repaint both textures and draw one frame.

## Timeline

The live page has no autoplay. Rest is `frame(t) = poster` for all t.

Scripted demo (used by `?capture=1` and `__seek`). Duration 4.0 s. Positions are normalised viewport coordinates. `L = (Lx, Ly)` is the measured lens centre projected into the viewport through the photo layout. `ease(x) = x*x*(3-2x)`, and each move is a cubic Bezier evaluated at `ease(local t)`.
- 0.00 to 0.25 s: idle. The cursor rests at L.
- 0.25 to 1.10 s: drag along the Bezier L, (L.x+0.13, L.y+0.01), (L.x+0.26, L.y+0.02), (L.x+0.34, L.y-0.07), a long rightward pull that stretches the amber visor into a ribbon.
- 1.10 to 1.40 s: released. The cursor glides to (0.30, 0.16) without brushing.
- 1.40 to 2.10 s: drag along (0.30,0.16), (0.18,0.10), (0.08,0.12), (0.12,0.30), sweeping through the wordmark.
- 2.10 to 4.00 s: released. The cursor eases to (0.42, 0.62) by 2.9 s and rests. The poster is back to exact rest by about 2.7 s.

Because the fluid is path-dependent, frame(t) is defined as the state after `n = round(t*60)` fixed steps from a cleared grid along this script. This is deterministic, since the only randomness (grain) is seeded and the brush has no noise.

## Recording hooks

- `window.__ready()` returns true only after both images and both fonts are loaded and the first poster frame is drawn.
- `window.__seek(t)` cancels rAF and ignores real input from then on. If `n` is less than the current step count, it clears the grid and restarts from step 0. It then steps forward to n. During drag windows it brushes the segment between consecutive scripted positions for each step, and at all other times it marks the surface disengaged. It places the fake cursor at the scripted position for t and draws exactly once.
- `?capture=1` ignores real pointer input, hides the system cursor and plays the script in real time from load (looping after 4.0 s, with a clear at each loop). The fake cursor is a 40x40 inline SVG arrow, filled with ink, with a 2.5px stroke in `#F2EFEA` and a soft shadow, positioned so the tip is the hotspot. It sits at z = 3.
- Recommended recording: 1440x900, 60 fps, one `__seek` per frame for 240 frames.

## Accessibility and resilience

- `prefers-reduced-motion: reduce`: draw the static poster once and never start the simulation. Pointer moves do nothing, the cursor is `default`, and the CTA and the hidden text are unchanged. Listen for changes to the media query. Switching to reduce clears the grid and redraws the rest frame.
- Pausing: an IntersectionObserver on the section stops rAF when it is under 1% visible, and `visibilitychange` to hidden does the same. Both clear the fluid so the poster is at rest when the visitor comes back. Resume only on the next pointer move.
- No WebGL2 (or context creation throws, or `webglcontextlost` fires): replace the canvas contents with a 2D context that draws the poster canvas directly, with no warp and no grain, and log nothing louder than `console.info`. The page must still show the full poster, the CTA and the hidden text.
- ARIA: the canvas has `aria-hidden="true"` and `role="presentation"`. All meaningful text (heading, captions, CTA) exists in the DOM. The CTA is the first focusable element in the section, and there is no keyboard trap.
- Memory: reuse typed arrays. Allocate nothing per step and nothing per frame apart from the flow upload.

## Acceptance checks

Run each check at 1440x900, 768x1024, 390x844 and 320x640.
1. After load, before any input, the screen matches the painted poster exactly. Paper is `#D9D6D0`, the wordmark is top-left and fits within `0.93*W`, the four caption blocks are placed as specified, and one dark CTA pill is bottom-left. A screenshot taken 2 s later is identical, so the poster does not drift.
2. The face and visor are visible at all four widths. At 390 and 320 the lens is inside the viewport and the chin is above the CTA.
3. `document.documentElement.scrollWidth === innerWidth` at every width. No horizontal scrollbar ever appears.
4. The console has no errors or warnings on load, during dragging, on resize or after a context loss.
5. A fast horizontal stroke across the visor pulls the amber into a smooth ribbon at least 15% of the viewport long, with no tears, holes, folds, stair steps or white blowouts. Dragging through the wordmark bends the letters into curves with clean edges.
6. After the pointer stops, motion settles within 0.7 s with no visible overshoot. The final frame matches check 1 pixel for pixel, and the rAF loop stops (no callbacks in the Performance panel).
7. Grain stays fixed to the screen while the image moves under it, and never appears on the person.
8. Dragging holds 60 fps at DPR 2 on a recent laptop, the grid is no wider than 320 cells, and the frame time stays under 10 ms.
9. Touch emulation: a horizontal finger drag deforms the poster, and a vertical swipe scrolls the page and releases the sheet.
10. With reduced motion on, the poster is static and nothing moves on pointer input. With WebGL2 disabled, the static 2D poster renders with the CTA.
11. Scrolling the section offscreen or hiding the tab stops rAF. Returning shows the rest state.
12. `?capture=1` plays the 4 s script with the fake cursor. `__seek(1.0)` followed by `__seek(0.5)` gives the same pixels as a fresh `__seek(0.5)`. `__ready()` is false until the fonts load.
13. The page has exactly one CTA, no numbers in the hero copy, no purple or pink, no gradient text, no translucent panels, no borders on chips, and no fade-in on scroll.
