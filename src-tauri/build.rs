fn main() {
    // `theme` is the one command, and only Svirka's own pages may call it (capabilities/svirka.json)
    tauri_build::try_build(
        tauri_build::Attributes::new().app_manifest(tauri_build::AppManifest::new().commands(&["theme"])),
    )
    .expect("tauri build script");
}
