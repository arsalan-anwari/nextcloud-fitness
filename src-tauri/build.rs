fn main() {
    // 16 KB pages: Tauri ignores .cargo/config.toml rustflags for Android targets.
    if std::env::var("TARGET").is_ok_and(|target| target == "aarch64-linux-android") {
        println!("cargo:rustc-link-arg=-Wl,-z,max-page-size=16384");
    }
    tauri_build::build();
}
