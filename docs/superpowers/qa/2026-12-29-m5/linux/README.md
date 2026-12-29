# LiveR 0.1.0 trên Debian 13 amd64 và Sway · 29/12/2026

**Lượt mới nhất ở [845eda7](845eda7/README.md).** Cùng phiên bản 0.1.0 có hai gói với mã băm khác nhau. Thư mục con lưu phép kiểm tra, cài đặt và các số đo của bản mới. Các bảng bên dưới chỉ áp dụng cho gói cũ có SHA-256 bắt đầu bằng `b2433322`. Từ thư mục này chạy `python verify.py 845eda7` để tính lại số liệu mới, hoặc `python verify.py` để kiểm tra lượt cũ.

**Bản thử nội bộ. Chưa đạt điều kiện phát hành.** Máy Debian chạy trong WSL2, một màn hình ảo và trình điều khiển đồ họa bằng phần mềm. Tải CPU và độ đều khung hình khi phát video đều vượt ngưỡng. Chưa xác minh trên máy Debian có GPU và đầu ra vật lý.

## Hiện vật và môi trường

| Mục | Kết quả |
|---|---|
| Bộ cài | `liver_0.1.0_amd64.deb`, 4.762.524 byte. SHA-256 `b24333227514a112664be8c20682fca9e8d77b8812bb5144b3ebc6b562646588` |
| Tệp chạy | `/usr/bin/liver`, 19.193.168 byte. SHA-256 `1f26d7fa7c8f87ffd8fecc3ae88a88ce5e4e4b3d1402df03c58a45ce3927cc36` |
| Thông báo | `/usr/share/doc/liver/copyright`, 471.933 byte. SHA-256 `0f44abfd0c807872f2346799484509408275667a5934cdde942315a0b8bf94c8` |
| Máy | Intel Core i5-10300H, 8 bộ xử lý logic, host cắm nguồn. Debian 13.8, kernel `6.18.33.2-microsoft-standard-WSL2` |
| Đầu ra | Sway 1.10.1, Wayland headless, pixman. `HEADLESS-1` 1.920 × 1.080, 60 Hz, tỉ lệ 1, thanh Sway 24 px |
| Đồ họa | Vulkan Mesa 25.0.7, llvmpipe LLVM 19.1.7 và `openh264dec` dùng CPU. Không có phép đo tải, bộ nhớ hay giải mã GPU vật lý |
| Đầu vào | `target/fixtures/1080p30.mp4`, MP4 H.264 1080p30, 60 s, 1.800 khung đánh số. SHA-256 `dd3668f42af660266fbf86662d0e4752e43f72ef9d731c64ddc568752cff3822`. GIF dùng `tests/fixtures/transparent.gif` với tên cục bộ `pattern.gif`. [Mã băm mẫu bổ sung](fixtures.sha256) |

## Dựng và cài

- Dùng các bản Debian riêng nhập từ cùng [ảnh trixie-slim amd64 đã kiểm tra mã băm](image.txt). Máy dựng có Rust 1.101.0, Cargo 1.101.0 và SDK. Máy chạy không cài Rust, trình biên dịch C/C++ hay gói `-dev`. Thử với UID 1000 trong phiên Sway và thư mục cấu hình riêng, tắt XWayland.
- [Mã nguồn](source.sha256) ở lần dựng tương ứng phần Rust `dfde021`. Ở [lần kiểm tra cuối](final-checks.txt) với [mã Rust b8e37da](final-source.sha256), phần nhận diện cửa sổ mới chỉ thay đổi hành vi trên Windows. Trên Linux `cfg!(windows)` luôn sai. Đã chạy lại định dạng, Clippy, bài kiểm thử mặc định, dựng release và đóng gói. Cả ELF lẫn gói Debian trùng từng byte với gói đã đo. [Nhật trình](gates.txt) ghi định dạng, Clippy, kiểm thử mặc định, tất cả target và kiểm thử điểm ảnh Vulkan vốn bị bỏ qua ở lượt mặc định. Tất cả lệnh trả 0.
- [Quy trình](build.md) và [nhật trình dựng](package.txt). Các tệp được đóng gói thuộc root. Chỉ có tệp chạy, tệp desktop và thông báo. `dpkg-shlibdeps` cảnh báo bộ nạp glibc có diversion trên Debian dùng merged-/usr. Đã đối chiếu với `ldd` và thực thi trên máy chạy tách biệt. Khi có `CARGO_BUILD_TARGET`, [thử nghiệm cũ](target-before-fix.txt) đóng nhầm ELF ở đường dẫn mặc định. [Sau sửa](target-after-fix.txt), lấy đúng tệp do Cargo trả về. Dựng lại trên cùng máy cho cùng SHA-256 gói.
- [Phiên bản, gói nguồn và dung lượng cài trực tiếp](dependencies.tsv) lần lượt là tên, phiên bản, tên nguồn Debian, phiên bản nguồn và Installed-Size tính bằng KiB. [Giấy phép, nguồn và các quyền còn phải rà soát](../../../../../THIRD_PARTY_NOTICES.md) cùng [mã băm tệp copyright](copyright-hashes.tsv) và [công cụ QA](qa-tools.tsv). Thư viện hệ thống do APT cung cấp. Gói giữ tệp thông báo ở tên chuẩn `copyright` vì Debian slim loại tài liệu khác theo cấu hình dpkg.
- [Bản thử](trial.txt) là mã trước khi thêm trace, đóng thử với phiên bản `0.1.0~trial1`, không có bản Debian phát hành trước đó. [Vòng APT](lifecycle.txt) nâng cấp lên 0.1.0, gỡ, cài lại, mở nguồn MP4, kiểm tra bộ giải mã và khôi phục vùng nền sau SIGKILL. Kiểm tra mã băm cấu hình LiveR, Sway và MP4 sau từng bước. Trước khi thêm công cụ QA, đã thử lại vòng này với tệp thông báo cũ. [So sánh thư mục giải nén](notice-only-diff.sha256) xác nhận chỉ tài liệu thay đổi. Đợt cuối chạy lại vòng APT với gói mới.
- Mốc đo khi đã thoát lấy trước lần thay tài liệu, không có tiến trình LiveR. Các bài đo có ứng dụng đều chạy trên gói cuối ghi ở trên.

