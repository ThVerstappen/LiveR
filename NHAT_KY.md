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
- Đã biên dịch chéo và chạy Clippy cho aarch64-apple-darwin và x86_64-unknown-linux-gnu. Chưa có máy Mac hoặc Sway thật, nên chưa đánh dấu nghiệm thu phần cứng. Ở thời điểm này phần Linux mới trả lỗi không hỗ trợ, chưa triển khai lớp nền và IPC.
- Đang làm: rà soát cuối, ghi bằng chứng và commit M2. Còn lại: thử native trên Mac/Linux khi có máy, kiểm tra DPI/GPU thực tế trên Windows.

## 2026-12-27 22:07:35 +07:00 — Rà soát và gia cố M2

- Đã sửa thứ tự hủy Desktop, khôi phục hình học cửa sổ Win32 khi attach lỗi, cập nhật vùng màn hình khi DPI/độ phân giải thay đổi, bỏ qua taskbar và thêm cờ SWP_FRAMECHANGED.
- Đã thêm tín hiệu đổi ứng dụng trên macOS, loại trừ tiến trình LiveR, dùng danh sách cửa sổ Core Graphics để nhận diện cửa sổ phủ màn hình, sửa gốc cục bộ của NSView và hạ lớp nền xuống đúng mức desktop.
- Đã chạy lại format, Clippy và test trên Windows. Kiểm tra chéo Apple silicon và Linux amd64 đều biên dịch và Clippy đạt. Cảnh báo tương thích tương lai còn lại đến từ crate block 0.1.6 trên đích Apple.
- Đang làm: commit gia cố và review cuối. Còn lại: nghiệm thu hình ảnh trên máy Mac/Linux thật và đóng nhãn Linux thử nghiệm.

## 2026-12-27 22:30 +07:00 — Tách cửa sổ nền và đối chiếu bằng chứng M2

- Đã tách cửa sổ điều khiển khỏi cửa sổ con Win32, kiểm tra lớp Explorer, khung màn hình, DPI và đăng ký thông báo TaskbarCreated. macOS đã dùng định danh màn hình, tọa độ Core Graphics và trung tâm thông báo NSWorkspace. Đã biên dịch chéo mã AppKit nhưng chưa chạy trên máy Mac.
- Đính chính WIN-02. Đã chạy nhầm bốn đợt, tổng cộng 12 lần khởi động lại Explorer, vượt quá ba lần được phép. Không thực hiện thêm. Các phép kiểm tra này dùng bản cũ và chỉ ghi nhận tiến trình trong thời gian ngắn, chưa chứng minh việc gắn lại hay số lớp nền. Giữ mở nghiệm thu trên phiên bản cuối.
- Đang triển khai lớp Wayland và IPC thay phần báo không hỗ trợ ban đầu, hoàn thiện vòng lặp theo sự kiện, kiểm tra phục hồi bằng tài nguyên của riêng LiveR. Các ô nghiệm thu từng được đánh dấu sớm đã được mở lại. Còn lại là chạy thử bản tích hợp, ghi cấu hình, kết quả và giới hạn của từng hệ.

## 2026-12-27 23:06 +07:00 — Tích hợp theo sự kiện và kiểm tra hai môi trường

- Đã thay phần báo không hỗ trợ bằng lớp Bottom của Smithay và kênh IPC Sway. LiveR lấy đầu ra đang được chọn, giữ nguyên định danh khi kết nối lại, chỉ bật bề mặt sau configure và bỏ nhận chuột, bàn phím. Đã tái hiện trường hợp Sway không gửi sự kiện khi chỉ thay đổi kích thước. LiveR kiểm tra lại sau 500 ms khi có cửa sổ cần theo dõi.
- Đã tái hiện hai lỗi chỉ xuất hiện khi chạy. Windows không nạp được GetWindowSubclass từ comctl32.dll, Debian bị lỗi trong EGL khi thoát. Đã bỏ lời gọi Win32 đó, tắt backend GLES và xác nhận bản thử thoát mã 0 trên hai môi trường. Đã bổ sung phím P để chủ động xem thử, R để gắn lại, Space và Esc vẫn như M1.
- Trên Windows 11 Pro 10.0.26300.10251, 1920 × 1080 ở 120 DPI, lớp Win32 nằm giữa SHELLDLL_DefView và WorkerW. Khi đóng riêng cửa sổ nền ba lần, mỗi lần chỉ có một cửa sổ nền mới. Phiên kiểm tra Sway 1.10.1 chạy trên Debian 13.8, WSL2, đầu ra ảo 1280 × 720, llvmpipe. Đã thử chuyển workspace, cửa sổ nổi, mất IPC và năm vòng phủ màn hình không viền. Không có máy Mac thực.
- Đang đo CPU 300 giây khi dừng, rà soát và lưu kết quả. Còn lại là chốt bằng chứng và các ca cần phần cứng.

