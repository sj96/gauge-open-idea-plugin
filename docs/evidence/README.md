# Bằng chứng kiểm thử trực quan: chế độ Code/Preview, Preview và Mind Map

Sinh tự động bởi `node tools/visual/run.js`. Mỗi mục là một kịch bản người dùng: kỳ vọng → thao tác → điều kiểm tra được trên màn hình → ảnh chụp sau thao tác.

**Phạm vi:** trang thật (`web/`) + code thật của plugin (`examples/bridge.rs` gọi `Gauge::handle`) trên dự án mẫu `tools/visual/shop`, chạy trong Chromium. **Không phải** OpenIDEA: phần IDE (khung sandbox, mở file, khởi chạy `gauge`) được thay bằng mock host của SDK, nên dòng "Plugin gọi …" là lệnh plugin yêu cầu IDE thực hiện, không phải kết quả chạy `gauge` thật.

**Kết quả:** 233/233 điều kiểm tra đạt.

## C1. Mở spec: mặc định là code

*Kỳ vọng của người dùng:* Bấm vào file `.spec` thì vào editor code như mọi file khác; preview không tự chen vào.

1. **Thao tác:** *(Kiểm tra khai báo trong `plugin.toml` — phần này do OpenIDEA thực thi, harness không dựng được khung IDE nên không có ảnh.)*

2. **Thao tác:** Đọc khai báo custom editor và menu của plugin.
   - ✅ Custom editor `preview` có `priority = "option"`: OpenIDEA không dùng nó khi mở file, file mở bằng text editor (code)
   - ✅ Không còn khai báo nào `priority = "default"` giành file `.spec`
   - ✅ Nút **Gauge: Preview Specification** nằm trên thanh tab của editor khi file là spec
   - ✅ Có phím tắt Ctrl+Alt+P cho lệnh preview

## C2. Từ code sang preview: preview nằm bên cạnh code

*Kỳ vọng của người dùng:* Một thao tác (nút trên thanh editor / Ctrl+Alt+P) là thấy preview của đúng file đang sửa, code vẫn còn đó.

1. **Thao tác:** Đang mở `checkout.spec` ở chế độ code, bấm nút Preview → tool window **Gauge Preview** (bên phải, rộng 440px) hiện ra.
   - ✅ Preview hiện đúng spec đang được focus
   - ✅ Step đã điền dữ liệu dòng 1
   - ✅ Không có công tắc Code/Preview thừa (code đang nằm ngay bên cạnh)
   - ✅ Thanh công cụ không bị tràn ở bề rộng 440px
   - ✅ Không có lỗi script

   ![C2 bước 1](C2-1-preview-ben-canh-code.png)

## C3. Preview đi theo file đang sửa

*Kỳ vọng của người dùng:* Chuyển sang spec khác thì preview đổi theo; sang file Java thì preview giữ nguyên spec đang xem; gõ trong code thì preview cập nhật.

1. **Thao tác:** Chuyển tab editor sang `login.spec`.
   - ✅ Preview chuyển sang `login.spec`

   ![C3 bước 1](C3-1-theo-file-khac.png)

2. **Thao tác:** Chuyển tab editor sang `Steps.java` (không phải spec).
   - ✅ Preview giữ nguyên `login.spec`, không báo lỗi

3. **Thao tác:** Bấm tên file trên preview.
   - ✅ Plugin mở lại `login.spec` trong editor code

4. **Thao tác:** Sửa trong code: đổi `"3" lần` thành `"4" lần` (chưa lưu).
   - ✅ Preview hiện giá trị mới

   ![C3 bước 4](C3-4-go-trong-code.png)

5. **Thao tác:** Trong một cửa sổ IDE khác (dự án khác) có người gõ vào một spec: plugin gửi nội dung mới kèm thay đổi đó.
   - ✅ Preview của cửa sổ này giữ nguyên `login.spec`

6. **Thao tác:** Mở tool window khi đang ở `Steps.java` và chưa xem spec nào.
   - ✅ Preview hướng dẫn mở một file `.spec`, không báo lỗi

   ![C3 bước 6](C3-6-chua-co-spec.png)

## C4. Preview riêng một tab và quay lại code

*Kỳ vọng của người dùng:* Muốn đọc preview toàn màn hình: Open With › Gauge Preview; một nút là về lại code.

1. **Thao tác:** Chuột phải file / tab → **Open With › Gauge Preview**: preview mở thành tab riêng.
   - ✅ Thanh trên cùng có công tắc `Code | Preview`, Preview đang bật
   - ✅ Không có lỗi script

   ![C4 bước 1](C4-1-preview-rieng-tab.png)