## Cách đối chiếu QA-01 và QA-03

Đóng cửa sổ quản lý. Sau 30 giây làm nóng, đọc 301 mốc cách nhau 1 giây, gồm đầu và cuối quãng đo, theo CLOCK_MONOTONIC. Cộng tick user và system từ `/proc/<pid>/stat` của LiveR và các tiến trình con đang chạy. CPU toàn máy bằng mức tăng tick chia 100 tick/s, thời gian và 8 CPU logic, nhân 100%. Cộng VmRSS trong `/proc/<pid>/status`. Các mẫu không thấy tiến trình con. Tiến trình đo và Sway nằm ngoài nhóm trên. Hai cột `system_ticks` và `idle_ticks` ghi tổng tick và thời gian rỗi gồm iowait của máy ảo.

Đầu ra dùng `zwlr_screencopy_manager_v1` phiên bản 2, `capture_output_region` và `copy_with_damage`. Đọc vùng 384 × 144 ở (768, 468) trên riêng đầu ra thử của Sway. Lấy kênh xanh lá ≥ 128 tại mỗi vị trí cách 4 px, bắt đầu từ (2, 2). So 3.456 bit này với 1.800 mẫu GRAY8 ≥ 126 cắt cùng vùng từ MP4 gốc, giải mã độc lập trên máy dựng bằng `avdec_h264`. Khoảng cách Hamming tối thiểu giữa hai mẫu là 43. Chấp nhận sai không quá 21 bit. Lấy thời gian từ sự kiện ready của Sway, loại số khung lặp kề nhau. Bộ quan sát có thể bỏ lỡ một thay đổi ngắn giữa hai lần chụp. Không dùng số lần gửi lệnh vẽ để thay cho khung nhìn thấy được.

[Chuỗi đầu ra Sway](active-frames.csv) ghi thời gian ns, số khung nguồn và số bit khác. [Đối chiếu](frame-summary.txt) cho 8.970 mẫu, không mẫu nào lệch bit, không thấy vùng số tối hoàn toàn. Năm lần chuyển 1799 → 0000 cách nhau từ 36,41 đến 42,96 ms tính giữa hai khung liền kề. 29 lần nhảy hai số giữa các mẫu. [Trace](active-trace.csv) cùng khoảng đo có 8.999 bộ đếm trình khung khác nhau. Kết quả bên dưới tính 9.000 khung kỳ vọng theo thời gian.

| Chế độ | CPU LiveR | RSS đỉnh | Kết quả |
|---|---:|---:|---|
| [Tắt](off.txt) · [mẫu](off.csv) | 0% | 0 MiB | 300,000082 s |
| [QA-01](active.txt) · [mẫu](active.csv) | 44,6500% | 196,14 MiB | 8.970/9.000 khung, thiếu 0,333%. Có 478/8.969 khoảng trên 50 ms, tức 5,3295%, lớn nhất 75,494 ms. Không đạt CPU và độ đều. |
| [QA-03](paused.txt) · [mẫu](paused.csv) | 0,0000% | 202,15 MiB | 300,000385 s. CPU giữ 335 tick, bộ đếm trình và giải mã giữ nguyên 33 và 34. |

