# Bằng chứng kiểm thử trực quan: Preview và Mind Map

Sinh tự động bởi `node tools/visual/run.js`. Mỗi mục là một kịch bản người dùng: kỳ vọng → thao tác → điều kiểm tra được trên màn hình → ảnh chụp sau thao tác.

**Phạm vi:** trang thật (`web/`) + code thật của plugin (`examples/bridge.rs` gọi `Gauge::handle`) trên dự án mẫu `tools/visual/shop`, chạy trong Chromium. **Không phải** OpenIDEA: phần IDE (khung sandbox, mở file, khởi chạy `gauge`) được thay bằng mock host của SDK, nên dòng "Plugin gọi …" là lệnh plugin yêu cầu IDE thực hiện, không phải kết quả chạy `gauge` thật.

**Kết quả:** 67/67 điều kiểm tra đạt.

## P1. Mở spec data-driven và đọc step với dữ liệu thật

*Kỳ vọng của người dùng:* Mở file là thấy ngay step đã điền giá trị của dòng 1, không phải làm gì thêm.

1. **Thao tác:** Mở `specs/orders/checkout.spec` (bảng `table: customers.csv`, 12 dòng).
   - ✅ Thanh dòng hiện 'Dòng 1 trên 12' và tóm tắt dòng
   - ✅ Context step đã điền email của dòng 1
   - ✅ Step trong scenario đã điền hạng và tên của dòng 1
   - ✅ Bảng CSV hiện đủ 5 cột và ghi số dòng
   - ✅ Không có lỗi script

   ![P1 bước 1](P1-1-mo-spec.png)

## P2. Chuyển qua lại giữa các dòng dữ liệu

*Kỳ vọng của người dùng:* Đổi dòng bằng một thao tác; giá trị trong mọi step đổi theo; vẫn biết đang ở dòng nào khi đã cuộn xuống.

1. **Thao tác:** Bấm ▶ (dòng sau) hai lần.
   - ✅ Đang ở dòng 3
   - ✅ Step dùng dữ liệu dòng 3 (Chi Lê, member, Huế)
   - ✅ Dòng 3 được tô chọn trong bảng

   ![P2 bước 1](P2-1-dong-3.png)

2. **Thao tác:** Cuộn xuống scenario cuối rồi nhấn phím →.
   - ✅ Thanh dòng vẫn nằm trong khung nhìn sau khi cuộn
   - ✅ Chuyển sang dòng 4 (Dũng Phạm) mà không phải cuộn lên
   - ✅ Vị trí cuộn được giữ nguyên (scenario cuối vẫn trong khung)

   ![P2 bước 2](P2-2-phim-mui-ten.png)

3. **Thao tác:** Bấm vào dòng 7 trong bảng, rồi gõ 12 vào ô số dòng.
   - ✅ Bấm dòng 7 → Khánh Bùi
   - ✅ Gõ 12 → Quỳnh Mai (dòng cuối), nút ▶ bị khoá
   - ✅ Dòng 12 tự cuộn vào khung của bảng

   ![P2 bước 3](P2-3-dong-12.png)

## P3. Tìm một dòng theo giá trị

*Kỳ vọng của người dùng:* Bảng dài: gõ vài chữ để còn lại các dòng cần xem, bấm vào là step đổi theo.

1. **Thao tác:** Gõ `gold` vào ô lọc, bấm kết quả thứ hai.
   - ✅ Còn 4 dòng hạng gold
   - ✅ Chọn đúng dòng 4 của file (Dũng Phạm), không phải dòng 2

   ![P3 bước 1](P3-1-loc-dong.png)

2. **Thao tác:** Sang dòng 5 — dòng có ô `cart_total` trống.
   - ✅ Giá trị trống được ghi rõ là 'rỗng', không biến mất

   ![P3 bước 2](P3-2-o-trong.png)

## P4. Đối chiếu giá trị với tham số gốc

*Kỳ vọng của người dùng:* Biết giá trị nào đến từ tham số / cột nào; quay về xem đúng như viết trong file.

1. **Thao tác:** Rê chuột lên một giá trị trong step.
   - ✅ Cột nguồn được tô sáng (trong bảng và trên thanh dòng)
   - ✅ Tooltip ghi tên tham số

   ![P4 bước 1](P4-1-cot-nguon.png)

2. **Thao tác:** Bấm **Tham số**.
   - ✅ Step hiện lại tên tham số

   ![P4 bước 2](P4-2-tham-so.png)

