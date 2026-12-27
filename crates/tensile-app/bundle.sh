#!/usr/bin/env bash
# Builds Tensile Studio in release mode and assembles a signed macOS app bundle:
#   dist/Tensile Studio.app
#     Contents/Info.plist           bundle id app.tensile.studio.rs, executable tensile-studio
#     Contents/MacOS/tensile-studio the egui app
#     Contents/MacOS/tensilectl     the CLI (agents' helper scripts call it)
#     Contents/Resources/AppIcon.icns
#     Contents/Resources/resources/ fonts, scripts, skills (found by theme::resources_dir and core paths)
#     Contents/Resources/video/     the Video Editing workspace: its backend, page, media tools and Node.js
# Usage: crates/tensile-app/bundle.sh   (from anywhere; honours CARGO_TARGET_DIR)
# Video Editing needs Node.js from nodejs.org, uv and Xcode's tools; the first build compiles FFmpeg, which takes minutes.
# TENSILE_SKIP_VIDEO=1 leaves it out of a local build.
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

# Universal binaries (Apple Silicon + Intel), one app for every Mac. TENSILE_ARCHS="aarch64" builds only one slice
# (faster local builds); the release scripts always use the default.
ARCHS="${TENSILE_ARCHS:-aarch64 x86_64}"
for a in $ARCHS; do
  echo "==> cargo build --release --target $a-apple-darwin -p tensile-app -p tensilectl"
  rustup target list --installed 2>/dev/null | grep -qx "$a-apple-darwin" || rustup target add "$a-apple-darwin"
  cargo build --release --target "$a-apple-darwin" -p tensile-app -p tensilectl
done

echo "==> assembling $APP"
rm -rf "$APP"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"
for bin in tensile-studio tensilectl; do
  SLICES=()
  for a in $ARCHS; do SLICES+=("$TARGET/$a-apple-darwin/release/$bin"); done
  lipo -create "${SLICES[@]}" -output "$APP/Contents/MacOS/$bin"
  echo "    $bin: $(lipo -archs "$APP/Contents/MacOS/$bin")"
done
cp "$ROOT/resources/AppIcon.icns" "$APP/Contents/Resources/AppIcon.icns"
# Copy resources without macOS metadata or caches.
rsync -a --delete --exclude '.DS_Store' --exclude '__pycache__' "$ROOT/resources/" "$APP/Contents/Resources/resources/"

if [ "${TENSILE_SKIP_VIDEO:-}" != 1 ]; then
  echo "==> video editing"
  BUN=(bun); command -v bun >/dev/null || BUN=(npx --yes bun@1.4.4)
  (cd "$ROOT/video-editing" && "${BUN[@]}" install --frozen-lockfile)
  # A developer's .env.local must not end up in the app: Community is connected only when asked for here.
  (cd "$ROOT/video-editing/apps/desktop" && VITE_CONVEX_URL="${VITE_CONVEX_URL:-}" "${BUN[@]}" run build)
  VIDEO_ARCHS=()
  for a in $ARCHS; do case "$a" in aarch64) VIDEO_ARCHS+=(arm64) ;; x86_64) VIDEO_ARCHS+=(x64) ;; esac; done
  node "$ROOT/video-editing/apps/desktop/tensile/package.mjs" "$APP/Contents/Resources/video" "${VIDEO_ARCHS[@]}"
fi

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
  <!-- A minimized/occluded window still answers Tensile Cloud (the iPhone) via a background relay task, so App Nap
       must never throttle it, and macOS must never quit it for being idle in the background. -->
  <key>NSAppSleepDisabled</key><true/>
  <key>NSSupportsAutomaticTermination</key><false/>
  <key>NSAppleEventsUsageDescription</key><string>Tensile Studio opens Terminal to sign in to agent CLIs.</string>
</dict>
</plist>
PLIST
printf 'APPL????' > "$APP/Contents/PkgInfo"

ENTITLEMENTS="$ROOT/crates/tensile-app/entitlements.plist"
# Always sign with the same certificate when this Mac has one. macOS Keychain trusts the app by its signing identity: an
# ad-hoc signature is new on every build, so after each update the app couldn't read its saved Tensile Cloud login and
# API keys without asking for the Mac password (and cancelling that looked like being signed out). Developer ID first,
# then Apple Development; ad-hoc only on a Mac with neither. TENSILE_SIGN_IDENTITY=- forces ad-hoc.
if [ -z "${TENSILE_SIGN_IDENTITY:-}" ]; then
  IDS="$(security find-identity -v -p codesigning 2>/dev/null || true)"
  TENSILE_SIGN_IDENTITY="$(printf '%s\n' "$IDS" | sed -n 's/.*\([0-9A-F]\{40\}\) "Developer ID Application:.*/\1/p' | head -1)"
  [ -z "$TENSILE_SIGN_IDENTITY" ] && TENSILE_SIGN_IDENTITY="$(printf '%s\n' "$IDS" | sed -n 's/.*\([0-9A-F]\{40\}\) "Apple Development:.*/\1/p' | head -1)"
fi
[ "${TENSILE_SIGN_IDENTITY:-}" = "-" ] && TENSILE_SIGN_IDENTITY=""
if [ -n "${TENSILE_SIGN_IDENTITY:-}" ]; then
  echo "==> codesign with $TENSILE_SIGN_IDENTITY (hardened runtime, timestamp)"
  SIGN=(codesign --force --options runtime --timestamp --entitlements "$ENTITLEMENTS" --sign "$TENSILE_SIGN_IDENTITY")
  # Apple's timestamp service is only needed (and only always reachable) for notarized Developer ID builds.
  security find-identity -v -p codesigning | grep "$TENSILE_SIGN_IDENTITY" | grep -q "Developer ID" || SIGN=(codesign --force --options runtime --entitlements "$ENTITLEMENTS" --sign "$TENSILE_SIGN_IDENTITY")
else
  echo "==> ad-hoc codesign (set TENSILE_SIGN_IDENTITY to sign with your Developer ID)"
  SIGN=(codesign --force --options runtime --entitlements "$ENTITLEMENTS" --sign -)
fi
# Inside out: Video Editing's programs, the helper CLI, the main executable, then the bundle (no --deep: it skips
# entitlements).
if [ -d "$APP/Contents/Resources/video" ]; then
  # Node compiles JavaScript as it runs and loads its packages' native code; nothing else here gets those rights.
  NODE_SIGN=(); for a in "${SIGN[@]}"; do [ "$a" = "$ENTITLEMENTS" ] && a="$ROOT/crates/tensile-app/node.entitlements.plist"; NODE_SIGN+=("$a"); done
  PLAIN=(); SKIP=0; for a in "${SIGN[@]}"; do if [ "$SKIP" = 1 ]; then SKIP=0; continue; fi; if [ "$a" = --entitlements ]; then SKIP=1; continue; fi; PLAIN+=("$a"); done
  find "$APP/Contents/Resources/video/app" -type f \( -perm +111 -o -name '*.node' -o -name '*.dylib' -o -name '*.so' \) -print0 | while IFS= read -r -d '' f; do
    case "$(file -b "$f")" in *Mach-O*) "${PLAIN[@]}" "$f" ;; esac
  done
  "${NODE_SIGN[@]}" "$APP/Contents/Resources/video/node"
fi
"${SIGN[@]}" "$APP/Contents/MacOS/tensilectl"
"${SIGN[@]}" "$APP/Contents/MacOS/tensile-studio"
"${SIGN[@]}" "$APP"
codesign --verify --deep --strict "$APP"
echo "==> done: $APP"
