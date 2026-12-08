#!/usr/bin/env bash
# Builds the Tensile Studio disk image: open it and drag the app into Applications.
#
#   crates/tensile-app/package.sh [--no-build]
#
# Output: dist/release/Tensile-Studio-<version>-macos-<arch>.dmg
#
# Signing and notarization (optional; without them the image is unsigned and only good for testing):
#   TENSILE_SIGN_IDENTITY   "Developer ID Application: Name (TEAMID)"  signs the app (bundle.sh) and the image
#   TENSILE_NOTARY_PROFILE  a notarytool keychain profile. The image is then notarized and the ticket stapled.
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
APP="$ROOT/dist/Tensile Studio.app"
[ -d "$APP" ] || { echo "No app at $APP. Run without --no-build." >&2; exit 1; }
VERSION="$(/usr/libexec/PlistBuddy -c 'Print :CFBundleShortVersionString' "$APP/Contents/Info.plist")"
ARCH="$(uname -m)"
case "$ARCH" in
  arm64|x86_64) ;;
  *) echo "Unexpected architecture: $ARCH" >&2; exit 1 ;;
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
