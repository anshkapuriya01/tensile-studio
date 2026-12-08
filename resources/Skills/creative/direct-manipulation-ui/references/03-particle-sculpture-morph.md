# Particle Sculpture Morph

A sculpture built from a quarter of a million lit grains stands on a dark plinth inside a photographed gallery hall. When the visitor sweeps the pointer through it, a ribbon of grains peels off the surface, trails behind the pointer and settles back into the stone. A wheel gesture or a tap on a pill makes the whole piece flow, top first, from one form into another in about 1.4 s. Good fits: galleries and museums, furniture or ceramics studios, architecture practices, and any brand that wants one physical-looking object that the visitor can touch.

## Result

A single `index.html` (no build step, no framework, plain WebGL2). It shows a full-viewport, 100svh hero with a darkened gallery photograph, and a transparent WebGL canvas on top that draws a particle sculpture standing exactly on the photographed plinth. The sculpture has a warm key light, a cool rim light, a contact shadow, a floor reflection and falling dust in the spotlight cone. A small solid top bar holds the wordmark and the only call to action. A form label with a leader line points at the sculpture, and two solid pills at the bottom pick the form. At rest the sculpture shows the form COLONNADE, sways ±0.18 rad and sheds a few loose grains.

## Visual design

- Page background `#0A0B0C`, text `#F1EEE9`. Fonts from Google Fonts: Inter (400, 500) for prose and IBM Plex Mono (400, 500) for labels. All label text is uppercase with letter-spacing 0.16em to 0.2em.
- Layer order, from back to front:
  - z 0: `.hall` is a fixed full-bleed div with `background: url(assets/hall.jpg) center 52% / cover`, `transform: scale(1.15)` and `filter: brightness(0.88) contrast(1.06)`.
  - z 4: the WebGL canvas, fixed and full-bleed, `aria-hidden="true"`, premultiplied alpha, `pointer-events: none`.
  - z 10: the HUD (bar, label, pills, caption).
- Top bar: 20px from the top and 28px from the left and right edges, `display:flex; justify-content:space-between; align-items:center`. It is a solid `#121416` strip, 44px tall, radius 22px, padding 0 8px 0 18px.
  - Left side: the wordmark "HALDEN FOUNDRY" in IBM Plex Mono, 11px, weight 500, colour `#F1EEE9`, followed by " / SCULPTURE ARCHIVE" at weight 400, colour `#8E8A84`.
  - Right side: the single CTA, an `<a>` reading "Plan a visit". It is a solid `#E8DCC8` pill with text `#14120F`, Inter 13px weight 500, height 32px, padding 0 16px, radius 16px. On hover the fill becomes `#F4EADA`, and the focus ring is a 2px `#E8DCC8` outline with 3px offset.
  - At 390px and below, hide " / SCULPTURE ARCHIVE".
- Form label (`.tag`), absolutely positioned at left 60vw and top 35svh. Recompute these from the sculpture's projected top-right corner after each resize, and clamp them so the label stays inside the viewport with 16px of margin. The label is a row with a 12px gap:
  - a solid `#D9D4CC` leader bar, 64×1px;
  - a solid 6px dot of `#F1EEE9` at the left end of the bar;
  - the title, IBM Plex Mono 19px, weight 500, letter-spacing 0.2em, `#F1EEE9`, padding 2px 5px, reading "COLONNADE" or "VESSEL";
  - below the title, 5px down, a subtitle in 9.5px with 0.16em letter-spacing in `#8E8A84`, reading "STUDY A · LOAD AND SPAN" or "STUDY B · TURNED FORM".
  - A solid `#F1EEE9` block (`.wipe`, absolutely positioned over the title, `transform-origin:left`) covers the text while the name swaps.
  - At 390px width and below, move the label to centred, top 18svh, and drop the leader bar.
