#!/usr/bin/env python3
"""Draws the Tensile Studio disk-image window background (640 x 400 pt, at 1x and 2x).

    python3 make_dmg_background.py <out-dir> [light|dark]

Writes background.png and background@2x.png (dmgbuild combines them into one HiDPI TIFF). The app icon and the
Applications folder are placed by dmg_settings.py at (170, 196) and (470, 196); this art draws the arrow between them
and the caption under them.
"""
import sys

from PIL import Image, ImageDraw, ImageFont

W, H = 640, 400
APP_X, APPS_X, ICON_Y = 170, 470, 196
FONT = "/System/Library/Fonts/SFNS.ttf"

THEMES = {
    "dark": {"top": (24, 24, 24), "bottom": (14, 14, 14), "ink": (234, 234, 234), "muted": (234, 234, 234, 180), "line": (234, 234, 234, 90)},
    # White canvas. Finder's icon names are black, so the caption and the arrow are black too.
    "light": {"top": (255, 255, 255), "bottom": (255, 255, 255), "ink": (29, 29, 31), "muted": (70, 70, 74, 255), "line": (60, 60, 64, 160)},
}


def font(size, weight=None):
    f = ImageFont.truetype(FONT, size)
    if weight:
        try:
            f.set_variation_by_name(weight)
        except Exception:
            pass
    return f


def draw(scale, theme, out):
    t = THEMES[theme]
    w, h = W * scale, H * scale
    img = Image.new("RGBA", (w, h))
    px = ImageDraw.Draw(img)
    # Vertical wash, barely there: flat colour looks like an empty window.
    for y in range(h):
        k = y / (h - 1)
        px.line([(0, y), (w, y)], fill=tuple(round(a + (b - a) * k) for a, b in zip(t["top"], t["bottom"])) + (255,))

    layer = Image.new("RGBA", (w, h), (0, 0, 0, 0))
    d = ImageDraw.Draw(layer)
    s = scale
    # Arrow from the app to Applications: a thin rule with an open chevron.
    y = ICON_Y * s
    x0, x1 = (APP_X + 86) * s, (APPS_X - 86) * s
    d.line([(x0, y), (x1, y)], fill=t["line"], width=max(1, round(1.5 * s)))
    c = 9 * s
    d.line([(x1 - c, y - c), (x1, y), (x1 - c, y + c)], fill=t["line"], width=max(1, round(1.5 * s)), joint="curve")

    title = "Drag Tensile Studio into Applications"
    f = font(15 * s, "Semibold")
    tw = d.textlength(title, font=f)
    d.text(((w - tw) / 2, 312 * s), title, font=f, fill=t["ink"])
    sub = "Then open it from Launchpad or your Applications folder."
    f2 = font(12 * s, "Regular")
    sw = d.textlength(sub, font=f2)
    d.text(((w - sw) / 2, 338 * s), sub, font=f2, fill=t["muted"])

    img = Image.alpha_composite(img, layer).convert("RGB")
    img.save(out, optimize=True)


if __name__ == "__main__":
    out = sys.argv[1]
    theme = sys.argv[2] if len(sys.argv) > 2 else "light"
    draw(1, theme, f"{out}/background.png")
    draw(2, theme, f"{out}/background@2x.png")
