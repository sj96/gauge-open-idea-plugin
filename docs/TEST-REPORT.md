# Test report

**✅ All passed** — 234/234 checks in 4 suites.

Plugin 0.4.1 · commit `25a1675` + 4 uncommitted file(s) · 2026-12-04 03:05 UTC

| Suite | Passed | Failed | Time | What it is |
|---|---|---|---|---|
| ✅ [Unit tests](#unit-tests) | 97 | 0 | 0s | The plugin's logic against the SDK's mock host (`cargo test`). |
| ✅ [Integration tests](#integration-tests) | 28 | 0 | 138s | The packaged plugin installed in OpenIDEA's real backend (`integration/`). `gauge` is a stand-in script. |
| ✅ [Pages: preview and mind map](#pages-preview-and-mind-map) | 100 | 0 | 7s | The real pages in a browser, answered by the plugin's code (`tools/visual/run.js`). |
| ✅ [Pages: run options](#pages-run-options) | 9 | 0 | 8s | The run options page, step by step (`tools/visual/options.js`). |

## Since the last report

Compared with commit `25a1675` (plugin 0.4.1). Source changed: 1 file changed, 19 insertions(+), 12 deletions(-).

**✅ Failed before, pass now (1)**

- Pages: preview and mind map — Plugin gọi `gauge run --tags "smoke & payment"`

## Unit tests

The plugin's logic against the SDK's mock host (`cargo test`).

| Module | Passed | Failed |
|---|---|---|
| editor › completion | 4 | 0 |
| editor › actions | 2 | 0 |
| editor › diagnostics | 3 | 0 |
| editor › features | 3 | 0 |
| editor › index | 3 | 0 |
| editor › syntax | 3 | 0 |
| gauge › format | 12 | 0 |
| gauge › impls | 8 | 0 |
| gauge › parse | 18 | 0 |
| gauge › props | 4 | 0 |
| gauge › step | 9 | 0 |
| gauge › text | 2 | 0 |
| paths | 2 | 0 |
| plugin | 10 | 0 |
| preview | 4 | 0 |
| project | 8 | 0 |
| run | 2 | 0 |

## Integration tests

The packaged plugin installed in OpenIDEA's real backend (`integration/`). `gauge` is a stand-in script.

**1 Package**

- ✅ Every contribution of the manifest is registered
- ✅ The ide installs the package and lists it without warnings
- ✅ The installed package holds every file the manifest points to

**2 Editor**

- ✅ Completion offers steps concepts and columns
- ✅ Files open in the plugins languages
- ✅ Format lays a specification out like gauge format
- ✅ Code is coloured with kinds the default schemes colour
- ✅ Structure and folds
- ✅ Problems are reported like gauge validate
- ✅ Run buttons lenses and quick fixes
- ✅ Hover definition markers and links
- ✅ Completion reaches the editor through the ides own request

**3 Tool windows and pages**

- ✅ Commands reveal the tool windows
- ✅ The mind map page gets every specification
- ✅ The gauge tree lists specifications and scenarios
- ✅ Run options are kept by the ide across a restart of the plugin
- ✅ The preview tool window is idle without a specification
- ✅ The preview page gets the specification with its data

**4 Running**

- ✅ Run anything suggests and runs gauge lines
- ✅ A project that is not trusted runs nothing
- ✅ The gutter button runs the scenario under it
- ✅ The active profile is part of every run the ide starts
- ✅ The ide lists the run configurations of the project
- ✅ The output of a run becomes the test tree

**5 Over time**

- ✅ Ai agents read the project over mcp
- ✅ The preview tool window follows the focused editor
- ✅ A saved specification updates the tree and the pages
- ✅ The plugin stays within the ides limits

## Pages: preview and mind map

The real pages in a browser, answered by the plugin's code (`tools/visual/run.js`).

**C1 Mở spec: mặc định là code**

- ✅ Custom editor `preview` có `priority = "option"`: OpenIDEA không dùng nó khi mở file, file mở bằng text editor (code)
- ✅ Không còn khai báo nào `priority = "default"` giành file `.spec`
- ✅ Nút **Gauge: Preview Specification** nằm trên thanh tab của editor khi file là spec
- ✅ Có phím tắt Ctrl+Alt+P cho lệnh preview

**C2 Từ code sang preview: preview nằm bên cạnh code**

- ✅ Preview hiện đúng spec đang được focus
- ✅ Step đã điền dữ liệu dòng 1
- ✅ Không có công tắc Code/Preview thừa (code đang nằm ngay bên cạnh)
- ✅ Thanh công cụ không bị tràn ở bề rộng 440px
- ✅ Không có lỗi script

**C3 Preview đi theo file đang sửa**

- ✅ Preview chuyển sang `login.spec`
- ✅ Preview giữ nguyên `login.spec`, không báo lỗi
- ✅ Plugin mở lại `login.spec` trong editor code
- ✅ Preview hiện giá trị mới
- ✅ Preview hướng dẫn mở một file `.spec`, không báo lỗi

**C4 Preview riêng một tab và quay lại code**

- ✅ Thanh trên cùng có công tắc `Code | Preview`, Preview đang bật
- ✅ Không có lỗi script
- ✅ Plugin mở `checkout.spec` trong text editor (`open_editor_as_text`)

**P1 Mở spec data-driven và đọc step với dữ liệu thật**

- ✅ Thanh dòng hiện 'Row 1 / 12' và tóm tắt dòng
- ✅ Context step đã điền email của dòng 1
- ✅ Step trong scenario đã điền hạng và tên của dòng 1
- ✅ Bảng CSV hiện đủ 5 cột và ghi số dòng
- ✅ Không có lỗi script

**P2 Chuyển qua lại giữa các dòng dữ liệu**

- ✅ Đang ở dòng 3
- ✅ Step dùng dữ liệu dòng 3 (Chi Lê, member, Huế)
- ✅ Dòng 3 được tô chọn trong bảng
- ✅ Thanh dòng vẫn nằm trong khung nhìn sau khi cuộn
- ✅ Chuyển sang dòng 4 (Dũng Phạm) mà không phải cuộn lên
- ✅ Vị trí cuộn được giữ nguyên (scenario cuối vẫn trong khung)
- ✅ Bấm dòng 7 → Khánh Bùi
- ✅ Gõ 12 → Quỳnh Mai (dòng cuối), nút ▶ bị khoá
- ✅ Dòng 12 tự cuộn vào khung của bảng

**P3 Tìm một dòng theo giá trị**

- ✅ Còn 4 dòng hạng gold
- ✅ Chọn đúng dòng 4 của file (Dũng Phạm), không phải dòng 2
- ✅ Giá trị trống được ghi rõ là 'empty', không biến mất

**P4 Đối chiếu giá trị với tham số gốc**

- ✅ Cột nguồn được tô sáng (trong bảng và trên thanh dòng)
- ✅ Tooltip ghi tên tham số
- ✅ Step hiện lại tên tham số

**P5 Xem concept chạy những step nào với dữ liệu này**

- ✅ Step con nhận đối số của step gọi: tổng tiền rỗng, Cần Thơ, Giang Võ
- ✅ Step con chưa có implementation được đánh dấu

**P6 Xem dữ liệu của `<table:…>` và `<file:…>`, bảng trong step**

- ✅ Bảng phí hiện 4 dòng × 3 cột, có dữ liệu
- ✅ Nội dung file text hiện ngay dưới step
- ✅ Bảng phí được gập, nội dung file text vẫn hiện
- ✅ Ô `<name>`, `<city>`, `<tier>` trong bảng cũng được điền theo dòng đang chọn
- ✅ Ô `<file:invoice_note.txt>` trong bảng hiện nội dung file ngay dưới bảng

**P7 Phát hiện chỗ sai trước khi chạy**

- ✅ Có nhãn 'no column <voucher>'
- ✅ Tham số vẫn hiện nguyên tên, không bị điền bừa
- ✅ Step chưa có implementation được đánh dấu

**P8 Chạy đúng thứ đang xem, nhảy tới mã nguồn**

- ✅ Plugin gọi `gauge run --table-rows 5` cho spec
- ✅ Plugin chạy đúng scenario (dòng 24 của file) với dòng dữ liệu 5
- ✅ Mở spec tại dòng của scenario
- ✅ Mở file concept tại định nghĩa
- ✅ Mở file CSV

**P9 Preview theo kịp khi đang sửa spec**

- ✅ Preview hiện step mới, đã điền giá trị
- ✅ Vẫn ở dòng 5
- ✅ Step mới chưa có implementation nên được đánh dấu

**P10 Bảng dữ liệu riêng của scenario**

- ✅ Step của scenario dùng dòng 3: VIP50, 5000000, 50
- ✅ Scenario không có bảng giữ nguyên giá trị tĩnh
- ✅ Không có thanh dòng của spec (spec không có bảng)
- ✅ Không có lỗi script

**P11 Đọc dòng dữ liệu trong khung hẹp (440px)**

- ✅ Bản ghi của dòng hiện đủ 5 cột kèm giá trị
- ✅ Ô trống `cart_total` được ghi rõ là 'empty'
- ✅ Giá trị trong step mang tên tham số (`tier`)
- ✅ Giá trị trong step cùng màu với cột của nó trong bản ghi
- ✅ Thanh trên và thanh dòng không bị cắt
- ✅ Nút đổi dòng là ‹ ›, không dùng ▶ (dễ nhầm với nút chạy)
- ✅ Bảng báo còn cột bị khuất bên phải
- ✅ Sau khi bấm, cột cuối `cart_total` nằm trong khung
- ✅ Cột số dòng vẫn đứng yên bên trái

**P12 Lọc rồi đi qua các dòng khớp**

- ✅ Cạnh mũi tên ghi 'filter: 4'
- ✅ Báo dòng 5 không khớp bộ lọc, kèm đường tới dòng khớp đầu tiên
- ✅ Ô lọc vẫn giữ con trỏ để gõ tiếp
- ✅ › từ dòng 5 tới dòng 7 (dòng gold kế tiếp), không phải dòng 6
- ✅ ‹ từ dòng 7 về dòng 4 (dòng gold trước đó)
- ✅ Step dùng dữ liệu dòng 4
- ✅ Không có lỗi script

**M1 Nhìn tổng quan dự án**

- ✅ 6 specification và 15 scenario của dự án mẫu
- ✅ Đúng 2 cấp node: 6 node spec, 15 node scenario
- ✅ Chữ ở cỡ đọc được (tỉ lệ ≥ 0.85), không bị thu nhỏ cho vừa khung
- ✅ Có ghi chú khi một phần mindmap nằm ngoài khung
- ✅ Không có lỗi script
- ✅ Toàn bộ mindmap nằm trong khung

**M2 Tìm scenario theo tên**

- ✅ Còn 1 spec 'Hoàn tiền' với 3 scenario
- ✅ Phần khớp được tô đậm trong tên node
- ✅ Enter chọn kết quả đầu, Enter lần nữa sang kết quả kế
- ✅ Thanh chi tiết ghi file:dòng và tag của node đang chọn
- ✅ Mở refund.spec đúng dòng của scenario (dòng 8)

**M3 Lọc theo tag**

- ✅ Còn 6 scenario: 3 của spec Đăng nhập (tag ở cấp spec) + 3 scenario gắn smoke
- ✅ Scenario thừa hưởng tag từ spec có mặt
- ✅ Bất kỳ: smoke hoặc payment → 9 scenario
- ✅ Tất cả: smoke và payment → 1 scenario (Áp dụng ưu đãi…)
- ✅ Plugin gọi `gauge run --tags "smoke & payment"`

**M4 Chạy và thu gọn ngay trên mindmap**

- ✅ Chạy cả spec
- ✅ Chạy đúng scenario theo dòng
- ✅ Thu một spec: số node scenario giảm
- ✅ Thu hết: không còn node scenario, nút tròn ghi số scenario

**M5 Dự án lớn (120 spec, 480 scenario)**

- ✅ Đếm đủ 120 spec / 480 scenario
- ✅ Scenario được thu gọn sẵn để bản đồ không quá dày
- ✅ Còn vài spec khớp, scenario của chúng tự mở ra
- ✅ Chữ đọc được (tỉ lệ ≥ 0.85)
- ✅ Không có lỗi script

## Pages: run options

The run options page, step by step (`tools/visual/options.js`).

**options**

- ✅ First open: one profile, plain command
- ✅ Typing keeps the focus and updates the command
- ✅ Environments in click order, parallel, retries
- ✅ Run all uses the profile
- ✅ Mistakes are explained and left out of the command
- ✅ Switching profile is one click
- ✅ Random order shows the seed field
- ✅ No script errors
- ✅ Preview without saved profiles names Default

---

Written by `node tools/test-report.js`. Screenshots of the pages: `docs/evidence/`, `docs/run-options/`, `docs/desktop/`, `docs/editor/`.