2. **Thao tác:** Bấm **Code**.
   - ✅ Plugin mở `checkout.spec` trong text editor (`open_editor_as_text`)

## P1. Mở spec data-driven và đọc step với dữ liệu thật

*Kỳ vọng của người dùng:* Mở file là thấy ngay step đã điền giá trị của dòng 1, không phải làm gì thêm.

1. **Thao tác:** Mở `specs/orders/checkout.spec` (bảng `table: customers.csv`, 12 dòng).
   - ✅ Thanh dòng hiện 'Row 1 / 12' và tóm tắt dòng
   - ✅ Context step đã điền email của dòng 1
   - ✅ Step trong scenario đã điền hạng và tên của dòng 1
   - ✅ Thanh dòng chỉ một dòng; nguồn và kích thước bảng (12 dòng × 5 cột) nằm trong chú thích của dòng đang chọn
   - ✅ Chỉ hiện dòng đang chọn (bản ghi); bảng đầy đủ không hiện cùng lúc
   - ✅ Không có lỗi script

   ![P1 bước 1](P1-1-mo-spec.png)

## P2. Chuyển qua lại giữa các dòng dữ liệu

*Kỳ vọng của người dùng:* Đổi dòng bằng một thao tác; giá trị trong mọi step đổi theo; vẫn biết đang ở dòng nào khi đã cuộn xuống.

1. **Thao tác:** Bấm ▶ (dòng sau) hai lần.
   - ✅ Đang ở dòng 3
   - ✅ Step dùng dữ liệu dòng 3 (Chi Lê, member, Huế)
   - ✅ Bản ghi trên thanh dòng là dòng 3 (Chi Lê)

   ![P2 bước 1](P2-1-dong-3.png)

2. **Thao tác:** Cuộn xuống scenario cuối rồi nhấn phím →.
   - ✅ Thanh dòng vẫn nằm trong khung nhìn sau khi cuộn
   - ✅ Chuyển sang dòng 4 (Dũng Phạm) mà không phải cuộn lên
   - ✅ Vị trí cuộn được giữ nguyên (scenario cuối vẫn trong khung)

   ![P2 bước 2](P2-2-phim-mui-ten.png)

3. **Thao tác:** Bấm **▸ All rows** để mở bảng, bấm vào dòng 7, rồi gõ 12 vào ô số dòng.
   - ✅ Mở bảng thì bản ghi biến mất: chỉ còn bảng, dòng 4 đang chọn được tô
   - ✅ Bấm dòng 7 → Khánh Bùi
   - ✅ Gõ 12 → Quỳnh Mai (dòng cuối), nút ▶ bị khoá
   - ✅ Dòng 12 tự cuộn vào khung của bảng

   ![P2 bước 3](P2-3-dong-12.png)

4. **Thao tác:** Bảng 12 dòng đang mở: kéo mép phải của tiêu đề cột đầu sang phải 90px, rồi kéo hẹp lại còn 50px; chọn dòng khác; bấm đúp vào mép.
   - ✅ Khung bảng hiện đúng 5 dòng, các dòng còn lại cuộn trong bảng
   - ✅ Kéo sang phải: cột rộng thêm 90px, ô dữ liệu rộng theo
   - ✅ Kéo sang trái: cột hẹp hơn cả nội dung (50px), chữ bị cắt bằng …
   - ✅ Chọn dòng khác (trang vẽ lại) thì cột vẫn giữ độ rộng
   - ✅ Bấm đúp vào mép: cột về độ rộng theo nội dung

## P3. Tìm một dòng theo giá trị

*Kỳ vọng của người dùng:* Bảng dài: gõ vài chữ để còn lại các dòng cần xem, bấm vào là step đổi theo.

1. **Thao tác:** Gõ `gold` vào ô lọc, bấm kết quả thứ hai.
   - ✅ Còn 4 dòng hạng gold
   - ✅ Chọn đúng dòng 4 của file (Dũng Phạm), không phải dòng 2

   ![P3 bước 1](P3-1-loc-dong.png)

2. **Thao tác:** Sang dòng 5 — dòng có ô `cart_total` trống.
   - ✅ Giá trị trống được ghi rõ là 'empty', không biến mất

   ![P3 bước 2](P3-2-o-trong.png)

## P4. Đối chiếu giá trị với tham số gốc

*Kỳ vọng của người dùng:* Biết giá trị nào đến từ tham số / cột nào; quay về xem đúng như viết trong file.

