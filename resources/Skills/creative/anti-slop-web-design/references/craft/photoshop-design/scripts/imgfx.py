#!/usr/bin/env python3
"""imgfx: Photoshop-style edits with Pillow (+ numpy if present). Part of the Photoshop design skill.

Every command reads an input file and writes a NEW output file (non-destructive).

  python3 imgfx.py wb in.jpg out.jpg [--neutral x,y,w,h]      white balance (grey-world, or a neutral patch)
  python3 imgfx.py tone in.jpg out.jpg [--exposure 0.3] [--contrast 10] [--highlights -40] [--shadows 30]
                                       [--whites 10] [--blacks -10] [--saturation -5] [--temperature 8]
  python3 imgfx.py curve in.jpg out.jpg "0,10 64,56 192,206 255,250"   tone curve through points (input,output)
  python3 imgfx.py denoise in.jpg out.jpg [--color 3] [--luma 1]          colour noise strong, luminance gentle
  python3 imgfx.py sharpen in.jpg out.jpg [--radius 1] [--amount 80]      unsharp mask on luminosity
  python3 imgfx.py grain in.jpg out.jpg [--amount 4]                      fine even monochrome grain
  python3 imgfx.py vignette in.jpg out.jpg [--strength 0.18] [--light 0.3,0.3]   darken away from the light
  python3 imgfx.py dodgeburn in.jpg out.jpg --light 0.3,0.35 [--strength 0.18]    light painting toward a point
  python3 imgfx.py harden in.png out.png                                  clean cutout alpha (halo + fringe)
  python3 imgfx.py shadow cutout.png out.png [--light 315] [--height 40] [--color 30,24,20]
                                                                          cutout + contact, cast and ambient shadow
  python3 imgfx.py warp in.png out.png W H x1,y1 x2,y2 x3,y3 x4,y4         perspective: corners TL TR BR BL on a WxH canvas
  python3 imgfx.py blend base.jpg top.png out.jpg --mode multiply [--opacity 0.6]
  python3 imgfx.py palette in.jpg [--n 6]                                 dominant colours as hex
"""
import argparse
import math
import random
import sys

try:
    from PIL import Image, ImageChops, ImageFilter, ImageOps
except ImportError:  # e.g. macOS's /usr/bin/python3 has no Pillow: re-run through uv when it exists
    import os
    import shutil
    uv = shutil.which("uv")
    if uv and not os.environ.get("IMGFX_NO_UV"):
        os.environ["IMGFX_NO_UV"] = "1"
        os.execv(uv, [uv, "run", "--quiet", "--with", "pillow", "--with", "numpy", "python", os.path.abspath(__file__), *sys.argv[1:]])
    sys.exit("imgfx needs Pillow: run `python3 -m pip install --user pillow` or `uv run --with pillow python imgfx.py ...`")

try:
    import numpy as np
except ImportError:  # numpy makes some edits faster; everything works without it
    np = None


def clamp(v, lo=0, hi=255):
    return lo if v < lo else hi if v > hi else v


def lut_from_points(points):
    """Monotone piecewise-linear 256-entry LUT through (x, y) points."""
    pts = sorted(points)
    if pts[0][0] != 0:
        pts.insert(0, (0, pts[0][1] if pts[0][0] > 0 else 0))
    if pts[-1][0] != 255:
        pts.append((255, pts[-1][1]))
    out = []
    for x in range(256):
        for (x0, y0), (x1, y1) in zip(pts, pts[1:]):
            if x0 <= x <= x1:
                t = 0 if x1 == x0 else (x - x0) / (x1 - x0)
                t = t * t * (3 - 2 * t) * 0.5 + t * 0.5  # slight smoothing between points
                out.append(int(round(clamp(y0 + (y1 - y0) * t))))
                break
    return out


def white_balance(img, neutral=None):
    rgb = img.convert("RGB")
    sample = rgb.crop(neutral) if neutral else rgb
    r, g, b = [max(1.0, sum(i * c for i, c in enumerate(h)) / max(1, sum(h))) for h in
               (sample.histogram()[0:256], sample.histogram()[256:512], sample.histogram()[512:768])]
    target = (r + g + b) / 3 if not neutral else g
    bands = [ch.point(lambda v, k=target / m: clamp(int(v * k))) for ch, m in zip(rgb.split(), (r, g, b))]
    out = Image.merge("RGB", bands)
    return out if img.mode != "RGBA" else Image.merge("RGBA", (*out.split(), img.getchannel("A")))


