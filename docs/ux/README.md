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

## 3. Hai chế độ của file spec: code và preview

**Kịch bản.** Người viết spec mở file để *sửa* — đó là việc chính, nên mở file phải vào code.
Preview là thứ họ bật khi cần kiểm tra dữ liệu, rồi tắt hoặc để bên cạnh trong lúc gõ tiếp.

| Người dùng làm gì | Kỳ vọng | Sản phẩm |
| --- | --- | --- |
| Bấm một file `.spec` | Vào code ngay, không có khung nào chen vào | Custom editor khai báo `priority = "option"`: file mở bằng text editor |
| Đang sửa, muốn xem dữ liệu thật | Một thao tác, không rời file | Nút trên thanh tab editor / `Ctrl+Alt+P` / chuột phải › Gauge → tool window **Gauge Preview** bên phải |
| Chuyển sang spec khác | Preview đổi theo, không phải bật lại | Preview theo editor đang focus (`EditorFocused`) |
| Chuyển sang file Java để sửa step | Preview vẫn giữ spec đang xem | File không phải spec → trang giữ nguyên nội dung |
| Gõ trong code | Preview cập nhật | `DocumentChanged` → tải lại sau 300 ms |
| Muốn về code đúng chỗ | Bấm vào thứ đang nhìn | Tên file, số dòng, tên scenario đều mở code tại dòng đó |
| Muốn đọc preview toàn màn hình | Có cách mở rộng, có đường về | **Open With › Gauge Preview** thành tab riêng, công tắc **Code \| Preview** |

**Bản trước sai ở đâu.** Preview tự mở chia đôi với mọi file `.spec` — chiếm nửa editor của
người chỉ muốn sửa file, và mặc định đó không đổi được.

**Đánh giá lại ở góc nhìn người dùng** (bằng chứng: C1–C4 trong `docs/evidence`):

- Đạt: mặc định code; một thao tác sang preview; preview theo file; có đường về code.
- **Chưa đạt như kỳ vọng "một công tắc ngay trong tab":** OpenIDEA 1.20 chỉ có công tắc
  *Editor Only / Editor and Preview / Preview Only* cho custom editor `priority = "default"`,
  và nó luôn khởi đầu ở chế độ chia đôi — trái với "mặc định là code". Plugin cũng không có
  API để ẩn tool window hay tự mở tab preview, nên: tắt preview = ẩn tool window bằng nút
  của IDE; tab preview riêng = Open With (2 lần bấm).
- Ở bề rộng 440px, phần tóm tắt dòng trên thanh điều hướng bị rút gọn; dòng đang chọn vẫn
  được tô trong bảng ngay bên dưới.
- Phần do IDE thực thi (file mở bằng code, nút trên thanh tab, Open With, phím tắt) mới được
  kiểm ở mức khai báo `plugin.toml` đối chiếu mã nguồn OpenIDEA v0.1.57, chưa thấy tận mắt
  trong IDE.

## 4. Dòng dữ liệu: đánh giá lại từ ảnh chụp

Phần chọn và đọc dòng dữ liệu được chụp lại ở từng trạng thái, đánh giá và sửa từng lỗi:
xem [`row-data/README.md`](row-data/README.md).

## 5. Đánh giá lại sau khi sửa

100/100 điều kiểm tra trong [`docs/evidence`](../evidence/README.md) đạt, và từng ảnh đã được
xem lại bằng mắt. Những kỳ vọng **chưa** đáp ứng:

- **P2**: đặt con trỏ vào một dòng của bảng trong trình soạn thảo chưa làm preview nhảy theo
  dòng đó (trang preview không nhận được sự kiện di chuyển con trỏ).
- **P3**: bảng chỉ nhận 500 dòng đầu của CSV; dòng sau đó không chọn được.
- **M5**: với 120 spec trong khung thấp, người dùng chỉ thấy khoảng 14 spec quanh dự án và
  một chùm đường nối dày; tổng quan thật sự cần **Vừa khung** (chữ nhỏ) hoặc phóng to tool
  window. Tìm kiếm và lọc tag là cách dùng chính ở quy mô này.
- **M1**: tên node gốc là tên thư mục dự án, chưa có số liệu tổng (đã có ở thanh trên).
- Chưa có bằng chứng trong OpenIDEA thật — xem phạm vi ở đầu `docs/evidence/README.md`.

## 6. Bản 0.6: bảy điều người dùng gặp khi dùng thật

Mỗi mục đi từ điều người dùng gặp → họ đang làm gì lúc đó → sửa gì → kiểm ở đâu.

| Người dùng gặp | Họ đang làm gì | Sửa | Bằng chứng |
| --- | --- | --- | --- |
| Trong preview, bảng dữ liệu và "dòng đang chọn" hiện cùng lúc: cùng một giá trị xuất hiện ở hai nơi, không rõ đâu là thứ đang điền vào step. | Đọc step với một dòng dữ liệu; thỉnh thoảng đổi sang dòng khác. Phần lớn thời gian chỉ cần biết *dòng này có gì*; chỉ lúc chọn dòng mới cần cả bảng. | Một bảng hiện **một kiểu tại một thời điểm**: mặc định là dòng đang chọn; **▸ All rows** thay nó bằng bảng (để chọn / lọc); **▾ Chosen row only** quay lại. Bảng của specification nằm hẳn trên thanh dòng, không còn một khung "Data table" thứ hai trong nội dung. | `docs/evidence` P1, P2, P10, P11; `docs/desktop-ide` D4 |
| Mind map toả hai bên: phải đọc sang phải rồi vòng sang trái, thứ tự spec không rõ. | Lướt danh sách spec theo thứ tự file, rồi nhìn sang scenario của spec đang quan tâm. | Một chiều trái → phải: dự án, spec xếp dọc theo thứ tự file, scenario bên phải spec. Bản đồ quá rộng bắt đầu từ mép trái (dự án). | M1; D9 |
| Màu mind map chỉ theo IDE; dán vào tài liệu nền sáng / slide nền tối không hợp, khó phân biệt nhánh. | Xuất ảnh cho tài liệu, hoặc nhìn nhanh spec nào thuộc nhánh nào. | **Theme ▾**: IDE, mỗi spec một màu, Paper, Night, Outline. Được nhớ; ảnh xuất theo theme. | M7; D9 |
| Muốn chạy vài file / một thư mục thì phải tìm lệnh riêng của plugin. | Đang ở Project view, đã chọn sẵn các file như với mọi thao tác khác của IDE. | **Run / Debug Gauge Specifications** ngay trong menu chuột phải của Project view và tab editor, chạy cả vùng chọn thành một lần chạy của IDE. | test tích hợp `the_selection_of_the_project_view_runs_as_one_run_of_the_ide`; D7 |
| Form run options dài hơn nhiều so với thứ cần điền. | Thường chỉ đổi môi trường, tag, hoặc bật song song. | Ba dòng chính + **More options** gập sẵn (tự mở khi cấu hình đang dùng). Mỗi tuỳ chọn một dòng, gợi ý chuyển vào tooltip. | `docs/run-options`; D8 |
| Console của một test có dòng trống chen giữa và thụt đầu dòng. | Đọc log của scenario lỗi. | Nguyên nhân: plugin gửi mỗi dòng kèm `\n` trong khi IDE tự xuống dòng, và giữ nguyên phần thụt của báo cáo Gauge. Nay mỗi dòng Gauge in là một dòng console, đã bỏ thụt và tab. | unit test `console`; D6 |
| Tên file trong spec (`table: x.csv`, `<file:…>`) không bấm tới được từ preview. | Thấy dữ liệu sai, muốn mở file ra sửa ngay. | Ctrl/⌘+click trong preview mở file (trong code editor đã có sẵn, nay được kiểm trong IDE thật). | P8; D3 |

Những kỳ vọng **chưa** đáp ứng được, và vì sao:

- **Tự cuộn và ngắt dòng của console** là hai công tắc của Run tool window (*Scroll to End*,
  *Soft-Wrap*). OpenIDEA 1.20 không có API để plugin bật chúng; *Scroll to End* còn bị IDE
  tắt khi đang xem output của **một** test (chỉ bật với toàn bộ log). Plugin không dựng console
  riêng để tránh có hai nơi xem log.
- **Menu Run/Debug của chính IDE** ("Run 'tên'") chỉ biết các loại dự án cài sẵn và chỉ hiện
  khi chọn đúng một mục; plugin không thêm được vào nhóm đó, nên hai mục của Gauge nằm cùng
  menu nhưng là mục của plugin. Điều kiện `when` của menu không xét được loại file đang chọn,
  nên hai mục này hiện ở mọi file của một dự án Gauge; chọn thứ không phải spec thì được báo.
- **Tên tab của lần chạy** (phản hồi sau 0.6.0: "tên tab chưa thể phân biệt"). IDE đặt tên tab
  theo run configuration và không cho đặt tên theo lần chạy. Người dùng chọn hướng: mỗi
  specification và mỗi thư mục có một configuration riêng, nên chạy một file / một thư mục thì
  tab là *Gauge: refund.spec* / *Gauge: specs/account* (D7). Cái giá: danh sách configuration
  của IDE dài thêm một mục cho mỗi spec và thư mục (tối đa 400). Còn lại chưa phân biệt được:
  chạy **nhiều** mục cùng lúc, chạy một scenario, và Debug vẫn mang tên chung; và IDE dùng lại
  tab của lần chạy đã xong cho lần chạy mới (trừ khi tab được ghim), nên hai lần chạy nối tiếp
  không nằm cạnh nhau nếu không ghim.
- Mind map một chiều cao hơn bản hai bên: trong tool window thấp, bản đồ lớn cần cuộn dọc
  hoặc **Fit**.

## 7. Bản 0.7: step nằm trong thư viện (dependency)

Phản hồi: *"Việc scan các implement step theo ngôn ngữ chưa tối ưu. Ví dụ: Java dùng mvn thì
không đọc được step trong dependency."*

**Người dùng đang làm gì.** Nhóm có một thư viện step dùng chung (một jar, khai báo trong
`pom.xml`); dự án Gauge chỉ viết thêm vài step riêng. Họ mở một spec để đọc hoặc viết tiếp.

**Họ gặp gì ở bản 0.6.** Plugin chỉ quét mã nguồn của dự án, nên mọi step của thư viện bị gạch
chân "Step implementation not found", không được gợi ý khi gõ, và cả file trông như hỏng —
trong khi `gauge validate` nói dự án không lỗi. Chạy từ IDE còn thất bại, vì runner Java không
có classpath của Maven.

**Kỳ vọng.** Điều plugin nói phải khớp với điều Gauge nói; step của thư viện dùng được như step
của dự án; không phải cấu hình gì thêm.

**Thiết kế.** Không viết thêm bộ quét cho từng kiểu đóng gói (jar, wheel, npm…) mà **hỏi chính
runner của Gauge** — nguồn sự thật mà `gauge run` dùng:

1. Dự án Maven: `mvn test-compile dependency:copy-dependencies` chép dependency vào một thư mục,
   để classpath đủ ngắn cho biến môi trường (IDE giới hạn 4 KiB).
2. `gauge daemon --lsp` (cơ chế mà plugin Gauge của các editor khác dùng): hỏi danh sách step
   runner có, và những step trong spec mà Gauge không tìm thấy cài đặt.
3. Step runner có mà mã nguồn không có = step của thư viện. Chạy nền, không chặn việc gõ.

**Đánh giá lại ở góc nhìn người dùng** (ảnh chụp trong cửa sổ OpenIDEA thật, cảnh D11 của
`docs/desktop-ide/README.md`; đối chiếu với `gauge validate` thật trong `integration/tests/maven.rs`):

