---
name: direct-manipulation-ui
description: "Use when building a hero or interactive web component the pointer physically manipulates (WebGL, canvas, CSS 3D, springs, particles)."
version: 2.0.0
author: Tensile
license: Proprietary (Tensile Studio)
category: frontend
metadata:
  tensile:
    tags: [frontend, animation, webgl, interaction, creative, hero]
    related_skills: [animated-components, premium-motion-transitions, anti-slop-web-design, gsap-core]
---

# Direct manipulation UI

Ten build specs for single-file interactive components. In each one the visitor
pushes one main object around with the pointer, and the object always settles
back to an exact, known rest state. Use them as the starting point for a hero or
signature section.

## What "direct manipulation" means here

The page has one main object: a pendant, a poster, a sculpture, a shelf, a
meadow, a grid, a house. Pointer, wheel, touch or click input acts on that object
physically. It swings on a spring, bends like liquid, sheds grains, flips tiles,
pulls a book off a shelf, or flies the camera through a doorway. When input
stops, the object returns to a known rest state with no drift. Nothing else on
the page moves for decoration.

The work is in the physics and the rest state, not in effects layered on top.

## Files

`references/<NN>-<name>.md` holds one complete build spec per component. Every
spec has the same sections:

- Result
- Visual design
- Assets, with image-generation prompts and the landmarks to measure
- Rendering
- Interaction
- Timeline
- Recording hooks
- Accessibility and resilience
- Acceptance checks

The house rules below are already built into every spec. Each spec uses an
invented placeholder brand; replace it with the client's.

No images are bundled. Generate them from each spec's asset prompts, or use the
client's own photos, then measure the landmarks the spec lists.

## Catalogue

| # | Spec | Technique | Interaction | Best fit |
|---|---|---|---|---|
| 01 | `01-halftone-pendant-reveal.md` | WebGL2 halftone dot fill, warm halo, mosaic hand-over to the photo | Drag swings the pendant on a spring; click or tap replays the reveal | Jewellery or a hanging product |
| 02 | `02-liquid-poster.md` | CPU flow-map grid warping a painted poster texture in a shader | Pointer or finger strokes drag photo and type like liquid; release springs back exactly | Fashion, eyewear, editorial campaigns |
| 03 | `03-particle-sculpture-morph.md` | WebGL2 point-sprite surface particles, depth pre-pass, bloom, photo compositing | Sweeps pull ribbons of grains; wheel, pills or swipe morph between two forms | Galleries, ceramics, furniture, architecture |
| 04 | `04-record-shelf-player.md` | CSS 3D sleeve flight along a Bezier curve, Canvas 2D vinyl and tonearm | Hover lifts a spine; click swaps the playing record in a multi-step 3D move | Record labels, music archives, audio catalogues |
| 05 | `05-pixel-globe-rift.md` | Canvas 2D pixel-tile globe, scrubbed pinch, glowing seam, tear reveal | Scroll, swipe or keys close the globe into a seam that tears open onto the product console | Logistics, monitoring, mapping products |
| 06 | `06-interactive-meadow.md` | WebGL2 bendable sprite stems on two canvases either side of the DOM headline | Sweeps bend stems, spin heads and shed petals; the CTA bursts the field | Seed, garden, outdoor brands |
| 07 | `07-tile-flip-mosaic.md` | Canvas 2D strip-sliced perspective flips across landmark-aligned portraits | Hover or drag flips tiles to other sitters; click ripples the whole grid | Museums, portrait studios, collections |
| 08 | `08-bookshelf-to-spread.md` | CSS 3D book boxes painted per pixel; a closed loop that never scrolls sideways | Hover pulls a book out; drag or wheel turns the loop; click opens the spread | Publishers, binderies, archives, catalogues |
| 09 | `09-gravity-well-grid.md` | Canvas 2D wireframe grid warped by a Gaussian pinch, ripple and wake | The funnel follows the pointer on an underdamped spring; rows swap the preview card | Designer, studio or dev-tool portfolios |
| 10 | `10-room-flythrough.md` | Canvas 2D frame sequence aligned by zoom, radial zoom blur, roofline occluder | Click the doorway, a tab or swipe to dolly between rooms, forwards or back | Rentals, hotels, architecture, show homes |

Pick by interaction first and subject second. A jewellery brand that wants a
liquid feel should start from 02, not 01.

