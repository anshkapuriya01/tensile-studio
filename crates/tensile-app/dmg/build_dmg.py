#!/usr/bin/env python3
"""Build the Tensile Studio drag-and-drop disk image.

    python3 build_dmg.py <app> <icon.icns> <out.dmg>

Finder draws the icon names in black and ignores any text colour in .DS_Store, so the window
background is white and the caption is dark.
"""
import os
import sys
import tempfile

HERE = os.path.dirname(os.path.abspath(__file__))


def main():
    if len(sys.argv) != 4:
        print("usage: build_dmg.py <app> <icon.icns> <out.dmg>", file=sys.stderr)
        return 2
    app, icon, out = sys.argv[1:]
    if not os.path.isdir(app):
        print(f"No app at {app}", file=sys.stderr)
        return 1

    from dmgbuild import build_dmg

    sys.path.insert(0, HERE)
    import make_dmg_background

    os.makedirs(os.path.dirname(os.path.abspath(out)), exist_ok=True)
    with tempfile.TemporaryDirectory(prefix="tensile-dmg-") as art:
        make_dmg_background.draw(1, "light", os.path.join(art, "background.png"))
        make_dmg_background.draw(2, "light", os.path.join(art, "background@2x.png"))
        build_dmg(
            out,
            "Tensile Studio",
            settings_file=os.path.join(HERE, "dmg_settings.py"),
            defines={"app": os.path.abspath(app), "bg": os.path.join(art, "background.png"), "icon": os.path.abspath(icon)},
            lookForHiDPI=True,
        )
    print(out)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