## 2026-12-27 23:27 +07:00 — Xác minh chạy thử, khôi phục và nhận diện game

- Windows đã qua 12 kiểm thử với mọi target, gồm 10 kiểm thử mặc định. Debian 13.8 trong WSL2 đã qua 13 kiểm thử với mọi target, gồm 11 kiểm thử mặc định. Hai môi trường cùng đạt `cargo fmt --check`, `cargo clippy --locked --all-targets -- -D warnings`, `cargo test --locked`, kiểm thử foreground và dựng bản release.
- Đã chạy `cargo check`, Clippy với mọi target và dựng `libliver.rlib` cho Apple silicon. Đã kiểm tra 151 đối tượng Mach-O arm64. Chưa liên kết bản chạy hoặc thử AppKit trên macOS. Cargo cảnh báo tương thích Rust tương lai ở thư viện gián tiếp `block 0.1.6`.
- Trên Windows, đã kiểm chứng đúng một lớp, trả HTTRANSPARENT, gắn lại sau khi đóng riêng cửa sổ con, không thay đổi cấu hình hình nền và thoát sạch. Khi dừng tay, 300 mẫu không ghi nhận thời gian CPU tăng thêm. Đã loại lượt đo bị ngắt giữa chừng. Sway đạt năm vòng với Mines ở mỗi chế độ toàn màn hình và không viền, thử mpv, lớp XWayland, workspace trống và mất đầu ra. Lượt ứng dụng giả lập liên tục đổi tiêu đề dùng trung bình 0,0204% CPU toàn máy.
- Đang đối chiếu bài đo 300 giây với Mines toàn màn hình và dọn môi trường tạm. Còn lại phần nghiệm thu desktop thật được liệt kê trong báo cáo.

## 2026-12-27 23:29 +07:00 — Kết thúc phiên triển khai M2

- Đã hoàn thành phần mã M2 trên nhánh `liver-m2`, commit mã `e378c72`. Đã cập nhật [kế hoạch](docs/superpowers/plans/2026-12-27-liver.md) và [báo cáo kiểm thử kèm dữ liệu gốc](docs/superpowers/qa/2026-12-27-m2/README.md). Khi Mines ở toàn màn hình 1920 × 1080 trong phiên Sway ảo, khung giữ nguyên ở 46 trong suốt 300 mẫu CPU. Bộ đếm thời gian CPU không tăng ở độ phân giải 100 Hz. Khi thoát game, khung đầu tiên được gửi sau 9 ms kể từ lúc LiveR ghi trạng thái phát.
- Đã đối chiếu 12 nhật trình, ba tệp CPU mỗi tệp 300 mẫu, các đường dẫn, mã băm và tệp thực thi Linux trong gói nén. Đã dừng bản thử, xóa bản Debian WSL tạm và các tệp ảnh hệ thống đã tải cho bài thử. Hai đích Rust bổ sung để biên dịch chéo vẫn có trên máy.
- Không còn tác vụ chạy nền. Chưa nghiệm thu đủ M2 trên phần cứng. Còn MAC-01/02 trên Apple silicon, LNX-02 trên Linux có GPU vật lý, WIN-01/02 ở cấu hình quy định và đối chiếu QA-02/03 với thời điểm hiển thị thực tế. Giữ nhãn thử nghiệm, không triển khai M3.

## 2026-12-28 11:49 +07:00 — Tái hiện lỗi 87 khi mở LiveR từ Explorer

- Đã kiểm tra đúng tệp `target/release/examples/desktop.exe` của M2 có SHA-256 bắt đầu bằng `cbf2d137`. Tệp cũ chạy từ PowerShell có một lớp nền, nhưng khi Explorer là tiến trình cha thì hiện `Reconnecting` và không tạo được lớp nào. Công cụ `mt.exe` xác nhận tệp không có tài nguyên manifest.
- Đã đối chứng bằng bản sao chỉ bổ sung khai báo hỗ trợ Windows 10/11. Khi mở qua Explorer, LiveR chuyển sang `Playing` và có một lớp nền. Đã thêm kiểm thử đối với manifest trong tệp đã liên kết và thấy kiểm thử thất bại trước khi sửa.
- Đang kiểm tra bản Cargo dựng lại qua Explorer và các phím điều khiển. Không khởi động lại Explorer hay thay đổi cấu hình desktop.