## Engineering rules shared by all ten

- **Device pixel ratio:** cap at 2 with `Math.min(devicePixelRatio, 2)`. Use 1.5
  when the component sits on an ordinary page with other heavy content.
- **One full-screen pass per frame:** where the spec allows it, draw one oversized
  triangle `(-1,-1), (3,-1), (-1,3)`. Build textures once at load. Do no CPU image
  work per frame.
- **Springs:** use semi-implicit integration,
  `v += ((target - x) * k - v * c) * dt; x += v * dt`.
  - Choose a damping ratio of 0.6–0.9: lower overshoots and feels alive, higher
    feels heavy.
  - For feel that doesn't depend on the refresh rate, integrate in fixed substeps
    (1/120 s) through an accumulator.
- **Frame time:** cap `dt` at 0.05 s, so a hidden tab or a hitch never blows up the
  simulation.
- **Randomness:** keep it deterministic. Use seeded integer hashes or mulberry32,
  never `Math.random()` in the render path, so every frame and every recording
  repeats exactly.
- **Release:** letting go of the object raises the damping instead of snapping it
  back, so it glides home in about half a second and lands exactly on the rest
  state.
- **Idle:** when total motion drops below a small threshold, zero the fields and
  stop drawing until the next input.
- **Image coordinates:** geometry that must line up with a photo is stored in
  image space and mapped through the same cover-fit transform as the image.
  Measure it from the actual image; never eyeball it.
- **Required guards in every build:**
  - a full `prefers-reduced-motion` version
  - pause when offscreen (IntersectionObserver) and when `document.hidden`
  - a touch equivalent for every pointer effect
  - `aria-hidden` on decorative canvases, with meaningful text kept in the DOM
  - a static fallback when WebGL2, the canvas or the first asset is unavailable;
    never a blank canvas

## Recording hooks

Every spec exposes the same hooks. They are how you verify a build and how a
promo video gets recorded at exact frames.

- `window.__ready()` returns true once fonts and assets are loaded.
- `window.__seek(t)` stops the live loop and draws the exact frame for `t` seconds.
- `?capture=1` plays a scripted demo with a fake cursor.

## Procedure

1. **Pick the spec** whose interaction matches how the brand should feel (swing,
   liquid, grains, flip, pull-out, gravity, fly-through). Read it in full.
2. **Re-skin Visual design** for the brand: subject, palette, type and copy. Keep
   the house rules below.
3. **Produce the assets.** Either use the client's photos, or generate them from
   the spec's prompts. When you generate:
   - Change only the subject and palette lines.
   - Keep the composition, background, lighting and size instructions; the math
     depends on them.
   - Measure every landmark the spec lists in the new image.
4. **Keep Rendering, Interaction and the integrators.** Change constants only to
   fit new geometry. Never swap a deterministic routine for an ad hoc tween.
5. **Write Timeline phases as pure functions of `t`,** and keep the recording hooks
   working.
6. **Verify in a real browser,** served over http (WebGL can't read images on
   `file://`), at 1440, 768, 390, 360 and 320 px wide:
   - no console errors
   - `document.documentElement.scrollWidth <= innerWidth` at every width
   - `__seek(t)` screenshots at the start, mid-interaction and at rest; the rest
     frame must match the intended still exactly
   - dispatched pointer events drive the real interaction, and it settles back
   - reduced motion, emulated, shows the static version
   - the frame rate stays near 60 fps at DPR 2
7. **Run the spec's Acceptance checks** line by line before reporting done.

## House rules

All ten specs already follow these. Keep them when re-skinning.

- No horizontal scrolling or sideways scroll-snap rows, at any width.
- No stroked or bordered cards, panels or chips.
- No translucent glass panels and no `backdrop-filter`; bars, pills and cards get
  solid fills.
- No numbered cards or rows (01/02/03, steppers).
- No purple, violet, indigo or pink palette, and no gradient text.
- No reveal-on-scroll entrance effects. Scroll may drive the object directly
  (05's rift, 03's morph), but never fades sections in.
- Exactly one hero call to action.
- No stats, counts or spec claims in the hero.

## Pitfalls

- A blank or black canvas when opened from disk: serve the page over http.
- Regenerated images with different framing break the measured landmarks
  silently. Measure again after every new image.
- One signature object per page. Never put a second heavy WebGL scene on the
  same page.
