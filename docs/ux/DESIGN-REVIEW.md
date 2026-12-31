# Đánh giá UI của plugin Gauge — góc nhìn thiết kế

Bản 0.9.3 (nhánh `ccr-3c0b6668-1u93qf`).

## Cách đánh giá và giới hạn

- **Nguồn:** ảnh chụp cửa sổ OpenIDEA thật trong `docs/desktop-ide/` (lần chạy đầy đủ gần nhất) và kết quả thử 26 tác vụ theo 4 mức người dùng trong `docs/ux/USER-LEVELS.md`.
- **Ba người dùng làm chuẩn:**
  - *Người mới*: tester vừa cài plugin, chưa biết Gauge có "runner", "concept", chưa biết phím tắt.
  - *Người dùng thường*: viết và chạy spec hằng ngày, dùng chuột là chính.
  - *Người thành thạo*: dùng bàn phím, dự án lớn, cần tốc độ và tuỳ biến.
- **Tiêu chí:** nhìn là hiểu; ít thao tác; thấy rõ bước tiếp theo; lỗi nói được phải làm gì; không có trạng thái "im lặng".
- **Chưa làm được:** đây là đánh giá chuyên môn trên ảnh và trên thao tác mô phỏng, **không phải** thử với người dùng thật. Chưa xem giao diện tối, chưa xem trên Windows, chưa xem màn hình lần đầu khi máy chưa cài Gauge.

## Tóm tắt

Plugin làm tốt phần "đọc": màu cú pháp, bản preview, hộp Edit Table, form cấu hình chạy đều có cấu trúc rõ. Điểm yếu nằm ở ba chỗ lặp lại trên nhiều màn hình:

1. **Nút chỉ có biểu tượng, không có chữ**, nên người mới phải đoán.
2. **Từ ngữ của Gauge và của code lộ ra giao diện** ("runner", "Values/Parameters", "Keyword", đường dẫn tuyệt đối).
3. **Trạng thái im lặng hoặc cũ**: bấm không có gì xảy ra, đổi màu chưa thấy ngay, dấu ở lề chưa cập nhật.

| Màn hình | Người mới | Dùng thường | Thành thạo | Vấn đề lớn nhất |
|---|---|---|---|---|
| Editor (màu, Run/Debug, lề) | Khá | Tốt | Tốt | Dòng chữ hành động của data file dồn một hàng |
| Hover và popup lỗi | Trung bình | Khá | Khá | Lặp nội dung, đường dẫn tuyệt đối |
| Cửa sổ Gauge (cây) | Yếu | Khá | Khá | 5 nút biểu tượng không nhãn, hai nút ▷ giống nhau |
| Preview | Trung bình | Tốt | Tốt | Ba kiểu nút chạy, nhãn "Both/Values/Parameters" |
| Mind map | Trung bình | Khá | Tốt | Mở ra bị cắt, nút `#` và `⟳` không rõ nghĩa |
| Form cấu hình chạy | Trung bình | Tốt | Tốt | Danh sách cấu hình tự sinh phình ra |
| Settings | Tốt | Tốt | Tốt | Từ "runner"; một ô thiếu giải thích |
| Syntax Colours | Khá | Tốt | Tốt | Không có nút đóng/lưu rõ; màu chưa áp ngay |
| Edit Table | Khá | Tốt | Tốt | Chữ `null` lạc trong hộp; ✕ đóng không hỏi |
| Thông báo | Yếu | Trung bình | Khá | Dài, kỹ thuật, không có nút hành động |

## Chi tiết từng màn hình

### 1. Editor — `05-editor.png`, `102-data-missing.png`

**Tốt**
- Tên spec, tên scenario, tag, tham số có màu khác nhau; đọc lướt là thấy cấu trúc.
- `Debug  Run` ngay trên tiêu đề, đúng chỗ người dùng nhìn.
- Chú thích sau step (`2 columns × 2 rows`, `2 lines`) cho biết file dữ liệu chứa gì mà không phải mở.

