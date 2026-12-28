use std::fs;
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::media::local_name;
use crate::{AppResult, Source};

const VERSION: u64 = 1;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Settings {
    pub library: Vec<Source>,
    #[serde(deserialize_with = "Option::deserialize")]
    pub active: Option<Source>,
    pub games: Vec<String>,
}

#[derive(Debug)]
pub struct RecoveredSettings {
    pub backup: PathBuf,
    reason: String,
}

impl std::fmt::Display for RecoveredSettings {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "Cấu hình không hợp lệ ({}). Đã giữ bản gốc tại {}",
            self.reason,
            self.backup.display()
        )
    }
}

impl std::error::Error for RecoveredSettings {}

impl Settings {
    pub fn path() -> AppResult<PathBuf> {
        let directory = |key| {
            std::env::var_os(key)
                .map(PathBuf::from)
                .filter(|p| p.is_absolute())
        };
        #[cfg(windows)]
        let base = directory("APPDATA").map(|dir| dir.join("LiveR"));
        #[cfg(target_os = "macos")]
        let base = directory("HOME").map(|dir| dir.join("Library/Application Support/LiveR"));
        #[cfg(target_os = "linux")]
        let base = directory("XDG_CONFIG_HOME")
            .or_else(|| directory("HOME").map(|dir| dir.join(".config")))
            .map(|dir| dir.join("liver"));
        Ok(base
            .ok_or("Không tìm thấy thư mục cấu hình người dùng")?
            .join("settings.json"))
    }

    pub fn load(path: &Path) -> AppResult<Self> {
        Self::read(path, |reason| {
            let mut backup = tempfile::Builder::new()
                .prefix("settings.corrupt-")
                .suffix(".json")
                .tempfile_in(path.parent().ok_or("Đường dẫn cấu hình không hợp lệ")?)?
                .into_temp_path();
            fs::rename(path, &backup)?;
            // The reserved name now holds the original, which must survive even on error.
            backup.disable_cleanup(true);
            Err(Box::new(RecoveredSettings {
                backup: backup.to_path_buf(),
                reason,
            }))
        })
    }

    fn read(path: &Path, invalid: impl FnOnce(String) -> AppResult<Self>) -> AppResult<Self> {
        let bytes = match fs::read(path) {
            Ok(bytes) => bytes,
            Err(error) if error.kind() == ErrorKind::NotFound => return Ok(Self::default()),
            Err(error) => return Err(format!("Không thể đọc {} ({error})", path.display()).into()),
        };
        let mut document: Value = match serde_json::from_slice(&bytes) {
            Ok(document) => document,
            Err(error) => return invalid(error.to_string()),
        };
        match document
            .as_object_mut()
            .and_then(|map| map.remove("version"))
        {
            Some(version) if version == VERSION => {}
            Some(version) if version.is_u64() => {
                return Err(format!(
                    "Không hỗ trợ cấu hình phiên bản {version} tại {}",
                    path.display()
                )
                .into());
            }
            _ => return invalid("thiếu hoặc sai phiên bản".into()),
        }
        let settings: Self = match serde_json::from_value(document) {
            Ok(settings) => settings,
            Err(error) => return invalid(error.to_string()),
        };
        if let Err(reason) = settings.validate() {
            return invalid(reason.into());
        }
        Ok(settings)
    }

