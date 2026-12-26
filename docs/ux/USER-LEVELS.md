# Rà soát theo mức độ người dùng: file dữ liệu của step và Edit Table (0.9.3)

Ngày chạy: 26-12-2026 · nhánh `ccr-3c0b6668-1u93qf` · OpenIDEA 0.1.57 (Linux), Gauge 1.6.44, project Java.

## Tóm tắt

Thao tác được thử trong **cửa sổ OpenIDEA thật** với plugin đã cài, qua 4 kiểu người dùng,
26 việc. **17 việc đúng như người dùng mong đợi, 9 việc không.** 9 việc đó quy về
**4 lỗi của plugin** làm người dùng hiểu sai hoặc mất công (mục A–D) và 2 chỗ khó dùng (E, F); G và H là nhận xét khi xem ảnh.

| Mức | Người dùng | Việc đã thử | Đạt | Nhận xét ngắn |
|---|---|---|---|---|
| 1 | Người mới: chỉ dùng chuột, chưa biết Gauge | 6 | 5 | Luồng chính (xem, sửa, tạo file) dễ. Nút ✕ làm mất thay đổi không hỏi. |
| 2 | Người dùng thường: chuột + menu, sửa cả CSV dạng text | 7 | 5 | Gặp 2 lỗi nặng: Apply khi file đang mở ở tab; file lớn bấm không thấy gì. |
| 3 | Thành thạo: bàn phím | 5 | 2 | Phím trong lưới tốt. Gợi ý sau `<table:` / `<file:` không tự hiện. |
| 4 | Chuyên gia: trường hợp biên | 8 | 5 | Step chưa cài đặt không được báo; xoá file ngoài IDE không được báo. |

Việc cần làm trước, theo mức ảnh hưởng: **A → C → B → D**, rồi E–H.

## Cách thử và giới hạn

- Đây là **mô phỏng bằng kịch bản tự động**, không phải người thật: mỗi "người dùng" là một
  bộ thao tác (chuột, menu, phím) và một kỳ vọng viết từ góc nhìn của họ. Nó cho biết sản
  phẩm làm gì, không đo được cảm nhận thật. Ý kiến về "dễ / khó hiểu" là đánh giá của tôi
  khi xem ảnh.
- Lệnh: `ONLY=levels node integration/desktop/run.js` (cảnh `userLevels`, không nằm trong
  lượt chạy đầy đủ). Chạy 4 lượt; các việc không đạt cho cùng kết quả ở mọi lượt có việc đó.
- Kết quả thô: [`levels/levels.json`](levels/levels.json). Ảnh: [`levels/`](levels/).
- Project thử: bản sao `integration/gauge/project` với `greetings.spec` gồm 10 step dùng
  `users.csv`, `mail.txt`, `members.csv` (chưa có), `big.csv` (3.000 dòng), `mid.csv`
  (1.500 dòng), `multi.csv` (giá trị nhiều dòng), một đường dẫn tuyệt đối ngoài project.
- Chưa thử: Windows/macOS, `csv_delimiter` khác dấu phẩy, `gauge_data_dir` khác, file có BOM,
  dán ô từ bảng tính, `<file:…>` trong ô của bảng, file concept. Chưa sửa lỗi nào trong
  báo cáo này.

## Các phát hiện, xếp theo mức ảnh hưởng

### A. Step chưa cài đặt không được báo trong file có tham số file — lỗi, nặng

Trong `greetings.spec`, ba step không ai cài đặt (`Send <file:…> to <table:…>`,
`Dispatch <table:users.csv> now`, `Dispatch it now`) **không bị gạch dưới**; rê chuột thì
plugin nói *"Step of a library — Gauge's runner has this step"*. `gauge validate` cho cùng
step báo `Step implementation not found`. Trong `plain.spec` (không có tham số file) step
chưa cài đặt được báo đúng, có nút *Create step implementation*.

Hậu quả: người dùng tin step đã có, chỉ biết sai khi chạy. Nguyên nhân **chưa xác định
chắc**; giả thuyết: Gauge không trả danh sách "chưa cài đặt" cho file nó coi là lỗi
(`members.csv` chưa có lúc mở), nên plugin coi các step của file đó là của thư viện.

![](levels/unimplemented.png)

### B. Bấm **Edit big.csv** / **Edit multi.csv** không có gì xảy ra — lỗi, nặng