1. **Thao tác:** Rê chuột lên một giá trị trong step.
   - ✅ Cột nguồn được tô sáng (trong bảng và trên thanh dòng)
   - ✅ Tooltip ghi tên tham số

   ![P4 bước 1](P4-1-cot-nguon.png)

2. **Thao tác:** Bấm **⚙** rồi **Name**.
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
   - ✅ Có nhãn 'no column <voucher>'
   - ✅ Tham số vẫn hiện nguyên tên, không bị điền bừa
   - ✅ Step chưa có implementation được đánh dấu

   ![P7 bước 1](P7-1-sai-cot.png)

## P8. Chạy đúng thứ đang xem, nhảy tới mã nguồn

*Kỳ vọng của người dùng:* Chạy với đúng dòng dữ liệu đang chọn; bấm là tới dòng tương ứng trong file.

1. **Thao tác:** Bấm **▶ Chạy dòng 5**, ▶ của scenario `Tính phí giao hàng`, rồi ▶ ở thanh trên cùng.
   - ✅ Cạnh dòng dữ liệu chỉ có một nút chạy: dòng đang chọn (không còn nút All)
   - ✅ Ba nút chạy nói bằng chữ nó chạy gì (trước đây là ba tam giác ▶ giống nhau)
   - ✅ Ba nút chọn cách hiện tham số có nhãn đứng trước và tên nói rõ (trước đây: Both / Values / Parameters, không nhãn)
   - ✅ Mở concept là một ô đánh dấu, không phải nút tam giác cạnh nút chạy
   - ✅ Danh sách lựa chọn sau nút ⚙ đóng lại bằng Escape
   - ✅ ▶ ở thanh trên cùng chạy cả spec với mọi dòng (không có --table-rows)
   - ✅ Plugin gọi `gauge run --table-rows 5` cho spec
   - ✅ Lần chạy cả spec dùng configuration riêng của file: tab Run tên “Gauge: checkout.spec”
   - ✅ Plugin chạy đúng scenario (dòng 24 của file) với dòng dữ liệu 5

2. **Thao tác:** Giữ Ctrl bấm `<file:invoice_note.txt>`; bấm tên scenario, nhãn *concept*, rồi `table: customers.csv`.
   - ✅ Mở spec tại dòng của scenario
   - ✅ Mở file concept tại định nghĩa
   - ✅ Mở file CSV
   - ✅ Giữ Ctrl và bấm `<file:invoice_note.txt>` → mở đúng file đó để sửa

## P9. Preview theo kịp khi đang sửa spec

*Kỳ vọng của người dùng:* Sửa file bên trái, preview bên phải đổi theo mà vẫn giữ dòng đang chọn.

1. **Thao tác:** Sửa step tear down thành `* Tạm biệt <name> ở <city>` (chưa lưu).
   - ✅ Preview hiện step mới, đã điền giá trị
   - ✅ Vẫn ở dòng 5
   - ✅ Step mới chưa có implementation nên được đánh dấu
   - ✅ Tear down là một khối riêng có khung, nằm ngoài khối của scenario cuối
   - ✅ Các step chạy trước mỗi scenario cũng là một khối riêng

   ![P9 bước 1](P9-1-dang-sua.png)

## P10. Bảng dữ liệu riêng của scenario

*Kỳ vọng của người dùng:* Scenario có bảng riêng thì chọn dòng ngay tại scenario đó, không ảnh hưởng scenario khác.

1. **Thao tác:** Mở `discount.spec` (giao diện tối), bấm **▸ All rows** ở scenario đầu rồi bấm dòng 3 của bảng.
   - ✅ Lúc mở chỉ thấy dòng đang chọn; mở bảng thì bản ghi nhường chỗ cho bảng
   - ✅ Step của scenario dùng dòng 3: VIP50, 5000000, 50
   - ✅ Scenario không có bảng giữ nguyên giá trị tĩnh
   - ✅ Không có thanh dòng của spec (spec không có bảng)
   - ✅ Không có lỗi script

   ![P10 bước 1](P10-1-bang-scenario.png)

## P11. Đọc dòng dữ liệu trong khung hẹp (440px)

*Kỳ vọng của người dùng:* Biết đang ở dòng nào, dòng đó có những giá trị gì (đủ mọi cột), và mỗi giá trị trong step đến từ cột nào — không cần rê chuột, không bị cắt.

