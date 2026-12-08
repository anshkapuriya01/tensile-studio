#!/usr/bin/env bash
# Builds Tensile Studio in release mode and assembles a signed macOS app bundle:
#   dist/Tensile Studio.app
#     Contents/Info.plist           bundle id app.tensile.studio.rs, executable tensile-studio
#     Contents/MacOS/tensile-studio the egui app
#     Contents/MacOS/tensilectl     the CLI (agents' helper scripts call it)
#     Contents/Resources/AppIcon.icns
#     Contents/Resources/resources/ fonts, scripts, skills (found by theme::resources_dir and core paths)
# Usage: crates/tensile-app/bundle.sh   (from anywhere; honours CARGO_TARGET_DIR)
#
# Signing: with TENSILE_SIGN_IDENTITY set to a "Developer ID Application: …" identity (or its SHA-1), every binary is
# signed with that identity, the hardened runtime, a secure timestamp and crates/tensile-app/entitlements.plist, which
# is what notarization needs. Without it the app is ad-hoc signed (fine on this Mac, refused by Gatekeeper elsewhere).
set -euo pipefail
unset NODE_ENV || true

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$ROOT"
TARGET="${CARGO_TARGET_DIR:-$ROOT/target}"
case "$TARGET" in /*) ;; *) TARGET="$ROOT/$TARGET" ;; esac
APP="$ROOT/dist/Tensile Studio.app"
VERSION="$(sed -n 's/^version *= *"\(.*\)"/\1/p' Cargo.toml | head -1)"

echo "==> cargo build --release -p tensile-app -p tensilectl"
cargo build --release -p tensile-app -p tensilectl

echo "==> assembling $APP"
rm -rf "$APP"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"
cp "$TARGET/release/tensile-studio" "$APP/Contents/MacOS/tensile-studio"
cp "$TARGET/release/tensilectl" "$APP/Contents/MacOS/tensilectl"
cp "$ROOT/resources/AppIcon.icns" "$APP/Contents/Resources/AppIcon.icns"
# Copy resources without macOS metadata or caches.
rsync -a --delete --exclude '.DS_Store' --exclude '__pycache__' "$ROOT/resources/" "$APP/Contents/Resources/resources/"

cat > "$APP/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleDevelopmentRegion</key><string>en</string>
  <key>CFBundleDisplayName</key><string>Tensile Studio</string>
  <key>CFBundleName</key><string>Tensile Studio</string>
  <key>CFBundleExecutable</key><string>tensile-studio</string>
  <key>CFBundleIdentifier</key><string>app.tensile.studio.rs</string>
  <key>CFBundleIconFile</key><string>AppIcon</string>
  <key>CFBundleInfoDictionaryVersion</key><string>6.0</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleShortVersionString</key><string>${VERSION}</string>
  <key>CFBundleVersion</key><string>${VERSION}</string>
  <key>LSMinimumSystemVersion</key><string>13.0</string>
  <key>LSApplicationCategoryType</key><string>public.app-category.developer-tools</string>
  <key>NSHighResolutionCapable</key><true/>
  <key>NSSupportsAutomaticGraphicsSwitching</key><true/>
  <key>NSAppleEventsUsageDescription</key><string>Tensile Studio opens Terminal to sign in to agent CLIs.</string>
</dict>
</plist>
PLIST
printf 'APPL????' > "$APP/Contents/PkgInfo"

ENTITLEMENTS="$ROOT/crates/tensile-app/entitlements.plist"
if [ -n "${TENSILE_SIGN_IDENTITY:-}" ]; then
  echo "==> codesign with $TENSILE_SIGN_IDENTITY (hardened runtime, timestamp)"
  SIGN=(codesign --force --options runtime --timestamp --entitlements "$ENTITLEMENTS" --sign "$TENSILE_SIGN_IDENTITY")
else
  echo "==> ad-hoc codesign (set TENSILE_SIGN_IDENTITY to sign with your Developer ID)"
  SIGN=(codesign --force --options runtime --entitlements "$ENTITLEMENTS" --sign -)
fi
# Inside out: the helper CLI, then the main executable, then the bundle (no --deep: it skips entitlements).
"${SIGN[@]}" "$APP/Contents/MacOS/tensilectl"
"${SIGN[@]}" "$APP/Contents/MacOS/tensile-studio"
"${SIGN[@]}" "$APP"
codesign --verify --deep --strict "$APP"
echo "==> done: $APP"
