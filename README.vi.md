# Gauge cho OpenIDEA

Hỗ trợ [Gauge](https://gauge.org) trong [OpenIDEA](https://openidea.sh): viết, điều hướng, chạy và debug specification ngay trong IDE.

[English](README.md)

![Một specification trong trình soạn thảo](docs/desktop-ide/05-editor.png)

## Yêu cầu

- OpenIDEA 0.1.57 trở lên (plugin API 1.20)
- Lệnh `gauge` có trong `PATH`

Dự án Gauge là thư mục có `manifest.json`. Mở thư mục đó trong IDE là plugin hoạt động.

## Tính năng

### Soạn thảo

- **Tô màu cú pháp** cho specification (`.spec`, `.md` trong thư mục specs) và concept (`.cpt`).
- **Gợi ý** step, concept, tham số, tag, file dữ liệu và khoá trong `env/*.properties`.
- **Báo lỗi** khớp với `gauge validate`: lỗi cú pháp, step chưa có hoặc trùng cài đặt, concept tham chiếu vòng, thiếu file dữ liệu.
- **Điều hướng**: tới cài đặt của step hoặc concept, tìm nơi sử dụng, dấu ở lề cho step là concept hoặc của thư viện, hover nói step được cài đặt ở đâu (tên file là liên kết mở đúng dòng mã) hoặc hiện các dòng đầu của file dữ liệu.
- **Tái cấu trúc**: đổi tên step ở mọi nơi dùng và nơi định nghĩa, tách concept từ các step đang chọn.
- **Sửa nhanh**: tạo cài đặt step (Java, Kotlin, C#, JavaScript, TypeScript, Python, Ruby, Go) — một danh sách hỏi tạo ở đâu, *Create new file* hoặc một file đang có step (file dùng gần nhất đứng trước), rồi code mở ra ngay tại method mới với phần thân được chọn sẵn — hoặc concept; đổi dòng gạch ngang (`---`) viết nhầm ở chỗ tear down (`___`) thành tear down. Gauge coi dòng đó là chú thích mà không báo gì, nên trình soạn thảo cảnh báo ngay trên dòng.
- **Định dạng** như `gauge format`, cho specification và concept: dùng chính *Reformat Code* của IDE (**Ctrl+Alt+L**, ⌘⌥L), không cần cấu hình gì; hoặc **Ctrl+Alt+Shift+F** (⌘⌥⇧F), hoặc *Gauge › Format Specification* trong menu của editor. Cả file được định dạng, kể cả khi đang chọn một đoạn. (Để làm được, plugin xin quyền biết lệnh nào của IDE vừa chạy; plugin chỉ nghe lệnh Reformat Code.)
- **Edit Table**: sửa bảng dưới dạng lưới trong một hộp thoại, không phải tự căn `|`. Bấm **Edit Table** phía trên bảng (với bảng của một step, chữ nằm trên step đầu tiên của scenario và ghi tên step: **Edit table of “…”**), hoặc nút bảng ở lề trái tại dòng đầu của bảng, hoặc **Alt+Enter** khi con trỏ ở trong bảng, hoặc chuột phải › *Gauge* › *Edit Table…*. Gõ vào ô (Tab: ô kế tiếp, Enter: ô bên dưới; ở ô cuối cả hai tạo hàng mới), dán các ô copy từ bảng tính. Mỗi hàng và mỗi cột có tay nắm (⋮) riêng với menu chèn, nhân đôi, chuyển, xoá (hoặc chuột phải vào ô); **+** thêm hàng dưới lưới hoặc cột bên phải; **Undo** (Ctrl+Z) lùi nhiều bước. **Apply** (Ctrl+Enter) ghi bảng lại, căn cột như `gauge format`; **Cancel** giữ nguyên file và hỏi lại nếu đã có thay đổi.
- **File dữ liệu của step** (`<table:users.csv>`, `<file:mail.txt>`): ngay sau step, editor ghi file chứa gì (`2 columns × 3 rows`, `14 lines`, `file not found`), và một nút ở lề trái của dòng step (**Edit Table: users.csv**, **Open mail.txt**, **Create members.csv**; với step đầu của scenario còn có chữ bấm được phía trên) mở file: file CSV mở dạng lưới trong **Edit Table** (ghi lại theo `csv_delimiter` của dự án, tự thêm dấu nháy khi Gauge cần, giữ các dòng chú thích `#` ở đầu file), file văn bản mở trong editor; file chưa có thì tạo từ chính chỗ đó hoặc **Alt+Enter** (*Create users.csv…*). Thông báo lỗi nói điều Gauge không nói: file được tìm ở đâu, hàng nào của CSV không khớp; lỗi tự mất ngay khi file đúng, không cần sửa specification. Đường dẫn được đọc như Gauge đọc: tính từ `gauge_data_dir`, đường dẫn tuyệt đối giữ nguyên.
- **Không có thao tác nào im lặng**: file CSV quá lớn cho lưới (hơn 2.000 hàng hoặc 50 cột) hoặc có ô nhiều dòng được báo bằng thông báo kèm nút mở file dạng văn bản; ✕ của hộp thoại Edit Table không làm mất nội dung đã gõ (hộp thoại mở lại và hỏi *Keep editing* hay *Discard*); Apply luôn ghi file CSV ra đĩa, nếu file đó đang có thay đổi chưa lưu ở một tab thì nói rõ.
- **Cửa sổ Gauge**: mọi specification theo thư mục, kèm kết quả lần chạy gần nhất (đạt, hỏng, *N failed*) và tổng ở dưới cây; thanh công cụ chạy tất cả, chạy song song, chạy lại scenario hỏng, validate.
- Structure view, gập mã và snippet; `table1` đến `table5` tạo bảng có sẵn 1 đến 5 dòng.

### Step trong thư viện

Step dùng chung được hỏi runner ngay khi IDE khởi động, và có sẵn khi bạn mở những file đầu tiên. Chúng không bị báo thiếu, hiện đúng tên tham số tác giả đặt, và Ctrl/Cmd+click mở mã nguồn.

| Runner | Step dùng chung được đọc từ |
| --- | --- |
| Java, Kotlin | Các jar của dự án Maven hoặc Gradle |
| JavaScript, TypeScript, Python | Mọi thư mục trong `STEP_IMPL_DIR`, kể cả `node_modules/<package>` và thư mục ngoài dự án |
| Ruby | `step_implementations`, kể cả file được link vào |
| Go | Các package mà file step import: module, `vendor/`, và module được thay bằng thư mục |
| C# | Mã nguồn của các project được `ProjectReference` |

### Chạy và debug

- Chạy hoặc debug một scenario, một specification, một thư mục hay một nhóm đang chọn từ lề, trình soạn thảo, Project view hoặc tool window **Gauge**.
- Kết quả hiện trong cây test của IDE, kèm lỗi, vị trí và output. Chạy lại scenario lỗi hoặc lặp lại lần chạy trước.
- Bảng dữ liệu của spec, hoặc của riêng một scenario (bảng nằm ngay dưới tên scenario), cho mỗi dòng một test, tên kèm giá trị của dòng.
- Tuỳ chọn chạy (`--env`, `--tags`, `--parallel`, dòng dữ liệu, số lần thử lại…) được sửa bằng form trong **Run › Edit Configurations…** và lưu cùng dự án.
- Các lệnh chạy theo tag hoặc môi trường, validate, mở báo cáo HTML và cài plugin còn thiếu.

![Một lần chạy trong cây test](docs/desktop-ide/14-run-all-real-gauge.png)

### Preview theo dữ liệu

Xem specification với giá trị của dòng dữ liệu đang chọn được điền vào các step. Chuyển qua từng dòng, mở concept, xem bảng và file ngay tại chỗ, và chạy specification với đúng một dòng.

Mở bằng **Gauge: Preview Specification** (`Ctrl+Alt+P` / `⌘⌥P`), hoặc **Open With › Gauge Preview** để xem trong một tab riêng.

Sau khi chạy, mỗi scenario ghi kết quả (**✓ Passed**, **✕ Failed** kèm điều Gauge báo, **Running…** ngay từ lúc bấm Run) và đầu trang tóm tắt lần chạy gần nhất. Khi đặt cạnh code, preview đánh dấu scenario đang có con trỏ và cuộn tới đó. Đầu trang preview chỉ còn hai dòng mỏng: tên file, nút chạy và **⚙** (cách hiện step: giá trị, tham số hay cả hai; mở concept hay không), rồi dòng dữ liệu đang chọn trên một dòng.

Dữ liệu rộng hoặc dài vẫn đọc được: giá trị dài hơn 40 ký tự được cắt trong step (bấm vào để xem trọn; tooltip cũng có); bấm vào dòng dữ liệu đang chọn để mở thành danh sách đủ mọi cột, giá trị hiện trọn; trong **▸ All rows** mỗi cột không rộng hơn một giá trị ngắn và được cắt bằng … (kéo mép tiêu đề cột để nới).

**Màu trong console khi chạy.** Log của lần chạy được tô màu để mắt tìm được đường: specification xanh lơ và scenario vàng, in đậm; dấu đầu dòng của step màu xanh dương và giá trị của nó màu xanh lá như trong editor, các step bên trong concept làm mờ; step hỏng màu đỏ, thông báo lỗi in đậm, stack trace làm mờ; ở dòng tổng kết mỗi con số một màu (passed xanh lá, failed đỏ, skipped vàng, số 0 làm mờ). Output của riêng một test có cùng các màu đó. Màu lấy theo bảng *Console Colors* của theme IDE. Những gì code của step in ra có màu (mã ANSI: 16 màu, 256 màu, RGB, màu nền) giữ nguyên màu trong log. Output của riêng một test (chọn test trong cây) là chữ không có các màu đó — IDE giao cho plugin từng dòng đã bỏ mã màu — và in lỗi một lần, màu đỏ; **Show all output** có đầy đủ.

![Preview bên cạnh code](docs/desktop-ide/08-preview-beside-code.png)

### Mind map

Toàn cảnh dự án: các specification và scenario của chúng, tìm theo tên và lọc theo tag. Chạy từ bất kỳ node nào, đổi theme, và xuất bản đồ thành PNG hoặc SVG. Dự án lớn (trên 150 specification) được hiển thị theo thư mục, và chỉ phần trong khung nhìn được vẽ.

![Mind map](docs/desktop-ide/26-mind-map.png)

### Cho AI agent

Các công cụ MCP chỉ đọc: `gauge_list_specs`, `gauge_list_steps`, `gauge_validate`.

## Cài đặt

Từ marketplace: **Settings › Plugins › Available**, tìm *Gauge*.

Từ mã nguồn:

```sh
openidea-plugin link .
```

`dist/plugin.wasm` đã được commit nên không cần build. Xem [Development](docs/DEVELOPMENT.md) nếu muốn tự build.

## Quyền

| Quyền | Dùng để |
| --- | --- |
| `project.read`, `editor.read`, `editor.write`, `events`, `storage` | Đọc specification và file step, các tính năng soạn thảo, chỉ mục step |
| `process:gauge` | Chạy, validate, định dạng, hỏi runner danh sách step |
| `project.write` *(tuỳ chọn)* | Tạo file specification và concept mới |
| `process:mvn`, `process:gradle` *(tuỳ chọn)* | Chuẩn bị classpath của dự án Java để tìm step trong dependency |

## Thiết lập

**Settings › Plugins › Gauge** có hai trang: General (Gauge home, mind map, đọc step từ thư viện, lens, định dạng; nút **Syntax Colours…**) và Run Defaults (kèm chạy song song và thử lại).

**Màu syntax** được quản lý theo theme như trang Color Scheme của IntelliJ, trong một hộp thoại riêng: chuột phải trong specification hoặc concept › **Gauge › Syntax Colours…** (hoặc Find Action). Trên cùng là scheme: **Auto** (mặc định) theo theme của IDE (dùng và hiển thị bộ màu Light hoặc Dark tương ứng); Light hoặc Dark cố định một bộ, bất kể theme của IDE; bên trái là các thành phần của file (heading, dấu step, tham số, tag, bảng, comment); bên phải là màu của thành phần đang chọn; bên dưới là preview, bấm vào chữ để chọn thành phần. Mặc định mọi thành phần **kế thừa màu của bảng màu editor của IDE**; bỏ chọn **Use the IDE's colour** để đặt màu chữ riêng (`#rrggbb`) cho scheme đó. Lựa chọn được lưu ngay, Reset đưa về màu của IDE. Với Auto, màu tự theo theme của IDE, kể cả trong file đang mở: chuyển IDE sang tối thì bộ màu Dark được dùng. Giới hạn của IDE: file đang mở nhận màu mới đặt từ lần sửa kế tiếp; thành phần chỉ có màu riêng ở một scheme thì ở scheme kia được vẽ theo bảng màu mặc định cùng loại của IDE; màu kế thừa trong preview vẽ theo bảng màu sáng/tối mặc định của IDE.

- **Gauge home (GAUGE_HOME)**: thư mục Gauge để plugin và cấu hình của nó, được đưa cho mọi lệnh `gauge` plugin khởi động (run, debug, validate, format, terminal, runner được hỏi step). Để trống: mặc định của Gauge. Không có tác dụng khi IDE được khởi động sẵn với `GAUGE_HOME` (IDE không cho biến thứ hai): giá trị của IDE được dùng. Run configuration đã sửa trong Run › Edit Configurations… giữ môi trường riêng: thêm `GAUGE_HOME` ở đó.
- **Enable mind map**: mặc định tắt. (Tool window của map có nút mở thẳng trang này.) Bật lên để dùng Gauge Mind Map: map được vẽ ngay, không cần khởi động lại, và tool window Gauge có nút Mind Map. Khi tắt, plugin không dựng map; tool window của nó chỉ chỗ bật. (IDE vẫn giữ nút tool window ở thanh bên: plugin không gỡ được.)

## Kiểm thử

[![Tests](https://github.com/sj96/gauge-open-idea-plugin/actions/workflows/test.yml/badge.svg)](https://github.com/sj96/gauge-open-idea-plugin/actions/workflows/test.yml)

Mỗi thay đổi được merge vào nhánh chính sẽ chạy unit test, build component, kiểm tra gói bằng công cụ của IDE và các bộ test trang web trên GitHub Actions. Bộ tích hợp và bộ desktop cần OpenIDEA build từ mã nguồn và Gauge thật cùng các runner, nên được chạy trước mỗi lần phát hành.

<!-- tests:start -->
Lần chạy đầy đủ gần nhất: plugin 0.9.4, 2027-01-02 — **đạt 845/845 kiểm tra**.

| Bộ test | Số kiểm tra | Kết quả |
| --- | --- | --- |
| Unit tests | 192 | ✅ đạt |
| Integration tests | 40 | ✅ đạt |
| Desktop: the plugin in OpenIDEA's window | 367 | ✅ đạt |
| Pages: preview and mind map | 233 | ✅ đạt |
| Pages: run configuration form | 13 | ✅ đạt |
<!-- tests:end -->

Chi tiết từng kiểm tra, kèm ảnh chụp trong IDE: [báo cáo kiểm thử](docs/TEST-REPORT.md).

## Giới hạn đã biết

- Step trong file spec không được index khi mở project. Find usages hỏi bộ tìm kiếm của IDE (tối đa 10.000 dòng); concept không còn số lần dùng và không còn gợi ý "chưa được dùng".
- Trong lúc plugin đọc một dự án rất lớn (hàng chục nghìn spec, vài giây sau khi mở), file được mở đúng lúc đó — kể cả ở cửa sổ khác — có thể không có màu: IDE chỉ chờ màu của plugin 50 ms, một lần. Gõ một ký tự hoặc mở lại tab là có màu.
- Cây test được dựng từ log console của Gauge, vốn không có thời gian của từng scenario.
- Chỉ các run configuration *Gauge: …* do plugin cung cấp mới đổ kết quả vào cây test; cấu hình tự thêm vẫn chạy nhưng chỉ có output ở console.
- Run configuration chỉ được nạp khi `manifest.json` nằm ở gốc dự án IDE. Dự án Gauge trong thư mục con có đủ tính năng soạn thảo, nhưng muốn chạy từ IDE thì phải mở riêng thư mục đó.
- Step trong thư viện: file ngoài dự án IDE không mở được; module Go trong module cache và step trong gói NuGet không được đọc; mã nguồn Java cần có sources jar. Phần C# chưa được kiểm với runner thật.
- Preview dành cho file `.spec` và hiện 500 dòng đầu của bảng.
- Dự án lớn (đã thử tới 100.000 specification): cửa sổ Gauge hiện dự án như vậy theo từng thư mục (spec của một thư mục được gửi khi mở thư mục đó, tối đa 5.000 spec mỗi thư mục), mind map vẽ 3.000 specification đầu, dự án được tự đọc tối đa 5 phút (phần còn lại đọc khi mở file hay thư mục, hoặc khi bấm Refresh), danh mục được cache trong thư mục riêng của plugin cho lần khởi động sau, và runner của dự án trên 10.000 file không được hỏi về step (daemon của Gauge nạp mọi specification); step trong các dependency Maven hay Gradle của dự án đó vẫn được đọc từ jar, và khi không chạy được công cụ build thì plugin báo một lần kèm lỗi của công cụ và cách xử lý. Dependency là một module Maven khác của cùng dự án được đọc thẳng từ mã nguồn trong dự án của IDE (không cần build), và dependency kiểu `test-jar` được đọc như jar. Dependency ở mọi scope đều được đọc (`provided`, `runtime`, `system`, optional, trong profile; cả `compileOnly` của Gradle). Khi một file build bất kỳ trong dự án của IDE thay đổi (`pom.xml`, `*.gradle`, `*.gradle.kts`, `gradle.properties`, version catalog; lưu trong IDE hay đổi trên đĩa), hoặc khi IDE reload build Maven/Gradle, dependency được chép và đọc lại, và step của các file đang làm việc được kiểm tra lại mà không cần gõ gì: step của dependency vừa thêm tự hết bị gạch dưới. Với mỗi specification plugin giữ tiêu đề, tag, số scenario và các step nó dùng; scenario được đọc từ file khi cần hiển thị, và chỉ giữ cho 3.000 specification đầu cùng các file đang mở. IDE cho plugin 256 MiB: một triệu scenario trong 100.000 specification chiếm khoảng 110 MiB; gần ngưỡng đó việc đọc dừng lại và cửa sổ Gauge ghi rõ. Index *plugin navigation* của chính IDE dừng ở 20.000 file và báo bằng một thông báo; việc tới định nghĩa, tìm nơi dùng và báo lỗi của plugin không phụ thuộc vào nó.
- Backspace trên dòng mới bị thụt lề (sau khi Enter ở cuối một dòng bảng thụt lề) nối dòng đó vào dòng bảng phía trên thay vì xoá phần thụt lề. Phím của trình soạn thảo là của IDE: với ngôn ngữ không có mode riêng, IDE coi thụt lề của dòng trên là đúng, và plugin chỉ tắt được quy tắc này nếu bỏ màu cú pháp của mình. Hãy bấm Shift+Tab, hoặc đặt **Settings › Editor › General › Smart Keys › Unindent on Backspace** thành **To nearest indent position**.

## Tài liệu

- [Phát triển, kiểm thử và phát hành](docs/DEVELOPMENT.md) (tiếng Anh)
- [Báo cáo kiểm thử](docs/TEST-REPORT.md) và [ảnh chụp trong IDE](docs/desktop-ide/README.md)
- [Ghi chú thiết kế](docs/ux/README.md)

## Giấy phép

Apache-2.0. Logo Gauge là nhãn hiệu của chủ sở hữu; xem [`NOTICE`](NOTICE).
