fn main() {
    tauri_plugin::Builder::new(&["palette"])
        .android_path("android")
        .build();
}