- Caption: bottom-left, 28px from the left and 76px from the bottom, max-width 300px. It contains an `<h1>` in Inter 22px (28px at 1024px and wider), weight 500, line-height 1.15, reading "Stone that answers your hand." Under it is a `<p>` in 14px `#B3ADA5`, reading "Drag through the piece to disturb it. Scroll to change the study." Below 768px, centre the caption above the pills with 64px of bottom offset and font size 19px.
- Pills: a row centred 22px from the bottom with a 8px gap. Each pill is a `<button>`: IBM Plex Mono 10px, 0.16em letter-spacing, uppercase, padding 8px 15px, radius 999px, no border.
  - Idle: solid fill `#1A1C1F`, text `#A9A49C`.
  - Active (`aria-pressed="true"`): fill `#F1EEE9`, text `#14120F`.
  - Hover: fill `#26292D`.
  - Labels: "Colonnade" and "Vessel".
- Do not add glass panels, backdrop blur, 1px strokes, gradient text, purple, violet, indigo or pink tones, numbered labels, statistics, or a second CTA. Use `html, body { overflow-x: hidden; max-width: 100% }`.

## Assets

`assets/hall.jpg`, 2560×1440 JPEG, quality 85, sRGB. This is the only image.

- Purpose: the room the sculpture stands in. The canvas places the sculpture on the plinth using measured pixels, so the composition has to obey these rules:
  - One low, wide plinth, horizontally centred (its centre within ±1% of x = 1280). Its top face sits between 62% and 72% of the image height.
  - A head-on camera, so the plinth's front edge is horizontal.
  - A single overhead spotlight fixture straight above the plinth.
  - Nothing at all on the plinth top.
  - Mid-tones overall must be below luminance 0.25, so that additive white grains read clearly.
- Landmarks to measure in the generated image, in image pixels. Store them as constants at the top of the script:
  - `PLINTH_TOP = (px, py)`: the centre of the plinth's top face, where the sculpture base touches.
  - `PLINTH_HALF_W`: half the width of the plinth top in px.
  - `PLINTH_FRONT_DY`: the vertical px from `PLINTH_TOP` down to the visible front top edge.
  - `PLINTH_BOTTOM_DY`: the px from `PLINTH_TOP` down to where the plinth meets the floor.
  - `LAMP_DY`: the px from `PLINTH_TOP` up to the fixture's lower face.
  - Set the image scale `IMG_PX_PER_UNIT = PLINTH_HALF_W / 0.48`, which makes the plinth half width 0.48 sculpture units. Every plinth and lamp height in units is then the matching px value divided by `IMG_PX_PER_UNIT`.
- Generation prompt:

> Photoreal architectural photograph of an empty, dimly lit sculpture gallery, seen head-on along its central axis in strict one-point perspective. The walls and pillars are dark basalt and smoked oak, and the far wall is plain dark stone. A single low, wide, matte charcoal stone plinth stands in the exact horizontal centre of the frame, its top face about two thirds of the way down the image, with nothing on it. Directly above it, one rectangular ceiling spotlight casts a soft, faintly visible cone of neutral warm-white light onto the plinth. Small warm brass wall lights glow at low intensity along both side walls. The floor is honed dark stone with soft, blurred reflections. Palette: charcoal #0C0D0E to warm graphite #2B2926, with muted brass #B8894A accents only. The image is crisp, with low noise, a 24 mm lens and eye-level camera. No people, no artwork, no text, no logos, no plants on the plinth. Keep the image dark overall so that a glowing white sculpture placed on the plinth stands out.

## Rendering

**Context.** Call `canvas.getContext('webgl2', {alpha:true, premultipliedAlpha:true, antialias:false, depth:false})`. Set `DPR = min(devicePixelRatio, 2)`. Enable `EXT_color_buffer_float`. If it is present, the scene target is RGBA16F. Otherwise use RGBA8 and multiply the accumulated colour by 0.25 before writing, then by 4 in the composite pass.

**Photo fit.** This mirrors the CSS cover, the 52% position and the scale. Let W×H be the CSS viewport.
- `s0 = max(W/2560, H/1440)`, `ox = (W − 2560·s0)/2`, `oy = (H − 1440·s0)·0.52`.
- The plinth point on screen before the zoom is `P = (PLINTH_TOP.x·s0 + ox, PLINTH_TOP.y·s0 + oy)`. The CSS scale pushes it away from the centre: `A = C + (P − C)·1.15`, with `C = (W/2, H/2)`.
- `k = IMG_PX_PER_UNIT·s0·1.15` CSS px per unit.
- Sculpture space is y up, with the base plane at `y = −0.70`. Origin on screen: `O = (A.x, A.y − 0.70·k)`.
- Projection, with camera distance 2.85: `p = 2.85/(2.85 − z)` and `screen = O + (x, −y)·p·k`.