## 2026-12-28 11:50 +07:00 — Hoàn tất sửa lỗi CreateWindowExW khi mở từ Explorer

- Đã cấu hình Cargo nhúng `assets/windows.manifest` khi liên kết trên Windows MSVC. Kiểm tra trực tiếp tài nguyên số 1 bằng `mt.exe` xác nhận khai báo Windows 10/11 và quyền `asInvoker`. Đã dựng lại đúng tệp `target/release/examples/desktop.exe`.
- Đã thử mở bản release từ Explorer hai lần, xác nhận `Playing`, một lớp 1920 × 1080 dưới biểu tượng ở 125% DPI, HTTRANSPARENT và các lệnh Space, P, R, Esc. Thoát mã 0, không còn cửa sổ LiveR. PID Explorer không đổi trong phiên sửa lỗi.
- Đã qua 13 kiểm thử Windows khi chạy mọi target, 3 kiểm thử example ở release, định dạng, Clippy và kiểm tra biên dịch chéo Apple silicon, Linux amd64. [Báo cáo M2](docs/superpowers/qa/2026-12-27-m2/README.md) đã ghi mã băm mới. Không còn tác vụ sửa lỗi 87 đang chạy. Các ca nghiệm thu phần cứng M2 trước đó vẫn mở.

## 2026-12-28 13:55 +07:00 — Chốt phạm vi và kiểm tra nền M3

- Người dùng chốt triển khai mã đa nền tảng, đo trên máy sẵn có, ghi rõ các ca chưa nghiệm thu. Được dùng công cụ tạm và thử trên desktop, giữ nguyên cấu hình hệ thống.
- Đã tạo nhánh liver-m3 từ 6fa0c72 và chạy đủ 13 kiểm thử Windows của M2. Máy đang dùng màn hình 1920 × 1080 ở 60 Hz.
- Đang tách phần mẫu/GIF, video, dựng hình và tích hợp. Còn lại là chạy kiểm thử, đo QA-01/03 và lưu bằng chứng.

## 2026-12-28 14:07 +07:00 — Mẫu tự sinh, phát thử và đọc điểm ảnh

- Đã tạo và kiểm tra 11 mẫu, gồm video 1080p30 đủ 1.800 khung, MP4 ngắn, GIF 40/120 ms và các tệp lỗi. Đã xác nhận GIF tĩnh ngừng giải mã khi hết khung, còn GIF động giữ được vùng trong suốt qua lần lặp.
- Đã chạy kiểm thử trước khi triển khai và thấy thất bại ở API còn thiếu, ảnh không hợp lệ và lịch phát. Sau khi nối bộ phát, 17 kiểm thử thư viện và 3 kiểm thử media đạt trên Windows, gồm thử thiếu bộ giải mã trong tiến trình riêng và dừng video 10 giây. Kiểm tra đọc điểm ảnh ngoài màn hình đã chạy riêng với DX12 và Vulkan.
- Đang nối vòng lặp desktop, phím điều khiển và số liệu theo khung. Còn lại là kiểm chứng bản release, kiểm tra chéo và đo QA-01/03. Các kết quả tại đây chưa chứng minh thời điểm hiển thị trên màn hình.

## 2026-12-28 14:29 +07:00 — Hợp nhất bộ phát M3 và đo sơ bộ trên Windows

- Đã tích hợp cảnh, GIF, MP4 với cờ dừng M1 và vòng lặp M2. Kiểm tra loại tệp, giới hạn ảnh và kích thước mã hóa H.264 trước bộ giải mã, kể cả khi đổi kích thước giữa luồng. Video giữ tỉ lệ điểm ảnh, vị trí mẫu màu và vùng nhìn thấy. Đã tái hiện rồi sửa trường hợp tệp thay thế lỗi, GIF một khung, dữ liệu hỏng và đường dẫn đĩa Windows chuẩn hóa.
- Windows đạt kiểm tra định dạng, Clippy, 29 kiểm thử mặc định và 35 kiểm thử khi chạy mọi target kể cả bài GPU. Bản release đã thử D3D11. DX12 và Vulkan đều qua 4 bài dựng hình. Thử ngắn với cùng MP4, bộ nhớ thường trú từ khoảng 394 MiB còn 198 MiB khi bỏ khởi tạo Vulkan thừa trên Win32 và dùng gợi ý tiết kiệm bộ nhớ wgpu. Chưa dùng các lượt ngắn để nghiệm thu.
- Đã thu 300 mẫu khi ứng dụng tắt. PresentMon không có quyền mở phiên ETW, không nâng quyền. Đã kiểm tra được thông số khung DXGI của chính LiveR. Đang đo QA-01/03, chạy lại ở Debian Sway tạm và kiểm tra chéo Apple silicon. Chưa có máy Mac.

