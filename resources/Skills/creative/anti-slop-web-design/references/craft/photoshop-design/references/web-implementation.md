# Web implementation: CSS, SVG filters, imgfx.py, ffmpeg, export

Two ways to apply every edit. **In the page** (CSS/SVG): non-destructive, can respond to hover and theme,
costs rendering time. **On the file** (imgfx.py / ffmpeg): free at runtime, best for heavy edits
(denoise, shadows, warps, grades). Bake heavy edits into the file; keep light, interactive ones in CSS.

## imgfx.py (bundled with this skill, needs only Pillow)
Path: `scripts/imgfx.py` next to this skill's SKILL.md. Every command writes a new file.
```bash
FX=<skill folder>/scripts/imgfx.py
python3 $FX wb photo.jpg photo.wb.jpg                       # grey-world white balance
python3 $FX wb photo.jpg out.jpg --neutral 820,410,60,40     # balance on a patch that should be neutral (x,y,w,h)
python3 $FX tone photo.jpg out.jpg --exposure 0.3 --contrast 12 --highlights -40 --shadows 30 --blacks -10 --saturation -8 --temperature 6
python3 $FX curve photo.jpg out.jpg "0,12 64,52 192,210 255,250"    # matte S-curve (input,output points)
python3 $FX denoise photo.jpg out.jpg --color 3 --luma 1      # strong colour-noise, gentle luminance
python3 $FX sharpen out.jpg out2.jpg --radius 1 --amount 80   # luminosity only, sharpen last
python3 $FX grain out2.jpg out3.jpg --amount 4                # fine monochrome grain to match composites
python3 $FX vignette in.jpg out.jpg --strength 0.18 --light 0.3,0.3   # darker away from the light (x,y as 0..1)
python3 $FX dodgeburn in.jpg out.jpg --light 0.4,0.4 --strength 0.2   # light painting toward a point
python3 $FX harden cutout.png cutout.clean.png              # remove halo, pull edge in 1px, defringe
python3 $FX shadow cutout.png grounded.png --light 315 --height 35    # contact + cast + ambient shadow
python3 $FX warp screenshot.png placed.png 800 600 120,80 620,140 600,520 100,470   # 4 corners TL TR BR BL
python3 $FX blend photo.jpg texture.png out.jpg --mode soft-light --opacity 0.5
python3 $FX palette photo.jpg --n 6                         # theme colours sampled from the photo
```
`--light` for `shadow` is the direction the light comes from, clockwise from the top (315 = top-left);
`--height` 5 gives a long low-sun shadow, 85 an overhead one. Composite the result onto the page ground.

## ffmpeg (stills and video, one pass)
```bash
ffmpeg -i in.jpg -vf "colortemperature=temperature=5600,eq=contrast=1.08:brightness=0.02:saturation=0.92,\
curves=master='0/0.04 0.5/0.52 1/0.98',hqdn3d=3:2:4:3,unsharp=5:5:0.6,vignette=PI/6,noise=alls=5:allf=u" out.jpg
```
- Denoise stronger: `nlmeans=s=2` (slow, best quality). Grain on video: `noise=alls=6:allf=t+u`.
- Same grade on every image and video of a site: put the filter chain in one script and run it on all.

## CSS equivalents
```css
/* Grade a whole set the same way */
.photo { filter: contrast(1.06) saturate(.92) brightness(1.02) sepia(.06); }

/* Layer stack for a hero with the Z-axis break */
.hero { position: relative; isolation: isolate; }
.hero > * { position: absolute; inset: 0; }
.hero .bg { z-index: 0; } .hero .title { z-index: 1; } .hero .shadow { z-index: 2; } .hero .subject { z-index: 3; }

/* Ink that looks printed into the photo */
.title { color: #2a2118; mix-blend-mode: multiply; }

/* Real, layered shadow following a top-left light */
.subject { filter: drop-shadow(2px 3px 2px rgb(28 22 16 / .45)) drop-shadow(18px 26px 30px rgb(28 22 16 / .18)); }

/* Fade an image into the ground */
.fade { mask-image: linear-gradient(to bottom, #000 65%, transparent); }

/* Local scrim only where text sits */
.scrim { background: radial-gradient(ellipse 60% 50% at 25% 65%, rgb(10 10 12 / .5), transparent 70%); }

/* Knock-out type showing the photo */
.knockout { background: url(texture.avif) center / cover; -webkit-background-clip: text; background-clip: text; color: transparent; }

/* Perspective on a flat element (screen, card) */
.tilt { transform: perspective(1200px) rotateY(-16deg) rotateX(5deg); transform-origin: left center; }

/* One glass control dock (CSS only, never WebGL) */
.dock { backdrop-filter: blur(18px) saturate(150%); background: rgb(255 255 255 / .14);
        box-shadow: inset 0 1px 0 rgb(255 255 255 / .35), 0 10px 30px rgb(0 0 0 / .18); }

/* Inner hairline that seats a photo on a dark ground */
.frame { box-shadow: inset 0 0 0 1px rgb(255 255 255 / .1); }
```