**Geometry, built once at load.** Use a seeded PRNG (mulberry32 with a fixed seed, for example 51721) for every random value. The particle count `N` is 262,144 when the viewport is 1024px or wider, 131,072 below that, and 65,536 when `navigator.hardwareConcurrency ≤ 4`. Each particle stores position, normal and baked occlusion for both forms, plus a seed vec4 in [0,1).

- Surface sampling: divide N between parts by surface area. Inside each part, map an R2 low-discrepancy sequence (α1 = 0.7548777, α2 = 0.5698403) onto the part's (u, v) parametrisation. Add jitter of ±0.7/√n cells. On parts more than 3× longer than wide, sample in near-square chunks so that no stripe pattern appears.
- Form A, COLONNADE:
  - Three columns, radius 0.095, at x = −0.30, 0, 0.30 and z = −0.04, 0.03, −0.04, running from y −0.70 to 0.56 with domed caps 0.05 tall.
  - A capsule lintel, radius 0.09, laid diagonally across the front from (−0.50, −0.22, 0.16) to (0.50, 0.30, 0.16).
  - Column occlusion: `ao = (0.80 + 0.20·smoothstep(−0.70, −0.45, y))`, times 0.86 on faces that point at a neighbour, times `(0.35 + 0.65·sh)`. Here `sh` is the lintel's cast shadow along the key light: `smoothstep(0.8r, 1.7r, distance from the light ray to the lintel axis)`.
- Form B, VESSEL: a surface of revolution with radius r(y) given by a Catmull-Rom curve, 40 steps per span, through this own profile of (y, r) points:
  (−0.70, 0.14), (−0.67, 0.15), (−0.63, 0.10), (−0.56, 0.11), (−0.42, 0.21), (−0.25, 0.30), (−0.05, 0.37), (0.10, 0.38), (0.24, 0.33), (0.34, 0.24), (0.40, 0.16), (0.46, 0.12), (0.54, 0.13), (0.59, 0.16).
  - Add a turned ridge `+0.006·exp(−((y − 0.25)/0.01)²)`.
  - Add a torus lip at y 0.60 with R 0.16 and tube radius 0.022.
  - Add two handles: tubes of radius 0.028 swept along a cubic Bézier in the (radial, y) plane through (0.29, 0.20), (0.47, 0.30), (0.42, 0.56), (0.15, 0.50), at azimuths −0.40 and π − 0.40.
  - Body occlusion: `0.66 + 0.34·smoothstep(−0.70, −0.45, y)`, darkened by 18% in a band ±0.05 around y 0.34. Handle occlusion: `0.92 − 0.30·max(0, −dot(n, radialDir))`.
- Pairing, which is what makes the morph look like flowing sheets: sort each form into 64 equal-count height bands, and sort each band by x. Particle i in A then flies to particle i in B. Scale B's brightness by areaB/areaA so both forms read equally bright.

**Particle vertex shader** (`t` is time in seconds, `m` is the eased morph value from 0 to 1):
- Morph: `delay = 0.24·clamp((0.62 − yA)/1.32) + 0.05·seed.z`, `s = clamp((m − delay)/0.71)`, `e = s³(s(6s − 15) + 10)`, `b = sin(π·s)`. The base position is `mix(A, B, e)`.
- While `b > 0`, let `f = smoothstep(0, 1, b)`:
  - twist about the y axis by `f·(0.70 + 0.40·y)` rad;
  - take 3 curl-noise advection steps, `q += curl(1.45q + (0, −0.32t, 2.3))·0.017·f`, where curl comes from three offset 3D simplex-noise gradients;
  - lift y by `0.07·f²`.
