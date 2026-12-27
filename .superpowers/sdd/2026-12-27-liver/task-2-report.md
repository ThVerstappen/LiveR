# LiveR M1 Task 2 report

## Changed files

- `Cargo.toml` moves `winit` to development dependencies while retaining locked `wgpu` and `winit` versions.
- `src/lib.rs` exports `render` and `Renderer` without changing `Pause` or `crop`.
- `src/render.rs` adds the minimal wgpu surface, WGSL pipeline, animation clock, pause handling, and one clock self-check.
- `assets/scene.wgsl` adds the built-in animated color scene.
- `examples/desktop.rs` adds the winit desktop window, 30 FPS scheduling, Space pause toggle, and Esc exit.
- `NHAT_KY.md` records the Windows-only M1 render milestone.

## Verification

All commands were run from `E:\LiveR` on Windows 11 Pro x64, Rust `1.100.1`.

| Command | Result |
|---|---|
| `cargo fmt --check` | Passed |
| `cargo test --locked` | Passed, 3 tests and 0 failures |
| `cargo clippy --locked --all-targets -- -D warnings` | Passed with no diagnostics |
| `cargo run --locked --release --example desktop` | Built and opened the window. The first automated release run ended with `0xc0000409` after Space. A debug rerun stayed responsive after Space and exited with Esc. |

The initial interactive run was stopped by the Windows desktop automation after Space and reported `0xc0000409`. A second debug run reproduced the window, confirmed the process remained responsive after Space, and exited cleanly after refocusing and sending Esc. The final release build was compiled successfully. The first automation result is retained as a concern for future hardware/backend coverage.

## Coverage and concerns

- Coverage is Windows-only with one 1536 × 864 display and the available Intel UHD Graphics / NVIDIA GeForce GTX 1650 Ti adapters.
- No macOS or Linux build, desktop integration, multi-monitor test, or long-duration timing measurement was performed.
- The prototype uses the default wgpu backend and the first supported surface format. It intentionally does not implement desktop wallpaper attachment, media playback, or audio.
