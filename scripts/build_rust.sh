#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
MODE="${1:-host}"

cd "$ROOT_DIR/rust"

case "$MODE" in
  host)
    cargo build --release -p bitstem_core -p bitstem_cli
    echo "Built host binaries in $ROOT_DIR/rust/target/release"
    ;;
  android)
    cargo ndk -t arm64-v8a -o "$ROOT_DIR/app/android/app/src/main/jniLibs" build --release -p bitstem_core
    ;;
  ios)
    cargo build --release -p bitstem_core --target aarch64-apple-ios
    ;;
  *)
    echo "Usage: $0 [host|android|ios]"
    exit 1
    ;;
esac