| Kỳ vọng | Kết quả |
| --- | --- |
| Step của thư viện không bị báo thiếu | Chỉ `* Pay with a card` (không ai cài đặt) bị gạch chân — đúng một dòng mà `gauge validate` báo. |
| Biết step đến từ đâu | Dấu ở lề và hover: *Step of a library… a dependency implements it*. |
| Gợi ý khi gõ | `* shop` + Ctrl+Space: các step của thư viện, nhãn *Library*, kể cả *Close the shop* chưa spec nào dùng. |
| Chạy được | Chuột phải `shop.spec` → Run: scenario pass, step của thư viện đã chạy. |
| Không phải cấu hình | Mở dự án là đủ; chỉ cần đã cho phép chạy `mvn` lúc cài plugin. |

Chưa đạt, và vì sao:

- **Không nhảy được tới mã nguồn** của step thư viện: jar không có nguồn trong dự án.
- **Phải chờ vài giây** sau khi mở dự án (Maven + khởi động runner); lần đầu Maven tải
  dependency thì lâu hơn. Trong lúc chờ plugin không báo "thiếu cài đặt" để khỏi báo sai.
- **Dấu ở lề của file đang mở chỉ cập nhật ở lần sửa kế tiếp**, và **lần chạy đầu tiên của phiên
  đầu tiên chưa có classpath** (phải mở lại dự án): IDE không có API để plugin yêu cầu vẽ lại
  lề hoặc đọc lại run configuration.
- **Quyền chạy `mvn` là quyền rủi ro cao**; để tuỳ chọn. Không cấp thì mọi thứ như bản 0.6.
- **Gradle** chưa được chuẩn bị classpath.

## 8. Bản 0.8: index lúc khởi động, nhảy tới mã nguồn, tên tham số gốc

Phản hồi: *"Tôi cần index khi plugin bắt đầu chạy để có thể nhảy tới mã nguồn. Không bị ảnh
hưởng bởi tham số."*

**Người dùng đang làm gì.** Đọc một spec dùng step của thư viện chung và muốn xem step đó làm
gì: Ctrl+click như với step của dự án. Khi viết step mới, họ chọn từ danh sách gợi ý.

**Họ gặp gì ở bản 0.7.** Step của thư viện không mở được (không có vị trí). Tên step lấy từ
runner nên mang giá trị của một chỗ dùng: `Open the shop as <An>` thay vì `<user>` — đổi spec là
đổi tên. Và mọi thứ chỉ bắt đầu khi mở một spec.

**Kỳ vọng.** Step của thư viện giống hệt step của dự án: đúng tên tác giả đặt, mở được mã
nguồn, có sẵn khi IDE mở xong.

**Thiết kế.** Runner không cho biết hai điều đó, nên plugin đọc thứ runner đọc: annotation
`@Step` trong class của các jar Maven đã chép (text gốc, class, method, file nguồn, dòng). Chỉ
với những jar có step, Maven giải nén sources jar; không có sources jar thì tìm file đó trong
dự án đang mở (module anh em). Index chạy khi plugin khởi động (`on-startup-finished`), kết quả
lưu lại nên phiên sau có ngay; jar không đổi thì không đọc lại. Runner vẫn được hỏi để biết step
nào thật sự thiếu và cho các ngôn ngữ khác.

**Đánh giá lại ở góc nhìn người dùng** (cảnh D11, ảnh 33–37; `integration/tests/maven.rs`):

| Kỳ vọng | Kết quả |
| --- | --- |
| Tên tham số gốc | Hover và gợi ý: `Open the shop as <user>` dù spec viết `"Binh"` / `"An"`. |
| Biết step ở đâu | Hover: `SharedSteps.open — shared-steps-1.0.0.jar` và đường dẫn file nguồn. |
| Nhảy tới mã nguồn | Ctrl+click mở `SharedSteps.java`, con trỏ ở dòng `@Step("Open the shop as <user>")`; alias (`Shut the shop`) tới đúng method của nó. |
| Có sẵn khi khởi động | Test backend: không mở file nào, không chạy lệnh nào, câu hỏi đầu tiên của editor đã có vị trí của step. |

Chưa đạt, và vì sao:

- **Chỉ Java + Maven.** Gradle và các runner khác vẫn theo cách của bản 0.7.
- **Thư viện không có sources jar** (và không phải module của dự án): biết class, method, jar,
  nhưng không có file để mở — hover nói rõ điều đó thay vì im lặng.
- **File nguồn mở ra là bản giải nén trong `target/`**, sửa nó không sửa thư viện.
- **Lần đầu** phải chờ Maven và việc đọc mọi jar; trong lúc đó plugin bận, và IDE bỏ output của
  một lần chạy gửi tới plugin đang bận (giới hạn 50 ms của IDE) — nên việc này làm lúc khởi
  động, khi chưa có lần chạy nào.

## 9. Bản 0.9: mọi ngôn ngữ Gauge có runner

Phản hồi: *"Tôi cần hỗ trợ cho toàn bộ ngôn ngữ mà runner của gauge hỗ trợ."*

**Người dùng đang làm gì.** Nhóm viết step bằng JavaScript, TypeScript, Python, Ruby, Go hay C#
cũng chia sẻ step giữa các dự án, chỉ là không bằng jar: một package trong `node_modules`, một
thư mục chung cạnh dự án, một file link vào thư mục step, một package Go của module khác. Họ
muốn đúng những gì người dùng Java đã có ở bản 0.8: không bị báo thiếu sai, tên step gốc,
Ctrl+click tới mã nguồn.

**Thiết kế đầu tiên sai ở đâu.** Bản nháp lần theo `require` / `import` như cách ngôn ngữ nạp
module. Chạy runner thật cho thấy Gauge **không** làm vậy: với JS, TS, Python, Ruby, runner chỉ
đọc các file trong thư mục step (`STEP_IMPL_DIR`), step trong package chỉ được `require` là
"Step implementation not found" với `gauge validate`. Nếu giữ thiết kế đó, plugin sẽ nói "có"
ở chỗ Gauge nói "thiếu" — tệ hơn là không hỗ trợ.

**Thiết kế.** Hỏi chính runner *nó đọc những file nào* (`gauge/getImplFiles` của
`gauge daemon --lsp`) rồi đọc các file đó như file step của dự án, dù ở `node_modules` (IDE
không liệt kê) hay ngoài thư mục dự án Gauge. Riêng Go: daemon của Gauge kết thúc khi được hỏi
với runner Go, nên plugin đọc mã nguồn và lần theo `import` — ở Go đó đúng là cách runner nhận
step (đã kiểm với `gauge validate`). C#: mã nguồn của project được `ProjectReference`.

**Đánh giá lại ở góc nhìn người dùng** (cảnh D12 trong `docs/desktop-ide/`;
`integration/tests/languages.rs` so với `gauge validate` và một lần chạy thật):

| Ngôn ngữ | Step dùng chung nằm ở | Kết quả trong IDE |
| --- | --- | --- |
| JavaScript | `node_modules/shared-steps` và `../shared` (qua `STEP_IMPL_DIR`) | Không báo thiếu; hover `shared-steps@1.2.0`; Ctrl+click mở `index.js` của package. |
| TypeScript | `../shared` (qua `STEP_IMPL_DIR`) | Hover `open — shared`; mở `ShopSteps.ts` ở dòng `@Step(...)`. |
| Python | `../shared` (qua `STEP_IMPL_DIR`) | Hover `open_shop — shared`; mở `shop_steps.py`. |
| Ruby | file link vào `step_implementations` | Mở `shop_steps.rb`. |
| Go | package của module khác (`replace` trong `go.mod`) | Hover `example.com/shared/steplib`; mở `steps.go`. |
| Tất cả | `Pay with a card` chỉ có trong file được `require`/`import` (hoặc không có) | Vẫn bị gạch chân — đúng như `gauge validate`. |

Chưa đạt, và vì sao:

- **C# chưa kiểm với runner thật** (máy thử không cài được .NET SDK): chỉ có unit test trên mã
  nguồn mẫu. Step trong gói NuGet không đọc được.
- **Go không có lời của runner**: thông báo của *Reload Steps* nói rõ là đọc từ mã nguồn. Module
  trong module cache nằm ngoài dự án IDE nên không đọc được.
- **File ngoài dự án IDE** không đọc được (sandbox của plugin): step vẫn không bị báo thiếu nhờ
  runner, nhưng không có chỗ để nhảy tới.
- **Ruby**: file link trong `step_implementations` hiện là "Step of a library" với nguồn là chính
  thư mục đó — đúng về vị trí nhưng nhãn hơi lạ; IDE không liệt kê symlink nên plugin chỉ biết
  file qua runner.
- **Chạy từ IDE khi dự án Gauge nằm trong thư mục con**: IDE chỉ nạp run configuration khi
  `manifest.json` ở gốc dự án IDE (giới hạn của host, có từ trước).

## 10. Dự án rất lớn và tên tiếng Việt gõ kiểu macOS (0.9.1)

Người dùng báo với dự án 1284 spec / 7485 scenario: mind map là một dải xanh dày (1284 đường nối từ dự án), và chữ tiếng Việt bị rời dấu ở mind map, preview, breadcrumb.

| Người dùng muốn | Thao tác thật | Giao diện |
| --- | --- | --- |
| Mở ra biết dự án gồm những mảng nào. | Nhìn, chưa bấm gì. | Trên 150 spec: dưới dự án là **một cấp** thư mục, tên theo đường dẫn `cha/con` (bỏ thư mục chung như `specs/`), mỗi thư mục ghi số spec. Thư mục có hơn 150 spec nằm cạnh nhau được chia phần theo thứ tự. (Bản đầu chia thư mục thành nhiều cấp node; người dùng yêu cầu một cấp với tên `cha/con`: ít cú bấm hơn, đọc một lần là biết ở đâu.) |
| Đi tới một spec. | Bấm nút số của thư mục, hoặc gõ tìm rồi Enter. | Thư mục vừa bấm đứng yên tại chỗ; Enter mở thư mục chứa kết quả và đưa nó vào giữa. Ít kết quả (≤ 150 spec) thì bỏ tầng thư mục. |
| Chạy cả một mảng. | Bấm thư mục → ▶ Run. | `gauge run <thư mục>`. |
| Mở hết vẫn dùng được. | Expand all, cuộn, thu nhỏ. | Chỉ vẽ phần quanh khung nhìn; dưới 30% thì node là ô không chữ. |
| Lọc theo tag khi có 100 tag trở lên. | Biết tên tag: gõ vài chữ, Enter, gõ tag kế. Không nhớ tên: mở danh sách, lướt, bấm. Bỏ một tag: bấm × trên nó. | Trên 24 tag: ô `Choose among N tags…` mở danh sách mọi tag kèm số scenario (↑ ↓, Enter, Esc; gõ không dấu); tag đã chọn nằm trên thanh với ×, đứng yên khi chọn thêm; 12 tag dùng nhiều nhất để bấm nhanh; Any/All chỉ hiện khi có từ hai tag; kết quả lọc (≤ 400 spec) tự mở tới spec; bấm tag ở thanh chi tiết của node để lọc theo nó. (Bản trước: dải chip cuộn hai hàng, bấm một tag là cả thanh vẽ lại và chip nhảy chỗ, kết quả nằm trong thư mục gập — người dùng đánh giá là rất tệ.) |
| Chữ đúng dấu. | Không làm gì. | Tên được hiển thị ở dạng dựng sẵn (NFC); file không bị sửa. |

Đánh giá lại ở góc người dùng (ảnh `docs/evidence/M8-*.png`, `P13-*.png`): mở ra thấy các thư mục `cha/con` với số spec, một cú bấm tới 24 spec đọc được tên; với 43 thư mục bản đồ cao hơn khung nhìn nên phải cuộn hoặc gõ tìm (ảnh `M9-*.png` cho dự án 110 tag). Còn hạn chế: mở hết 8 484 node rồi bấm **Fit** thì bản đồ cao hơn khung nhìn kể cả ở mức thu nhỏ nhất (5%), trang báo còn phần nằm ngoài; ở mức đó chỉ thấy hình dáng, không đọc được gì. Trong cửa sổ OpenIDEA thật chưa có dự án cỡ này để chụp: bằng chứng cho dự án lớn là trang thật chạy trong Chromium với mã plugin thật.

