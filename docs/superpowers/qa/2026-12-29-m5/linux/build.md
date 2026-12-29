# Dựng và kiểm tra gói Debian 13 amd64

Dùng Rust stable có Cargo, rustfmt và Clippy. Trên máy dựng Debian 13 cài `build-essential jq pkg-config libgstreamer1.0-dev libgstreamer-plugins-base1.0-dev libwayland-dev libxkbcommon-dev desktop-file-utils`. `build-essential` cung cấp `dpkg-dev`. Cần các plugin chạy thật và Vulkan khi kiểm thử media và điểm ảnh.

Từ thư mục gốc trên hệ tệp Linux, chạy các lệnh sau. `packaging/linux/test.sh` gọi `packaging/linux/build.sh`, tự chạy `cargo build --locked --release --bin liver`. Tệp đầu ra nằm trong `$CARGO_TARGET_DIR` hoặc `target/`.

```sh
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
cargo test --locked --all-targets
cargo test --locked --lib -- --ignored --nocapture
packaging/linux/test.sh
dpkg-deb -I target/liver_0.1.0_amd64.deb
dpkg-deb -c target/liver_0.1.0_amd64.deb
sha256sum target/liver_0.1.0_amd64.deb target/release/liver THIRD_PARTY_NOTICES.md
```

Để thử trong máy riêng có Sway, dùng APT với đường dẫn cục bộ. Mở bằng trình khởi chạy của người dùng trong phiên Sway. Không chạy LiveR bằng quyền root.

```sh
sudo apt-get install --no-install-recommends ./target/liver_0.1.0_amd64.deb
ldd /usr/bin/liver
cmp THIRD_PARTY_NOTICES.md /usr/share/doc/liver/copyright
gtk-launch liver
```

`gtk-launch` thuộc `libgtk-3-bin` và chỉ là công cụ kiểm thử. Cũng có thể dùng mục **LiveR** trong trình khởi chạy hỗ trợ tệp desktop. Để kiểm tra plugin cài riêng `gstreamer1.0-tools`, rồi chạy `gst-inspect-1.0` cho từng phần tử `filesrc`, `qtdemux`, `h264parse`, `videoconvert`, `appsink` và `openh264dec`. Trên máy thử CPU, `vah264dec` và `avdec_h264` không bắt buộc. LiveR chọn bộ giải mã khả dụng khi mở nguồn.

Gói thử không có chữ ký, địa chỉ duy trì `liver@localhost` chỉ dùng nội bộ. Cần chốt thông tin phát hành và quyền phân phối trước khi công bố. Trình đóng gói không thêm kho APT, dịch vụ, quy tắc đăng nhập tự động hay thay đổi cấu hình Sway.
