# Colour and tone

Work in this order: white balance, exposure, contrast, highlights, shadows, whites, blacks, presence
(texture, clarity, vibrance, saturation), then the look (grade). Check with a histogram:
`Image.histogram()` or ffmpeg `-vf histogram`.

## The sliders, what they do, when to move them
| Control | Changes | Move it when | Typical range |
| --- | --- | --- | --- |
| Exposure | everything, weighted to midtones | the image is simply too dark or bright | plus or minus 0.3-1 stop |
| Contrast | spreads tones from the midpoint | flat or hazy image; lower it for a soft, airy look | plus or minus 5-25 |
| Highlights | only the bright tones | sky or white product is blown or too bright; recover detail | -20 to -80 |
| Shadows | only the dark tones | faces or detail lost in shadow; lift for an open look | +10 to +50 |
| Whites | the white point (top end) | brightest part isn't quite white; set until the brightest detail just clips | plus or minus 5-30 |
| Blacks | the black point (bottom end) | blacks look grey and washed; set until the darkest detail just clips | -5 to -30 |
| Texture | fine detail | surface detail (fabric, wood); negative to soften | plus or minus 10-30 |
| Clarity | midtone local contrast | punch on objects, architecture; never on faces | plus or minus 5-25 |
| Dehaze | haze and depth | hazy landscape, or add haze for atmosphere (negative) | plus or minus 5-30 |
| Vibrance | saturation of muted colours, protects skin | gentle colour lift | +5 to +30 |
| Saturation | all colours equally | rarely; usually lower it slightly for a refined look | -20 to +10 |
| Temperature | blue to amber | wrong colour cast; or to set mood | by eye on a neutral |
| Tint | green to magenta | fluorescent/green cast, or magenta skin | small moves |

## White balance
- Find something that should be neutral (white paper, grey concrete, a white product label) and make it
  neutral: equal R, G, B. Code: sample the neutral patch mean (r, g, b), scale channels by
  `g/r, 1, g/b`.
- Grey-world auto fix (good start, not final): scale each channel so its mean matches the overall mean.
- Mood after correction: warmer (+200-600 K) for comfort, food, interiors at dusk; cooler for tech,
  clinical, winter, night. Shadows slightly cooler than highlights looks natural (split toning).
- **Every photo on the same page gets the same white balance.** Compare the neutrals across images.

## Exposure, contrast and the tone curve
- The tone curve is the master control: points at shadows, midtones, highlights.
  - S-curve: more contrast (shadows down, highlights up).
  - Lifted black point (curve starts above 0): matte/film look; keep it subtle (5-12 out of 255).
  - Lowered white point: softer, vintage; rarely for UI.
- Pillow: `img.point(lut)` with a 256-entry LUT from a curve; ffmpeg `curves=master='0/0.04 0.25/0.2 0.75/0.82 1/1'`.
  CSS: SVG `feComponentTransfer` with `type="table"` (recipe in web-implementation.md).
- Keep detail at both ends: highlights under 250 on important areas, blacks above 3 except true black.

## Saturation and colour
- **HSL / targeted colour:** adjust one hue range (e.g. lower the saturation of a distracting red sign,
  shift greens toward olive for a cohesive look, warm the skin oranges slightly).
- **Colour harmony with the UI:** pull image colours toward the theme: tint shadows toward the ink colour,
  highlights toward the ground colour, at 5-15% (split toning / colour grading wheels).
- **Unify a set:** same grade on all images: same black point, same temperature, similar saturation.
  Easiest: one LUT or one CSS filter on every image of the set.
- Over-saturation is the commonest tell; when in doubt, lower saturation 5-10% and raise vibrance.

## Ambiance and mood (grading)
| Mood | Recipe |
| --- | --- |
| Warm, homely, evening | temperature +, highlights warm, shadows slightly teal, gentle S-curve, soft vignette 15% |
| Clean, clinical, tech | neutral to slightly cool, bright whites, low saturation, crisp contrast, no vignette |
| Premium, luxury | deep but not crushed blacks, lowered saturation, warm highlights, strong subject light, dark falloff |
| Airy, fresh | exposure +, shadows lifted, contrast lower, highlights slightly cool, saturation low, vibrance + |
| Cinematic | teal-orange split (shadows teal, skin/highlights orange) at low strength, lifted blacks, 2.39 crop only if it serves |
| Industrial, honest | slightly cool, clarity +, texture +, desaturated except the product's material colour |
- **Ambient light:** a soft colour wash from the light source direction (gradient in soft-light or
  color mode, 5-15%) ties composited parts into one scene.
- **Vignette:** follow the light (darker away from it), 10-25%, never a visible oval.
- **Grain:** last step, even across all images on the page.

## Burn and dodge for tone (global vs local)
- Global sliders set the base; dodge and burn finish locally (references/retouching.md).
- "Burn" also names the colour-burn blend mode: it darkens and saturates; use only in small areas
  (deep shadows under a product) at low opacity.

## Checks before export
- Neutral things are neutral; skin is not orange or grey.
- No clipped areas that matter (highlights 255 in the product, blacks 0 in hair detail).
- Banding in skies or gradients: add 1-2% noise before export, export 8-bit with dithering, or use AVIF 10-bit.
- The set looks like one shoot when placed side by side.
