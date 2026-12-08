#!/usr/bin/env bash
# Publishes a Tensile Studio release to GitHub Releases, where the app's updater looks for new versions
# (tensile_core::updates, repo anshkapuriya01/tensile-studio).
#
#   crates/tensile-app/publish.sh [--version X.Y.Z] [--notes FILE] [--draft] [--dry-run]
#
#   --version X.Y.Z  set the workspace version in Cargo.toml first (it must be higher than the latest release)
#   --notes FILE     release notes in Markdown (default: GitHub's generated notes)
#   --draft          create the release as a draft (the updater ignores drafts until you publish it)
#   --dry-run        build, zip and checksum into dist/release/, but don't touch GitHub
#
# What it uploads (the names the updater expects):
#   Tensile-Studio-<version>-macos-<arch>.zip          the signed app, zipped with ditto
#   Tensile-Studio-<version>-macos-<arch>.zip.sha256   its SHA-256 (the updater refuses a download that differs)
# The repository is created (public, so the app can read releases without a token) the first time.
# Needs: gh (signed in with `gh auth login`), Xcode command line tools.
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
    -h|--help) sed -n '2,18p' "$0"; exit 0 ;;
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

if [ "$DRY" = 0 ]; then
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

echo "==> building the app"
"$ROOT/crates/tensile-app/bundle.sh"
APP="$ROOT/dist/Tensile Studio.app"
BUILT="$(/usr/libexec/PlistBuddy -c 'Print :CFBundleShortVersionString' "$APP/Contents/Info.plist")"
[ "$BUILT" = "$VERSION" ] || { echo "The app says $BUILT, expected $VERSION" >&2; exit 1; }

ARCH="$(uname -m)"   # arm64 or x86_64 (the updater picks the zip for the Mac it runs on)
OUT="$ROOT/dist/release"
ZIP="Tensile-Studio-$VERSION-macos-$ARCH.zip"
mkdir -p "$OUT"
rm -f "$OUT/$ZIP" "$OUT/$ZIP.sha256"
echo "==> zipping $ZIP"
/usr/bin/ditto -c -k --sequesterRsrc --keepParent "$APP" "$OUT/$ZIP"
( cd "$OUT" && shasum -a 256 "$ZIP" > "$ZIP.sha256" )
echo "    $(cut -c1-64 "$OUT/$ZIP.sha256")  $(du -h "$OUT/$ZIP" | cut -f1)"

# The same check the app runs before installing: unpack, one app, right id and version, valid signature.
CHECK="$(mktemp -d)"
/usr/bin/ditto -x -k "$OUT/$ZIP" "$CHECK"
codesign --verify --deep --strict "$CHECK/Tensile Studio.app"
[ "$(/usr/libexec/PlistBuddy -c 'Print :CFBundleIdentifier' "$CHECK/Tensile Studio.app/Contents/Info.plist")" = "app.tensile.studio.rs" ]
rm -rf "$CHECK"
echo "==> zip verified"

if [ "$DRY" = 1 ]; then
  echo "==> dry run: not uploading. Files are in $OUT"
  exit 0
fi

ARGS=(release create "$TAG" "$OUT/$ZIP" "$OUT/$ZIP.sha256" --repo "$REPO" --title "Tensile Studio $VERSION")
if [ -n "$NOTES" ]; then ARGS+=(--notes-file "$NOTES"); else ARGS+=(--notes "Tensile Studio $VERSION"); fi
[ "$DRAFT" = 1 ] && ARGS+=(--draft)
echo "==> gh ${ARGS[*]}"
gh "${ARGS[@]}"
echo "==> published $TAG: https://github.com/$REPO/releases/tag/$TAG"
echo "    Running copies of Tensile pick it up within six hours (or Settings > Updates > Check now)."
