#!/usr/bin/env bash
# Publishes a Tensile Studio release to GitHub Releases, where the app's updater looks for new versions
# (tensile_core::updates, repo anshkapuriya01/tensile-studio) and where a download link can point.
#
#   crates/tensile-app/publish.sh [--version X.Y.Z] [--notes FILE] [--draft] [--dry-run]
#
#   --version X.Y.Z  set the workspace version in Cargo.toml first (it must be higher than the latest release)
#   --notes FILE     release notes in Markdown (default: "Tensile Studio <version>")
#   --draft          create the release as a draft (the updater ignores drafts until you publish it)
#   --dry-run        build, notarize (when a profile is set up), zip and checksum into dist/release/, but don't
#                    touch GitHub
#
# What it uploads:
#   Tensile-Studio-<version>-macos-universal.zip          the notarized, stapled app (Apple Silicon + Intel), for
#                                                         the in-app updater (it accepts "universal" on either chip)
#   Tensile-Studio-<version>-macos-universal.zip.sha256   its SHA-256 (the updater refuses a download that differs)
#   Tensile-Studio-macos-universal.dmg                    the notarized disk image under a FIXED name, so
#       https://github.com/anshkapuriya01/tensile-studio/releases/latest/download/Tensile-Studio-macos-universal.dmg
#       always serves the newest version
#
# A real release must be signed with a "Developer ID Application" certificate and notarized. The notary profile is
# TENSILE_NOTARY_PROFILE (default "tensile", created once with `xcrun notarytool store-credentials tensile ...`).
# Needs: gh (signed in with `gh auth login`), Xcode command line tools, rustup.
set -euo pipefail
unset NODE_ENV || true

REPO="anshkapuriya01/tensile-studio"
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$ROOT"

NEW_VERSION="" NOTES="" DRAFT=0 DRY=0
while [ $# -gt 0 ]; do
  case "$1" in
    --version) NEW_VERSION="${2:?--version needs X.Y.Z}"; shift 2 ;;
    --notes) NOTES="${2:?--notes needs a file}"; shift 2 ;;
    --draft) DRAFT=1; shift ;;
    --dry-run) DRY=1; shift ;;
    -h|--help) sed -n '2,23p' "$0"; exit 0 ;;
    *) echo "Unknown option: $1" >&2; exit 2 ;;
  esac
done

if [ -n "$NEW_VERSION" ]; then
  [[ "$NEW_VERSION" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]] || { echo "Version must look like 2.1.0" >&2; exit 2; }
  # Only the [workspace.package] version line (the first `version = "..."` in the root manifest).
  awk -v v="$NEW_VERSION" '!done && /^version *= *"/ { sub(/"[^"]*"/, "\"" v "\""); done=1 } { print }' Cargo.toml > Cargo.toml.tmp && mv Cargo.toml.tmp Cargo.toml
  echo "==> version set to $NEW_VERSION"
fi
VERSION="$(sed -n 's/^version *= *"\(.*\)"/\1/p' Cargo.toml | head -1)"
TAG="v$VERSION"
[ -z "$NOTES" ] || [ -f "$NOTES" ] || { echo "No such notes file: $NOTES" >&2; exit 2; }

# Signing and notarization. A real release refuses to go out without both.
DEVID="$(security find-identity -v -p codesigning 2>/dev/null | sed -n 's/.*\([0-9A-F]\{40\}\) "Developer ID Application:.*/\1/p' | head -1)"
PROFILE="${TENSILE_NOTARY_PROFILE:-tensile}"
NOTARIZE=0
if [ -n "$DEVID" ] && xcrun notarytool history --keychain-profile "$PROFILE" >/dev/null 2>&1; then NOTARIZE=1; fi

