LiveR 0.1.0 · Windows 11 x64 · Bản thử nghiệm

1. Cài Microsoft Visual C++ v14 Redistributable x64 từ Microsoft.
   https://learn.microsoft.com/cpp/windows/latest-supported-vc-redist

2. Cài GStreamer 1.28.10 MSVC x86_64 cho Windows. Chọn "Only runtime".
   https://gstreamer.freedesktop.org/data/pkg/windows/1.28.10/msvc/
   Tên tệp là gstreamer-1.0-msvc-x86_64-1.28.10.exe.
   Nếu cài ở đường dẫn khác mặc định, đặt biến môi trường
   GSTREAMER_1_0_ROOT_MSVC_X86_64 trỏ tới thư mục chứa bin, lib và libexec.

3. Giải nén toàn bộ ZIP vào một thư mục trống, riêng tư và có quyền ghi.
   Chạy LiveR.cmd bằng tài khoản thường. ZIP không chứa DLL. Khi khởi chạy,
   LiveR.cmd chép các DLL, plugin và trình quét cần thiết từ bản GStreamer
   trên máy vào hai thư mục bin và lib của LiveR. Sau khi cập nhật GStreamer,
   hãy thoát LiveR rồi mở lại bằng LiveR.cmd. Chỉ chia sẻ tệp ZIP gốc.
   Tệp thực thi chưa có chữ ký Authenticode. Kiểm tra SHA256SUMS trên trang phát hành.

4. Chọn Dải cực quang rồi bấm Áp dụng, hoặc thêm tệp MP4/H.264 hay GIF cục bộ.
   Đóng cửa sổ sẽ ẩn giao diện. Chạy LiveR.cmd lần nữa để hiện lại.
   Để gỡ, chọn Thoát LiveR rồi xóa thư mục vừa giải nén.
   Cấu hình ở %APPDATA%\LiveR\settings.json. LiveR chỉ lưu đường dẫn đến tệp gốc.

Giấy phép MIT của LiveR nằm trong LICENSE. Xem thêm THIRD_PARTY_NOTICES.md.
Mã nguồn, hạn chế đã biết và báo lỗi tại https://github.com/ThVerstappen/LiveR
