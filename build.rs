fn main() {
    // The x86_64 macOS SDK autolinks Swift overlays (libswiftCoreMedia via AVFoundation, which
    // full-runtime Rune links) as @rpath dylibs; the OS ships them in /usr/lib/swift.
    let os = std::env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    if os == "macos" {
        println!("cargo:rustc-link-arg=-Wl,-rpath,/usr/lib/swift");
    }
}