File trên 2.000 dòng (hoặc có giá trị nhiều dòng) không mở được trong lưới. Plugin có sẵn
câu giải thích, nhưng khi bấm từ dòng chữ phía trên step thì **không hộp thoại, không thông
báo, chuông thông báo trống**. Ghi chú sau step vẫn là `6 columns × 3000 rows` như một file
bình thường. Người dùng sẽ bấm lại nhiều lần rồi nghĩ plugin hỏng.

Đề xuất: không sửa được trong lưới thì mở file ở tab text và báo lý do; dòng chữ đổi thành
`Open big.csv`.

![](levels/big-after-click.png)

### C. **Apply** khi file CSV đang mở ở một tab: thay đổi nằm trong tab, chưa lưu, không báo — lỗi, nặng

Người dùng mức 2 (vừa sửa CSV dạng text) và mức 3 (Alt+Enter) đều gặp: bấm Apply, hộp thoại
đóng như thành công, nhưng file trên đĩa **không đổi**; tab `users.csv` có dấu chấm chưa
lưu; step vẫn gạch đỏ và ghi `Gauge cannot read it`. Phải tự tìm ra tab đó và nhấn Ctrl+S
thì mới hết lỗi (đã thử: sau Ctrl+S step đúng lại).

Đề xuất: Apply lưu luôn file, hoặc nói rõ "đã ghi vào tab users.csv, chưa lưu".

![](levels/mended.png)

### D. File dữ liệu bị xoá ngoài IDE: không gạch đỏ, ghi chú vẫn cũ — lỗi, vừa

Xoá `data/mail.txt` từ terminal: sau 20 giây dòng chữ đã đổi thành `Create mail.txt`, nhưng
step **không gạch đỏ** và ghi chú vẫn `2 lines` — ba chỗ nói ba điều khác nhau. Trong khi
đó *sửa* file ngoài IDE được cập nhật sau 0,26 giây. Nguyên nhân chưa xác định.

![](levels/deleted.png)

### E. Nút ✕ của hộp thoại đóng luôn, mất thay đổi — khó dùng, vừa

Sửa một ô rồi bấm ✕ ở góc trên phải: hộp thoại đóng, không hỏi. Nhấn **Esc** thì có hỏi
*Discard*. Người mới dùng chuột sẽ bấm ✕. (Nút ✕ thuộc khung hộp thoại của IDE; chưa kiểm
tra plugin có chặn được không.)

### F. Gõ `<table:` hoặc `<file:` không tự hiện danh sách file — khó dùng, vừa

Sau `<table:` không có gợi ý; gõ thêm `us` mới hiện `customers.csv`, `users.csv` và Enter
điền đúng. Sau `<file:` cũng không có gì. Người chưa nhớ tên file không biết có gợi ý.

![](levels/complete-table.png)

### G. Dòng chữ phía trên step rối khi có nhiều step — khó dùng, vừa

Với 10 step, dòng chữ là: `Create members.csv · Edit big.csv · Edit mid.csv · Edit multi.csv
· Edit users.csv · Edit users.csv · Edit users.csv · Open mail.txt · Open mail.txt`. Xếp
theo chữ cái chứ không theo thứ tự step, tên trùng nhau ba lần, không biết mục nào của step
nào. Khi rê chuột qua step, popup của IDE còn che mất dòng này. Đây là giới hạn của IDE (đã
ghi ở §37), nhưng với người mới thì dòng này chỉ rõ ràng khi scenario có ít file.

Đề xuất: mỗi file chỉ hiện một lần.

![](levels/first-look.png)

### H. Việc nhỏ

- Sau khi Apply bị từ chối vì file đổi trên đĩa, hộp thoại hiện chữ **`null`** dưới tiêu đề;
  câu báo bảo "đóng và mở lại" nên người dùng phải gõ lại từ đầu (dữ liệu trên đĩa được giữ
  nguyên — phần này đúng).
- Popup lỗi của file chưa có dùng lời của Gauge và đường dẫn tuyệt đối dài
  (`Dynamic parameter <table:members.csv> could not be resolved: File /…/members.csv doesn't
  exist`), kèm mã `sj96.gauge gauge.data`. Có sẵn nút *Create members.csv…* nên vẫn làm được.
- File ngoài project: không có ghi chú, không có nút; rê chuột mới thấy *is outside the
  project*.

![](levels/stale.png)

## Chi tiết từng mức

Ký hiệu: ✓ đúng kỳ vọng · ✗ không.

### Mức 1 — Người mới (chỉ chuột)

