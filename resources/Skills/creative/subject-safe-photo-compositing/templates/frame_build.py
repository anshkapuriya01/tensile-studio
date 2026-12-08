"""Frame a client photo without touching the subject.

    python3 frame_build.py --src photo.jpg --out framed.jpg \\
        --row crackers_row.png --cluster crackers_cluster.png \\
        --headline "1" "Diwali"

Copy this file into the job, then set: the band fraction, the subject box, the headline
parts and the prop plates. Everything the subject occupies is restored from the original
after grading, and the run prints the mean absolute difference inside that box (must be 0.00).
"""
import argparse

import numpy as np
from PIL import Image, ImageDraw, ImageEnhance, ImageFilter, ImageFont

FONTS = {
    "word": ("/System/Library/Fonts/Supplemental/Didot.ttc", 0),
    "numeral": ("/System/Library/Fonts/Supplemental/Bodoni 72.ttc", 2),
}


def clean_band(img, band_h, seed=7):
    """Fill the top band with cloth cloned from the photo's own clean cloth strip."""
    rng = np.random.default_rng(seed)
    a = np.asarray(img.convert("RGB")).astype(np.float32)
    Hh, Ww = a.shape[:2]

    strip_h = max(24, int(Hh * 0.05))          # a strip above the old lettering
    strip = a[0:strip_h]
    band = np.zeros((band_h, Ww, 3), np.float32)
    y, flip = 0, False
    while y < band_h:
        t = strip[::-1] if flip else strip
        flip = not flip
        t = np.roll(t, int(rng.integers(0, Ww)), axis=1)
        h2 = min(strip_h, band_h - y)
        band[y:y + h2] = t[:h2]
        y += h2

    band *= float(strip.mean()) / max(1e-3, float(band.mean()))
    band = np.clip(band + rng.normal(0, 2.2, band.shape), 0, 255)
    band_img = Image.fromarray(band.astype(np.uint8)).filter(ImageFilter.GaussianBlur(1.6))

    out = img.convert("RGB").copy()
    mask = Image.new("L", (Ww, band_h), 255)
    d = ImageDraw.Draw(mask)
    feather = int(band_h * 0.30)
    for i in range(feather):
        d.line([(0, band_h - 1 - i), (Ww, band_h - 1 - i)], fill=int(255 * (i / feather) ** 1.5))
    out.paste(band_img, (0, 0), mask)
    return out


def gold_text(canvas, parts, center_y, size):
    """parts: [(text, 'word'|'numeral', scale)] on one baseline, gradient filled."""
    canvas = canvas.convert("RGBA")            # alpha_composite needs RGBA on both sides
    Ww, Hh = canvas.size
    fonts = []
    for text, kind, scale in parts:
        path, idx = FONTS[kind]
        fonts.append((text, ImageFont.truetype(path, int(size * scale), index=idx)))

    d = ImageDraw.Draw(canvas)
    boxes = [d.textbbox((0, 0), t, font=f, anchor="ls") for t, f in fonts]
    widths = [b[2] - b[0] for b in boxes]
    gap = int(size * 0.18)
    x = (Ww - (sum(widths) + gap * (len(fonts) - 1))) // 2
    baseline = center_y + int(size * 0.35)

    for (text, font), b, w in zip(fonts, boxes, widths):
        sh = Image.new("RGBA", (w + 120, int(size * 1.6)), (0, 0, 0, 0))
        ImageDraw.Draw(sh).text((60 - b[0], 60 - b[1]), text, font=font, fill=(0, 0, 0, 200), anchor="ls")
        canvas.alpha_composite(sh.filter(ImageFilter.GaussianBlur(11)), (x + b[0] - 56, baseline + b[1] - 53))

        gh = int(size * 1.35)
        grad = Image.new("RGB", (1, gh))
        gp = grad.load()
        for i in range(gh):
            k = i / max(1, gh - 1)
            gp[0, i] = (int(252 - 74 * k), int(238 - 108 * k), int(196 - 150 * k))
        grad = grad.resize((w, gh))
        mask = Image.new("L", (w, gh), 0)
        ImageDraw.Draw(mask).text((-b[0], int(gh * 0.72) + b[1]), text, font=font, fill=255, anchor="ls")
        canvas.paste(grad, (x + b[0], baseline - int(gh * 0.72)), mask)
        x += w + gap
    return canvas