- Loose grains: when `seed.z > 0.99` and the normal faces the camera, drift along the normal by up to 0.06, rise by 0.045 on a loop of 4 to 7 s, and fade by `sin(π·phase)`.
- Drag: take 16 trail samples `(x, y, strength)` in sculpture units.
  - Weights: `w = exp(−46d²)·str` and `wb = exp(−15d²)·str`.
  - Displacements: `D = Σw(cursor − sample)/max(1, Σw)`, and `Db` is the same sum using `wb`.
  - `disp = D·(1 − 0.8·seed.x^1.6)`.
  - If `|disp| > 0.003`, let `a = smoothstep(0, 0.45, |disp|)`. Add curl at scale 2.1 times 0.03a and at scale 3.4 times 0.01a, move toward the camera by `0.20·|disp|·(0.55 + 0.45·seed.y)`, and add jitter of ±0.005a.
  - Then add `Db·0.075`.
- Idle yaw: rotate about y by `sin(0.55t)·0.18`.
- Lighting:
  - Key light, direction normalize(−0.62, 0.55, 0.56), colour `#FFF4E6`. Wrap diffuse `(n·L + 0.22)/1.22`, and Blinn-Phong specular with exponent 26 times 0.55.
  - Rim light, direction normalize(0.80, 0.28, −0.53), colour `#D6E4F0`: `(1 − n·v)^2.6·clamp(n·Lr + 0.3, 0, 1.3)·0.62`.
  - Ambient `(0.36, 0.37, 0.40)·0.10`.
  - Spot falloff: `mix(0.6, 1, smoothstep(−0.70, 0.50, y))`.
  - Grain brightness: `0.58 + 0.42·seed.w`. About 2.8% of grains are sparkles and get +0.85.
  - Limb evening: multiply by `smoothstep(−0.06, 0.14, n·v)·max(n·v, 0.09)`.
  - Shade A and B separately, each with its own normal, then blend the two colours by `e`. Never blend the normals, because that produces dark specks during the morph.
  - Loose and dragged grains tint toward `(0.95, 0.95, 0.96)`.
- Point size: `(1.22 + 0.30·seed.y)·p^1.6` CSS px, times 1.25 when free, with a minimum of 2.4 device px. Divide colour by `size²·DPR²` so that total energy does not depend on size. Global gain is `6.2·262144/N`.

**Passes, every frame:**
1. Scene target at full resolution with a 24-bit depth renderbuffer.
   - Depth pre-pass: points at 1.9× size, colour mask off, depth LESS, pushed back by 0.011 in z. Skip free grains and back-facing normals.
   - Colour pass: additive `ONE, ONE`, depth LEQUAL, depth writes off. Round sprites weighted `exp(−2.6r²)`. Alpha carries coverage. The result is that only the front shell accumulates.
2. Motes into the same target: 72 dust motes and 8 falling drops inside a cone from just under the lamp down to the plinth top, radius 0.075 at the top and 0.56 at the bottom.
   - Motes fall 0.035 to 0.095 units/s with a sideways sway of amplitude 0.01 and a twinkle, at 1.5 to 3 px.
   - Drops fall 1.1 to 1.6 units/s as 13px vertical streaks.
   - Colour `(0.92, 0.93, 0.95)`, additive, no coverage. Positions come only from the seeded PRNG and t.
3. Bloom:
   - Downsample with 4 taps to half resolution.
   - Separable 9-tap gaussian with weights 0.2270, 0.1946, 0.1216, 0.0541, 0.0162.
   - Downsample to 1/8 resolution and blur again with 1.5-texel steps.
4. Composite into the default framebuffer:
   - `hdr = full·0.74 + half·0.52 + blurHalf·0.20 + blurEighth·0.17`.
   - Floor reflection: both blurs mirrored about the plinth bottom line, times 0.20, fading over 0.5 units below it.
   - Tone map: `c = 1 − exp(−1.28·hdr)`.
   - Add plinth light in screen space from the landmarks, all in warm white `(1, 0.97, 0.92)`: a top pool `0.015 + 0.10·exp(−(x/0.26)²)`, a thin sheen on the front edge, a soft spill down the plinth face, and a 0.05 floor glow.
   - Contact shadow: 3 taps of `blurHalf` coverage just above the base, alpha up to 0.62.
   - Output alpha: `max(maxChannel(c), shadow, solid)`, where `solid = 0.97·smoothstep(0.60, 1.15, halfCoverage)`. This makes dense stone opaque over the photo while the glow adds on top like light.