## 11. Màu của file spec và concept (0.9.1)

Người dùng gửi bốn ảnh từ dự án thật (hơn một nghìn spec, step tiếng Việt có nhiều tham số) và nêu ba lỗi: màu không đồng đều, màu cú pháp sai, và màu khi giữ Ctrl để mở code cài đặt bị sai khi step có tham số. Cả ba được dựng lại trong cửa sổ OpenIDEA thật bằng dự án mẫu `integration/gauge/colours` (chép từ nội dung các ảnh) trước khi sửa; ảnh trước khi sửa nằm ở `docs/ux/colours-before/`.

| Người dùng muốn | Thao tác thật | Trước | Sau |
| --- | --- | --- | --- |
| Mở file nào cũng có màu. | Để IDE đó làm việc khác vài phút, quay lại mở một spec. | File hiện chữ trơn, không màu, cho tới khi gõ vào nó (`opened-after-idle.png`). IDE chỉ chờ màu 50 ms; sau 5 phút không ai gọi, IDE tắt plugin, và lần mở file kế tiếp plugin khởi động lại, rà cả dự án rồi chờ runner tới 40 giây mới trả lời. | Dự án đã biết từ lần trước được rà theo từng lát 15 ms xen giữa các câu hỏi của editor; chỉ dự án thấy lần đầu mới được đọc một lèo (có thanh tiến độ). Runner chỉ được chờ ở lần đầu đó. |
| Giữ Ctrl để biết bấm vào đâu thì mở được code. | Giữ Ctrl, rê chuột lên step. | Chỉ đoạn chữ giữa hai tham số thành link (`ctrl-on-text.png`); rê lên tham số thì chỉ một từ của tham số được gạch chân, kèm một ô chú thích hiện nguyên ký hiệu markdown (`ctrl-on-parameter.png`). | Cả step, kể cả tham số, là một link. Tham số `<tên>` lấy giá trị từ cột bảng hay tham số của concept là link riêng, vì bấm vào nó dẫn tới chỗ khai báo. Bấm vẫn mở đúng dòng cài đặt. |
| Nhìn file concept biết ngay cái nào là heading. | Mở file `.cpt`. | Concept chưa ai dùng bị xám giữa các heading xanh, phía trên có hai lens trái ngược: `1 usage` (của IDE, đếm cả chính định nghĩa) và `No usages` (của plugin) (`concept-file.png`). `=====` dưới `# heading` màu xám như ghi chú. | Mọi heading concept cùng một màu; concept chưa dùng vẫn có gợi ý *Concept is never used* khi rê chuột và một lens `No usages`. Mỗi concept một lens. `=====` có màu của heading. |

Đánh giá lại ở góc người dùng (ảnh và kết quả kiểm tra: cảnh D14 trong `docs/desktop-ide/README.md`):

- Còn hạn chế, do IDE chứ không do plugin: lần **đầu tiên** plugin thấy một dự án, nó đọc cả dự án một lèo (và chờ runner); file mở đúng trong lúc đó vẫn có thể không có màu cho tới khi gõ một ký tự. Plugin không có cách nào bảo IDE hỏi lại màu.
- Khi một dự án đã biết được rà theo từng lát, cảnh báo "step chưa cài đặt" và số lần dùng của concept hiện chậm hơn vài thao tác so với trước (chúng chờ rà xong); màu, đánh dấu ở lề và nhảy tới code thì có ngay từ dữ liệu của lần trước.
- Link cả step che link đường dẫn mà IDE tự nhận ra trong tham số có dạng `"thư-mục/file.yml"`; bấm vào vẫn mở code cài đặt của step như trước.

## 12. Bảng dữ liệu của scenario (0.9.1)

Gauge cho một scenario có bảng dữ liệu riêng ngay dưới tên của nó (tài liệu của Gauge gọi là thử nghiệm, thuộc tính `allow_scenario_datatable`): scenario đó chạy một lần cho mỗi dòng, các scenario khác của file chạy một lần. Kiểm với Gauge thật 1.6.44 — bản này chạy bảng đó dù có hay không có thuộc tính.

| Người dùng muốn | Thao tác thật | Giao diện |
| --- | --- | --- |
| Viết bảng dưới tên scenario và dùng cột của nó trong step. | Gõ bảng, gõ `<name>` trong step. | Đầu bảng có màu riêng, `<name>` là tham số; không bị gạch chân lỗi; Ctrl+click `<name>` tới cột `name` của bảng. Có từ trước. |
| Đọc scenario với từng dòng dữ liệu. | Mở preview, bấm **›**. | Scenario có thanh *Scenario data table* riêng (Row 1 / 3), step hiện giá trị của dòng đang chọn; scenario không có bảng thì không có thanh. Có từ trước. |
| Chạy và biết dòng nào hỏng. | ▶ ở lề. | Mỗi dòng một test, tên kèm giá trị: `Greets by name [zed \| Good bye, zed]`. **Lỗi đã sửa:** sau một dòng hỏng, các dòng kế tiếp bị nuốt vào phần mô tả lỗi của dòng đó (cả với bảng của spec), nên cây thiếu test. |
| Biết thuộc tính `allow_scenario_datatable` là gì. | Gõ trong `env/default/default.properties`. | Được gợi ý và có chú thích khi rê chuột, ghi rõ là thử nghiệm. Mới. |

Đánh giá lại ở góc người dùng (cảnh D15 trong `docs/desktop-ide/README.md`, bài `a_scenario_with_its_own_data_table_is_one_test_for_each_row` chạy Gauge thật): cây kết quả khớp json-report của Gauge từng dòng. Chưa có: chạy **một** dòng của bảng scenario — `gauge run --table-rows` chỉ áp dụng cho bảng của spec, Gauge không có tham số tương ứng cho bảng scenario. Plugin không cảnh báo khi thuộc tính chưa bật, vì bản Gauge đã thử không cần nó; với bản Gauge cũ hơn thì chưa kiểm.

## 13. Dòng mới dưới bảng thụt lề: Backspace nhảy lên dòng trên

Người dùng báo: sửa bảng rồi xuống dòng, dòng mới bị thụt lề, không xoá để về đầu dòng được; khi xoá con trỏ nhảy về dòng trước.

| Người dùng muốn | Thao tác thật | Điều xảy ra |
| --- | --- | --- |
| Thêm một dòng vào bảng. | Con trỏ ở cuối dòng cuối của bảng, Enter. | Dòng mới thụt ba khoảng trắng như dòng bảng (trình định dạng của Gauge thụt bảng ba khoảng trắng). Hợp với việc gõ thêm dòng bảng. |
| Viết thứ khác ở đó (một step, dòng trống): về đầu dòng. | Backspace. | **Sai với kỳ vọng:** dòng mới bị nối vào dòng bảng phía trên, con trỏ nằm ở cuối dòng bảng; Backspace tiếp theo xoá ký tự của bảng. |

Nguyên nhân nằm ở IDE, không ở plugin: plugin không được hỏi về phím. Với ngôn ngữ không có mode riêng, OpenIDEA 0.1.57 coi thụt lề của dòng không trống phía trên là thụt lề đúng (`fallbackIndent`), và Backspace ở đúng mức thụt lề thì nối hai dòng (`smartBackspace`, chế độ mặc định *To proper indent position*). Markdown, văn bản thường… được IDE miễn quy tắc này theo tên ngôn ngữ; ngôn ngữ của plugin thì không.

Đã thử từ phía plugin: khai `ui-mode` cho ngôn ngữ thì quy tắc trên tắt và một lần Backspace về đầu dòng, nhưng IDE thôi hỏi plugin màu cú pháp (file thành chữ đen). Kênh màu còn lại (semantic tokens) không có màu cho chuỗi, từ khoá, chú thích. Vì vậy không đổi.

Cách dùng được ngay, đã kiểm trong cửa sổ OpenIDEA thật (cảnh D16 trong `docs/desktop-ide/README.md`):

- **Shift+Tab** trên dòng mới: về đầu dòng, dòng bảng nguyên vẹn.
- **Settings › Editor › General › Smart Keys › Unindent on Backspace: To nearest indent position**: Backspace xoá phần thụt lề, không nối dòng.

Sửa tận gốc phải ở OpenIDEA: cho định nghĩa ngôn ngữ của plugin tắt được `fallbackIndent`, hoặc để Backspace trên dòng chỉ có khoảng trắng xoá thụt lề trước khi nối dòng.

## 14. Tear down trong preview là một khối riêng

Người dùng báo: phần teardown ở preview bị gộp với khối của scenario.

| Người dùng muốn | Thao tác thật | Trước | Sau |
| --- | --- | --- | --- |
| Đọc spec và biết ngay step nào thuộc scenario cuối, step nào là tear down chạy sau **mọi** scenario. | Mở preview, cuộn xuống cuối. | Tear down chỉ có một dòng tiêu đề nhỏ màu xám ngay dưới khung của scenario cuối, step của nó không có khung: đọc lướt thì như phần nối dài của scenario đó (`teardown/before.png`). | Tear down là một khối có khung và thanh tiêu đề riêng, cách scenario cuối một khoảng; khung nét đứt và không có nút ▶ để phân biệt với scenario. Bấm tiêu đề tới dòng `___` trong file. Phần *Before every scenario* được trình bày cùng kiểu (`teardown/after.png`). |

Về dữ liệu, preview vẫn tách đúng tear down từ trước (đã thử chín cách viết dòng `___`: sát step cuối, có dòng trống, thụt lề, CRLF, có chú thích ở giữa…); thay đổi lần này là ở cách trình bày. Kiểm ở cảnh P9 của `tools/visual/run.js`.

## 15. Preview theo kịp khi gõ

Người dùng báo: cửa sổ preview có độ trễ cao so với màn hình soạn thảo.

Đo trong cửa sổ OpenIDEA thật (cảnh D17): gõ một từ vào cuối step, tính từ phím cuối tới lúc từ đó hiện trong preview. Trước: 520–950 ms (sáu lần đo). Sau: khoảng 170 ms ở lần đo đầu; con số của lần chạy đầy đủ ghi trong `docs/desktop-ide/README.md`.

Thời gian mất ở hai chỗ:

- Trang preview chờ thêm 300 ms sau mỗi thông báo thay đổi rồi mới hỏi lại nội dung. Đã bỏ: IDE vốn đã gom các phím thành một thông báo.
- IDE chuyển cho plugin những gì vừa gõ theo lô: 500 ms sau phím đầu, hoặc 120 ms nếu trong lô có sự kiện con trỏ, rồi tối đa 250 ms nữa. Plugin nay nghe cả sự kiện con trỏ **trong lúc preview đang mở** (thôi nghe khi preview đóng), nên lô được chuyển sớm.

Phần còn lại (120 ms + tối đa 250 ms) là nhịp của IDE, plugin không rút ngắn được.

## 16. Gõ nhầm `---` cho tear down

Người dùng yêu cầu: hỗ trợ xử lý khi tạo tear down mà viết `___` thành `---`. Đây cũng là lý do hợp lý nhất của báo cáo ở mục 14: với `---`, Gauge coi dòng đó là chú thích, không báo gì, và các step phía sau thành step của scenario cuối — preview hiện đúng như Gauge hiểu, tức là "gộp" vào scenario.

| Người dùng muốn | Thao tác thật | Giao diện |
| --- | --- | --- |
| Biết ngay là viết sai. | Gõ `---` rồi các step tear down. | Dòng `---` bị gạch chân cảnh báo: *A tear down starts with three or more underscores (___)…* |
| Sửa bằng một thao tác. | Alt+Enter trên dòng đó. | *Make this line the tear down (___)*: dòng thành gạch dưới, cùng độ dài, giữ thụt lề. |
| Hiểu vì sao preview "gộp". | Mở preview. | Ở chỗ lẽ ra là tear down có ghi chú viền vàng nói dòng nào là gạch ngang và các step sau nó đang thuộc scenario trên; bấm vào tới dòng đó (`teardown/dashes-preview.png`). |

