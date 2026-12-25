fn main() {
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("app.ico");
        // Windows shows FileDescription as the app name (Task Manager, dialogs).
        res.set("ProductName", "PadBridge");
        res.set("FileDescription", "PadBridge");
        res.set("InternalName", "padbridge");
        res.set("OriginalFilename", "padbridge.exe");
        res.compile().expect("failed to embed Windows resources");
    }
}
