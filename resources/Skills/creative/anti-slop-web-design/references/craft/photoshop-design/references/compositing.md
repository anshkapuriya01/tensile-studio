# Compositing: layers, blending, masks, PNGs, perspective, shadows, light, depth

## Layers (think in a stack)
Build every hero or visual as named layers, bottom to top, and keep each as its own file or element:
```
7  grade        colour look over everything (CSS filter on the wrapper, or an overlay with a blend mode)
6  foreground   out-of-focus element crossing the frame (optional, blurred)
5  subject      transparent PNG/WebP cutout, sharp
4  shadows      contact + cast shadow of the subject (own layer so it can be tuned)
3  type         headline (can sit BEHIND the subject: that is the Z-axis break)
2  midground    props, secondary objects, slightly softer
1  background   environment or colour field, softest, lowest contrast
```
In HTML: one wrapper with `position: relative; isolation: isolate`, children absolutely placed with
`z-index` in that order. `isolation: isolate` keeps blend modes inside the composite.

## Blending modes (what each is for)
| Mode | Effect | Use it for |
| --- | --- | --- |
| normal | covers | most layers |
| multiply | darkens; white disappears | shadows, ink that looks printed, scanned textures and line art on light grounds |
| screen | lightens; black disappears | light leaks, glows from a real source, sparks, dust on dark grounds |
| overlay | contrast; mid-grey disappears | texture (paper, grain) over a photo, punchy colour tint |
| soft-light | gentle overlay | subtle grain, dodge/burn layers, mild toning |
| hard-light | strong overlay keyed on the top layer | graphic texture, strong light patterns |
| color-dodge / color-burn | extreme brighten / darken | small highlights or burns; easy to overdo |
| darken / lighten | keeps darker / lighter pixel | combining two exposures, removing a light/dark background quickly |
| difference / exclusion | inverts by the layer | type that stays legible over any image (use sparingly) |
| hue / saturation / color / luminosity | takes that channel from the top layer | recolouring a product (color), keeping texture while toning (color), sharpening without colour shift (luminosity) |
CSS: `mix-blend-mode` (element over what's behind) and `background-blend-mode` (between background
layers). Pillow: `ImageChops.multiply / screen / overlay / soft_light / darker / lighter / difference`.

## Masks
- **Layer mask = alpha.** White shows, black hides, grey is partial. Always feather (1-3 px for edges of
  objects, 20-40% for gradient blends).
- **CSS:** `mask-image: linear-gradient(to bottom, #000 70%, transparent)` for fades;
  `mask-image: url(mask.png)` for shapes; `clip-path: polygon(...)`/`path(...)` for hard shapes.
- **Gradient mask** to blend two photos or fade a cutout's base into the ground.
- **Luminosity mask:** select by brightness (sky, highlights) to edit only those tones: in Pillow,
  `mask = img.convert("L").point(lambda v: 255 if v > 200 else int(v * 255 / 200) if v > 120 else 0)`.
- **Refine edges:** grow/shrink the mask 1-2 px (`ImageFilter.MinFilter(3)` to pull in a halo,
  `MaxFilter(3)` to grow), then blur the mask, not the image.

## Working with transparent PNGs (cutouts)
- **Getting the cutout:** `uvx rembg i in.jpg out.png` (U2-Net) gives good alpha for products and people;
  check hair and transparent parts at 200%.
- **Clean the alpha:** generated or auto-cut PNGs carry soft halos. Harden: alpha < 70 -> 0, alpha > 200
  -> 255, linear between, then a 3 px MinFilter to pull the edge in. Remove colour fringe by
  de-saturating the outer 2 px of the edge (defringe).
- **Match before placing:** same white balance, contrast, black point, sharpness and grain as the scene
  (references/color-and-tone.md). A cutout that is cleaner than its background reads as a sticker.
- **Size by real scale:** a mug next to a laptop is about 1/3 its height. Wrong scale breaks realism first.
- **Formats:** WebP/AVIF with alpha are 5-10x smaller than PNG; keep PNG for crisp graphics or when a
  tool needs it. Trim transparent margins and set the box to the visible object.
- **No glow, no stroke, no drop-shadow halo around cutouts.** Use a real shadow (below).

## Perspective
- **Find the horizon and vanishing points** of the background (follow table edges, floor lines). Place
  objects so their edges run to the same points and their base sits on the same ground plane.
- **Eye level:** if the photo is shot from above, the cutout must be shot from above too. Don't fake the
  angle of a 3D object with a flat skew; choose a cutout shot at the right angle.
- **Flat things (screens, posters, labels, text on a wall):** a four-corner warp. Pillow:
  `img.transform(size, Image.PERSPECTIVE, coeffs, Image.BICUBIC)` with coefficients from the 4 target
  corners (recipe in web-implementation.md). CSS: `transform: perspective(1200px) rotateY(-18deg)
  rotateX(6deg)` on the element, `transform-origin` at the hinge edge.
