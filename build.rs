//! Windows gives the main thread 1 MiB of stack, which the commands of a debug build
//! do not fit in; Linux gives it 8 MiB. The window needs the main thread, so another
//! one with more is no way out.

use std::env::var;

const STACK: u32 = 8 * 1024 * 1024;

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    if var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    // The icon in Explorer and of the shortcuts
    embed_resource::compile_for("assets/windows/rml.rc", ["rml"], embed_resource::NONE)
        .manifest_required()
        .unwrap();
    if var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc") {
        println!("cargo:rustc-link-arg-bins=/STACK:{STACK}");
    } else {
        println!("cargo:rustc-link-arg-bins=-Wl,--stack,{STACK}");
    }
}
