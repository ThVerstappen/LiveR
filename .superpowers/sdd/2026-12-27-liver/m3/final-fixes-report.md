# M3 final fixes

Date 2026-12-28

## Changes

- GIF playback hides `current_gif` while paused. A failed submission keeps the decoded frame available only at its retry deadline. A successful retry re-anchors the next frame deadline to the actual successful display and retains normal animation cadence for ordinary redraws.
- Scene playback makes its first frame due immediately whenever playback resumes, while retaining elapsed scene time. This covers a newly attached target with no pending window message.
- Preview playback now pauses when the control window is unfocused, occluded, or minimized. Focus changes only tick the session, so manual pause remains in `Pause` and wallpaper mode does not consult preview focus.

## Evidence

- `cargo test --locked media::tests:: --lib` passed, 8 tests.
- `cargo test --locked --example desktop` passed, 6 tests.
- `cargo build --locked --release --example desktop` passed.
- `. .superpowers/sdd/2026-12-27-liver/m3/env.ps1; python .superpowers/sdd/2026-12-27-liver/m3/reattach.py reattach-scene-fixed` passed 5/5 reattach cycles, exit code 0, with no `FAIL` lines. Each cycle presented immediately after `Playing`.

## Concerns

- Full cross-platform checks remain with the coordinating agent. This Windows run used the supplied GStreamer environment and the hidden LiveR-only QA harness.
