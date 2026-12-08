#!/usr/bin/env python3
"""Cut a white-background illustration into a transparent die-cut sticker PNG.

    python3 stickerize.py OUTDIR img1.png img2.png ...

- Floods paper-white from the borders only, so enclosed whites (clothing, plates) survive.
- Drops dust specks under 40 px.
- Adds a white die-cut ring, then paints sealed slits white so no dark line shows through.
- Trims to the alpha bbox plus a transparent margin and prints alpha statistics.
"""
import sys
from collections import deque
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw, ImageFilter

SENTINEL = (255, 0, 255)
THRESH = 26     # how close to paper-white still counts as background
BORDER = 12     # white die-cut edge in px
PAD = 28        # transparent margin kept around the sticker


def _enclosed(mask):
    """True where mask is 1 but not connected to the image border."""
    h, w = mask.shape
    ext = np.zeros_like(mask, bool)
    q = deque()
    for x in range(w):
        for y in (0, h - 1):
            if mask[y, x] and not ext[y, x]:
                ext[y, x] = True
                q.append((y, x))
    for y in range(h):
        for x in (0, w - 1):
            if mask[y, x] and not ext[y, x]:
                ext[y, x] = True
                q.append((y, x))
    while q:
        cy, cx = q.popleft()
        for ny, nx in ((cy + 1, cx), (cy - 1, cx), (cy, cx + 1), (cy, cx - 1)):
            if 0 <= ny < h and 0 <= nx < w and mask[ny, nx] and not ext[ny, nx]:
                ext[ny, nx] = True
                q.append((ny, nx))
    return mask & ~ext


def cut(img):
    rgb = img.convert("RGB")
    w, h = rgb.size
    work = rgb.copy()
    seeds = [(0, 0), (w - 1, 0), (0, h - 1), (w - 1, h - 1),
             (w // 2, 0), (w // 2, h - 1), (0, h // 2), (w - 1, h // 2)]
    for s in seeds:
        if work.getpixel(s) != SENTINEL:
            ImageDraw.floodfill(work, s, SENTINEL, thresh=THRESH)

    a = np.asarray(work)
    bg = (a[:, :, 0] == 255) & (a[:, :, 1] == 0) & (a[:, :, 2] == 255)
    alpha = np.where(bg, 0, 255).astype(np.uint8)

    seen = np.zeros_like(alpha, bool)
    hh, ww = alpha.shape
    for y in range(0, hh, 2):
        for x in range(0, ww, 2):
            if alpha[y, x] and not seen[y, x]:
                q, cells = deque([(y, x)]), []
                seen[y, x] = True
                while q:
                    cy, cx = q.popleft()
                    cells.append((cy, cx))
                    for ny, nx in ((cy + 1, cx), (cy - 1, cx), (cy, cx + 1), (cy, cx - 1)):
                        if 0 <= ny < hh and 0 <= nx < ww and alpha[ny, nx] and not seen[ny, nx]:
                            seen[ny, nx] = True
                            q.append((ny, nx))
                if len(cells) < 40:
                    for cy, cx in cells:
                        alpha[cy, cx] = 0

    base = rgb.convert("RGBA")
    base.putalpha(Image.fromarray(alpha).filter(ImageFilter.GaussianBlur(0.6)))

    solid = Image.fromarray((alpha > 128).astype(np.uint8) * 255)
    grown = solid.filter(ImageFilter.MaxFilter(BORDER * 2 + 1))
    ring = np.where((np.asarray(grown) > 0) & (np.asarray(solid) == 0), 255, 0).astype(np.uint8)
    ring = Image.fromarray(ring).filter(ImageFilter.GaussianBlur(0.7))

    out = Image.new("RGBA", base.size, (0, 0, 0, 0))
    out.paste(Image.new("RGBA", base.size, (255, 255, 255, 255)), (0, 0), ring)
    out.alpha_composite(base)

    inner = _enclosed(np.asarray(out)[:, :, 3] == 0).astype(np.uint8) * 255
    if inner.any():
        out.paste(Image.new("RGBA", out.size, (255, 255, 255, 255)), (0, 0),
                  Image.fromarray(inner).filter(ImageFilter.GaussianBlur(0.6)))

    bbox = out.getbbox()
    if bbox:
        x0, y0, x1, y1 = bbox
        out = out.crop((max(0, x0 - PAD), max(0, y0 - PAD),
                        min(out.width, x1 + PAD), min(out.height, y1 + PAD)))
    return out


def main():
    if len(sys.argv) < 3:
        print(__doc__)
        return
    out_dir = Path(sys.argv[1])
    out_dir.mkdir(parents=True, exist_ok=True)
    for src in sys.argv[2:]:
        p = Path(src)
        st = cut(Image.open(p))
        dst = out_dir / (p.stem + ".png")
        st.save(dst, optimize=True)
        al = np.asarray(st)[:, :, 3]
        holes = int(_enclosed(al == 0).sum())
        print(f"{dst}  {st.size}  transparent {100 * (al == 0).mean():.1f}%  holes {holes}")


if __name__ == "__main__":
    main()
