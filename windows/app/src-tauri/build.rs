fn main() {
    #[cfg(target_os = "macos")]
    {
        println!("cargo:rerun-if-changed=src/waveform.m");
        cc::Build::new()
            .file("src/waveform.m")
            .flag("-fobjc-arc")
            .compile("waveform");
        println!("cargo:rustc-link-lib=framework=CoreAudio");
        println!("cargo:rustc-link-lib=framework=AppKit");
    }
    tauri_build::build()
}
