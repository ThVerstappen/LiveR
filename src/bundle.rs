//! Keep the private GStreamer runtime separate from installed SDKs and their plugin caches.
use std::{env, io, path::PathBuf};

#[cfg(windows)]
pub fn configure() -> io::Result<()> {
    let exe = env::current_exe()?;
    let Some(bin) = exe.parent() else {
        return Ok(());
    };
    let scanner = bin.join("gst-plugin-scanner.exe");
    let root = bin.parent().unwrap_or(bin);
    if !scanner.is_file() {
        if bin.ends_with("bin") && root.join("THIRD_PARTY_NOTICES.md").is_file() {
            return Err(io::Error::new(
                io::ErrorKind::NotFound,
                "Thiếu gst-plugin-scanner.exe trong bộ chạy. Hãy cài lại LiveR.",
            ));
        }
        return Ok(());
    }
    let plugins = root.join("lib/gstreamer-1.0");
    let cache = env::var_os("LOCALAPPDATA").ok_or(io::ErrorKind::NotFound)?;
    let registry = PathBuf::from(cache).join("LiveR/gst-x64.bin");
    // SAFETY: Windows synchronizes its process environment. This runs before GStreamer init.
    unsafe {
        env::set_var("GST_PLUGIN_SYSTEM_PATH_1_0", plugins);
        env::set_var("GST_PLUGIN_PATH_1_0", "");
        env::set_var("GST_PLUGIN_SCANNER_1_0", scanner);
        env::set_var("GST_REGISTRY_1_0", registry);
    }
    Ok(())
}

#[cfg(target_os = "macos")]
pub fn configure() -> io::Result<()> {
    use std::{os::unix::process::CommandExt, process::Command};

    let exe = env::current_exe()?;
    let Some(contents) = exe.parent().and_then(|p| p.parent()) else {
        return Ok(());
    };
    if !exe.ends_with("Contents/MacOS/liver") || !contents.join("Info.plist").is_file() {
        return Ok(());
    }
    let home = env::var_os("HOME").ok_or(io::ErrorKind::NotFound)?;
    let registry = PathBuf::from(home).join("Library/Caches/app.liver.desktop/gst-arm64.bin");
    let vars = [
        ("GST_PLUGIN_SYSTEM_PATH_1_0", contents.join("PlugIns")),
        ("GST_PLUGIN_PATH_1_0", PathBuf::new()),
        (
            "GST_PLUGIN_SCANNER_1_0",
            contents.join("Helpers/gst-plugin-scanner"),
        ),
        ("GST_REGISTRY_1_0", registry),
        ("ORC_CODE", PathBuf::from("backup")),
    ];
    // exec preserves the PID without mutating the environment of other threads on Unix.
    if vars
        .iter()
        .any(|(k, v)| env::var_os(k).as_deref() != Some(v.as_os_str()))
    {
        return Err(Command::new(exe)
            .args(env::args_os().skip(1))
            .envs(vars)
            .exec());
    }
    Ok(())
}