## P5. Xem concept chạy những step nào với dữ liệu này

*Kỳ vọng của người dùng:* Mở concept tại chỗ; step bên trong nhận đúng đối số và giá trị của dòng đang chọn.

1. **Thao tác:** Bấm ▸ ở step `Thanh toán giỏ hàng trị giá …` (dòng 5: Giang Võ, Cần Thơ).
   - ✅ Step con nhận đối số của step gọi: tổng tiền rỗng, Cần Thơ, Giang Võ
   - ✅ Step con chưa có implementation được đánh dấu

   ![P5 bước 1](P5-1-concept.png)

## P6. Xem dữ liệu của `<table:…>` và `<file:…>`, bảng trong step

*Kỳ vọng của người dùng:* Không rời spec vẫn đọc được bảng CSV và nội dung file mà step nhận.

1. **Thao tác:** Cuộn tới scenario `Tính phí giao hàng` — không bấm gì.
   - ✅ Bảng phí hiện 4 dòng × 3 cột, có dữ liệu
   - ✅ Nội dung file text hiện ngay dưới step

   ![P6 bước 1](P6-1-table-file.png)

2. **Thao tác:** Bấm vào `<table:shipping_fees.csv>` để gập lại.
   - ✅ Bảng phí được gập, nội dung file text vẫn hiện

   ![P6 bước 2](P6-2-gap-lai.png)

3. **Thao tác:** Xem bảng viết kèm step `Hoá đơn hiển thị các dòng`.
   - ✅ Ô `<name>`, `<city>`, `<tier>` trong bảng cũng được điền theo dòng đang chọn
   - ✅ Ô `<file:invoice_note.txt>` trong bảng hiện nội dung file ngay dưới bảng

   ![P6 bước 3](P6-3-bang-trong-step.png)

## P7. Phát hiện chỗ sai trước khi chạy

*Kỳ vọng của người dùng:* Tham số không khớp cột nào và step chưa cài đặt phải nổi bật ngay trong preview.

1. **Thao tác:** Xem scenario `Gửi email xác nhận` (dùng `<voucher>` không có trong CSV).
   - ✅ Có nhãn 'không có cột <voucher>'
   - ✅ Tham số vẫn hiện nguyên tên, không bị điền bừa
   - ✅ Step chưa có implementation được đánh dấu

   ![P7 bước 1](P7-1-sai-cot.png)

## P8. Chạy đúng thứ đang xem, nhảy tới mã nguồn

*Kỳ vọng của người dùng:* Chạy với đúng dòng dữ liệu đang chọn; bấm là tới dòng tương ứng trong file.

1. **Thao tác:** Bấm **▶ Chạy dòng 5**, rồi ▶ của scenario `Tính phí giao hàng`.
   - ✅ Plugin gọi `gauge run --table-rows 5` cho spec
   - ✅ Plugin chạy đúng scenario (dòng 24 của file) với dòng dữ liệu 5

2. **Thao tác:** Bấm tên scenario, nhãn *concept*, rồi `table: customers.csv`.
   - ✅ Mở spec tại dòng của scenario
   - ✅ Mở file concept tại định nghĩa
   - ✅ Mở file CSV

## P9. Preview theo kịp khi đang sửa spec

*Kỳ vọng của người dùng:* Sửa file bên trái, preview bên phải đổi theo mà vẫn giữ dòng đang chọn.

1. **Thao tác:** Sửa step tear down thành `* Tạm biệt <name> ở <city>` (chưa lưu).
   - ✅ Preview hiện step mới, đã điền giá trị
   - ✅ Vẫn ở dòng 5
   - ✅ Step mới chưa có implementation nên được đánh dấu

   ![P9 bước 1](P9-1-dang-sua.png)

## P10. Bảng dữ liệu riêng của scenario

*Kỳ vọng của người dùng:* Scenario có bảng riêng thì chọn dòng ngay tại scenario đó, không ảnh hưởng scenario khác.

1. **Thao tác:** Mở `discount.spec` (giao diện tối), bấm dòng 3 của bảng trong scenario đầu.
   - ✅ Step của scenario dùng dòng 3: VIP50, 5000000, 50
   - ✅ Scenario không có bảng giữ nguyên giá trị tĩnh
   - ✅ Không có thanh dòng của spec (spec không có bảng)
   - ✅ Không có lỗi script

   ![P10 bước 1](P10-1-bang-scenario.png)

## M1. Nhìn tổng quan dự án