1. **Thao tác:** Mở `checkout.spec` trong tool window, bấm → 4 lần tới dòng 5 (dòng có ô trống).
   - ✅ Bản ghi của dòng hiện đủ 5 cột kèm giá trị
   - ✅ Ô trống `cart_total` được ghi rõ là 'empty'
   - ✅ Giá trị trong step mang tên tham số (`tier`)
   - ✅ Giá trị trong step cùng màu với cột của nó trong bản ghi
   - ✅ Thanh trên và thanh dòng không bị cắt
   - ✅ Nút đổi dòng là ‹ ›, không dùng ▶ (dễ nhầm với nút chạy)

   ![P11 bước 1](P11-1-ban-ghi-day-du.png)

2. **Thao tác:** Bấm **▸ All rows**; bảng rộng hơn khung: bấm mép **›** bên phải bảng.
   - ✅ Bảng thay cho bản ghi (không hiện cả hai)
   - ✅ Bảng báo còn cột bị khuất bên phải
   - ✅ Sau khi bấm, cột cuối `cart_total` nằm trong khung
   - ✅ Cột số dòng vẫn đứng yên bên trái

   ![P11 bước 2](P11-2-cot-bi-khuat.png)

## P12. Lọc rồi đi qua các dòng khớp

*Kỳ vọng của người dùng:* Lọc xong thì mũi tên phải đi qua đúng các dòng còn lại; nếu dòng đang xem không khớp bộ lọc thì phải được báo.

1. **Thao tác:** Đang ở dòng 5 (member), gõ `gold` vào ô lọc.
   - ✅ Cạnh mũi tên ghi 'filter: 4'
   - ✅ Báo dòng 5 không khớp bộ lọc, kèm đường tới dòng khớp đầu tiên
   - ✅ Ô lọc vẫn giữ con trỏ để gõ tiếp

   ![P12 bước 1](P12-1-loc-khong-khop.png)

2. **Thao tác:** Bấm ›, rồi ‹.
   - ✅ › từ dòng 5 tới dòng 7 (dòng gold kế tiếp), không phải dòng 6
   - ✅ ‹ từ dòng 7 về dòng 4 (dòng gold trước đó)
   - ✅ Step dùng dữ liệu dòng 4
   - ✅ Không có lỗi script

   ![P12 bước 2](P12-2-di-qua-dong-khop.png)

## P30. Preview trong khung hẹp cạnh code

*Kỳ vọng của người dùng:* Người viết spec để preview cạnh code, khung chỉ rộng khoảng 300 px. Phần điều khiển phải gọn để nội dung spec hiện ra ngay; lựa chọn ít dùng nằm sau một nút.

1. **Thao tác:** Mở `discount.spec` với preview rộng 300 px.
   - ✅ Tên file, nút View và nút chạy nằm trên một dòng
   - ✅ Thanh trên cùng chỉ cao một dòng (trước: ba dòng)
   - ✅ Hai lựa chọn cách hiện step không chiếm chỗ: nằm sau nút ⚙
   - ✅ Chữ của step dùng gần hết bề rộng dòng (trước: mất một phần cho '→ impl :12' vô hình)
   - ✅ Không có lỗi script

   ![P30 bước 1](P30-1-hep-gon.png)

2. **Thao tác:** Bấm **⚙**.
   - ✅ Hiện 'Parameters show' với ba nút và ô 'Expand concepts'
   - ✅ Ba nút nằm trọn trong khung, không bị cắt (trước: nút 'Name' bị cắt)
   - ✅ Danh sách mở đè lên trang, không đẩy nội dung xuống

   ![P30 bước 2](P30-2-hep-view.png)

3. **Thao tác:** Chọn **Value**, rồi bấm **⚙** lần nữa.
   - ✅ Lựa chọn được giữ, danh sách đóng lại

   ![P30 bước 3](P30-3-hep-view-gap.png)

4. **Thao tác:** Rê chuột lên một step.
   - ✅ Đường tới dòng code của step hiện ra phía trên cuối dòng

   ![P30 bước 4](P30-4-hep-step-link.png)

## P31. Kết quả lần chạy hiện ngay trong preview

*Kỳ vọng của người dùng:* Bấm Run trong preview rồi phải nhìn sang cửa sổ Run mới biết kết quả. Người dùng muốn thấy scenario nào đạt, scenario nào hỏng và vì sao ngay tại chỗ đang đọc.

1. **Thao tác:** Chưa chạy lần nào.
   - ✅ Không scenario nào ghi kết quả

   ![P31 bước 1](P31-1-ket-qua-chua-chay.png)

