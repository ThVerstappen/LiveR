# LiveR 0.1 · Kết quả M3 ngày 28/12/2026

Đã chạy MP4/H.264, GIF và cảnh WGSL trên **Windows 11 x64** và **Debian 13 với Sway ảo**. Hai môi trường dùng cùng tệp 1080p30 dài 60 giây. Mỗi lần phát liên tục đều qua năm vòng. Trên Apple silicon mới kiểm tra biên dịch chéo. Phạm vi người dùng chốt cho M3 là hoàn thành mã đa nền tảng, đo trên máy sẵn có và công bố rõ phần chưa nghiệm thu.

[Hướng dẫn chạy và tự tạo mẫu](../../../../tests/fixtures/README.md) · [Kế hoạch M3](../../plans/2026-12-27-liver.md) · [Quy trình QA](../../specs/2026-12-27-liver-qa.md)

## QA-01 · Phát lặp video

Mỗi lượt dùng bản release, một đầu ra 1920 × 1080 ở 60 Hz, làm nóng 30 giây rồi lấy 300 mẫu cách nhau một giây. Hai môi trường dùng máy i5-10300H, 8 bộ xử lý logic. Tệp nguồn có 1.800 khung đánh số. SHA-256 là `dd3668f42af660266fbf86662d0e4752e43f72ef9d731c64ddc568752cff3822`.

| Chỉ số | Mục tiêu | Windows · Intel UHD, D3D11 + DX12 | Sway ảo · OpenH264 + llvmpipe |
|---|---:|---:|---:|
| CPU trung bình toàn máy | ≤ 3% | 1,4941% | 44,0596% |
| RAM thường trú đỉnh | ≤ 256 MiB | 198,67 MiB | 190,37 MiB |
| Khung mới quan sát được | ≥ 8.910/9.000 | 8.998 | 8.955 |
| Khoảng cách trên 50 ms | ≤ 1% | 87/8.997 (0,9670%) | 524/8.954 (5,8521%) |
| Khoảng cách dài nhất | | 66,66 ms | 82,82 ms |

