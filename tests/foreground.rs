use liver::desktop::{DesktopEvent, ForegroundWindow, Rect, foreground_matrix};

fn target() -> Rect {
    // Physical desktop coordinates after a 150% scale can have a negative origin.
    Rect::new(-1920.0, 0.0, 1920.0, 1080.0)
}

fn window(frame: Rect, app_id: &str) -> ForegroundWindow {
    ForegroundWindow {
        frame,
        app_id: Some(app_id.into()),
        is_desktop: false,
        is_liver: false,
        fullscreen: false,
    }
}

#[test]
fn work_area_window_does_not_cover_negative_origin_target() {
    let event = foreground_matrix(
        target(),
        Some(window(
            Rect::new(-1920.0, 0.0, 1920.0, 1040.0),
            "editor.exe",
        )),
        &["game.exe".into()],
    );
    assert_eq!(
        event,
        DesktopEvent::Foreground {
            covers_target: false,
            app_id: Some("editor.exe".into()),
        }
    );
}

#[test]
fn full_screen_window_covers_target() {
    let event = foreground_matrix(
        target(),
        Some(window(Rect::new(-1920.0, 0.0, 1920.0, 1080.0), "movie.exe")),
        &[],
    );
    assert_eq!(
        event,
        DesktopEvent::Foreground {
            covers_target: true,
            app_id: Some("movie.exe".into()),
        }
    );
}

#[test]
fn listed_game_pauses_even_when_windowed() {
    let event = foreground_matrix(
        target(),
        Some(window(Rect::new(-1800.0, 40.0, 800.0, 600.0), "game.exe")),
        &["game.exe".into()],
    );
    assert!(matches!(
        &event,
        DesktopEvent::Foreground {
            covers_target: false,
            ..
        }
    ));
    assert!(event.pauses_for(&["game.exe".into()]));
}

#[test]
fn desktop_window_is_ignored() {
    let mut desktop = window(target(), "desktop");
    desktop.is_desktop = true;
    assert_eq!(
        foreground_matrix(target(), Some(desktop), &[]),
        DesktopEvent::TargetReady
    );
}

#[test]
fn missing_window_is_target_ready_until_native_reports_loss() {
    assert_eq!(
        foreground_matrix(target(), None, &[]),
        DesktopEvent::TargetReady
    );
}
