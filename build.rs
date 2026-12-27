fn main() {
    // Only Windows needs a build step: put packaging/icon.ico into the .exe resources.
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        #[cfg(windows)]
        {
            let mut res = winresource::WindowsResource::new();
            res.set_icon("packaging/icon.ico");
            res.set("ProductName", "Apirils");
            res.set("FileDescription", "Apirils");
            res.compile().expect("embedding the Windows icon");
        }
    }
    println!("cargo:rerun-if-changed=packaging/icon.ico");
}