*Kỳ vọng của người dùng:* Mở tool window là đọc được: dự án ở giữa, spec cấp 1, scenario cấp 2, kèm tag.

1. **Thao tác:** Mở tool window **Gauge Mind Map** (khung dưới, 1400×330).
   - ✅ 6 specification và 15 scenario của dự án mẫu
   - ✅ Đúng 2 cấp node: 6 node spec, 15 node scenario
   - ✅ Chữ ở cỡ đọc được (tỉ lệ ≥ 0.85), không bị thu nhỏ cho vừa khung
   - ✅ Có ghi chú khi một phần mindmap nằm ngoài khung
   - ✅ Không có lỗi script

   ![M1 bước 1](M1-1-tong-quan.png)

2. **Thao tác:** Bấm **Vừa khung**.
   - ✅ Toàn bộ mindmap nằm trong khung

   ![M1 bước 2](M1-2-vua-khung.png)

## M2. Tìm scenario theo tên

*Kỳ vọng của người dùng:* Gõ không dấu cũng ra; thấy ngay kết quả; Enter để đi tới, bấm đúp để mở.

1. **Thao tác:** Gõ `hoan tien` (không dấu), nhấn Enter hai lần.
   - ✅ Còn 1 spec 'Hoàn tiền' với 3 scenario
   - ✅ Phần khớp được tô đậm trong tên node
   - ✅ Enter chọn kết quả đầu, Enter lần nữa sang kết quả kế
   - ✅ Thanh chi tiết ghi file:dòng và tag của node đang chọn

   ![M2 bước 1](M2-1-tim-ten.png)

2. **Thao tác:** Bấm đúp scenario `Hoàn tiền một phần`.
   - ✅ Mở refund.spec đúng dòng của scenario (dòng 8)

## M3. Lọc theo tag

*Kỳ vọng của người dùng:* Chọn tag là còn lại đúng các scenario mang tag đó (kể cả tag thừa hưởng từ spec); kết hợp nhiều tag.

1. **Thao tác:** Xoá lọc, bấm tag `smoke`.
   - ✅ Còn 6 scenario: 3 của spec Đăng nhập (tag ở cấp spec) + 3 scenario gắn smoke
   - ✅ Scenario thừa hưởng tag từ spec có mặt

   ![M3 bước 1](M3-1-tag-smoke.png)

2. **Thao tác:** Bấm thêm tag `payment`, rồi chuyển **Bất kỳ** → **Tất cả**.
   - ✅ Bất kỳ: smoke hoặc payment → 9 scenario
   - ✅ Tất cả: smoke và payment → 1 scenario (Áp dụng ưu đãi…)

   ![M3 bước 2](M3-2-tag-tat-ca.png)

3. **Thao tác:** Bấm **▶ Chạy theo tag đã chọn**.
   - ✅ Plugin gọi `gauge run --tags "smoke & payment"`

## M4. Chạy và thu gọn ngay trên mindmap

*Kỳ vọng của người dùng:* Chạy một spec / scenario từ node; thu gọn nhánh không cần xem.

1. **Thao tác:** Chọn spec `Mã giảm giá` → **▶ Chạy**; rê lên scenario `Sai mật khẩu` → ▶.
   - ✅ Chạy cả spec
   - ✅ Chạy đúng scenario theo dòng

   ![M4 bước 1](M4-1-chay-node.png)

2. **Thao tác:** Bấm nút tròn cạnh một spec, rồi **Thu hết**.
   - ✅ Thu một spec: số node scenario giảm
   - ✅ Thu hết: không còn node scenario, nút tròn ghi số scenario

   ![M4 bước 2](M4-2-thu-gon.png)

## M5. Dự án lớn (120 spec, 480 scenario)

*Kỳ vọng của người dùng:* Vẫn mở được, vẫn tìm ra thứ cần tìm trong vài giây.

1. **Thao tác:** Mở mindmap của dự án 120 spec (giao diện tối).
   - ✅ Đếm đủ 120 spec / 480 scenario
   - ✅ Scenario được thu gọn sẵn để bản đồ không quá dày

   ![M5 bước 1](M5-1-du-an-lon.png)

2. **Thao tác:** Gõ `kho 8`, Enter.
   - ✅ Còn vài spec khớp, scenario của chúng tự mở ra
   - ✅ Chữ đọc được (tỉ lệ ≥ 0.85)
   - ✅ Không có lỗi script

   ![M5 bước 2](M5-2-du-an-lon-tim.png)

