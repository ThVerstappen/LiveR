use std::fs;
use std::path::Path;

use liver::{App, AppResult, Command, Settings, Source};

#[test]
fn decoder_error_after_first_frame_restores_only_a_known_good_source() -> AppResult<()> {
    let temp = tempfile::tempdir()?;
    let path = temp.path().join("settings.json");
    let mut app = App::open(&path)?;
    app.dispatch(Command::Apply)?;
    app.desktop_presented()?;
    let b = Source::Gif(Path::new("tests/fixtures/late-error.gif").canonicalize()?);
    app.dispatch(Command::Preview(b.clone()))?;
    app.dispatch(Command::Apply)?;
    app.desktop_presented()?;
    app.playback_failed("Khung GIF thứ hai bị lỗi".into())?;
    assert_eq!(app.pending(), Some(&Source::Scene));
    assert_eq!(Settings::load(&path)?.active, Some(b.clone()));
    app.desktop_presented()?;
    assert_eq!(Settings::load(&path)?.active, Some(Source::Scene));
    assert!(app.problem(&b).is_some());
    app.playback_failed("Không thể phát".into())?;
    assert!(
        app.playing().is_none(),
        "a failed source must not become the fallback again"
    );
    Ok(())
}

fn copy_gif(directory: &Path, name: &str) -> Source {
    let path = directory.join(name);
    fs::copy("tests/fixtures/transparent.gif", &path).unwrap();
    Source::Gif(path)
}

#[test]
fn restore_last_good() -> AppResult<()> {
    let temp = tempfile::tempdir()?;
    let dir = temp.path().join("Thư viện của tôi");
    fs::create_dir(&dir)?;
    let path = dir.join("settings.json");
    let a = copy_gif(&dir, "Đà Nẵng.gif");
    let b = copy_gif(&dir, "Hồ Gươm.gif");
    let mut app = App::open(&path)?;
    app.dispatch(Command::Preview(a.clone()))?;
    app.dispatch(Command::Apply)?;
    assert_eq!(Settings::load(&path)?.active, None);
    app.desktop_presented()?;
    app.dispatch(Command::Preview(b))?;
    assert_eq!(Settings::load(&path)?.active, Some(a.clone()));
    app.dispatch(Command::CancelPreview)?;
    assert_eq!(app.playing(), Some(&a));
    let broken = Source::Video(Path::new("tests/fixtures/invalid.mp4").canonicalize()?);
    assert!(app.dispatch(Command::Preview(broken)).is_err());
    assert_eq!(app.playing(), Some(&a));
    app.dispatch(Command::Quit)?;
    assert!(app.playing().is_none());
    let reopened = App::open(&path)?;
    assert_eq!(reopened.playing(), Some(&a));
    let settings = Settings::load(&path)?;
    assert_eq!(settings.active, Some(a));
    Ok(())
}

#[test]
fn missing_wallpaper_waits_for_relink_and_removal_only_forgets_the_reference() -> AppResult<()> {
    let temp = tempfile::tempdir()?;
    let path = temp.path().join("settings.json");
    let a = copy_gif(temp.path(), "Mây.gif");
    let mut app = App::open(&path)?;
    app.dispatch(Command::Preview(a.clone()))?;
    app.dispatch(Command::Apply)?;
    app.desktop_presented()?;
    drop(app);
    let moved = temp.path().join("Nắng.gif");
    fs::rename(temp.path().join("Mây.gif"), &moved)?;
    let bytes = fs::read(&moved)?;
    let mut app = App::open(&path)?;
    assert!(app.playing().is_none());
    assert!(app.problem(&a).is_some());
    assert_eq!(app.settings().active.as_ref(), Some(&a));
    let new = Source::Gif(moved.clone());
    app.relink(&a, new.clone())?;
    assert_eq!(Settings::load(&path)?.active, Some(a));
    app.desktop_presented()?;
    assert_eq!(Settings::load(&path)?.active.as_ref(), Some(&new));
    assert_eq!(
        app.settings().library.as_slice(),
        std::slice::from_ref(&new)
    );
    app.remove(&new)?;
    assert!(app.playing().is_none());
    assert_eq!(Settings::load(&path)?, Settings::default());
    assert_eq!(fs::read(moved)?, bytes);
    Ok(())
}

