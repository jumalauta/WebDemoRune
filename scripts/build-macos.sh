#!/bin/bash
# Builds an Apple Silicon release and packages dist/webdemorune-macos.zip.
# ARCHS="aarch64 x86_64" builds a universal app for Intel Macs too. That is off by default:
# Intel Macs stop at macOS 26, and macOS warns that apps with Intel code that run under
# Rosetta will not work in macOS 28.
set -euo pipefail
cd "$(dirname "$0")/.."

ARCHS="${ARCHS:-aarch64}"
BINS=()
for arch in $ARCHS; do
  rustup target add "${arch}-apple-darwin" >/dev/null
  cargo build --release --locked --target "${arch}-apple-darwin"
  BINS+=("target/${arch}-apple-darwin/release/webdemorune")
done

OUT_BIN="target/macos-release/webdemorune"
mkdir -p "$(dirname "$OUT_BIN")"
if [ "${#BINS[@]}" -eq 1 ]; then
  cp "${BINS[0]}" "$OUT_BIN"
else
  lipo -create -output "$OUT_BIN" "${BINS[@]}"
fi
# Each slice keeps its ad-hoc linker signature (all Apple Silicon needs to run it) and the
# .app is left unsigned, so a demo release can replace Contents/Resources/demo without
# breaking a seal: Gatekeeper then offers "Open Anyway" rather than calling the app damaged.
# Sign the finished demo app instead (release-rune.sh: CODESIGN_IDENTITY).
lipo -info "$OUT_BIN"

scripts/package.sh macos "$OUT_BIN" dist