**Windows nằm trong bốn ngưỡng đo được.** Tỉ lệ khoảng cách dài sát mức 1%. Chỉ dùng số liệu làm mốc so sánh cho cấu hình này. Bộ đếm hệ điều hành [DXGI](https://learn.microsoft.com/windows/win32/api/dxgi/ns-dxgi-dxgi_frame_statistics) xác nhận mã và thời điểm trình khung của chuỗi hoán đổi. Nó không đọc nội dung điểm ảnh. Mỗi lần chuyển vòng cách nhau ba chu kỳ quét. Chưa xác nhận bằng quan sát quang học rằng màn hình Windows không chớp đen. Tải 3D trung bình 32,79% và VideoDecode 7,38% trên GPU tích hợp cần được đối chiếu khi đo ảnh hưởng tới game ở M5.

Xem [phương pháp và lượt loại](windows/method.txt), [kết quả](windows/active.txt), [300 mẫu đang phát](windows/active.csv), [nhật trình DXGI](windows/frames.txt), [mốc đã thoát](windows/exited.csv) và [các đường giải mã riêng](windows/decoder.txt).

**Sway ảo chưa đạt ngưỡng CPU và khoảng cách khung hình.** Trong WSL2, cả OpenH264 và phần dựng hình Vulkan đều chạy trên CPU. Các luồng llvmpipe dùng 86,87% thời gian CPU của LiveR. Phép đo riêng ước tính giải mã 5,84 ms CPU/khung, đổi bố trí YUV sang NV12 1,32 ms và tải texture trên luồng chính 0,56 ms. Shader chuyển YUV sang RGB nằm trong tải dựng hình. Không cộng các phép đo riêng này với nhau. Kết quả không đại diện cho Linux có GPU vật lý.

Quan sát vùng mã số trên **đầu ra Sway tách biệt** nhận dạng đủ năm cặp 1799 → 0000. Không mẫu nào đen hoặc không khớp. Có thể bỏ lỡ cập nhật giữa hai lần đọc. Xem [bản dựng và cấu hình](linux/build.txt), [phép đo](linux/active.txt), [mẫu tài nguyên](linux/active.csv), [số khung thực đọc được](linux/frames.csv), [phân tích CPU](linux/profile.txt) và [mốc đã thoát](linux/off.csv).

## QA-03 · Dừng và phát lại

| Trường hợp | CPU toàn máy | Khung gửi / giải mã khi dừng | Bằng chứng phát tiếp |
|---|---:|---:|---|
| Windows, Space, 300 giây | 0,00195% | 31 / 32 | DXGI ghi nhận khung 32 sau 30,50 ms từ lệnh tiếp tục |
| Windows, `game.exe` thử nghiệm | Chưa đủ 300 mẫu | 47 / 48 | Khi mất tiêu điểm, LiveR gửi khung 48. Khoảng tự dừng liên tục 116,94 giây gồm phần làm nóng |
| Sway ảo, Mines toàn màn hình, 300 giây | 0% ở độ phân giải 100 Hz | 82 / 83 | Mã trên đầu ra đổi từ 0081 sang 0082 sau 77,74 ms từ lệnh đổi workspace |

Trên **Windows**, khi bỏ dừng tay trong lúc cửa sổ thử còn ở trước, trạng thái chuyển từ `Paused` sang `Game`. Các lượt tự dừng bị đổi tiêu điểm không được nối lại. Thời gian CPU 300 giây ở dòng đầu chỉ thuộc bài dừng tay. Hai bộ đếm và mã DXGI giữ nguyên. Cả 300 mẫu GPU 3D và VideoDecode đều bằng 0. Việc đo game thật trên Windows trong 5 phút liên tục còn mở.

Xem [điều kiện thử](windows/qa03.txt), [bộ đếm khi dừng tay](windows/paused.txt), [mẫu CPU và GPU](windows/paused.csv), [mốc phím Space](windows/paused-events.csv), [nhật trình cửa sổ game](windows/game.txt), [mốc bỏ cờ dừng tay](windows/game-events.csv) và [mẫu ngắn bị ngắt](windows/game-partial.csv).

Trên **Sway ảo**, Mines kích hoạt trạng thái toàn màn hình sau 0,711 ms tính từ tín hiệu IPC. Đã thử cả ba nguồn khi dừng tay, vào game, thoát game và tiếp tục. Một phép thử riêng dùng hai bộ nhập liệu trong cùng phiên Sway. Mines vẫn có tiêu điểm chính trong lúc gửi Space cho LiveR. Cả ba nguồn đều đứng yên cho tới khi đóng Mines.

Xem [thử ba nguồn](linux/smoke.txt), [trạng thái và thời điểm hiển thị](linux/paused.txt), [300 mẫu khi dừng](linux/paused.csv), [bỏ dừng tay khi game còn ở trước](linux/dual-seat.txt) và [kiểm tra lại sau khi sửa](linux/final-build.txt).

## Cách kiểm chứng và giới hạn

Chạy `python docs/superpowers/qa/2026-12-28-m3/verify.py` từ gốc kho mã với Python 3.10 trở lên để tính lại các bảng bằng thư viện chuẩn. Các CSV tài nguyên có 301 dòng dữ liệu gồm mốc 0 và 300 khoảng lấy mẫu. Không cộng bộ nhớ GPU dùng chung vào Working Set.

- Lượt dài Windows dùng `2ce7a42`, lượt Sway dùng `a16275f`. Nhật trình gắn mã băm với đúng phiên bản đo. Bản sau đó được kiểm thử lại riêng, không gán số đo cũ cho tệp thực thi mới.
- Trên [Apple silicon](macos.txt), đã kiểm tra mã Rust và thư viện ARM64 với metadata GStreamer cho macOS. Chưa chạy AppKit, VideoToolbox hay Metal trên máy Mac.
- Chưa đo Linux với VA và GPU vật lý. Trên Sway dùng đối số dòng lệnh để chọn nguồn. Không dựa vào thao tác thả tệp của winit trên Wayland.
- Bài preview-focus trên Sway headless không quan sát được tín hiệu mất tiêu điểm khi chuyển sang Mines, nên giữ nhãn chưa nghiệm thu cho preview trên compositor này. Wallpaper mode vẫn được kiểm tra bằng IPC.
- Các bộ giải mã phần mềm được nạp từ môi trường thử. Quyền phân phối, thử cài trên máy sạch và so sánh thời gian khung hình của game thuộc M5. Không phát hành bộ cài ở M3.
