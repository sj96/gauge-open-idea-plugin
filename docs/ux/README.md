# Từ kịch bản người dùng đến giao diện: Preview và Mind Map

Tài liệu này ghi lại cách hai màn hình được thiết kế lại: bắt đầu từ việc người dùng cần làm,
đến thao tác thật, rồi mới đến giao diện; sau đó đánh giá lại giao diện ở đúng kích thước
khung mà IDE dành cho nó. Bằng chứng từng bước nằm ở [`docs/evidence`](../evidence/README.md).

## 1. Người dùng và việc họ cần làm

Người viết / bảo trì test Gauge (QA, dev), đang mở spec trong IDE.

| # | Tình huống | Điều họ cần biết / làm | Thao tác thật |
| --- | --- | --- | --- |
| P1 | Spec chạy trên bảng dữ liệu, step đầy `<tham số>` | "Với dòng này thì step đọc ra sao?" | Mở spec, nhìn step |
| P2 | Nghi một dòng dữ liệu gây lỗi | So sánh step giữa các dòng | Đổi dòng liên tục **trong khi mắt đang ở step phía dưới** |
| P3 | CSV vài chục – vài trăm dòng | Tìm dòng theo một giá trị | Gõ vài chữ, bấm dòng |
| P4 | Giá trị lạ trong step | "Nó đến từ cột nào?" | Rê chuột, đổi về tên tham số |
| P5 | Step là concept | "Thực ra chạy những step nào, với giá trị gì?" | Mở concept tại chỗ |
| P6 | Step nhận `<table:…>`, `<file:…>`, bảng viết kèm | Đọc dữ liệu mà không rời spec | Bấm vào tham số |
| P7 | Trước khi chạy | Thấy chỗ sai: cột không tồn tại, step chưa cài đặt | Lướt mắt |
| P8 | Đã tìm ra dòng cần thử | Chạy đúng dòng đó; nhảy tới mã nguồn | Một cú bấm |
| P9 | Đang sửa spec | Preview theo kịp, không mất dòng đang chọn | Gõ |
| M1 | Mới vào dự án / họp review | Nhìn tổng thể spec – scenario | Mở tool window |
| M2 | Nhớ mang máng tên scenario | Tìm ra và mở nó | Gõ (thường không dấu), Enter |
| M3 | Chuẩn bị chạy smoke / một nhóm tag | Xem nhóm đó gồm những gì, rồi chạy | Bấm tag, bấm chạy |
| M4 | Đang xem một nhánh | Chạy spec / scenario, thu gọn nhánh khác | Bấm trên node |
| M5 | Dự án hàng trăm spec | Vẫn dùng được | Tìm / lọc |

## 2. Bản đầu tiên sai ở đâu (đánh giá ở kích thước thật)

Bản đầu được vẽ và chụp thử ở khung rộng, dữ liệu giả. Đặt vào khung thật (preview ≈ 640 px
cạnh trình soạn thảo, mind map là tool window dưới cao ≈ 300 px) thì lộ ra:

| Kịch bản | Vấn đề nhìn từ phía người dùng | Sửa |
| --- | --- | --- |
| P2 | Cuộn xuống đọc step thì bảng và nút đổi dòng trôi mất: không biết đang ở dòng nào, muốn đổi phải cuộn lên ([ảnh trước](before-preview-scrolled.png)) | Thanh dòng cố định trên cùng: ⏮ ◀ Dòng n trên N ▶ ⏭, tóm tắt dòng, **Chạy dòng n**; phím ← → dùng được ở mọi vị trí cuộn |
| P1 | Bảng + thẻ dòng chiếm hơn nửa màn hình đầu, step (thứ cần đọc) nằm dưới mép | Bảng thấp lại (≈ 5 dòng, cuộn riêng, dòng chọn tự cuộn vào); thẻ dòng chỉ hiện khi ẩn bảng |
| P7 | `<voucher>` không có cột nhưng nhãn chỉ ghi "chưa có implementation"; nguyên nhân thật nằm trong tooltip | Nhãn riêng "không có cột `<voucher>`" |
| M1 | Mind map tự thu nhỏ cho vừa khung thấp → chữ ≈ 7 px, không đọc được ([ảnh trước](before-mindmap.png)) | Mặc định giữ cỡ chữ đọc được, lấy dự án làm tâm, báo khi có phần nằm ngoài khung; **Vừa khung** mới thu toàn bộ |
| M1 | Thanh gợi ý phía dưới luôn chiếm 30 px của khung 300 px | Thanh chi tiết chỉ hiện khi có node được chọn |
| M2 | Gõ xong phải rời bàn phím để bấm vào kết quả | Enter / Shift + Enter đi qua các kết quả, đưa node vào giữa khung |
| M3 | Lọc được theo tag nhưng không chạy được nhóm đang xem | **Chạy theo tag đã chọn** → `gauge run --tags "a | b"` / `"a & b"` |

## 3. Đánh giá lại sau khi sửa

65/65 điều kiểm tra trong [`docs/evidence`](../evidence/README.md) đạt, và từng ảnh đã được
xem lại bằng mắt. Những kỳ vọng **chưa** đáp ứng:

- **P2**: đặt con trỏ vào một dòng của bảng trong trình soạn thảo chưa làm preview nhảy theo
  dòng đó (trang preview không nhận được sự kiện di chuyển con trỏ).
- **P3**: bảng chỉ nhận 500 dòng đầu của CSV; dòng sau đó không chọn được.
- **M5**: với 120 spec trong khung thấp, người dùng chỉ thấy khoảng 14 spec quanh dự án và
  một chùm đường nối dày; tổng quan thật sự cần **Vừa khung** (chữ nhỏ) hoặc phóng to tool
  window. Tìm kiếm và lọc tag là cách dùng chính ở quy mô này.
- **M1**: tên node gốc là tên thư mục dự án, chưa có số liệu tổng (đã có ở thanh trên).
- Chưa có bằng chứng trong OpenIDEA thật — xem phạm vi ở đầu `docs/evidence/README.md`.
