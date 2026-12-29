# LiveR 0.1.0 · Kiểm tra lại Debian 13 từ mã 845eda7

**Bản thử nội bộ.** Mã tại [845eda7b3742c05b3ecf5fb1475c6520c4abae37](source-revision.txt) sửa cách theo dõi Explorer trên Windows. Đây là lượt dựng mới bằng Debian 13.8 và kiểm thử riêng trên gói mới. Giữ [kết quả gói trước](../README.md) để đối chiếu. Cả hai gói có số phiên bản 0.1.0 nên phải dùng [SHA-256](new.sha256) để phân biệt.

| Hiện vật | Gói mới từ 845eda7 | Gói trước, đã đối chiếu đến b8e37da |
|---|---|---|
| `liver_0.1.0_amd64.deb` | 4.765.120 byte · `b4d986e13860bc36bbbb69a8b5ad11899476f7acf256a20111bd7b53d8d1eca4` | 4.762.524 byte · `b24333227514a112664be8c20682fca9e8d77b8812bb5144b3ebc6b562646588` |
| `/usr/bin/liver` | 19.193.160 byte · `2d1c76d1e53150b62e661f7f0215f89ba37b0840306c4dda3104d506a3a06afb` | 19.193.168 byte · `1f26d7fa7c8f87ffd8fecc3ae88a88ce5e4e4b3d1402df03c58a45ce3927cc36` |

## Những gì đã thay đổi

[Đối chiếu 48 tệp](snapshot-proof.txt) với Git, [mã nguồn](source.sha256) và [thành phần đóng gói](packaging.sha256). Chỉ bốn tệp Rust đổi so với lần trước. Kiểm tra trên Debian mới nhập từ [ảnh trixie-slim amd64](../image.txt), dùng Rust và Cargo 1.101.0, đồng thời tối đa ba công việc Cargo. Cài phụ thuộc Debian, tải toolchain và `cargo fetch --locked --target x86_64-unknown-linux-gnu` trước khi bật `CARGO_NET_OFFLINE=true`. [Nhật trình rút gọn](checks-845eda7.txt) ghi kiểm tra định dạng, dựng release, ShellCheck, thử bộ đóng gói, Clippy, bộ kiểm thử mặc định, tất cả target và kiểm tra điểm ảnh Vulkan. Các lệnh đều trả 0.

[So sánh ELF theo từng phần](elf-proof.txt) xác nhận `.text` dài 8.849.029 byte, cùng SHA-256 `95da5ff6e34447e50b7641bac29f42e7199108a8c3ae44c14e10170aa7d0f4a3`. Mọi phần có quyền thực thi, bảng program header, [danh sách thư viện cần nạp](needed.txt), [control](control.txt), tệp desktop và thông báo đều trùng từng byte. Chênh lệch nằm ở bốn phần sau.

- `.data.rel.ro` khác một byte ở offset 0x3b0. Bản ghi vị trí chẩn đoán của lệnh `path.parent().unwrap()` vẫn trỏ vào `src/main.rs`, cột 59. Số dòng đổi từ 442 sang 451 do thêm chín dòng dưới `#[cfg(windows)]`.
- `.note.gnu.build-id` ghi định danh mới. Bảng ký hiệu `.symtab` và chuỗi `.strtab` có sáu tên đổi phần đuôi do LLVM tạo. Các trường địa chỉ và kích thước của 42.175 mục vẫn khớp. Bảng chuỗi giảm sáu byte và vị trí bắt đầu của bảng section header giảm tám byte.

## Máy sạch và vòng đời gói

- [Cài sạch](clean-test.txt) trên WSL2 riêng, Debian 13.8 amd64, Sway 1.10.1 headless và Wayland. UID 1000, không Rust, trình biên dịch hay gói `-dev`. Chạy đúng tệp release trước khi cài lỗi 127 vì thiếu bốn thư viện GStreamer. APT với `--no-install-recommends` tải 139 MB, cài thêm LiveR và 240 gói. [Bảng đối chiếu](inventory-comparison.txt) xác nhận danh mục trước và sau cài trùng [184 gói cơ sở](../clean-base.tsv) và [425 gói sau cài](../clean-final.tsv) của máy thử trước. [Cả 16 điều kiện Depends đều thỏa](runtime-proof.txt). Nguồn và giấy phép xem [THIRD_PARTY_NOTICES.md](../../../../../../THIRD_PARTY_NOTICES.md). Gói không kèm các thư viện hệ thống.
- Từ `gio launch /usr/share/applications/liver.desktop`, dùng con trỏ ảo Wayland bấm Áp dụng và xác nhận cấu hình đã ghi `Scene`. Mở MP4 và kiểm tra thư viện OpenH264, bộ tách MP4, bộ phân tích H.264 và Vulkan llvmpipe thực sự được nạp. [Sau SIGKILL](clean-apply.txt), kiểm tra vùng nền trở về như ban đầu, gỡ gói, xác minh tệp cấu hình LiveR, Sway và MP4 còn nguyên, rồi cài bản thử trước trace `0.1.0~trial1`.
- [Nâng cấp, gỡ và cài lại](lifecycle.txt) đúng gói mới. Mỗi lần đều so tệp thực thi và thông báo, chạy lại MP4, đóng cưỡng bức, kiểm tra mã băm người dùng và tình trạng APT. Các công cụ đo bổ sung được cài sau khi kiểm tra vòng đời thành công.