**Vấn đề**
- **Hàng chữ hành động của data file (nặng).** Trên một scenario có 5 mục liền nhau: `Create members.csv · Edit table of "Sign in each of" · Edit uneven.csv · Edit users.csv · Open mail.txt`. Chúng xếp theo bảng chữ cái chứ không theo thứ tự step, và nằm cách xa step mà chúng thuộc về. Người mới không biết mục nào ứng với dòng nào; người dùng thường phải đọc cả hàng để tìm.
- **`Debug` đứng trước `Run`.** Hành động chính (Run) nên đứng đầu; hiện thứ tự theo bảng chữ cái.
- **Lề trái hai cột biểu tượng.** Mỗi step có dấu "đã cài đặt", step có data file thêm một biểu tượng bảng. Khi mọi dòng đều có dấu, dấu đó hết giá trị thông tin; chỉ step *chưa* cài đặt mới cần nổi lên.
- **`file not found` màu xám.** Đây là lỗi nhưng trông như chú thích bình thường; dấu đỏ chỉ ở gạch dưới tên file.

### 2. Hover và popup lỗi — `06-hover.png`, `102-data-missing.png`

- **Hover của step quá cộc.** `Step implementation  Apply the <tier> discount` rồi `discount — src/test/java/shop/Steps.java:43`. Chữ `discount` là tên hàm nhưng không có nhãn; không có liên kết "Mở mã nguồn" để bấm (phải biết Ctrl+click).
- **Popup lỗi lặp nội dung.** Câu "File … members.csv doesn't exist" xuất hiện hai lần trong cùng một popup, một lần ở phần lỗi, một lần ở phần giải thích tham số.
- **Đường dẫn tuyệt đối.** `/tmp/gauge-desktop/data-shop/data/members.csv` dài và làm câu xuống dòng; người dùng chỉ cần `data/members.csv`.
- **Tốt:** `Create members.csv…` nằm ngay trong popup, đúng bước tiếp theo.

### 3. Cửa sổ Gauge — `13-gauge-tree.png`

- **Thanh 5 biểu tượng không nhãn (nặng với người mới).** Hai nút đầu đều là tam giác ▷ gần như giống hệt nhau; tiếp theo là một nút chạy có mũi tên vòng, dấu ✓ và nút làm mới. Không thể biết nút nào là "chạy tất cả", "chạy song song", "chạy lại cái hỏng", "validate" nếu không rê chuột từng cái.
- **Tên bị cắt.** `Checkout  checkou…`: tiêu đề và tên file gần như trùng nhau nên phần bị cắt lại là phần dễ phân biệt nhất.
- **Cây không mang kết quả chạy.** Sau khi chạy, người dùng phải sang cửa sổ Run để biết spec nào hỏng; cây Gauge không có dấu đạt/hỏng.
- **Tốt:** dòng trạng thái `4 specifications, 7 scenarios`; hai spec cùng tên `Login` được phân biệt bằng thư mục.

### 4. Preview — `08-preview-beside-code.png`

**Tốt**
- Giá trị của hàng dữ liệu được thay thẳng vào step kèm tên cột có màu; đây là phần giá trị nhất của plugin với người viết spec có bảng dữ liệu.
- Khối `BEFORE EVERY SCENARIO` tách riêng, khung nét đứt.

**Vấn đề**
- **Ba kiểu nút chạy cạnh nhau.** Nút ▶ xanh ở đầu, `▶ Row 1`, và ▶ ở mỗi scenario. Người mới không biết cái nào chạy cả file, cái nào chạy một hàng.
- **`Both | Values | Parameters` không có nhãn.** Phải bấm thử mới biết nó đổi cách hiện tham số.
- **`▸ Concepts` trông như nút chạy.** Tam giác nhỏ đứng ngay cạnh nút ▶ xanh.
- **Phần điều khiển chiếm chỗ.** Khoảng 200 px đầu là 4 hàng điều khiển trước khi tới nội dung; ở bề rộng mặc định, step bị ngắt dòng giữa câu.

### 5. Mind map — `26-mind-map.png`

- **Mở ra đã bị cắt.** Dòng "Part of the map is outside the view: drag to move, or press Fit" cho thấy lần mở đầu người dùng phải tự bấm Fit. Nên tự vừa khung khi mở.
- **Nút `#` và `⟳` không rõ nghĩa**, đứng cạnh các nút có chữ (`Expand all`, `Fit`, `Theme`).
- **Tốt:** hàng tag có số đếm, `Any | All`, ô tìm kiếm; với người thành thạo đây là công cụ lọc nhanh.

