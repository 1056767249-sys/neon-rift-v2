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
       AR_x86_64_pc_windows_gnu="$PWD/build/zcc-ar.exe"
export CMAKE_GENERATOR=Ninja CARGO_INCREMENTAL=0
```

`build/zcc.exe`, the `gcc`/`g++`/`ar` copies and `build/stat-shim.o` are host scaffolding: they are
built once, never shipped, and `build.rs` links the shim only for `windows` + `gnu`.

## Gizlet rules

- `gizlet.toml` describes the app for the Store and devices, as the [format specification](https://github.com/gizlet/gizlet/blob/main/docs/gizlet-toml.md) defines. Keep `id`, the package targets, and the save layout compatible with released versions.
- Only the handheld package is declared. Do not add a `[[packages]]` block for a target CI does not produce: the Store rejects the whole release when a declared package is missing (`...-aarch64-apple-darwin-full.gzl is missing from the GitHub release`), so an unused declaration is a release blocker, not a harmless extra. Windows and macOS builds still compile locally; they are simply not published.
- Every push to `main` publishes the development release `-dev.` through CI, to the Store's dev channel. The tag `v` on a commit in `main` publishes the stable release; after it, open a pull request that raises `version`. Keep `version` plain, without a `-` or `+` suffix, and change it only after a stable release or for an agreed release.
- Design for the R36S: a 640x480 screen, every screen usable with the D-pad, A, and B, and keyboard equivalents on desktop. Confirm and back follow the Launcher's A/B setting in `GIZLET_SWAP_AB`.
- Draw into the 640x480 canvas only. `src/view.rs` owns the render texture, the whole-multiple scaling and the letterbox, so no drawing code may read the window size, and no layout may assume the window is 640x480. A desktop window at exactly 640x480 is the one path that draws straight to the back buffer.
- Read the keyboard and controllers through gizlet/device-input (gizlet/skill's `references/desktop-input.md`), which applies the player's mapping everywhere. Do not add a key table of the app's own, and do not read keys in the browser build.
- Keep saves and app state under `GIZLET_SAVE_DIR`. Choose localized text from `GIZLET_LANG`.
- Ship only code and assets the project may redistribute. Record each third-party asset in `ASSETS.md` and keep the license notices of copied code.
- Keep every 2D primitive going through `src/paint.rs` rather than calling `raylib_sys::Draw*` directly. It is a pass-through today; it exists so the draw path can change in one file.
- Keep `README.md` and this file current when commands, controls, structure, or rules change.

Started with [gizlet/skill](https://github.com/gizlet/skill) at `2f76ee12acfa84d75ff9385fe3c80b717067f6e2`. Use its migration guide to adopt newer conventions.
