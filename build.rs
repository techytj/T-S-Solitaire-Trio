// Embeds the app icon and version details into the Windows .exe
// (also when cross-compiling from Linux with mingw).
fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=assets/icons/icon.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("linux") {
        alsa_link_fallback();
    }
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let mut res = winresource::WindowsResource::new();
    if std::env::var("HOST").map_or(false, |h| !h.contains("windows")) {
        // cross build: use the mingw resource compiler
        res.set_windres_path("x86_64-w64-mingw32-windres");
        res.set_ar_path("x86_64-w64-mingw32-ar");
    }
    res.set_icon("assets/icons/icon.ico");
    res.set("ProductName", "T&S Solitaire Trio");
    res.set("FileDescription", "T&S Solitaire Trio");
    res.set("CompanyName", "techytj");
    res.set("LegalCopyright", "MIT License");
    if let Err(e) = res.compile() {
        println!("cargo:warning=could not embed the icon: {e}");
    }
}

/// Linux: the sound library links against `libasound.so`, which only the ALSA
/// development package installs. When that is missing but the runtime library
/// (`libasound.so.2`) is there, point the linker at a private symlink to it, so
/// the game builds without installing anything.
fn alsa_link_fallback() {
    let dirs = ["/usr/lib64", "/usr/lib/x86_64-linux-gnu", "/usr/lib", "/lib64", "/lib/x86_64-linux-gnu"];
    if dirs.iter().any(|d| std::path::Path::new(d).join("libasound.so").exists()) {
        return;
    }
    let Some(runtime) = dirs.iter().map(|d| std::path::Path::new(d).join("libasound.so.2")).find(|p| p.exists()) else {
        return;
    };
    let Ok(out) = std::env::var("OUT_DIR") else { return };
    let dir = std::path::Path::new(&out).join("alsa-link");
    let _ = std::fs::create_dir_all(&dir);
    let link = dir.join("libasound.so");
    let _ = std::fs::remove_file(&link);
    #[cfg(unix)]
    if std::os::unix::fs::symlink(&runtime, &link).is_ok() {
        println!("cargo:rustc-link-search=native={}", dir.display());
    }
}