### 6. Form cấu hình chạy — `23-edit-configurations-form.png`

**Tốt**
- Dòng lệnh `gauge run …` hiện ngay khi sửa, có nút Copy: người thành thạo tin được cái sẽ chạy.
- Tag gợi ý dạng chip; `More options` giấu phần ít dùng.

**Vấn đề**
- **Danh sách cấu hình phình ra.** Mỗi lần chạy một file hay thư mục sinh một cấu hình (`Gauge: specs/account`, `Gauge: login.spec (specs/ac…`); ảnh đã có 14 mục. Người mới không biết mục nào do mình tạo.
- **`+ what you run` khó hiểu**, không rõ là chú thích hay nút.

### 7. Settings — `82-settings-mind-map-box.png`

- Gọn: 5 mục, 2 nhóm, mỗi mục có một dòng giải thích. Đây là màn hình ổn nhất.
- **"Ask the runner for its steps"** dùng từ của Gauge. Người dùng nghĩ theo kết quả: "Đọc step từ thư viện (dependency Maven/Gradle)".
- **"Format without inserting empty lines"** là mục duy nhất không có dòng giải thích.
- Không có lối sang Syntax Colours từ đây; người tìm chỗ đổi màu sẽ vào Settings trước.

### 8. Syntax Colours — `85-colours-dialog-chosen.png`

- **Tốt:** bố cục giống trang colour scheme quen thuộc: danh sách phần tử, màu, preview bấm được.
- **Không có nút đóng/lưu rõ.** Chỉ có ✕; dòng cuối nói "Saved as you choose" nhưng nhỏ và xám.
- **Màu chưa áp ngay.** Câu "an open file shows a new colour from its next edit" là một giới hạn kỹ thuật đẩy sang người dùng: đổi màu xong nhìn sang editor vẫn thấy màu cũ.
- **Nhãn `Keyword`, `Function`, `Punctuation`** là từ của lập trình viên; tester không cần biết.

### 9. Edit Table — `94-table-edit-grid.png`, `109-data-refused.png`

**Tốt**
- Lưới rõ, `Add row`, menu ⋮ ở từng cột và hàng, hoàn tác, dòng trạng thái "Changes not written to the file yet", `Cancel | Apply`.
- Với CSV lỗi, hộp thông tin nói rõ hàng nào sai và Apply sẽ làm gì.

**Vấn đề**
- **Chữ `null` lạc** ngay trên lưới (thấy trong `94-table-edit-grid.png`). Đây là lỗi hiển thị, người dùng nào cũng thấy.
- **✕ đóng không hỏi** khi còn thay đổi chưa ghi.
- **Bấm `Edit big.csv` (trên 2.000 hàng) hoặc file có ô nhiều dòng thì không có gì xảy ra**, không có thông báo.
- **Apply khi CSV đang mở ở tab khác** để lại thay đổi chưa lưu trong tab đó mà không nói.
- Hộp thoại cao cố định; bảng 3 hàng để lại hơn nửa hộp trống.

### 10. Thông báo

- Thông báo khi Maven lỗi dài ba câu, gồm cả lỗi gốc của Maven và hướng dẫn chạy `mvn test-compile` rồi chạy một lệnh khác. Không có nút để bấm ("Reload", "Mở Settings").
- Việc đọc thư viện mất 10 giây trở lên nhưng không có dấu hiệu nào gần step đang chờ.

## Việc nên làm, theo thứ tự

**Ưu tiên 1 — lỗi ai cũng gặp**
1. Bỏ chữ `null` trong Edit Table.
2. Bấm Edit trên file không mở được phải có thông báo nói lý do và lối khác (mở file dạng văn bản).
3. ✕ của Edit Table hỏi lại khi còn thay đổi.
4. Màu trong Syntax Colours áp ngay cho file đang mở.

**Ưu tiên 2 — người mới hiểu được ngay**
5. Thanh công cụ cửa sổ Gauge: gộp các kiểu chạy vào một nút ▶ có menu, hoặc thêm chữ; bỏ hai nút ▷ giống nhau.
6. Hành động của data file đặt theo từng step (hoặc xếp theo thứ tự step), không dồn một hàng theo bảng chữ cái.
7. `Run` đứng trước `Debug`.
8. Preview: đặt nhãn cho `Both/Values/Parameters`, đổi `▸ Concepts` thành ô chọn, phân biệt "chạy cả file" và "chạy hàng này" bằng chữ.
9. Đổi từ ngữ: "runner" thành "thư viện/dependency", bỏ `Keyword/Function`, dùng đường dẫn tương đối trong lỗi.

