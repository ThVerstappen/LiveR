fn main() {
    println!("cargo::rerun-if-changed=assets/windows.manifest");
    if std::env::var("TARGET").unwrap().ends_with("-windows-msvc") {
        // Explorer requires an OS-aware manifest for WS_EX_LAYERED on a child HWND.
        let root = env!("CARGO_MANIFEST_DIR");
        println!("cargo::rustc-link-arg=/MANIFEST:EMBED");
        println!("cargo::rustc-link-arg=/MANIFESTINPUT:{root}/assets/windows.manifest");
    }
}
