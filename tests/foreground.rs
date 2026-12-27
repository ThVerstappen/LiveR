use liver::{DesktopEvent, Pause, desktop::Rect};

#[test]
fn foreground_matrix() {
    // A 1280 × 720 logical display, to the left of the primary at 150% DPI.
    let scale = 1.5;
    let target = Rect::new(-1280. * scale, -120. * scale, 1280. * scale, 720. * scale);
    let window = Rect::new(-1800., -140., 800., 600.);
    let apps = ["liver-test-game".into()];
    let cases = [
        (
            "work area",
            Some(Rect::new(-1920., -180., 1920., 1020.)),
            Some("editor"),
            false,
            false,
        ),
        ("ordinary", Some(window), Some("other"), false, false),
        ("fullscreen", Some(target), Some("movie"), true, false),
        ("missing identifier", Some(target), None, true, false),
        (
            "windowed game",
            Some(window),
            Some("liver-test-game"),
            false,
            true,
        ),
        (
            "listed fullscreen",
            Some(target),
            Some("liver-test-game"),
            true,
            true,
        ),
        ("desktop or LiveR", None, None, false, false),
        (
            "another display",
            Some(Rect::new(0., 0., 1920., 1080.)),
            Some("movie"),
            false,
            false,
        ),
        (
            "offset one pixel",
            Some(Rect::new(-1921., -180., 1920., 1080.)),
            None,
            false,
            false,
        ),
        (
            "overscan",
            Some(Rect::new(-2000., -190., 2100., 1200.)),
            None,
            true,
            false,
        ),
    ];
    let mut pause = Pause::default();
    for (label, frame, id, fullscreen, listed) in cases {
        let event = DesktopEvent::foreground(target, frame, id.map(str::to_owned));
        event.apply(&mut pause, &apps);
        assert_eq!(
            (pause.fullscreen, pause.listed_game),
            (fullscreen, listed),
            "{label}"
        );
        assert_eq!(pause.paused(), fullscreen || listed, "{label}");
    }
    assert!(!target.covers(Rect::new(-1920., -180., 0., 1080.)));
}

#[test]
fn manual_game_and_target_loss_remain_independent() {
    let mut state = Pause {
        manual: true,
        ..Pause::default()
    };
    let games = ["game".into()];
    let game = DesktopEvent::Foreground {
        covers_target: true,
        app_id: Some("game".into()),
    };
    game.apply(&mut state, &games);
    DesktopEvent::idle().apply(&mut state, &games);
    assert!(state.manual && state.paused());
    game.apply(&mut state, &games);
    state.manual = false;
    assert!(state.fullscreen && state.listed_game && state.paused());

    DesktopEvent::TargetLost.apply(&mut state, &games);
    DesktopEvent::idle().apply(&mut state, &games);
    assert!(state.target_lost && state.paused());
    game.apply(&mut state, &games);
    DesktopEvent::TargetReady.apply(&mut state, &games);
    assert!(!state.target_lost && state.fullscreen && state.listed_game && state.paused());
    DesktopEvent::idle().apply(&mut state, &games);
    assert!(!state.paused());
}

#[cfg(windows)]
#[test]
fn windows_matches_executable_names_or_explicit_paths() {
    let mut state = Pause::default();
    let game = DesktopEvent::Foreground {
        covers_target: false,
        app_id: Some(r"C:\Games\Demo\Game.EXE".into()),
    };
    game.apply(&mut state, &["game.exe".into()]);
    assert!(state.listed_game && !state.fullscreen);
    game.apply(&mut state, &[r"c:\games\demo\game.exe".into()]);
    assert!(state.listed_game);
    game.apply(&mut state, &[r"D:\Other\Game.exe".into()]);
    assert!(!state.paused());
}
