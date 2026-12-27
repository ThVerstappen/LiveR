# Nhật ký LiveR

## 2026-12-27 21:02 +07:00 — Chốt mục tiêu lập kế hoạch

- Đã hoàn thành việc xác định hướng đi cho LiveR cùng người dùng. Ứng dụng hình nền động viết bằng Rust, hỗ trợ nhiều nền tảng và nhiều loại nội dung từ bản đầu, có giao diện và bộ cài để phát hành. Ưu tiên chạy nhẹ, mượt và tự tạm dừng khi chơi game.
- Đang làm rõ phạm vi hỗ trợ và kiểm tra các rủi ro kỹ thuật trên từng hệ điều hành.
- Còn lại là viết đặc tả, kế hoạch triển khai, tiêu chí kiểm thử và rà soát tài liệu. Phiên này chỉ lập kế hoạch.

## 2026-12-27 21:06 +07:00 — Đối chiếu ba môi trường desktop và cách đo

- Đã viết các phụ lục Windows, macOS, Linux và bốn bài đo hiệu năng. Đã thống nhất quy tắc tự dừng theo cửa sổ phủ màn hình hoặc danh sách game.
- Đang tổng hợp lựa chọn kỹ thuật, phạm vi bản đầu và thứ tự thử nghiệm vào kế hoạch.
- Còn lại là kiểm tra chéo các tiêu chí, liên kết tài liệu và ghi nhận những điểm cần xác minh trên máy thật. Chưa có kết quả đo.

## 2026-12-27 21:07 +07:00 — Hoàn thành đặc tả đề xuất

- Đã ghi luồng sử dụng, ba loại nền dự kiến gồm MP4, GIF và cảnh WGSL, ba cấu hình hệ điều hành cùng giới hạn hỗ trợ. Đã phân biệt yêu cầu người dùng xác nhận và quyết định đề xuất.
- Đang viết các bước triển khai, phân công và điều kiện đạt cho từng mốc.
- Còn lại là kiểm tra độ nhất quán giữa đặc tả, kế hoạch và phụ lục.

## 2026-12-27 21:10 +07:00 — Bàn giao kế hoạch LiveR 0.1 và kết thúc phiên

- Đã hoàn thành [kế hoạch 5 mốc](docs/superpowers/plans/2026-12-27-liver.md), [đặc tả](docs/superpowers/specs/2026-12-27-liver.md), ba phụ lục hệ điều hành và [bộ bài đo](docs/superpowers/specs/2026-12-27-liver-qa.md). Dự toán 8–12 tuần cho một người có kinh nghiệm và đủ máy thử.
- Đã kiểm tra liên kết nội bộ của sáu tài liệu, 13 mã nghiệm thu và sự nhất quán của ngưỡng hiệu năng. Đã bổ sung phép đo GPU và tình huống mất tệp.
- Tiến độ lập kế hoạch đã hoàn thành. Không còn hạng mục tài liệu đang làm. Việc viết mã, thử trên phần cứng và tạo bộ cài thuộc giai đoạn triển khai tiếp theo. Các con số hiện là mục tiêu đề xuất.

## 2026-12-27 21:17 +07:00 — Hoàn thành API tạm dừng và cắt ảnh của M1

- Đã tạo thư viện Rust `liver`, khóa phiên bản `wgpu` và `winit`, triển khai API tạm dừng và tính vùng cắt ảnh ở giữa.
- Trên Windows, kiểm tra định dạng, hai bài kiểm thử policy và Clippy đều trả mã thành công. Clippy cảnh báo `wgpu` và `winit` chưa có chỗ dùng trong mã nguồn.
- Phần policy đã hoàn thành. Phần cửa sổ và dựng cảnh M1 còn lại. Các kiểm tra trên macOS và Linux đang chờ môi trường tương ứng.

## 2026-12-27 21:26 +07:00 — Hoàn thành nguyên mẫu dựng cảnh M1 trên Windows

