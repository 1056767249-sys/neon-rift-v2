# Neon Rift V2

A 640x480 cyberpunk platform roguelite for Gizlet OS and desktop. Setup, controls, and key files are in [README.md](README.md).

## Commands

Run these from the repository root. `./scripts/dev.sh test` must pass before each commit. Also run `./scripts/dev.sh package` after changing the build, packaging, assets, or `gizlet.toml`.

| Command | Does |
| --- | --- |
| `./scripts/dev.sh run` | Run the 640x480 desktop prototype. |
| `./scripts/dev.sh build` | Build the local executable with the committed lockfile. |
| `./scripts/dev.sh test` | Run automated tests without the physical handheld. |
| `./scripts/dev.sh package` | Writes the `.gzl` packages declared in `gizlet.toml` to `dist/` |
| `./scripts/dev.sh run -- --bench [frames]` | Unlock the fps cap and print the frame budget; the only accepted way to claim a speed-up. |

On this Windows checkout those commands need a C compiler Cargo can drive, and there is no MinGW.
Export the Zig driver first, or every build fails at `raylib-sys`. `README.md` under "Setup" has the
full recipe; the short form is:

```sh
export CC="$PWD/build/gcc.exe" CXX="$PWD/build/g++.exe" \
       CC_x86_64_pc_windows_gnu="$PWD/build/gcc.exe" \
       CXX_x86_64_pc_windows_gnu="$PWD/build/g++.exe" \
       AR_x86_64_pc_windows_gnu="$PWD/build/zcc-ar.exe" \
       CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER="$PWD/build/gcc.exe"
export CMAKE_GENERATOR=Ninja CARGO_INCREMENTAL=0
cargo +stable-x86_64-pc-windows-gnu test --release --offline
```

`build/zcc.exe`, the `gcc`/`g++`/`ar` copies and `build/stat-shim.o` are host scaffolding: they are
built once, never shipped, and `build.rs` links the shim only for `windows` + `gnu`.

The toolchain on this box is not complete, so a local `test`/`build` may not run at all; when it does
not, use CI (any push to `main` runs `scripts/dev.sh test` natively on `ubuntu-24.04-arm`) rather
than spending the time here. What is missing, in the order it bites:

- The default rustup toolchain is `stable-x86_64-pc-windows-msvc`, and no MSVC linker is installed.
  `cargo` then resolves `link.exe` to coreutils' `link` and fails with `link: extra operand`. Use
  `cargo +stable-x86_64-pc-windows-gnu` — the second toolchain is installed and links through Zig.
- `build/gcc.exe` execs `zig.exe`, which is not on `PATH`; the pip wheel directory
  (`site-packages/ziglang`) has to be on it, or the driver reports `zcc: cannot run zig`.
- A gnu build also asks for `dlltool.exe` (libloading), and binutils is absent. `zig dlltool` is the
  same llvm-dlltool, so a one-file shim that execs `zig dlltool "$@"` under any directory on `PATH`
  unblocks it.
- `raylib-sys` builds raylib with CMake. `cmake` (4.4.4) and `ninja` (1.13.2) were installed via
  pip on 2026-12-15 and are on `PATH` now; this used to be the one gap a shim could not close.
  With the `dlltool` shim above the local chain is complete in principle, though it has not been
  run end to end here — CI (`ubuntu-24.04-arm`) remains the authoritative test.

## Gizlet rules

- `gizlet.toml` describes the app for the Store and devices, as the [format specification](https://github.com/gizlet/gizlet/blob/main/docs/gizlet-toml.md) defines. Keep `id`, the package targets, and the save layout compatible with released versions.
- Only the handheld package is declared. Do not add a `[[packages]]` block for a target CI does not produce: the Store rejects the whole release when a declared package is missing (`...-aarch64-apple-darwin-full.gzl is missing from the GitHub release`), so an unused declaration is a release blocker, not a harmless extra. Windows and macOS builds still compile locally; they are simply not published.
- Every push to `main` publishes the development release `-dev.` through CI, to the Store's dev channel. The tag `v` on a commit in `main` publishes the stable release; after it, open a pull request that raises `version`. Keep `version` plain, without a `-` or `+` suffix, and change it only after a stable release or for an agreed release.
- Design for both handheld screens: R36S at 640x480 and R36MAX2 at 1024x768. One package covers both, so open the Gizlet OS display at its native size (`InitWindow(0, 0, ...)`) and let `src/view.rs` fit the 640x480 canvas. Every screen must be usable with the D-pad, A and B, with keyboard equivalents on desktop. Confirm and back follow `GIZLET_SWAP_AB`.
- Draw into the 640x480 canvas only. `src/view.rs` owns the render texture, the whole-multiple scaling and the letterbox, so no drawing code may read the window size, and no layout may assume the screen is 640x480. A screen at exactly 640x480 is the path that draws straight to the back buffer without allocating an off-screen target. Check 640x480, 1024x768 and a wide desktop window before every release.
- Read the keyboard and controllers through gizlet/device-input (gizlet/skill's `references/desktop-input.md`), which applies the player's mapping everywhere. Do not add a key table of the app's own, and do not read keys in the browser build.
- Keep saves and app state under `GIZLET_SAVE_DIR`. Choose localized text from `GIZLET_LANG`.
- Ship only code and assets the project may redistribute. Record each third-party asset in `ASSETS.md` and keep the license notices of copied code.
- Keep every 2D primitive going through `src/paint.rs` rather than calling `raylib_sys::Draw*` directly. It is a pass-through today; it exists so the draw path can change in one file.
- Keep `README.md` and this file current when commands, controls, structure, or rules change.

Started with [gizlet/skill](https://github.com/gizlet/skill) at `2f76ee12acfa84d75ff9385fe3c80b717067f6e2`. Use its migration guide to adopt newer conventions.
