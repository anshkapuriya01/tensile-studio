#!/usr/bin/env python3
"""Composite a client logo onto generated greeting cards.

Crops the logo to its ink, scales it to a share of the card width at its true aspect,
lays it on a rounded plate with a thin hairline and a soft shadow, centred near the bottom
of every card. Prints red/gold pixel counts inside the plate so you can prove the wordmark
survived the crop.

Usage:
  python3 paste_logo.py --cards ~/Cards/generated --logo ~/Cards/logo.jpg --out ~/Cards/final
  python3 paste_logo.py ... --width 0.44 --bottom 0.045 --plate "255,255,255"
"""
import argparse
import os
from PIL import Image, ImageDraw, ImageFilter


def crop_ink(path, threshold=240):
    im = Image.open(path).convert("RGB")
    px = im.load()
    w, h = im.size
    xs, ys = [], []
    for y in range(h):
        for x in range(w):
            r, g, b = px[x, y]
            if r < threshold or g < threshold or b < threshold:
                xs.append(x)
                ys.append(y)
    if not xs:
        raise SystemExit(f"no ink found in {path} (is it blank?)")
    return im.crop((min(xs), min(ys), max(xs) + 1, max(ys) + 1))


def build(card_path, logo, out_path, width, bottom, plate_rgb, hairline):
    card = Image.open(card_path).convert("RGBA")
    W, H = card.size
    lw = int(W * width)
    lh = max(1, int(lw * logo.height / logo.width))
    lgs = logo.resize((lw, lh), Image.LANCZOS)

    padx = int(lw * 0.045)
    pady = int(lh * 0.42)          # from the LOGO height, never from the plate height
    pw, ph = lw + 2 * padx, lh + 2 * pady

    plate = Image.new("RGBA", (pw, ph), (0, 0, 0, 0))
    d = ImageDraw.Draw(plate)
    radius = int(ph * 0.22)
    d.rounded_rectangle([0, 0, pw - 1, ph - 1], radius=radius, fill=plate_rgb + (255,))
    d.rounded_rectangle([1, 1, pw - 2, ph - 2], radius=radius, outline=hairline + (255,), width=2)
    plate.alpha_composite(lgs.convert("RGBA"), (padx, pady))

    x = (W - pw) // 2
    y = H - int(H * bottom) - ph

    shadow = Image.new("RGBA", (pw + 80, ph + 80), (0, 0, 0, 0))
    sm = Image.new("L", (pw, ph), 0)
    ImageDraw.Draw(sm).rounded_rectangle([0, 0, pw - 1, ph - 1], radius=radius, fill=110)
    shadow.paste((0, 0, 0, 255), (40, 46), sm)
    shadow = shadow.filter(ImageFilter.GaussianBlur(16))

    card.alpha_composite(shadow, (x - 40, y - 40))
    card.alpha_composite(plate, (x, y))
    card.convert("RGB").save(out_path, quality=95, subsampling=0)

    px = card.load()
    red = sum(1 for yy in range(y, y + ph) for xx in range(x, x + pw)
              if px[xx, yy][0] > 150 and px[xx, yy][1] < 80 and px[xx, yy][2] < 80)
    gold = sum(1 for yy in range(y, y + ph) for xx in range(x, x + pw)
               if px[xx, yy][0] > 150 and 90 < px[xx, yy][1] < 200 and px[xx, yy][2] < 130)
    print(f"{os.path.basename(out_path)}: plate={(x, y, pw, ph)} red={red} gold={gold}")
    if red == 0 and gold == 0:
        print("   WARNING: no logo pixels inside the plate - check the crop")


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--cards", required=True, help="folder of generated cards")
    ap.add_argument("--logo", required=True, help="client logo file (jpg/webp/png)")
    ap.add_argument("--out", required=True, help="output folder")
    ap.add_argument("--width", type=float, default=0.44, help="logo width as share of card width")
    ap.add_argument("--bottom", type=float, default=0.045, help="bottom margin as share of height")
    ap.add_argument("--plate", default="255,255,255", help="plate colour r,g,b (pure white blends a JPEG logo background)")
    ap.add_argument("--hairline", default="214,178,120", help="hairline colour r,g,b")
    a = ap.parse_args()

    plate_rgb = tuple(int(v) for v in a.plate.split(","))
    hairline = tuple(int(v) for v in a.hairline.split(","))
    logo = crop_ink(os.path.expanduser(a.logo))
    print(f"logo crop {logo.size} aspect {logo.width / logo.height:.3f}")

    cards_dir = os.path.expanduser(a.cards)
    out_dir = os.path.expanduser(a.out)
    os.makedirs(out_dir, exist_ok=True)
    cards = sorted(f for f in os.listdir(cards_dir)
                   if f.lower().endswith((".png", ".jpg", ".jpeg", ".webp")))
    for name in cards:
        base = os.path.splitext(name)[0]
        build(os.path.join(cards_dir, name), logo, os.path.join(out_dir, base + ".jpg"),
              a.width, a.bottom, plate_rgb, hairline)
    print(f"{len(cards)} cards written to {out_dir}")


if __name__ == "__main__":
    main()
