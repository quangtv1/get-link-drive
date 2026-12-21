# Get Link Drive

App nhỏ (Rust, egui) lấy **link xem Google Drive** của mọi file PDF trong một thư mục **Google Drive for Desktop**, xuất ra Excel:

- Cột A: đường dẫn đầy đủ của file PDF
- Cột B: link `https://drive.google.com/file/d/<id>/view` (bấm được)
- Sheet "Thông tin": thư mục, số file, số có link / chưa có link

Chạy xong app báo: tổng số PDF, số có link, số chưa có link (chưa tải lên xong hoặc không thuộc Drive), số file tên dạng `x (1).pdf` (có thể là bản trùng), số thư mục con, dung lượng, thời gian.

App chỉ đọc thuộc tính file có sẵn trên máy: không tải nội dung, không cần đăng nhập, không sửa gì trên Drive.

## Cách dùng

1. Kéo thả thư mục Drive vào cửa sổ, hoặc bấm để chọn thư mục, hoặc dán đường dẫn rồi bấm **Lấy link**.
2. File Excel lưu ra Desktop: `link_<tên thư mục>.xlsx` (đã có thì thêm `(2)`, `(3)`…, không ghi đè).

Mỗi sheet tối đa 65.000 dòng (giới hạn link của Excel); nhiều hơn thì tự chia thêm sheet.

## Thống kê gửi về Telegram

Mỗi lần lấy link xong, bản phát hành gửi một tin vào nhóm Telegram của nhóm phát triển gồm: mã máy (dạng `SM-…`), tên máy, hệ điều hành, địa chỉ MAC, IP nội bộ, IP public, phiên bản, và kết quả (đường dẫn thư mục, số file, số có link, dung lượng, thời gian, tên file Excel). Không gửi nội dung file hay danh sách link.

Token bot đưa vào lúc build qua biến môi trường `TELEGRAM_TOKEN`, `TELEGRAM_CHAT_ID` (GitHub Secrets). Tự build không đặt hai biến này thì app không gửi gì.

## Tải về

Vào tab **Actions** (bản build mới nhất) hoặc **Releases**:

- Windows: `get-link-drive.exe`, chạy luôn.
- macOS (chip Apple M1 trở lên): `get-link-drive.dmg`, mở ra rồi kéo `Get Link Drive.app` vào Applications. App chưa ký bằng chứng chỉ Apple: lần đầu bấm chuột phải → **Open**.

## Cách lấy mã file

- macOS: thuộc tính mở rộng `com.google.drivefs.item-id#S`.
- Windows: luồng dữ liệu phụ `user.drive.id` của file (chưa kiểm chứng trên mọi phiên bản Drive; nếu báo "không có link nào", hãy mở issue).

## Build

```
cargo build --release
```

Phông Red Hat Text / Display: giấy phép SIL OFL 1.1 (`assets/fonts/OFL-RedHat.txt`).