Chỉ coi là nhầm khi: file là spec, chưa có tear down thật, sau dòng gạch ngang tới cuối file có step và không có scenario nào nữa. Dòng `---` giữa hai scenario, dưới tên scenario (kiểu gạch chân tiêu đề), trong bảng, hoặc không có step phía sau thì không cảnh báo. Kiểm ở cảnh D18 và các bài `takes_dashes_before_the_last_steps_for_a_tear_down`, `turns_dashes_into_a_tear_down`, `says_where_dashes_stand_for_a_tear_down`.

## 17. Màu của tên spec và tên scenario

Người dùng báo: highlight của tên spec và tên scenario khó phân biệt.

Trước: tên spec dùng màu *keyword*, tên scenario dùng màu *function*. Ở giao diện tối của IDE hai màu này là cam và xanh, nhưng ở giao diện sáng là hai màu xanh đậm gần nhau (`#0033b3` và `#00627a`). Dấu `#`/`##` lại luôn mang màu keyword, nên dòng scenario có hai màu xanh cạnh nhau.

Sau: tên spec dùng màu *macro/annotation* của bảng màu (vàng ô-liu ở giao diện sáng, vàng nhạt ở giao diện tối), tên scenario và concept giữ màu function. Mỗi tiêu đề chỉ một màu: dấu `#`, `##` và dòng `====`/`----` bên dưới theo màu của tên (`heading-colours-after.png`, cảnh D15). Màu lấy từ bảng màu của IDE nên đổi theo theme người dùng chọn; plugin không tự đặt mã màu. Ở giao diện sáng mặc định, tên spec trùng màu với dòng đầu của bảng dữ liệu.

## 18. Nút chạy ở preview có bảng dữ liệu

Người dùng báo: thừa nút "All" ở preview có data table.

Trước: spec có bảng dữ liệu thì nút ▶ ở thanh trên cùng bị ẩn, thay bằng hai nút cạnh dòng dữ liệu: **▶ Row N** và **▶ All**. Cạnh đó còn có **▸ All rows** (mở bảng), nên có hai chữ "All" với hai nghĩa khác nhau, và nút chạy cả spec đổi chỗ tuỳ spec có bảng hay không.

Sau (`run-buttons-after.png`): nút ▶ ở thanh trên cùng luôn có và luôn nghĩa là chạy cả spec (mọi dòng nếu có bảng); cạnh dòng dữ liệu chỉ còn **▶ Row N** cho dòng đang xem. Kiểm ở P8.

## 19. Bảng dữ liệu trong preview: 5 dòng, cột kéo được

Người dùng báo (kèm ảnh bảng 25 dòng): giao diện chỗ này tệ; khung bảng chỉ nên hiện tối đa 5 dòng; các bảng chưa đổi được độ rộng cột.

| Người dùng muốn | Thao tác thật | Giao diện |
| --- | --- | --- |
| Vừa chọn dòng vừa thấy step bên dưới. | Mở **▸ All rows** ở bảng dài. | Khung bảng hiện 5 dòng (đo theo chiều cao dòng thật), còn lại cuộn trong bảng; dòng đang chọn tự cuộn vào khung. Trước đó khung cao cố định 178px, khoảng 6–7 dòng. |
| Đọc hết một ô dài, hoặc thu cột ít quan trọng. | Kéo mép phải tiêu đề cột. | Cột rộng/hẹp theo chuột, hẹp hơn nội dung thì cắt bằng …; bấm đúp vào mép để về độ rộng theo nội dung. Độ rộng được giữ khi đổi dòng, lọc, hay nội dung vẽ lại. Áp dụng cho mọi bảng: bảng dữ liệu của spec, của scenario, bảng trong step, bảng của file CSV. |
| Thanh công cụ không lộn xộn. | Thu hẹp cửa sổ. | Ô lọc nằm riêng một dòng ngay trên bảng (hiện khi bảng hơn 5 dòng); hai nút của dòng (mở/đóng bảng, ▶ Row N) luôn đi cùng nhau ở bên phải. |

Ảnh: `table-five-rows-resized.png` (cột đầu đã kéo hẹp). Kiểm ở P2: đúng 5 dòng trong khung, kéo rộng 90px, kéo hẹp còn 50px, giữ độ rộng sau khi vẽ lại, bấm đúp trả về.

## 20. Popup khi rê chuột vào ô trong bảng của step

Người dùng báo (kèm ảnh): popup thông tin lỗi của `<col>` nằm sai chỗ, không đưa chuột vào được để bấm *More actions…*.

Nguyên nhân: rê chuột vào bất kỳ dòng nào của bảng thuộc một step, plugin trả về mô tả của **step** kèm vùng là chữ của step ở mấy dòng phía trên. IDE vẽ popup tại vùng đó, nên popup cách con trỏ vài dòng; đưa chuột lên thì popup tắt (`table-hover/before.png`: khoảng cách 64px).

Sau: trong bảng của step, plugin chỉ nói về ô dưới con trỏ và đặt vùng đúng tại ô đó — ô `<tên>` thì cho biết là cột của bảng dữ liệu hay tham số động; ô thường và dòng tiêu đề thì không có popup của plugin. Popup (cả phần lỗi của IDE) nằm sát dòng của ô, đưa chuột vào được, bấm *More actions…* mở danh sách thao tác (`table-hover/after.png`, cảnh D19: 3 kiểm tra trượt trước khi sửa, đạt sau khi sửa).

## 21. Tạo nhanh bảng 1–5 dòng

Người dùng báo: gõ `table` chưa có cú pháp tạo nhanh bảng với số dòng phổ biến từ 1 đến 5.

Cách làm thật trước đó: gõ `table` được bảng 1 dòng, rồi chép dòng và xoá giá trị cho đủ số dòng cần. Sau: gõ `table` thấy thêm `table1` … `table5` (`table-snippets.png`); chọn `table3` là có bảng 2 cột, 3 dòng; Tab đi lần lượt qua hai tiêu đề rồi từng ô. Có ở cả file spec và concept. Số cột giữ là 2 như `table` cũ để danh sách không dài thêm; thêm cột bằng cách gõ `|`. Kiểm ở cảnh D20 trong cửa sổ thật.

## 22. Reformat Code

Người dùng báo: chức năng reformat code không hoạt động.

Tái hiện trong cửa sổ thật (cảnh D21): mở spec có bảng lệch cột, bấm Ctrl+Alt+L → không đổi gì, IDE báo *No language server available*.

Nguyên nhân nằm ở IDE: *Reformat Code* chỉ gọi formatter của plugin khi người dùng đã chọn plugin đó cho ngôn ngữ ở *Settings › Editor › Code Style › Formatter › Plugin Formatters* (mặc định là "Automatic (language server first)", mà Gauge không có language server). Plugin không tự đặt được lựa chọn này và cũng không gán được phím Ctrl+Alt+L vì phím đã thuộc về IDE.

| Người dùng muốn | Thao tác thật | Kết quả |
| --- | --- | --- |
| Format ngay, không cấu hình gì. | **Ctrl+Alt+Shift+F** (mới), hoặc chuột phải › Gauge › Format Specification. | File ra đúng như `gauge format`. |
| Dùng đúng phím quen Ctrl+Alt+L. | Một lần: chọn **Gauge** cho `gauge` và `gauge-concept` ở Plugin Formatters. | Ctrl+Alt+L format như trên. |

Cả ba bước (chưa chọn → IDE từ chối; phím riêng → format; đã chọn → Ctrl+Alt+L format) đều kiểm ở D21. Bước "đã chọn" ghi thẳng vào file settings như cửa sổ Settings sẽ ghi, không bấm qua giao diện Settings.

**Sửa lại ở 0.9.2.** Người dùng báo lần nữa: "dùng lệnh format của ide không định dạng lại file spec, concept với gauge format". Từ góc người dùng, cách trên chưa đạt: họ bấm đúng phím quen và không có gì xảy ra; không ai đi tìm một mục sâu trong Settings để một phím quen hoạt động. Giờ plugin nghe việc lệnh *Reformat Code* của IDE chạy (sự kiện `action-performed`, quyền `events.input`) và tự định dạng file spec hoặc concept đang mở. Người dùng bấm Ctrl+Alt+L, file ra như `gauge format`, không cấu hình gì.

- Một quyền mới lúc cài (biết lệnh nào của IDE vừa chạy); plugin chỉ xét lệnh `code.reformat`.
- Cả file được định dạng, kể cả khi đang chọn một đoạn (`gauge format` cũng chỉ làm cả file).
- File đang có lỗi cú pháp: không định dạng, có thông báo "The file has errors: fix them before formatting."
- Đã chọn Gauge ở Plugin Formatters: IDE định dạng trước, plugin thấy không còn gì để đổi.
- Đo trong cửa sổ thật: file đổi sau 590–825 ms kể từ lúc bấm phím (IDE gom sự kiện rồi mới gửi cho plugin).

D21 kiểm: chưa chọn gì → Ctrl+Alt+L định dạng spec; concept cũng vậy; phím riêng; đã chọn ở Settings → vẫn đúng.

## 23. "activation exceeded its CPU budget" (báo từ Windows)

Người dùng gửi ảnh Notifications: *Plugin "Gauge" crashed — activation exceeded its CPU budget (5000000000 fuel per call)*, ba lần liên tiếp rồi plugin bị tắt; kèm *Plugin navigation indexing incomplete*.

IDE giới hạn mỗi lần gọi plugin theo hai thứ: thời gian, và "fuel" — số lệnh máy ảo đã chạy (5 tỉ mỗi lần gọi; ×12 khi plugin mở một task và được nạp lại mỗi lần task báo tiến độ). Lúc khởi động, plugin đọc dự án trong một lượt dài tới 1,5 giây **trước khi** mở task, và lượt đó chỉ dừng theo đồng hồ. Trên máy nhanh, hoặc khi file đã nằm trong cache của hệ điều hành, 1,5 giây toàn là phân tích cú pháp và có thể vượt 5 tỉ lệnh; IDE dừng plugin, plugin khởi động lại, lặp lại đúng việc đó, và sau ba lần thì bị tắt.

Sửa: mỗi lượt đọc dừng sau một lượng chữ cố định (768 KB, mỗi file tính thêm 512 byte) bất kể đồng hồ; phần còn lại đọc ở lượt sau, như vẫn làm khi hết thời gian. Bài `one_call_reads_a_bounded_amount_whatever_the_clock_says` kiểm: 60 file × 50 KB với hạn một phút thì lượt đầu dừng sớm và đọc xong sau vài lượt.

Chưa kiểm được: không có máy Windows ở đây và không tái hiện được lỗi trên Linux (máy thử chậm hơn), nên nguyên nhân là suy ra từ mã của IDE và của plugin, chưa phải đo trực tiếp trên dự án của người dùng.

## 24. Dự án 20.000 đến 100.000 specification

Yêu cầu của người dùng: dự án thật có thể có 20.000 spec, giới hạn nên là 100.000; việc lập index tối đa 5 phút, không được làm phiền người đang làm việc; dùng API của IDE và cache; không phải nội dung nào cũng cần đọc ngay từ đầu.

Kịch bản người dùng: mở một dự án rất lớn lần đầu, muốn gõ và mở file ngay; hôm sau mở lại, muốn mọi thứ có sẵn.

Dựng dự án 20.502 và 100.002 spec (50 thư mục, mỗi spec 4 scenario; thêm một bản 10 scenario mỗi spec, tức 1.000.004 scenario) và mở trong cửa sổ OpenIDEA thật (cảnh D22). Những gì tìm thấy và cách sửa:

