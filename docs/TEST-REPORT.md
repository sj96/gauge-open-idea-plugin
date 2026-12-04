# Test report

**✅ All passed** — 273/273 checks in 5 suites.

Plugin 0.4.2 · commit `130c7a7` + 15 uncommitted file(s) · 2026-12-04 03:42 UTC

| Suite | Passed | Failed | Time | What it is |
|---|---|---|---|---|
| ✅ [Unit tests](#unit-tests) | 97 | 0 | 0s | The plugin's logic against the SDK's mock host (`cargo test`). |
| ✅ [Integration tests](#integration-tests) | 28 | 0 | 137s | The packaged plugin installed in OpenIDEA's real backend (`integration/`). `gauge` is a stand-in script. |
| ✅ [Desktop: the plugin in OpenIDEA's window](#desktop-the-plugin-in-openideas-window) | 39 | 0 | 33s | The real OpenIDEA application with the package installed in it, used step by step, a picture at each step (`integration/desktop/run.js`). `gauge` is a stand-in script. |
| ✅ [Pages: preview and mind map](#pages-preview-and-mind-map) | 100 | 0 | 7s | The real pages in a browser, answered by the plugin's code (`tools/visual/run.js`). |
| ✅ [Pages: run options](#pages-run-options) | 9 | 0 | 8s | The run options page, step by step (`tools/visual/options.js`). |

## Since the last report

Compared with commit `25a1675` (plugin 0.4.1). Source changed: 12 files changed, 427 insertions(+), 19 deletions(-).

**➕ New tests (39)**

- Desktop: the plugin in OpenIDEA's window — The IDE asks before installing: “Install Gauge <version>?”
- Desktop: the plugin in OpenIDEA's window — It lists running `gauge` as a permission
- Desktop: the plugin in OpenIDEA's window — It lists reading the project, the editor, events and storage
- Desktop: the plugin in OpenIDEA's window — The IDE reports “Installed Gauge <version>”
- Desktop: the plugin in OpenIDEA's window — No error is reported
- Desktop: the plugin in OpenIDEA's window — The plugin's tool windows appear: Gauge, Gauge Mind Map, Gauge Run Options
- Desktop: the plugin in OpenIDEA's window — Gauge is listed with its version and the state Running
- Desktop: the plugin in OpenIDEA's window — Its id is sj96.gauge
- Desktop: the plugin in OpenIDEA's window — The plugin explains: reopen the project, then run again
- Desktop: the plugin in OpenIDEA's window — The IDE's internal error is not what the user reads
- Desktop: the plugin in OpenIDEA's window — The file opens in the code editor (code is the default mode)
- Desktop: the plugin in OpenIDEA's window — The text has at least 5 different colours
- Desktop: the plugin in OpenIDEA's window — The gutter has ▶ for the specification and for the scenarios in view
- Desktop: the plugin in OpenIDEA's window — Steps carry an implementation marker in the gutter
- Desktop: the plugin in OpenIDEA's window — Run and Debug are offered above headings
- Desktop: the plugin in OpenIDEA's window — A tooltip names the implementation and its file
- Desktop: the plugin in OpenIDEA's window — The preview opens beside the code, on the same file
- Desktop: the plugin in OpenIDEA's window — It shows the 3 scenarios of the file
- Desktop: the plugin in OpenIDEA's window — Parameters are replaced by the values of a data row
- Desktop: the plugin in OpenIDEA's window — The preview moves to row 2
- Desktop: the plugin in OpenIDEA's window — The steps now read with the values of row 2
- Desktop: the plugin in OpenIDEA's window — The preview fills a tab of its own, with a Code / Preview switch
- Desktop: the plugin in OpenIDEA's window — It shows the 3 scenarios
- Desktop: the plugin in OpenIDEA's window — The code editor is shown again, on the same file
- Desktop: the plugin in OpenIDEA's window — It lists the 6 specifications of the project by their headings
- Desktop: the plugin in OpenIDEA's window — It counts them: 6 specifications, 15 scenarios
- Desktop: the plugin in OpenIDEA's window — The IDE starts `gauge run … specs/orders/checkout.spec:9`
- Desktop: the plugin in OpenIDEA's window — The run asks for machine-readable output
- Desktop: the plugin in OpenIDEA's window — The IDE's Run tool window opens a tab “Gauge: Specifications”
- Desktop: the plugin in OpenIDEA's window — Its test tree reads the results the run reported: 2 passed, 1 failing
- Desktop: the plugin in OpenIDEA's window — The failing scenario “Gửi email xác nhận” is listed under its specification
- Desktop: the plugin in OpenIDEA's window — The page shows the profile in use and the command line
- Desktop: the plugin in OpenIDEA's window — The command line gains `--parallel`
- Desktop: the plugin in OpenIDEA's window — The tool window's button in the side bar shows its icon
- Desktop: the plugin in OpenIDEA's window — The environments of the project are offered (ci, default, staging)
- Desktop: the plugin in OpenIDEA's window — `gauge run` now carries `--parallel`
- Desktop: the plugin in OpenIDEA's window — The map draws the 6 specifications
- Desktop: the plugin in OpenIDEA's window — It counts the scenarios shown (15 of 15)
- Desktop: the plugin in OpenIDEA's window — The existing step “Kiểm tra hạng <tier> của khách <name>” is offered

## Unit tests

The plugin's logic against the SDK's mock host (`cargo test`).

| Module | Passed | Failed |
|---|---|---|
| editor › actions | 2 | 0 |
| editor › completion | 4 | 0 |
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

- ✅ Format lays a specification out like gauge format
- ✅ Code is coloured with kinds the default schemes colour
- ✅ Files open in the plugins languages
- ✅ Completion offers steps concepts and columns
- ✅ Structure and folds
- ✅ Problems are reported like gauge validate
- ✅ Run buttons lenses and quick fixes
- ✅ Hover definition markers and links
- ✅ Completion reaches the editor through the ides own request

**3 Tool windows and pages**

- ✅ The mind map page gets every specification
- ✅ Commands reveal the tool windows
- ✅ The gauge tree lists specifications and scenarios
- ✅ Run options are kept by the ide across a restart of the plugin
- ✅ The preview tool window is idle without a specification
- ✅ The preview page gets the specification with its data

**4 Running**

- ✅ A project that is not trusted runs nothing
- ✅ Run anything suggests and runs gauge lines
- ✅ The active profile is part of every run the ide starts
- ✅ The gutter button runs the scenario under it
- ✅ The ide lists the run configurations of the project
- ✅ The output of a run becomes the test tree

**5 Over time**

- ✅ The preview tool window follows the focused editor
- ✅ Ai agents read the project over mcp
- ✅ A saved specification updates the tree and the pages
- ✅ The plugin stays within the ides limits

## Desktop: the plugin in OpenIDEA's window

The real OpenIDEA application with the package installed in it, used step by step, a picture at each step (`integration/desktop/run.js`). `gauge` is a stand-in script.

**D1 Install the plugin from disk**

- ✅ The IDE asks before installing: “Install Gauge <version>?”
- ✅ It lists running `gauge` as a permission
- ✅ It lists reading the project, the editor, events and storage
- ✅ The IDE reports “Installed Gauge <version>”
- ✅ No error is reported
- ✅ The plugin's tool windows appear: Gauge, Gauge Mind Map, Gauge Run Options
- ✅ Gauge is listed with its version and the state Running
- ✅ Its id is sj96.gauge

Open the project, run **Install Plugin from Disk…** on the package folder (the folder dialog of the operating system is skipped: the action is given the folder).

![D1 Install the plugin from disk](desktop-ide/01-install-consent.png)

Allow the optional permission and press **Install**.

![D1 Install the plugin from disk](desktop-ide/02-installed.png)

Open **Settings › Plugins › Installed**.

![D1 Install the plugin from disk](desktop-ide/03-settings-plugins.png)

**D2 Run right after installing**

- ✅ The plugin explains: reopen the project, then run again
- ✅ The IDE's internal error is not what the user reads

Open the **Gauge** tool window and press ▶ **Run all** without reopening the project.

![D2 Run right after installing](desktop-ide/04-run-before-reopen.png)

**D3 A specification in the editor**

- ✅ The file opens in the code editor (code is the default mode)
- ✅ The text has at least 5 different colours
- ✅ The gutter has ▶ for the specification and for the scenarios in view
- ✅ Steps carry an implementation marker in the gutter
- ✅ Run and Debug are offered above headings
- ✅ A tooltip names the implementation and its file

Open `specs/orders/checkout.spec` from the Project tree.

![D3 A specification in the editor](desktop-ide/05-editor.png)

Rest the pointer on the step `* Kiểm tra hạng <tier> của khách <name>`.

![D3 A specification in the editor](desktop-ide/06-hover.png)

**D4 Preview mode**

- ✅ The preview opens beside the code, on the same file
- ✅ It shows the 3 scenarios of the file
- ✅ Parameters are replaced by the values of a data row
- ✅ The preview moves to row 2
- ✅ The steps now read with the values of row 2
- ✅ The preview fills a tab of its own, with a Code / Preview switch
- ✅ It shows the 3 scenarios
- ✅ The code editor is shown again, on the same file

Press **Gauge: Preview Specification** at the top right of the editor.

![D4 Preview mode](desktop-ide/07-preview-beside-code.png)

Press **›** (next row) in the row bar.

![D4 Preview mode](desktop-ide/08-preview-next-row.png)

Right-click the editor tab and choose **Open With › Gauge Preview**.

![D4 Preview mode](desktop-ide/09-preview-own-tab.png)

Press **Code** in the preview's top bar.

![D4 Preview mode](desktop-ide/10-back-to-code.png)

**D5 The Gauge tool window**

- ✅ It lists the 6 specifications of the project by their headings
- ✅ It counts them: 6 specifications, 15 scenarios

Open the **Gauge** tool window.

![D5 The Gauge tool window](desktop-ide/11-gauge-tree.png)

**D6 Run a scenario**

- ✅ The IDE starts `gauge run … specs/orders/checkout.spec:9`
- ✅ The run asks for machine-readable output
- ✅ The IDE's Run tool window opens a tab “Gauge: Specifications”
- ✅ Its test tree reads the results the run reported: 2 passed, 1 failing
- ✅ The failing scenario “Gửi email xác nhận” is listed under its specification

Press ▶ in the gutter at the scenario “Áp dụng ưu đãi theo hạng thành viên”. (The stand-in `gauge` answers every run with the same recorded events: three scenarios of this specification, one failing.)

![D6 Run a scenario](desktop-ide/12-run-scenario.png)

**D7 Run options**

- ✅ The page shows the profile in use and the command line
- ✅ The command line gains `--parallel`
- ✅ The tool window's button in the side bar shows its icon
- ✅ The environments of the project are offered (ci, default, staging)
- ✅ `gauge run` now carries `--parallel`

Open **Gauge Run Options** and tick **Run in parallel**.

![D7 Run options](desktop-ide/13-run-options.png)

Run the same scenario again from the gutter.

![D7 Run options](desktop-ide/14-run-with-options.png)

**D8 The mind map**

- ✅ The map draws the 6 specifications
- ✅ It counts the scenarios shown (15 of 15)

Open the **Gauge Mind Map** tool window.

![D8 The mind map](desktop-ide/15-mind-map.png)

**D9 Completion while writing a step**

- ✅ The existing step “Kiểm tra hạng <tier> của khách <name>” is offered

Put the caret after a step, start a new line with `* Ki` and press Ctrl+Space.

![D9 Completion while writing a step](desktop-ide/16-completion.png)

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

Written by `node tools/test-report.js`. Pictures of OpenIDEA's window: `docs/desktop-ide/`. Pictures of the pages in a browser: `docs/evidence/`, `docs/run-options/`, `docs/desktop/`, `docs/editor/`.
