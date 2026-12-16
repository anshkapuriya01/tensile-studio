#!/usr/bin/env bash
# Builds the Tensile Studio disk image: open it and drag the app into Applications.
#
#   crates/tensile-app/package.sh [--no-build]
#
# Output: dist/release/Tensile-Studio-<version>-macos-universal.dmg (Apple Silicon + Intel; arm64/x86_64 when
# bundle.sh was told to build one slice with TENSILE_ARCHS)
#
# Signing and notarization:
#   TENSILE_SIGN_IDENTITY   signs the image; defaults to this Mac's "Developer ID Application" certificate
#   TENSILE_NOTARY_PROFILE  a notarytool keychain profile (e.g. "tensile"). The image is then notarized and stapled.
set -euo pipefail
unset NODE_ENV || true

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$ROOT"
BUILD=1
for a in "$@"; do
  case "$a" in
    --no-build) BUILD=0 ;;
    -h|--help) sed -n '2,10p' "$0"; exit 0 ;;
    *) echo "Unknown option: $a" >&2; exit 2 ;;
  esac
done

[ "$BUILD" = 1 ] && "$ROOT/crates/tensile-app/bundle.sh"
# Sign the image with the same Developer ID bundle.sh found, unless one was given.
if [ -z "${TENSILE_SIGN_IDENTITY:-}" ]; then
  TENSILE_SIGN_IDENTITY="$(security find-identity -v -p codesigning 2>/dev/null | sed -n 's/.*\([0-9A-F]\{40\}\) "Developer ID Application:.*/\1/p' | head -1)"
fi
APP="$ROOT/dist/Tensile Studio.app"
[ -d "$APP" ] || { echo "No app at $APP. Run without --no-build." >&2; exit 1; }
VERSION="$(/usr/libexec/PlistBuddy -c 'Print :CFBundleShortVersionString' "$APP/Contents/Info.plist")"
# "universal" when the app holds both Apple Silicon and Intel code (bundle.sh's default), else the one slice it has.
case "$(lipo -archs "$APP/Contents/MacOS/tensile-studio")" in
  *arm64*x86_64*|*x86_64*arm64*) ARCH=universal ;;
  arm64) ARCH=arm64 ;;
  x86_64) ARCH=x86_64 ;;
  *) echo "Unexpected architectures: $(lipo -archs "$APP/Contents/MacOS/tensile-studio")" >&2; exit 1 ;;
esac

# A mounted copy of this volume name blocks the new image.
if [ -d "/Volumes/Tensile Studio" ]; then
  hdiutil detach "/Volumes/Tensile Studio" -quiet || hdiutil detach "/Volumes/Tensile Studio" -force
fi

VENV="$ROOT/dist/.dmg-tools"
if [ ! -x "$VENV/bin/python" ]; then
  echo "==> python tools for the disk image"
  python3 -m venv "$VENV"
  "$VENV/bin/pip" install -q dmgbuild pillow
fi

OUT="$ROOT/dist/release"
DMG="$OUT/Tensile-Studio-$VERSION-macos-$ARCH.dmg"
mkdir -p "$OUT"
rm -f "$DMG"
echo "==> disk image"
"$VENV/bin/python" "$ROOT/crates/tensile-app/dmg/build_dmg.py" "$APP" "$ROOT/resources/AppIcon.icns" "$DMG"

if [ -n "${TENSILE_SIGN_IDENTITY:-}" ]; then
  echo "==> codesign"
  codesign --force --sign "$TENSILE_SIGN_IDENTITY" --timestamp "$DMG"
  codesign --verify --verbose "$DMG"
else
  echo "    unsigned (set TENSILE_SIGN_IDENTITY to sign with your Developer ID)"
fi

if [ -n "${TENSILE_NOTARY_PROFILE:-}" ]; then
  [ -n "${TENSILE_SIGN_IDENTITY:-}" ] || { echo "Notarization needs a signed image (TENSILE_SIGN_IDENTITY)." >&2; exit 1; }
  echo "==> notarizing (a few minutes)"
  xcrun notarytool submit "$DMG" --keychain-profile "$TENSILE_NOTARY_PROFILE" --wait
  xcrun stapler staple "$DMG"
  spctl --assess --type open --context context:primary-signature --verbose "$DMG" || true
fi

echo "==> done: $DMG ($(du -h "$DMG" | cut -f1))"