## Đo trên gói đã cài

[Môi trường](environment.txt) dùng WSL2, Debian 13.8 amd64, Intel Core i5-10300H với 8 bộ xử lý logic, nguồn AC, Sway 1.10.1 headless pixman và một đầu ra 1.920 × 1.080 ở 60 Hz. [Bộ công cụ](qa-tools.tsv) và [đầu vào](fixtures.sha256) giữ cùng phiên bản và tệp mẫu với lượt cũ. Giải mã OpenH264 và Vulkan llvmpipe chạy trên CPU. Không có đầu ra hay phép đo tải và bộ nhớ GPU vật lý.

Dùng [quy trình 30 giây làm nóng, 300 giây lấy mẫu](../../../../specs/2026-12-27-liver-qa.md) và [cùng phép nhận dạng điểm ảnh như lần trước](../README.md). Mỗi tệp CSV tài nguyên có 301 mốc cách nhau một giây. Cửa sổ quản lý đã đóng, bộ đếm chạy qua `LIVER_TRACE_FRAMES=1`. Chạy `python ../verify.py 845eda7` từ thư mục này để tính lại các bảng.

| Chế độ | CPU toàn máy của LiveR | RSS đỉnh | Thời gian |
|---|---:|---:|---:|
| [Tắt](off.txt) · [mẫu](off.csv) | 0% | 0 MiB | 300,000255 s |
| [Phát](active.txt) · [mẫu](active.csv) | 52,6205% | 205,6641 MiB | 300,004036 s |
| [Dừng tự động](paused.txt) · [mẫu](paused.csv) | 0,000417% | 202,5977 MiB | 300,000357 s |

**QA-01 chưa đạt.** CPU vượt 3%, độ đều vượt giới hạn 1%. [Sway ghi nhận](active-frames.csv) 8.956/9.000 khung dự kiến, thiếu 0,4889%. Có 673/8.955 khoảng trên 50 ms, tức 7,5154%. Lớn nhất 78,078 ms. [Phân tích](frame-summary.txt) nhận đúng cả năm cặp 1799 → 0000, với khoảng nối vòng 40,117, 74,946, 34,863, 60,543 và 34,371 ms. Không có mẫu lệch bit hay vùng số tối hoàn toàn. Vẫn có thể sót một khung hoặc nháy đen giữa hai lần chụp. [Trace ứng dụng](active-trace.csv) có 8.997 bộ đếm trình khung khác nhau trong cùng khoảng. Số đếm này không thay thế phép đo nhìn thấy trên Sway.

**QA-03, tải lúc dừng đạt trên máy ảo.** Mines toàn màn hình kích hoạt dừng sau 2,0033 ms từ sự kiện IPC tới lúc đọc trace. Trong quãng đo 300 giây, CPU tăng một tick (309 → 310), [bộ đếm](paused-trace.csv) giữ nguyên 31 khung trình, 32 khung đã giải mã và 0 vòng. Khi chuyển về desktop trống, lệnh trình khung kế tiếp được ghi sau 34,9415 ms. [Sway trả lại đúng khung số 0031](wake.txt) sau 35,9742 ms.

### QA-04 · Chưa thể nghiệm thu

[Nhật trình](game-runs.txt) ghi sáu lượt SuperTuxKart 1.4 trên OpenGL llvmpipe, sau một lượt làm nóng riêng. Cùng bản đồ Black Forest, hạt giống 117, 4 xe, độ khó 1, tắt âm thanh và VSync, fullscreen 1.920 × 1.080. Thứ tự A1/B1, B2/A2, A3/B3. A là LiveR đã thoát. B chạy MP4 rồi để game tự kích hoạt dừng. Cả ba lần B đều giữ bộ đếm ổn định tới khi game kết thúc toàn màn hình.

[Khoảng gửi buffer](game-frames.csv) lấy từ `WAYLAND_DEBUG=client` riêng cho game. Đếm `wl_surface.commit` có `wl_surface.attach` với buffer mới. Mỗi lượt có 108 lần gửi. Khoảng nạp duy nhất trên 3 giây đều tại vị trí 25. Dùng toàn bộ 82 khoảng sau nạp, sắp tăng dần và lấy phần tử thứ `ceil(0,95 × n)`. Không dùng FPS trung bình để suy ra p95.

| Cặp | p95 A, ms | p95 B, ms | (B/A − 1) × 100% |
|---|---:|---:|---:|
| 1 | 502,741 | 353,000 | −29,785% |
| 2 | 420,225 | 368,935 | −12,205% |
| 3 | 607,230 | 388,087 | −36,089% |

