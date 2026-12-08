#!/usr/bin/env python3
"""Generate a link-only stand-in for Gizlet runtime 1's libraylib.so.600.

`cargo build --features gizlet-os` links with `-lraylib` and expects the
runtime library to exist on the build host.  The real one lives on the card at
`/data/device/runtime/1/lib/libraylib.so.600`, and CI gets it from
`bazel build --config=r36s //runtime:raylib`.  When neither is at hand, this
script derives the exported names from the vendored bindings and emits an
empty shared object with the runtime's SONAME, so the binary records
`DT_NEEDED libraylib.so.600` and binds against the real library on the device.
The stub is never shipped and never called.

    python scripts/make-raylib-stub.py            # writes build/gizlet-lib
    GIZLET_RAYLIB_LIB=$PWD/build/gizlet-lib bash scripts/package.sh
"""

import pathlib
import re
import subprocess
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent
BINDINGS = ROOT / "vendor" / "raylib_bindings.rs"
OUT = ROOT / "build" / "gizlet-lib"

DECLARATION = re.compile(
    r"^\s*pub fn ([A-Za-z_][A-Za-z0-9_]*)\s*\([^;{]*\)\s*[^;{]*;\s*$", re.M
)


def symbols():
    text = BINDINGS.read_text(encoding="utf-8", errors="replace")
    names = sorted(set(DECLARATION.findall(text)))
    if not names:
        sys.exit(f"no extern declarations found in {BINDINGS}")
    return names


def main():
    if not BINDINGS.exists():
        sys.exit(f"missing {BINDINGS}")
    zig = sys.argv[1] if len(sys.argv) > 1 else "zig"

    OUT.mkdir(parents=True, exist_ok=True)
    source = ROOT / "build" / "raylib_stub.c"
    names = symbols()
    source.write_text(
        "\n".join(f"void {name}(void) {{}}" for name in names) + "\n",
        encoding="utf-8",
        newline="\n",
    )

    target = OUT / "libraylib.so"
    command = [
        zig,
        "cc",
        "-target",
        "aarch64-linux-gnu",
        "-shared",
        "-fPIC",
        "-O1",
        "-Wl,-soname,libraylib.so.600",
        "-w",
        str(source),
        "-o",
        str(target),
    ]
    result = subprocess.run(command)
    if result.returncode != 0:
        sys.exit(f"{zig} cc failed with {result.returncode}")
    print(f"{target}  ({len(names)} symbols, SONAME libraylib.so.600)")


if __name__ == "__main__":
    main()
