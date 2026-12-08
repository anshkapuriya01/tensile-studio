# Retouching: removal, enhancement, noise, focus, blur, dodge and burn, cloning

## Object removal
- **Decide what goes:** anything that pulls the eye from the subject (cables, signs, stray people,
  bins, logos you can't use, dust, sensor spots).
- **Methods by size:**
  - Small spots: healing (copy texture from nearby, blend the tone). Pillow/numpy: replace the spot with a
    blurred patch from an adjacent area, feather 4-8 px.
  - Medium objects on simple ground: content-aware fill = inpainting. OpenCV
    `cv2.inpaint(img, mask, 5, cv2.INPAINT_TELEA)` (run with `uv run --with opencv-python-headless`).
    Good for skies, walls, floors; poor for structured detail.
  - Large or structured areas (brick, tiles, fabric): pattern cloning (below) or a generative fill from an
    image model that is told to keep everything else unchanged; then check the seam at 200%.
- **Always:** paint the mask a little larger than the object, include its shadow and reflection, then
  rebuild texture and grain on the filled area so it isn't smoother than the rest.

## Pattern cloning (clone stamp done properly)
- Sample from an area with the same light, perspective and scale as the target.
- Change the source point often; repeated patches are the giveaway.
- For repeating surfaces (tiles, planks, windows), follow the pattern grid: copy a whole tile or plank and
  place it on the grid, then vary its tone slightly (plus or minus 2-4% brightness).
- Under perspective, warp the patch to the target plane before blending.
- Blend the patch: feathered mask 6-20 px, then match noise.

## Enhancing an image
Order matters; do it in this sequence:
1. Crop and straighten.
2. White balance, then exposure (references/color-and-tone.md).
3. Highlights/shadows recovery, whites/blacks.
4. Noise reduction (before sharpening, never after).
5. Local work: dodge/burn, clarity on the subject only.
6. Sharpen last, for the output size.
- **Upscaling:** an AI upscaler (Real-ESRGAN, `uvx` packages, or the image model's own edit) for 2-4x;
  Lanczos (`Image.LANCZOS`) for small changes. Never upscale past what the image holds and then sharpen
  hard: halos and plastic skin.
- **Sharpening:** unsharp mask on luminosity only. Web output: radius 0.5-1 px, amount 50-120%,
  threshold 2-4 (Pillow `ImageFilter.UnsharpMask(radius=1, percent=80, threshold=3)`). Sharpen the subject
  more than the background.
- **Clarity / local contrast:** a large-radius unsharp mask (radius 30-60 px, amount 15-30%) on the
  midtones; makes texture pop. Skip on faces.
- **Dehaze:** raise local contrast and lower blacks slightly in hazy areas only.

## Removing grain and noise
- **Two kinds:** luminance noise (speckle) and colour noise (red/green blotches, worst in shadows).
- Remove colour noise strongly (blur the colour channels only: convert to YCbCr/LAB, blur Cb/Cr 2-4 px,
  keep Y); remove luminance noise gently (edge-preserving: bilateral or non-local means;
  ffmpeg `hqdn3d=4:3:6:4.5` or `nlmeans=s=3`; OpenCV `fastNlMeansDenoisingColored(img, None, 5, 5, 7, 21)`).
- Protect edges and fine detail: denoise through a mask that excludes high-detail areas.
- **Then add a fine, even grain back** (references/web-implementation.md) so smooth areas don't look
  waxy and composited parts match. Removing grain completely is a tell; dithered/halftone photos are a
  banned look, fine film grain at low strength is not.
- JPEG blocks: deblock (ffmpeg `deblock` or a light 1 px blur in flat areas only) before upscaling.

## Focusing on the subject
- **Crop:** the subject fills its role (rule of thirds or centred with intent); cut distractions at the
  edges; leave room on the side the subject faces or moves toward.
- **Light:** subject brightest (dodge), surroundings 10-20% darker (burn, or a soft vignette at 10-25%
  that follows the scene's light, not a perfect oval).
- **Sharpness:** subject sharp, background softer (depth blur).
- **Colour:** subject the most saturated; drop saturation of distracting colours in the background
  (hue-targeted desaturation).
- **Contrast:** most local contrast on the subject.

## Working with blurs
| Blur | Look | Use |
| --- | --- | --- |
| Gaussian | smooth, even | soft backgrounds behind UI, shadows, masks |
| Lens blur (bokeh) | disc highlights, crisp edges of blur | photographic depth of field; looks real |
| Depth / tilt-shift | blur grows away from a focus band | miniature effect, product on a table, focus on a band |
| Motion | streaks in one direction | speed, a moving part, a swipe; match direction to the motion |
| Radial / spin | zoom or rotation | a wheel, a fan, energy toward a centre (sparingly) |
| Background (frosted) | blur behind a panel | `backdrop-filter: blur(16px) saturate(140%)` for one glass control dock |
- Blur the background *plate*, not the cutout; blur by depth (more for farther).
- Add grain back after blurring: blurred areas without grain look fake.
- Bokeh needs highlights: lift bright points before a lens blur so they bloom into discs.
- In the browser blur is expensive: blur the image file once, don't animate `filter: blur()` on big
  elements; `backdrop-filter` on one small element only.

## Dodge and burn (light painting)
- Two soft-light layers filled with 50% grey (or transparent layers with white/black at 5-15% opacity):
  white lightens (dodge), black darkens (burn).
- **Dodge:** the side of the subject facing the light, eyes, the product's edges and highlights, the
  path you want the eye to follow.
- **Burn:** the far side, corners, distracting bright spots, the ground around the subject, edges of the
  frame.
- Big soft brushes, low opacity, build up. Small dodge and burn on texture (micro contrast) for product
  surfaces.
- In code: radial gradients composited with soft-light (Pillow `ImageChops.soft_light`, CSS
  `mix-blend-mode: soft-light` on an absolutely placed gradient layer).

## Skin and people (when relevant)
- Keep texture: remove blemishes with healing, even tone with low-opacity dodge/burn; never blur skin.
- Eyes: tiny dodge on the iris and catchlight, no whitening of the sclera beyond natural.
- Never change a client's face or body shape.