## 2026-12-28 14:46 +07:00 — Kiểm tra chéo phần phát và đo tải lần đầu

- Trên Windows, bản a16275f phát 5 vòng MP4 bằng D3D11, CPU trung bình 1,0898% và RAM đỉnh 204,06 MiB. Có 8.954 mã trình khung DXGI phân biệt, 202/8.953 khoảng thời gian vượt 50 ms. Lượt này có cửa sổ che một phần desktop. Đã loại lượt dừng tự động bị đổi tiêu điểm ở giây thứ 254.
- Trên Debian 13.5 trong WSL2 riêng, Sway ảo đọc được 8.955 khung mới và năm lần chuyển 1799 → 0000. CPU 44,06% và 5,85% khoảng cách trên 50 ms chưa đạt. Luồng dựng phần mềm llvmpipe chiếm 86,87% CPU của LiveR. Khi Mines phủ màn hình, bộ đếm đứng ở 82/83 trong 300 mẫu và khung đầu sau khi trở lại được quan sát sau 77,742 ms.
- Đã bổ sung kiểm thử lỗi GIF đến muộn, thử lại khi bề mặt bận, đường dẫn chuẩn hóa và tệp trên ổ mạng. Bài kiểm tra bề mặt DX12 thật đã có khung trước khi dừng và sau khi tiếp tục. Người dùng đồng ý để trống desktop cho hai lượt Windows mới. Đang đo lại sau khi điều chỉnh độ chính xác hẹn giờ của riêng tiến trình lúc phát video. Còn kiểm tra chéo macOS và rà soát toàn bộ.

## 2026-12-28 15:11 +07:00 — Sửa GIF, preview và gắn lại cảnh M3

- Đã sửa GIF tạm dừng, lần thử lại trễ và giữ nhịp khung thông thường. Preview dừng khi mất tiêu điểm, bị che hoặc thu nhỏ mà không làm thay đổi trạng thái tạm dừng thủ công.
- Đã làm khung cảnh đến ngay khi tiếp tục sau khi gắn mục tiêu mới, giữ đúng đồng hồ thời gian cảnh. cargo test, Clippy, build release và 5/5 lượt reattach-scene-fixed đều đạt, không có dòng FAIL.
- Đã commit d2a6bf6. Còn lại là kiểm thử chéo và smoke test cuối của nhánh.

## 2026-12-28 15:20 +07:00 — Chốt M3

- Đã hoàn thành kiểm thử lại sau rà soát. `cargo fmt --check`, `cargo clippy --locked --all-targets -- -D warnings` và `cargo test --locked` đạt 29 bài, 1 bài GPU được đánh dấu cần adapter. Smoke release cho MP4, GIF, cảnh WGSL, tệp lỗi và gắn lại đạt.
- Đã ghi báo cáo M3, CSV gốc, nhật ký DXGI/Sway, kiểm tra chéo Apple silicon và hướng dẫn môi trường vào `docs/superpowers/qa/2026-12-28-m3/`. Đã nêu rõ giới hạn chưa có Mac thật, Linux GPU thật và preview focus trên Sway headless.
- M3 hoàn thành phần mã và bằng chứng trên môi trường sẵn có. Còn lại là nghiệm thu phần cứng bổ sung được đánh dấu trong kế hoạch và các hạng mục M4/M5.

## 2026-12-28 17:26 +07:00 — Khởi động M4

- Người dùng chọn ưu tiên Windows, kiểm tra thêm môi trường sẵn có và ghi rõ giới hạn máy thật. Được thử giao diện và đổi nền 30 lần bằng cấu hình riêng, giữ nguyên Explorer và thiết lập hình nền hệ thống.
- Đã tạo nhánh liver-m4 từ d1f8da5 và đối chiếu kế hoạch với đặc tả. GStreamer của M3 còn bộ chạy nhưng đã dọn tệp liên kết phát triển.
- Đang chuẩn bị môi trường và các ca khôi phục, phân công giao diện, cấu hình và nhận diện phiên. Còn tích hợp một bộ phát, đo bản release và lưu bằng chứng. M5 nằm ngoài phạm vi.

