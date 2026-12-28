use std::path::{Path, PathBuf};

use crate::AppResult;

pub(super) fn resolve(path: &Path) -> AppResult<PathBuf> {
    if !local_name(path) {
        return Err("network and device paths are unsupported".into());
    }
    #[cfg(windows)]
    let path = check_links(std::path::absolute(path)?, 32)?;
    let path = path.canonicalize()?;
    if !local_filesystem(&path)? {
        return Err("expected a local filesystem".into());
    }
    if !path.metadata()?.is_file() {
        return Err("expected a regular file".into());
    }
    Ok(path)
}

pub(crate) fn local_name(path: &Path) -> bool {
    #[cfg(windows)]
    if let Some(std::path::Component::Prefix(prefix)) = path.components().next() {
        use std::path::Prefix;
        return matches!(prefix.kind(), Prefix::Disk(_) | Prefix::VerbatimDisk(_));
    }
    let name = path.to_string_lossy();
    !name.contains(":/") && !matches!(name.as_bytes(), [b'/' | b'\\', b'/' | b'\\', ..])
}

#[cfg(windows)]
fn check_links(path: PathBuf, remaining: u8) -> AppResult<PathBuf> {
    use std::os::windows::fs::MetadataExt;
    use windows_sys::Win32::Storage::FileSystem::FILE_ATTRIBUTE_REPARSE_POINT;

    if remaining == 0 || !local_filesystem(&path)? {
        return Err("expected a local drive without a link cycle".into());
    }
    // Inspect each link before canonicalize can follow it onto a share.
    let mut prefix = PathBuf::new();
    let mut parts = path.components();
    while let Some(part) = parts.next() {
        prefix.push(part);
        if matches!(part, std::path::Component::Normal(_))
            && prefix.symlink_metadata()?.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0
        {
            let mut target = prefix.with_file_name(prefix.read_link()?);
            target.extend(parts);
            return check_links(std::path::absolute(target)?, remaining - 1);
        }
    }
    Ok(path)
}

#[cfg(windows)]
fn local_filesystem(path: &Path) -> AppResult<bool> {
    use std::path::{Component, Prefix};
    use windows_sys::Win32::Storage::FileSystem::GetDriveTypeW;
    use windows_sys::Win32::System::WindowsProgramming::{
        DRIVE_CDROM, DRIVE_FIXED, DRIVE_RAMDISK, DRIVE_REMOVABLE,
    };

    let Some(Component::Prefix(prefix)) = path.components().next() else {
        return Ok(false);
    };
    let (Prefix::Disk(letter) | Prefix::VerbatimDisk(letter)) = prefix.kind() else {
        return Ok(false);
    };
    let root = [u16::from(letter), b':' as u16, b'\\' as u16, 0];
    // SAFETY: root is a NUL-terminated drive root valid for the call.
    let kind = unsafe { GetDriveTypeW(root.as_ptr()) };
    Ok(matches!(
        kind,
        DRIVE_FIXED | DRIVE_REMOVABLE | DRIVE_CDROM | DRIVE_RAMDISK
    ))
}

#[cfg(target_os = "macos")]
fn local_filesystem(path: &Path) -> AppResult<bool> {
    use std::ffi::CString;
    use std::mem::MaybeUninit;
    use std::os::unix::ffi::OsStrExt;

    let name = CString::new(path.as_os_str().as_bytes())?;
    let mut info = MaybeUninit::uninit();
    // SAFETY: name is NUL-terminated and statfs initializes info on success.
    if unsafe { libc::statfs(name.as_ptr(), info.as_mut_ptr()) } != 0 {
        return Err(std::io::Error::last_os_error().into());
    }
    // SAFETY: statfs succeeded.
    Ok(unsafe { info.assume_init() }.f_flags & libc::MNT_LOCAL as u32 != 0)
}