- Đã thêm renderer wgpu với shader WGSL tích hợp, đồng hồ hoạt ảnh tạm dừng được và ví dụ cửa sổ winit 30 FPS. Space đổi cờ tạm dừng thủ công, Esc thoát.
- Đã chạy `cargo fmt --check`, `cargo test --locked` và `cargo clippy --locked --all-targets -- -D warnings` trên Windows 11 x64 với mã trả về 0. Bản release đã biên dịch và mở cửa sổ thật. Lần tự động hóa release đầu tiên kết thúc với `0xc0000409` sau Space; bản debug sau đó giữ tiến trình khi Space và thoát sạch với Esc.
- Phạm vi kiểm tra của mốc này chỉ có Windows. Chưa kiểm tra macOS, Linux, nhiều màn hình hoặc backend GPU khác.
- Đã hoàn thành phần render/example của M1. Còn lại là tích hợp desktop ở M2 và các phép đo hiệu năng ở M3–M5.

## 2026-12-27 21:35 +07:00 — Hoàn tất nghiệm thu M1

- Đã hợp nhất và rà soát toàn bộ M1 trên nhánh `liver-m1`. `cargo fmt --check`, `cargo test --locked`, `cargo clippy --locked --all-targets -- -D warnings`, bản dựng release của example và kiểm tra khoảng trắng đều đạt trên Windows 11 x64.
- M1 được đánh dấu hoàn thành cho nguyên mẫu Windows. Đã ghi rõ các giới hạn còn lại gồm chưa thử macOS/Linux, backend GPU khác, nhiều màn hình và một lần tự động hóa release kết thúc với `0xc0000409` chưa tái hiện.
- Đang làm: không còn mã M1 chưa kiểm tra. Còn lại: tích hợp desktop M2 và đo/phát nội dung ở các mốc sau.

## 2026-12-27 21:57:16 +07:00 — Triển khai M2 và kiểm thử Windows

- Đã thêm hợp đồng desktop chung, ma trận nhận diện foreground, vòng đời Desktop::attach/detach, cập nhật bản thử dùng surface nền tảng và ba mô-đun Windows, macOS, Sway.
- Windows đã thử bản release trên máy hiện tại. Tiến trình còn sống sau ba lần dừng và khởi động lại Explorer. Kiểm thử tự động, format và Clippy đạt.
- Đã biên dịch chéo và chạy Clippy cho arch64-apple-darwin và x86_64-unknown-linux-gnu. Chưa có máy Mac hoặc Sway thật, nên chưa đánh dấu nghiệm thu phần cứng. Linux đang fail-closed ở chế độ xem trước vì chưa có runtime layer-shell/IPC.
- Đang làm: rà soát cuối, ghi bằng chứng và commit M2. Còn lại: thử native trên Mac/Linux khi có máy, kiểm tra DPI/GPU thực tế trên Windows.

## 2026-12-27 22:07:35 +07:00 — Rà soát và gia cố M2

- Đã sửa thứ tự hủy Desktop, khôi phục hình học cửa sổ Win32 khi attach lỗi, cập nhật vùng màn hình khi DPI/độ phân giải thay đổi, bỏ qua taskbar và thêm cờ SWP_FRAMECHANGED.
- Đã thêm tín hiệu đổi ứng dụng trên macOS, loại trừ tiến trình LiveR, dùng danh sách cửa sổ Core Graphics để nhận diện cửa sổ phủ màn hình, sửa gốc cục bộ của NSView và hạ lớp nền xuống đúng mức desktop.
- Đã chạy lại format, Clippy và test trên Windows. Kiểm tra chéo Apple silicon và Linux amd64 đều biên dịch và Clippy đạt. Cảnh báo tương thích tương lai còn lại đến từ crate lock phụ thuộc objc2.
- Đang làm: commit gia cố và review cuối. Còn lại: nghiệm thu hình ảnh trên máy Mac/Linux thật và đóng nhãn Linux thử nghiệm.