## SVG filters (in the page)
```html
<!-- Fine grain overlay, procedural, no image file -->
<style>
.grain { position: relative; }
.grain::after { content: ""; position: absolute; inset: 0; pointer-events: none; opacity: .09; mix-blend-mode: overlay;
  background-image: url("data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' width='220' height='220'%3E%3Cfilter id='n'%3E%3CfeTurbulence type='fractalNoise' baseFrequency='.85' numOctaves='2' stitchTiles='stitch'/%3E%3CfeColorMatrix type='saturate' values='0'/%3E%3C/filter%3E%3Crect width='100%25' height='100%25' filter='url(%23n)'/%3E%3C/svg%3E"); }
</style>

<!-- Tone curve on any element: filter: url(#matte) -->
<svg width="0" height="0" aria-hidden="true" style="position:absolute">
  <filter id="matte" color-interpolation-filters="sRGB">
    <feComponentTransfer>
      <feFuncR type="table" tableValues="0.05 0.22 0.52 0.82 0.98"/>
      <feFuncG type="table" tableValues="0.05 0.22 0.52 0.82 0.98"/>
      <feFuncB type="table" tableValues="0.06 0.24 0.53 0.81 0.96"/>
    </feComponentTransfer>
  </filter>
  <!-- Duotone tied to the theme: dark -> ink, light -> ground -->
  <filter id="duotone" color-interpolation-filters="sRGB">
    <feColorMatrix type="saturate" values="0"/>
    <feComponentTransfer>
      <feFuncR type="table" tableValues="0.10 0.95"/><feFuncG type="table" tableValues="0.09 0.93"/><feFuncB type="table" tableValues="0.08 0.90"/>
    </feComponentTransfer>
  </filter>
  <!-- Paper / material texture displacement for type -->
  <filter id="printed"><feTurbulence type="fractalNoise" baseFrequency=".8" result="t"/>
    <feDisplacementMap in="SourceGraphic" in2="t" scale="1.5"/></filter>
</svg>
```

## Export
| Asset | Format | Notes |
| --- | --- | --- |
| Photos | AVIF (q 55-65) + WebP (q 75-82) + JPEG fallback | `avifenc -q 60 in.jpg out.avif`, `cwebp -q 80 in.jpg -o out.webp` |
| Cutouts | WebP or AVIF with alpha; PNG only if needed | trim transparent margins first |
| UI graphics, logos | SVG | never a raster logo when vector exists |
| Video | H.264 MP4 + AV1/VP9; muted, `playsinline` | poster image from a bright frame |
- Sizes: 1x and 2x of the rendered width per breakpoint (`srcset` + `sizes`); hero max ~2400 px wide.
- Always `width` and `height` (or `aspect-ratio`) to stop layout shift; `loading="lazy"` below the fold,
  `fetchpriority="high"` on the hero image.
- Strip metadata: `cwebp` drops it by default (`-metadata none`); `avifenc` needs `--ignore-exif --ignore-xmp`; Pillow drops EXIF on re-save unless you pass `exif=`. Keep sRGB.
- `user-select: none; -webkit-user-drag: none` on decorative images and cutouts.

## Review checklist (do it every time)
- One light direction across shadows, highlights, gradients and glass edges.
- Every cutout: no halo, no fringe, matched grain and colour, a contact shadow, correct scale.
- All photos share white balance and black point; side by side they look like one shoot.
- Text on images passes 4.5:1 at the worst spot; overlapping type stays readable.
- Viewed at 100% and at 390 px wide; no banding, no over-sharpening, no plastic skin.
- Edits invisible: if someone can point at the effect, reduce it.
