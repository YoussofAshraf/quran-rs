// Embeds the app icon in the Windows executable. Nothing to do elsewhere.
fn main() {
    println!("cargo:rerun-if-changed=packaging/icons/quran.ico");
    #[cfg(windows)]
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("packaging/icons/quran.ico");
        if let Err(e) = res.compile() {
            println!("cargo:warning=could not embed the icon: {e}");
        }
    }
}
