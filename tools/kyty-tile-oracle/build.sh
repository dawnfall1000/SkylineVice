#!/usr/bin/env bash
# Build and run the Kyty tiler oracle outside the Kyty build (not built by cargo).
# Compiles the vendored tile.cpp + gpu_format.cpp unchanged against shim/ for
# Kyty's common headers (assert/log/profiler), then regenerates the golden
# vectors consumed by crates/sv-stream-bridge/tests/txd_tile_oracle.rs.
#   tools/kyty-tile-oracle/build.sh [OUT_DIR]
# Needs clang++ (C++20; llvm-mingw or clang-cl's clang++ driver).
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd -W 2>/dev/null || pwd)
repo="$here/../.."
kyty="$repo/third_party/KytyPS5/src"
out=${1:-"$repo/target/kyty-tile-oracle"}
mkdir -p "$out"
clang++ -std=c++20 -O2 -I"$here/shim" -I"$kyty" \
  "$here/main.cpp" "$kyty/graphics/guest_gpu/tile.cpp" "$kyty/graphics/guest_gpu/gpu_format.cpp" \
  -o "$out/kyty-tile-oracle.exe"
"$out/kyty-tile-oracle.exe" | tr -d "\r" > "$repo/crates/sv-stream-bridge/tests/data/txd_tile_oracle.tsv"
echo "wrote crates/sv-stream-bridge/tests/data/txd_tile_oracle.tsv"
