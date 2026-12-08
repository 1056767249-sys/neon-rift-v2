#!/bin/sh
# scripts/package.sh [TARGET...]
# Builds the target named in gizlet.toml and assembles its .gzl into dist/.
# With no target, builds the Gizlet OS handheld package.
set -eu

root=$(cd "$(dirname "$0")/.." && pwd)
cd "$root"

PYTHON=${PYTHON:-python3}
GIZLET_TARGET=${GIZLET_TARGET:-aarch64-unknown-linux-gnu}

if [ "$#" -gt 0 ]; then
  targets="$*"
else
  targets="$GIZLET_TARGET"
fi

for target in $targets; do
  case "$target" in
    aarch64-unknown-linux-gnu)
      : "${GIZLET_RAYLIB_LIB:?set GIZLET_RAYLIB_LIB to the folder holding runtime 1 libraylib.so}"
      [ -f "$GIZLET_RAYLIB_LIB/libraylib.so" ] || {
        echo "no libraylib.so in $GIZLET_RAYLIB_LIB" >&2
        exit 1
      }
      zig_lib=$(zig env | sed -n -e 's/.*\.lib_dir = "\(.*\)".*/\1/p' -e 's/.*"lib_dir": *"\([^"]*\)".*/\1/p')
      inc=$zig_lib/libc/include
      [ -d "$inc/generic-glibc" ] || {
        echo "zig's glibc headers are missing under $inc" >&2
        exit 1
      }
      # A Windows host cannot exec the POSIX sh wrapper, so it passes its own
      # linker driver in; anything already set wins over the default.
      : "${CARGO_TARGET_AARCH64_UNKNOWN_LINUX_GNU_LINKER:=$root/scripts/zig-cc}"
      export CARGO_TARGET_AARCH64_UNKNOWN_LINUX_GNU_LINKER
      : "${CC_aarch64_unknown_linux_gnu:=$CARGO_TARGET_AARCH64_UNKNOWN_LINUX_GNU_LINKER}"
      export CC_aarch64_unknown_linux_gnu
      export BINDGEN_EXTRA_CLANG_ARGS_aarch64_unknown_linux_gnu="-isystem $inc/aarch64-linux-gnu -isystem $inc/generic-glibc -isystem $inc/any-linux-any"
      features="--features gizlet-os"
      ;;
    x86_64-pc-windows-msvc|aarch64-apple-darwin|x86_64-apple-darwin)
      features=""
      ;;
    *)
      echo "unsupported package target: $target" >&2
      exit 1
      ;;
  esac

  cargo build --release --locked --target "$target" $features

  out="$root/dist/neon-rift-v2-$target"
  rm -rf "$out"
  mkdir -p "$out/bin" "$out/assets" "$out/licenses"

  case "$target" in
    x86_64-pc-windows-msvc)
      src="target/$target/release/neon-rift-v2.exe"
      dst="$out/bin/neon-rift-v2.exe"
      ;;
    *)
      src="target/$target/release/neon-rift-v2"
      dst="$out/bin/neon-rift-v2"
      ;;
  esac
  cp "$src" "$dst"
  cp -R assets/art assets/audio "$out/assets/"
  cp LICENSE "$out/licenses/neon-rift-v2-MIT.txt"
  "$PYTHON" scripts/pack.py "$out" "$target"
done
