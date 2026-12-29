# Windows 11 x64 · Dữ liệu kiểm thử M5

Bản nội bộ trên Windows 11 Pro 26H2 26300.10251. Dữ liệu nguồn của các bảng trong [báo cáo phát hành](../../../../release-0.1.md) ở thư mục này. Không dùng bản dựng debug, không có mã chạy trong tiến trình game. Cấu hình LiveR thử nghiệm được tách bằng biến môi trường chỉ cho tiến trình con. Không ghi tiêu đề cửa sổ của người dùng.

## Máy và phiên bản

- CPU Core i5-10300H, 8 bộ xử lý logic, 16 GiB RAM, nguồn AC, một màn hình 1920 × 1080 ở 60 Hz. Tỉ lệ gốc 125%. Intel UHD 31.0.101.2145 và GeForce GTX 1650 Ti 32.0.16.1714.
- GStreamer 1.28.10 MSVC x64, bộ giải mã `d3d11h264dec`. Trình nền dùng DX12 và DirectComposition. Xem [các tệp đã cài](installed.sha256), [cài đặt và gỡ](install.txt), [kiểm tra chữ ký](signatures.txt) và [kết quả Cargo](rust-checks.txt).
- Tệp MP4 H.264 Constrained Baseline 8-bit 4:2:0 SDR BT.709 1.920 × 1.080 ở 30 fps, 1.800 khung có số thứ tự, không có tiếng. SHA-256 `dd3668f42af660266fbf86662d0e4752e43f72ef9d731c64ddc568752cff3822`. [Tạo lại mẫu](../../../../../tests/fixtures/README.md). GIF là `transparent.gif`, SHA-256 `0335ed007e335dee052cdd99ac7fb5c36676d70d14a1f3a69c87cd4455fb94b6`. Cảnh thử là WGSL có sẵn.
- Sau khi dựng và kiểm tra trước gói, mở chương trình đã cài từ `%LOCALAPPDATA%\Programs\LiveR\bin`. Không truyền đường dẫn runtime vào phiên chạy. Khi cần số liệu, dùng `LIVER_TRACE_FRAMES=1` và chuyển stderr sang tệp. Mỗi bản ghi có cờ trạng thái, bộ đếm và mốc thời gian. Khi mọi giá trị không đổi, ứng dụng không tự hẹn giờ để ghi số liệu.

## Phương pháp đo

Dùng Python 3.14.4, psutil 7.2.2 và pywin32, lấy mẫu từ tiến trình riêng. Bộ đếm QPC chạy ở 10.000.000 tick/giây. Đóng giao diện quản lý. Sau 30 giây làm nóng, ghi mốc 0 rồi lấy 300 mẫu cách nhau 1 giây. Cột `elapsed` tính từ đầu quãng đo. `qpc` trong CSV tài nguyên là thời điểm lấy mẫu, còn `qpc` trong trace là thời gian DXGI. Cột `tick` ở trace lấy khi ứng dụng ghi trạng thái. Tính CPU theo chênh thời gian user + kernel của LiveR và mọi tiến trình con còn chạy tại mốc lấy mẫu, chia cho thời gian thực và tám CPU logic, nhân 100. Bộ nhớ là tổng Working Set tại mốc, chia 1.048.576 để ra MiB. Kiểm tra không có bộ phát thứ hai.

Tải GPU 3D, VideoDecode, VideoProcessing và Copy lấy từ bộ đếm PDH theo PID. Từng cột `all_*` là tổng theo engine của cả hệ thống, có thể vượt 100% do có nhiều engine và hai GPU. Bộ nhớ GPU dùng chung có thể trùng với Working Set, nên không cộng vào RAM. Trạng thái đã thoát dùng [off.csv](off.csv). Hai lần đo đầu có thay đổi cửa sổ ở giây 80 và 208, đã loại cả lượt. Lượt giữ lại có 301 mốc desktop. Đo khi tự dừng dùng [paused.csv](paused.csv), [trace](paused-trace.csv) và [lệnh thu nhỏ game](resume.json).

