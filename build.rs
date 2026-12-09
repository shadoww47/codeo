//! Windows: embed the Codeo icon in codeo.exe. Never fails the build (a missing icon only warns).
fn main() {
    println!("cargo:rerun-if-changed=assets/codeo.ico");
    println!("cargo:rerun-if-changed=build.rs");
    #[cfg(windows)]
    {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/codeo.ico");
        res.set("ProductName", "Codeo");
        res.set("FileDescription", "Codeo - AI terminal chat and reverse-engineering toolkit");
        if let Err(e) = res.compile() {
            println!("cargo:warning=could not embed the Windows icon: {e}");
        }
    }
}
