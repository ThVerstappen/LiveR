//! Opt-in measurements for the installed wallpaper, with no extra polling or window identities.
use std::io::Write;
use std::time::Instant;

use liver::{Desktop, FrameCounters, Pause, Player};

pub struct Trace {
    start: Instant,
    last: Option<(Pause, FrameCounters)>,
}

impl Trace {
    pub fn enabled() -> Option<Self> {
        (std::env::var_os("LIVER_TRACE_FRAMES").as_deref() == Some("1".as_ref())).then(|| Self {
            start: Instant::now(),
            last: None,
        })
    }

    pub fn record(&mut self, _desktop: &Desktop, player: &Player, pause: Pause) {
        let counts = player.counters();
        if self.last.replace((pause, counts)) == Some((pause, counts)) {
            return;
        }
        let mut line = format!(
            "{:.6}s paused={} manual={} fullscreen={} listed={} lost={} frames={} decoded={} loops={} decoder={}",
            self.start.elapsed().as_secs_f64(),
            pause.paused() as u8,
            pause.manual as u8,
            pause.fullscreen as u8,
            pause.listed_game as u8,
            pause.target_lost as u8,
            counts.presented,
            counts.decoded,
            counts.loops,
            player.decoder().unwrap_or("-"),
        );
        #[cfg(windows)]
        {
            use std::fmt::Write;
            let mut tick = 0;
            // SAFETY: the counter receives a writable i64 and does not retain its address.
            unsafe { windows_sys::Win32::System::Performance::QueryPerformanceCounter(&mut tick) };
            let _ = write!(line, " tick={tick}");
            if let Some(s) = _desktop.frame_statistics() {
                let _ = write!(
                    line,
                    " dxgi={} refresh={} sync={} qpc={}",
                    s.PresentCount, s.PresentRefreshCount, s.SyncRefreshCount, s.SyncQPCTime,
                );
            }
        }
        line.push('\n');
        let _ = std::io::stderr().write_all(line.as_bytes());
    }
}