[Trace Mines toàn màn hình](paused-trace.csv) ghi dừng sau 0,7562 ms từ sự kiện IPC, theo thời điểm đọc trace. Khi chuyển lại workspace trống, khung mới đầu tiên được gửi sau 31,5981 ms. [Đầu ra Sway](wake.txt) nhận đúng số 0033 sau 32,8639 ms, tiếp nối 33 khung đã trình trước lúc dừng. Chạy `python verify.py` tại thư mục này để tính lại từ dữ liệu đã lưu.

## QA-04 · Cách đo và giới hạn

SuperTuxKart `1.4+dfsg-5+b1` trong Debian chạy OpenGL llvmpipe toàn màn hình. Dùng cùng cấu hình, bộ đệm shader đã làm nóng, tắt nhạc và hiệu ứng âm thanh, tắt VSync, cùng bản đồ Black Forest và hạt giống 117. Lệnh trong [nhật trình sáu lượt](game-runs.txt) dùng `--race-now --track=black_forest --numkarts=4 --difficulty=1 --seed=117 --profile-time=4`. Bốn giây mô phỏng cần nhiều thời gian thực hơn do tải dựng hình bằng CPU. A tắt hẳn LiveR. B phát MP4 1080p30 rồi để game toàn màn hình tự kích hoạt dừng. Thứ tự A1/B1, B2/A2, A3/B3. Chi tiết IPC của B cho phép đối chiếu lúc cửa sổ game đóng và lúc nền phát lại.

Bản game này chỉ ghi FPS trung bình và số bước nội bộ. Đặt `WAYLAND_DEBUG=client` riêng cho tiến trình game trên desktop thử để lưu mốc `wl_surface.commit` sau mỗi `wl_surface.attach` có buffer mới. Không lấy nghịch đảo FPS. [Dữ liệu](game-frames.csv) giữ cả giai đoạn nạp. Cả sáu lượt đều có 108 lần gửi và đúng một khoảng nạp trên 3 giây ở vị trí 25. Bỏ 25 khoảng đầu, lấy cả 82 khoảng tiếp theo của mỗi lượt. Dùng khoảng cách giữa các lần gửi buffer liên tiếp tính theo ms, lấy phần tử thứ `ceil(0,95 × n)` sau khi sắp tăng dần, rồi tính `100 × (B/A − 1)` cho từng cặp.

Đây là phép đối chiếu thời gian gửi khung game tới Wayland. Chưa đo thời gian trình khung trên GPU vật lý. SuperTuxKart báo lỗi SIGSEGV khi thoát sau khi ghi tổng kết, kể cả khi ứng dụng nền đã tắt. Không dùng kết quả này để duyệt phát hành.

| Cặp | p95 A, ms | p95 B, ms | Thay đổi |
|---|---:|---:|---:|
| 1 | 529,274 | 582,851 | +10,123% |
| 2 | 501,768 | 424,932 | −15,313% |
| 3 | 514,355 | 589,393 | +14,589% |

Trung vị **+10,123%**, cao hơn giới hạn 5%. Kết quả dao động giữa các lượt, không đủ quy nguyên nhân cho LiveR. Ở cả 3 lượt B, trace cho thấy bộ đếm dừng khi SuperTuxKart phủ màn hình và chỉ đổi lại sau khi cửa sổ game mất cờ toàn màn hình.

## LNX-01–03, QA-02 và các trường hợp khôi phục

**LNX-01.** Trên [máy sạch](clean-install.txt), dùng đúng ELF cuối trước khi cài nhận lỗi 127, thiếu libgstvideo, libgstbase, libgstreamer và libgstapp. Cài đúng gói qua APT với `--no-install-recommends` tăng từ [184 gói](clean-base.tsv) lên [425 gói](clean-final.tsv), gồm LiveR và 240 gói khác, tải 139 MB. APT ước tính 561 MB bổ sung, không tính đủ phần ứng dụng vì gói nội bộ chưa khai báo Installed-Size. Kích thước tệp thực nằm trong [package.txt](package.txt). `apt-get check`, `dpkg --audit` và `ldd` không báo thiếu. Dùng `gio launch` mở desktop entry với UID 1000. Phát MP4 từ cấu hình đã đặt trước và đối chiếu thư viện OpenH264, bộ tách MP4, bộ phân tích H.264 và llvmpipe đang nạp. Lệnh click qua IPC ban đầu không ghi được lựa chọn trên seat trống. [Thử lại trên cùng máy sạch](clean-apply.txt) với con trỏ ảo Wayland, bấm **Áp dụng** đã ghi `Scene`. Nhận 31 mẫu đầu ra trong khoảng một giây. SIGKILL phục hồi vùng nền, gỡ và cài lại đều giữ nguyên mã băm cấu hình LiveR, Sway và video.