## 2026-12-28 17:36 +07:00 — Khôi phục phiên M4 và kiểm soát lần mở thứ hai

- Đã kiểm tra nền M3 trên Windows với 37 bài đạt và 2 bài cần phần cứng chờ chạy riêng. Dùng bộ chạy GStreamer 1.28.10 tại máy và tạo lại tệp liên kết trong thư mục thử, không thay đổi thiết lập hệ thống.
- Đã chạy cargo test --test session trước khi có App, Command và Settings. Sau khi nối mã, 5/5 ca phiên đạt, gồm tệp di chuyển trong thư mục tiếng Việt, lỗi JSON, lưu thất bại sau khi trình khung, ẩn và mở lại. Cơ chế một phiên đã qua các bài khởi động đồng thời, mở lần hai và tiến trình dừng đột ngột.
- Đang kiểm tra lại tình huống JSON bị thay thành dữ liệu lỗi trong lúc ứng dụng mở. Còn nối egui, xem thử trên GPU, phát hành nội bộ bản thử và nghiệm thu 30 lần đổi.

## 2026-12-28 17:57 +07:00 — Nghiệm thu M4 Windows và kiểm tra Linux cô lập

- Windows đã dựng bản debug và release liver, chụp được giao diện egui 1200 × 800 ở 125% DPI với cảnh WGSL. Khung nền Win32 hiển thị một lớp 1920 × 1080 dưới icon, không có lớp thứ hai sau khi áp dụng, thoát tiến trình sạch. Đã thử xem trước, hủy bằng Esc, áp dụng và tạm dừng/tiếp tục.
- Bộ kiểm thử chuỗi phiên đạt 7/7, gồm ca khôi phục và 30 lần đổi nguồn trong một tiến trình. Toàn bộ cargo test --locked trên Windows đạt 43 thư viện, 5 UI, 3 foreground, 7 session và các bộ kiểm thử liên quan, có 2 ca GPU bỏ qua. Clippy mọi target và bản release đạt.
- Debian 13.8 amd64 mới được nhập trong WSL tách biệt, Sway 1.10.1 headless 1280 × 800, Vulkan llvmpipe. Bản sửa API Wayland dùng raw_display_handle: Some(...), raw_window_handle thường. Linux đạt fmt, Clippy, cargo test 49 ca (1 bỏ qua) và smoke mở lại một manager, dừng mapped window khi hide, mở lại từ lần chạy hai và trả lại điểm ảnh nền sau SIGTERM. Không dùng hoặc thay đổi distro đang có.
- Còn nghiệm thu macOS thật, Linux GPU thật, Windows game thật 300 giây và toàn bộ QA-01/02/03/04. M5 chưa làm.

## 2026-12-28 18:01 +07:00 — Hoàn tất mã M4

- Đã đánh dấu bốn hạng mục M4 hoàn thành sau khi rà soát tích hợp. Các bằng chứng chính nằm trong m4/test-final3.log, m4/clippy-final4.log, m4/win-gpu-final.log và báo cáo Linux cô lập.
- M4 đã được kiểm tra trên Windows thật và Debian/Sway headless. Không gán kết quả headless llvmpipe cho GPU Linux thật. Mac thật, Linux GPU thật, game Windows 300 giây và QA-04 vẫn là phần mở của M5 hoặc nghiệm thu phần cứng.

## 2026-12-28 18:02 +07:00 — Rà soát toàn nhánh

- Rà soát toàn nhánh từ d1f8da5 đến 4ad9809 được duyệt, không có lỗi Critical hoặc Important. Một ghi chú Minor được hoãn lại là desktop_presented vẫn là API công khai để dùng làm móc tích hợp và kiểm thử, trong khi luồng chạy chính chỉ gọi sau khi render_player báo đã trình khung.
- Chưa thay đổi yêu cầu nền tảng chưa có máy thật. Giới hạn còn lại gồm macOS thật, Linux GPU vật lý, Windows game 300 giây và các bài QA hiệu năng.

## 2026-12-28 18:03 +07:00 — Xác minh trước bàn giao

