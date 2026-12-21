fn main() {
    #[cfg(windows)]
    {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("../../assets/icon.ico");
        res.set("ProductName", "RustyPSA Setup");
        res.set("FileDescription", "RustyPSA Modern Installer & Updater");
        let _ = res.compile();
    }
}