    fn validate(&self) -> Result<(), &'static str> {
        if let Some(active) = &self.active
            && *active != Source::Scene
            && !self.library.contains(active)
        {
            return Err("tệp nền đã chọn không có trong thư viện");
        }
        for source in &self.library {
            let (Source::Gif(path) | Source::Video(path)) = source else {
                return Err("thư viện chỉ lưu tham chiếu tệp");
            };
            if path.as_os_str().is_empty()
                || path.as_os_str().as_encoded_bytes().contains(&0)
                || !local_name(path)
            {
                return Err("đường dẫn tệp cục bộ không hợp lệ");
            }
        }
        if self
            .games
            .iter()
            .any(|name| name.trim().is_empty() || name.contains('\0'))
        {
            return Err("định danh game không hợp lệ");
        }
        Ok(())
    }

    pub fn save(&self, path: &Path) -> AppResult<()> {
        self.validate()?;
        Self::read(path, |reason| {
            Err(format!("Cấu hình tại {} không hợp lệ ({reason})", path.display()).into())
        })?;
        let mut document = serde_json::to_value(self)?;
        document["version"] = VERSION.into();
        let directory = path.parent().ok_or("Đường dẫn cấu hình không hợp lệ")?;
        fs::create_dir_all(directory)?;
        let mut file = tempfile::NamedTempFile::new_in(directory)?;
        file.write_all(&serde_json::to_vec_pretty(&document)?)?;
        file.as_file().sync_all()?;
        file.persist(path)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_path_is_per_user() -> AppResult<()> {
        let path = Settings::path()?;
        assert!(path.is_absolute());
        #[cfg(windows)]
        assert_eq!(
            path,
            PathBuf::from(std::env::var_os("APPDATA").unwrap()).join("LiveR/settings.json")
        );
        #[cfg(target_os = "macos")]
        assert_eq!(
            path,
            PathBuf::from(std::env::var_os("HOME").unwrap())
                .join("Library/Application Support/LiveR/settings.json")
        );
        #[cfg(target_os = "linux")]
        assert!(path.ends_with("liver/settings.json"));
        Ok(())
    }

    #[test]
    fn first_run_and_replacement_preserve_references_to_missing_files() -> AppResult<()> {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("Cài đặt/settings.json");
        assert_eq!(Settings::load(&path)?, Settings::default());
        assert!(!path.exists());

        let gif = Source::Gif(dir.path().join("Mây trắng.gif"));
        let mut settings = Settings {
            library: vec![gif.clone(), Source::Video(dir.path().join("Hồ.mp4"))],
            active: Some(gif),
            games: vec!["Trò chơi.exe".into()],
        };
        settings.save(&path)?;
        assert_eq!(Settings::load(&path)?, settings);
        let json: serde_json::Value = serde_json::from_slice(&fs::read(&path)?)?;
        assert_eq!(json["version"], 1);

        settings.library.clear();
        settings.active = Some(Source::Scene);
        settings.save(&path)?;
        assert_eq!(Settings::load(&path)?, settings);
        assert_eq!(fs::read_dir(path.parent().unwrap())?.count(), 1);
        Ok(())
    }

    #[test]
    fn corrupt_files_have_separate_recoverable_backups() -> AppResult<()> {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("settings.json");
        let mut backups = Vec::new();
        for bytes in [
            b"{\xff".as_slice(),
            br#"{"library":[],"active":null,"games":[]}"#,
            br#"{"version":1,"library":[],"games":[]}"#,
            br#"{"version":1,"library":[],"active":{"Gif":"orphan.gif"},"games":[]}"#,
            br#"{"version":1,"library":["Scene"],"active":null,"games":[]}"#,
            br#"{"version":1,"library":[],"active":{"Gif":""},"games":[]}"#,
            br#"{"version":1,"library":[{"Video":"https://invalid.test/a.mp4"}],"active":null,"games":[]}"#,
            br#"{"version":1,"library":[],"active":null,"games":[" "]}"#,
        ] {
            fs::write(&path, bytes)?;
            let error = Settings::load(&path).unwrap_err();
            let recovered = error.downcast::<RecoveredSettings>()?;
            assert!(recovered.to_string().contains(&recovered.backup.display().to_string()));
            assert_eq!(Settings::load(&path)?, Settings::default());
            backups.push((recovered.backup, bytes));
        }
        for (backup, bytes) in backups {
            assert_eq!(fs::read(backup)?, bytes);
        }
        Ok(())
    }

    #[test]
    fn save_leaves_newly_corrupted_settings_at_the_original_path() -> AppResult<()> {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("settings.json");
        Settings::default().save(&path)?;
        let settings = Settings::load(&path)?;
        for broken in [
            b"{".as_slice(),
            br#"{"version":1,"library":[],"active":null,"games":[" "]}"#,
        ] {
            fs::write(&path, broken)?;
            let error = settings.save(&path).unwrap_err();
            assert_eq!(fs::read(&path)?, broken);
            assert!(!error.is::<RecoveredSettings>());
            assert_eq!(fs::read_dir(dir.path())?.count(), 1);
        }
        assert!(Settings::load(&path).unwrap_err().is::<RecoveredSettings>());
        Ok(())
    }

    #[test]
    fn unknown_versions_and_read_errors_are_left_in_place() -> AppResult<()> {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("settings.json");
        let future = br#"{"version":42,"new_schema":true}"#;
        fs::write(&path, future)?;
        let error = Settings::load(&path).unwrap_err();
        assert!(!error.is::<RecoveredSettings>());
        assert!(error.to_string().contains("42"));
        assert!(Settings::default().save(&path).is_err());
        assert_eq!(fs::read(&path)?, future);
        assert!(
            !Settings::load(dir.path())
                .unwrap_err()
                .is::<RecoveredSettings>()
        );
        assert_eq!(fs::read_dir(dir.path())?.count(), 1);
        Ok(())
    }

    #[cfg(windows)]
    #[test]
    fn locked_settings_survive_a_failed_replacement() -> AppResult<()> {
        use std::os::windows::fs::OpenOptionsExt;
        use windows_sys::Win32::Storage::FileSystem::FILE_SHARE_READ;

        let dir = tempfile::tempdir()?;
        let path = dir.path().join("settings.json");
        Settings::default().save(&path)?;
        let _guard = fs::File::options()
            .read(true)
            .share_mode(FILE_SHARE_READ)
            .open(&path)?;
        let replacement = Settings {
            active: Some(Source::Scene),
            ..Settings::default()
        };
        assert!(replacement.save(&path).is_err());
        assert_eq!(Settings::load(&path)?, Settings::default());
        assert_eq!(fs::read_dir(dir.path())?.count(), 1);
        Ok(())
    }

    #[test]
    fn active_files_must_be_in_the_library_before_saving() -> AppResult<()> {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("settings.json");
        let orphan = Settings {
            active: Some(Source::Video(dir.path().join("x.mp4"))),
            ..Settings::default()
        };
        assert!(orphan.save(&path).is_err());
        assert!(!path.exists());
        Ok(())
    }

    #[test]
    fn failed_save_does_not_replace_previous_file_or_leave_a_temp_file() -> AppResult<()> {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("settings.json");
        Settings::default().save(&path)?;
        let previous = fs::read(&path)?;
        let invalid = Settings {
            library: vec![Source::Scene],
            ..Settings::default()
        };
        assert!(invalid.save(&path).is_err());
        assert_eq!(fs::read(&path)?, previous);
        let blocked = dir.path().join("blocked");
        fs::create_dir(&blocked)?;
        assert!(Settings::default().save(&blocked).is_err());
        assert!(blocked.is_dir());
        assert_eq!(fs::read_dir(dir.path())?.count(), 2);
        Ok(())
    }
}