def tone(img, exposure=0.0, contrast=0.0, highlights=0.0, shadows=0.0, whites=0.0, blacks=0.0,
         saturation=0.0, temperature=0.0):
    """Lightroom-style sliders. exposure in stops; others -100..100."""
    gain = 2 ** exposure
    lut = []
    for v in range(256):
        x = v / 255 * gain
        x = 0.5 + (x - 0.5) * (1 + contrast / 100)                      # contrast around mid grey
        hw = max(0.0, (x - 0.5) * 2) ** 2                               # weight for bright tones
        sw = max(0.0, (0.5 - x) * 2) ** 2                               # weight for dark tones
        x += highlights / 100 * 0.25 * hw + shadows / 100 * 0.25 * sw
        lo, hi = -blacks / 100 * 0.12, 1 - whites / 100 * 0.12          # black and white points
        x = (x - lo) / max(1e-6, hi - lo)
        lut.append(clamp(int(round(x * 255))))
    rgb = img.convert("RGB")
    r, g, b = rgb.split()
    t = temperature / 100 * 0.12
    r = r.point([clamp(int(v * (1 + t))) for v in lut])
    g = g.point(lut)
    b = b.point([clamp(int(v * (1 - t))) for v in lut])
    out = Image.merge("RGB", (r, g, b))
    if saturation:
        grey = ImageOps.grayscale(out).convert("RGB")
        out = Image.blend(grey, out, 1 + saturation / 100)
    return out if img.mode != "RGBA" else Image.merge("RGBA", (*out.split(), img.getchannel("A")))


def denoise(img, color=3, luma=1):
    ycc = img.convert("RGB").convert("YCbCr")
    y, cb, cr = ycc.split()
    if luma:
        y = y.filter(ImageFilter.MedianFilter(3)) if luma >= 2 else Image.blend(y, y.filter(ImageFilter.GaussianBlur(0.6)), 0.5)
    cb, cr = cb.filter(ImageFilter.GaussianBlur(color)), cr.filter(ImageFilter.GaussianBlur(color))
    return Image.merge("YCbCr", (y, cb, cr)).convert("RGB")


def sharpen(img, radius=1.0, amount=80, threshold=3):
    ycc = img.convert("RGB").convert("YCbCr")
    y, cb, cr = ycc.split()
    y = y.filter(ImageFilter.UnsharpMask(radius=radius, percent=int(amount), threshold=threshold))
    return Image.merge("YCbCr", (y, cb, cr)).convert("RGB")


def grain(img, amount=4, seed=7):
    rgb = img.convert("RGB")
    w, h = rgb.size
    if np is not None:
        noise = np.random.default_rng(seed).normal(0, amount, (h, w))
        arr = np.asarray(rgb).astype(np.float32) + noise[..., None]
        return Image.fromarray(np.clip(arr, 0, 255).astype(np.uint8))
    rnd = random.Random(seed)
    n = Image.new("L", (w, h))
    n.putdata([clamp(int(128 + rnd.gauss(0, amount))) for _ in range(w * h)])
    return ImageChops.add(rgb, Image.merge("RGB", (n,) * 3), 1, -128)


def radial(size, center, radius_frac, inner=255, outer=0):
    w, h = size
    cx, cy = center[0] * w, center[1] * h
    r = radius_frac * math.hypot(w, h)
    small = Image.new("L", (128, max(1, int(128 * h / w))))
    sw, sh = small.size
    small.putdata([clamp(int(inner + (outer - inner) * min(1.0, math.hypot(x / sw * w - cx, y / sh * h - cy) / r)))
                   for y in range(sh) for x in range(sw)])
    return small.resize(size, Image.BICUBIC).filter(ImageFilter.GaussianBlur(4))


def vignette(img, strength=0.18, light=(0.5, 0.45)):
    rgb = img.convert("RGB")
    mask = radial(rgb.size, light, 0.75, 255, int(255 * (1 - strength)))
    return ImageChops.multiply(rgb, Image.merge("RGB", (mask,) * 3))


def dodge_burn(img, light=(0.3, 0.35), strength=0.18):
    rgb = img.convert("RGB")
    m = radial(rgb.size, light, 0.6, int(128 + 127 * strength * 2), int(128 - 127 * strength * 2))
    return ImageChops.soft_light(rgb, Image.merge("RGB", (m,) * 3))


