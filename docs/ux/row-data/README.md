# Đánh giá lại phần dòng dữ liệu (data driven) từ ảnh chụp

Ảnh chụp bằng `node tools/visual/capture.js <thư mục>`: trang thật + code plugin thật trên dự
án mẫu, ở hai kích thước người dùng gặp — tool window bên cạnh code (440px) và tab riêng
(900px). `before/` là hiện trạng trước khi sửa, `after/` là sau khi sửa. Chưa phải ảnh trong
OpenIDEA thật.

Việc người dùng cần làm: *biết đang ở dòng nào → dòng đó có những giá trị gì → giá trị nào đi
vào chỗ nào trong step → đổi sang dòng khác*.

| # | Người dùng nhìn thấy gì (trước) | Vì sao khó dùng | Đã sửa thành | Ảnh trước → sau |
| --- | --- | --- | --- | --- |
| 1 | Thanh dòng chỉ hiện `n…` ở 440px; ở 900px mất cột cuối | Cuộn xuống đọc step là không còn biết dòng đang chọn chứa gì; ô trống của `cart_total` không thấy ở đâu | Bản ghi của dòng: mọi cột kèm giá trị, tự xuống hàng, luôn nằm trên cùng; ô trống ghi *rỗng* | [trước](before/panel-3-scrolled-steps.png) → [sau](after/panel-3-scrolled-steps.png) |
| 2 | `⏮ ◀ ▶ ⏭` màu đen cạnh nút `▶` xanh | `▶` vừa là "dòng sau" vừa là "chạy"; 4 nút nhỏ cho một việc | `‹ Dòng 5 / 12 ›`; về đầu/cuối bằng Home/End hoặc gõ số; hai nút chạy đặt cạnh nhau: **▶ Dòng 5**, **▶ Tất cả** | [trước](before/panel-1-open.png) → [sau](after/panel-1-open.png) |
| 3 | Mọi giá trị trong step cùng một màu xanh | Phải rê chuột từng cái mới biết đến từ tham số nào; công tắc Giá trị/Tham số chỉ cho xem một trong hai | Mỗi cột một màu, dùng chung cho bản ghi, đầu bảng và giá trị trong step; giá trị kèm tên tham số (chế độ **Cả hai**, mặc định) | [trước](before/panel-2-row5-empty-value.png) → [sau](after/panel-2-row5-empty-value.png) |
| 4 | Bảng bị cắt ngang ở mép phải, không có dấu hiệu gì; nút `▾` không nhãn | Không biết còn cột `cart_total`; không biết `▾` làm gì | Mép **›** báo còn cột và bấm để cuộn tới; cột số dòng đứng yên; nút ghi **Ẩn bảng**; ô trống trong bảng ghi *rỗng* | [trước](before/panel-1-open.png) → [sau](after/panel-6-last-row.png) |
| 5 | Lọc `gold` nhưng step vẫn hiện dòng 5 (member); `▶` đi sang dòng 6 không khớp | Bảng và step nói hai điều khác nhau; mũi tên bỏ qua bộ lọc | Mũi tên và phím ←/→ đi qua đúng các dòng khớp, có nhãn *lọc: 4 dòng*; báo khi dòng đang xem không khớp, kèm đường tới dòng khớp đầu tiên | [trước](before/panel-5-filter.png) → [sau](after/panel-5-filter.png), [bấm ›](after/panel-5b-filter-next.png) |
| 6 | Bảng của scenario có bộ điều khiển khác kiểu với bảng của spec | Phải học hai cách cho một việc | Cùng một bộ `‹ Dòng n / N ›`, cùng màu cột | [trước](before/panel-7-scenario-table.png) → [sau](after/panel-7-scenario-table.png) |

Kiểm tự động cho các điểm trên: kịch bản **P11**, **P12** trong
[`docs/evidence`](../../evidence/README.md).

## Còn chưa đạt

- Bản ghi + thanh dòng chiếm khoảng 80px cố định ở 440px (bảng 5 cột); bảng nhiều cột hơn
  thì bản ghi cao tối đa 3 hàng rồi phải cuộn bên trong.
- Bảng trên 6 cột dùng lại màu (6 màu xoay vòng); khi đó tên tham số trên giá trị mới là
  thứ phân biệt.
- Đặt con trỏ vào một dòng của bảng trong code chưa làm preview nhảy theo dòng đó.
- Bộ lọc tìm theo mọi cột, chưa lọc được theo một cột cụ thể.
