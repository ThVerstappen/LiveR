# Mẫu thử phát nền

Các tệp nhỏ trong thư mục này đủ để chạy kiểm thử tự động. Để tạo lại toàn bộ mẫu, gồm cả video dài dùng khi đo hiệu năng, chạy từ thư mục gốc dự án trong môi trường Python riêng.

```sh
python -m pip install Pillow==12.3.0 imageio-ffmpeg==0.8.1
python tests/fixtures/generate.py
```

Chương trình ghi đè các mẫu cùng tên và kiểm tra số khung giải mã được của từng video. Nó dùng bộ tạo hình chuyển động `testsrc2` của FFmpeg, bộ mã hóa `libx264` và phông chữ có sẵn của Pillow. Không cần tải tệp hình hay video nguồn. Các bản FFmpeg khác nhau có thể tạo dữ liệu nén khác nhau.

## Chạy thử M3

Dùng Rust stable và [GStreamer](https://gstreamer.freedesktop.org/download/) có bộ phát triển cùng kiến trúc với Rust. Cargo cần `pkg-config` đọc được `gstreamer-1.0`, `gstreamer-app-1.0` và `gstreamer-video-1.0` từ 1.22. Các bản đã thử là 1.26.2 và 1.28.10. Python và FFmpeg chỉ dùng để tạo lại mẫu.

- **Windows x64** dùng GStreamer MSVC x86_64. Trong phiên PowerShell dùng để dựng và chạy, thêm thư mục `bin` của GStreamer vào `PATH` và thư mục `lib/pkgconfig` vào `PKG_CONFIG_PATH` nếu công cụ chưa tìm được chúng.
- **macOS Apple silicon** dùng framework GStreamer và gói phát triển universal. Trỏ `PKG_CONFIG_PATH` vào thư mục `lib/pkgconfig` của framework. Phần chạy trên macOS còn chờ máy thật.
- **Debian 13** cần `pkg-config`, `libgstreamer1.0-dev`, `libgstreamer-plugins-base1.0-dev`, `gstreamer1.0-plugins-base`, `gstreamer1.0-plugins-good`, `gstreamer1.0-plugins-bad`, thư viện Wayland và trình điều khiển Vulkan. Kiểm tra có bộ giải mã H.264 trước khi chạy bài media. Lớp nền dùng phiên Sway.

Kiểm tra các phần tử `filesrc`, `qtdemux`, `h264parse`, `videoconvert`, `appsink` và ít nhất một bộ giải mã bằng `gst-inspect-1.0 <tên>`. LiveR thử `d3d11h264dec`, `vtdec_hw` hoặc `vah264dec` theo hệ điều hành, rồi thử `openh264dec` và `avdec_h264` nếu đã có trên máy.

```sh
cargo test --locked --test media
cargo run --locked --release --example desktop
cargo run --locked --release --example desktop -- tests/fixtures/transparent.gif
cargo run --locked --release --example desktop -- tests/fixtures/short.mp4
cargo run --locked --release --example desktop -- target/fixtures/1080p30.mp4
```

Chạy từng lệnh riêng. Cảnh WGSL mặc định không cần đối số. Khi cửa sổ điều khiển có tiêu điểm, **Space** đổi chế độ tạm dừng, **P** chuyển giữa desktop và xem trước, **R** gắn lại, **Esc** thoát.

Trên hệ thống gửi sự kiện thả tệp cho winit, có thể thả một tệp lên cửa sổ để thử đổi nguồn. Thử `invalid.mp4` để kiểm tra giữ nguồn cũ và `late-error.gif` để kiểm tra khôi phục sau khi đã phát khung đầu. Với Sway/Wayland dùng đối số dòng lệnh. Bản winit đang dùng chưa phát sự kiện thả tệp trên Wayland.

Chỉ dùng tệp thông thường trên ổ cục bộ. Linux cần `STATX_MNT_ID` và `/proc/self/mountinfo`, loại hệ thống tệp chưa nhận diện sẽ bị từ chối. Trên Windows một số tệp đám mây có thể cần tải về thư mục cục bộ trước. Video hỗ trợ H.264 Baseline, Main và High quét liên tục, 8 bit 4:2:0 SDR. LiveR giữ tỉ lệ điểm ảnh, chưa áp dụng góc xoay lưu trong metadata MP4.

Đặt biến môi trường `LIVER_TRACE_FRAMES=1` cho tiến trình thử để ghi thời điểm từng khung vào stderr. Mặc định chỉ ghi thay đổi trạng thái và khung đầu sau khi tiếp tục. Bài đọc điểm ảnh GPU và bài dừng trên bề mặt DX12 của Windows cần phiên đồ họa. Chạy chúng bằng `cargo test --locked --all-targets -- --include-ignored`.

## Video

Cả hai clip đều là MP4 H.264 Constrained Baseline, 30 khung/giây, SDR BT.709, YUV 4:2:0 8 bit dải giới hạn, không âm thanh. Số ở giữa ảnh bắt đầu từ 0000.

| Tệp | Nội dung |
| --- | --- |
| `short.mp4` | 320 × 180, 1 giây, 30 khung để kiểm tra phát và lặp nhanh. |
| `target/fixtures/1080p30.mp4` | 1920 × 1080, 60 giây, 1.800 khung. Đường dẫn tính từ gốc dự án. Git bỏ qua tệp này. Khi lặp, số 1799 phải chuyển về 0000. |
| `truncated.mp4` | 64 byte đầu của `short.mp4`, còn dấu hiệu nhận dạng MP4 nhưng thiếu dữ liệu phát. |
| `invalid.mp4` | Văn bản thuần có đuôi MP4. |

## GIF

| Tệp | Nội dung |
| --- | --- |
| `transparent.gif` | 160 × 90, nền trong suốt. Khung đầu có chấm đỏ trong 40 ms. Khung sau thêm chấm xanh dương trong 120 ms. Khi lặp, chấm xanh biến mất. |
| `zero.gif` | Một khung không có thời gian chờ, dùng để kiểm tra giới hạn tốc độ phát. |
| `truncated.gif` | Dữ liệu bị cắt ở khung đầu. |
| `late-error.gif` | Khung đầu hợp lệ, khung thứ hai bị cắt. |
| `wide.gif` | 1921 × 100, vượt giới hạn chiều rộng. |
| `large.gif` | 1600 × 1600, vượt giới hạn tổng số điểm ảnh. |
| `bad-frame.gif` | Khung 1921 × 100 nằm trong ảnh khai báo 4 × 100, dùng để kiểm tra kích thước trước khi cấp phát bộ nhớ. |