- Chạy lại fmt, Clippy với cảnh báo thành lỗi và cargo test trên nhánh liver-m4. Kết quả Windows là 43 bài thư viện, 5 bài UI, 3 bài foreground, 7 bài session và các bộ kiểm thử còn lại đều đạt, với các bài GPU được đánh dấu bỏ qua theo yêu cầu adapter.
- Bản làm việc sạch sau khi commit tài liệu c05bf2f. M4 đã sẵn sàng bàn giao, còn các ca phần cứng được liệt kê trong giới hạn.

## 2026-12-29 18:17 +07:00 — Khởi động M5

- Đã tạo nhánh liver-m5 từ dd5eadc và kiểm tra kế hoạch, năm đặc tả cùng bằng chứng M1–M4. Người dùng xác nhận dùng máy hiện có, thử desktop Windows với quyền khôi phục Explorer và DPI nếu cần, chỉ tạo gói thử nội bộ. LiveR chưa chọn giấy phép.
- Nền Windows 11 x64 đã qua cargo fmt --check, Clippy mọi target với cảnh báo thành lỗi, cargo test --locked và cargo build --locked --release --bin liver. Đã xác định tập DLL cần từ tệp thực thi, trình quét và các plugin. Dùng hồ sơ thử riêng để giữ nguyên thiết lập của người dùng.
- Đang làm bộ cài NSIS, gói Debian trong hai môi trường WSL riêng cho dựng và chạy, kịch bản đóng gói Apple silicon và kiểm kê giấy phép. Còn kiểm tra cài/khôi phục, đo QA trên chính bản cài, rà soát và báo cáo. Không có máy Mac hoặc GPU Linux vật lý được cung cấp.

## 2026-12-29 18:33 +07:00 — Bộ chạy và cài đặt thử M5

- Đã kiểm tra tệp release chỉ với thư mục hệ thống trên Windows, mã thoát 0xC0000135 do thiếu DLL. Bộ chạy dùng 33 tệp GStreamer và CRT đã ghim SHA-256, trong đó có sáu plugin, không có SDK hoặc FFmpeg. Đã thêm đo bộ đếm và DXGI khi bật LIVER_TRACE_FRAMES=1. Ca cố tình trỏ sai plugin đã tái hiện lỗi và qua sau khi tách môi trường gói.
- NSIS 3.13 đã cài bản thử dựng từ M4 (nhãn kiểm thử 0.0.4), nâng lên 0.1.0, phát lặp bằng D3D11, từ chối cập nhật khi đang chạy, gỡ, giữ tệp lạ và cấu hình, cài lại và gỡ sạch bằng tài khoản thường. Đã sửa lỗi mã hóa tên tiếng Việt. Đây là máy dựng có hồ sơ chạy thử riêng. Không coi như máy Windows sạch.
- Debian 13 trong hai WSL độc lập đã kiểm chứng lỗi thiếu bốn thư viện GStreamer, sau đó APT cài, nâng cấp và gỡ được. Kiểm tra Apple silicon đã qua Cargo check và Clippy chéo, chưa chạy trên macOS. Còn bổ sung thông báo giấy phép sau rà soát, chốt gói, đo hiệu năng và kiểm tra phục hồi.

## 2026-12-29 19:16 +07:00 — Khôi phục desktop Windows và bằng chứng Linux

- Tái hiện DPI lớp con của Explorer giữ 120 khi DPI màn hình đổi thành 96 hoặc 144. Đã sửa kiểm tra DPI để chấp nhận lớp con khớp cửa sổ chủ, vẫn buộc đúng khung vật lý và thứ tự dưới lớp biểu tượng. Đã thử 125% → 100% → 150% → 125% và 1920×1080 → 1600×900 → 1920×1080.
- Tìm thấy vòng lặp WM_PAINT trên cửa sổ con chưa hiện sau khi gắn lại, từ 134.970 đến 152.619 lần trong khoảng lấy mẫu 750 ms. Dùng BeginPaint và EndPaint để xử lý đúng vòng vẽ Win32. Không thêm lịch thăm dò khi dừng. Đã qua 5 lần gắn lại cho mỗi loại nền, 3 lần khởi động lại Explorer liên tiếp, buộc đóng và khôi phục video. Mỗi lần chỉ có 1 nền, cài đặt và cấu hình gốc giữ nguyên.
- Tệp thông báo bổ sung bản quyền trong thư mục con của crate và tên giấy phép gói Debian. Debian đã qua cài trên môi trường mới bằng APT và QA-02/03 trên Sway ảo, chưa đạt QA-01 và QA-04 trên llvmpipe. Chưa thể nghiệm thu phần cứng. Đang đo Windows và chuẩn hóa báo cáo.

