# LiveR trên Windows 11 x64

**Thử trước khi làm giao diện hoàn chỉnh.** Cần chứng minh cùng một cửa sổ vừa hiển thị được khung hình GPU, vừa nằm dưới biểu tượng và chịu được lúc Explorer khởi động lại. Ghi số bản dựng Windows, GPU, driver và tỉ lệ DPI của từng lần thử.

## Đặt nền dưới biểu tượng

[IDesktopWallpaper::SetWallpaper](https://learn.microsoft.com/windows/win32/api/shobjidl_core/nf-shobjidl_core-idesktopwallpaper-setwallpaper) nhận đường dẫn ảnh. LiveR giữ nguyên thiết lập đó, tạo một cửa sổ riêng bằng Rust và Win32. Cách sắp xếp `Progman`, `WorkerW` và `SHELLDLL_DefView` là chi tiết nội bộ của Explorer. [Báo cáo tương thích của Lively](https://github.com/lively-community/lively/issues/2074) cho thấy thứ tự này đã thay đổi giữa các bản Windows.

1. Xác định cấu trúc thực tế khi chạy. Thử cửa sổ con dưới lớp icon trên bố cục cũ. Với bố cục mới, thử đặt cửa sổ con của `Progman` giữa `SHELLDLL_DefView` và lớp nền `WorkerW`. Không đổi kiểu, ẩn hoặc hủy cửa sổ thuộc Explorer.
2. Tạo cửa sổ ẩn trước, không lấy tiêu điểm. Kiểm tra thứ tự lớp, tọa độ và DPI trước khi hiện. Nếu phải đổi cửa sổ cha, tuân thủ [quy tắc về kiểu cửa sổ và DPI của SetParent](https://learn.microsoft.com/windows/win32/api/winuser/nf-winuser-setparent). Nếu không xác định được lớp an toàn, hủy cửa sổ nền và chỉ cho xem trước.
3. Dùng cửa sổ cấp cao của ứng dụng để nhận [TaskbarCreated](https://learn.microsoft.com/windows/win32/shell/taskbar) và xử lý cả khi mất cửa sổ đích. Kiểm tra lại trước khi tạo mới, thử lại có giới hạn rồi báo lỗi. Khi thoát chỉ giải phóng tài nguyên của LiveR.

## Tín hiệu chơi game

Nhận thay đổi ứng dụng phía trước và kích thước cửa sổ qua [SetWinEventHook](https://learn.microsoft.com/windows/win32/api/winuser/nf-winuser-setwineventhook) với `WINEVENT_OUTOFCONTEXT`. Đọc cả trạng thái ban đầu. So [khung hiển thị của DWM](https://learn.microsoft.com/windows/win32/api/dwmapi/ne-dwmapi-dwmwindowattribute) với toàn bộ màn hình đích trong cùng hệ tọa độ vật lý. Loại cửa sổ thu nhỏ, bị ẩn, desktop, thanh tác vụ và LiveR. Khi cần khớp danh sách game, chỉ lấy đường dẫn chương trình nếu hệ thống cho phép. Không cài mã vào game.

## Điều kiện phát hành

- [ ] **WIN-01** Thử ở 100% và 150% DPI. Kéo biểu tượng, mở menu chuột phải, dùng Win+D và Alt+Tab. Nền không chặn thao tác, không xuất hiện như cửa sổ ứng dụng.
- [ ] **WIN-02** Trên máy thử, khởi động lại Explorer ba lần, đổi độ phân giải rồi thử thoát đột ngột. Mỗi lần phục hồi chỉ có một nền. Khi thoát, ảnh nền cũ vẫn nguyên vẹn.
- [ ] **WIN-03** Cài gói NSIS `.exe` theo người dùng trên máy sạch, chạy bằng tài khoản thường, nâng cấp rồi gỡ. Dùng [SignTool](https://learn.microsoft.com/windows/win32/seccrypto/signtool) kiểm tra chữ ký chương trình và bộ cài trước khi phân phối chính thức.
