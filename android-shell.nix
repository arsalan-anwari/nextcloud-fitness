{
  pkgs ? import <nixpkgs> {
    config = {
      allowUnfree = true;
      android_sdk.accept_license = true;
    };
  },
}:
let
  ndk = "28.2.13676358";
  buildTools = "36.0.0";
  rustTarget = "aarch64-linux-android";
  android = pkgs.androidenv.composeAndroidPackages {
    platformVersions = [
      "36"
      "37.0"
    ];
    buildToolsVersions = [ buildTools ];
    includeNDK = true;
    ndkVersions = [ ndk ];
    includeCmake = false;
    includeEmulator = false;
    includeSystemImages = false;
  };
  sdk = "${android.androidsdk}/libexec/android-sdk";
in
pkgs.mkShell {
  packages = [
    android.platform-tools
    pkgs.jdk17
    pkgs.rustup
  ];
  JAVA_HOME = pkgs.jdk17.home;
  ANDROID_HOME = sdk;
  NDK_HOME = "${sdk}/ndk/${ndk}";
  RUSTUP_TOOLCHAIN = "stable";
  # The Tauri CLI from npm loads liblzma, which NixOS has in no default path.
  LD_LIBRARY_PATH = pkgs.lib.makeLibraryPath [ pkgs.xz ];
  # Gradle otherwise downloads an aapt2 that is not built for NixOS.
  shellHook = ''
    export GRADLE_OPTS="$GRADLE_OPTS -Dorg.gradle.project.android.aapt2FromMavenOverride=${sdk}/build-tools/${buildTools}/aapt2"
    export RUSTUP_HOME="''${XDG_CACHE_HOME:-$HOME/.cache}/nextcloud-fitness/rustup"
    rustup target list --installed 2>/dev/null | grep -qx ${rustTarget} ||
      rustup toolchain install stable --profile minimal --target ${rustTarget}
  '';
}
