fn main() {
    #[cfg(windows)]
    {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("../../assets/icon.ico");
        res.set("ProductName", "RustyPSA");
        res.set("FileDescription", "RustyPSA - Power System Analysis Suite");
        res.set("LegalCopyright", "Copyright (c) 2026 RustyPSA Contributors (MIT OR Apache-2.0)");
        let _ = res.compile();
    }
}