#[cfg(target_os = "linux")]
fn local_filesystem(path: &Path) -> AppResult<bool> {
    use rustix::fs::{AtFlags, CWD, StatxFlags, statx};

    let info = statx(CWD, path, AtFlags::empty(), StatxFlags::MNT_ID)?;
    let mounts = std::fs::read("/proc/self/mountinfo")?;
    Ok(info.stx_mask & StatxFlags::MNT_ID.bits() != 0
        && local_mount(&String::from_utf8_lossy(&mounts), info.stx_mnt_id))
}

#[cfg(any(target_os = "linux", test))]
fn local_mount(mounts: &str, id: u64) -> bool {
    let prefix = format!("{id} ");
    let kind = mounts
        .lines()
        .find(|line| line.starts_with(&prefix))
        .and_then(|line| line.split_once(" - "))
        .and_then(|(_, fields)| fields.split_ascii_whitespace().next());
    // Linux has no MNT_LOCAL. Unknown and generic FUSE mounts may be network-backed.
    const LOCAL: &[&str] = &[
        "ext2",
        "ext3",
        "ext4",
        "xfs",
        "btrfs",
        "bcachefs",
        "f2fs",
        "zfs",
        "tmpfs",
        "ramfs",
        "overlay",
        "squashfs",
        "iso9660",
        "udf",
        "vfat",
        "msdos",
        "exfat",
        "ntfs",
        "ntfs3",
        "fuseblk",
        "fuse.ntfs-3g",
        "fuse.exfat",
        "fuse.gocryptfs",
        "fuse.encfs",
    ];
    kind.is_some_and(|fs| LOCAL.contains(&fs))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_a_relative_file_and_accepts_its_canonical_name() {
        let path = Path::new("Cargo.toml");
        let canonical = path.canonicalize().unwrap();
        assert_eq!(resolve(path).unwrap(), canonical);
        assert_eq!(resolve(&canonical).unwrap(), canonical);
        assert!(resolve(Path::new(".")).is_err());
    }

    #[test]
    fn rejects_urls_network_and_device_names_before_lookup() {
        for name in [
            "https://example.invalid/video.mp4",
            "file:///tmp/video.mp4",
            "file:/tmp/video.mp4",
            "smb:/share/video.mp4",
            "//host/share/file",
            r"\\host\share\file",
            r"/\host\share\file",
            r"\/host/share/file",
            r"\\?\UNC\host\share\file",
            r"\\.\pipe\name",
            r"\\?\GLOBALROOT\Device\Harddisk0",
        ] {
            assert!(!local_name(Path::new(name)), "{name}");
        }
    }

    #[test]
    fn checks_the_exact_mount_and_rejects_remote_and_unknown_mounts() {
        let mounts =
            "42 1 8:0 / / rw shared:1 - ext4 /dev/sda rw\n4 42 0:9 / /mnt rw - nfs4 host:/share rw";
        assert!(local_mount(mounts, 42));
        assert!(!local_mount(mounts, 4));
        assert!(!local_mount(mounts, 99));
        for fs in [
            "nfs",
            "cifs",
            "smb3",
            "9p",
            "ceph",
            "fuse.sshfs",
            "fuse.rclone",
            "fuse.gvfsd-fuse",
        ] {
            assert!(
                !local_mount(&format!("5 1 0:1 / /mnt rw - {fs} src rw"), 5),
                "{fs}"
            );
        }
        assert!(local_mount("5 1 0:1 / /mnt rw - fuseblk /dev/sdb1 rw", 5));
        assert!(!local_mount("5 1 0:1 / /mnt rw - fuse src rw", 5));
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn rejects_a_fifo_without_opening_it() {
        use rustix::fs::{CWD, Mode, mkfifoat};

        let fifo = std::env::temp_dir().join(format!("liver-{}.fifo", std::process::id()));
        mkfifoat(CWD, &fifo, Mode::RUSR | Mode::WUSR).unwrap();
        let result = resolve(&fifo);
        std::fs::remove_file(fifo).unwrap();
        assert!(result.is_err());
    }

    #[cfg(unix)]
    #[test]
    fn rejects_character_devices() {
        assert!(resolve(Path::new("/dev/null")).is_err());
    }
}
