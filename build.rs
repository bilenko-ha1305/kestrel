fn main() {
    // Embed the app icon in kestrel.exe (Explorer, taskbar, Alt+Tab).
    #[cfg(windows)]
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/kestrel.ico");
        res.compile().expect("embedding the Windows icon");
    }
    println!("cargo:rerun-if-changed=assets/kestrel.ico");
}