- **Screens in photos:** never let an image model draw UI; warp a real screenshot into the screen
  corners, damp its brightness to match the room (white UI at ~65%), add a faint reflection and blur 0.5 px.
- Lens distortion: straighten verticals in architecture (keystone fix) before compositing.

## Shadows (adding them believably)
Three parts, each its own layer, all pointing away from the one light:
1. **Contact (occlusion) shadow:** where the object touches the ground. Dark (opacity 0.5-0.8), very
   tight (blur 2-6 px), the colour of the ground darkened, not black.
2. **Cast shadow:** the object's silhouette, flattened onto the ground and skewed away from the light,
   length set by the light's height (low sun = long). Softer and lighter as it gets further from the
   object (blur 8 -> 40 px, opacity 0.35 -> 0). Build it: take the alpha, fill with the shadow colour,
   scale Y to 15-40%, skew X toward the shadow side, blur, then fade with a gradient mask.
3. **Ambient shadow:** a very soft, wide darkening under and around the object (blur 40-80 px,
   opacity 0.1-0.2) that grounds it.
- Shadow colour = ground colour x 0.4-0.6 with a hint of the complementary of the light (warm light ->
  slightly cool shadows).
- CSS: stack them: `filter: drop-shadow(0 2px 2px rgb(20 16 12 / .45)) drop-shadow(0 18px 24px rgb(20 16 12 / .18))`;
  or a separate blurred, skewed pseudo-element for the cast shadow. UI cards: shadows with a y-offset that
  match the page's light, layered (2-3 shadows, small and large), never one grey `0 0 20px`.

## Lighting angles
- Decide: direction (clock position), height (low/medium/high), hardness (hard sun vs soft window),
  colour temperature. Write it down: "key light top-left, 40 degrees, soft, 5200K".
- **Make the subject agree:** dodge the faces turned to the light, burn the far side (soft round brush =
  radial gradient with soft-light). Add a rim light on the edge facing the light for separation from dark
  grounds (thin bright edge: dilate alpha 2 px, subtract alpha, blur 2 px, screen at 30-50%).
- **Light falloff:** brightness drops with distance: a big soft radial gradient from the light side
  (soft-light or overlay, 10-25%).
- **Reflected light:** a coloured floor tints the bottom of the object slightly (color blend, 5-10%).
- **Hero studio look:** one key light, a dark-to-light gradient ground, a single real shadow. That is the
  "cast one studio light" premium move.

## Real depth
- **Atmospheric perspective:** distant layers get lighter, cooler, lower contrast, slightly blurred.
- **Depth of field:** blur grows with distance from the focus plane; use a depth gradient, not one blur
  for the whole background (Gaussian 2-12 px by plane, or lens blur for photographic bokeh).
- **Overlap** tells depth faster than anything: let the subject cross in front of type, borders and
  section edges.
- **Scale and position:** lower and larger = closer.
- **Parallax in the browser:** move planes at different speeds on pointer or scroll (subtle: 2-8 px),
  with `prefers-reduced-motion` respected.

## Text overlapping (breaking the Z-axis)
- **Subject in front of the headline:** headline layer, then the subject cutout above it, so parts of the
  letters disappear behind the subject. Keep the word readable: the subject should cover no more than
  about 25-30% of the letters, and never the first letter.
- **Weave:** the subject is in front of some letters and behind others: duplicate the cutout, mask the
  duplicate to the parts that should be in front.
- **Shadows onto type:** the subject's cast shadow falls across the letters (multiply layer above type).
- **Type in the scene:** warp to the surface's perspective, take the surface texture through it
  (multiply or overlay), match the light (gradient across the word).

## Borders, frames and edges
- Prefer edges made from the subject: a photo's own edge, a torn-paper or cut-cloth edge, a frame drawn by
  the product's shape, instead of a generic 1px stroke.
- Inner borders on photos: a 1px light line at 10-20% inside the edge (`box-shadow: inset 0 0 0 1px rgb(255 255 255 / .12)`) makes
  images sit on dark grounds; on light grounds use a 1px dark line at 6-8%.
- Rounded image corners: nested radius = outer radius - padding. Keep one radius scale.
- Passe-partout (mat) for gallery feel: generous even margin, slightly larger at the bottom.

## Patterns and textures
- Seamless tiles: make the pattern tileable (offset by half in both directions, heal the seams, offset
  back) and check at 3x3.
- Use texture at low strength through overlay/soft-light/multiply, sized so it reads as material
  (paper fibre, concrete), not as a print. Scale texture with the element, never stretch.
- CSS: `background-image: url(tile.webp); background-size: 240px; background-blend-mode: multiply`.
- Procedural: SVG `feTurbulence` for paper, noise, clouds (recipe in web-implementation.md).
