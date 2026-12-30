# LiveR 0.1.0 · Báo cáo M5

**Báo cáo kiểm thử các gói nội bộ ngày 29/12/2026.** [Bản thử nghiệm công khai v0.1.0](https://github.com/ThVerstappen/LiveR/releases/tag/v0.1.0) dùng tệp thực thi Windows dựng lại từ cùng mã Rust với đường dẫn máy dựng đã được thay thế. ZIP yêu cầu cài GStreamer riêng. Gói Debian giữ nguyên tệp thực thi đã đo và cập nhật thông báo giấy phép. Để kiểm tra tệp tải về, dùng `SHA256SUMS` trên trang phát hành. Các mã băm trong bảng dưới đây chỉ áp dụng cho gói nội bộ.

[Kế hoạch M5](superpowers/plans/2026-12-27-liver.md#m5--bộ-cài-và-quyết-định-phát-hành) yêu cầu ít nhất hai hệ điều hành đạt đủ kiểm tra chức năng, hiệu năng, chữ ký áp dụng và quyền phân phối. Chưa có hệ điều hành nào qua toàn bộ các điều kiện đó.

## Kiểm tra riêng bản thử nghiệm công khai ngày 30/12/2026

- **Windows 11 x64.** Dựng ngoại tuyến bằng Rust 1.100.1 MSVC và GStreamer 1.28.10. Tệp `bin/liver.exe` có SHA-256 `505b475d6532dabae28b3a3d175fd8ddd1e737da6b7c2a7222736faee362badd`. ZIP chỉ có tệp này, `LiveR.cmd`, `README.txt`, `LICENSE` và `THIRD_PARTY_NOTICES.md`. Đã thử trên máy dựng với bộ **Only runtime** tách từ [bộ cài chính thức](https://gstreamer.freedesktop.org/data/pkg/windows/1.28.10/msvc/). Tất cả 32 tệp được chép tại chỗ khớp bản gốc. Đã kiểm tra thông báo thiếu runtime, mở lần hai giữ cùng tiến trình, cảnh dựng sẵn, GIF và MP4 phát lặp bằng D3D11. Khi bỏ plugin D3D11 khỏi một bản sao thử, LiveR chuyển sang OpenH264. Hai bài kiểm tra điểm ảnh và tạm dừng trên bề mặt DX12 đã chạy riêng và đạt.
- **Debian 13 amd64.** Hai lần đóng gói độc lập cho cùng mã băm. Tệp `/usr/bin/liver` có SHA-256 `2d1c76d1e53150b62e661f7f0215f89ba37b0840306c4dda3104d506a3a06afb`. Gói chỉ cài tệp thực thi, mục trình đơn và thông báo bản quyền. Đã thử cài, gỡ và cài lại qua APT trên Debian 13.8 sạch trong WSL2. Sway 1.10.1 với Vulkan llvmpipe hiển thị được cả ba nguồn, giải mã MP4 qua OpenH264, tạm dừng khi toàn màn hình và khôi phục nền khi thoát.

Đây là kiểm tra chức năng của hai gói chưa ký. Chưa đo lại toàn bộ QA-01–04 trên hai gói công khai. Các số hiệu năng bên dưới thuộc các gói nội bộ.

| Hệ điều hành | Đã kiểm tra | Còn thiếu trước khi phát hành |
|---|---|---|
| Windows 11 x64 | Bộ cài theo người dùng, phục hồi Explorer, GPU thật, QA-01–04 trên máy dựng | Máy Windows sạch, chữ ký, hai lượt WGSL thiếu mốc DXGI cuối khi dừng, ngủ/thức và rút màn hình thật |
| Debian 13 amd64 | APT trên ảnh sạch, Sway ảo, gỡ và khôi phục tệp | CPU và độ đều chưa đạt trên llvmpipe. Cần thử Sway với GPU thật và giải mã phần cứng |
| macOS 26 Apple silicon | Quy trình đóng gói và kiểm tra chéo ARM64 | Máy Mac, ứng dụng đã liên kết, DMG, chứng thư, công chứng và toàn bộ thử nghiệm trực tiếp |

## Gói đã tạo ngày 29/12/2026

| Nền tảng | Tệp trong thư mục dựng | Byte | SHA-256 |
|---|---|---:|---|
| Windows 11 x64 | `target/windows/LiveR-0.1.0-x64-internal.exe` | 11.063.054 | `ba683b93635fd6ed8bdce752c38fee5dfd3a4469fced0a27cad1257d4c2e7cf4` |
| Debian 13 amd64 | `target/linux/liver_0.1.0_amd64.deb` | 4.765.120 | `b4d986e13860bc36bbbb69a8b5ad11899476f7acf256a20111bd7b53d8d1eca4` |
| macOS 26 Apple silicon | Chưa có DMG. Cần dựng và thử trên Mac. | — | — |

Các tệp cài đặt ở máy dựng, ngoài Git. Kho mã chứa quy trình dựng, bảng kiểm và dữ liệu đo. Đối chiếu mã băm trước khi dùng. Gói Windows chưa ký. Gói Debian cài từ tệp cục bộ, chưa cung cấp kho APT có chữ ký. Không có thông tin ký nào trong kho mã.

## Đánh giá theo nền tảng

### Windows 11 x64

Máy Windows 11 Pro 26H2, build 26300.10251, Core i5-10300H với 8 luồng, Intel UHD 31.0.101.2145 và GeForce GTX 1650 Ti 32.0.16.1714. LiveR dùng DX12, DirectComposition và giải mã H.264 qua D3D11. [Tệp đã cài](superpowers/qa/2026-12-29-m5/windows/installed.sha256) gồm 36 tệp, tổng 30.805.844 byte, trong đó `bin/liver.exe` có SHA-256 `5e775df45aaea88ce98dfdf36c3dbd6bdfbde004f135f69070bbd82428fb84db`.

- **WIN-01 và WIN-02.** [Nhật trình desktop](superpowers/qa/2026-12-29-m5/windows/desktop.txt) ghi một lớp 1920 × 1080 dưới `SHELLDLL_DefView` ở 100%, 150% và 125%. Đổi sang 1600 × 900 rồi về 1920 × 1080. Ba lần khởi động lại Explorer, gồm một lượt chủ động chờ 16 giây, đều tạo một lớp mới. Thử kéo rồi hủy kéo biểu tượng Thùng rác, mở menu chuột phải, Alt+Tab và Win+D ở 100% và 150% đều đạt. Buộc đóng LiveR làm lớp đó biến mất. Mở lại khôi phục MP4 bằng D3D11. Thiết lập hình nền và trạng thái ẩn biểu tượng ban đầu giữ nguyên.
- **WIN-03.** [Kết quả cài đặt](superpowers/qa/2026-12-29-m5/windows/install.txt) dùng tài khoản thường trên máy dựng. Thử với PATH chỉ chứa thư mục Windows và System32, hồ sơ LiveR riêng, đường dẫn plugin ngoài bị đặt sai và bộ nhớ đệm mới. Môi trường vẫn có công cụ phát triển. [SignTool](superpowers/qa/2026-12-29-m5/windows/signatures.txt) không tìm thấy chữ ký trên chương trình, bộ cài hoặc trình gỡ.
- **Sửa lỗi khi gắn lại.** Khi thay tỉ lệ hiển thị, Explorer có thể giữ DPI cũ. So khớp DPI của lớp con với cửa sổ chủ hoặc màn hình hiện tại, đồng thời kiểm tra tọa độ và kích thước vật lý. Xử lý trọn [WM_PAINT](https://learn.microsoft.com/windows/win32/gdi/wm-paint) để tránh lặp thông điệp vẽ trước khung đầu tiên. Đóng riêng cửa sổ nền khi đã ẩn trình quản lý, kiểm tra gắn lại 5 lần cho mỗi nguồn.
- **Explorer mở lại chậm.** Tín hiệu `TaskbarCreated` được giữ cả khi bề mặt đã tháo. Nếu Explorer xuất hiện sau khi kết thúc đợt thử lại, sự kiện mới cho phép thử lại có giới hạn. Bỏ qua `WorkerW` ẩn hoặc không phủ đủ màn hình. Không thêm vòng kiểm tra liên tục.
- **Nhận diện game.** Khi khởi động SuperTuxKart, Windows đã gửi thông báo đổi tiêu điểm trong khi truy vấn cửa sổ phía trước vẫn trả về desktop. Bản sửa giữ lại định danh cửa sổ vừa báo tới cho thông báo đổi kích thước và kiểm tra một lần sau 200 ms nếu kết quả chưa khớp. Không lưu tên chương trình khác hoặc cài mã vào game.
- Lượt thử ban đầu dùng bộ cài có SHA-256 `e0ca72ff6be6cbe39af8414adcc4a587b6b6df0e5822942f1814a420da62311d`. [Tóm tắt lượt này](superpowers/qa/2026-12-29-m5/windows/active-summary.txt) ghi 159/8.998 khoảng trên 50 ms. Một bản trung gian ghi 1/8.996 khoảng. Các lần đo độc lập cho thấy độ đều còn dao động. Lượt trên gói cuối sát ngưỡng 1%, cần thử thêm trên máy khác.

#### Kết quả Windows trên bản đã cài

Tệp chạy tương ứng mã Rust `845eda7`. [Quy trình đo, hạn chế và dữ liệu gốc](superpowers/qa/2026-12-29-m5/windows/README.md) tách lần đo cũ khỏi bản hiện tại. [Kết quả Rust](superpowers/qa/2026-12-29-m5/windows/rust-checks.txt) gồm 74 ca khi bật mọi target và hai bài đồ họa thường được bỏ qua. Không tính lại tiến trình con thử thiếu bộ giải mã.

| Bài | Kết quả trên máy này |
|---|---|
| QA-01, MP4 1080p30 | [300 giây phát](superpowers/qa/2026-12-29-m5/windows/active.csv) dùng CPU 1,34%, Working Set đỉnh 197,56 MiB. [DXGI](superpowers/qa/2026-12-29-m5/windows/active-trace.csv) ghi 8.997/9.000 khung, thiếu 0,0333%. Có 87/8.996 khoảng trên 50 ms (0,9671%). Qua bốn ngưỡng định lượng. [Lần đọc vùng số riêng](superpowers/qa/2026-12-29-m5/windows/boundaries.csv) thấy đủ năm chuyển tiếp 1799 → 0000, không mẫu đen trong 648 lần đọc. |
| QA-02, chuyển cửa sổ | [33 cặp dừng và tiếp tục](superpowers/qa/2026-12-29-m5/windows/presentation.csv) cho MP4, GIF và WGSL. Từ khi nhận sự kiện tiêu điểm, LiveR xác nhận dừng chậm nhất 286,385 ms. Khung DXGI mới xuất hiện chậm nhất 121,921 ms. DXGI ghi được mã trình cuối trước khi dừng ở 31/33 lượt, còn thiếu hai lượt WGSL. Game cửa sổ chỉ kích hoạt khi đã được chọn. [Phim toàn màn hình](superpowers/qa/2026-12-29-m5/windows/policy.txt) kích hoạt đúng trên cả ba nguồn. |
| QA-03, game ở trước | [300 giây giữ game](superpowers/qa/2026-12-29-m5/windows/paused.csv) không ghi nhận thêm thời gian CPU của LiveR. Tải 3D và giải mã video của LiveR bằng 0 ở mọi mẫu. Bộ đếm giữ nguyên 28 trình và 30 giải mã. [Khung mới](superpowers/qa/2026-12-29-m5/windows/paused-trace.csv) đầu tiên do DXGI ghi sau 194,645 ms từ lệnh thu nhỏ game. [Dừng tay và game](superpowers/qa/2026-12-29-m5/windows/manual-trace.csv) không ghi đè nhau ở cả ba nguồn. |
| QA-04, SuperTuxKart 1.5 | [Ba cặp A/B](superpowers/qa/2026-12-29-m5/windows/game-runs.csv) có thay đổi p95 lần lượt −9,272%, −1,816% và +9,205%. Trung vị **−1,816%** đạt giới hạn tăng tối đa 5%. Cặp thứ ba vượt giới hạn nếu xét riêng. [Thời gian từng khung](superpowers/qa/2026-12-29-m5/windows/game-frames.csv) do game xuất, không suy ra từ FPS trung bình. |

### Debian 13 amd64 và Sway

[Bảng kết quả của gói Debian hiện tại](superpowers/qa/2026-12-29-m5/linux/845eda7/README.md) ghi hai môi trường WSL2 tách biệt dùng Debian 13.8, Sway 1.10.1 và đầu ra ảo 1920 × 1080 ở 60 Hz. Không có GPU Linux vật lý. Bộ dựng dùng Vulkan llvmpipe, bộ giải mã là OpenH264 trên CPU.

- **LNX-01–03.** Đã thử APT trên ảnh sạch không có SDK, mở từ trình khởi chạy và áp dụng bằng tài khoản thường. Thử nâng cấp từ `0.1.0~trial1`, gỡ và cài lại, thanh Sway, phím tắt, cửa sổ nổi, tắt/bật đầu ra, lỗi tệp, thoát và SIGKILL. Nội dung gốc, cấu hình người dùng và Sway giữ cùng mã băm. Khi bật lại đầu ra Sway ảo, MP4 khôi phục sau 334 ms, GIF sau 281 ms và cảnh GPU sau 282 ms. Tệp ELF 19.193.160 byte. Gói chỉ chứa ELF, desktop entry và thông báo bản quyền. Gói hiện tại được dựng lại từ `845eda7`. [Đối chiếu với bản trước](superpowers/qa/2026-12-29-m5/linux/845eda7/elf-proof.txt) cho thấy mã thực thi giống nhau, còn vị trí dòng chẩn đoán Rust, mã bản dựng và tên ký hiệu LLVM đã thay đổi.
- **QA-01 chưa đạt trên Sway ảo.** CPU 52,6205%, RSS đỉnh 205,66 MiB, 8.956/9.000 khung mới trên đầu ra Sway. Có 673/8.955 khoảng trên 50 ms (7,5154%), dài nhất 78,078 ms. Cả năm vòng lặp đều thấy số khung chuyển từ 1799 về 0000. Không phát hiện mẫu tối hoàn toàn ở vùng số.
- **QA-02 đạt trên Sway ảo.** Mỗi nguồn thử 5 lượt toàn màn hình và 5 lượt không viền. Trong 30/30 lượt, thời gian từ sự kiện đến xác nhận dừng là 0,619–16,763 ms, đến lệnh trình mới sau khi trở về desktop là 5,896–45,099 ms. Riêng MP4, vùng số cho thấy đúng khung kế tiếp 10/10 lượt sau 32,821–44,086 ms. Đã thử ứng dụng thường, phim và game cửa sổ đã chọn hoặc chưa chọn.
- **QA-03 đạt trên Sway ảo.** Mines ở phía trước trong 300,000357 giây. CPU LiveR 0,00042% tổng máy, RSS đỉnh 202,60 MiB. [Hai bộ đếm](superpowers/qa/2026-12-29-m5/linux/845eda7/paused.csv) giữ nguyên 31 trình và 32 giải mã. Dừng sau 2,003 ms từ tín hiệu IPC. [Đầu ra Sway](superpowers/qa/2026-12-29-m5/linux/845eda7/wake.txt) hiện khung 0031 sau 35,974 ms, đúng khung tiếp theo.
- **QA-04 chưa đủ bằng chứng nghiệm thu.** [Ba cặp lần này](superpowers/qa/2026-12-29-m5/linux/845eda7/game-frames.csv) cho thay đổi p95 khoảng gửi bộ đệm Wayland −29,785%, −12,205% và −36,089%. Trung vị −29,785% khác xa +10,123% ở [lượt trước](superpowers/qa/2026-12-29-m5/linux/README.md). SuperTuxKart 1.4 gặp SIGSEGV khi thoát sau tổng kết ở cả sáu lượt, kể cả khi không chạy LiveR. Đây là khoảng gửi bộ đệm của trình dựng phần mềm. Chưa có cơ sở kết luận LiveR giúp tăng tốc hay đạt ngưỡng ảnh hưởng trên GPU Linux thật.

### macOS 26 Apple silicon

[Bằng chứng Apple silicon](superpowers/qa/2026-12-29-m5/macos/README.md) gồm kiểm tra Rust chéo, Clippy và mã đối tượng ARM64. Đã tách và chỉnh đường dẫn 29 tệp GStreamer thật với LLVM, đối chiếu 109 liên kết riêng và 77 liên kết hệ thống. Tổng phần ARM64 của thư viện trước khi chỉnh là 26.836.720 byte. Chưa liên kết chương trình hoàn chỉnh trên máy Mac. Chưa thử Finder, Spaces, Mission Control, Metal, VideoToolbox, ngủ/thức, Gatekeeper, cài/gỡ hoặc các bài QA. **MAC-01–03 và QA-01–04 đều còn mở.**

## Dựng lại và kiểm tra

Chạy tại thư mục gốc với Rust stable và `Cargo.lock` đã lưu. Hai gói thử dùng mã Rust `845eda7`. Từng máy dựng cần đúng thư viện phát triển. Máy chạy dùng bộ chạy riêng hoặc các gói hệ thống do APT cài.

```sh
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
cargo build --locked --release --bin liver
```

**Windows.** Dùng PowerShell 7, Rust MSVC x64, [GStreamer MSVC x86_64 1.28.10](https://gstreamer.freedesktop.org/data/pkg/windows/1.28.10/msvc/) cùng gói phát triển, `pkg-config`, [NSIS 3.13](https://nsis.sourceforge.io/Download) và CRT x64 từ Visual Studio Build Tools. Đặt `GSTREAMER_1_0_ROOT_MSVC_X86_64` tới thư mục có `bin`, `lib` và `libexec`. Thêm các thư mục công cụ vào PATH của phiên dựng. Thư mục CRT mặc định là `VC/Redist/MSVC/14.50.35710/x64/Microsoft.VC145.CRT`. Để dùng thư mục khác truyền `-CrtDir`. Các DLL CRT đã đo có phiên bản 14.50.35719.0.

```powershell
./packaging/windows/build.ps1
Get-FileHash ./target/windows/LiveR-0.1.0-x64-internal.exe
```

[Script dựng](../packaging/windows/build.ps1) đọc đường dẫn tệp thực thi Cargo vừa tạo, kiểm tra [33 tệp bộ chạy](../packaging/windows/runtime.sha256) rồi gọi NSIS. Đổi phiên bản runtime cần kiểm tra lại nguồn, giấy phép, phụ thuộc và mã băm. Tệp thực thi cài ở `%LOCALAPPDATA%\Programs\LiveR\bin`, cấu hình ở `%APPDATA%\LiveR\settings.json`. Dùng **Thoát LiveR** trước khi cập nhật. Đóng cửa sổ chỉ ẩn giao diện. Trên tài khoản thử riêng có thể chạy [test.ps1](../packaging/windows/test.ps1) với `-Installer` và thêm `-UpgradeFrom` trỏ tới bộ cài cũ để thử nâng cấp. Bài này cài, khởi chạy, đóng đột ngột, gỡ, cài lại và cuối cùng gỡ gói.

**Debian.** Xem [công cụ dựng và các lệnh APT](superpowers/qa/2026-12-29-m5/linux/build.md). Chạy `packaging/linux/test.sh` trên hệ tệp Linux. Script gọi trình dựng và kiểm tra gói. Đầu ra mặc định là `target/liver_0.1.0_amd64.deb`, được sao sang `target/linux/` trên máy tập hợp. Cài bằng `sudo apt install ./liver_0.1.0_amd64.deb` tại thư mục chứa gói. Mở LiveR bằng tài khoản thường trong Sway.

**macOS.** Dùng [build.sh](../packaging/macos/build.sh) và [hướng dẫn chạy trên máy Mac](superpowers/qa/2026-12-29-m5/macos/README.md). Chế độ `--internal` ký ad hoc tại chỗ. Chế độ `--notarize` yêu cầu danh tính Developer ID và hồ sơ Keychain bên ngoài kho, có bước gửi Apple. Chưa chạy chế độ gửi Apple.

### Kiểm tra lại số liệu

Từ thư mục gốc, dùng Python 3.10 trở lên. Hai lệnh đầu tính lại số đo từ các tệp gốc đã lưu. Lệnh cuối đối chiếu thông báo Rust với cây phụ thuộc đã khóa và cần bộ nhớ đệm Cargo cho ba đích.

```sh
python docs/superpowers/qa/2026-12-29-m5/windows/verify.py
python docs/superpowers/qa/2026-12-29-m5/linux/verify.py 845eda7
python packaging/notices/generate.py --check
```

Mã băm của hai gói nằm trong `target/SHA256SUMS`. Từ `target/` trên máy tập hợp, dùng `sha256sum -c SHA256SUMS` nếu có cả hai tệp, hoặc so từng tệp với bảng ở đầu báo cáo. Bản dựng NSIS có thể thay đổi mã băm theo dấu thời gian. Bảng xác định hai tệp đã kiểm thử.

## Điều kiện còn thiếu trước khi phát hành ổn định

1. Mã LiveR dùng [giấy phép MIT](../LICENSE). Các [thành phần bên thứ ba](../THIRD_PARTY_NOTICES.md) giữ giấy phép riêng. Trước khi phân phối bộ chạy kèm ứng dụng, kiểm tra lại thông báo bản quyền, nguồn tương ứng, quyền thay thế thư viện LGPL và các điều khoản liên quan tới CRT, H.264, mã sinh từ giao thức và SDK. Xem [hướng dẫn của GStreamer](https://gstreamer.freedesktop.org/documentation/frequently-asked-questions/licensing.html).
2. Thử bản ký trên máy Windows sạch, máy Mac Apple silicon và Debian/Sway có GPU thật. Kiểm tra ngủ/thức, ngắt màn hình vật lý, nội dung ở biên vòng lặp và từng bài [QA-01–04](superpowers/specs/2026-12-27-liver-qa.md) trên đúng bộ cài của mỗi đích. Đo lại nếu thay tệp chạy, trình điều khiển hoặc bộ giải mã.
3. Chỉ công bố hỗ trợ cho cấu hình đã qua đủ các bài nghiệm thu. Windows và Debian có gói thử công khai. macOS mới có mã nguồn và quy trình đóng gói.