2. **Thao tác:** Một lần chạy đang diễn ra: scenario đầu đã xong, scenario thứ hai đang chạy.
   - ✅ Scenario đầu ghi '✓ Passed'
   - ✅ Scenario thứ hai ghi 'Running…'
   - ✅ Đầu trang ghi 'Running…'

   ![P31 bước 2](P31-2-ket-qua-dang-chay.png)

3. **Thao tác:** Lần chạy kết thúc: scenario thứ hai hỏng.
   - ✅ Scenario thứ hai ghi '✕ Failed', khung viền đỏ
   - ✅ Ngay dưới tên scenario là điều Gauge báo: step hỏng và thông báo lỗi
   - ✅ Chỉ ba dòng đầu được hiện, kèm nút xem hết
   - ✅ Đầu trang tóm tắt: 'Last run: 1 failed, 1 passed'
   - ✅ Scenario đầu vẫn ghi '✓ Passed'
   - ✅ Không có lỗi script

   ![P31 bước 3](P31-3-ket-qua-hong.png)

4. **Thao tác:** Bấm **Show all … lines**.
   - ✅ Cả stack trace hiện ra

   ![P31 bước 4](P31-4-ket-qua-xem-het.png)

## P32. Preview đi theo con trỏ trong code

*Kỳ vọng của người dùng:* Spec dài, người dùng đang sửa scenario ở cuối file. Preview cạnh code phải hiện đúng scenario đó, không bắt người dùng tự cuộn.

1. **Thao tác:** Con trỏ trong code xuống dòng 18, thuộc scenario thứ hai.
   - ✅ Trước đó scenario thứ hai nằm ngoài khung nhìn
   - ✅ Scenario thứ hai được đánh dấu là scenario đang sửa
   - ✅ Preview tự cuộn tới scenario đó

   ![P32 bước 1](P32-1-theo-con-tro.png)

2. **Thao tác:** Người dùng tự cuộn preview lên đầu, rồi con trỏ sang dòng kế trong cùng scenario.
   - ✅ Preview không giật về: chỗ người dùng cuộn tới được giữ

   ![P32 bước 2](P32-2-theo-con-tro-khong-giat.png)

3. **Thao tác:** Con trỏ lên dòng 6, thuộc scenario đầu.
   - ✅ Scenario đầu được đánh dấu, scenario thứ hai thôi
   - ✅ Không có lỗi script

   ![P32 bước 3](P32-3-theo-con-tro-len.png)

## P33. Bảng 12 cột, giá trị dài, trong khung hẹp

*Kỳ vọng của người dùng:* File dữ liệu thật thường có hàng chục cột và giá trị dài cả câu (địa chỉ, thông báo). Người đọc cần: thấy step gọn, đọc được trọn một dòng dữ liệu, và bảng không bị một cột dài đẩy hết các cột khác ra ngoài.

1. **Thao tác:** Mở `wide.spec` (bảng `orders_wide.csv`: 8 dòng × 12 cột) với preview rộng 320 px.
   - ✅ Phần đầu trang vẫn hai dòng mỏng: dòng dữ liệu nằm trên một dòng, cắt ở mép
   - ✅ Chữ của step không bị nhãn ép thành mỗi dòng một chữ cái (trước: step có nhãn 'not implemented' cao hàng trăm px)
   - ✅ Giá trị dài trong step được cắt bằng …
   - ✅ Cả giá trị nằm trong chú thích của nó
   - ✅ Không có lỗi script

   ![P33 bước 1](P33-1-rong-hep.png)

2. **Thao tác:** Bấm vào giá trị bị cắt.
   - ✅ Giá trị hiện trọn vẹn

   ![P33 bước 2](P33-2-rong-gia-tri-day-du.png)

3. **Thao tác:** Bấm vào dòng dữ liệu đang chọn.
   - ✅ Dòng mở thành danh sách: 12 cột, mỗi cột một dòng, tên thẳng một cột
   - ✅ Giá trị dài xuống dòng, hiện trọn vẹn, không tràn khung
   - ✅ Danh sách có chiều cao giới hạn và cuộn được: không che hết spec

   ![P33 bước 3](P33-3-rong-danh-sach.png)

4. **Thao tác:** Nhấn → sang dòng 2.
   - ✅ Danh sách vẫn mở và hiện dòng 2

   ![P33 bước 4](P33-4-rong-danh-sach-dong-2.png)

5. **Thao tác:** Bấm lần nữa.
   - ✅ Dòng dữ liệu thu về một dòng

   ![P33 bước 5](P33-5-rong-thu-lai.png)

