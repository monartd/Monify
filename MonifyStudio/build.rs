fn main() {
    println!("cargo:rustc-check-cfg=cfg(monify_integration)");
    println!("cargo:rustc-check-cfg=cfg(monify_installer)");
    println!("cargo:rerun-if-env-changed=MONIFY_PAYLOAD");
    if let Some(payload) = std::env::var_os("MONIFY_PAYLOAD") {
        println!("cargo:rustc-cfg=monify_installer");
        println!(
            "cargo:rerun-if-changed={}",
            std::path::Path::new(&payload).display()
        );
    }
    if std::env::var("TARGET").as_deref() == Ok("x86_64-pc-windows-gnu") {
        println!("cargo:rerun-if-changed=windows/Monify.ico");
        println!("cargo:rerun-if-changed=windows/monify.rc");
        let out = std::path::PathBuf::from(std::env::var_os("OUT_DIR").unwrap()).join("icon.o");
        assert!(
            std::process::Command::new("x86_64-w64-mingw32-windres")
                .args(["windows/monify.rc", "-O", "coff", "-o"])
                .arg(&out)
                .status()
                .expect("MinGW windres")
                .success()
        );
        println!("cargo:rustc-link-arg={}", out.display());
    }
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("macos") {
        println!("cargo:rerun-if-changed=src/mac.m");
        println!("cargo:rerun-if-changed=src/output.m");
        println!("cargo:rustc-link-lib=framework=CoreAudio");
        println!("cargo:rustc-link-lib=framework=WebKit");
        println!("cargo:rustc-link-lib=framework=AppKit");
        cc::Build::new()
            .file("src/mac.m")
            .file("src/output.m")
            .flag("-fobjc-arc")
            .flag("-fblocks")
            .flag("-mmacosx-version-min=12.0")
            .compile("monify_mac");
    }
}