| Hiện tượng | Nguyên nhân | Sửa |
| --- | --- | --- |
| Chỉ thấy tối đa 10.000 spec. | IDE trả tối đa 10.000 file cho một mẫu tìm. | Hỏi theo từng phần, chia theo phần đầu tên file. |
| Dừng ở ~2.000 spec trong nhiều phút. | IDE liệt kê từ index của nó, còn đang được lấp đầy sau khi mở dự án. | Liệt kê lại với khoảng cách tăng dần cho tới khi danh sách đứng yên, chỉ trong những lần gọi có thời gian. |
| Plugin bị tắt lúc khởi động (*activation timed out after 5s*). | Tìm dự án và liệt kê file vượt 5 giây. | Mở task trước; khởi động không còn đọc dự án tới cùng. |
| *exceeded its CPU budget* (tái hiện được khi nạp cache một mạch). | Một lần gọi làm quá nhiều việc. | Mỗi lần gọi đọc, nạp hoặc ghi một lượng có giới hạn. |
| Plugin bị dừng vì vượt 256 MiB bộ nhớ. | Mỗi spec giữ riêng chữ của từng step; cây gửi mọi spec và scenario; lưu danh mục thành một chuỗi JSON. | Step dùng chung chỉ giữ một lần (10 KB → 2,6 KB mỗi spec trên máy 64 bit); cây gửi theo từng thư mục khi mở; danh mục ghi thành 64 file nhỏ. |
| Mở file không có màu, plugin bị dừng (*timed out after 500ms*). | Index step/tag được dựng lại từ 100.000 spec trong một câu hỏi của trình soạn thảo. | Step và tag của spec được đếm dần khi file đến và đi. |
| Cả plugin đứng trong một task dài nhiều phút. | Đọc một mạch. | Đọc từng lượt ngắn: theo các lần IDE tự gọi indexer, theo cửa sổ Gauge khi đang mở, và các task 1,5 giây; không chạy khi người dùng đang gõ. |
| Mỗi lần khởi động lại đọc lại cả dự án. | IDE chỉ giữ 64 KiB cho một giá trị lưu trữ. | Cache trong thư mục riêng của plugin do IDE cấp (`host::fs::plugin_dir`); file không đổi (kích thước, thời gian sửa) không đọc lại. |
| Máy thử hết bộ nhớ, tiến trình `gauge` bị hệ điều hành dừng. | Plugin khởi động `gauge daemon --lsp` để hỏi runner; Gauge nạp mọi spec: 3,4 GB với 20.000 spec, hơn 10 GB với 100.000. | Dự án trên 10.000 file không hỏi runner; step được đọc từ file mã nguồn. |

Thứ tự đọc: concept và file cài đặt step trước (ít file, mọi kiểm tra cần tới), spec sau; thư mục người dùng mở trong cửa sổ Gauge được đọc trước phần còn lại. Sau 5 phút plugin thôi tự đọc: phần còn lại được đọc khi mở file hay thư mục, hoặc khi bấm Refresh hay dùng Find Usages; dòng trạng thái của cửa sổ Gauge nói còn bao nhiêu file.

Kết quả đo trong cửa sổ thật (máy thử Linux, cảnh D22):

| Dự án | Lần mở đầu | Mở lại (từ cache) |
| --- | --- | --- |
| 20.502 spec, 82.004 scenario | đủ sau 14 giây | 2 giây |
| 100.002 spec, 400.004 scenario | đủ sau 43–56 giây (ba lần chạy), 16/16 kiểm tra | 26–30 giây |
| 100.002 spec, 1.000.004 scenario | đủ sau 150 giây | đủ sau 20 giây, nhưng chạm ngưỡng bộ nhớ |

Giới hạn còn lại, nói thẳng:

- **Bộ nhớ**: IDE cho plugin 256 MiB. Một triệu scenario nằm đúng ở ngưỡng đó. Gần ngưỡng (200 MiB) plugin thôi nạp thêm và ghi rõ ở dòng trạng thái, thay vì bị IDE dừng. Các lần chạy với một triệu scenario trên máy thử không ổn định (máy thử hết bộ nhớ), nên mức này chưa được coi là đã kiểm chứng.
- Cửa sổ Gauge hiện tối đa 5.000 spec của một thư mục; mind map vẽ 3.000 spec đầu.
- Index *plugin navigation* của chính IDE dừng ở 20.000 file và báo bằng thông báo; plugin không phụ thuộc vào nó.

![100.002 spec](huge-project-100000.png)
![Cây theo thư mục](huge-project-tree.png)

## 25. Preview không phủ hết cửa sổ (ảnh người dùng gửi)

Ảnh: trang preview chỉ phủ khoảng 91 % chiều rộng và chiều cao khung, phần còn lại trắng. 0,91 = 1/1,1, đúng bằng tỉ lệ khi IDE được zoom 110 %.

Thử trong cửa sổ thật trên Linux (cảnh D23): mở preview ở 100 %, ở 110 % (đặt trong settings rồi khởi động lại), và đổi zoom khi preview đang mở. Cả ba lần trang phủ kín khung: **không tái hiện được trên Linux**. Trang của plugin không tự đặt kích thước hay zoom; khung do IDE đặt 100 % × 100 %. Vì vậy nguyên nhân nhiều khả năng nằm ở cách webview của macOS zoom khung con, chưa kiểm chứng được ở đây.

## 26. Giới hạn thời gian cho các lệnh test

Yêu cầu: các lệnh test phải có timeout, không chạy quá lâu.

- `integration/desktop/run.js`: một cảnh dừng sau 8 phút (`SCENE_MIN`), cả lần chạy sau 40 phút, 12 phút khi chạy một cảnh với `ONLY` (`LIMIT_MIN`); hết giờ thì in `TIMED OUT` kèm tên cảnh, dừng mọi tiến trình con và thoát với mã 3.
- Cảnh D22 chờ tối đa 300 giây, bằng giới hạn 5 phút của chính plugin.
- `tools/test-report.js`: mỗi bộ test có số phút riêng (10; integration 20; desktop 45), hết giờ thì bị dừng và ghi là hỏng (`REPORT_LIMIT_MIN` đổi cho mọi bộ).

## 27. Rà soát hiệu năng

Yêu cầu: rà soát các lỗi hiệu năng. Cách làm: đo từng câu hỏi IDE gửi cho plugin (IDE chờ một câu hỏi của trình soạn thảo 50 ms và dừng plugin ở 500 ms) trong ba hoàn cảnh: một spec thường trong dự án 20.000 spec × 10 scenario, một file 3.600 step, một file 300 concept. Số đo là trên máy thử, bản chạy thẳng (không phải wasm; trong IDE plugin chạy chậm hơn khoảng 2–3 lần), lấy từ hai test đo `time_of_the_tree` và `memory_of_a_large_project` (chạy với `--ignored --nocapture`).

| Chỗ chậm | Nguyên nhân | Trước | Sau |
| --- | --- | --- | --- |
| Mọi câu hỏi của trình soạn thảo trong dự án lớn | Câu hỏi nào cũng ghi một phần cache ra đĩa nếu có phần chưa ghi, và mỗi lần gõ làm một phần "chưa ghi". | 3–4 ms mỗi câu hỏi (phần cache 20.000 spec; lớn hơn theo dự án) | 0,03–0,06 ms; cache chỉ được ghi trong những lần gọi có từ 100 ms trở lên, khi không gõ |
| Mọi câu hỏi trong file dài | Văn bản được phân tích lại cho danh mục ở mỗi câu hỏi dù không đổi. | 13–23 ms mỗi câu hỏi (file 3.600 step) | dưới 2 ms; chỉ phân tích khi văn bản đổi (lần đầu 29 ms) |
| Diagnostics của file nhiều concept | Kiểm tra tham chiếu vòng dựng lại đồ thị mọi concept cho từng concept. | 107–124 ms (300 concept) | 6 ms, lần sau 0,9 ms |
| Lens "Used in N files" của concept | Mỗi concept duyệt cả danh mục để đếm. | 70 ms (300 concept); 7 ms mỗi concept ở 20.000 spec | dưới 1 ms: đếm sẵn |
| Gợi ý tag | Gửi mọi tag cho IDE: dự án gắn tag cho từng scenario có cả triệu tag. | 28 ms cho 200.000 tag, cộng cả danh sách gửi đi | 0,02 ms: trên 500 tag thì chỉ gửi các tag bắt đầu bằng chữ đang gõ |
| Hộp nhập "Run with tags" | Ghép mọi tag vào dòng nhắc. | cả trăm nghìn tag trong một dòng | 30 tag đầu |
| Chạy một file hay thư mục | Chép tiêu đề của mọi spec và scenario để đọc log. | 41 ms ở 20.000 spec, và bộ nhớ theo cả dự án | chỉ chép các spec trong phần được chạy |
| Danh sách cấu hình chạy | Giữ đường dẫn mọi spec dù chỉ 400 cái đầu có cấu hình. | 16 ms | 8 ms |

Tìm thấy thêm khi chạy lại cả bộ kiểm thử sau các thay đổi cho dự án lớn (báo cáo 530/562, tức 32 kiểm tra hỏng):

- Runner của dự án nhỏ không còn được hỏi về step của thư viện: điều kiện "danh sách file đã đứng yên" (để không khởi động daemon của Gauge cho dự án lớn) áp cho cả dự án nhỏ. Giờ chỉ áp từ 1.000 file trở lên, và daemon bị dừng nếu trong lúc hỏi dự án hoá ra lớn hơn 10.000 file. Đây là nguyên nhân của 29 trong 32 kiểm tra hỏng.
- Chạy một thư mục từ mind map báo lỗi khi IDE đọc danh sách cấu hình trước lúc dự án được đọc xong: giờ chuyển sang cấu hình chung.
- Hai lỗi của chính bộ test: test màu còn chờ màu cũ của tên spec; cảnh D23 chạy sau cảnh dự án lớn nên không thấy dự án mẫu.

Chưa làm: văn bản vẫn được phân tích hai lần mỗi khi đổi (một lần cho trình soạn thảo, một lần cho danh mục); số đo trong wasm chưa có, chỉ suy từ bản chạy thẳng.

## 28. Tối ưu thời gian lập index, bộ nhớ và CPU

Yêu cầu: tối ưu thời gian indexing (chỉ index cái thật sự cần), mức tiêu thụ bộ nhớ, mức tiêu thụ CPU.

Kịch bản người dùng: mở dự án lớn và làm việc ngay với một vài file. Thứ họ cần ngay: màu, gợi ý step, step nào chưa có implementation, đi tới định nghĩa. Thứ họ chỉ cần khi nhìn vào: scenario của một spec trong cây, mind map, dòng của scenario khi chạy. Thứ cần cả dự án: Find Usages, "concept không được dùng", số đếm ở cửa sổ Gauge.

Từ đó, nội dung được đọc theo ba mức:

| Mức | Đọc gì | Khi nào | Phục vụ |
| --- | --- | --- | --- |
| 0 | Danh sách file; concept và step implementation | Ngay khi mở dự án, trước mọi spec | Kiểm tra step, gợi ý, đi tới định nghĩa — không còn chờ đọc xong các spec |
| 1 | Của mỗi spec: tiêu đề, dòng, tag, số scenario, các step nó dùng | Đọc nền, theo từng dòng (không dựng cây cú pháp); file có thứ bộ đọc dòng không chắc (bảng, step nhiều dòng, tiêu đề gạch chân…) thì dùng parser | Số đếm, cây theo thư mục, Find Usages, lọc tag |
| 2 | Scenario của spec (tên, dòng, tag, lỗi) | Khi được hiển thị: mở spec trong cây, mind map, chạy. Chỉ giữ cho 3.000 spec đầu và file đang mở | Cây, mind map, bảng kết quả chạy |

Các thay đổi khác: cache ghi mỗi step một lần cho cả phần (số thay cho văn bản); danh sách file 100.000 spec hỏi IDE bằng 52 mẫu thay vì 135 (mỗi câu hỏi không bị cắt làm IDE duyệt mọi file của dự án, 0,1–0,3 s); sau khi danh sách đã đứng yên, một file thay đổi không còn làm hỏi lại cả danh sách (dự án lớn: một lần, sau một phút); cây của cửa sổ Gauge đếm theo thư mục một lần; bảng kết quả chạy tìm spec theo tiêu đề bằng chỉ mục.