def harden(img):
    rgba = img.convert("RGBA")
    a = rgba.getchannel("A").point(lambda v: 0 if v < 70 else 255 if v > 200 else int((v - 70) * 255 / 130))
    a = a.filter(ImageFilter.MinFilter(3))
    edge = ImageChops.subtract(a, a.filter(ImageFilter.MinFilter(5)))          # outer 2px band
    rgb = rgba.convert("RGB")
    defringed = Image.composite(ImageOps.grayscale(rgb).convert("RGB"), rgb, edge.point(lambda v: v // 2))
    return Image.merge("RGBA", (*defringed.split(), a))


def shadow(cutout, light_deg=315, height=40, color=(30, 24, 20)):
    """Cutout + contact, cast and ambient shadows on a transparent canvas.
    light_deg: where the light comes FROM, clockwise from the top (315 = top-left, 45 = top-right).
    height: 5 (low sun, long shadow) .. 85 (overhead, short shadow)."""
    obj = cutout.convert("RGBA")
    w, h = obj.size
    alpha = obj.getchannel("A")
    left, top, right, bottom = alpha.getbbox() or (0, 0, w, h)
    length = (90 - clamp(height, 5, 85)) / 85                 # 0 overhead .. ~1 low
    dir_x = -math.sin(math.radians(light_deg))                # light from the left -> shadow to the right
    L = int(w * (0.25 + 1.1 * length))
    pad = L + w // 4
    W, H = w + 2 * pad, h + h // 3
    ox, oy = pad, h // 12
    base_y = oy + bottom
    # Cast: the silhouette laid on the ground, far end (object top) sheared away from the light.
    hs = max(4, int((bottom - top) * (0.10 + 0.35 * length)))
    sq = alpha.crop((0, top, w, bottom)).resize((w, hs), Image.BICUBIC)
    cast = sq.transform((W, hs), Image.AFFINE, (1, dir_x * L / hs, -(ox + dir_x * L), 0, 1, 0), Image.BICUBIC)
    fade = Image.linear_gradient("L").resize((W, hs)).point(lambda v: int(60 + v * 0.75))   # lighter far away
    cast = ImageChops.multiply(cast, fade)
    cast_layer = Image.new("L", (W, H))
    cast_layer.paste(cast, (0, base_y - hs))
    cast_layer = cast_layer.filter(ImageFilter.GaussianBlur(4 + 14 * length)).point(lambda v: int(v * 0.42))
    # Contact: tight and dark where the object meets the ground.
    from PIL import ImageDraw
    contact = Image.new("L", (W, H))
    cw, ch = int((right - left) * 0.92), max(4, h // 35)
    ImageDraw.Draw(contact).ellipse((ox + left + (right - left - cw) // 2, base_y - ch // 2, ox + left + (right - left + cw) // 2, base_y + ch // 2), fill=190)
    contact = contact.filter(ImageFilter.GaussianBlur(max(2, h // 120)))
    # Ambient: wide and soft, grounds the object.
    ambient = Image.new("L", (W, H))
    aw, ah = int((right - left) * 1.25), max(8, h // 9)
    ImageDraw.Draw(ambient).ellipse((ox + (left + right - aw) // 2, base_y - ah // 2, ox + (left + right + aw) // 2, base_y + ah // 2), fill=70)
    ambient = ambient.filter(ImageFilter.GaussianBlur(max(10, w // 14)))
    total = ImageChops.lighter(ImageChops.lighter(cast_layer, contact), ambient)
    canvas = Image.new("RGBA", (W, H), (*color, 0))
    canvas.putalpha(total)
    canvas.alpha_composite(obj, (ox, oy))
    return canvas.crop(canvas.getbbox())


def perspective_coeffs(src, dst):
    """Coefficients for Image.transform(PERSPECTIVE): maps output (dst) points back to input (src)."""
    a = []
    b = []
    for (x, y), (u, v) in zip(dst, src):
        a.append([x, y, 1, 0, 0, 0, -u * x, -u * y]); b.append(u)
        a.append([0, 0, 0, x, y, 1, -v * x, -v * y]); b.append(v)
    n = 8
    m = [row[:] + [bv] for row, bv in zip(a, b)]          # Gauss-Jordan, no numpy needed
    for c in range(n):
        p = max(range(c, n), key=lambda r: abs(m[r][c]))
        m[c], m[p] = m[p], m[c]
        for r in range(n):
            if r != c:
                f = m[r][c] / m[c][c]
                m[r] = [x - f * y for x, y in zip(m[r], m[c])]
    return [m[i][n] / m[i][i] for i in range(n)]


def warp(img, size, corners):
    w, h = img.size
    coeffs = perspective_coeffs([(0, 0), (w, 0), (w, h), (0, h)], corners)
    return img.convert("RGBA").transform(size, Image.PERSPECTIVE, coeffs, Image.BICUBIC)


MODES = {
    "multiply": ImageChops.multiply, "screen": ImageChops.screen, "overlay": ImageChops.overlay,
    "soft-light": ImageChops.soft_light, "hard-light": ImageChops.hard_light, "darken": ImageChops.darker,
    "lighten": ImageChops.lighter, "difference": ImageChops.difference, "normal": lambda a, b: b,
}


def blend(base, top, mode="multiply", opacity=1.0):
    base = base.convert("RGB")
    top = top.convert("RGBA").resize(base.size)
    mixed = MODES[mode](base, top.convert("RGB"))
    mask = top.getchannel("A").point(lambda v: int(v * opacity))
    return Image.composite(mixed, base, mask)


def palette(img, n=6):
    q = img.convert("RGB").resize((200, 200)).quantize(n, method=Image.Quantize.MEDIANCUT)
    pal = q.getpalette()[: n * 3]
    counts = sorted(q.getcolors(), reverse=True)
    return ["#%02x%02x%02x" % tuple(pal[i * 3:i * 3 + 3]) for _, i in counts]


def pair(s):
    return tuple(float(v) for v in s.split(","))


def main(argv=None):
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("cmd")
    p.add_argument("args", nargs="*")
    for k in ("exposure", "contrast", "highlights", "shadows", "whites", "blacks", "saturation", "temperature"):
        p.add_argument("--" + k, type=float, default=0.0)
    p.add_argument("--neutral"); p.add_argument("--color", default=None); p.add_argument("--luma", type=float, default=1)
    p.add_argument("--radius", type=float, default=1.0); p.add_argument("--amount", type=float, default=None)
    p.add_argument("--strength", type=float, default=0.18); p.add_argument("--light", default=None)
    p.add_argument("--height", type=float, default=40); p.add_argument("--mode", default="multiply")
    p.add_argument("--opacity", type=float, default=1.0); p.add_argument("--n", type=int, default=6)
    a = p.parse_args(argv)
    x = a.args
    if a.cmd == "palette":
        print(" ".join(palette(Image.open(x[0]), a.n))); return 0
    if a.cmd == "blend":
        blend(Image.open(x[0]), Image.open(x[1]), a.mode, a.opacity).save(x[2]); return 0
    img = Image.open(x[0])
    img = ImageOps.exif_transpose(img)
    if a.cmd == "wb":
        nb = tuple(int(v) for v in a.neutral.split(",")) if a.neutral else None
        out = white_balance(img, (nb[0], nb[1], nb[0] + nb[2], nb[1] + nb[3]) if nb else None)
    elif a.cmd == "tone":
        out = tone(img, a.exposure, a.contrast, a.highlights, a.shadows, a.whites, a.blacks, a.saturation, a.temperature)
    elif a.cmd == "curve":
        pts = [tuple(int(v) for v in s.split(",")) for s in x[2].split()]
        out = img.convert("RGB").point(lut_from_points(pts) * 3)
        x = [x[0], x[1]]
    elif a.cmd == "denoise":
        out = denoise(img, float(a.color or 3), a.luma)
    elif a.cmd == "sharpen":
        out = sharpen(img, a.radius, a.amount or 80)
    elif a.cmd == "grain":
        out = grain(img, a.amount or 4)
    elif a.cmd == "vignette":
        out = vignette(img, a.strength, pair(a.light) if a.light else (0.5, 0.45))
    elif a.cmd == "dodgeburn":
        out = dodge_burn(img, pair(a.light) if a.light else (0.3, 0.35), a.strength)
    elif a.cmd == "harden":
        out = harden(img)
    elif a.cmd == "shadow":
        light = float(a.light) if a.light else 315
        col = tuple(int(v) for v in a.color.split(",")) if a.color else (30, 24, 20)
        out = shadow(img, light, a.height, col)
    elif a.cmd == "warp":
        W, H = int(x[2]), int(x[3])
        out = warp(img, (W, H), [pair(c) for c in x[4:8]])
    else:
        p.error("unknown command " + a.cmd)
    target = x[1]
    if target.lower().endswith((".jpg", ".jpeg")) and out.mode == "RGBA":
        out = out.convert("RGB")
    out.save(target, quality=90) if target.lower().endswith((".jpg", ".jpeg", ".webp")) else out.save(target)
    return 0


if __name__ == "__main__":
    sys.exit(main())
