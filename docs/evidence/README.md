# Bằng chứng kiểm thử trực quan: chế độ Code/Preview, Preview và Mind Map

Sinh tự động bởi `node tools/visual/run.js`. Mỗi mục là một kịch bản người dùng: kỳ vọng → thao tác → điều kiểm tra được trên màn hình → ảnh chụp sau thao tác.

**Phạm vi:** trang thật (`web/`) + code thật của plugin (`examples/bridge.rs` gọi `Gauge::handle`) trên dự án mẫu `tools/visual/shop`, chạy trong Chromium. **Không phải** OpenIDEA: phần IDE (khung sandbox, mở file, khởi chạy `gauge`) được thay bằng mock host của SDK, nên dòng "Plugin gọi …" là lệnh plugin yêu cầu IDE thực hiện, không phải kết quả chạy `gauge` thật.

**Kết quả:** 26/26 điều kiểm tra đạt.

## P30. Preview trong khung hẹp cạnh code

*Kỳ vọng của người dùng:* Người viết spec để preview cạnh code, khung chỉ rộng khoảng 300 px. Phần điều khiển phải gọn để nội dung spec hiện ra ngay; lựa chọn ít dùng nằm sau một nút.

1. **Thao tác:** Mở `discount.spec` với preview rộng 300 px.
   - ✅ Tên file, nút View và nút chạy nằm trên một dòng
   - ✅ Thanh trên cùng chỉ cao một dòng (trước: ba dòng)
   - ✅ Hai lựa chọn cách hiện step không chiếm chỗ: nằm sau nút View
   - ✅ Chữ của step dùng gần hết bề rộng dòng (trước: mất một phần cho '→ impl :12' vô hình)
   - ✅ Không có lỗi script

   ![P30 bước 1](P30-1-hep-gon.png)

2. **Thao tác:** Bấm **View**.
   - ✅ Hiện 'Parameters show' với ba nút và ô 'Expand concepts'
   - ✅ Ba nút nằm trọn trong khung, không bị cắt (trước: nút 'Name' bị cắt)

   ![P30 bước 2](P30-2-hep-view.png)

3. **Thao tác:** Chọn **Value**, rồi bấm **View** lần nữa.
   - ✅ Lựa chọn được giữ, phần lựa chọn gập lại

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

