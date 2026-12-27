#!/bin/bash
# Rebuild the editor's standalone media executables on macOS with Xcode, CMake
# and pkg-config. Use the source archives beside this script when present.
set -euo pipefail
export MACOSX_DEPLOYMENT_TARGET=14.0
export PATH="/usr/bin:/bin:/usr/sbin:/sbin:$PATH"
sources=$(cd "$(dirname "$0")" && pwd)
out=${1:?Pass an output directory}
mkdir -p "$out/bin" "$out/sources"
out=$(cd "$out" && pwd)
work=$(mktemp -d /tmp/tensile-media.XXXXXXXX)
trap 'rm -rf "$work"' EXIT
cd "$work"
fetch() {
  local name=$1 url=$2 digest=$3 archive="$out/sources/$1"
  if [[ -f "$sources/$name" ]]; then
    cp "$sources/$name" "$archive"
  else
    curl -fsSL --proto '=https' --retry 3 "$url" -o "$archive"
  fi
  echo "$digest  $archive" | shasum -a 256 -c -
  mkdir "${name%%.*}"
  tar -xf "$archive" --strip-components 1 -C "${name%%.*}"
}
fetch x264.tar.gz https://codeload.github.com/mirror/x264/tar.gz/c24e06c2e184345ceb33eb20a15d1024d9fd3497 \
  090d730e867fc63631782a1287974635d1237d0fa7c6fd1d09fd543620a56689
fetch ffmpeg.tar.xz https://ffmpeg.org/releases/ffmpeg-8.1.4.tar.xz \
  8155bdaf6640bfcec206d543a152832d1737a225eb64edf7d9e4f912f0f04bac
fetch whisper.tar.gz https://codeload.github.com/ggml-org/whisper.cpp/tar.gz/refs/tags/v1.9.6 \
  7ab15dc88022d2425ad94dcffd8abbf1b6d7018089b4e48d6b40780738e0b445
cp "$sources/build-media.sh" "$out/sources/"
cp ffmpeg/COPYING.GPLv2 "$out/sources/FFmpeg-GPLv2.txt"
cp x264/COPYING "$out/sources/x264-COPYING.txt"
cp whisper/LICENSE "$out/sources/whisper.cpp-LICENSE.txt"
# Keep Homebrew and other machine-specific dylibs out of the binaries.
export PKG_CONFIG_LIBDIR="$work/deps/lib/pkgconfig"
unset PKG_CONFIG_PATH CPATH LIBRARY_PATH
jobs=$(sysctl -n hw.activecpu)
(
  cd x264
  ./configure --prefix="$work/deps" --enable-static --disable-cli --disable-opencl
  make -j"$jobs" install
)
(
  cd ffmpeg
  ./configure --disable-autodetect --disable-debug --disable-doc --disable-ffplay \
    --enable-gpl --enable-libx264 --enable-videotoolbox --enable-audiotoolbox \
    --enable-bzlib --enable-iconv --extra-libs=-liconv --enable-zlib --enable-securetransport
  make -j"$jobs" ffmpeg ffprobe
  cp ffmpeg ffprobe "$out/bin/"
)
cmake -S whisper -B build -DCMAKE_BUILD_TYPE=Release -DBUILD_SHARED_LIBS=OFF \
  -DGGML_NATIVE=OFF -DGGML_METAL_EMBED_LIBRARY=ON -DGGML_BLAS=OFF \
  -DGGML_OPENMP=OFF -DGGML_CCACHE=OFF -DWHISPER_BUILD_TESTS=OFF
cmake --build build --target whisper-cli --parallel "$jobs"
cp build/bin/whisper-cli "$out/bin/"
for tool in "$out/bin/"*; do
  if otool -L "$tool" | tail -n +2 | grep -vE '^[[:space:]]+(/usr/lib/|/System/Library/)'; then
    echo "Unexpected library dependency in $tool" >&2
    exit 1
  fi
done
