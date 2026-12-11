fn main() {
    embed_firmware();
    tauri_build::build()
}

/// The Sovereign Gate firmware the app hands to boards with an older one: `firmware/dist/
/// sovereign-gate.bin`, an app image made by `espflash save-image` (the release workflow builds it
/// from the same commit). Without it the app is built without firmware and updates no boards.
fn embed_firmware() {
    let src = std::path::Path::new("../firmware/dist/sovereign-gate.bin");
    println!("cargo:rerun-if-changed={}", src.display());
    let out = std::path::Path::new(&std::env::var("OUT_DIR").unwrap()).join("sovereign-gate.bin");
    std::fs::write(out, std::fs::read(src).unwrap_or_default()).unwrap();
}
