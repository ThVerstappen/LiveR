# LiveR

LiveR là ứng dụng hình nền động viết bằng Rust. Bạn có thể dùng cảnh **Dải cực quang** có sẵn hoặc chọn video MP4/H.264 và GIF trên máy. LiveR tự tạm dừng khi có cửa sổ toàn màn hình hoặc khi bạn chơi một trò chơi trong danh sách đã chọn.

## Tải bản thử nghiệm v0.1.0

| Hệ điều hành | Gói tải về | Yêu cầu |
|---|---|---|
| Windows 11 x64 | [LiveR-0.1.0-windows-x64.zip](https://github.com/ThVerstappen/LiveR/releases/download/v0.1.0/LiveR-0.1.0-windows-x64.zip) | DirectX 12, GStreamer MSVC x86_64 và Visual C++ x64 |
| Debian 13 amd64 | [liver_0.1.0_amd64.deb](https://github.com/ThVerstappen/LiveR/releases/download/v0.1.0/liver_0.1.0_amd64.deb) | Sway trên Wayland và trình điều khiển Vulkan |

Hai gói đều chưa ký số. Đối chiếu [SHA256SUMS](https://github.com/ThVerstappen/LiveR/releases/download/v0.1.0/SHA256SUMS) trước khi dùng. Trên Windows chạy `Get-FileHash .\LiveR-0.1.0-windows-x64.zip` trong PowerShell. Trên Debian chạy `sha256sum liver_0.1.0_amd64.deb`.

### Windows

1. Cài [Microsoft Visual C++ v14 Redistributable x64](https://learn.microsoft.com/cpp/windows/latest-supported-vc-redist) và [GStreamer 1.28.10 MSVC x86_64](https://gstreamer.freedesktop.org/data/pkg/windows/1.28.10/msvc/). Mở `gstreamer-1.0-msvc-x86_64-1.28.10.exe` và chọn **Only runtime**. Giữ cả OpenH264 trong bộ chạy để LiveR có thể giải mã khi GPU không hỗ trợ.
2. Giải nén toàn bộ ZIP vào một thư mục trống, riêng tư và có quyền ghi. Nếu cài GStreamer ở vị trí tùy chọn, đặt `GSTREAMER_1_0_ROOT_MSVC_X86_64` trỏ đến thư mục chứa `bin`, `lib` và `libexec`.
3. Mở **LiveR.cmd** bằng tài khoản thường. ZIP không kèm DLL. Trình khởi chạy chép các thư viện, plugin và trình quét cần thiết từ bản GStreamer trên máy vào `bin` và `lib` trong thư mục vừa giải nén. Giữ GStreamer trên máy và chỉ chia sẻ ZIP gốc.

### Debian

Trong thư mục vừa tải xuống, chạy `sudo apt install ./liver_0.1.0_amd64.deb`. APT sẽ cài các thư viện và plugin cần thiết. Nếu đã cài bản nội bộ cùng phiên bản, thêm `--reinstall` sau `install`. Mở **LiveR** hoặc chạy `liver` bằng tài khoản thường trong phiên Sway.

## Dùng thử

- Chọn **Dải cực quang** rồi bấm **Áp dụng**. Dùng **Thêm tệp** để chọn MP4/H.264 hoặc GIF. Mỗi cạnh tối đa 1.920 pixel và tổng số điểm ảnh tối đa 2.073.600. LiveR lưu đường dẫn đến tệp gốc.
- Chọn **Xem trước** để thử một mục. Vào **Trò chơi** để thêm ứng dụng cần tạm dừng hình nền khi chơi ở chế độ cửa sổ.
- Đóng cửa sổ để tiếp tục chạy nền. Mở lại LiveR để hiện trình quản lý. Chọn **Thoát LiveR** để trả lại nền hệ thống.
- Sau khi thoát, xóa thư mục giải nén trên Windows hoặc chạy `sudo apt remove liver` trên Debian để gỡ ứng dụng.

## Kiểm thử bản v0.1.0

Đây là [bản phát hành thử](https://github.com/ThVerstappen/LiveR/releases/tag/v0.1.0). Windows đã chạy với GPU thật trên máy dựng. Debian đã thử trên Sway ảo với kết xuất bằng CPU, còn thiếu phép đo trên GPU thật. Chưa có gói macOS. Xem [báo cáo M5](docs/release-0.1.md) để biết các giới hạn về hiệu năng, chữ ký và phần cứng. Khi [báo lỗi](https://github.com/ThVerstappen/LiveR/issues), vui lòng ghi hệ điều hành, GPU, loại nội dung và các bước tái hiện.

| Gói phát hành | SHA-256 |
|---|---|
| ZIP Windows | `70c589cf635f617e44d3e16d24059e52480a3c8e30b2cd3273fc58f45c2c8496` |
| DEB Debian | `14cc76d46e3e19f262def3df8631aae07ff89f79a59f3fa670bee7c5f7f97546` |

## Mã nguồn và giấy phép

Mã LiveR dùng [giấy phép MIT](LICENSE), Copyright (c) 2026 Thang Verstappen. Các thành phần bên thứ ba giữ [điều khoản riêng](THIRD_PARTY_NOTICES.md).

[Bản nguồn kèm phụ thuộc Cargo](https://github.com/ThVerstappen/LiveR/releases/download/v0.1.0/LiveR-0.1.0-source-with-dependencies.tar.gz) gồm `Cargo.lock`, `vendor/` và `.cargo/config.toml`. Cài Rust stable, `pkg-config` và [thư viện phát triển GStreamer cho nền tảng của bạn](tests/fixtures/README.md#chạy-thử-m3). NSIS chỉ cần khi dựng bộ cài Windows nội bộ. Giải nén gói nguồn rồi chạy `cargo build --frozen --release --bin liver` tại thư mục gốc. Với bản sao Git thông thường, dùng `cargo build --locked --release --bin liver`.