Trong [phiên thử giao diện](functional.txt) dùng đúng gói sau khi bổ sung công cụ QA, `gtk-launch liver` mở ứng dụng. Đã đưa sự kiện qua `zwlr_virtual_pointer_v1` để bấm **Áp dụng** với cảnh có sẵn rồi xác nhận tệp cấu hình đã ghi `Scene` và vùng ngoài cửa sổ có chuyển động. Nút tạm dừng và tiếp tục hoạt động. **Thêm tệp** mở hộp chọn Zenity và có thể hủy. Chưa thử thao tác kéo thả trong đợt này.

**LNX-02 và QA-02.** Đã kiểm tra thanh Sway và phím tắt Ctrl+F9, Ctrl+F8 đổi workspace. Thử Mines cửa sổ nổi khi chưa chọn và sau khi đặt `sgt-mines` vào cấu hình. Giữ phát với cửa sổ thường Foot, dừng khi xem phim mpv toàn màn hình. Với mỗi nguồn, thực hiện 5 lượt fullscreen và 5 lượt không viền. Xác nhận `rect` của trường hợp không viền là (0, 0, 1920, 1080) và `fullscreen_mode = 0`. Khi GTK giới hạn cửa sổ ở vùng làm việc còn 1.056 px chiều cao, tạm ẩn thanh của compositor thử cho lượt không viền và hiện lại sau đó. Tệp cấu hình Sway không đổi.

| Nguồn | Số lượt | IPC → trace dừng | IPC → lệnh trình khung mới |
|---|---:|---:|---:|
| [MP4](policy-video.txt) · [mốc thời gian](video-transition.csv) | 10 | 0,765–16,392 ms | 28,296–34,535 ms |
| [GIF](policy-gif.txt) · [mốc thời gian](gif-transition.csv) | 10 | 0,686–7,066 ms | 16,975–38,925 ms |
| [WGSL](policy-scene.txt) · [mốc thời gian](scene-transition.csv) | 10 | 0,728–7,554 ms | 5,900–6,736 ms |

Thời gian tính từ lúc bên đo nhận sự kiện IPC workspace đến dòng trace tương ứng theo cùng đồng hồ đơn điệu. [Đối chiếu vùng số trên Sway](visible-transitions.txt) cho đúng khung MP4 kế tiếp cả 10/10 lượt sau 32,926–35,810 ms. Với GIF và WGSL chỉ xác nhận lệnh trình khung và bộ đếm, không xác nhận thời điểm quét màn hình.

**QA-03, chồng lý do dừng.** [Dùng hai seat ảo](manual.txt) cho cả MP4, GIF và WGSL. Dừng tay, mở và đóng Mines đã chọn, nền giữ nguyên tới khi bấm tiếp tục. Mở lại game khi dừng tay, giữ seat0 ở Mines rồi bấm tiếp tục bằng con trỏ của qa2 trên LiveR. Cờ thủ công về 0, cờ game vẫn bằng 1 và bộ đếm không đổi suốt 40 lần kiểm tra cách nhau 250 ms cho mỗi nguồn. Sau khi đóng game, bộ đếm tăng. Các bộ số trong log lần lượt là thời gian ns, số khung trình, giải mã, vòng lặp, cờ dừng chung, thủ công, fullscreen, khớp game, mất đầu ra và tên bộ giải mã.

**LNX-03.** [Thoát bình thường, SIGKILL và mở lại](functional.txt) đều trả về ảnh nền Sway gốc có cùng SHA-256, mở lại khôi phục mục đang dùng. Đóng bằng Esc rồi kích hoạt desktop entry lần hai giữ nguyên PID. [Gỡ và cài lại bằng APT](lifecycle.txt) bảo toàn tệp người dùng và loại đủ ba tệp cài đặt. Trong [thử mất đầu ra](recovery-outputs.txt), vô hiệu hóa HEADLESS-1 làm dừng và giữ bộ đếm của cả ba nguồn. Từ lệnh bật lại đến khi thấy bộ đếm tăng mất khoảng 288–307 ms. [Tệp mất, MP4 cụt, GIF lỗi muộn](recovery-missing.txt) không làm chết trình quản lý và không làm mất tham chiếu. Khởi chạy lại với cấu hình hợp lệ phát được MP4. Chưa kiểm tra cắm rút màn hình vật lý hay ngủ và thức máy.