## 2026-12-29 20:05 +07:00 — Tín hiệu game khi vừa khởi động

- Bản thử Windows đầu tiên trên desktop trống ghi CPU 1,3958%, RSS đỉnh 199,61 MiB, 8.999 mã DXGI khác nhau, có 159/8.998 khoảng trên 50 ms (1,7671%). Đã giữ tóm tắt riêng vì đây là bản trước khi sửa nhận diện game. Lượt đo không đủ thời gian hoặc bị che màn hình đã loại.
- Khi mở SuperTuxKart 1.5 toàn màn hình, Windows báo đổi cửa sổ trước lúc GetForegroundWindow cập nhật. Đã tái hiện dưới Win32 và kiểm thử Rust, sửa ở b8e37da để xử lý thông báo hình học mới và kiểm tra lại một lần sau 200 ms khi có chênh lệch. Đã chạy fmt, Clippy, cargo test và toàn bộ target kèm ca GPU, không có thất bại.
- Script dựng từ chối tệp PE x86. Đã thử lại trên gói Windows a250f1ef…3144c9. Xác nhận nâng cấp M4, kiểm tra chữ Việt, D3D11, khôi phục nền khi ẩn giao diện, từ chối ghi đè lúc chạy, DLL đang khóa và cài lại. Đang đo QA-01–04 trên phiên bản sửa. Còn kiểm tra giao diện và chốt bảng kết quả.

## 2026-12-29 20:32 +07:00 — Đối chiếu QA trên hai bộ cài

- Windows a250f1ef…3144c9 chạy chuỗi đo 1080p30 và game sau khi sửa tiêu điểm. Lượt phát 300 giây dùng CPU 1,3125%, RAM đỉnh 199,08 MiB, 8.997/9.000 mã DXGI và 1/8.996 khoảng trên 50 ms. Game phía trước đủ 300 giây, CPU LiveR 0,00130%, bộ đếm 41/44 không thay đổi. Khi thu nhỏ game, DXGI ghi khung mới sau 172,151 ms.
- Đã đối chiếu 33 cặp chuyển focus trên MP4, GIF và WGSL, gồm game toàn màn hình, không viền và dạng cửa sổ đã chọn. Dừng chậm nhất 98,731 ms, tiếp tục theo DXGI chậm nhất 146,241 ms. Game chưa chọn, phim, bỏ dừng tay khi game còn ở trước và tệp lỗi đều đã thử. Sáu lượt benchmark Black Forest ghi 23.623 khung, trung vị thay đổi p95 là −0,128%.
- Đã chạy lại kiểm thử Debian, dựng đúng ELF và .deb giống từng byte với gói đã đo, đối chiếu 42 tệp nguồn và kiểm tra chéo Apple silicon. Đã gỡ đúng ba WSL riêng sau khi giữ tệp .deb cùng bằng chứng. Hai WSL có sẵn vẫn dừng. Còn đối chiếu vùng số ở biên vòng lặp và kiểm tra phần desktop Windows trên gói sau sửa.

## 2026-12-29 20:46 +07:00 — Khôi phục khi Explorer trở lại muộn

- WIN-01 trên bản a250f1ef đã qua kéo và hủy kéo biểu tượng, menu chuột phải, Alt+Tab và Win+D ở cả 100% và 150%, sau đó trả về 125% và ẩn biểu tượng như ban đầu. Đã nhận dạng đủ năm lần chuyển 1799 → 0000 trong 644 mẫu vùng số.
- Khi chạy lại WIN-02, Restart Manager trả 351 sau 30 giây. Đã xác nhận tiến trình Explorer cũ còn cửa sổ XAML kích thước 0, dọn đúng tiến trình cũ và kiểm tra Explorer thay thế phản hồi. Khi desktop không còn WorkerW thật, LiveR cũng có thể chọn nhầm cửa sổ trợ giúp ẩn 166 × 47. Đã bổ sung kiểm tra diện tích và khả năng hiển thị trước khi chọn lớp đó.
- Sửa 845eda7 giữ tín hiệu TaskbarCreated trên cửa sổ điều khiển suốt vòng đời desktop và thử lại có giới hạn khi nhận tín hiệu mới. Đã chạy thử trên Win32, fmt, Clippy và 74 bài của toàn bộ target kể cả GPU. Gói ba683b93…7cf4 cài, nâng cấp, thử khóa DLL, gỡ và cài lại thành công. Ba lượt khởi động lại Explorer liên tiếp có một lượt chờ 16 giây đều khôi phục một nền, không làm thay đổi thiết lập. Đang đo lại bản có thay đổi hành vi này.

