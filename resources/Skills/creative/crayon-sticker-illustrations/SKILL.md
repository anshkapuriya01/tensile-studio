---
name: crayon-sticker-illustrations
description: "Use when making sticker art as transparent PNGs."
version: 1.0.0
author: Tensile
platforms: [macos, linux]
metadata:
  tensile:
    tags: [stickers, illustration, png, transparency, crayon, festival, diwali]
    related_skills: [brandkit, subject-safe-photo-compositing]
---

# Crayon sticker illustrations (transparent PNG)

For festival stickers, chat packs, or print cut-outs the client wants a hand-drawn look with
**no background** and a die-cut edge. Image models cannot output alpha, so generate on flat
paper-white and cut it out yourself.

## Procedure

1. **Generate on pure white, never on a scene.** Prompt for "a single hand-drawn sticker
   illustration on a completely flat pure white background (#FFFFFF), nothing else in the
   frame" plus "generous margin around the figures so the whole shape can be cut out".
   A background of any tone makes the cut-out halo.
2. **Name the medium loosely, not literally.** "Drawn in soft crayon and coloured-pencil
   texture, visible grainy strokes, pastel palette of …, gentle warm-brown outlines instead
   of black, simple folk-modern sticker art". Asking for "crayon sketch" alone gives scribbles;
   the client wants the charm of crayon with a clean sticker silhouette.
3. **One scene per image, no text.** Two people exchanging sweets, two people hugging, a son
   touching his parents' feet: describe pose, hands, clothing and expression explicitly.
   `gpt-image` still invents lettering if you give it a theme instead of a scene.
4. **Verify before cutting** with vision: correct action, hands/faces believable, background
   pure white, no lettering. Regenerate rather than cut a broken scene.
5. **Cut it out** with `scripts/stickerize.py`: flood the paper-white from the border only,
   keep enclosed whites (a white kurta, plate highlights), add a white die-cut ring, then
   paint sealed slits white so no dark line shows between limbs.
6. **Check the alpha numerically**, not by eye: transparent share (30–45% is normal), zero
   enclosed holes, zero magenta pixels. Then eyeball it composited on a dark card, which is
   where halos and chopped fingers show up.

## Pitfalls

- A global "remove white" threshold eats white clothing and plate rims. Flood from the borders
  only, so interior whites survive.
- The die-cut ring (MaxFilter growth) can bridge a narrow gap between legs or arms and leave an
  enclosed transparent slit. Fill enclosed transparent regions under ~3000 px with white.
- `ImageDraw.floodfill` is C-fast and good enough at 1024 px; a pure-Python BFS on a full frame
  is slow, keep it for the small hole check.
- Trim to the alpha bounding box plus a small transparent margin so every sticker arrives framed
  the same way.
- Deliver PNG, not JPG: JPEG has no alpha and flattens the whole point.

## Files

- `scripts/stickerize.py` — white-to-alpha sticker cut-out with die-cut edge and hole fill.
