#!/usr/bin/env python3
"""Build the Tensile Studio drag-and-drop disk image.

    python3 build_dmg.py <app> <icon.icns> <out.dmg>

Finder draws icon labels from the window's background *colour*, and ignores any text colour stored in
.DS_Store. A picture background alone leaves the names dark, which disappears on this canvas. Pinning a
near-black background colour next to the picture makes the names white, which is what the art is designed for.
"""
import os
import sys
import tempfile

HERE = os.path.dirname(os.path.abspath(__file__))


def pin_white_labels():
    """Stock dmgbuild sets a picture background and no colour, so Finder keeps dark labels."""
    import dmgbuild.core as core

    partial = core.DSStore.Partial
    original = partial.__setitem__

    def setitem(self, code, value):
        if code == "icvp" and isinstance(value, dict) and value.get("backgroundType") == 2:
            value = dict(value)
            # Matches the canvas in make_dmg_background.py (about rgb 24).
            value["backgroundColorRed"] = 0.09
            value["backgroundColorGreen"] = 0.09
            value["backgroundColorBlue"] = 0.09
        return original(self, code, value)

    partial.__setitem__ = setitem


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

    pin_white_labels()
    os.makedirs(os.path.dirname(os.path.abspath(out)), exist_ok=True)
    with tempfile.TemporaryDirectory(prefix="tensile-dmg-") as art:
        make_dmg_background.draw(1, "dark", os.path.join(art, "background.png"))
        make_dmg_background.draw(2, "dark", os.path.join(art, "background@2x.png"))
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