6. **Thao tác:** Mở cùng file trong một tab rộng 900 px, bấm **▸ All rows**.
   - ✅ Thấy trọn ít nhất 5 cột đầu (trước: cột địa chỉ và cột thông báo chiếm gần hết bề rộng)
   - ✅ Không cột nào rộng quá 300 px; giá trị dài bị cắt bằng …
   - ✅ Cả giá trị nằm trong chú thích của ô
   - ✅ Không có lỗi script

   ![P33 bước 6](P33-6-rong-bang.png)

## M1. Nhìn tổng quan dự án

*Kỳ vọng của người dùng:* Mở tool window là đọc được theo một chiều trái → phải: dự án, rồi spec, rồi scenario, kèm tag.

1. **Thao tác:** Mở tool window **Gauge Mind Map** (khung dưới, 1400×330).
   - ✅ 6 specification và 15 scenario của dự án mẫu
   - ✅ Đúng 2 cấp node: 6 node spec, 15 node scenario
   - ✅ Một chiều trái → phải: mọi spec nằm bên phải dự án, mọi scenario nằm bên phải spec của nó
   - ✅ Chữ ở cỡ đọc được (tỉ lệ ≥ 0.85), không bị thu nhỏ tới mức khó đọc
   - ✅ Có ghi chú nói bản đồ lớn hơn cửa sổ và cách xem hết
   - ✅ Nút trên thanh công cụ đều có chữ: không còn nút chỉ có ký hiệu `#` hay `⟳`
   - ✅ Không có lỗi script

   ![M1 bước 1](M1-1-tong-quan.png)

2. **Thao tác:** Bấm **Fit**.
   - ✅ Toàn bộ mindmap nằm trong khung

   ![M1 bước 2](M1-2-vua-khung.png)

3. **Thao tác:** Mở mindmap trong khung 1400×483 (bản đồ vừa ở khoảng 78%).
   - ✅ Mở ra là thấy cả bản đồ, không phải bấm Fit: không có ghi chú “lớn hơn cửa sổ”
   - ✅ Bản đồ tự thu nhỏ cho vừa, chữ vẫn đọc được (70% ≤ tỉ lệ < 85%)

   ![M1 bước 3](M1-3-mo-tron.png)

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

2. **Thao tác:** Bấm thêm tag `payment`, rồi chuyển **Any** → **All**.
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

## M6. Xuất mindmap ra ảnh

*Kỳ vọng của người dùng:* Cần đưa bản đồ spec vào tài liệu / slide / chat: lưu toàn bộ bản đồ đang hiển thị thành ảnh, không phải chụp màn hình từng phần.

1. **Thao tác:** Bấm **Export ▾** trên thanh công cụ.
   - ✅ Có hai lựa chọn: PNG image, SVG image

   ![M6 bước 1](M6-1-export-menu.png)

2. **Thao tác:** Chọn **PNG image** → hộp thoại lưu của IDE (ở đây: test nhận file, IDE thật mở hộp thoại Save).
   - ✅ File đề xuất tên theo dự án: `project-mindmap.png`
   - ✅ Là ảnh PNG thật
   - ✅ Ảnh chứa toàn bộ bản đồ (lớn hơn khung nhìn 330px), nét gấp đôi màn hình
   - ✅ Trang báo đã lưu ở đâu

   ![M6 bước 2](M6-2-export-png.png)

3. **Thao tác:** **Export ▾ → SVG image**.
   - ✅ File SVG độc lập: không còn class/CSS của trang, có nền
   - ✅ Đủ mọi node đang hiển thị, có tên spec
   - ✅ Không kèm nút điều khiển (▶ chạy, nút thu gọn)
   - ✅ Không có lỗi script

## M7. Đổi theme của mindmap

*Kỳ vọng của người dùng:* Chọn màu cho bản đồ ngay trên thanh công cụ; lần mở sau vẫn giữ; ảnh xuất ra theo đúng theme.

1. **Thao tác:** Bấm **Theme ▾** trên thanh công cụ của mindmap.
   - ✅ Có 5 theme, theme đang dùng (IDE theme) được đánh dấu ✓

   ![M7 bước 1](M7-1-theme-menu.png)

2. **Thao tác:** Chọn **Colour per specification**.
   - ✅ Mỗi spec một màu nhánh riêng (6 spec → 6 màu đường nối)
   - ✅ Nền vẫn là nền của IDE

   ![M7 bước 2](M7-2-theme-branches.png)

3. **Thao tác:** Chọn **Paper**.
   - ✅ Nền bản đồ đổi sang màu giấy; thanh công cụ vẫn theo IDE

   ![M7 bước 3](M7-3-theme-paper.png)