Khi phát, lấy từng mã `PresentCount` khác nhau từ [DXGI_FRAME_STATISTICS](https://learn.microsoft.com/windows/win32/api/dxgi/ns-dxgi-dxgi_frame_statistics), giữ bản ghi có `PresentRefreshCount == SyncRefreshCount` và thời điểm trong khoảng đo nửa mở. Không nội suy nếu thiếu một mã. So sánh số tick gốc với 500.000, không làm tròn về mili giây trước khi đếm khoảng trên 50 ms. Số khung `frames` đếm lần trình thành công của ứng dụng. `decoded` đếm ở đầu ra bộ giải mã. Không đồng nhất hai bộ đếm này với số lần màn hình quét một ảnh mới.

## Tích hợp Windows

[Nhật ký cài đặt](install.txt) khớp với 36 tệp trong [bảng SHA-256](installed.sha256). Kiểm tra DLL và plugin theo [danh mục bộ chạy đã ghim](../../../../../packaging/windows/runtime.sha256). Tệp phát hành được thử trước khi kèm DLL trong một thư mục trống, không có biến GStreamer và chỉ có PATH hệ thống, thoát với mã 0xC0000135. NSIS dùng trình quét và 6 plugin ở thư mục riêng. Lần chạy mới đã tự tạo bộ nhớ đệm ngay cả khi đường dẫn SDK truyền từ bên ngoài không hợp lệ. Sau khi dừng chương trình, khóa một DLL để buộc gỡ dở. Bộ cài giữ đăng ký và trình gỡ để thử lại. Sau khi mở khóa, gỡ và cài lại thành công.

**WIN-01.** Trên màn hình thật dùng Windows Settings để đổi từ 125% sang 100%, 150%, sau đó khôi phục 125%. Máy vốn ẩn biểu tượng. Trong lượt riêng, công cụ QA bật biểu tượng tạm thời qua [IFolderView2](https://learn.microsoft.com/windows/win32/api/shobjidl_core/nf-shobjidl_core-ifolderview2-setcurrentfolderflags), thử kéo biểu tượng Thùng rác, nhấn Esc trước khi thả rồi so lại vị trí. Cả hai mức thử nhận chuột ở SysListView32, mở menu chuột phải của Explorer, Alt+Tab không chọn lớp nền và Win+D vẫn hiện desktop. Sau thử đã phục hồi trạng thái ẩn ban đầu.

**WIN-02.** Trên máy thử, dùng Restart Manager theo đúng PID và mốc khởi tạo của tiến trình Explorer đang sở hữu Progman. Khi thử bản trước `a250f1ef`, một lần Windows báo lỗi 351 sau 30 giây. Trình quản lý không nhận lại desktop và có một WorkerW ẩn 166 × 47 ở vị trí lớp dự phòng. Đã khôi phục shell, sửa kiểm tra vùng phủ và giữ lớp nhận TaskbarCreated trên cửa sổ điều khiển kể cả khi đang tháo nền. Không thêm vòng kiểm tra liên tục. Bản mới thử ba lượt. Lượt đầu chờ 16 giây trước khi yêu cầu mở lại Explorer, vượt lịch thử lại tự động. Mỗi lần đều quan sát PID shell mới, một lớp nền duy nhất dưới lớp biểu tượng và bộ đếm tiếp tục. Kiểm tra buộc đóng và mở lại, đổi độ phân giải rồi khôi phục và 15 lần đóng riêng cửa sổ con khi ẩn quản lý. Xem [nhật ký desktop](desktop.txt). Thời gian cả chu kỳ khởi động lại Explorer gồm cả lúc chờ chủ động và khoảng ổn định, không dùng để đo độ trễ chuyển game.

## Ranh giới bằng chứng

- Lần cài thử dùng M4 đóng tạm với nhãn 0.0.4 để kiểm chứng cập nhật. M4 chưa từng có gói NSIS công khai. Máy thử đã có Rust và công cụ phát triển. Chỉ xác nhận chạy với các biến môi trường tách biệt và runtime cục bộ. Chưa đủ điều kiện máy Windows sạch.
- [Kiểm tra lớp nền](desktop.txt) bao gồm ba lần khởi động lại Explorer liên tiếp, lấy lại đúng một lớp, sau đó đóng đột ngột và khôi phục. Trước khi sửa, một cửa sổ con ẩn nhận hơn 130.000 WM_PAINT mỗi 750 ms, làm hàng đợi không rỗng. Bản sửa hoàn tất vòng vẽ bằng BeginPaint/EndPaint. Mã kiểm tra thông điệp tạm đã được bỏ khỏi bản cài. Cũng khắc phục so khớp DPI của cửa sổ con khi Explorer giữ DPI cũ.
- [Lượt chẩn đoán cũ](active-summary.txt) tương ứng ứng dụng trước khi sửa sự kiện khởi động game. Sau khi tạo cửa sổ SDL, WinEvent có thể đến sớm hơn giá trị mới từ GetForegroundWindow. Lượt game bị trượt này không được dùng làm số đo dừng.
- Máy có chế độ ngủ S3, nhưng chính sách AC chỉ cho phép bộ hẹn giờ đánh thức quan trọng. Chưa thử ngủ/thức vật lý hoặc rút màn hình duy nhất. Không đổi chính sách điện hay yêu cầu nâng quyền. Kết quả DXGI không phải phép đo quang học.

## QA-01 và QA-03

| Trạng thái | Giây đo | CPU LiveR | Working Set đỉnh | 3D LiveR | VideoDecode LiveR |
|---|---:|---:|---:|---:|---:|
| [Đã thoát](off.csv) | 300,000293 | 0% | 0 MiB | 0% | 0% |
| [Phát MP4](active.csv) | 300,000174 | 1,34375% | 197,5625 MiB | 32,8524% | 7,3992% |
| [SuperTuxKart toàn màn hình](paused.csv) | 300,000419 | 0% | 197,324 MiB | 0% | 0% |

Dữ liệu [trình khung khi chạy](active-trace.csv) cho thấy 8.997/9.000 mã DXGI. Trong 8.996 khoảng liên tiếp, 87 khoảng vượt 50 ms, tức 0,9671%. Khoảng dài nhất 66,6526 ms. Năm lần tua về đầu. Không khẳng định mã DXGI là số trên ảnh. Bộ đếm ứng dụng tại hai đầu kỳ lấy mẫu cách nhau 8.999 lần trình. Lần đo với game đang chạy có cùng PID ở trước trong cả 301 mốc, một lớp nền và không có cửa sổ quản lý. Máy có tải các engine 3D tổng hợp 89,1549%, trong đó phần gán cho LiveR bằng 0. Bộ đếm đứng ở 28 trình, 30 giải mã. Đồng hồ CPU của tiến trình có cùng giá trị 3,03125 giây ở đầu và cuối, nên 0% chỉ có nghĩa là không có thay đổi đo được. Độ trễ từ lệnh thu nhỏ game đến lần gửi khung 29 là 143,016 ms, đến khi DXGI ghi một khung mới là 194,645 ms.

Trong một lượt riêng để tránh làm nhiễu lần đo tải, công cụ QA chỉ đọc vùng số 384 × 144 ở (768, 468) của video chuẩn khi desktop đang ở trước. Không lưu ảnh desktop. Lấy 3.456 điểm mỗi mẫu, so kênh xanh lá với ngưỡng 128 và đối chiếu bộ chữ số đã giải mã độc lập trên Debian. Các mẫu số 1740–1799 và 0000–0059 có khoảng cách Hamming tối thiểu 44 bit. Chấp nhận lệch tối đa 21 bit. [648 mẫu tại năm biên](boundaries.csv) đều khớp, không có mẫu tối hoàn toàn và đủ năm lần chuyển 1799 → 0000. Mỗi lần quan sát có ít nhất 394 điểm sáng và không có số nào bị bỏ qua giữa hai mẫu liền kề. Phép đọc vùng ảnh có thể bỏ lỡ thay đổi ngắn giữa hai mẫu và không thay thế quan sát quang học. Không gộp thời điểm chụp ở lượt này vào phân bố khoảng DXGI.

[Thử kết hợp dừng tay và game cửa sổ](manual-trace.csv) cho cả ba nguồn. Trạng thái lần lượt là thủ công, cả hai, thủ công, phát, thủ công, cả hai, tự động, phát. Kiểm tra đầu tiên giữ nguyên hình khi rời game mà chưa bấm **Tiếp tục**. Để thử chiều ngược lại, công cụ gửi sự kiện chuột thẳng tới nút **Tiếp tục** của LiveR trong khi game vẫn ở trước, không gửi mã vào game. Bộ đếm giữ ở 130/145 cho MP4, 55/55 cho GIF, 127/0 cho cảnh GPU trong hơn 10 giây sau khi bỏ dừng tay. Chỉ tăng trở lại sau khi game mất tiêu điểm. Khi dùng chuột theo cách thông thường, bấm vào cửa sổ quản lý có thể chuyển tiêu điểm về LiveR.

## QA-02 · Chuyển vào và ra khỏi game

Chạy SuperTuxKart 1.5, cảnh Black Forest, seed 117. Chế độ toàn màn hình của SDL và chế độ desktop không viền đều có hình chữ nhật (0, 0, 1920, 1080). Cửa sổ thường có vùng hiển thị nhỏ hơn màn hình. Không đưa game vào danh sách khi thử tự nhận diện phủ kín. Mỗi nguồn chạy hai chuỗi 5 lần. Đo thêm một cặp khi chọn đường dẫn đầy đủ của game cửa sổ. Mỗi chuỗi bắt đầu bằng một lần thu nhỏ để chuẩn bị, rồi lấy từng cặp vào game và trở lại desktop.

[Thông điệp cửa sổ](requests.csv) dùng `SetWinEventHook` ngoài tiến trình, chỉ ghi phân loại game, desktop hoặc khác. Các cột `*_hook` lấy QPC khi nhận `EVENT_SYSTEM_FOREGROUND`. `*_event` là ước lượng dựa trên đồng hồ hệ điều hành độ phân giải thấp, giữ để đối chiếu. Bảng dùng `*_hook` cùng miền thời gian với DXGI. Khi dừng, ghi riêng thời điểm ứng dụng xác nhận dừng và thời điểm DXGI báo mã trình cuối. Khi trở lại, tìm mã DXGI đầu tiên lớn hơn bộ đếm trình đã giữ. [Kết quả 33 chuỗi](switches.csv) có thể tính lại từ [dữ liệu từng khung](switch-trace.csv) và [mốc hiển thị](presentation.csv). Lấy từ thời điểm yêu cầu chuyển cửa sổ còn cho giới hạn bảo thủ hơn, tối đa 303,134 ms tới xác nhận dừng và 658,027 ms tới DXGI.

| Nguồn | Toàn màn hình, 5 lượt | Không viền, 5 lượt | Cửa sổ đã chọn, 1 lượt |
|---|---:|---:|---:|
| MP4 | 76,29 / 29,61 ms | 17,66 / 70,79 ms | 1,87 / 62,86 ms |
| GIF | 68,99 / 76,34 ms | 11,01 / 121,92 ms | 1,55 / 85,34 ms |
| WGSL | 103,14 / 23,03 ms | 286,39 / 68,90 ms | 1,89 / 17,41 ms |

Mỗi ô là thời gian lớn nhất từ khi nhận sự kiện đến xác nhận dừng của LiveR và đến khung DXGI mới đầu tiên khi phát tiếp. Ở cả ba loại nền, bộ đếm tiếp tục từ khung đã dừng cộng 1. DXGI xác nhận khung mới đầu tiên của cả 33 lần trở lại. Khi game che desktop, DXGI trả về đúng mã trình cuối ở 31/33 lần, thời gian muộn nhất là 66,458 ms sau thông báo. Hai lần còn lại là WGSL toàn màn hình lượt 2 và không viền lượt 5. DXGI chỉ ghi được mã kế trước ngay khi dừng, sau đó nhảy đến mã tiếp theo lúc phát lại. Giá trị 0 trong `last_display_qpc` đánh dấu thiếu quan sát. Không suy diễn thời điểm hiển thị hai khung đó từ thời điểm ứng dụng dừng. Công cụ phân loại cả 42 lần thu nhỏ là `other` vì lớp cửa sổ không thuộc danh sách tên desktop đã nhận biết. [Đối chiếu riêng trong một phần các lượt](shell-focus.txt) cho thấy Explorer nhận tiêu điểm qua cửa sổ kích thước 0 × 0. Các mẫu xác minh chuyển khỏi game, không chứng minh toàn bộ desktop được để trống ở từng lần thu nhỏ.

Một lượt GIF toàn màn hình thiếu một thông báo từ công cụ đo dù trace đã ghi dừng. Bỏ cả lượt và chạy lại đủ năm cặp. Một lượt thử game chưa chọn hết thời gian chờ khi đóng giao diện tự động. Đã chạy lại cho cả ba nguồn và xác nhận chương trình thử thoát. Phép đo chuyển cửa sổ là kiểm tra chức năng. Không lấy số tải lúc này làm kết quả QA-01, QA-03 hay QA-04.

[Thử game chưa chọn và trình phát phim](policy.txt) xác nhận cửa sổ SuperTuxKart 1.5 chưa có trong danh sách không làm dừng bất kỳ loại nền nào. Tạo cửa sổ phát bằng WPF MediaElement, không có tiếng và phát tệp H.264 trên. Kiểm tra thời gian phim đang tăng. Khi cửa sổ chỉ chiếm một phần màn hình, cả ba nền vẫn phát. Mở rộng cửa sổ không viền phủ toàn bộ màn hình thì nền dừng. Thu nhỏ thì phát lại.

[Thử lỗi nguồn và khôi phục](recovery.txt) với MP4 cụt, MP4 sai định dạng, GIF lỗi muộn, GIF quá kích thước, tệp mất và JSON ghi dở. Không còn lớp nền che desktop khi không có nguồn hợp lệ. Trong [ảnh trình quản lý khi mất tệp](missing.png), nút **Chọn lại tệp** vẫn hiển thị. Giữ nguyên tệp gốc và tham chiếu. Mở lại GIF, ẩn và mở lại cửa sổ ba lần, giữ một lớp nền và một cửa sổ quản lý.

## QA-04

Chạy [SuperTuxKart 1.5](https://github.com/supertuxkart/stk-code/releases/tag/1.5), bản Windows x86_64 chính thức và màn Black Forest, từ thư mục thử tách biệt. Không cài game vào hệ thống và không đưa tài nguyên của game vào LiveR. Chỉ dùng tệp thực thi, thư viện và dữ liệu cần cho thử nghiệm. Không dùng tệp âm thanh. OpenGL 4.3, NVIDIA GTX 1650 Ti, 1920 × 1080 toàn màn hình không viền, tắt VSync, giới hạn đặt 1.000 fps, render scale 1, chi tiết hình học 5, bóng 2.048, bật SSAO, bloom, glow và MLAA. Dùng cùng cấu hình đầu vào cho cả sáu lượt, bật `--benchmark --no-sound --no-high-scores --disable-polling --seed=117 --fullscreen --screensize=1920x1080`. Bản thử khởi động tách biệt trước ba cặp, không tính vào bảng.

- SHA-256 của `supertuxkart.exe` là `cbbc2e03a79c669c02878a7345e46094657a7a8c4f4fd97496f909a0bcd5a650`. Tệp `benchmark_black_forest.replay` có SHA-256 `0049a18428049c02dcfdb6e2944c7ba7196f2a0017f239d0305ed12fb15614df`. Dấu vân tay cấu hình trong CSV lấy từ các dòng chứa dấu bằng của XML đầu vào đã bỏ khoảng trắng hai đầu, ghép theo thứ tự, dùng chung đối số.
- A là thoát hẳn LiveR. B là bật video trước khi mở game, để LiveR tự dừng. Thứ tự A1, B1, B2, A2, A3, B3. Mọi lượt thoát mã 0. [Mẫu kiểm tra](game-state.csv) cách nhau khoảng 500 ms. Kiểm tra cả 94 mốc của mỗi lượt, kể cả đoạn khởi động và lúc game sắp đóng. Game giữ tiêu điểm ở mọi mốc đã ghi. Mỗi lượt B có một cặp bộ đếm khung duy nhất và cờ dừng bằng 1 ở cả 94 mẫu. Không loại khung nào của bài đua đã được game ghi với thời lượng dương.
- [Thời gian 23.429 khung](game-frames.csv) lấy trực tiếp cột `Main loop(1)` ở `stdout.log.profile-black_forest-cpu-0.csv`. Xử lý như [mã tính thời gian của game](https://github.com/supertuxkart/stk-code/blob/1.5/src/utils/profiler.cpp), dùng micro giây và bỏ điểm không dương đầu bản ghi. Đối chiếu số khung và tổng thời gian với [báo cáo game](game-runs.csv). Phân vị 95 lấy vị trí `ceil(0,95 × n)` trong thứ tự tăng, đánh số từ 1. Đây là thời gian vòng lặp game, không phải chỉ riêng thời gian GPU hay phép đo quét màn hình.

| Cặp | Khung A / B | p95 A | p95 B | (B/A − 1) × 100% |
|---|---:|---:|---:|---:|
| 1 | 3.863 / 3.936 | 12,931 ms | 11,732 ms | −9,272% |
| 2 | 3.896 / 3.938 | 12,002 ms | 11,784 ms | −1,816% |
| 3 | 3.925 / 3.871 | 11,798 ms | 12,884 ms | +9,205% |

Trung vị −1,816% nằm trong ngưỡng 5% của kế hoạch. Cặp thứ ba vượt 5% khi xét riêng. Chênh lệch lớn giữa các lượt cho thấy chưa thể kết luận LiveR giúp tăng tốc game hoặc không bao giờ ảnh hưởng tới game. [Tính lại](verify.py) bằng Python 3.10 trở lên, chỉ dùng thư viện chuẩn.
