#!/usr/bin/env python3
"""Blend a client's logo into generated cards, with no white plate.

    python3 blend_logo.py --logo logo.jpg --out-dir out card1.png:name1.jpg card2.png:name2.jpg

- Knocks the white background out of a JPEG logo (alpha from distance to white), so the
  artwork's texture shows through and the mark reads as printed on the card.
- Measures the bottom 16% of each card: light ground keeps the real brand colours, dark
  ground re-fills the ink with a gold gradient so a red wordmark never sinks into shadow.
- Adds a 1px light edge above and a blurred shadow below for an embossed/printed look.
- Prints gold/red pixel counts per card; zero red on a light card means the wordmark was
  lost in the crop.

Needs: pip install pillow  (Pillow ships with Tensile).
"""
import argparse
from pathlib import Path

from PIL import Image, ImageFilter

W_RATIO = 0.40      # logo width as a fraction of card width
BOTTOM = 0.055      # margin below the logo, as a fraction of card height
LIGHT_GROUND = 105  # mean luminance above which real brand colours are used


def load_logo(path):
    im = Image.open(path).convert("RGB")
    w, h = im.size
    px = im.load()
    alpha = Image.new("L", (w, h), 0)
    ap = alpha.load()
    minx, miny, maxx, maxy = w, h, 0, 0
    for y in range(h):
        for x in range(w):
            r, g, b = px[x, y]
            d = 255 - min(r, g, b)          # 0 for pure white, high for ink
            if d:
                a = min(255, int(d * 1.7))
                ap[x, y] = a
                if a > 24:
                    minx, maxx = min(minx, x), max(maxx, x)
                    miny, maxy = min(miny, y), max(maxy, y)
    box = (minx, miny, maxx + 1, maxy + 1)
    rgb, a = im.crop(box), alpha.crop(box)
    rgba = rgb.convert("RGBA")
    rgba.putalpha(a)
    return rgba, rgb.size


def gold_gradient(w, h):
    grad = Image.new("RGB", (1, h))
    gp = grad.load()
    for y in range(h):
        t = y / max(1, h - 1)
        gp[0, y] = (int(246 - 60 * t), int(214 - 78 * t), int(150 - 78 * t))
    return grad.resize((w, h))


def blend(card_path, out_path, logo_rgba, logo_size):
    card = Image.open(card_path).convert("RGBA")
    W, H = card.size
    lw = int(W * W_RATIO)
    lh = int(lw * logo_size[1] / logo_size[0])
    lg = logo_rgba.resize((lw, lh), Image.LANCZOS)
    a = lg.getchannel("A")

    probe = card.convert("L").crop((0, H - int(H * 0.16), W, H)).resize((64, 16))
    mean = sum(probe.getdata()) / (64 * 16)
    if mean <= LIGHT_GROUND:                # dark ground -> gold foil
        body = gold_gradient(lw, lh).convert("RGBA")
        body.putalpha(a)
        lg = body

    x = (W - lw) // 2
    y = H - int(H * BOTTOM) - lh

    shadow = Image.new("RGBA", lg.size, (0, 0, 0, 0))
    shadow.putalpha(a.point(lambda v: int(v * 0.45)))
    shadow = shadow.filter(ImageFilter.GaussianBlur(2.4))
    card.alpha_composite(shadow, (x + 1, y + 2))

    edge = Image.new("RGBA", lg.size, (255, 244, 214, 0))
    edge.putalpha(a.point(lambda v: int(v * 0.30)))
    card.alpha_composite(edge, (x - 1, y - 1))

    card.alpha_composite(lg, (x, y))
    Path(out_path).parent.mkdir(parents=True, exist_ok=True)
    card.convert("RGB").save(out_path, quality=95, subsampling=0)

    px = card.load()
    gold = red = 0
    for yy in range(y, y + lh):
        for xx in range(x, x + lw):
            r, g, b, _ = px[xx, yy]
            if r > 150 and g < 90 and b < 90:
                red += 1
            elif r > 150 and 110 < g < 215 and b < 140:
                gold += 1
    print(f"{out_path}: ground {mean:.0f} ({'brand colours' if mean > LIGHT_GROUND else 'gold foil'}) gold={gold} red={red}")


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--logo", required=True)
    ap.add_argument("--out-dir", default="out")
    ap.add_argument("pairs", nargs="+", help="card.png:name.jpg")
    args = ap.parse_args()

    logo_rgba, logo_size = load_logo(args.logo)
    print("logo ink", logo_size)
    for pair in args.pairs:
        src, name = pair.split(":", 1)
        blend(src, str(Path(args.out_dir) / name), logo_rgba, logo_size)


if __name__ == "__main__":
    main()