Trung vị **−29,785%** nằm trong giới hạn 5% của chỉ số đối chiếu. Game gặp SIGSEGV khi thoát sau khi ghi tổng kết trong cả sáu lượt, gồm cả ba lượt không bật LiveR. Cùng phương pháp trên [gói cũ](../README.md) cho trung vị +10,123% dù mã máy giống nhau. Độ dao động lớn và việc dựng hình bằng CPU không cho phép kết luận LiveR làm game nhanh hơn. Vẫn cần thử nghiệm ổn định trên GPU vật lý.

### LNX-02 và QA-02 · Chuyển ứng dụng trên Sway

Mỗi nguồn có năm lần chuyển từ workspace trống sang Mines toàn màn hình và ngược lại, sau đó năm lần ở chế độ không viền. Ở chế độ không viền, ẩn thanh Sway trong phiên thử, kiểm tra cửa sổ tại (0, 0) có kích thước 1.920 × 1.080 và `fullscreen_mode = 0`, rồi khôi phục thanh. Cả 30 lượt đều ghi nhận lệnh trình đúng khung tiếp theo.

| Nguồn | Số lượt | Từ IPC đến trace dừng | Từ IPC đến lệnh trình tiếp |
|---|---:|---:|---:|
| [MP4](policy-video.txt) · [dữ liệu](video-transition.csv) | 10 | 0,750–7,022 ms | 25,305–42,844 ms |
| [GIF](policy-gif.txt) · [dữ liệu](gif-transition.csv) | 10 | 0,854–3,185 ms | 9,463–45,099 ms |
| [WGSL](policy-scene.txt) · [dữ liệu](scene-transition.csv) | 10 | 0,619–16,763 ms | 5,896–24,454 ms |

Mốc bắt đầu là lúc bên đo nhận sự kiện IPC workspace. Trace phản ánh bộ đếm trong ứng dụng. [Vùng số quan sát trên Sway](visible-transitions.txt) hiển thị đúng khung MP4 kế tiếp ở cả 10 lượt sau 32,821–44,086 ms. GIF và cảnh chỉ có thời gian từ trace. Cả ba loại tiếp tục chạy với cửa sổ thường Foot và Mines chưa được chọn trong cửa sổ nổi, dừng với phim mpv toàn màn hình và với Mines đã chọn.

### LNX-01, LNX-03 và QA-03 · Thao tác và khôi phục

- [Từ trình khởi chạy](functional.txt), áp dụng cảnh bằng con trỏ Wayland, xác nhận nền chuyển động, tạm dừng rồi tiếp tục. Ctrl+F9 và Ctrl+F8 đổi workspace, thanh Sway vẫn có mặt. Esc ẩn cửa sổ, mở lại qua tệp desktop giữ cùng PID. Thoát bình thường và SIGKILL đều trả ảnh đầu ra về SHA-256 `bd663ab1bf8033e78ca93d67bd7abd27a1df9c8be6a6158af2a1d1d4875c5824`. Mở lại sau SIGKILL khôi phục lựa chọn cuối.
- [Hộp chọn Zenity](picker.txt) đã thêm MP4 rồi GIF vào thư viện. Lúc mới chọn GIF, cấu hình vẫn giữ MP4 đang hoạt động. Bấm Áp dụng từng nguồn làm thay đổi mục đã lưu và tạo chuyển động trên đầu ra Sway. Mở lại cửa sổ quản lý giữ PID. Mã băm tệp nguồn không đổi.
- [Hai lý do dừng](manual.txt) được kiểm tra riêng với MP4, GIF và cảnh. Dừng tay, vào và thoát Mines, nền chỉ chạy lại khi bỏ dừng tay. Tiếp đó giữ seat0 tập trung vào Mines đã liệt kê, chuyển riêng con trỏ qa2 đến trình quản lý và bấm tiếp tục. Cờ thủ công về 0, cờ game bằng 1. Bộ đếm giữ nguyên suốt 40 lần kiểm tra cách nhau 250 ms với từng nguồn. Đóng Mines mới thấy bộ đếm tăng. Thứ tự các trường trong bộ số là thời gian ns, số khung trình, số khung giải mã, số vòng, cờ dừng chung, thủ công, fullscreen, game liệt kê, mất màn hình và tên bộ giải mã.
- [Mất đầu ra](recovery-outputs.txt) bằng lệnh vô hiệu hóa HEADLESS-1 làm dừng cả ba nguồn. Từ lệnh bật lại đến khi thấy bộ đếm tiến lên mất 333,672 ms với MP4, 281,183 ms với GIF và 281,694 ms với cảnh. [Tệp mất, MP4 bị cắt và GIF lỗi muộn](recovery-missing.txt) vẫn cho phép mở trình quản lý và giữ tham chiếu. Khởi chạy lại với nguồn hợp lệ phát được MP4.

**Quyết định.** Giữ nhãn thử nghiệm nội bộ. QA-01 chưa đạt, QA-04 chưa đủ cơ sở nghiệm thu. Chưa thử GPU và màn hình vật lý, cắm rút cáp thật, ngủ và thức máy hoặc kéo thả tệp trong đợt này. Chưa có chữ ký hay xác nhận quyền phân phối LiveR.
