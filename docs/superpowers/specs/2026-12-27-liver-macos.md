# LiveR trên macOS

Đây là phương án cần thử trên máy Mac trước khi cam kết hỗ trợ. Lõi Rust quyết định lúc phát, dừng và tiếp tục. Mô-đun macOS quản lý cửa sổ trên luồng chính, cung cấp vùng hiển thị cho bộ phát và chuyển sự kiện hệ thống về lõi.

## Hình nền và Spaces

Tạo `NSWindow` không viền phủ màn hình đích. Tra [các mức cửa sổ Core Graphics](https://developer.apple.com/documentation/coregraphics/cgwindowlevelkey) bằng `CGWindowLevelForKey`. Thử đặt cửa sổ cao hơn nền một mức, chỉ hiện nếu vẫn thấp hơn lớp biểu tượng. Bật [ignoresMouseEvents](https://developer.apple.com/documentation/appkit/nswindow/ignoresmouseevents) và tránh kích hoạt cửa sổ để Finder tiếp tục nhận thao tác.

Dùng [canJoinAllSpaces, stationary và ignoresCycle](https://developer.apple.com/documentation/appkit/nswindow/collectionbehavior-swift.struct) để nền xuất hiện trên các desktop, đứng yên trong Mission Control và nằm ngoài vòng chuyển cửa sổ. Nếu lớp nền che biểu tượng, đóng cửa sổ và giữ nguyên hình nền hệ thống.

## Tạm dừng khi chơi game

Khi khởi động, chuyển ứng dụng, đổi Space hoặc [độ che phủ của cửa sổ nền thay đổi](https://developer.apple.com/documentation/appkit/nswindow/didchangeocclusionstatenotification), đọc ứng dụng đang nhận bàn phím qua [NSWorkspace](https://developer.apple.com/documentation/appkit/nsworkspace). Dùng [CGWindowListCopyWindowInfo](https://developer.apple.com/documentation/coregraphics/cgwindowlistcopywindowinfo%28_%3A_%3A%29) để lọc cửa sổ đang hiện theo PID và so khung cửa sổ với màn hình trong cùng hệ tọa độ Core Graphics. Bỏ qua lớp desktop và LiveR. Kiểm tra lại sau hiệu ứng chuyển cảnh, tránh quét từng khung hình.

Một cửa sổ phủ màn hình có thể là trình chiếu hoặc phim. Để nhận cả game chạy dạng cửa sổ, cho phép người dùng thêm mã ứng dụng (`bundle ID`) vào danh sách tự dừng. Khi thiếu dữ liệu, giữ lựa chọn thủ công và báo giới hạn nhận diện. Không chụp màn hình hay lưu tiêu đề cửa sổ.

## Điều kiện phát hành

- [ ] **MAC-01** Chuyển qua hai Space, vào Mission Control, kéo biểu tượng Finder và thử ngủ rồi đánh thức máy. Nền không giành tiêu điểm, không nhân đôi và biến mất khi thoát.
- [ ] **MAC-02** Thử game toàn màn hình, game không viền và game cửa sổ đã thêm vào danh sách. Xác nhận bộ phát ngừng xử lý và lệnh dừng tay vẫn còn hiệu lực sau khi thoát game.
- [ ] **MAC-03** [Ký](https://developer.apple.com/documentation/xcode/packaging-mac-software-for-distribution) thành phần nhúng rồi `LiveR.app` bằng Developer ID Application với Hardened Runtime và dấu thời gian. Tạo, ký `.dmg`, [gửi Apple kiểm tra bằng notarytool và gắn vé bằng stapler](https://developer.apple.com/documentation/security/notarizing-macos-software-before-distribution). Cài từ bản tải về trên máy sạch, mở qua Gatekeeper rồi gỡ. Chỉ công bố khi cả ba bài đạt.