**Ưu tiên 3 — hoàn thiện**
10. Mind map tự vừa khung khi mở; thay `#` và `⟳` bằng chữ.
11. Popup lỗi không lặp câu; hover của step có liên kết mở mã nguồn.
12. Cây Gauge hiện kết quả lần chạy gần nhất.
13. Gom các cấu hình chạy tự sinh vào một nhóm riêng.
14. Thông báo Maven có nút hành động; có dấu "đang đọc thư viện" khi chờ.
15. Lề trái chỉ đánh dấu step chưa cài đặt hoặc step của thư viện.

## Trạng thái sau khi sửa (0.9.3)

Mọi mục dưới đây đã thử trong cửa sổ OpenIDEA thật (`node integration/desktop/run.js`, ảnh trong `docs/desktop-ide/`), trừ chỗ ghi khác.

| # | Việc | Trạng thái | Bằng chứng |
|---|---|---|---|
| 1 | Bỏ chữ `null` trong Edit Table | Đã sửa | D26 |
| 2 | Bấm Edit trên file không mở được phải có thông báo | Đã sửa: thông báo nói file có bao nhiêu hàng, kèm nút **Open <file>** | D31 |
| 3 | ✕ của Edit Table hỏi lại | Đã sửa theo cách IDE cho phép: IDE đóng ngay nên hộp thoại mở lại với nội dung đã gõ rồi hỏi | D26 |
| 4 | Màu trong Syntax Colours áp ngay cho file đang mở | **Không làm được.** IDE chỉ hỏi plugin màu của file khi nội dung file đổi và không có cách yêu cầu hỏi lại. Đã thử trong cửa sổ thật: màu vẫn chỉ hiện từ lần gõ kế tiếp. Hộp thoại giờ nói rõ điều đó và có nút **Done** | D25 |
| 5 | Thanh công cụ cửa sổ Gauge | Đã sửa: mỗi nút một hình riêng, tooltip nói việc nó làm. Không gộp thành menu (thanh của IDE không có nút menu cho plugin) | D5 |
| 6 | Hành động của data file theo từng step | Đã sửa: chữ chỉ đứng trên chính step của nó; step khác dùng nút ở lề + ghi chú + hover (IDE dồn mọi chữ lên step đầu tiên, plugin không đặt lại được) | D27 |
| 7 | `Run` trước `Debug` | Đã sửa (`▶ Run  Debug`) | D3, D27 |
| 8 | Preview: nhãn, ô chọn, nút chạy có chữ | Đã sửa. Phần điều khiển vẫn cao như cũ | trang trong trình duyệt (`docs/evidence/`), chưa chụp lại riêng trong cửa sổ IDE |
| 9 | Từ ngữ | Đã sửa: "Read steps from libraries", đường dẫn tương đối. Chữ `Keyword` còn lại một chỗ, trong ngoặc, để chỉ đúng tên màu trong scheme của IDE | D25, D27 |
| 10 | Mind map tự vừa khung; nút có chữ | Đã sửa | trang trong trình duyệt (`docs/evidence/M1-3-mo-tron.png`) |
| 11 | Popup không lặp câu; hover có liên kết | Đã sửa | D3, D27 |
| 12 | Cây Gauge hiện kết quả chạy | Đã sửa | D6 |
| 13 | Gom các cấu hình chạy tự sinh | **Không làm được**: IDE không có nhóm cho cấu hình chạy của plugin; cấu hình theo file là thứ đặt tên cho tab Run | — |
| 14 | Thông báo Maven có nút; dấu "đang đọc thư viện" | Đã sửa: nút **Try again**; việc đọc hiện trong thanh tiến trình của IDE | unit test; chưa dựng lại lỗi Maven trong cửa sổ thật cho riêng nút này |
| 15 | Lề trái chỉ đánh dấu step của thư viện/concept | Đã sửa | D3, D27 |

Còn nguyên như lúc đánh giá: chưa thử với người dùng thật; chưa xem giao diện tối, Windows và lần mở đầu tiên.
