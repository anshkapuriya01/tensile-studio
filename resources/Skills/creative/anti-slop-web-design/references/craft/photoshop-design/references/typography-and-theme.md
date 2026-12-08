# Typography and theme

## Choosing typefaces
- **Start from the subject, not the trend.** What would this business print on its sign, menu, invoice,
  packaging? A brass-parts maker reads engineered (a grotesk with tight apertures); a bakery reads warm
  (a humanist sans or a soft serif). Write one sentence on why the face fits before using it.
- **One family is usually enough.** Get hierarchy from size, weight and spacing. Add a second face only
  with a job: display vs text, or a mono for real data. Never three.
- **Faces by role:**
  - Display / monumental: a bold grotesk or neo-grotesk with real 700-900 weights and tight default
    spacing (e.g. Neue Haas Grotesk, Söhne, Inter Display (as a choice, not a default), Satoshi, General
    Sans, Cabinet Grotesk, Clash Display, PP Neue Montreal, Aeonik, Manrope ExtraBold).
  - Text: a face built for 14-18 px with open apertures and a large x-height (Inter, Source Sans 3,
    IBM Plex Sans, Public Sans, Geist (only for dev tools), Atkinson Hyperlegible for accessibility).
  - Serif, only when the subject is editorial or heritage: a text serif with optical sizes
    (Newsreader, Source Serif 4, Fraunces at low softness). Banned by house rule: Instrument Serif,
    and the serif-italic accent word in a sans headline.
  - Mono: only for code, numbers in tables, technical labels the product really shows.
- **Check the family has:** the weights you need, real italics, tabular figures (`font-variant-numeric:
  tabular-nums`), the languages you need, and a licence for the web.

## Setting type
- **Scale:** 5-6 sizes from a ratio (1.2 for dense UI, 1.25-1.333 for marketing). Fluid with
  `clamp()`: `font-size: clamp(2.5rem, 1.2rem + 5.5vw, 7rem)`. Monumental heroes can go edge to edge:
  size the word so it fills the container (measure its width at 100px, then
  `font-size: calc((100vw - 2 * var(--pad)) / <width-in-em>)`).
- **Leading:** body 1.45-1.6; headings 0.9-1.1 (tighter as size grows); all caps +0.06em tracking.
- **Tracking:** large display -0.02 to -0.04em; body 0; small caps/labels +0.04 to +0.1em. Never
  negative tracking on body text.
- **Measure:** 55-75 characters for body (`max-width: 65ch`).
- **Weight contrast:** body 400, headings 700-900. 600 as the heaviest weight is a tell.
- **Rag and widows:** `text-wrap: pretty` for body, `text-wrap: balance` only for 2-3 line headings.
  Non-breaking space between the last two words of a headline if one word would hang alone.
- **Optical details:** hang punctuation in big quotes (negative indent), true apostrophes and quotes in
  copy, `font-optical-sizing: auto` on variable fonts, kerning on (`font-kerning: normal`).
- **Loading:** self-host WOFF2, subset, `font-display: swap`, preload the one display weight above the
  fold, `size-adjust` fallbacks so text doesn't jump.

## Theme
- **Palette from the subject:** sample 4-6 colours from the real product photos or materials (a colour
  picker on the photo, or Pillow `quantize(6)`), then adjust. Name them by role: ground, ink, muted ink,
  surface, accent, signal.
- **Proportion 60/30/10:** ground / supporting / accent. The accent is for the one action and focus.
- **Ground:** pure white or a near-neutral tinted toward the subject's light (cool daylight, warm tungsten).
  Cream (#F4F1EA family) is banned by house rule. Dark themes: off-black with the same temperature
  (#0E0F11 cool, #12100E warm), never #000; elevation by lightness, not shadow.
- **Work in OKLCH** for even steps: `oklch(62% 0.14 250)`; build ramps by stepping lightness, keeping
  chroma lower at the extremes.
- **Contrast:** 4.5:1 body, 3:1 large text and UI parts. Test text on images at the worst spot under it.

## Text on images
In order of preference:
1. **Compose for it:** choose or crop an image with calm space where the text goes (sky, wall, shadow).
2. **Local scrim:** a soft radial or linear darkening only behind the text, not over the whole photo
   (`radial-gradient(ellipse at 30% 60%, rgb(0 0 0 / .45), transparent 60%)`).
3. **Blend the ink into the photo:** take the ink colour from the image's darkest tone and set
   `mix-blend-mode: multiply` (light photos) or `screen` / `soft-light` (dark photos) so the type looks
   printed in the scene, then check contrast.
4. **Knock-out type:** text as a window into the image (`background-clip: text` with the photo).
5. **Behind the subject:** cutout of the subject on top of the headline (references/compositing.md, "Text
   overlapping").
Avoid: text shadows as a fix, full-image black overlays, frosted boxes behind every line.
