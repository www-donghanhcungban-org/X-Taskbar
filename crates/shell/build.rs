//! Gives the program its icon, its manifest and what Explorer says about it.
fn main() {
    println!("cargo:rerun-if-changed=res");
    let mut r = winresource::WindowsResource::new();
    r.set_icon("res/x-taskbar.ico")
        .set_manifest_file("res/x-taskbar.manifest")
        .set("ProductName", "X-Taskbar")
        .set("FileDescription", "X-Taskbar")
        .set("CompanyName", "X-Taskbar contributors")
        .set("OriginalFilename", "x-taskbar.exe")
        .set("InternalName", "x-taskbar")
        .set("LegalCopyright", "Smooth and X-Taskbar contributors, GPL-3.0");
    if let Err(e) = r.compile() {
        // The program works without it, for those who build without the resource compiler.
        println!("cargo:warning=no icon: {e}");
    }
}