if [ "$DRY" = 0 ]; then
  [ -n "$DEVID" ] || { echo "No \"Developer ID Application\" certificate on this Mac, so other Macs would refuse the app." >&2; exit 1; }
  [ "$NOTARIZE" = 1 ] || { echo "Notary profile \"$PROFILE\" not found. Run: xcrun notarytool store-credentials $PROFILE --apple-id <id> --team-id <team>" >&2; exit 1; }
  command -v gh >/dev/null || { echo "Install the GitHub CLI first: brew install gh" >&2; exit 1; }
  gh auth status >/dev/null 2>&1 || { echo "Sign in first: gh auth login" >&2; exit 1; }
  if ! gh repo view "$REPO" >/dev/null 2>&1; then
    echo "==> creating public repository $REPO (the app reads its releases without a token)"
    gh repo create "$REPO" --public --description "Tensile Studio releases (the app updates itself from here)" >/dev/null
  fi
  if gh release view "$TAG" --repo "$REPO" >/dev/null 2>&1; then
    echo "Release $TAG already exists. Raise the version: $0 --version X.Y.Z" >&2; exit 1
  fi
  LATEST="$(gh release view --repo "$REPO" --json tagName -q .tagName 2>/dev/null || true)"
  if [ -n "$LATEST" ]; then
    HIGHER="$(printf '%s\n%s\n' "${LATEST#v}" "$VERSION" | sort -V | tail -1)"
    if [ "$HIGHER" != "$VERSION" ] || [ "${LATEST#v}" = "$VERSION" ]; then
      echo "Version $VERSION is not higher than the latest release $LATEST, so no one would be offered it." >&2; exit 1
    fi
  fi
fi

echo "==> building the app (universal: Apple Silicon + Intel)"
TENSILE_ARCHS="aarch64 x86_64" "$ROOT/crates/tensile-app/bundle.sh"
APP="$ROOT/dist/Tensile Studio.app"
BUILT="$(/usr/libexec/PlistBuddy -c 'Print :CFBundleShortVersionString' "$APP/Contents/Info.plist")"
[ "$BUILT" = "$VERSION" ] || { echo "The app says $BUILT, expected $VERSION" >&2; exit 1; }
for bin in tensile-studio tensilectl; do
  IN="$(lipo -archs "$APP/Contents/MacOS/$bin")"
  [[ "$IN" == *arm64* && "$IN" == *x86_64* ]] || { echo "$bin is not universal ($IN)" >&2; exit 1; }
done

OUT="$ROOT/dist/release"
mkdir -p "$OUT"
ZIP="Tensile-Studio-$VERSION-macos-universal.zip"
DMG_FIXED="Tensile-Studio-macos-universal.dmg"
rm -f "$OUT/$ZIP" "$OUT/$ZIP.sha256" "$OUT/$DMG_FIXED"

if [ "$NOTARIZE" = 1 ]; then
  # Notarize the app itself and staple the ticket into it, so the copy the updater installs carries Apple's approval
  # too, not only the disk image.
  echo "==> notarizing the app (a few minutes)"
  SUBMIT_DIR="$(mktemp -d)"
  /usr/bin/ditto -c -k --sequesterRsrc --keepParent "$APP" "$SUBMIT_DIR/app.zip"
  RESULT="$(xcrun notarytool submit "$SUBMIT_DIR/app.zip" --keychain-profile "$PROFILE" --wait 2>&1)" || true
  rm -rf "$SUBMIT_DIR"
  echo "$RESULT" | tail -4
  echo "$RESULT" | grep -q "status: Accepted" || { echo "Apple did not accept the app. See: xcrun notarytool log <id> --keychain-profile $PROFILE" >&2; exit 1; }
  xcrun stapler staple "$APP"
  xcrun stapler validate "$APP"
else
  echo "    not notarized (dry run without a Developer ID certificate or the notary profile \"$PROFILE\")"
fi

echo "==> zipping $ZIP"
/usr/bin/ditto -c -k --sequesterRsrc --keepParent "$APP" "$OUT/$ZIP"
( cd "$OUT" && shasum -a 256 "$ZIP" > "$ZIP.sha256" )
echo "    $(cut -c1-64 "$OUT/$ZIP.sha256")  $(du -h "$OUT/$ZIP" | cut -f1)"

# The same check the app runs before installing: unpack, one app, right id and version, valid signature; plus
# Gatekeeper's verdict when notarized.
CHECK="$(mktemp -d)"
/usr/bin/ditto -x -k "$OUT/$ZIP" "$CHECK"
codesign --verify --deep --strict "$CHECK/Tensile Studio.app"
[ "$(/usr/libexec/PlistBuddy -c 'Print :CFBundleIdentifier' "$CHECK/Tensile Studio.app/Contents/Info.plist")" = "app.tensile.studio.rs" ]
[ "$NOTARIZE" = 0 ] || spctl -a -t exec "$CHECK/Tensile Studio.app"
rm -rf "$CHECK"
echo "==> zip verified"

echo "==> disk image"
if [ "$NOTARIZE" = 1 ]; then
  TENSILE_SIGN_IDENTITY="$DEVID" TENSILE_NOTARY_PROFILE="$PROFILE" "$ROOT/crates/tensile-app/package.sh" --no-build
else
  TENSILE_SIGN_IDENTITY="$DEVID" "$ROOT/crates/tensile-app/package.sh" --no-build
fi
cp "$OUT/Tensile-Studio-$VERSION-macos-universal.dmg" "$OUT/$DMG_FIXED"

if [ "$DRY" = 1 ]; then
  echo "==> dry run: not uploading. Files are in $OUT"
  exit 0
fi

ARGS=(release create "$TAG" "$OUT/$ZIP" "$OUT/$ZIP.sha256" "$OUT/$DMG_FIXED" --repo "$REPO" --title "Tensile Studio $VERSION")
if [ -n "$NOTES" ]; then ARGS+=(--notes-file "$NOTES"); else ARGS+=(--notes "Tensile Studio $VERSION"); fi
[ "$DRAFT" = 1 ] && ARGS+=(--draft)
echo "==> gh ${ARGS[*]}"
gh "${ARGS[@]}"
echo "==> published $TAG: https://github.com/$REPO/releases/tag/$TAG"
echo "    Download link: https://github.com/$REPO/releases/latest/download/$DMG_FIXED"
echo "    Running copies of Tensile pick it up within six hours (or Settings > Updates > Check now)."
