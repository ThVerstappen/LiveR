# LiveR 0.1.0 trên macOS 26 Apple silicon · 29/12/2026

**Thử nghiệm nội bộ. Chưa có DMG thật.** Máy dựng là Windows 11 x64. Chưa có máy Mac, chứng thư Developer ID Application hay hồ sơ công chứng Apple. Chưa chạy LiveR trên macOS, chưa gửi gói đi đâu và chưa nghiệm thu [MAC-01–03](../../../specs/2026-12-27-liver-macos.md) hoặc [QA-01–04](../../../specs/2026-12-27-liver-qa.md).

## Kết quả có thể kiểm tra

- Với mã Rust tại `dfde021`, Rust 1.100.1 và metadata macOS từ [hai gói GStreamer 1.28.10 đã kiểm tra SHA-256 ở M3](../../2026-12-28-m3/macos.txt), bốn lệnh dưới đây trả mã 0. Không dùng `DOCS_RS` để bỏ qua thư viện native. [Đã chạy lại cả bốn lệnh](cross-check.txt) với mã Rust cuối `b8e37da`, đều trả mã 0.
- LLVM 22.1.7 đọc được 18 đối tượng Mach-O ARM64 trong `libliver.rlib`. Dùng `rustc --emit=obj` với các thư viện vừa dựng để biên dịch riêng `src/main.rs` thành một đối tượng ARM64 928.352 byte. Chưa liên kết thành chương trình chạy được.
- Bash kiểm tra cú pháp và ShellCheck 0.11.0 đều đạt. Script từ chối sai chế độ, máy khác Apple silicon, thiếu danh tính ký, danh tính `-` trong chế độ công chứng, thiếu hồ sơ Keychain và đầu vào thiếu hoặc sai mã băm.

```sh
cargo check --locked --target aarch64-apple-darwin --all-targets
cargo check --locked --release --target aarch64-apple-darwin --bin liver
cargo clippy --locked --target aarch64-apple-darwin --all-targets -- -D warnings
cargo build --locked --target aarch64-apple-darwin --lib
```

### Thư viện nhúng

