# Mẫu thử phát nền

Các tệp nhỏ trong thư mục này đủ để chạy kiểm thử tự động. Để tạo lại toàn bộ mẫu, gồm cả video dài dùng khi đo hiệu năng, chạy từ thư mục gốc dự án trong môi trường Python riêng.

```sh
python -m pip install Pillow==12.3.0 imageio-ffmpeg==0.8.1
python tests/fixtures/generate.py
```

Chương trình ghi đè các mẫu cùng tên và kiểm tra số khung giải mã được của từng video. Nó dùng bộ tạo hình chuyển động `testsrc2` của FFmpeg, bộ mã hóa `libx264` và phông chữ có sẵn của Pillow. Không cần tải tệp hình hay video nguồn. Các bản FFmpeg khác nhau có thể tạo dữ liệu nén khác nhau.

## Video

Cả hai clip đều là MP4 H.264 Constrained Baseline, 30 khung/giây, SDR BT.709, YUV 4:2:0 8 bit dải giới hạn, không âm thanh. Số ở giữa ảnh bắt đầu từ 0000.

| Tệp | Nội dung |
| --- | --- |
| `short.mp4` | 320 × 180, 1 giây, 30 khung để kiểm tra phát và lặp nhanh. |
| `target/fixtures/1080p30.mp4` | 1920 × 1080, 60 giây, 1.800 khung. Đường dẫn tính từ gốc dự án. Git bỏ qua tệp này. Khi lặp, số 1799 phải chuyển về 0000. |
| `truncated.mp4` | 64 byte đầu của `short.mp4`, còn dấu hiệu nhận dạng MP4 nhưng thiếu dữ liệu phát. |
| `invalid.mp4` | Văn bản thuần có đuôi MP4. |

## GIF

| Tệp | Nội dung |
| --- | --- |
| `transparent.gif` | 160 × 90, nền trong suốt. Khung đầu có chấm đỏ trong 40 ms. Khung sau thêm chấm xanh dương trong 120 ms. Khi lặp, chấm xanh biến mất. |
| `zero.gif` | Một khung không có thời gian chờ, dùng để kiểm tra giới hạn tốc độ phát. |
| `truncated.gif` | Dữ liệu bị cắt ở khung đầu. |
| `late-error.gif` | Khung đầu hợp lệ, khung thứ hai bị cắt. |
| `wide.gif` | 1921 × 100, vượt giới hạn chiều rộng. |
| `large.gif` | 1600 × 1600, vượt giới hạn tổng số điểm ảnh. |
| `bad-frame.gif` | Khung 1921 × 100 nằm trong ảnh khai báo 4 × 100, dùng để kiểm tra kích thước trước khi cấp phát bộ nhớ. |
