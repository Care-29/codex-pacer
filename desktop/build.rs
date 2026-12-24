fn main() {
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("macos") {
        println!("cargo:rerun-if-changed=native/lifecycle.h");
        println!("cargo:rerun-if-changed=native/lifecycle.m");
        println!("cargo:rerun-if-changed=native/notifications.m");
        println!("cargo:rustc-link-lib=framework=UserNotifications");
        cc::Build::new()
            .file("native/lifecycle.m")
            .file("native/power.m")
            .file("native/capsule.m")
            .file("native/notifications.m")
            .flag("-fobjc-arc")
            .flag("-fblocks")
            .compile("pacer_present");
        println!("cargo:rerun-if-changed=native/power.m");
        println!("cargo:rerun-if-changed=native/capsule.m");
        println!("cargo:rerun-if-changed=native/docking.h");
        println!("cargo:rustc-link-lib=framework=CoreGraphics");
        println!("cargo:rustc-link-lib=framework=IOKit");
        println!("cargo:rustc-link-lib=framework=AppKit");
        println!("cargo:rustc-link-lib=framework=QuartzCore");
    }
    tauri_build::build()
}
