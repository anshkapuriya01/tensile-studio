---
name: subject-safe-photo-compositing
description: "Use when framing a client photo without altering them."
version: 1.0.0
author: Tensile
license: MIT
platforms: [macos, linux]
metadata:
  tensile:
    tags: [photo, compositing, retouching, poster, preserve-subject, pil, image-generation, client]
    related_skills: [crayon-sticker-illustrations, anti-slop-web-design]
---

# Subject-safe photo compositing

A client sends a real photograph (a baby, a portrait, a product, an event) and wants a new
background, festive props, or a headline around it, with the subject itself untouched: "do not
change the face, the clothes, the pose". The deliverable is their original pixels, framed by
art you built around them.

## When to Use

- A client sends a photo and asks for a new background, festive props, a headline or a
  "professional studio" frame around it.
- The brief carries a preservation clause: do not change the face, clothes, pose, product or
  packaging.
- A deliverable would have to contain a real person who must stay recognisable. Route that here
  instead of prompting an image model to "keep them the same".

**The rule: never ask an image model to keep a person the same.** Diffusion edits redraw faces,
hands and fabric folds even when the prompt forbids it, and the client sees it instantly. The
subject must come from the original file, pixel for pixel. Use the image model only for isolated
props generated on black, which you then blend in yourself.

## Procedure

### 1. Map the frame before touching a pixel
Ask a vision call for **geometry only**: where the subject's top and bottom sit as percentages,
whether the background reaches all four edges, and where existing lettering or props are.
Phrase it "do not describe the appearance, only the geometry" — questions about how a person
looks get refused, geometry questions get answered.
This tells you which band is safe to rebuild and where the subject box begins.

### 2. Rebuild the background band from the photo's own texture
Clone, do not invent: a generated background never matches the real cloth.
- Pick a clean strip of the actual background (lowest standard deviation, in the brightness
  band that matches the cloth, not the darkest pixel in the frame).
- Mirror-tile the strip to fill the target band, rolling each tile horizontally by a random
  offset so no vertical seam repeats, match the band's mean to the strip's mean, add light
  gaussian noise (~2), and blur ~1.5px.
- Paste it with a bottom feather of roughly 30 percent of the band height so the join
  disappears into the real cloth.

### 3. Generate props as plates on pure black, then screen-blend
Prompt the image model for the prop alone: "photorealistic studio photograph of …, background
uniformly pure black (#000000), no grey, no floor line, no visible surface, no text, no people".
Composite with a screen blend (`out = 255 - (255-a)*(255-b)/255`): the black contributes nothing,
so the props land on dark cloth with no mask, no halo and no rectangle edge.
Verify the plate really is black by sampling its corners; a grey plate leaves a visible block.

### 4. Set the headline with PIL, not with the model
Text inside a photo edit is where fidelity dies. Render it yourself:
- One shared baseline and `anchor="ls"` for every part of the line, so a numeral and a word of
  different sizes sit correctly.
- Fill a vertical gradient through a glyph mask (`ImageDraw.text` into an `L` mask, then
  `canvas.paste(gradient, pos, mask)`), and put a blurred dark copy behind it for separation.
- Separate parts with explicit kerning (`gap = 0.18 * size`) instead of a single string.

### 5. Restore the subject after all grading
Contrast, saturation and vignette applied to the whole frame change her pixels. Grade the
background layers first, then paste the **original crop** back over the subject box through a
feathered rectangular mask. Nothing else in the pipeline may write inside that box.

### 6. Prove it, then deliver
- Compare the finished file against the original inside the subject box: mean absolute
  difference must be **0.00**. Print that number and quote it to the client; it is the claim
  they care about.
- Check the parts vision can still see: crop the top band, the bottom band and the text line
  separately and ask about those crops, not the whole poster.
- Deliver full-resolution JPEG (quality 96, subsampling 0) and keep the build script.

## Pitfalls

- **A prop scaled to a width ratio can swallow the subject.** Size props by *target height*
  (e.g. 19 percent of frame height for a bottom border), tile them along the edge, and keep them
  outside the restore box. Computing scale from width and anchoring from the bottom puts a huge
  row across the middle of the picture.
- **Screen blend only works on true black.** Any grey floor, shadow gradient or paper in the
  generated plate survives as a rectangle.
- **`Image.alpha_composite` needs both images RGBA.** numpy compositing returns RGB, and the next
  `alpha_composite` then raises "image has wrong mode"; convert at the top of the text function.
- **A thin serif numeral reads as a letter.** A Didot/Baskerville "1" at body size is read back
  as "i". Set numerals in a bolder face (Bodoni 72 Bold) at ~1.3x the word size and give them
  their own gap.
- **Vision refuses images of children and faces**, and often refuses a whole poster that contains
  one. Do not treat that as a broken card: verify numerically, and crop out the subject before
  asking. A neutral read-back question ("what number and what word appear") is answered where
  "describe this person" is refused.
- **Never let the model add people to fill a background.** If a family or crowd is wanted, ask for
  it far back and out of focus, and expect to justify it to a client who checks faces.

## Files

- `templates/frame_build.py` — working builder: cloth-band clone, black-plate screen blend,
  gradient headline on a shared baseline, subject restore, pixel-diff verification. Copy it and
  change the constants plus the headline parts.