def screen_layer(base, layer, pos, flip=False, opacity=1.0):
    """Screen-blend a pure-black-background plate; black contributes nothing."""
    lg = layer.convert("RGB")
    if flip:
        lg = lg.transpose(Image.FLIP_LEFT_RIGHT)
    b = np.asarray(base.convert("RGB")).astype(np.float32)
    l = np.asarray(lg).astype(np.float32) * opacity
    x, y = pos
    h, w = l.shape[:2]
    x0, y0 = max(0, x), max(0, y)
    x1, y1 = min(b.shape[1], x + w), min(b.shape[0], y + h)
    if x1 <= x0 or y1 <= y0:
        return base
    part = l[y0 - y:y1 - y, x0 - x:x1 - x]
    region = b[y0:y1, x0:x1]
    b[y0:y1, x0:x1] = 255 - (255 - region) * (255 - part) / 255.0
    return Image.fromarray(np.clip(b, 0, 255).astype(np.uint8))


def content_box(path, thresh=18):
    a = np.asarray(Image.open(path).convert("L"))
    ys, xs = np.where(a > thresh)
    if len(xs) == 0:
        return (0, 0) + Image.open(path).size
    return (xs.min(), ys.min(), xs.max() + 1, ys.max() + 1)


def studio_finish(img, vignette=0.16, contrast=1.06, saturation=1.05):
    Ww, Hh = img.size
    v = Image.new("L", (Ww, Hh), 0)
    ImageDraw.Draw(v).ellipse([-Ww * 0.25, -Hh * 0.35, Ww * 1.25, Hh * 1.35], fill=255)
    v = v.filter(ImageFilter.GaussianBlur(int(min(Ww, Hh) * 0.12)))
    img = Image.composite(img, Image.new("RGB", (Ww, Hh), (0, 0, 0)), v.point(lambda p: int(255 - (255 - p) * vignette)))
    img = ImageEnhance.Contrast(img).enhance(contrast)
    return ImageEnhance.Color(img).enhance(saturation)


def build(src, out, headline, row=None, cluster=None, band=0.335, subject_box=(0.05, 0.325, 0.95, 0.80)):
    img = Image.open(src).convert("RGB")
    Ww, Hh = img.size
    base = clean_band(img, int(Hh * band)).convert("RGBA")

    if row:                                    # border along the bottom edge only
        r = Image.open(row).crop(content_box(row))
        h2 = int(Hh * 0.19)
        r = r.resize((int(r.width * h2 / r.height), h2), Image.LANCZOS)
        x = 0
        while x < Ww:
            base = screen_layer(base, r, (x, Hh - int(h2 * 0.72)), opacity=0.92)
            x += int(r.width * 0.90)
    if cluster:                                # mirrored clusters in the top corners
        c = Image.open(cluster).crop(content_box(cluster))
        h2 = int(Hh * 0.13)
        c = c.resize((int(c.width * h2 / c.height), h2), Image.LANCZOS)
        base = screen_layer(base, c, (int(Ww * 0.012), int(Hh * 0.012)), opacity=0.9)
        base = screen_layer(base, c, (Ww - c.width - int(Ww * 0.012), int(Hh * 0.012)), flip=True, opacity=0.9)

    parts = [(headline[0], "numeral", 1.30)] + [(w, "word", 1.0) for w in headline[1:]]
    base = gold_text(base, parts, int(Hh * band * 0.55), int(Hh * 0.150))

    out_img = studio_finish(base.convert("RGB"))

    # restore the subject from the untouched original, after all grading
    keep = (int(Ww * subject_box[0]), int(Hh * subject_box[1]),
            int(Ww * subject_box[2]), int(Hh * subject_box[3]))
    kw, kh = keep[2] - keep[0], keep[3] - keep[1]
    mask = Image.new("L", (kw, kh), 255)
    d = ImageDraw.Draw(mask)
    f = 90
    for i in range(f):
        d.rectangle([i, i, kw - 1 - i, kh - 1 - i], outline=int(255 * (i / f) ** 1.3))
    out_img.paste(img.crop(keep), (keep[0], keep[1]), mask)
    out_img.save(out, quality=96, subsampling=0)

    o = np.asarray(out_img.convert("RGB")).astype(np.int16)
    o0 = np.asarray(img.convert("RGB")).astype(np.int16)
    inner = o[keep[1] + 100:keep[3] - 100, keep[0] + 100:keep[2] - 100]
    i0 = o0[keep[1] + 100:keep[3] - 100, keep[0] + 100:keep[2] - 100]
    print(f"saved {out} {out_img.size} subject diff {float(np.abs(inner - i0).mean()):.2f}")


if __name__ == "__main__":
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--src", required=True)
    ap.add_argument("--out", required=True)
    ap.add_argument("--headline", nargs="+", required=True, help='numeral then words, e.g. "1" Diwali')
    ap.add_argument("--row", help="cracker plate for the bottom border")
    ap.add_argument("--cluster", help="cracker plate for the top corners")
    ap.add_argument("--band", type=float, default=0.335)
    a = ap.parse_args()
    build(a.src, a.out, a.headline, row=a.row, cluster=a.cluster, band=a.band)
