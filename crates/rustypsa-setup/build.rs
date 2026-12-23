fn main() {
    println!("cargo::rustc-check-cfg=cfg(has_embedded_app_exe)");

    let target = std::env::var("TARGET").unwrap_or_default();
    let profile = std::env::var("PROFILE").unwrap_or_else(|_| "release".to_string());
    let manifest_dir = std::path::PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap());
    let workspace_root = manifest_dir.join("../..");

    let target_exe = workspace_root.join("target").join(&target).join(&profile).join("rustypsa.exe");
    let default_exe = workspace_root.join("target").join(&profile).join("rustypsa.exe");
    let resolved = if target_exe.exists() {
        Some(target_exe)
    } else if default_exe.exists() {
        Some(default_exe)
    } else {
        None
    };

    if let Some(exe) = resolved {
        println!("cargo:rustc-cfg=has_embedded_app_exe");
        println!("cargo:rustc-env=RUSTYPSA_APP_EXE={}", exe.display());
        println!("cargo:rerun-if-changed={}", exe.display());
    }

    #[cfg(windows)]
    {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("../../assets/icon.ico");
        res.set("ProductName", "RustyPSA Setup");
        res.set("FileDescription", "RustyPSA Modern Installer & Updater");
        let _ = res.compile();
    }
}