4. **Thao tác:** Chọn **Outline** (đen trắng, để in).
   - ✅ Nền trắng

   ![M7 bước 4](M7-4-theme-outline.png)

5. **Thao tác:** Chọn **Night**, rồi **Export ▾ → SVG / PNG**.
   - ✅ Nền bản đồ tối (IDE đang ở giao diện sáng)
   - ✅ Ảnh xuất ra có nền của theme Night
   - ✅ Không có lỗi script

   ![M7 bước 5](M7-5-theme-night.png)

6. **Thao tác:** Đóng rồi mở lại tool window (tải lại trang).
   - ✅ Theme Night được giữ lại (plugin lưu, trang không có bộ nhớ riêng)

   ![M7 bước 6](M7-6-theme-giu-lai.png)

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

## M8. Dự án rất lớn (1284 spec, 7200 scenario, tên gõ kiểu macOS)

*Kỳ vọng của người dùng:* Mở ra là thấy dự án gồm những mảng nào, không phải một dải đường nối; đi từ mảng xuống spec bằng vài cú bấm; chữ tiếng Việt đúng dấu.

1. **Thao tác:** Mở mindmap của dự án 1284 spec (cửa sổ 1400×800).
   - ✅ Đếm đủ 1284 spec / 7200 scenario
   - ✅ Dưới dự án là một cấp thư mục, tên theo đường dẫn `cha/con` (bỏ `specs/` chung), mỗi thư mục ghi số spec (24)
   - ✅ 43 thư mục → 43 đường nối từ dự án, không còn dải 1284 đường
   - ✅ Chữ đọc được (tỉ lệ ≥ 0.85)
   - ✅ Tên thư mục và dự án không có dấu rời
   - ✅ Không có lỗi script

   ![M8 bước 1](M8-1-mo.png)

2. **Thao tác:** Cuộn tới thư mục `thanh-toan/pho-bien`, bấm nút số của nó.
   - ✅ `thanh-toan/pho-bien` mở ra 24 spec, scenario còn gập (nút ghi số scenario)
   - ✅ Tên spec là chữ tiếng Việt dựng sẵn: 'Kiểm tra danh sách Phổ biến…', không có dấu rời
   - ✅ Thư mục vừa bấm đứng yên tại chỗ, vẫn trong khung nhìn

   ![M8 bước 2](M8-2-mo-thu-muc.png)

3. **Thao tác:** Bấm vào thư mục `thanh-toan/pho-bien`, rồi **▶ Run** ở thanh chi tiết.
   - ✅ Thanh chi tiết ghi đường dẫn thư mục và số spec
   - ✅ Plugin chạy đúng thư mục đó

   ![M8 bước 3](M8-3-chay-thu-muc.png)

4. **Thao tác:** Mở thư mục `chua-phan-loai` (276 spec nằm cạnh nhau trong một thư mục).
   - ✅ Chia thành 3 phần theo thứ tự: 1–100, 101–200, 201–276

   ![M8 bước 4](M8-4-thu-muc-phang.png)

5. **Thao tác:** Bấm **Expand all** (mở cả 1284 spec và mọi scenario).
   - ✅ Trang chỉ vẽ phần quanh khung nhìn: dưới 400 node trên tổng 8484
   - ✅ Vẽ lại trong dưới 2 giây
   - ✅ Không có lỗi script

   ![M8 bước 5](M8-5-mo-het.png)

6. **Thao tác:** Cuộn xuống 28 800 px bằng bánh xe chuột.
   - ✅ Phần mới vào khung nhìn được vẽ ngay: có scenario trên màn hình
   - ✅ Số node đang vẽ vẫn nhỏ

   ![M8 bước 6](M8-6-cuon.png)

7. **Thao tác:** Bấm **Fit** (cả bản đồ đã mở hết trong một khung nhìn).
   - ✅ Thu nhỏ hết mức (5%): hàng nghìn node là những ô nhỏ, không vẽ chữ (quá nhỏ để đọc)
   - ✅ Bản đồ mở hết cao hơn khung nhìn kể cả ở 5%: trang nói rõ còn phần nằm ngoài
   - ✅ Vẽ trong dưới 3 giây

   ![M8 bước 7](M8-7-fit-mo-het.png)

8. **Thao tác:** Bấm **Collapse all**, gõ `nguon tien vi tra sau 7` (không dấu), Enter.
   - ✅ Tìm không dấu ra tên gõ kiểu macOS: còn 1 spec
   - ✅ Ít kết quả: bỏ tầng thư mục, spec nối thẳng vào dự án
   - ✅ Enter chọn spec đó, đưa vào giữa khung nhìn
   - ✅ Chữ đúng dấu ở node và thanh chi tiết

   ![M8 bước 8](M8-8-tim.png)