## Interaction

- Pointer move (mouse, pen or touch) on `window`:
  - Convert the position to sculpture units using the inverse of the base projection (z = 0).
  - Push `(x, y, time)` into a ring buffer of 64 entries.
  - Update speed in units/s as `speed = 0.55·speed + 0.45·instantSpeed`.
  - Each frame, sample the buffer at 16 ages spaced evenly from 0 to 0.80 s, linearly interpolated. Each sample's strength is `min(1, speed/0.6)·(1 − smoothstep(0.34, 0.80, age))`.
  - After 50 ms with no movement, decay speed by `exp(−14·dt)`. The sculpture has no spring state; its rest state is simply every trail strength reaching 0.
- Wheel: add `deltaY` (in pixel mode, multiply line mode by 16) to an accumulator, and clamp it to ±160. When it passes +100, the target becomes VESSEL; when it passes −100, the target becomes COLONNADE. Do not call `preventDefault`.
- Pills: a click sets the target and updates `aria-pressed`. The keys ArrowLeft and ArrowRight toggle the target when focus is inside the hero.
- Morph integrator: `raw` moves linearly toward the target at 1/1.38 per second, and `m = smoothstep(0, 1, raw)` goes to the shader.
- Label: the wipe block's `scaleX = sin(π·clamp((m' − 0.16)/0.32))`, where `m'` is `m` mirrored for the reverse direction. Swap the title, the subtitle and the active pill at `m' = 0.34`, while the block covers the text.
- Touch:
  - The canvas never receives events. On the hero, set `touch-action: pan-y` so vertical scrolling still works, and feed the trail from `pointermove` while a touch is down.
  - Inside the projected bounding box of the sculpture plus 24px, use `touch-action: none` (a transparent hit div sized to that box), so finger drags disturb the stone.
  - A vertical swipe of more than 70px inside that box, where |dy| > 2|dx|, toggles the form, just like the wheel.
- dt: `dt = min(0.05, (now − last)/1000)`.

## Timeline

Every visual is a pure function of `t` plus state. For capture, the state is also a function of `t`:
- Morph: `m(t) = smoothstep(2.30, 3.68, t)` takes COLONNADE to VESSEL.
- Yaw: `sin(0.55t)·0.18`. Noise time is t.
- Fake cursor position: a cubic Hermite curve with Catmull-Rom tangents through these keys (time in s, x and y in units): 0.00 (0.80, −0.95), 0.45 (0.45, −0.10), 0.80 (0.22, 0.18), 1.12 (−0.12, 0.34), 1.42 (0.03, 0.14), 1.70 (0.40, −0.12), 2.05 (0.74, −0.60), 2.50 (0.90, −0.94), 4.60 (0.94, −0.99).
- Trail at frame t: for k = 0..15, `age = 0.8·k/15` and `τ = t − age`. Each sample's position is the cursor path at τ, and its strength is `smoothstep(0.38, 0.58, τ)·(1 − smoothstep(1.78, 2.02, τ))·(1 − smoothstep(0.34, 0.80, age))`.
- Beats:
  - 0 to 0.4 s: the cursor glides in.
  - 0.4 to 1.8 s: a ribbon is dragged up and back through the columns.
  - 1.8 to 2.3 s: the ribbon re-forms.
  - 2.3 to 3.7 s: the morph.
  - 3.7 to 4.3 s: VESSEL at rest.
- Motes: `y(t) = top − ((phase + v·t) mod height)`, with phase and v taken from the PRNG.

## Recording hooks

- `window.__ready()` returns true once `hall.jpg` has decoded, the geometry buffers are uploaded and the first frame is drawn.
- `window.__seek(t)` cancels the rAF loop, sets every time-driven value from the Timeline above, and draws exactly one frame. Calling it twice with the same t must give an identical frame.
- `?capture=1`:
  - Hide the pills and the CTA hover state.
  - Show a fake cursor: a 40px SVG arrow with fill `#0C0D0E`, a 2.6px `#FFFFFF` stroke and a drop shadow of 0 2px 6px at 40% black, placed with `transform` at the projected cursor point.
  - Run the 4.3 s timeline on a loop.