Đo trong cửa sổ OpenIDEA thật (cảnh D22, máy thử 4 nhân, bản debug của IDE), cùng một dự án 100.002 spec × 10 scenario × 4 step, bản trước (commit `36ea0b8`) và bản này. Bộ nhớ là bộ nhớ wasm của plugin, do một bản dựng riêng để đo ghi ra (không phát hành); CPU là thời gian xử lý của cả ứng dụng OpenIDEA (gồm phần của chính IDE, khoảng 15–17 s lúc khởi động), đọc từ `/proc`.

| | Trước | Sau |
| --- | --- | --- |
| Đọc xong 1.000.004 scenario, lần đầu | 102 s | 42 s |
| Lần mở sau (từ cache) | 78 s | 28 s |
| Bộ nhớ của plugin | 191 MiB | 110 MiB |
| Cache trên đĩa | 296 MB | 7,9 MB |
| CPU của ứng dụng, lần đầu | 108,9 s | 54,9 s |
| CPU của ứng dụng, lần mở sau | 90,8 s | 44,9 s |
| Bộ nhớ của cả ứng dụng (RSS) lúc đọc xong | 769 MiB | 621 MiB |

Với 100.002 spec × 4 scenario: 42 s → 24 s lần đầu, 26–30 s → 10–12 s lần mở sau. Đo trên bản chạy thẳng (20.000 spec × 10 scenario × 6 step): đọc dự án 3,67 s → 1,11 s; một file 115–160 µs bằng parser, 10 µs bằng bộ đọc dòng; vẽ cây 11,6 ms → 3,5 ms.

Bộ đọc dòng phải cho đúng kết quả của parser: test `reads_a_specification_by_the_line_as_the_parser_does` so sánh hai cách trên các trường hợp viết tay, 30.000 file sinh ngẫu nhiên và các spec của chính repo (21 trong 27 file đọc được theo dòng, số còn lại chuyển sang parser).

Đánh giá lại ở góc nhìn người dùng (ảnh `docs/desktop-ide/`, cảnh D22): mở thư mục trong cây thấy spec trong 5 s; mở một spec thấy đủ scenario của nó (đọc từ file lúc đó); mở file có màu; mind map của dự án 100.000 spec vẽ trong khoảng 2,5 s và ghi rõ chỉ vẽ 3.000 spec đầu; không có thông báo plugin bị dừng.

Chưa làm / giới hạn: "Concept is never used" chỉ hiện khi cả dự án đã đọc xong (trước đó chưa biết chắc); 20 s còn lại của lần đầu chủ yếu là chờ IDE điền index file của chính nó; văn bản của file đang gõ vẫn được phân tích hai lần mỗi lần đổi; số đo chỉ trên Linux.

## 29. Đúng ở mọi cỡ dự án

Yêu cầu: plugin phải hoạt động đúng ở mọi trường hợp, dự án lớn hay nhỏ.

Plugin đổi cách làm ở bốn ngưỡng, nên lỗi dễ nằm ở hai bên mỗi ngưỡng: 1.000 file (cache chuyển từ storage của IDE sang file riêng; danh sách file phải đứng yên trước khi hỏi runner), 2.000 spec (cây gửi theo thư mục), 3.000 spec (scenario không còn giữ sẵn mà đọc khi cần; mind map vẽ tới đây), 10.000 file (IDE cắt câu trả lời, danh sách hỏi theo phần; không hỏi runner).

Cùng một loạt câu hỏi ở mỗi cỡ (test `answers_the_same_…` trong `src/plugin.rs`, các cỡ 1, 3, 40, 990, 999, 1.005, 1.997, 2.003, 2.995, 3.004, 3.600 spec): file cuối có đúng một lỗi (step chưa ai viết), Ctrl+click tới concept, số lần dùng của step, scenario và dòng của chúng khi chạy một file, số đếm và đường tới scenario của spec cuối trong cây, mind map có đủ scenario và tag cho mọi spec được vẽ và đếm đúng phần bỏ ra, gõ thêm một scenario thì số đếm tăng ngay.

Trong cửa sổ OpenIDEA thật (cảnh D22, 18 kiểm tra) ở 2.500, 3.500, 12.000, 20.500 và 100.000 spec; dự án nhỏ (4 spec) là toàn bộ các cảnh còn lại. Trên 10.000 file chỉ kiểm được trong cửa sổ thật, vì host giả của SDK không hiểu mẫu `[!…]` và `{a,b}`.

Lỗi tìm thấy nhờ việc này: ở 2.500 và 3.500 spec, step chưa có implementation **không được gạch chân** trong file mở lúc runner của Gauge còn đang được hỏi, nếu sau đó runner không có step nào ngoài mã nguồn — plugin chỉ báo lại các lỗi đang chờ khi câu trả lời của runner *thêm* gì đó. Chờ 240 s vẫn không hiện; phải sửa file mới thấy. Lỗi có từ 0.7.0, lộ ra ở cỡ này vì runner trả lời chậm (nó đọc mọi spec). Sau khi sửa: gạch chân xuất hiện 8 s sau khi file có màu. Dự án trên 10.000 file không bị (không hỏi runner), dự án nhỏ ít gặp (runner trả lời trước khi mở file).

Hai sửa đổi của bộ test: bấm lại trong cây Project tính lại vị trí dòng (runner giờ được hỏi sớm hơn và tạo `logs`, `gauge_bin` làm các dòng dịch đi); dòng log `SLF4J: Failed to load class` của runner không còn bị coi là test hỏng.

Giới hạn: chưa có máy Windows/macOS để chạy các cảnh này; cỡ giữa 3.600 và 12.000 spec chỉ được kiểm ở 3.500 và 12.000.

## 30. Mỗi lỗi đã xảy ra có một test

Yêu cầu: bất kỳ lỗi nào đã xảy ra đều phải có test scenario tương ứng.

Rà lại mọi lỗi được ghi trong tài liệu này, trong change-notes và lịch sử commit (58 lỗi), đối chiếu với test: 15 lỗi chưa có test nhắm đúng điều kiện gây lỗi, hầu hết ở phần dự án lớn, thời gian và runner. Đã viết test cho từng lỗi đó; bảng đầy đủ ở `docs/REGRESSIONS.md`, và quy tắc được ghi trong `CLAUDE.md`.

Viết test cho lỗi cũ tìm ra ba chỗ bản sửa chưa kín:

- "Văn bản không đổi không bị phân tích lại": đúng khi dự án đã đọc xong, nhưng trong lúc dự án lớn còn đang được đọc thì mỗi file khác được đọc lại làm văn bản của editor bị phân tích lại (7 lần trong 15 câu hỏi). Đã sửa.
- Runner có thể được hỏi khi phần đầu của một dự án lớn đã đọc xong mà danh sách file chưa đứng yên. Đã sửa (`may_ask_runner`).
- Thông báo "Reopen the project" chỉ hiện khi lỗi của IDE có đúng một cụm chữ; nay nhận cả loại lỗi "not found".

Còn thiếu: lỗi preview phủ 91 % cửa sổ ở zoom 110 % (ảnh người dùng gửi) chưa tái hiện được nên chưa có test.

Lỗi thứ tư, tìm thấy khi chạy lại cảnh 2.500 spec sau các sửa đổi trên — và là nguyên nhân gốc của lỗi ở mục 29: **IDE không có timer cho plugin**. Plugin chỉ được gọi khi người dùng hoặc dự án làm gì đó. Runner của dự án vài nghìn spec trả lời sau 10–20 s; nếu lúc đó người dùng chỉ đang đọc thì không có lần gọi nào để nhận câu trả lời, và gạch chân chỉ hiện ở phím bấm kế tiếp (đo: chờ 75 s không hiện, hai lần liên tiếp; lần ở mục 29 đạt là nhờ câu trả lời tình cờ đến lúc còn sự kiện). Ở lần mở sau còn tệ hơn: danh sách file không được hỏi lại nên runner không được hỏi.

Các cách đã xem và loại: `on-schedule` của IDE chỉ gọi plugin đang *không* chạy; plugin không tự gọi lại lệnh của mình được; không được theo dõi file trong dự án bằng `watch_paths`; chờ trong một lần gọi thì chặn màu và gợi ý của editor.

Cách làm: trong lúc có việc đang chờ (runner đang được hỏi, hoặc danh sách file chưa được xác nhận lần hai), plugin ghi một file trong thư mục riêng của nó và theo dõi chính file đó; IDE báo thay đổi một lát sau, và đó là lần gọi cần có. Đo ở 3.500 spec: 3–4 lần gọi mỗi giây, chuỗi dài 6 s và 18 s (25 và 61 lần gọi), rồi dừng hẳn. Không có việc chờ thì không ghi gì. Sau khi sửa, gạch chân hiện cùng lúc với màu của file ở 2.500 và 3.500 spec.

Cảnh mới D24 (2.500 spec, chờ không thao tác) chạy trong mỗi lần báo cáo, vì cảnh D22 mặc định (20.500 spec) không hỏi runner nên không thấy được lỗi này.

## 31. Mở project không index step của spec

Yêu cầu của chủ dự án: khi mở project không cần index step trong file spec; khi mở file thì đọc toàn bộ nội dung và đối chiếu với các step implementation đã index.

| Lúc | Việc plugin làm |
| --- | --- |
| Mở project | Index step implementation, concept (kể cả step bên trong concept) và thư viện. Mỗi spec chỉ giữ tiêu đề, tag, số scenario. |
| Mở file | Phân tích cả file; từng step được tra trong danh mục implementation/concept: gạch chân nếu thiếu, dấu ở gutter, Ctrl+click, hover. |
| Find usages | Concept: từ danh mục. Spec: hỏi bộ tìm kiếm của IDE theo mẫu của step, rồi parser xác nhận từng dòng. |

Hệ quả, vì không còn biết spec nào dùng step nào:

- Lens của concept ghi "Find usages" thay cho "Used in N files".
- Bỏ gợi ý "Concept is never used".
- Completion không còn gợi ý step "chưa có cài đặt" mà spec khác đang dùng.
- Tool `gauge_list_steps` chỉ liệt kê step đã có cài đặt.
- Khi runner không nói rõ step nào thiếu cài đặt, plugin không coi step nào của runner là step thư viện.

Đo trong cửa sổ thật, 100.002 spec × 10 scenario × 4 step: lần đầu 42 s → 33 s, mở lại 28 s → 22 s (một lần đo mỗi bên, khác ngày).

Bằng chứng: desktop D14, bấm lens "Find usages" của concept `tìm và mở ứng dụng Vé máy bay` ra danh sách hai spec kèm dòng (`colours-concept-usages`).

## 32. Hai thiết lập: home của Gauge và bật/tắt mind map

| Người dùng muốn | Thao tác | Kết quả |
| --- | --- | --- |
| Gauge cài plugin ở thư mục khác mặc định, hoặc IDE mở từ desktop nên không có biến `GAUGE_HOME` của shell. | Settings › Gauge › **Gauge home (GAUGE_HOME)**. | Các lệnh `gauge` plugin khởi động (run, debug, validate, format, terminal, runner được hỏi step) nhận thư mục đó. Để trống: mặc định của Gauge. |
| Dùng mind map (mặc định tắt, theo yêu cầu của chủ dự án). | Settings › Gauge › tích **Mind map**, OK. | Map được vẽ ngay, không khởi động lại; tool window Gauge có nút Mind Map. |
| Không dùng mind map. | Không làm gì. | Plugin không dựng map; tool window ghi "The mind map is turned off. Turn it on in Settings › Gauge › Mind map.", tool window Gauge không có nút Mind Map, lệnh Show Mind Map báo cùng câu. |

