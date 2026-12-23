fn main() {
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("macos") {
        println!("cargo:rerun-if-changed=native/lifecycle.h");
        println!("cargo:rerun-if-changed=native/lifecycle.m");
        cc::Build::new()
            .file("native/lifecycle.m")
            .flag("-fobjc-arc")
            .flag("-fblocks")
            .compile("pacer_present");
        println!("cargo:rustc-link-lib=framework=AppKit");
    }
    tauri_build::build()
}