- The recording target is 1440×900 at DPR 2: 258 frames at 60 fps.

## Accessibility and resilience

- `prefers-reduced-motion: reduce`:
  - Yaw is fixed at 0. There are no loose grains and no drops. Motes are drawn static at t = 0.
  - Drag displacement is disabled, so the pointer does nothing to the stone.
  - A form change skips the flight. Global gain fades to 0 over 0.2 s, the form swaps, and the gain fades back over 0.2 s. The label swaps without the wipe.
  - Capture mode ignores this setting.
- Pausing: an IntersectionObserver on the hero stops rAF when visibility drops below 1%. `visibilitychange` stops it while the tab is hidden. On resume, reset `last` so that the first dt is 0.
- WebGL2 missing or context creation failure:
  - Keep the photo.
  - Draw a static Canvas 2D version: 20,000 points of the current form, projected with the same math, as 1.5px `#EDE7DE` dots at 0.55 alpha, plus a soft dark ellipse for the contact shadow.
  - Pills redraw the other form instantly. Log one `console.info` and nothing else.
- `webglcontextlost`: call `preventDefault`, stop the loop, and rebuild GPU resources on `webglcontextrestored`. CPU geometry is kept, so no reseeding is needed.
- ARIA:
  - The canvas and the hall div get `aria-hidden="true"`.
  - The h1, the paragraph, the CTA and the pills are real DOM.
  - The label has `aria-live="polite"` and announces "Showing Colonnade" or "Showing Vessel".
  - The pill group has `role="group"` and `aria-label="Choose study"`.
  - Every control has a visible focus style, and contrast is at least 4.5:1.
- Resize: recompute the fit, the landmarks and the targets (debounced by 100 ms). Never rebuild the geometry.

## Acceptance checks

1. At 1440×900, 768×1024, 390×844 and 320×568, the sculpture base sits on the photographed plinth top within 3px, centred within 3px of the plinth centre, at the same scale relative to the plinth on every aspect ratio.
2. Rest state after load, with no input: COLONNADE, the COLONNADE pill pressed, the label reading "COLONNADE", yaw swaying ±0.18 rad over about 11.4 s, about 1% of grains drifting, and motes falling inside the cone.
3. The console shows no errors or warnings, with or without `?capture=1`.
4. `document.documentElement.scrollWidth === innerWidth` at all four widths.
5. Exactly one CTA ("Plan a visit"). No numbered labels, no stats, no purple or pink, no gradient text, no translucent or blurred panels, no 1px borders on the bar, the pills or the CTA.
6. A fast pointer sweep pulls a visible ribbon that follows the cursor and is fully back in the surface 0.8 s after the cursor stops. A slow sweep barely marks the surface.
7. One wheel notch past the threshold, or a tap on a pill, morphs the form over 1.3 to 1.5 s. The top leaves first, the particles travel as sheets, and the label wipe covers the swap.
8. During the morph there are no dark specks, no visible back faces through the front, and no stripe or lattice pattern on any surface.
9. The plinth shows a light pool, a contact shadow under the base, and a faint mirrored glow below the plinth.
10. Steady 60 fps at 1440×900, DPR 2, in desktop Chrome, and at least 50 fps at 390px on a recent phone. The geometry is built once (check with a counter).
11. Scrolling the hero out of view, or hiding the tab, makes the rAF callback count stop increasing.
12. With reduced motion emulated: no sway, the pointer has no effect, and a form change is a 0.4 s fade.
13. With WebGL2 forced off (`getContext` returning null): a static 2D sculpture appears on the plinth, the pills still switch forms, and there are no errors.
14. On touch emulation, a finger drag across the sculpture disturbs it, a vertical swipe outside the sculpture box scrolls the page, and a vertical swipe inside it toggles the form.
15. `__seek(1.1)` called twice produces pixel-identical frames, and `__ready()` is false until `hall.jpg` has loaded.
