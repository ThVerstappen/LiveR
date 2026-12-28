# LiveR 0.1 · Kiểm tra M2 ngày 27/12/2026

**Trạng thái thử nghiệm.** Đã chạy bản `e378c72` trên Windows và trong các phiên Sway ảo. Còn thiếu nghiệm thu M2 trên cả ba desktop thật. Các số liệu dưới đây dùng cảnh tích hợp `assets/scene.wgsl`. Bộ đếm `frames` tăng sau khi ứng dụng gọi `present()` cho khung mới. Chưa đo thời điểm từng điểm ảnh xuất hiện trên màn hình, bộ giải mã hoặc FPS của game.

## Sửa lỗi 87 khi mở từ Explorer ngày 28/12/2026

Bản Windows ban đầu tạo được nền khi chạy từ PowerShell nhưng gặp lỗi `CreateWindowExW(wallpaper)` khi Explorer mở trực tiếp. Tệp cũ thiếu [khai báo tương thích cho cửa sổ con dùng WS_EX_LAYERED](https://learn.microsoft.com/windows/win32/winmsg/using-windows#using-layered-windows). Bản sao chỉ thêm manifest đã tạo được nền qua Explorer.

Cargo hiện nhúng [manifest Windows 10/11](../../../../assets/windows.manifest) vào tệp thực thi khi dựng cho Windows MSVC. Bản release đã sửa có SHA-256 `92310fdd35ee922d480d2a8e8533f59c3d1eef02c2b7d369faad16fca21a1941`. Các số đo ngày 27/12 bên dưới vẫn thuộc bản ban đầu.

Đã kiểm tra lại bằng cách mở `target/release/examples/desktop.exe` trực tiếp từ Explorer. LiveR hiện `Playing`, có một lớp 1920 × 1080 dưới biểu tượng ở DPI 125%. Space dừng và phát lại, P chuyển sang xem trước rồi về nền, R tạo lại đúng một lớp, Esc thoát mã 0. Explorer giữ nguyên PID. Kiểm thử `cargo test --locked --example desktop executable_declares_support_for_layered_child_windows` kiểm tra tài nguyên đã liên kết.

## Chạy bản thử

Tại thư mục gốc, chạy `cargo run --locked --release --example desktop`. Cửa sổ điều khiển hiển thị trạng thái trên thanh tiêu đề. Nhấn **Space** để bật hoặc tắt dừng tay, **P** để chuyển giữa nền và xem trước, **R** để thử gắn lại, **Esc** để thoát. Phím chỉ tác động khi cửa sổ điều khiển nhận bàn phím. Nếu không tìm được lớp nền an toàn, xem thông báo lỗi trong terminal rồi bấm P để xem thử. LiveR không tự mở nền toàn màn hình nổi.

Danh sách mẫu trong [bản thử](../../../../examples/desktop.rs) gồm `game.exe`, `com.example.game` và `liver-test-game`. Trên Windows, tên tệp khớp không phân biệt chữ hoa/thường ASCII. Khi khai báo cả đường dẫn, phải khớp đường dẫn. Trên Sway dùng app ID hoặc lớp XWayland, trên macOS dùng bundle ID. Trình chọn game và lưu danh sách thuộc M4.

Bản dựng thử trên Windows có SHA-256 `cbf2d13748d8b69dcded1ad78506fb9382c726da83fe2c639b36bc44d3e65cc0`. Tệp thực thi Linux trong gói tar.gz có SHA-256 `ee10f60ef0bcc59b0d948f4f03a08f27a80fc9f835203b5303d23505e33f6265`. Đây là bản thử cục bộ, chưa đóng bộ cài hoặc ký phát hành.

## Kiểm tra mã

| Đích | Kết quả |
|---|---|
| Windows 11 x64, Rust 1.100.1 | Định dạng, Clippy và dựng release đều đạt. 10 kiểm thử mặc định, tổng cộng 12 khi chạy cả example. |
| Debian 13.8 amd64 trong WSL2, Rust 1.101.0 | Định dạng, Clippy và dựng release đều đạt. 11 kiểm thử mặc định, tổng cộng 13 khi chạy cả example. |
| Apple silicon, `aarch64-apple-darwin` | Đạt `cargo check` và Clippy cho mọi target từ Windows. Đã dựng thư viện Rust cho macOS 26 và kiểm tra 151 đối tượng Mach-O arm64 trong `libliver.rlib`. Cargo báo phụ thuộc gián tiếp `block 0.1.6` có mã có thể không tương thích với Rust tương lai. Chưa liên kết và chạy trên macOS. |

Đã chạy `cargo fmt --check`, `cargo clippy --locked --all-targets -- -D warnings`, `cargo test --locked`, `cargo test --locked --test foreground`, `cargo test --locked --all-targets` và `cargo build --locked --release --example desktop` trên Windows và Debian. Với đích Apple, dùng `cargo check --locked --target aarch64-apple-darwin --all-targets` và `cargo clippy --locked --target aarch64-apple-darwin --all-targets -- -D warnings`. Để kiểm tra bước sinh mã, đặt `MACOSX_DEPLOYMENT_TARGET=26.0` rồi chạy `cargo build --locked --lib --target aarch64-apple-darwin`.

## Windows

Windows 11 Pro 10.0.26300.10251, Intel Core i5-10300H với 8 bộ xử lý logic, Intel UHD Graphics 31.0.101.2145 và NVIDIA GeForce GTX 1650 Ti 32.0.16.1714. Một màn hình 1920 × 1080, 60 Hz, 120 DPI (125%), vùng làm việc 1920 × 1007. Nền dùng DirectComposition và DX12. Không thay DPI, độ phân giải hoặc hình nền người dùng để kiểm thử.

| Ca | Kết quả và giới hạn |
|---|---|
| WIN-01 | [Kiểm tra Win32 ở 125%](windows-recovery.txt) thấy đúng một cửa sổ nền 1920 × 1080 giữa SHELLDLL_DefView và WorkerW. Phép thử WM_NCHITTEST trả HTTRANSPARENT (−1). Cửa sổ điều khiển có HWND riêng và không nằm dưới Explorer. Chưa nghiệm thu hai mức DPI quy định. |
| WIN-02 | Ba lần [đóng riêng cửa sổ nền LiveR](windows-recovery.txt) khi phát đều tạo lại đúng một lớp mới sau 883–911 ms tính từ lúc mất lớp. Khi đóng lớp lúc dừng tay, khung 8 giữ nguyên và chỉ chuyển sang 9 sau khi tiếp tục. Esc thoát mã 0. Đường dẫn và kiểu hình nền hệ thống giữ nguyên. Chưa xác nhận bản cuối khi Explorer khởi động lại. |
| QA-02 | [Năm vòng thử cửa sổ không viền](windows-foreground.txt) từ 1920 × 1007 lên 1920 × 1080 và trở lại. Công cụ quan sát trạng thái dừng sau 1–15 ms và phát sau 1–15 ms từ khi lệnh đổi kích thước hoàn tất. Cùng cửa sổ nhỏ 670 × 460, tiến trình ordinary.exe không gây dừng, game.exe kích hoạt dừng. Đây là ứng dụng thử, chưa phải game thật. |
| QA-03 | Khi bỏ dừng tay trong lúc game.exe còn ở trước, bộ đếm giữ nguyên ở 61. [Lượt CPU 300 giây](windows-paused.csv) dùng dừng tay và ẩn cửa sổ điều khiển. CPU không tăng ở độ phân giải của bộ đếm tiến trình. [Khung 2 giữ nguyên](windows-paused.txt) và khung 3 được gửi sau khi tiếp tục 8 ms. Lượt trước có thay đổi trạng thái đã bị loại. |

**Đính chính WIN-02.** Trong quá trình thử phiên bản cũ, đã chạy nhầm bốn đợt khởi động lại Explorer, tổng cộng 12 lần thay vì ba lần được phép. Có thể đã đóng cửa sổ thư mục. Chỉ quan sát tiến trình LiveR tại các thời điểm lấy mẫu, thiếu bằng chứng nền đã trở lại. Không sử dụng kết quả này để nghiệm thu. Với bản cuối chỉ chủ động đóng cửa sổ con của LiveR.

## Debian và Sway

Chạy Sway 1.10.1-2, wlroots 0.18.2-3 và Wayland 1.23.1 trên Debian 13.8 amd64 trong WSL2. Đầu ra headless dùng pixman, ứng dụng dùng Vulkan với Mesa 25.0.7 llvmpipe (LLVM 19.1.7, CPU). Dùng cấu hình tạm và tài khoản thường trong môi trường thử. Chưa xác minh màn hình hoặc GPU vật lý trên Linux.

| Ca | Kết quả và tệp đo |
|---|---|
| LNX-02 | Màn hình ảo 1280 × 720 có thanh Sway 26 px. Đã thử Space, Esc, cửa sổ nổi và workspace trống. Chỉ tạo một lớp nền trong bài [chuyển ứng dụng](sway-functional.txt). [Dấu vết Wayland](sway-output.txt) ghi lớp Bottom, neo bốn cạnh, vùng nhập rỗng, không lấy bàn phím, vùng dành riêng −1 và xác nhận configure. |
| Màn hình đích | Hai đầu ra ảo. Màn hình đích 1920 × 1080 ở 150% có gốc logic (−1280, 0). Cửa sổ toàn màn hình trên đầu ra 1024 × 768 còn lại không kích hoạt dừng. Tắt đầu ra đích ở khung 74, bật lại và thấy khung 75. Lớp trước bị hủy trước khi có lớp mới. [Nhật trình](sway-output.txt) |
| Khởi động, gián đoạn | [Khởi động khi đã có cửa sổ toàn màn hình](sway-start.txt) giữ bộ đếm ở 0. Khi [ngắt kết nối IPC thử](sway-ipc.txt), ứng dụng thử lại sau khoảng 250, 500 và 1.000 ms. Dừng tay vẫn giữ khung 29 đến khi bấm tiếp tục. [Không có SWAYSOCK](sway-preview.txt) chỉ hiện xem trước theo lệnh. |
| QA-02 | [Năm vòng toàn màn hình, đổi workspace và năm vòng không viền](sway-functional.txt) với cửa sổ thử Foot. Đã đo cả cửa sổ phủ kín màn hình khi `fullscreen_mode` bằng 0. Từ khi lệnh Sway trả về đến khi công cụ thấy trạng thái, cửa sổ không viền cần 306–353 ms để dừng và 349–414 ms để chạy lại. Đây là phép đo gián tiếp. Ở lượt riêng, đã kiểm tra Mines và mpv như bên dưới. |
| QA-03 | Trong khi cửa sổ nổi liver-test-game đổi tiêu đề liên tục, [300 mẫu](sway-paused.csv) cho 49 tick ở 100 Hz trên 8 bộ xử lý logic, tương đương 0,0204% CPU toàn máy. [Bộ đếm giữ nguyên ở 34](sway-paused.txt), khung 35 được gửi 6 ms sau khi trở lại trạng thái phát. |

### Kiểm tra bổ sung với game và trình phát

- [Mines và mpv trên Wayland](sway-mines-mpv.txt) chạy ở đầu ra ảo 1920 × 1080. Đã bật rồi tắt toàn màn hình của Mines năm vòng, xen kẽ việc chuyển sang workspace trống, sau đó thử năm vòng thay đổi kích thước không viền. Khi còn dừng tay, mở và đóng game vẫn giữ nguyên khung 166. Cửa sổ Mines 244 × 306 chỉ gây dừng khi đặt app ID trùng danh sách. Video thử 24 fps do bộ lọc `testsrc2` tạo trong mpv, không âm thanh, cũng gây dừng khi toàn màn hình.
- [Mines trên XWayland](sway-xwayland.txt) không có app ID. Đã kiểm tra nhận diện theo `window_properties.class`. Lớp `ordinary` phủ vùng làm việc vẫn phát. Lớp `liver-test-game` chạy trong cửa sổ nhỏ giữ khung 48 và khi đóng game thì phát từ khung 49.
- [Mines ở phía trước](sway-mines-paused.txt) phủ trọn đầu ra ảo 1920 × 1080. [300 mẫu CPU](sway-mines-paused.csv) cho chênh lệch 0 tick ở 100 Hz. Trong toàn bộ khoảng dừng, bộ đếm giữ nguyên ở 46. LiveR gửi khung 47 sau 9 ms kể từ khi ghi trạng thái phát lại.

Cấu hình thử dùng SGT Puzzles 20230410.71cf891-2+b2, mpv 0.40.0, Foot 1.21.0 và XWayland 24.1.6. Có thể lặp lại bài game bằng `/usr/games/sgt-mines`, mở lại với `--name=liver-test-game` cho Wayland hoặc `--class=liver-test-game` cho XWayland. Bật toàn màn hình trên cửa sổ của game rồi chuyển qua lại giữa workspace đó với workspace trống. Lệnh phát mẫu là `mpv --no-config --no-audio --vo=wlshm --fs 'av://lavfi:testsrc2=size=640x360:rate=24'`.

## Cách đọc số đo

Mỗi bài CPU có 30 giây làm nóng khi đã dừng, sau đó lấy 300 mẫu cách nhau một giây. Trên Windows dùng `TotalProcessorTime`, trên Linux dùng `utime + stime` từ `/proc/<pid>/stat`. Tệp CSV gồm dòng gốc và số tick CPU tích lũy của tiến trình LiveR. Không tính chính công cụ tạo cửa sổ thử. Tỷ lệ CPU toàn máy bằng `100 × cpu_ticks / hz / logical_cpus / elapsed_s`. Xem các lần chuyển trạng thái đi kèm trước khi suy ra CPU lúc dừng. Sai số phụ thuộc độ phân giải bộ đếm. Giữ trạng thái thử nghiệm cho mọi cấu hình chưa đủ điều kiện của [QA-02/03](../../specs/2026-12-27-liver-qa.md).

## Ca còn mở

- **Windows** cần WIN-01 ở 100% và 150%, xác nhận trực quan kéo biểu tượng, chuột phải, Win+D, Alt+Tab và phục hồi Explorer trên máy thử riêng. Công cụ đọc giao diện Windows báo lỗi RPC, nên bài kiểm tra tự động chỉ xác minh thứ tự cửa sổ và phản hồi hit-test. Chưa xác nhận thay đổi độ phân giải vật lý.
- **macOS 26 Apple silicon** cần MAC-01/02 trên máy thật gồm Space, Mission Control, Finder, ngủ/thức và ba chế độ cửa sổ. Chưa có số đo GPU, CPU hay xác nhận ứng dụng nền trên macOS.
- **Debian/Sway** cần lặp lại LNX-02 và các ca game, phim trên phiên desktop có GPU thật. Không suy rộng kết quả cho GNOME hay KDE.
- Cần hoàn tất QA-02/03 ở từng hệ với cùng cấu hình và đo từ sự kiện hệ điều hành tới khung hiển thị. Video, GIF, phép đo bộ giải mã và bộ cài thuộc các mốc sau.