[Danh sách SHA-256](../../../../../packaging/macos/runtime.sha256) cố định 29 tệp từ [bộ chạy universal 1.28.10](https://gstreamer.freedesktop.org/data/pkg/osx/1.28.10/). Có 22 thư viện, 6 plugin và `gst-plugin-scanner`. [Bảng kiểm Mach-O](runtime.tsv) ghi số byte, số đường dẫn tìm thư viện và các lệnh nạp phụ thuộc từng tệp. Xem [nguồn, phiên bản và các điều khoản còn cần rà soát](../../../../../THIRD_PARTY_NOTICES.md).

| Phép kiểm | Kết quả |
|---|---|
| Tổng dung lượng 29 tệp đầu vào universal | 53.739.248 byte |
| Phần ARM64 ban đầu | 26.836.720 byte |
| Sau khi dùng LLVM tách ARM64 và đổi đường dẫn, trước khi ký lại | 26.612.864 byte |
| Liên kết đến thư viện kèm ứng dụng | 109/109 tìm thấy tệp đích trong `Contents/Frameworks` |
| Liên kết hệ thống | 77 đường dẫn trong `/usr/lib` hoặc `/System/Library` |
| Dung lượng ứng dụng và DMG đã ký | Chưa đo |

Chạy phần tách kiến trúc và đổi đường dẫn của [build.sh](../../../../../packaging/macos/build.sh) với `llvm-lipo`, `llvm-otool` và `llvm-install-name-tool` trên 29 tệp thật cùng một **tệp thực thi ARM64 mẫu** có đường dẫn SDK chứa dấu cách. Đọc lại trực tiếp các lệnh nạp Mach-O bằng Python để đối chiếu. 84 mục `LC_RPATH` của bộ chạy còn 28 mục, mỗi tệp có một mục `@loader_path/../Frameworks`, riêng MoltenVK chỉ cần thư viện hệ thống. Tên thư viện và các liên kết giữ nguyên. LLVM trên Windows cảnh báo khi diễn giải `@executable_path/..` như tệp tham số. Kiểm tra sau khi ghi xác nhận không còn đường dẫn cũ. Bảng trên loại trừ tệp mẫu và công cụ kiểm tra.

Plugin `applemedia` có tên phần tử `vtdec_hw` và liên kết với MoltenVK. Chỉ có đường giải mã H.264 qua VideoToolbox trong gói này. Chưa thử phát video hoặc xác nhận giải mã phần cứng. Script dùng `gst-inspect-1.0` tạm thời để nạp sáu phần tử của pipeline rồi bỏ công cụ trước khi ký ứng dụng. Bản thử đã chép nguyên văn thông báo bên thứ ba và không chứa SDK.

LiveR đặt [đường dẫn plugin và bộ nhớ đệm riêng](https://gstreamer.freedesktop.org/documentation/gstreamer/running.html) khi chạy trong ứng dụng. `ORC_CODE=backup` chọn mã dự phòng để không cần cấp ngoại lệ JIT cho Hardened Runtime. Cần đo ảnh hưởng đến CPU, nhất là lúc chuyển đổi khung hình.

Để kiểm tra thứ tự và xử lý lỗi, đã mô phỏng lệnh ký, kết quả chạy các phần tử, tạo DMG và dịch vụ Apple. Nhánh nội bộ không gọi dịch vụ. Khi giả lập thiếu `vtdec_hw`, script dừng trước lúc tạo DMG. Khi giả lập Apple từ chối, script không gắn vé. Chỉ phản hồi `Accepted` mới đi tới gắn vé, kiểm tra vé và kiểm tra Gatekeeper. Những phép thử này chưa xác thực chữ ký hay khả năng chạy trên Mac.

## Dựng và nghiệm thu trên máy Mac

1. Trên máy dựng Apple silicon dùng Rust, Xcode, `pkg-config` cùng gói chạy và gói phát triển GStreamer universal 1.28.10. Đường dẫn mặc định là `/Library/Frameworks/GStreamer.framework/Versions/1.0`. Có thể đặt `GST_ROOT` trỏ tới thư mục tương đương. Từ gốc dự án chạy `bash packaging/macos/build.sh --internal`. Script dựng release theo Cargo.lock và xuất `target/macos/LiveR-0.1.0-arm64-internal.dmg` nếu thành công. Gói này dùng chữ ký ad hoc tại máy, không có Hardened Runtime, dấu thời gian tin cậy hay vé công chứng. Không phát hành gói này.
2. Chỉ khi được phép gửi gói tới Apple, cấp `LIVER_MAC_SIGN_IDENTITY` là tên đầy đủ của chứng thư Developer ID Application và `LIVER_NOTARY_PROFILE` là tên hồ sơ Keychain có sẵn trên máy dựng. Chạy `bash packaging/macos/build.sh --notarize`. Script [ký từng thành phần rồi ký ứng dụng](https://developer.apple.com/documentation/xcode/creating-distribution-signed-code-for-the-mac) với Hardened Runtime và dấu thời gian, sau đó [ký DMG](https://developer.apple.com/documentation/xcode/packaging-mac-software-for-distribution), [gửi kiểm tra và gắn vé](https://developer.apple.com/documentation/security/customizing-the-notarization-workflow). Đầu ra là `target/macos/LiveR-0.1.0-arm64.dmg`. Lưu SHA-256, dung lượng và mã yêu cầu Apple cùng kết quả kiểm tra. Xác nhận quyền dùng mã gói tạm chọn `app.liver.desktop` và quyền phân phối trước khi công bố.
3. Chạy định dạng, Clippy và toàn bộ kiểm thử Rust trên macOS. Trên máy sạch không có SDK, tải đúng DMG cần nghiệm thu và mở qua Gatekeeper. Chép `LiveR.app` vào Applications, tháo ảnh đĩa rồi mở bằng Finder. Thử cài mới, nâng cấp từ bản thử, thoát và gỡ ứng dụng, cài lại. Kiểm tra cấu hình trong `~/Library/Application Support/LiveR`, tệp nguồn và hình nền gốc không bị mất.
4. Kiểm tra đủ MP4, GIF và WGSL. Thử mở lại cửa sổ quản lý từ Finder, chuyển Space, Mission Control, thao tác biểu tượng, ngắt màn hình, ngủ/thức, nguồn lỗi và khôi phục sau khi buộc thoát. Thử các chế độ game và dừng tay. Chạy đủ bài QA trên gói đã cài. Có thể đặt `LIVER_TRACE_FRAMES=1` khi chạy trực tiếp `/Applications/LiveR.app/Contents/MacOS/liver` để xem bộ đếm và bộ giải mã. Vẫn cần đo thời điểm hiển thị thật và p95 khung hình game.
