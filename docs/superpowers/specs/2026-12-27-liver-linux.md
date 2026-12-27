# LiveR trên Linux · Mốc thử nghiệm với Sway

**Đề xuất phát hành đầu tiên** dành cho Debian 13 amd64, phiên Wayland chạy [Sway 1.10.1 do Debian đóng gói](https://packages.debian.org/trixie/sway). Cấu hình này cho phép kiểm tra cả vị trí hình nền lẫn tín hiệu toàn màn hình trên một máy. Việc hỗ trợ Wayland riêng lẻ chưa đảm bảo có cả giao thức tạo lớp nền và kênh sự kiện của Sway. GNOME, KDE Plasma và các compositor khác cần được kiểm chứng riêng.

## Từ lõi Rust tới màn hình

1. Kiểm tra `zwlr_layer_shell_v1` và kết nối được với Sway qua `SWAYSOCK`. Nếu thiếu, giữ nguyên hình nền, giải thích giới hạn trong giao diện và chỉ cho xem trước.
2. Dùng [Smithay Client Toolkit](https://docs.rs/smithay-client-toolkit/latest/smithay_client_toolkit/shell/wlr_layer/) tạo bề mặt Wayland trên màn hình đích. Chọn lớp `Bottom` vì [Sway xếp lớp này trên nền tĩnh và dưới cửa sổ ứng dụng](https://raw.githubusercontent.com/swaywm/sway/1.10.1/sway/tree/root.c). Giữ nguyên `swaybg` để nền cũ hiện lại khi LiveR thoát. [Giao thức layer-shell](https://wayland.app/protocols/wlr-layer-shell-unstable-v1) không đảm bảo thứ tự giữa hai bề mặt cùng lớp.
3. Neo bốn cạnh, đặt vùng nhận chuột rỗng, bỏ nhận bàn phím và dùng `exclusive_zone = -1`. Sau khi xác nhận kích thước do Sway gửi, chuyển bề mặt và kích thước cho bộ kết xuất. Khi màn hình ngắt kết nối, dừng phát trước khi hủy bề mặt.

## Khi chơi game

Đăng ký sự kiện `window`, `workspace`, `output` qua [Sway IPC](https://manpages.debian.org/trixie/sway/sway-ipc.7.en.html). Đọc `GET_TREE` ngay lúc mở và cập nhật sau sự kiện liên quan. Chỉ xét cửa sổ đang hiển thị, kể cả cửa sổ nổi. Kiểm tra `fullscreen_mode` của cửa sổ và các nút cha thuộc kiểu `con` hoặc `floating_con`, bỏ qua nút workspace. Giá trị 1 hoặc 2 báo toàn màn hình. Chuyển tín hiệu cùng trạng thái lấy nét và `app_id` hoặc `window_properties.class` của XWayland cho chính sách Rust chung. Không ghi tiêu đề cửa sổ. Nếu mất IPC, tạm dừng và kết nối lại với khoảng chờ tăng dần, đọc lại trạng thái trước khi phát.

Với cửa sổ không viền chưa bật cờ toàn màn hình, đối chiếu `rect` của cửa sổ đang lấy nét với hình chữ nhật đầu ra từ `GET_OUTPUTS` trong cùng hệ tọa độ logic. Phân biệt vùng khả dụng đã trừ thanh trạng thái với toàn màn hình. Kiểm tra cả game cửa sổ đã thêm vào danh sách.

## Điều kiện phát hành gói `.deb`

- [ ] **LNX-01** Trên máy sạch, cài gói bằng APT, mở LiveR từ trình khởi chạy và áp dụng nền bằng tài khoản thường. Khai báo đủ thư viện cần lúc chạy.
- [ ] **LNX-02** Kiểm tra thanh Sway, phím tắt và cửa sổ nổi. Chuyển qua lại giữa game toàn màn hình và một workspace trống. Xác minh bộ giải mã lẫn bộ kết xuất thực sự dừng và chỉ chạy lại khi hết lý do tạm dừng.
- [ ] **LNX-03** Thoát, thử kết thúc tiến trình đột ngột rồi gỡ gói. Nền cũ phải hiện lại, cấu hình Sway và tệp của người dùng phải giữ nguyên. Nếu chưa đạt, giữ bản Linux ở mức thử nghiệm.
