fn main() -> std::io::Result<()> {
    println!("cargo:rerun-if-changed=assets/doroware.ico");
    winresource::WindowsResource::new()
        .set_icon("assets/doroware.ico")
        .set("ProductName", "Doropanion on Desktop")
        .set("FileDescription", "Doroware desktop companion for Windows")
        .set("InternalName", "Doroware")
        .set("OriginalFilename", "Doroware.exe")
        .compile()
}
