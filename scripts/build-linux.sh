#!/bin/bash
# Builds the Linux release in Docker and packages dist/webdemorune-linux.zip.
#   PLATFORM=linux/amd64 (default, the release target) or linux/arm64
# Cargo's registry and target directory persist in Docker volumes between runs.
set -euo pipefail
cd "$(dirname "$0")/.."

PLATFORM="${PLATFORM:-linux/amd64}"
TAG="webdemorune-linux-build:${PLATFORM##*/}"
docker build --platform "$PLATFORM" -t "$TAG" -f scripts/linux.Dockerfile scripts
docker run --rm --platform "$PLATFORM" \
  -v "$PWD":/src -w /src \
  -v webdemorune-cargo-registry:/usr/local/cargo/registry \
  -v "webdemorune-target-${PLATFORM##*/}":/src/target \
  "$TAG" bash -c '
    set -euo pipefail
    cargo build --release --locked
    scripts/package.sh linux target/release/webdemorune dist
    chown -R '"$(id -u):$(id -g)"' dist
  '
