# Test report

**✅ All passed** — 313/313 checks in 5 suites.

Plugin 0.5.0 · commit `40ebdb8` + 127 uncommitted file(s) · 2026-12-04 04:34 UTC

| Suite | Passed | Failed | Time | What it is |
|---|---|---|---|---|
| ✅ [Unit tests](#unit-tests) | 103 | 0 | 0s | The plugin's logic against the SDK's mock host (`cargo test`). |
| ✅ [Integration tests](#integration-tests) | 29 | 0 | 149s | The packaged plugin installed in OpenIDEA's real backend (`integration/`). `tests/gauge.rs` runs real Gauge and judges the test tree against Gauge's json-report and html-report; in the other files `gauge` is a stand-in script. |
| ✅ [Desktop: the plugin in OpenIDEA's window](#desktop-the-plugin-in-openideas-window) | 60 | 0 | 64s | The real OpenIDEA application with the package installed in it, used step by step, a picture at each step (`integration/desktop/run.js`). Gauge is real: runs are checked against its json-report and html-report. |
| ✅ [Pages: preview and mind map](#pages-preview-and-mind-map) | 109 | 0 | 7s | The real pages in a browser, answered by the plugin's code (`tools/visual/run.js`). |
| ✅ [Pages: run configuration form](#pages-run-configuration-form) | 12 | 0 | 9s | The form of a Gauge run configuration (Edit Configurations), step by step in a browser (`tools/visual/options.js`). |

## Since the last report

Compared with commit `40ebdb8` (plugin 0.5.0). Source changed: 36 files changed, 1259 insertions(+), 954 deletions(-).

**✅ Failed before, pass now (3)**

- Desktop: the plugin in OpenIDEA's window — The IDE saved the configuration with the new arguments (.openidea/run.toml)
- Desktop: the plugin in OpenIDEA's window — Gauge ran only the scenarios tagged smoke (json-report: 5 runs, all passed)
- Desktop: the plugin in OpenIDEA's window — The test tree shows the same: 5 passed, none failing

**➕ New tests (1)**

- Desktop: the plugin in OpenIDEA's window — Typing the tag puts `--tags smoke` on the command line

**➖ Tests removed (1)**

- Desktop: the plugin in OpenIDEA's window — Clicking the tag puts `--tags smoke` on the command line

## Unit tests

The plugin's logic against the SDK's mock host (`cargo test`).

| Module | Passed | Failed |
|---|---|---|
| console | 5 | 0 |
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
| plugin | 12 | 0 |
| preview | 4 | 0 |
| project | 8 | 0 |
| run | 1 | 0 |

## Integration tests

The packaged plugin installed in OpenIDEA's real backend (`integration/`). `tests/gauge.rs` runs real Gauge and judges the test tree against Gauge's json-report and html-report; in the other files `gauge` is a stand-in script.

**1 Package**

- ✅ The ide installs the package and lists it without warnings
- ✅ The installed package holds every file the manifest points to
- ✅ Every contribution of the manifest is registered

**2 Editor**

- ✅ Files open in the plugins languages
- ✅ Format lays a specification out like gauge format
- ✅ Code is coloured with kinds the default schemes colour
- ✅ Completion offers steps concepts and columns
- ✅ Structure and folds
- ✅ Run buttons lenses and quick fixes
- ✅ Problems are reported like gauge validate
- ✅ Hover definition markers and links
- ✅ Completion reaches the editor through the ides own request

**3 Tool windows and pages**

- ✅ The preview page gets the specification with its data
- ✅ Commands reveal the tool windows
- ✅ The gauge tree lists specifications and scenarios
- ✅ The mind map page gets every specification
- ✅ The preview tool window is idle without a specification

**4 Running**

- ✅ Run anything suggests and runs gauge lines
- ✅ A project that is not trusted runs nothing
- ✅ The form of a run configuration turns arguments into fields and back
- ✅ The gutter button runs the scenario under it
- ✅ The ide lists the run configurations of the project

**5 Over time**

- ✅ Ai agents read the project over mcp
- ✅ A saved specification updates the tree and the pages
- ✅ The preview tool window follows the focused editor
- ✅ The plugin stays within the ides limits

**gauge**

- ✅ A row chosen in the preview is the only row gauge runs
- ✅ The test tree of a real run agrees with gauges reports
- ✅ One scenario run from the gutter is the only one gauge runs

## Desktop: the plugin in OpenIDEA's window

The real OpenIDEA application with the package installed in it, used step by step, a picture at each step (`integration/desktop/run.js`). Gauge is real: runs are checked against its json-report and html-report.

**D1 Install the plugin from disk**

- ✅ The IDE asks before installing: “Install Gauge <version>?”
- ✅ It lists running `gauge` as a permission
- ✅ It lists reading the project, the editor, events and storage
- ✅ The IDE reports “Installed Gauge <version>”
- ✅ No error is reported
- ✅ The plugin's tool windows appear: Gauge, Gauge Mind Map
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
- ✅ The text has at least 4 different colours (headings, tags and keywords, parameters, values)
- ✅ The gutter has ▶ for the specification and for its 2 scenarios
- ✅ Steps carry an implementation marker in the gutter
- ✅ Run and Debug are offered above headings
- ✅ `.spec` files carry the plugin's file icon (the Gauge mark) in the Project tree
- ✅ A tooltip names the implementation and its file

Open `specs/orders/checkout.spec` from the Project tree.

![D3 A specification in the editor](desktop-ide/05-editor.png)

Rest the pointer on the step `* Apply the <tier> discount`.

![D3 A specification in the editor](desktop-ide/06-hover.png)

**D4 Preview mode**

- ✅ The preview opens beside the code, on the same file
- ✅ It shows the 2 scenarios of the file
- ✅ Parameters are replaced by the values of row 1 of customers.csv (An, gold, 1200)
- ✅ The preview moves to row 2
- ✅ The steps now read with the values of row 2 (Binh, silver, 480)
- ✅ The preview fills a tab of its own, with a Code / Preview switch
- ✅ It shows the 2 scenarios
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

- ✅ Specifications are grouped by folder: specs › account, admin, orders
- ✅ Each specification shows its heading with its file name beside it
- ✅ The two “Login” specifications are two rows, one under account and one under admin
- ✅ Specification rows carry the Gauge file icon
- ✅ The tool window's button in the side bar shows the Gauge mark
- ✅ It counts them: 4 specifications, 7 scenarios

Open the **Gauge** tool window.

![D5 The Gauge tool window](desktop-ide/11-gauge-tree.png)

**D6 Run with real Gauge**

- ✅ The IDE's Run tool window opens a tab “Gauge: Specifications”
- ✅ Gauge's json-report of this run exists: 11 scenario runs, 10 passed, 1 failed
- ✅ The test tree shows the same totals as the json-report
- ✅ Both “Login” specifications are in the tree, each named with its file
- ✅ Every specification of the json-report is a suite of the tree
- ✅ Its output is the log Gauge printed, readable: the failed step and the error message
- ✅ No JSON events in the console
- ✅ The json-report names the same scenario as the failed one
- ✅ The html-report was generated by the run
- ✅ The html-report lists the specifications the tree shows: Checkout, Refund, Login
- ✅ Its totals are the tree's: 11 scenarios, 10 passed, 1 failed
- ✅ Gauge ran exactly that scenario (json-report: 1 scenario, passed)
- ✅ The test tree shows it passed, and nothing else

Press ▶ **Run All** in the Gauge tool window: `gauge run` executes the 4 specifications with the Java runner. Then **Show Passed** in the IDE's test tree.

![D6 Run with real Gauge](desktop-ide/12-run-all-real-gauge.png)

Select the failing test “Refund more than was paid” in the test tree.

![D6 Run with real Gauge](desktop-ide/13-failed-test-log.png)

Open Gauge's own html-report of that run (`reports/html-report/index.html`) in a browser. (This picture is the report in Chromium, not the IDE's window.)

![D6 Run with real Gauge](desktop-ide/14-html-report.png)

Open `refund.spec` and press ▶ in the gutter at the scenario “Full refund”.

![D6 Run with real Gauge](desktop-ide/15-run-scenario.png)

**D7 Run options in Edit Configurations**

- ✅ The IDE's Run/Debug Configurations dialog lists Gauge's configurations
- ✅ The plugin's form is inside it, showing the command the configuration executes
- ✅ The environments and tags of the project are offered
- ✅ Typing the tag puts `--tags smoke` on the command line
- ✅ The IDE saved the configuration with the new arguments (.openidea/run.toml)
- ✅ Gauge ran only the scenarios tagged smoke (json-report: 5 runs, all passed)
- ✅ The test tree shows the same: 5 passed, none failing

Run **Edit Configurations…** and select “Gauge: Specifications”; in the Gauge form type `smoke` in **Tags**.

![D7 Run options in Edit Configurations](desktop-ide/16-edit-configurations-form.png)

Press **OK**, then ▶ **Run All** in the Gauge tool window again.

![D7 Run options in Edit Configurations](desktop-ide/17-run-with-edited-configuration.png)

**D8 The mind map, and its export as an image**

- ✅ The map draws the 4 specifications
- ✅ It counts the scenarios shown (7 of 7)
- ✅ The tool window's button in the side bar shows its icon
- ✅ Two kinds of image are offered: PNG and SVG
- ✅ The IDE's save dialog wrote the file
- ✅ It is a PNG image
- ✅ It holds the whole map at twice the screen's density (wider than the tool window)
- ✅ The map says where the image was saved

Open the **Gauge Mind Map** tool window.

![D8 The mind map, and its export as an image](desktop-ide/18-mind-map.png)

Press **Export ▾** on the map's toolbar.

![D8 The mind map, and its export as an image](desktop-ide/19-mind-map-export-menu.png)

Choose **PNG image**; in the save dialog of the operating system keep the proposed name and confirm (xdotool types the folder).

![D8 The mind map, and its export as an image](desktop-ide/20-mind-map-exported.png)

The exported file itself (`shop-mindmap.png`), as saved by the IDE.

![D8 The mind map, and its export as an image](desktop-ide/21-mind-map-image.png)

**D9 Completion while writing a step**

- ✅ The steps and concepts of the project that start with P are offered: “Put goods worth…”, “Pay the cart”, “Pay an order of…”

Put the caret after a step of `refund.spec`, start a new line with `* P` and press Ctrl+Space.

![D9 Completion while writing a step](desktop-ide/22-completion.png)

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

**M6 Xuất mindmap ra ảnh**

- ✅ Có hai lựa chọn: PNG image, SVG image
- ✅ File đề xuất tên theo dự án: `project-mindmap.png`
- ✅ Là ảnh PNG thật
- ✅ Ảnh chứa toàn bộ bản đồ (lớn hơn khung nhìn 330px), nét gấp đôi màn hình
- ✅ Trang báo đã lưu ở đâu
- ✅ File SVG độc lập: không còn class/CSS của trang, có nền
- ✅ Đủ mọi node đang hiển thị, có tên spec
- ✅ Không kèm nút điều khiển (▶ chạy, nút thu gọn)
- ✅ Không có lỗi script

**M5 Dự án lớn (120 spec, 480 scenario)**

- ✅ Đếm đủ 120 spec / 480 scenario
- ✅ Scenario được thu gọn sẵn để bản đồ không quá dày
- ✅ Còn vài spec khớp, scenario của chúng tự mở ra
- ✅ Chữ đọc được (tỉ lệ ≥ 0.85)
- ✅ Không có lỗi script

## Pages: run configuration form

The form of a Gauge run configuration (Edit Configurations), step by step in a browser (`tools/visual/options.js`).

**options**

- ✅ Opens on the configuration's arguments
- ✅ Typing keeps the focus and updates the command
- ✅ The IDE's configuration gets the arguments
- ✅ Environments in click order, parallel, retries
- ✅ …and the configuration has them
- ✅ Mistakes are explained and left out of the command
- ✅ The IDE is told what is wrong
- ✅ Fixed: nothing blocks the dialog
- ✅ Random order shows the seed field; other arguments are kept as typed
- ✅ Another configuration: its arguments become the fields
- ✅ Rerun failed has nothing to choose, and says why
- ✅ No script errors

---

Written by `node tools/test-report.js`. Pictures of OpenIDEA's window: `docs/desktop-ide/`. Pictures of the pages in a browser: `docs/evidence/`, `docs/run-options/`, `docs/desktop/`, `docs/editor/`.
