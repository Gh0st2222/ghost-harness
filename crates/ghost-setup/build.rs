fn main() {
    println!("cargo:rerun-if-changed=assets");
    println!("cargo:rerun-if-changed=../../app/src-tauri/icons/icon.ico");
    let v = std::env::var("CARGO_PKG_VERSION").unwrap();
    let numbers = format!("VERSION_NUMBERS={},0", v.replace('.', ","));
    embed_resource::compile("assets/setup.rc", [numbers, format!("VERSION_TEXT=\"{v}\"")]).manifest_required().unwrap();

    // It runs on computers that don't have Microsoft's C++ runtime, so that is inside. The rest of the C library is part of Windows.
    for lib in ["msvcrt", "vcruntime", "libucrt"] {
        println!("cargo:rustc-link-arg-bins=/NODEFAULTLIB:{lib}.lib");
    }
    for lib in ["libcmt", "libvcruntime", "ucrt"] {
        println!("cargo:rustc-link-arg-bins=/DEFAULTLIB:{lib}.lib");
    }
    // Libraries come from Windows only, never from the downloads folder next to it.
    println!("cargo:rustc-link-arg-bins=/DEPENDENTLOADFLAG:0x800");
}
