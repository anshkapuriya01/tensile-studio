---
name: Photoshop design
description: Use whenever you design or build a UI, page or visual. How to edit, composite and light images and type so the result looks premium and natural, with each Photoshop technique done in CSS, SVG, Pillow or ffmpeg.
tags: [frontend, design]
category: frontend
priority: high
always: false
version: 1
---
# Photoshop design

A premium interface looks *photographed and typeset*, not assembled. The difference is image craft:
one light source, believable shadows and depth, colour that agrees across every picture, type that sits
inside the scene. Use this skill on every UI. It works with "Kill the AI slop": that skill says what not
to do, this one says how to make the images and type that fill the space instead.

You don't have Photoshop. Every technique here has a code equivalent:
- **In the page:** CSS (`mix-blend-mode`, `filter`, `mask-image`, `clip-path`, `backdrop-filter`,
  `drop-shadow`, `perspective`) and SVG filters (`feTurbulence`, `feColorMatrix`, `feComponentTransfer`,
  `feDisplacementMap`, `feGaussianBlur`). Non-destructive: the original image stays untouched.
- **On the file:** Python + Pillow (installed almost everywhere), ffmpeg filters, `sips` (macOS),
  `cwebp`/`avifenc` for export. Optional: ImageMagick (`brew install imagemagick`), OpenCV
  (`uv run --with opencv-python-headless`), `uvx rembg` for background removal. Check with `which` first.
- Work non-destructively: keep the original, write edits to a new file (`hero.edit.jpg`), never overwrite.

## The ten rules
1. **One light.** Pick the light's direction and height once (e.g. top-left, 45 degrees) and make every
   shadow, highlight, gradient and glass edge agree with it.
2. **Shadows have physics.** Contact shadow (dark, tight, under the object) + cast shadow (soft, longer,
   away from the light). Tint shadows with the ground colour; never pure black, never an even grey halo.
   A cutout in CSS gets at least two, offset away from the light (here top-left):
   `filter: drop-shadow(2px 3px 2px rgb(28 22 16 / .5)) drop-shadow(18px 28px 28px rgb(28 22 16 / .2));`
   and, for a product standing on a surface, a separate blurred ellipse under its base (contact) plus
   `python3 scripts/imgfx.py shadow cutout.png out.png --light 315` when a cast shadow on the ground is needed.
3. **Depth in planes.** Background (softer, lower contrast, cooler), subject (sharpest, most contrast),
   foreground (optional, can blur). Text lives on one of these planes, on purpose.
4. **Colour agrees.** Every photo on the page shares one white balance, black point and grade.
   Match them before placing them side by side.
5. **Subject first.** The eye goes to the brightest, sharpest, most saturated spot. Make that the subject
   with light (dodge), focus and crop, not with arrows or glows.
6. **Texture is real.** Match grain and sharpness between composited parts; a clean cutout on a grainy
   photo reads as a sticker.
7. **Type is part of the picture.** Size, weight and blend it like an object in the scene: behind the
   subject, cut by it, or lit like the rest. See references/compositing.md.
8. **Edits disappear.** Stop when you can see the edit. Saturation, clarity, vignette and blur are the
   usual overdone ones.
9. **Edges decide realism.** Feather masks 1-3 px, keep hair and fur detail, no halos, no white fringe.
10. **Export for the web.** Right size per breakpoint, AVIF/WebP with JPEG fallback, transparent PNG only
    when transparency is needed, explicit `width`/`height`.

## Workflow for any image in a UI
1. **Purpose:** what this image must make the visitor feel or understand; where the text goes.
2. **Base fix:** straighten and fix perspective, white balance, exposure, then highlights/shadows,
   whites/blacks (references/color-and-tone.md).
3. **Clean:** remove distractions and noise, heal blemishes (references/retouching.md).
4. **Focus:** crop to the subject, dodge and burn, depth blur behind it.
5. **Composite:** cutouts, layers, blend modes, masks, shadows, light (references/compositing.md).
6. **Type:** choose and set it, then place it in the scene (references/typography-and-theme.md).
7. **Grade and finish:** one look across all images, matched grain, export (references/web-implementation.md).
8. **Check:** view at 100% and at phone size; look at edges, shadows, banding, text contrast (4.5:1).

## Read when
| Task | File |
| --- | --- |
| Choosing typefaces, scale, theme, colour palette, text over images | references/typography-and-theme.md |
| Layers, blend modes, masks, PNG cutouts, perspective, shadows, lighting, depth, text overlapping, borders, patterns | references/compositing.md |
| Object removal, enhancing, noise/grain removal, sharpening, focus, blur, dodge and burn, pattern cloning | references/retouching.md |
| Exposure, highlights, shadows, whites, blacks, contrast, white balance, saturation, vibrance, ambiance, grading | references/color-and-tone.md |
| Exact CSS, SVG filter, Pillow and ffmpeg recipes, export settings | references/web-implementation.md |
