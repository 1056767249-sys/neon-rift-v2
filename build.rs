//! With `gizlet-os`, raylib-sys links a raylib built elsewhere: Gizlet
//! runtime 1's libraylib.so, in the directory GIZLET_RAYLIB_LIB names.
fn main() {
    println!("cargo:rerun-if-env-changed=GIZLET_RAYLIB_LIB");
    local_windows_shim();
    if std::env::var_os("CARGO_FEATURE_GIZLET_OS").is_none() {
        return;
    }
    if let Some(dir) = std::env::var_os("GIZLET_RAYLIB_LIB") {
        println!("cargo:rustc-link-search=native={}", dir.to_string_lossy());
    }
}

/// Local Windows checkouts may have no MinGW install, only a Zig compiler that
/// cc-rs and cmake can drive.  Zig's newer mingw-w64 headers rewrite `stat()`
/// to `stat64i32`, while Rust ships the older msvcrt import libraries, so the
/// link misses that symbol.  `build/stat-shim.c` fills the gap.
///
/// Nothing is emitted unless the object is already sitting in `build/`, which
/// it never is on CI, on macOS, or in the handheld package - those toolchains
/// have a matching C compiler and never produce the mismatched reference.
fn local_windows_shim() {
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows")
        || std::env::var("CARGO_CFG_TARGET_ENV").as_deref() != Ok("gnu")
    {
        return;
    }
    let Ok(root) = std::env::var("CARGO_MANIFEST_DIR") else {
        return;
    };
    let shim = std::path::Path::new(&root).join("build/stat-shim.o");
    if shim.exists() {
        println!("cargo:rerun-if-changed=build/stat-shim.o");
        println!("cargo:rustc-link-arg={}", shim.display());
    }
}