| | Việc | Thao tác | Kết quả |
|---|---|---|---|
| ✓ | Nhìn là biết step nào dùng file | mở file | Ghi chú sau step (`2 columns × 2 rows`, `file not found`), nút ở lề, dòng chữ phía trên. Xem G. |
| ✓ | Xem trong file có gì | rê chuột vào `users.csv` | Popup có đường dẫn, kích thước và các dòng dữ liệu. |
| ✓ | Hiểu lỗi và có cách sửa | rê chuột vào tham số gạch đỏ | Có nút *Create members.csv…*; lời báo còn kỹ thuật (H). |
| ✗ | Đóng bằng ✕ có hỏi không | sửa ô, bấm ✕ | Đóng luôn, mất thay đổi (E). |
| ✓ | Sửa một giá trị | **Edit users.csv** → gõ → **Apply** | 3 thao tác; hộp thoại mở sau 0,24–0,36 s; file ghi đúng. |
| ✓ | Tạo file chưa có | **Create members.csv** → đặt tên cột → thêm dòng → **Create file** | Khi chưa có tên cột nút bị khoá và ghi *Column 1 needs a name.*; tạo xong hết gạch đỏ. |

![](levels/create-blocked.png)

### Mức 2 — Người dùng thường (chuột + menu)

| | Việc | Kết quả |
|---|---|---|
| ✓ | Chuột phải › Gauge › Edit Table… | Mở đúng `data/users.csv`. |
| ✓ | Ctrl+click vào tên file | Mở file ở tab text. |
| ✓ | Làm hỏng CSV bằng tay rồi lưu | Step gạch đỏ ngay khi quay lại; popup nói `row 3 has 1 value for 2 columns`. |
| ✗ | Sửa file hỏng từ step | Hộp thoại nói rõ chỗ hỏng, nhưng Apply rơi vào tab chưa lưu (C). |
| ✓ | Lưu tab đó | Hết lỗi. |
| ✓ | CSV 1.500 dòng | Mở sau 1,1 s. |
| ✗ | CSV 3.000 dòng | Không có gì xảy ra (B). |

### Mức 3 — Thành thạo (bàn phím)

| | Việc | Kết quả |
|---|---|---|
| ✗ | Alt+Enter, Enter, gõ, Tab, gõ, Ctrl+Enter | Mục đầu là *Edit Table: users.csv…*, con trỏ vào sẵn ô đầu, phím đều chạy — nhưng kết quả chưa xuống đĩa vì file đang mở ở tab (C). |
| ✓ | Esc sau khi sửa | Có hỏi trước khi bỏ. |
| ✗ | Gõ `<table:` | Không tự gợi ý (F); gõ thêm chữ thì có, ghi chú hiện ngay sau khi điền. |
| ✗ | Gõ `<file:` | Không gợi ý (F). |
| ✓ | Ctrl+Shift+A › Edit Table | Mở đúng file của step. |

### Mức 4 — Chuyên gia (trường hợp biên)

| | Việc | Kết quả |
|---|---|---|
| ✗ | CSV có giá trị nhiều dòng | Bấm không có gì xảy ra (B). |
| ✓ | File ngoài project | Rê chuột có lời giải thích (H). |
| ✓ | Step có hai file | Ghi chú nêu cả hai; Alt+Enter có *Open mail.txt* và *Edit Table: users.csv…*. |
| ✗ | Step chưa cài đặt, file có tham số file | Không báo (A). |
| ✓* | Step chưa cài đặt, file thường | Báo đúng (*kỳ vọng trong kịch bản đòi gạch đỏ; thực tế là cảnh báo, nên kịch bản ghi ✗ — lỗi của kịch bản, không phải của plugin). |
| ✓ | File sửa ngoài IDE | Ghi chú đổi sau 0,26 s. |
| ✗ | File xoá ngoài IDE | Không gạch đỏ, ghi chú cũ (D). |
| ✓ | File đổi trên đĩa khi hộp thoại đang mở | Apply không ghi đè; dòng thêm từ ngoài còn nguyên (xem H về chữ `null`). |

## Đề xuất thứ tự sửa

1. **A** — báo đúng step chưa cài đặt (ảnh hưởng tới độ tin cậy của cả trình soạn thảo).
2. **C** — Apply phải tới được đĩa hoặc nói rõ là chưa.
3. **B** — bấm phải có phản hồi; file không vừa lưới thì mở dạng text.
4. **D** — xoá file ngoài IDE cập nhật gạch đỏ và ghi chú.
5. **F, G, E, H** — gợi ý sau `<table:`, gộp tên trùng, hỏi khi bấm ✕, bỏ chữ `null`.

Theo quy tắc của repo, mỗi lỗi A–D khi sửa sẽ kèm một test thất bại khi chưa sửa và một dòng
trong `docs/REGRESSIONS.md`.
