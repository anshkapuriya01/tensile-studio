#!/usr/bin/env python3
"""Builds Tensile Studio's logo files from brand/ts-source.png (the "TS" monogram, white on charcoal).

The mark is traced to smooth vector curves with potrace (brew install potrace), then placed on the charcoal tile.

    python3 -m venv /tmp/brand && /tmp/brand/bin/pip install pillow
    /tmp/brand/bin/python crates/tensile-app/brand/make_brand.py

Writes:
  resources/Brand/tensile-mark.svg      the traced monogram alone (white, transparent background)
  resources/Brand/tensile-icon.svg      app icon: the mark on the charcoal tile (macOS grid: 824/1024, radius 185)
  resources/Brand/tensile-tile.svg      the mark on a full square charcoal tile (web, avatars)
  resources/AppIcon.icns                from tensile-icon.svg (sips + iconutil)
  crates/tensile-app/assets/mark.alpha  the mark as an alpha mask for the sidebar (egui has no SVG)
"""
import os
import re
import shutil
import subprocess
import tempfile

from PIL import Image

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.abspath(os.path.join(HERE, "..", "..", ".."))
SOURCE = os.path.join(HERE, "ts-source.png")
BRAND = os.path.join(ROOT, "resources", "Brand")
ASSETS = os.path.join(ROOT, "crates", "tensile-app", "assets")

BG = "#252525"     # charcoal, as in the source artwork
INK = "#FFFFFF"
MARK_SHARE = 0.60  # mark width as a share of the tile
SIDEBAR_SHARE = 0.72  # in the app's own UI the tile is small, so the mark fills more of it
MASK_PX = 256  # sidebar mask resolution: a 64 pt tile at 4x, so the larger sidebar logo stays sharp


def trace(tmp):
    """Traces the white mark. Returns (path data list, potrace transform, width, height) in bitmap pixels."""
    im = Image.open(SOURCE).convert("L")
    bbox = im.point(lambda v: 255 if v > 128 else 0).getbbox()
    pad = 6
    crop = im.crop((bbox[0] - pad, bbox[1] - pad, bbox[2] + pad, bbox[3] + pad))
    up = 4  # trace a smooth upscale: potrace fits better curves to a finer bitmap
    crop = crop.resize((crop.width * up, crop.height * up), Image.Resampling.LANCZOS)
    # potrace traces black: white mark -> black.
    bw = crop.point(lambda v: 0 if v > 128 else 255).convert("1")
    bmp, svg = os.path.join(tmp, "m.bmp"), os.path.join(tmp, "m.svg")
    bw.save(bmp)
    subprocess.run(["potrace", bmp, "-s", "-o", svg, "--flat", "-t", "8", "-a", "1.0", "-O", "0.4", "-u", "10"], check=True)
    text = open(svg).read()
    paths = re.findall(r'<path d="([^"]+)"', text)
    tr = re.search(r'<g transform="([^"]+)"', text).group(1)
    return paths, tr, bw.width, bw.height


def mark_group(paths, tr, w, h, cx, cy, width):
    """The mark scaled to `width` and centred on (cx, cy)."""
    s = width / w
    x, y = cx - width / 2, cy - h * s / 2
    d = " ".join(paths)
    return (f'<g transform="translate({x:.2f},{y:.2f}) scale({s:.5f})">'
            f'<g transform="{tr}"><path fill="{INK}" fill-rule="evenodd" d="{d}"/></g></g>')


def render(svg_path, png_path, px):
    subprocess.run(["sips", "-z", str(px), str(px), "-s", "format", "png", svg_path, "--out", png_path], check=True,
                   stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)


def main():
    os.makedirs(BRAND, exist_ok=True)
    os.makedirs(ASSETS, exist_ok=True)
    for f in os.listdir(BRAND):
        os.remove(os.path.join(BRAND, f))
    tmp = tempfile.mkdtemp()
    paths, tr, w, h = trace(tmp)

    def svg(size, body):
        return f'<svg xmlns="http://www.w3.org/2000/svg" width="{size}" height="{size}" viewBox="0 0 {size} {size}">\n{body}\n</svg>\n'

    # Mark alone (square canvas, mark at 90% width).
    open(os.path.join(BRAND, "tensile-mark.svg"), "w").write(svg(1024, mark_group(paths, tr, w, h, 512, 512, 1024 * 0.9)))
    # App icon on the macOS grid.
    icon = os.path.join(BRAND, "tensile-icon.svg")
    inset, radius, tile = 100, 185, 824
    open(icon, "w").write(svg(1024, f'<rect x="{inset}" y="{inset}" width="{tile}" height="{tile}" rx="{radius}" fill="{BG}"/>\n'
                                    + mark_group(paths, tr, w, h, 512, 512, tile * MARK_SHARE)))
    # Full tile.
    open(os.path.join(BRAND, "tensile-tile.svg"), "w").write(
        svg(1024, f'<rect width="1024" height="1024" rx="230" fill="{BG}"/>\n' + mark_group(paths, tr, w, h, 512, 512, 1024 * MARK_SHARE)))

    iconset = os.path.join(tmp, "AppIcon.iconset")
    os.makedirs(iconset)
    for base in (16, 32, 128, 256, 512):
        for scale, suffix in ((1, ""), (2, "@2x")):
            render(icon, os.path.join(iconset, f"icon_{base}x{base}{suffix}.png"), base * scale)
    subprocess.run(["iconutil", "-c", "icns", iconset, "-o", os.path.join(ROOT, "resources", "AppIcon.icns")], check=True)

    # Sidebar mask: the mark alone on a square (the app draws the tile behind it).
    sp, pp = os.path.join(tmp, "s.svg"), os.path.join(tmp, "s.png")
    open(sp, "w").write(svg(1024, mark_group(paths, tr, w, h, 512, 512, 1024 * SIDEBAR_SHARE)))
    render(sp, pp, MASK_PX)
    a = Image.open(pp).convert("RGBA").getchannel("A")
    with open(os.path.join(ASSETS, "mark.alpha"), "wb") as f:
        f.write(f"TMK1 {a.width} {a.height}\n".encode())
        f.write(a.tobytes())
    shutil.rmtree(tmp)
    print("wrote", BRAND, "AppIcon.icns and", os.path.join(ASSETS, "mark.alpha"))


if __name__ == "__main__":
    main()