#[test]
fn hide_cancels_preview_and_show_keeps_pause_and_games() -> AppResult<()> {
    let temp = tempfile::tempdir()?;
    let path = temp.path().join("settings.json");
    let mut app = App::open(&path)?;
    app.dispatch(Command::Apply)?;
    app.desktop_presented()?;
    app.dispatch(Command::SetGames(vec!["Game thử.exe".into()]))?;
    app.dispatch(Command::SetManualPause(true))?;
    app.dispatch(Command::Preview(copy_gif(temp.path(), "B.gif")))?;
    app.dispatch(Command::HideManager)?;
    assert!(!app.manager_visible());
    assert_eq!(app.playing(), Some(&Source::Scene));
    assert!(app.preview().is_none());
    app.dispatch(Command::ShowManager)?;
    assert!(app.manager_visible());
    assert!(app.manual_pause());
    assert_eq!(Settings::load(&path)?.games, ["Game thử.exe"]);
    Ok(())
}

#[test]
fn failed_save_after_presentation_restores_previous_player() -> AppResult<()> {
    let temp = tempfile::tempdir()?;
    let path = temp.path().join("settings.json");
    let mut app = App::open(&path)?;
    app.dispatch(Command::Apply)?;
    app.desktop_presented()?;
    app.dispatch(Command::Preview(copy_gif(temp.path(), "B.gif")))?;
    app.dispatch(Command::Apply)?;
    let saved = temp.path().join("saved.json");
    fs::rename(&path, &saved)?;
    fs::create_dir(&path)?;
    assert!(app.desktop_presented().is_err());
    assert_eq!(app.settings().active, Some(Source::Scene));
    assert_eq!(app.playing(), Some(&Source::Scene));
    assert_eq!(Settings::load(&saved)?.active, Some(Source::Scene));
    Ok(())
}

#[test]
fn corrupt_json_is_preserved_and_does_not_cover_the_desktop() -> AppResult<()> {
    let temp = tempfile::tempdir()?;
    let path = temp.path().join("settings.json");
    let broken = br#"{"version":1,"library":["#;
    fs::write(&path, broken)?;
    let app = App::open(&path)?;
    assert!(app.playing().is_none());
    assert!(app.warning().is_some());
    assert!(fs::read_dir(temp.path())?.any(|entry| {
        let path = entry.unwrap().path();
        path.file_name().unwrap() != "settings.json" && fs::read(path).unwrap() == broken
    }));
    Ok(())
}

#[test]
fn thirty_applies_keep_one_player_and_last_good_settings() -> AppResult<()> {
    let temp = tempfile::tempdir()?;
    let path = temp.path().join("settings.json");
    let mut app = App::open(&path)?;
    app.dispatch(Command::Apply)?;
    app.desktop_presented()?;
    let a = copy_gif(temp.path(), "A.gif");
    let b = copy_gif(temp.path(), "B.gif");
    app.add(a.clone())?;
    app.add(b.clone())?;
    for index in 0..30 {
        let source = if index % 2 == 0 { &a } else { &b };
        app.select(source.clone())?;
        app.dispatch(Command::Preview(source.clone()))?;
        assert_eq!(app.playing(), Some(source));
        app.dispatch(Command::Apply)?;
        assert_eq!(app.playing(), Some(source));
        app.desktop_presented()?;
        assert_eq!(app.settings().active.as_ref(), Some(source));
    }
    assert_eq!(Settings::load(&path)?.active, Some(b));
    Ok(())
}