9. **Thao tác:** Gõ `thanh toan` (288 spec khớp), Enter hai lần.
   - ✅ Vài trăm kết quả: vẫn theo thư mục `cha/con`, thư mục tự mở tới spec khớp
   - ✅ Enter chọn một kết quả và đưa vào giữa khung nhìn; Enter nữa sang kết quả kế
   - ✅ Không có lỗi script

   ![M8 bước 9](M8-9-tim-nhieu.png)

10. **Thao tác:** Xoá ô tìm. Dự án có 7246 tag (mỗi scenario một mã TC). Bấm vào ô chọn tag, gõ `tc-4321`, Enter.
   - ✅ Thanh tag gọn một hàng: 12 tag dùng nhiều nhất để bấm nhanh
   - ✅ Bấm vào ô là danh sách tag mở ra (200 dòng đầu, ghi còn bao nhiêu)
   - ✅ Gõ là danh sách thu lại: TC-4321 đứng đầu
   - ✅ Enter chọn tag: tag hiện trên thanh với dấu ×, ô gõ trống để chọn tiếp
   - ✅ Bản đồ còn đúng 1 spec / 1 scenario có tag đó, mở sẵn
   - ✅ Lọc xong trong dưới 1 giây
   - ✅ Không có lỗi script

   ![M8 bước 10](M8-10-nhieu-tag.png)

11. **Thao tác:** Xoá ô tìm, **Export ▾ → SVG**.
   - ✅ Ảnh xuất ra có đủ node đang hiện (không chỉ phần đang vẽ), chữ đúng dấu

## M9. Dự án có hơn 100 tag

*Kỳ vọng của người dùng:* Thấy ngay các tag dùng nhiều; cần thì xem hết hoặc gõ tìm; thanh tag không chiếm chỗ của bản đồ.

1. **Thao tác:** Mở mindmap của dự án 240 spec, 110 tag.
   - ✅ Thanh tag một hàng: ô `Choose among 110 tags…` và 12 tag dùng nhiều nhất
   - ✅ Chưa chọn tag nào thì không có công tắc Any/All

   ![M9 bước 1](M9-1-100-tag.png)

2. **Thao tác:** Bấm vào ô chọn tag.
   - ✅ Danh sách đủ 110 tag mở ra ngay dưới ô, mỗi dòng ghi số scenario; bản đồ vẫn thấy phía sau

   ![M9 bước 2](M9-2-100-tag-danh-sach.png)

3. **Thao tác:** Gõ `nhom-7` (không dấu), ↓, Enter; gõ tiếp `smoke`, Enter.
   - ✅ Gõ không dấu vẫn ra: `nhóm-7` đứng đầu, rồi `nhóm-70`…`nhóm-79`
   - ✅ ↓ rồi Enter chọn dòng thứ hai; danh sách vẫn mở, tay không rời bàn phím
   - ✅ Hai tag đã chọn nằm trên thanh với dấu ×; có hai tag thì công tắc Any/All mới hiện
   - ✅ Bản đồ lọc theo một trong hai tag; kết quả mở sẵn tới spec

   ![M9 bước 3](M9-3-100-tag-chon.png)

4. **Thao tác:** Esc, bấm **All**; bấm × trên một tag; rồi bấm một spec và bấm tag của nó ở thanh chi tiết.
   - ✅ All: chỉ còn scenario có cả hai tag (ít hơn Any)
   - ✅ × bỏ tag đó khỏi bộ lọc, các tag khác đứng yên
   - ✅ Bấm tag ở thanh chi tiết của node thêm tag đó vào bộ lọc
   - ✅ Không có lỗi script

   ![M9 bước 4](M9-4-100-tag-all.png)

## P13. Preview của spec có tên gõ kiểu macOS (dấu rời)

*Kỳ vọng của người dùng:* Tiêu đề và tên scenario hiện đúng dấu tiếng Việt như trong editor.

1. **Thao tác:** Mở preview của `specs/thanh-toan/pho-bien/s00.spec`.
   - ✅ File trên đĩa dùng dấu rời (NFD)
   - ✅ Preview hiện 'Kiểm tra danh sách Phổ biến Thanh toán 1' bằng chữ dựng sẵn, không còn dấu rời
   - ✅ Không có lỗi script

   ![P13 bước 1](P13-1-dau-tieng-viet.png)

