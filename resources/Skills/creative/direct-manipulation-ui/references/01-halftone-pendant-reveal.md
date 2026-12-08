# Halftone Pendant Reveal

A gold pendant hangs on its chain from the top edge of a dark hero. It does not fade in. It assembles from a grid of round dots that fills upward from the bottom of the medallion like liquid rising in a glass. A warm amber halo then swells around the metal, and the dots hand over, top row first, through a mosaic that gets finer in steps until the real photograph is on screen. Moving the pointer, or dragging a finger, swings the pendant a few degrees on its chain. Clicking or tapping the pendant replays the reveal. Good fits: jewellery, watches, small hardware, fragrance bottles, and any single hero object that has a clear hanging point and is photographed on black.

## Result

One full-height hero section on warm near-black. The pendant is pinned at its pivot just above the top edge: right of centre on desktop, centred on tablet and phone. A short copy block sits beside it (desktop) or below it (narrow screens) and contains a wordmark, an eyebrow, a headline, one sentence and one solid amber call-to-action pill. A single WebGL2 fragment shader draws the dots, the halo, the mosaic hand-over and the final photo from one JPEG. The reveal takes 4.4 s. In autoplay the finished photo then holds for 2.2 s and the reveal runs again.

## Visual design

Layout
- `<section class="hero">`: width 100%, height 100svh, min-height 560px, position relative, `overflow: clip`. Put `html, body { overflow-x: clip; }` on the root as well. Below the hero, add a plain footer strip 120px tall (background #14110D, one line of text in #A89F92). The footer exists so the offscreen pause can be tested.
- Canvas: position absolute, inset 0, z-index 0, `aria-hidden="true"`, `touch-action: pan-y`, cursor pointer.
- Copy block: z-index 2, a DOM element above the canvas.
  - At 1024px and wider: left 6vw, bottom 10vh, max-width min(30vw, 440px), text left-aligned.
  - Below 1024px: left 20px, right 20px, bottom max(24px, env(safe-area-inset-bottom)), max-width 520px, centred with auto margins, text centred.
- Wordmark: absolute, top 28px, left 6vw (20px below 1024px), z-index 2.

Colours
- Page background #0B0A08. The shader uses the same value as its base colour, so the canvas edge never shows.
- Floor glow, final state only: amber #B5762A at 0.30 strength, a gaussian rising from the bottom edge with sigma 0.20 x hero height, and horizontally a gaussian centred under the pivot with sigma 0.45 x width.
- Dots: #F4EEE2. At the halo peak they shift toward #FFE2B0.
- Halo: tight layer #FFE7C2, wide layer #E39A3B.
- Headline #F2EDE4. Body and eyebrow #A89F92. Wordmark #F2EDE4.
- CTA pill: solid fill #E8B04A, text #17130D. Hover and focus fill #F2C266. Focus ring: 3px solid #F2EDE4 outline with a 3px offset. The pill has no border or stroke.
- Banned in this build: purple, violet, indigo and pink hues; gradient text; translucent or glass panels; backdrop-filter; 1px borders on any panel or chip.

Type
- Headline: "Iowan Old Style", "Palatino Linotype", Georgia, serif. Weight 500, size clamp(32px, 4.2vw, 62px), line-height 1.05, letter-spacing -0.01em.
- Body: system-ui, -apple-system, "Segoe UI", sans-serif. Size 17px (16px below 600px), line-height 1.5.
- Eyebrow: 13px, letter-spacing 0.14em, uppercase, weight 600.
- Wordmark: 15px, letter-spacing 0.22em, uppercase, weight 600.
- CTA: 16px, weight 600, padding 14px 26px, border-radius 999px, minimum height 48px.

Copy (invented; use exactly this)
- Wordmark: ASTERBY
- Eyebrow: The Low Sun pendant
- Headline: Gold that remembers the hand.
- Body: Cast from recycled gold and finished at a single bench, one piece at a time.
- CTA (an `<a>` styled as a pill, the only call to action on the page): Reserve a fitting
- Footer: Asterby workshop, open by appointment.

Do not put any figures, prices, carat values or other stats in the hero. Do not use numbered cards or rows.

## Assets

`assets/lowsun-pendant.jpg`: 2048 x 2560 px, JPEG quality 88 to 92, sRGB. This is the only image. The shader samples it for the dots, blurs it for the halo and shows it untouched as the final frame.

Composition requirements the math depends on:
- The background must be pure #000000 with no vignette, floor or shadow. Alpha is derived from brightness, so any background grey turns into dots.
- The object is face-on with no perspective, so a 2D rotation about the pivot reads as a real swing.
- The ring is centred horizontally. Its outer diameter is 70 to 78% of the image width and its lowest point is 90 to 95% of the image height, which leaves a black margin below it.
- The chain runs from the bail at 12 o'clock to the top edge of the image and leaves the frame there.

Landmarks to measure in your own generated image and hard-code as constants (image px, y measured downward):
- `PIVOT_X`: horizontal centre of the ring. The pendant rotates about the point (PIVOT_X, 0), which is where the chain leaves the image.
- `BAIL_TOP_Y`: top of the bail loop, where the medallion ends and the chain begins. It is the split point of the fill-height mapping.
- `RING_BOTTOM_Y`: lowest metal pixel of the ring. The fill starts here, and layout keeps it above the copy block.
- `RING_W`: outer diameter of the ring. Layout uses it to stop the ring from crowding the width.

Measuring method: load the image into a 2D canvas and mark a pixel as metal when max(r,g,b) > 24. RING_BOTTOM_Y is the lowest row with at least 3 metal pixels. RING_W and PIVOT_X come from the widest metal span in any row below 40% of the image height. Find BAIL_TOP_Y by eye, at the row where the solid bail loop starts. Check all four constants by drawing debug lines once, then remove the debug code.

Image-generation prompt:
"Studio product photograph of a single gold pendant necklace, shot exactly face-on with no tilt, on a solid pure black background (#000000). No floor, shadow, reflection surface, props, hands, text or logos. Portrait 4:5 framing. The pendant is an open circular frame of polished yellow gold with a rounded profile, its band about 6% of the frame diameter thick. Inside the frame, the lower half is filled by a solid domed half-disc, like a sun sitting on the horizon. Its flat top edge runs straight across the centre and has a fine engraved line just below it. Above that edge, the upper half of the frame is open black space. In that space floats a small polished gold sphere about 14% of the frame diameter wide, held by one very thin vertical bar that connects it to the top inside edge of the frame. At 12 o'clock on the frame sits a rounded bail with a small jump ring. From the bail a fine gold cable chain rises in two strands that open into a narrow V, each about 15 to 20 degrees from vertical, with each link crisp and readable. Both strands exit through the top edge of the image. The frame is centred horizontally and spans about 74% of the image width. Its lowest point sits about 93% of the way down the image. Lighting: a large soft box above left and a narrow strip light on the right, giving long clean highlights along the curved edges, a broad soft reflection across the domed half-disc, and darker bronze tones in the curved transitions so the form reads in three dimensions. Warm natural gold with no glow, flare, sparkle or bloom. Razor sharp from edge to edge."

## Rendering

Context
- `canvas.getContext('webgl2', { alpha:false, antialias:false, premultipliedAlpha:false, preserveDrawingBuffer:true })`. If this returns null, or if shader compilation or linking fails, switch to the fallback (see Accessibility).
- dpr = min(devicePixelRatio, 2). Backing store = CSS size x dpr.
- Geometry is a single oversized triangle with clip-space vertices (-1,-1), (3,-1), (-1,3). There is one program and one draw call per frame, and no per-frame CPU image work.

Built once, after the image loads
1. Photo texture (unit 0). Draw the JPEG into a 2048x2560 2D canvas. For each pixel let m = max(r,g,b), k = clamp((m - 4)/28, 0, 1) and alpha = 255 * k*k*(3 - 2k). Set rgb to 0 where m <= 4. Upload as RGBA8 with no premultiply, generate mipmaps, and use LINEAR_MIPMAP_LINEAR with CLAMP_TO_EDGE.
2. Halo texture (unit 1). Draw the photo canvas at quarter size (512x640) into a black canvas padded 128px on every side (768x896). Make two copies, one with ctx.filter `blur(5px)` and one with `blur(20px)`. Pack them as R = tight blur luminance and G = min(255, 1.6 x wide blur luminance). Linear filtering, no mipmaps.

Layout (on every resize and on font load)
- span = RING_BOTTOM_Y - BAIL_TOP_Y.
- At 1024px and wider: pivotScreenX = 0.62 W and heroScale = min(0.70 H / span, 0.44 W / RING_W).
- Below 1024px: pivotScreenX = 0.5 W and heroScale = min(0.52 H / span, 0.80 W / RING_W, (H - copyH - 40) / RING_BOTTOM_Y), where copyH is the measured height of the copy block.
- The pivot's screen y is -8 CSS px.
- cellImg = 4.0 / heroScale. This makes the dot pitch 4 CSS px at hero scale. It is fixed at layout time, so the dots shrink with the pendant during the pull-back.

Per pixel (fragment shader)
- css = fragment position in CSS px with y pointing down. d = rotate(css - origin, -angle). p = (PIVOT_X, 0) + d / scale gives the image point under the pixel. g = scale x dpr is device px per image px.
- Base colour B(css) = #0B0A08 + floor x amberGaussian(css).
- Photo colour: average 4 taps at offsets ±(0.125, 0.375)/g and ±(0.375, -0.125)/g, using lod max(0, log2(1/g) - 1). Composite as rgb + B x (1 - a). Coordinates outside 0..1 return transparent.
- Fill height h(y): 0 to 0.8 linearly from RING_BOTTOM_Y up to BAIL_TOP_Y, then 0.8 to 1.0 from BAIL_TOP_Y up to y = 0.
- Dot cell: index c = floor(p / cellImg), centre cc = (c + 0.5) x cellImg, local offset l = p/cellImg - c - 0.5. Sample the photo at cc with lod log2(cellImg), which is the cell average from the mip chain. cov = alpha. Y = Rec.709 luma. on = smoothstep(0.05, 0.28, cov). Yn = Y / max(cov, 0.02).
- Uneven fill line per column: jitter = 0.05 x (valueNoise(c.x x 0.17 + seed) - 0.5) + 0.012 x (hash(c.x) - 0.5). Then e = front - (h(cc.y) + jitter), wet = smoothstep(0, 0.03, e) and crest = exp(-((e - 0.012)/0.022)^2).
- Radius, as a fraction of the cell: dry = 0.30 on, wet = mix(0.15, 0.45, sqrt(clamp(1.1 Y))) on, then add 0.05 crest on + 0.06 halo wet on.
- Brightness: dry = 0.13 on, wet = (0.16 + 0.92 mix(Y, min(Yn,1), 0.35)) on. Multiply the result by (1 + 0.5 halo), then add 0.45 crest on. The Yn term lifts thin chain wire so it still reads.
- Antialiased disc: coverage = clamp(r x P - |l| x P + 0.5, 0, 1), where P = cellImg x g is device px per cell. dots = coverage x brightness x mix(#F4EEE2, #FFE2B0, halo).
- Halo: sample unit 1 at (p/4 + 128) / (768, 896). glow = (base + 0.95 halo) x R x #FFE7C2 x 0.6 + (0.5 base + 1.05 halo) x G x #E39A3B x 0.9. Mask it by smoothstep(0, 0.10, front - h(p.y)) and by (1 - settled), where settled = smoothstep(-0.6, 0.9, (sweep - (1 - h(p.y))) / 0.30).
- Soft clip: knee(x) = x when x <= 0.8, otherwise 0.8 + 0.2(1 - exp(-(x - 0.8)/0.2)). dotColour = B + knee(dots + glow).
- Hand-over, from the top down: s = (sweep - (1 - h(cc.y))) / 0.30 + 0.9 (hash(c) - 0.5).
  - If s <= 0, show dotColour.
  - If 0 < s < 1, show a mosaic. Block size = 2 cellImg / 2^floor(4s), which steps through 2, 1, 1/2 and 1/4 cells. Sample the photo at the block centre with lod log2(block) and brighten it by (1 + 0.45(1 - s)). Blend in from dotColour with smoothstep(0, 0.16, s), then add glow.
  - If s >= 1, show photo + glow, clamped to 1.
  - Once t >= 3.01, output the photo colour only.
- Randomness: an integer hash on uvec2 (LCG multiplier 1664525, increment 1013904223, two rounds of xor-shift by 16) salted by a `uSeed` uniform fixed at 7. The same t therefore always gives the same pixels. JS uses no Math.random.

## Interaction

- Pointer (mouse or pen): nx = clamp(2(clientX/W - 0.5), -1, 1) drives the swing. pointerleave on the hero sets nx = 0.
- Touch: on pointerdown with pointerType "touch" inside the hero, track that pointer. While it moves, nx follows its x. On pointerup or pointercancel, set nx = 0 so the pendant swings back to rest. `touch-action: pan-y` keeps vertical page scrolling working.
- Swing integrator, as a damped spring on the angle: target = 0.02 nx rad. Each frame, vel += (38 (target - angle) - 7.5 vel) dt, then angle += vel dt. This is slightly underdamped, so the pendant overshoots once and then settles.
- Sideways sway: sway += (6 nx - sway) min(1, 4 dt), in CSS px, added to the origin's x.
- Rest state: nx = 0, angle = 0, vel = 0, sway = 0. The pendant hangs straight with its pivot at (pivotScreenX, -8).
- Click or tap on the canvas (pointerup within 10px and 300ms of pointerdown) sets the reveal clock to 0. Clicks on the copy block or the CTA do not restart the reveal.
- dt = min(frame delta in seconds, 0.05).

## Timeline

Reveal length D = 4.4 s. Every value is a pure function of t in [0, D].
- front(t) = 0.17 + 0.97 (1 - (1 - clamp(t/1.45, 0, 1))^1.25). The lowest fifth of the medallion is already dotted on frame 0, the medallion is full at about 0.8 s, and the chain is full at about 1.15 s.
- halo(t) = smoothstep(1.0, 1.65, t) x (1 - smoothstep(2.5, 3.0, t)).
- base(t) = 0.24 (1 - smoothstep(2.1, 2.9, t)).
- sweep(t) = -0.06 + 1.60 easeInOutQuad((t - 1.92)/1.08), with the argument clamped to 0..1. This is the top-down hand-over from 1.92 s to 3.00 s.
- floor(t) = smoothstep(2.75, 3.75, t).
- photoOnly(t) = t >= 3.01.
- zoom(t) = 0.985 + 0.015 smoothstep(0, 2.9, t) for t < 2.9, then 1 - 0.065 easeInOutCubic((t - 3.05)/1.35), with the argument clamped. scale = heroScale x zoom.
- Autoplay: the clock advances by dt and the shader draws min(clock, D). The clock wraps to 0 after 6.6 s. The swing is independent of the clock and keeps responding throughout.

## Recording hooks

- `window.__ready()` returns true once both textures are uploaded and the first frame is drawn. In fallback mode it returns true once the `<img>` has loaded.
- `window.__seek(t)` stops the rAF loop from drawing, sets angle, vel and sway to 0, and draws exactly one frame for t clamped to [0, D]. In capture mode it clamps to [0, 9].
- `?capture=1` plays a scripted 9 s demo with a fake cursor. The cursor is a solid #F2EDE4 disc 18px across with no border, absolutely positioned, `aria-hidden`, z-index 3. Its position is a pure function of t:
  - 0 to 4.4 s: the reveal plays and the cursor glides from (80% W, 85% H) to (62% W, 55% H) with easeInOutCubic.
  - 4.6 to 7.0 s: the cursor sweeps to 30% W and back to 80% W.
  - 7.2 s: a click pulse (the disc scales 1 to 0.8 to 1 over 0.2 s) and the reveal restarts. The reveal clock in capture mode is t for t < 7.2 and t - 7.2 after that.
  - nx comes from the cursor x. So that `__seek` stays exact, compute the swing for a seeked t by integrating the spring from rest at a fixed step of 1/120 s from 0 to t. Do not carry state between frames in capture mode.

## Accessibility and resilience

- `prefers-reduced-motion: reduce`: draw the final frame (t = D) once with no loop running, no swing, no sway, and no click-to-replay. Listen for changes to the media query and switch modes live.
- Pausing: an IntersectionObserver on the hero (threshold 0) stops the rAF loop while the hero is offscreen. A `visibilitychange` listener stops it while the tab is hidden. On resume, reset the last timestamp so the first dt is small.
- WebGL2 fallback: hide the canvas and show `<img src="assets/lowsun-pendant.jpg" alt="Low Sun pendant: an open gold ring with a domed half-disc and a small floating sphere, on a fine chain">`. Its height is (RING_BOTTOM_Y x heroScale)px, its top is -8px, and it is positioned so that PIVOT_X lands at pivotScreenX. The copy stays the same. Also handle `webglcontextlost` by switching to this fallback.
- The canvas is decorative and carries `aria-hidden="true"`. The headline is an `<h1>` and all copy is real DOM text. The CTA is reachable by keyboard and has a visible focus ring. There is no keyboard trap.
- Touch: the drag-to-swing and tap-to-replay behaviour described above. Every effect available to a mouse also works with a finger.
- Use `100svh` so mobile browser toolbars do not crop the copy.

## Acceptance checks

Run every check at 1440x900, 768x1024, 390x844 and 320x568.
1. With no pointer input, after 4.4 s: the pendant hangs straight with its pivot at x = 62% (1440) or 50% (the other widths), chain leaving through the top edge. The photo is sharp with no dots, halo or mosaic. A faint amber floor is visible near the bottom edge, and the metal has no colour cast.
2. On frame 0 (`__seek(0)`): only the lower part of the medallion shows bright dots, with a dim dot grid above. At `__seek(1.6)` the amber halo is visible around the metal. At `__seek(2.4)` the top shows mosaic blocks while the bottom still shows dots.
3. The dots are round and on an even 4px grid. They do not shimmer or show moiré while the pendant swings.
4. The ring never overlaps the copy block. At 320x568 the ring bottom stays at least 32px above the copy block.
5. `document.documentElement.scrollWidth === innerWidth` holds at every width, and no horizontal scrollbar appears.
6. The page contains exactly one call to action, no numbers or stats in the hero, no gradient text, no translucent panels, no borders on chips, and no purple, violet, indigo or pink.
7. The console shows no errors or warnings during load, the reveal, resize, or 30 s of idle looping.
8. The frame rate holds at 60 fps at DPR 2 on a 2020-class laptop (Performance panel: one draw call per frame, no long tasks over 50 ms after load).
9. Scrolling the hero out of view, or hiding the tab, stops rAF callbacks. Verify with a counter, then confirm they resume afterwards.
10. With reduced motion emulated: a static final frame, no rAF loop, no swing.
11. With WebGL2 disabled: the fallback image is aligned at the pivot, the copy and CTA work, and the console shows no errors.
12. Touch emulation: dragging swings the pendant and it settles within about 1.5 s of release. Vertical scrolling still works, and a tap on the pendant replays the reveal.
13. Calling `__seek(t)` twice with the same t produces identical pixels. In `?capture=1` the fake cursor follows the script and the reveal restarts at 7.2 s.
14. Failure modes that must not appear: a black flash or blank canvas before the image loads (show the base colour), a square or clipped halo at the texture edges, visible seams between mosaic blocks after 3.01 s, a jump in the pendant after a tab switch, and the chain detaching from the top edge during the swing.
