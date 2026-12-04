//! Windows: embed the Kryptx icon in kryptx.exe. Never fails the build (a missing icon only warns).
fn main() {
    println!("cargo:rerun-if-changed=assets/kryptx.ico");
    println!("cargo:rerun-if-changed=build.rs");
    #[cfg(windows)]
    {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/kryptx.ico");
        res.set("ProductName", "Kryptx");
        res.set("FileDescription", "Kryptx - AI terminal chat and reverse-engineering toolkit");
        if let Err(e) = res.compile() {
            println!("cargo:warning=could not embed the Windows icon: {e}");
        }
    }
}
