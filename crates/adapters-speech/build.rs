//! ONNX Runtime's prebuilt static library (via `ort`) uses `@available`
//! checks, which call `___isPlatformVersionAtLeast` from clang's runtime.
//! rustc does not link that runtime, so link it here (macOS only).

use std::process::Command;

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("macos") {
        return;
    }
    let out = Command::new("clang")
        .arg("--print-runtime-dir")
        .output()
        .expect("clang (Xcode command line tools) is needed to link ONNX Runtime");
    let dir = String::from_utf8(out.stdout).expect("utf-8 path");
    println!("cargo:rustc-link-search=native={}", dir.trim());
    println!("cargo:rustc-link-lib=static=clang_rt.osx");
}