Giới hạn của IDE: plugin không gỡ được nút tool window ở thanh bên (`when` của view chỉ có tác dụng với vị trí services), nên nút vẫn còn khi mind map tắt; người bấm vào thấy câu chỉ chỗ bật. IDE cũng từ chối thêm biến môi trường nó đã có, kể cả trong run configuration (cấu hình mang biến trùng sẽ không chạy được): plugin thử một lần bằng `gauge --version`, nếu bị từ chối thì bỏ biến và giá trị của IDE được dùng. Run configuration người dùng đã sửa trong Edit Configurations giữ môi trường riêng, plugin không thêm được biến vào đó.

Bằng chứng (desktop D25, IDE khởi động không có `GAUGE_HOME`): chưa đặt gì thì `gauge version` báo "No plugins found" và mind map báo đang tắt; tích Mind map trong cửa sổ Settings rồi OK thì map vẽ 4 specification mà không khởi động lại; đặt Gauge home thì liệt kê java, html-report… và Run All chạy được, khớp json-report; IDE có sẵn `GAUGE_HOME` còn thiết lập trỏ tới thư mục rỗng thì Run All vẫn ra 10 passed, 1 failed (bản chưa có bước thử thì không lần chạy nào khởi động).

## 33. Trang Settings của plugin

Chủ dự án nhận xét trang Settings "không thân thiện, quá tệ": 17 ô xếp một cột không nhóm, mỗi ô lặp lại cùng một câu dài, hai thiết lập hay dùng nhất (Gauge home, mind map) nằm cuối trang.

Người mở trang này để làm gì, theo thứ tự hay gặp: (1) Gauge không thấy plugin/runner → Gauge home; (2) bật mind map (trang mind map đang tắt chỉ tới đây); (3) tắt lens hoặc đổi kiểu format; (4) đặt môi trường/tag mặc định cho mọi lần chạy; (5) hiếm: song song, thử lại.

Thiết kế theo đó: nhóm **General** (Gauge home, Enable mind map, Ask the runner) ở đầu, rồi **Editor**, **Run defaults**, **Parallel runs**, **Retries**. Mỗi mô tả một dòng, có ví dụ; câu "configuration đã sửa giữ tuỳ chọn riêng" chỉ còn một lần ở tiêu đề nhóm Run defaults. Trang mind map đang tắt có nút **Open Settings…** mở thẳng trang này, và ghi đúng đường dẫn Settings › Plugins › Gauge. Khoá của các thiết lập không đổi nên giá trị người dùng đã đặt được giữ.

Giới hạn: bố cục (một cột, ô nhập rộng) là của IDE; plugin chỉ quyết định thứ tự, nhóm, tên và mô tả.

Bằng chứng: desktop D25, ảnh `settings-mind-map-box`.

## 34. Gauge Syntax Colours: quản lý màu theo scheme như IntelliJ

Yêu cầu của chủ dự án, ba lượt: (1) thêm chỗ cấu hình màu syntax, mặc định theo hệ thống, mã màu theo editor của IDE; (2) bản một trang Settings gồm 10 ô chọn "thiếu trực quan" — cần preview và danh sách; (3) bản hai cột với các viên màu: "cách bố trí quá tệ; màu quản lý theo theme giống cách IntelliJ quản lý màu syntax; mặc định dùng màu hệ thống". Kèm rule: UI xuất phát từ sự thuận tiện của người dùng — hiểu ngay, dễ thao tác, rõ các bước.

Người dùng đã quen trang Editor › Color Scheme của IntelliJ: chọn scheme, chọn thành phần trong danh sách (hoặc bấm vào preview), bên phải là "Inherit values from" và ô Foreground, bên dưới là preview. Bản này theo đúng bố cục đó:

- **Scheme** ở trên cùng: **Auto — IDE theme (Light now)** (mặc định: editor theo theme của IDE, hộp thoại hiện bộ màu tương ứng) / Light / Dark (cố định một bộ màu, bất kể theme của IDE). Bản đầu chỉ có Light/Dark; chủ dự án chỉ ra thiếu chế độ auto theo theme của IDE. Dòng chữ bên cạnh nói rõ editor đang dùng bộ nào. Màu được giữ riêng cho từng scheme.
- **Trái**: 10 thành phần của file bằng lời người viết spec, mỗi dòng có ô màu hiện tại; chấm xanh đánh dấu thành phần đã có màu riêng trong scheme đang xem.
- **Phải**: tên thành phần; ô **Inherit from the IDE's colour scheme: <tên màu>** (mặc định bật — "dùng màu hệ thống"); **Foreground** với bảng chọn màu và ô `#rrggbb`, chỉ mở khi bỏ Inherit, bắt đầu từ chính màu của IDE.
- **Dưới**: preview một specification trên nền editor của scheme đang xem; bấm vào chữ để chọn thành phần; thành phần đang chọn được tô nền.
- Đổi là thấy ngay trong preview và lưu ngay; **Reset all to the IDE's colours** đưa tất cả về kế thừa.
- Mở từ nơi người dùng đang nhìn màu: chuột phải trong editor › Gauge › Syntax Colours…, hoặc Find Action.

Cách vẽ trong editor và giới hạn của IDE (đã thử trong cửa sổ thật):
- Thành phần kế thừa: plugin chỉ đưa "loại" (Keyword, String…), IDE tô theo bảng màu đang dùng.
- Thành phần có màu riêng trong theme hiện tại: plugin vẽ màu đó bằng decoration của editor và không đưa "loại" cho đoạn ấy (IDE vẽ màu của bảng màu ở lớp trong, sẽ che màu riêng — đã thấy trong lần chạy đầu). Kiểu chữ nghiêng của Comment mất khi Comment có màu riêng.
- `syntax-decorations` (API 1.20, có cặp màu sáng/tối) không dùng được: IDE chỉ hỏi khi editor có cây cú pháp của riêng nó, mà file Gauge do plugin tô.
- IDE không cho mã của plugin biết theme, chỉ trang web của plugin thấy. Bản đầu dựa vào hộp thoại để báo theme; chủ dự án yêu cầu màu tự điều chỉnh theo theme của IDE. Nay có một overlay không vẽ gì, cho mọi cú bấm đi qua (`web/theme`), luôn nằm trong cửa sổ và báo theme lúc mở và mỗi lần đổi; plugin vẽ lại ngay các file đang mở. Để đổi theme thấy ngay mà không cần sửa file, thành phần có màu riêng (ở bất kỳ scheme nào) không nhận "loại" ở cả hai theme; ở scheme chưa đặt màu, nó được vẽ theo bảng màu mặc định cùng loại của IDE. Bằng chứng: `colours-dark-ide` (IDE mở với theme tối, không mở trang nào của plugin, heading có màu đặt cho Dark).
- IDE không cho plugin yêu cầu tô lại: file đang mở nhận thay đổi từ lần sửa kế tiếp.
- Trang của plugin không đọc được bảng màu đang dùng: màu kế thừa trong preview vẽ theo bảng màu sáng/tối mặc định của IDE.
- Trang Settings của plugin là biểu mẫu do IDE vẽ, không nhúng được preview, và nút trên đó không mở được hộp thoại khi Settings là cửa sổ riêng — vì vậy đây là hộp thoại, không phải tab trong Settings.

Bằng chứng: desktop D25 (`colours-dialog`, `colours-dialog-chosen`, `colours-editor`, `colours-dialog-reset`, `colours-editor-reset`); unit `a_colour_of_the_user_marks_the_part`, `the_example_has_every_part`, `the_page_of_the_colours_gives_a_part_a_colour_and_resets`.

## 35. Màu mặc định, hộp thoại và preview làm lại ("theme đang khá xấu")

Chủ dự án xem ảnh và nói theme đang dùng khá xấu; hỏi lại thì cả ba phần: màu mặc định trong editor, giao diện hộp thoại, màu trong preview.

**Màu mặc định.** Trước: heading của specification màu annotation (vàng ô-liu), dấu `*` và `tags:` màu keyword, tag màu tag (trùng keyword ở theme sáng), đầu bảng màu annotation — nhiều màu cạnh tranh, dấu câu nổi hơn chữ. Nay một file đọc như một tài liệu:
- Heading của specification: Keyword (màu mạnh nhất của scheme); scenario/concept: Function.
- Dữ liệu có màu: chữ trong ngoặc kép là String, `<tên>` là Property, đầu bảng cũng Property (vì chính nó cấp giá trị cho `<tên>`), tag là Annotation, tham số file là Built-in.
- Thứ chỉ tạo cấu trúc (dấu `*`, `tags:`, `|` và đường kẻ bảng) dùng màu Punctuation — lặng, để chữ của step là thứ được đọc.
- Comment: Comment.

**Hộp thoại.** Hai cột: trái là danh sách Elements (ô màu, tên, bên phải ghi đang kế thừa màu nào của IDE hoặc mã màu riêng); phải là thẻ màu của thành phần đang chọn (Inherit, Foreground) và preview ngay dưới. Scheme là thanh chọn ba nấc phía trên. Bỏ các đoạn chú thích dài; mỗi vùng chỉ còn một dòng nhãn.

**Preview.** Nền và màu chữ của editor trong scheme đang xem (sáng/tối mặc định của IDE), số dòng mờ như gutter, phông và giãn dòng của editor; comment nghiêng ở scheme sáng như IDE.

Bằng chứng: `colours-dialog`, `colours-dialog-chosen`, `colours-editor-reset` (D25), và các cảnh màu của editor.

## 36. Edit Table: sửa bảng dưới dạng lưới

Người dùng yêu cầu: "thêm chức năng có thể edit table markdown khi hover vào table sẽ hiện tooltip cho phép mở cửa sổ edit table."

**Kịch bản.** Người viết spec có một bảng dữ liệu (của spec, của scenario, của một step, hoặc trong concept). Họ muốn đổi một ô, thêm một hàng, thêm một cột. Gõ dưới dạng văn bản thì mỗi lần đổi độ dài một ô phải căn lại mọi dấu `|`.

**Thao tác thật.**

| Bước | Người dùng làm | Thấy gì |
| --- | --- | --- |
| 1 | Nhìn bảng. | Ở lề trái, tại dòng đầu của bảng, có nút hình bảng (tooltip *Edit Table*), luôn hiện. Bảng của specification còn có dòng **Edit Table** ngay phía trên (như *Debug  Run* phía trên scenario). Bảng của một step không có dòng đó: IDE vẽ mọi lens nằm sau một dãy step lên trên step đầu tiên, sai chỗ (xem §37). |
| 2 | Bấm nút đó (hoặc dòng **Edit Table**). | Hộp thoại *Edit Table*: tên file, dòng của bảng, kích thước ("2 columns × 2 rows"); lưới chiếm hết chiều rộng, hàng tên cột (đậm, nền khác) rồi các hàng dữ liệu có số thứ tự. |
| 3 | Bấm vào ô và gõ. Tab sang ô kế, Enter xuống ô dưới; ở ô cuối cả hai tạo hàng mới. | Ô đang gõ có viền màu nhấn; hàng và cột của nó được tô nhạt. Chân hộp thoại: "Changes not written to the file yet". |
| 4 | Thêm hàng: **+ Add row** ngay dưới lưới. Thêm cột: **+** ngay bên phải cột cuối. | Hàng/cột mới hiện đúng chỗ vừa bấm; con trỏ vào tên cột mới. |
| 5 | Việc của MỘT hàng: bấm tay nắm **⋮** ở số của hàng đó. Việc của MỘT cột: bấm **⋮** trong ô tên cột đó. Hoặc chuột phải vào một ô (menu của cả hàng lẫn cột của ô). | Menu: Insert above/below, Duplicate, Move up/down, Delete row — Insert left/right, Move left/right, Delete column. Mục không dùng được thì mờ; mục xoá màu đỏ, nằm cuối. |
| 6 | Làm nhầm: **Undo** (Ctrl+Z), nhiều bước; **Redo** (Ctrl+Y). | Lưới về như trước, con trỏ về ô cũ. |
| 7 | Có lỗi (cột chưa có tên, hai cột trùng tên, ô chứa `\|`). | Ô sai viền đỏ; chân hộp thoại nói lỗi bằng chữ đỏ, bấm vào đó là tới ô sai; Apply tắt. |
| 8 | **Apply** (Ctrl+Enter). | Hộp thoại đóng, bảng trong file là lưới, căn cột như `gauge format`. |
| 9 | **Cancel** / Esc khi đã sửa. | Không đóng ngay: "Discard the changes to this table?" — **Keep editing** / **Discard**. Chưa sửa gì thì đóng luôn. |