## 2026-12-29 21:24 +07:00 — Nghiệm thu thử nội bộ trên đúng gói Windows

- Gói Windows 11.063.054 byte có SHA-256 ba683b93635fd6ed8bdce752c38fee5dfd3a4469fced0a27cad1257d4c2e7cf4, tệp thực thi 5e775df4…84db, trùng bản release và đã đối chiếu 36 tệp đã cài. Đã kiểm tra gỡ sạch và khôi phục môi trường sau thử, giữ nguyên mã băm cấu hình cá nhân. SignTool không tìm thấy chữ ký, còn thiếu máy Windows sạch.
- Mã 845eda7 đạt CPU 1,34375%, Working Set đỉnh 197,5625 MiB, 8.997/9.000 mã DXGI và 87/8.996 khoảng trên 50 ms. Đọc riêng 648 mẫu vùng số cho đủ 5 vòng, không mẫu đen. Độ đều sát giới hạn 1%. Game tự dừng đủ 300 giây không phát sinh thời gian CPU đo được, giữ khung 28/30. Tiếp tục sau 194,645 ms từ lệnh thu nhỏ game.
- Đã đo 33 cặp chuyển game, dừng theo trace chậm nhất 286,385 ms và khung mới DXGI chậm nhất 121,921 ms sau khi nhận sự kiện. DXGI thiếu mã khung cuối của hai lượt WGSL. Sáu lượt benchmark 23.429 khung, trung vị thay đổi p95 −1,816%, riêng cặp ba +9,205%. Kiểm tra độc lập đã tính lại từ CSV.
- Đã xác nhận bản dựng Debian cùng mã nguồn có tệp ELF lệch một byte vị trí dòng trong vùng dữ liệu chỉ đọc sau liên kết, mã thực thi trùng nhau. Đã chuyển sang .deb b4d986e1…eca4 cùng revision, APT mới đã cài trên ảnh sạch 13.8. Đang đo lại trên đúng gói và chốt báo cáo phát hành. Không có DMG hoặc xác nhận phần cứng bổ sung.

## 2026-12-29 21:44 +07:00 — Bàn giao nội bộ và kết thúc phiên M5

- Nhánh liver-m5 giữ các thay đổi tại E:\LiveR, không hợp nhất hoặc gửi ra ngoài. Mã nguồn phát hành 845eda7. Hai bộ cài nằm trong target/windows và target/linux. Đã chạy sha256sum -c với target/SHA256SUMS, đối chiếu thành công cả hai tệp. Kế hoạch và docs/release-0.1.md nêu tình trạng theo từng nền tảng. THIRD_PARTY_NOTICES.md đã qua kiểm tra ngoại tuyến.
- Debian 13.8 amd64 dựng lại từ 48 tệp trùng Git 845eda7, gói 4.765.120 byte có SHA-256 b4d986e13860bc36bbbb69a8b5ad11899476f7acf256a20111bd7b53d8d1eca4. Qua APT sạch, trình chọn, nâng cấp, gỡ, cài lại, chuyển game và khôi phục trên Sway ảo. QA-01 không đạt với CPU 52,6205% và 7,5154% khoảng khung trên 50 ms. Khi tự dừng giữ 31/32 trong 300 giây, CPU 0,000417%. Game lỗi khi thoát trong 6/6 lượt A/B nên QA-04 chưa đủ bằng chứng. Đã tính lại từ CSV cả gói mới và gói đối chiếu trước đó.
- Đã kiểm tra lại Windows bằng verify.py và bốn lệnh Cargo chéo cho Apple silicon. Đã gỡ bản Windows dùng cho QA, trả 125%, 1920 × 1080, ẩn biểu tượng, kiểm tra lại mã băm cấu hình gốc, không còn tiến trình thử. Sau khi xác nhận gói và lưu bằng chứng, đã gỡ đúng các môi trường WSL tạm và đưa các thư mục tạm lớn của M5 vào Thùng rác. Hai WSL có sẵn vẫn dừng.
- Hoàn thành hai gói thử và báo cáo trên thiết bị hiện có. Chưa qua điều kiện phát hành M5. Chưa có máy Windows sạch, máy Mac, GPU Linux thật, xác minh ngủ/thức và cắm rút màn hình vật lý, chữ ký và xác nhận đầy đủ quyền phân phối. Hai lượt WGSL còn thiếu mã DXGI cuối. Không phát hành công khai.
