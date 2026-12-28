use std::path::PathBuf;
use std::time::Duration;

use liver::{Player, Source};

fn fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(name)
}

#[test]
fn detect_only_local_supported_files() {
    let path = fixture("transparent.gif");
    assert_eq!(Source::from_path(path.clone()).unwrap(), Source::Gif(path));
    let path = fixture("short.mp4");
    assert_eq!(
        Source::from_path(path.clone()).unwrap(),
        Source::Video(path)
    );
    let canonical = fixture("transparent.gif").canonicalize().unwrap();
    assert_eq!(
        Source::from_path(canonical.clone()).unwrap(),
        Source::Gif(canonical)
    );
    for path in [
        fixture("invalid.mp4"),
        fixture(""),
        "https://example.invalid/movie.mp4".into(),
        "//host.invalid/share/movie.mp4".into(),
        r"\\host.invalid\share\movie.mp4".into(),
        r"\\?\UNC\host.invalid\share\movie.mp4".into(),
    ] {
        assert!(Source::from_path(path).is_err());
    }
}

#[test]
fn reject_invalid_media() {
    for source in [
        Source::Video(fixture("invalid.mp4")),
        Source::Video(fixture("truncated.mp4")),
        Source::Video(fixture("transparent.gif")),
        Source::Gif(fixture("short.mp4")),
        Source::Gif(fixture("truncated.gif")),
        Source::Gif(fixture("wide.gif")),
        Source::Gif(fixture("large.gif")),
    ] {
        let path = match &source {
            Source::Video(path) | Source::Gif(path) => path,
            Source::Scene => unreachable!(),
        };
        assert!(path.is_file(), "missing fixture {path:?}");
        assert!(Player::open(&source).is_err(), "accepted {source:?}");
    }

    // Modifying the GStreamer registry must not affect concurrent playback tests.
    if std::env::var_os("LIVER_NO_DECODER_TEST").is_none() {
        let result = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "reject_invalid_media"])
            .env("LIVER_NO_DECODER_TEST", "1")
            .status()
            .unwrap();
        assert!(result.success());
        return;
    }
    gstreamer::init().unwrap();
    let registry = gstreamer::Registry::get();
    for name in [
        "d3d11h264dec",
        "vtdec_hw",
        "vah264dec",
        "openh264dec",
        "avdec_h264",
    ] {
        if let Some(feature) = registry.lookup_feature(name) {
            registry.remove_feature(&feature);
        }
    }
    let error = Player::open(&Source::Video(fixture("short.mp4")))
        .err()
        .expect("video opened without a decoder");
    assert!(
        error.to_string().to_lowercase().contains("decoder"),
        "{error}"
    );
}

#[test]
fn pause_stops_work() {
    let mut player = Player::open(&Source::Video(fixture("short.mp4"))).unwrap();
    player.set_paused(false).unwrap();
    std::thread::sleep(Duration::from_millis(250));
    player.set_paused(true).unwrap();
    let before = player.counters();
    assert!(before.decoded > 1, "the decoder never started");
    assert!(player.next_deadline().is_none());
    std::thread::sleep(Duration::from_secs(10));
    assert_eq!(player.counters(), before);
    player.set_paused(false).unwrap();
    std::thread::sleep(Duration::from_millis(250));
    assert!(player.counters().decoded > before.decoded);
    player.stop();
    player.stop();
    assert!(player.next_deadline().is_none());
}

#[cfg(windows)]
#[test]
#[ignore = "requires a Windows session with a DX12 adapter"]
fn pause_stops_work_on_a_live_surface() {
    use liver::Desktop;
    use winit::application::ApplicationHandler;
    use winit::event::WindowEvent;
    use winit::event_loop::{ActiveEventLoop, EventLoop};
    use winit::platform::windows::EventLoopBuilderExtWindows;
    use winit::window::{Window, WindowId};

    struct Preview;
    impl ApplicationHandler for Preview {
        fn resumed(&mut self, event_loop: &ActiveEventLoop) {
            let window = event_loop
                .create_window(Window::default_attributes().with_visible(false))
                .unwrap();
            let mut desktop = Desktop::new(window.into(), vec![], || {});
            let instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
                backends: wgpu::Backends::DX12,
                ..wgpu::InstanceDescriptor::new_without_display_handle()
            });
            desktop.preview(&instance).unwrap();
            let mut player = Player::open(&Source::Video(fixture("short.mp4"))).unwrap();
            let (tx, rx) = std::sync::mpsc::channel();
            player.set_wake(move || {
                let _ = tx.send(());
            });
            let draw = |desktop: &mut Desktop, player: &mut Player| {
                let until = std::time::Instant::now() + Duration::from_secs(3);
                while !desktop.render_player(player).unwrap() {
                    rx.recv_timeout(until.saturating_duration_since(std::time::Instant::now()))
                        .unwrap();
                }
            };
            player.set_paused(false).unwrap();
            draw(&mut desktop, &mut player);
            player.set_paused(true).unwrap();
            let paused = player.counters();
            assert!(paused.presented > 0 && paused.decoded > 0);
            std::thread::sleep(Duration::from_secs(10));
            assert!(!desktop.render_player(&mut player).unwrap());
            assert_eq!(player.counters(), paused);
            player.set_paused(false).unwrap();
            draw(&mut desktop, &mut player);
            assert!(player.counters().presented > paused.presented);
            player.stop();
            desktop.detach();
            event_loop.exit();
        }
        fn window_event(&mut self, _: &ActiveEventLoop, _: WindowId, _: WindowEvent) {}
    }

    EventLoop::builder()
        .with_any_thread(true)
        .build()
        .unwrap()
        .run_app(&mut Preview)
        .unwrap();
}
