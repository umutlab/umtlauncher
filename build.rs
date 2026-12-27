fn main() {
    // Libraries linked at build time are searched in System32 only.
    println!("cargo:rustc-link-arg-bins=/DEPENDENTLOADFLAG:0x800");
    println!("cargo:rerun-if-changed=assets/icon.ico");
    winresource::WindowsResource::new()
        .set_icon("assets/icon.ico")
        .set("ProductName", "UMTLAUNCHER")
        .set("FileDescription", "UMTLAUNCHER")
        .compile()
        .expect("Windows resource compilation failed");
}