Lối vào khác: Alt+Enter khi con trỏ ở trong bảng › *Edit Table…*; chuột phải › *Gauge* › *Edit Table…*; Find Action "Gauge: Edit Table…". Dán các ô copy từ bảng tính (văn bản ngăn bằng tab) điền vào lưới từ ô đang gõ.

**Giới hạn của IDE và lựa chọn.**

- **Vì sao không phải tooltip.** Yêu cầu đầu là "hover vào table sẽ hiện tooltip cho phép mở cửa sổ edit". Tooltip của plugin chỉ là Markdown, link trong đó chỉ mở file hoặc trang web. Tooltip có nút là tooltip của một *ghi chú* (diagnostic), do IDE tự dựng: nó luôn có link **More actions…**, và chỉ thêm link của chính hành động khi ghi chú từ mức *weak warning* trở lên. Bản đầu dùng mức *hint*: tooltip chỉ có More actions… (hai lần bấm), câu chữ dài, mỗi bảng thành một dòng "info" trong Problems — người dùng: "quá rườm rà, tại sao phải thêm more". Thử mức *weak warning* trong cửa sổ thật: có link **Edit Table…** trực tiếp, nhưng mỗi bảng bị đếm là một cảnh báo (dấu ✓ của file thành "⚠ 1"), bảng bị gạch chấm, có vạch trên thanh cuộn. Người dùng chọn dòng **Edit Table** phía trên bảng (code lens): một lần bấm, thấy ngay không cần rê chuột, không ghi gì vào Problems, file giữ dấu ✓. Không còn tooltip nào trên bảng.
- Hành động của editor không được mở hộp thoại trực tiếp ("can only ask the user from a command or event"); plugin mở nó ở sự kiện kế tiếp mà nó tự xin. (Áp dụng cho lối Alt+Enter.) Đo trong cửa sổ thật: 357 ms từ lúc chọn đến lúc hộp thoại hiện.
- Một ô không chứa được `|` hay xuống dòng; tên cột không được trống hay trùng. Lưới tối đa 50 cột, 2.000 hàng.
- File đổi trong lúc hộp thoại mở (bảng không còn như lúc mở): Apply từ chối và nói lý do, không ghi đè.
- Nút ✕ của khung hộp thoại là của IDE: nó đóng mà trang không hỏi lại được.

**Thiết kế lại (người dùng: "quá tệ, không thuận tiện, không dùng nguyên tắc thiết kế cơ bản nào").** Bản đầu có hai dãy mười nút chữ phía trên lưới, tác động lên "hàng/cột của ô đang có con trỏ". Cái sai, theo từng nguyên tắc:

| Nguyên tắc | Bản đầu | Bản này |
| --- | --- | --- |
| Gần nhau thì liên quan (proximity) | Nút ở trên, thứ bị đổi ở dưới; phải đọc dòng "Caret: row 2…" mới biết nút tác động lên đâu. | Điều khiển nằm trên chính thứ nó đổi: ⋮ trên từng hàng, từng cột; + ở mép nơi hàng/cột mới sẽ hiện. |
| Thao tác trực tiếp | Hai bước: đặt con trỏ vào ô, rồi tìm nút. | Một chỗ: bấm ngay hàng/cột muốn đổi (hoặc chuột phải vào ô). |
| Ít lựa chọn trước mắt (Hick) | 10 nút + 2 nhãn luôn hiện. | Lưới là chính; các việc ít dùng nằm trong menu, chia nhóm, có phím tắt bên cạnh. |
| Thứ bậc thị giác | Nút, lưới, chú thích cùng trọng lượng; lưới chỉ chiếm một góc. | Lưới chiếm trọn chiều rộng; một nút chính (Apply, màu nhấn); đỏ chỉ dùng cho lỗi và xoá. |
| Tha thứ lỗi | Không Undo; Cancel bỏ hết không hỏi. | Undo/Redo nhiều bước; Cancel hỏi lại khi có thay đổi. |
| Phản hồi và trạng thái | Chỉ một dòng đếm cột/hàng. | Biết đã sửa hay chưa; ô sai được đánh dấu tại chỗ, thông báo dẫn tới ô. |
| Nhất quán | Khoảng cách, bo góc tuỳ tiện. | Khoảng cách theo bước 4 px, một bán kính bo, màu lấy từ theme của IDE; menu, phím (Tab/Enter/Ctrl+Z) như bảng tính và IDE. |

**Đánh giá lại từ góc người dùng** (cảnh D26, ảnh `table-edit-*`, 25 kiểm tra trong cửa sổ OpenIDEA thật):

- *Nhìn là hiểu?* Lưới giống bảng tính; ⋮ trên cột luôn thấy (mờ), trên hàng hiện khi rê chuột hoặc con trỏ ở hàng đó; + có viền nét đứt ở hai mép.
- *Ít thao tác?* Sửa ô: 1 bấm + gõ. Thêm hàng: Tab/Enter ở ô cuối, hoặc 1 bấm. Thêm cột cuối: 1 bấm. Chèn/chuyển/xoá: 2 bấm (⋮ rồi mục), hoặc Alt+mũi tên để chuyển.
- *Rõ bước?* Trạng thái ở chân trái, lối ra ở chân phải, nút chính cuối cùng; lỗi nói phải làm gì ("Column 3 needs a name.").
- *Còn yếu:* tay nắm ⋮ của hàng không thấy khi chưa rê chuột tới (đổi lại lưới bớt rối); chưa kéo-thả để đổi thứ tự; chưa chọn nhiều ô; nút ✕ của khung không hỏi lại; dòng **Edit Table** chiếm một dòng phía trên mỗi bảng.

## 37. Special parameter: file dữ liệu của step (`<table:…>`, `<file:…>`)

Người dùng yêu cầu: "lập phương án hỗ trợ cho special parameters của gauge", rồi "triển khai. thử và điều chỉnh theo góc độ người dùng dễ thao tác".

**Kịch bản.** Một step lấy dữ liệu từ file: `* Sign in as <table:users.csv>` hoặc `* The greeting reads <file:mail.txt>`. Người đọc spec muốn biết step nhận gì; người viết muốn đổi một giá trị trong CSV; có khi file chưa có, có khi Gauge từ chối file. Trước đây mỗi việc đều phải rời spec đi tìm file trong cây dự án, và CSV phải sửa dạng văn bản (tự lo dấu phẩy, dấu nháy).

**Đối chiếu với Gauge thật trước** (`gauge validate` trên một dự án Java, Gauge 1.6.44): đường dẫn tính từ `gauge_data_dir`; bắt đầu bằng `/` là tuyệt đối; file thiếu, CSV có hàng lệch số giá trị, dấu nháy sai chỗ đều cho cùng một câu "Dynamic parameter <table:x.csv> could not be resolved", không nói lý do; tên cột không bị cắt khoảng trắng; dòng `#` là chú thích. Plugin đã sai ở bốn chỗ (xem `docs/REGRESSIONS.md`), nay đọc đúng như Gauge.

**Thao tác thật** (desktop D27, ảnh trong `docs/desktop-ide/`).

| Bước | Người dùng làm | Thấy gì |
| --- | --- | --- |
| 1 | Mở spec. | Sau mỗi step có file: chữ mờ ghi file chứa gì (`2 columns × 2 rows`, `2 lines`, `file not found`, `… · Gauge cannot read it`). Ở lề trái của dòng đó: nút bảng (CSV) hoặc nút văn bản. |
| 2 | Rê chuột vào tham số bị gạch đỏ. | Câu của Gauge kèm lý do: file được tìm ở đâu (đường dẫn đầy đủ), hoặc "row 2 has 1 value for 2 columns". |
| 3 | Bấm **Edit users.csv** ở dòng chữ phía trên các step (hoặc nút ở lề, tooltip *Edit Table: users.csv*). | Hộp thoại Edit Table mở file CSV dạng lưới, ghi rõ "CSV file" và đường dẫn. Sửa như bảng thường; dấu `\|` là ký tự thường. |
| 4 | **Apply**. | File được ghi theo `csv_delimiter`, giá trị có dấu phẩy được đặt trong nháy; chữ sau step đổi theo (`2 columns × 3 rows`). |
| 5 | Ở step có file chưa tồn tại: bấm nút (tooltip *Create members.csv*) hoặc **Alt+Enter** › *Create members.csv…*. | Lưới trống, ghi chú "does not exist yet: Apply creates it", nút chính là **Create file** (tắt cho đến khi cột có tên). Tạo xong: gạch đỏ tự mất, không cần gõ gì vào spec. |
| 6 | Ở step có CSV bị Gauge từ chối: bấm nút. | Hộp thoại nói vì sao Gauge không đọc được, ô thiếu hiện là ô trống; Apply ghi lại file đúng dạng. |
| 7 | Bấm nút văn bản (*Open mail.txt*). | File mở trong editor. |

**Điều chỉnh sau khi thử trong cửa sổ thật.**

- Bản đầu đặt một dòng lens phía trên mỗi step (*Edit Table: users.csv · 2 columns × 2 rows*). Trong cửa sổ thật, IDE dồn cả bốn dòng lên trên step đầu tiên, xếp theo bảng chữ cái: không biết dòng nào của step nào. Nguyên nhân: IDE coi các dòng `* …` phía trên là chú thích của khai báo và vẽ lens phía trên chúng. Đổi sang nút ở lề + chữ sau dòng: đúng dòng, không chiếm thêm dòng nào, hai file trên một dòng vẫn nói được.
- Chữ sau dòng ban đầu lặp lại tên file (`users.csv: 2 columns…`) ngay sau `<table:users.csv>`: bỏ tên khi dòng chỉ có một file.
- Sau khi tạo file, gạch đỏ vẫn còn cho đến khi gõ vào spec: sửa (plugin tự công bố lại lỗi khi file dữ liệu đổi).

**Đánh giá lại từ góc nhìn người dùng.** Nhìn một lần biết step nhận gì; một lần bấm tới file; lỗi nói được phải làm gì và tự mất khi xong. Điểm còn yếu: nút ở lề nhỏ (phải biết rê chuột xem tooltip lần đầu); dòng có hai file chỉ có nút cho file đầu (file thứ hai qua Alt+Enter); file nằm ngoài dự án không xem/sửa được; giá trị CSV nhiều dòng chưa sửa được trong lưới; chưa có: tạo CSV từ gợi ý khi gõ, chuyển bảng ↔ CSV, tìm nơi dùng một file dữ liệu.

**Điều chỉnh lần hai** (phản hồi: "vẫn còn khó hiểu với người dùng phổ thông", chỗ được chọn: nút nhỏ ở lề trái). Biểu tượng ở lề không có chữ: phải rê chuột mới biết để làm gì. Thêm chỗ bấm có chữ: **Edit users.csv**, **Open mail.txt**, **Create members.csv**, **Edit table of “Sign in each of”**. Vì IDE vẽ mọi lens của một dãy step lên trên step đầu tiên, các chữ này nằm thành một dòng ngay dưới tiêu đề scenario, và mỗi chữ tự nói nó mở gì (tên file, hoặc tên step có bảng). Nút ở lề được giữ để chỉ đúng dòng. Điểm còn yếu: chữ không nằm đúng dòng của step (giới hạn của IDE — muốn đúng dòng cần IDE đổi cách đặt lens với dòng bắt đầu bằng `*`); IDE xếp các chữ theo bảng chữ cái, không theo thứ tự step.
