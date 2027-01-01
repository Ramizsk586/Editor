fn main() {
    println!("cargo:rerun-if-changed=src/build.rs");
    println!("cargo:rerun-if-changed=assets/icon.ico");
    println!("cargo:rerun-if-changed=assets/icon_32.rgba");
    if std::env::var_os("CARGO_CFG_WINDOWS").is_some() {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/icon.ico");
        res.set("ProductName", "Rusty Coder");
        res.set("FileDescription", "Rusty Coder");
        res.set("OriginalFilename", "Rusty Coder.exe");
        res.set("InternalName", "Rusty Coder");
        res.compile().expect("Failed to compile Windows resources");
    }
}
