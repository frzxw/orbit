fn main() -> std::io::Result<()> {
    println!("cargo:rerun-if-changed=assets/brand/orbit.ico");
    println!("cargo:rerun-if-changed=Cargo.toml");
    if std::env::var_os("CARGO_CFG_WINDOWS").is_some() {
        winresource::WindowsResource::new()
            .set_icon("assets/brand/orbit.ico")
            .set("ProductName", "Orbit")
            .set("FileDescription", "Orbit")
            .set("InternalName", "orbit")
            .set("OriginalFilename", "orbit.exe")
            .set("CompanyName", "Orbit contributors")
            .set("LegalCopyright", "Copyright (c) 2026 Orbit contributors")
            .set("Comments", env!("CARGO_PKG_DESCRIPTION"))
            .compile()?;
    }
    Ok(())
}
