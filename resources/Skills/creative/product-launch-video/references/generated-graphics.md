# Generated PNG props (only when the user allows AI images)

Script: `tools/gen_images.py` in the video project (OPENAI_API_KEY in ~/.tensile/.env, parallel, skips existing files).

- **Check the available models first.** `GET /v1/models` and filter for `image`.
  - `gpt-image-1` may not exist on the key.
  - `gpt-image-2` rejects `background: "transparent"`.
  - `gpt-image-1.5` accepts `background: "transparent"` together with `output_format: "png"` and `quality: "high"` at size 1024x1024.
  - `IMG_MODEL=gpt-image-1.5 python3 tools/gen_images.py`.
- **Prompt with one shared style suffix** so the set matches:
  - a single isolated 3D object, matte-glossy clay, soft studio key light
  - no ground shadow, no text, letters or logos, generous padding
  - fully transparent background
  - the site's exact hex palette
- **Pick props from the product's own story**, one per feature beat. Examples: a magnifying glass (search), a star (ranking), a needle in a haystack (the site's metaphor), a padlock with a check shape (permissions), a plug and socket (MCP), a bin of crumpled paper (spam), a stopwatch (rate limit).
- **Verify the alpha with PIL** (transparent fraction and bbox) and run a vision child on a sheet with alternating light and dark tiles to check for halos and stray text. `vision_analyze` may not see local images, so pass the sheet via `delegate_task images`.
- **Strip baked-in shadows before compositing.** gpt-image-1.5 often bakes a soft (and partly opaque) dark contact shadow under the object. It shows as a grey smudge on light pages. A plain alpha threshold misses it. For light-coloured objects, build the object mask from `alpha>=150 & luminance>=75`, then `binary_closing` + `binary_fill_holes` (scipy.ndimage), keep components over 2000 px, dilate 2 px, and zero the alpha outside. Skip this for dark objects (a charcoal bin or socket), because the luminance test would eat the object. Keep the raw files in `gfx/raw/`.
- **Split two-part props to animate them.** If a prop has a fully clear column (e.g. plug | socket), save two full-canvas copies with the other half's alpha zeroed. Stack them in one wrapper and translate them apart and together with a back-out ease, so they snap shut on the VO word.
- **Use them in the scene as floating objects.** `floaty()` gives a spring entrance, then a continuous bob and rotation. Add a drop-shadow filter and match its colour to the page (warm on light pages, black on dark ones).
