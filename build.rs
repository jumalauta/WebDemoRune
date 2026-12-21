fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=packaging/icon.ico");

    // The x86_64 macOS SDK autolinks Swift overlays (libswiftCoreMedia via AVFoundation, which
    // full-runtime Rune links) as @rpath dylibs; the OS ships them in /usr/lib/swift.
    let os = std::env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    if os == "macos" {
        println!("cargo:rustc-link-arg=-Wl,-rpath,/usr/lib/swift");
    }

    // Windows: the Jumalauta fist as the executable's icon (resource 1, which the player window
    // also loads). Only a Windows host has the resource compiler, so cross checks skip it.
    if os == "windows" && cfg!(windows) {
        let manifest = std::env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR");
        let ico = std::path::Path::new(&manifest).join("packaging").join("icon.ico");
        let rc = std::path::Path::new(&std::env::var("OUT_DIR").expect("OUT_DIR")).join("webdemorune.rc");
        let line = format!("1 ICON \"{}\"\n", ico.display().to_string().replace('\\', "\\\\"));
        std::fs::write(&rc, line).expect("write webdemorune.rc");
        embed_resource::compile(&rc, embed_resource::NONE).manifest_optional().expect("embed the icon");
    }
}
