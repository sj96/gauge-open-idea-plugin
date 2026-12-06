# Gauge for OpenIDEA

Plugin hỗ trợ [Gauge](https://gauge.org) – test framework viết specification bằng Markdown –
cho [OpenIDEA](https://openidea.sh). Plugin là một WebAssembly component viết bằng Rust, chạy
trong sandbox của IDE; không cần Gauge language server.

*English summary below.*

- Yêu cầu: OpenIDEA **0.1.57** trở lên (plugin API 1.20) và lệnh `gauge` có trong `PATH`.
- Một dự án Gauge là thư mục có `manifest.json` (có trường `Language`). Dự án Gauge nằm trong
  thư mục con của dự án IDE cũng được nhận.

## Tính năng

### Soạn thảo

| Tính năng | Chi tiết |
| --- | --- |
| Ngôn ngữ | `.spec` (Gauge Specification), `.cpt` (Gauge Concept); file `.md` nằm trong thư mục specs cũng được coi là specification (`gauge_spec_file_extensions`). |
| Tô màu cú pháp | Heading, scenario, step, tham số tĩnh `"…"`, tham số động `<…>`, tham số đặc biệt `<file:…>` / `<table:…>`, tag, bảng dữ liệu, `table: file.csv`, tear down `___`, chuỗi nhiều dòng `"""`. |
| Structure, gập mã | Specification → scenario; concept; bảng; khối `"""`; tear down. |
| Gợi ý (completion) | Step đã có cài đặt, concept, step đang được dùng ở spec khác; tham số động theo cột bảng dữ liệu / tham số concept; `file:` và `table:` kèm đường dẫn file; tag; property trong `env/*/*.properties` (kèm mô tả, giá trị mặc định, đánh dấu *thử nghiệm*). Snippet cho spec, scenario, bảng, tear down… |
| Báo lỗi | Lỗi cú pháp giống `gauge validate` (không có heading, scenario trùng tên, header bảng trùng hoặc trống, tham số động không có trong bảng, file dữ liệu không tồn tại…), step chưa có cài đặt, step có nhiều cài đặt, concept trùng, concept tham chiếu vòng, concept chưa được dùng. |
| Quick fix | Tạo cài đặt step (Java, Kotlin, C#, JavaScript, TypeScript, Python, Ruby, Go), tạo concept, **Extract concept** từ các step đang chọn. |
| Step trong thư viện | Ngoài việc quét mã nguồn, plugin **hỏi chính runner của Gauge** (`gauge daemon --lsp`) danh sách step nó có. Step được cài đặt trong một dependency (ví dụ jar dùng chung của nhóm trong dự án Maven) không còn bị báo "chưa có cài đặt", có dấu *Implemented in a library* ở lề, hover nói rõ nguồn, và được gợi ý khi gõ (nhãn *Library*) kể cả khi chưa spec nào dùng. Với dự án Maven của runner Java, plugin gọi `mvn test-compile dependency:copy-dependencies` để chuẩn bị classpath (`target/gauge-openidea/…`) và các lần chạy từ IDE cũng dùng classpath đó. Từ bản 0.8 plugin còn **đọc thẳng annotation `@Step` trong các jar** mà dự án Maven phụ thuộc, ngay khi plugin khởi động (cùng IDE, trước khi mở spec): step hiện đúng như tác giả thư viện viết (`Open the shop as <user>`, không phụ thuộc giá trị đang dùng trong spec), hover nêu class, method và jar, và **Ctrl+click / dấu ở lề mở mã nguồn của thư viện** (Maven giải nén sources jar của đúng những jar có step vào `target/gauge-openidea/…-sources`; nếu thư viện là một module trong cùng dự án IDE thì mở file của module đó). Từ bản 0.9, điều đó có cho **mọi ngôn ngữ Gauge có runner**: plugin hỏi runner *những file nó thật sự đọc để tìm step* và đọc chúng như file step của dự án, dù nằm ở đâu — package trong `node_modules` hoặc thư mục dùng chung mà `STEP_IMPL_DIR` trỏ tới (JavaScript, TypeScript, Python), file được link vào `step_implementations` (Ruby); với **Go** (runner không hỏi được) plugin lần theo các package mà file step import (module, `vendor/`, module được `replace` bằng thư mục trong `go.mod`); với **C#** là mã nguồn của các project được `ProjectReference`; dự án **Gradle** của runner Java được như Maven. Đúng như Gauge: step nằm trong file chỉ được `require`/`import` **không** phải là step, nên vẫn bị báo thiếu. Lệnh **Gauge: Reload Steps from the Runner** hỏi lại ngay; cài đặt *Ask the runner for its steps* để tắt. |
| Điều hướng | Go to Definition từ step tới cài đặt / concept, từ `<tham số>` tới cột bảng hoặc tham số concept, từ `<file:…>` tới file; marker ở lề; hover xem cài đặt hoặc nội dung concept; hover lên `<table:…>`, `<file:…>` hoặc dòng `table: file.csv` xem ngay các dòng đầu của bảng / file; tô sáng các chỗ dùng cùng step / tham số; link tới file dữ liệu. |
| Find Usages, Rename | Qua chỉ mục toàn dự án của IDE: hoạt động cả trong file mã nguồn cài đặt step. Đổi tên từng phần chữ của step đồng thời ở mọi nơi dùng và nơi định nghĩa; đổi tên tham số concept, cột bảng, tag. Lệnh **Gauge: Rename Step…** gọi `gauge refactor`. |
| Format | Giống `gauge format` (căn bảng, chuẩn hoá heading, tag, dòng trống). Chọn trong *Settings › Editor › Code Style › Formatter › Plugin Formatters*, hoặc dùng lệnh **Gauge: Format Specification**. |

### Chạy và theo dõi kết quả

- Nút chạy ở lề và code lens **Run / Debug** trên specification và từng scenario.
- Cấu hình chạy có sẵn: tất cả specification, chạy song song, chạy lại scenario lỗi
  (`--failed`), lặp lại lần chạy trước (`--repeat`), debug, validate.
- Kết quả hiển thị trong **cây test** của IDE (specification → scenario, thời gian, thông báo
  lỗi, vị trí lỗi, output), đọc từ chính log mà `gauge run --simple-console --verbose` in ra: console
  hiện **log dạng message** (heading, step, dòng in của step, `Failed Step` / `Error Message`), không
  phải JSON. Scenario chạy
  theo bảng dữ liệu hiện từng dòng. Hỗ trợ **Rerun Failed Tests** và chạy lại từng mục.
- **Chuột phải trong Project view (hoặc trên tab editor) › Run Gauge Specifications / Debug Gauge
  Specifications**: chạy mọi thứ đang chọn — một thư mục, hoặc nhiều file / thư mục chọn bằng
  Ctrl/Shift+click — thành **một lần chạy của IDE** (tab trong Run tool window, cây test, Rerun,
  Stop, Rerun Failed). Mục đã chọn không phải specification bị bỏ qua và được báo; file nằm
  trong thư mục cũng được chọn không bị chạy hai lần.
- **Tên tab của lần chạy**: IDE đặt tên tab theo run configuration, nên mỗi specification và
  mỗi thư mục chứa spec có một configuration riêng (*Gauge: checkout.spec*, *Gauge: specs/orders*;
  hai file trùng tên thì kèm thư mục: *Gauge: login.spec (specs/account)*). Chạy một file hoặc
  một thư mục — từ lề, cây Gauge, preview, mind map hay Project view — thì tab mang tên đó.
  Các configuration này dùng đúng tuỳ chọn đã lưu cho *Gauge: Specifications* trong Edit
  Configurations. Chạy nhiều mục cùng lúc, chạy một scenario, và Debug vẫn dùng configuration
  chung. IDE dùng lại tab của lần chạy đã xong; muốn giữ để so sánh thì ghim tab (Pin Tab).
- **Console**: output của mỗi test là từng dòng Gauge in ra, không thụt đầu dòng, không dòng
  trống chen giữa. Tự cuộn (**Scroll to End**) và ngắt dòng (**Soft-Wrap**) là hai công tắc của
  chính Run tool window (Soft-Wrap cũng ở *Settings › Console › Use soft wraps*); IDE không cho
  plugin bật thay người dùng.
- Lệnh: chạy theo tag, chạy với môi trường, mở báo cáo HTML, validate,
  cài plugin còn thiếu, khởi tạo dự án (`gauge init`), xem phiên bản.
- Tool window **Gauge**: cây **thư mục → specification → scenario**. Mỗi specification hiện
  heading kèm tên file bên cạnh, nên hai spec trùng tên (ví dụ hai file `# Login` ở
  `specs/account` và `specs/admin`) vẫn phân biệt được; thư mục chỉ chứa một thư mục con được
  gộp một dòng. Bấm để mở, chuột phải để chạy / debug (cả thư mục).
- **Run Anything**: gõ `gauge …`; trường Arguments của cấu hình chạy có gợi ý cờ lệnh, spec, tag.
- Debug: runner .NET, JavaScript/TypeScript, Python, Go được IDE tự attach debugger; với
  Java, Kotlin, Ruby runner chờ remote debugger ở cổng cấu hình (mặc định 5005).

### Run options — trong Run › Edit Configurations… của IDE

Tuỳ chọn của `gauge run` là **đối số của run configuration** mà IDE quản lý, không phải một
cửa sổ riêng của plugin. Mở **Run › Edit Configurations…**, chọn một cấu hình *Gauge: …*:
plugin thêm vào đó một form thay cho việc gõ tay ô Arguments.

- Form ngắn, mỗi tuỳ chọn một dòng (tên + cờ của Gauge CLI bên trái, ô nhập bên phải). Luôn
  hiện ba thứ hay dùng: `--env` (nhiều môi trường, theo thứ tự bấm), `--tags`, `--parallel` / `-n`.
- **More options** (gập sẵn, tự mở khi cấu hình đang dùng một trong số đó, kèm số mục đã đặt):
  `--table-rows`, `--scenario`, `--strategy`, `--group`, `--only`, `--max-retries-count`,
  `--retry-only`, `--sort`, `--random-seed`, `--log-level`, `--fail-safe`, `--install-plugins`, và
  ô *More arguments* cho mọi cờ khác (cờ form không có ô vẫn được giữ nguyên).
- Môi trường và tag của dự án được đưa ra để bấm chọn. **Dòng lệnh** `gauge run …` cập nhật theo
  từng phím gõ và có nút Copy.
- Giá trị sai (ví dụ rows `1..3`) được báo ngay tại ô, không đưa vào lệnh, và IDE khoá OK / Run
  cho tới khi sửa.
- OK / Apply: IDE lưu cấu hình (`.openidea/run.toml`, chia sẻ được qua git). Mọi lần chạy cùng
  loại — nút ▶ ở lề, cây Gauge, preview, mind map, lệnh Run — dùng cấu hình đó; thứ một lần chạy
  tự chọn (dòng dữ liệu bấm ở preview, tag lọc ở mind map) được thêm phía sau và thắng.
- *Gauge: Failed Scenarios* / *Repeat Last Run* không có tuỳ chọn (Gauge không cho phép), form
  nói rõ điều đó. Ảnh từng bước: `docs/run-options/` (trang) và `docs/desktop-ide/` (trong IDE thật).

### Preview theo dữ liệu (data driven)

File `.spec` có hai chế độ: **code** (mặc định — mở file là vào trình soạn thảo) và
**preview**. Chuyển qua lại:

| Muốn | Thao tác |
| --- | --- |
| Code → preview bên cạnh code | Nút **Gauge: Preview Specification** trên thanh tab của editor, `Ctrl+Alt+P` (`⌘⌥P`), hoặc chuột phải › Gauge. Tool window **Gauge Preview** mở bên phải và đi theo spec đang được focus; gõ trong code là preview cập nhật. |
| Preview → code | Bấm vào code (vẫn nằm bên cạnh), bấm tên file / số dòng / tên scenario trên preview để nhảy tới đúng chỗ, hoặc ẩn tool window. |
| Preview riêng một tab (toàn màn hình) | Chuột phải file hoặc tab › **Open With › Gauge Preview**. Công tắc **Code \| Preview** ở góc trái đưa về lại code. |

- **Chuyển qua lại giữa các dòng dữ liệu**: specification có bảng dữ liệu (bảng viết trong file
  hoặc `table: file.csv`) thì có thanh `‹ Row n / N ›` luôn nằm trên cùng dù đã cuộn xuống, kèm
  nguồn bảng, kích thước, **▶ Row n** và **▶ All**. Bảng được hiện **một kiểu tại một thời
  điểm**, không bao giờ cả hai: mặc định là **dòng đang chọn** (mọi cột kèm giá trị, ô trống ghi
  *empty*); bấm **▸ All rows** thì bảng đầy đủ thay vào chỗ đó (dòng đang chọn được tô, bấm một
  dòng để chọn, có ô lọc), bấm **▾ Chosen row only** để quay lại. Đổi dòng bằng ‹ ›, gõ số dòng,
  hoặc phím ← → / Home / End. Giá trị của dòng đang chọn được điền vào các tham số `<động>` trong
  context step, step của scenario và tear down. Scenario có bảng riêng thì có thanh chọn dòng
  riêng, cùng cách hiện; giá trị của bảng scenario được ưu tiên trước bảng của specification.
- **Cả hai / Giá trị / Tham số**: mặc định mỗi giá trị trong step kèm tên tham số và mang
  màu của cột nó đến từ (cùng màu ở bản ghi và đầu bảng); có thể chỉ xem giá trị, hoặc tên
  tham số như viết trong file. Rê chuột lên một giá trị thì cột nguồn sáng lên; tham số không khớp cột nào được gạch chân cảnh báo.
- **Bảng và file**: bảng CSV lớn có lọc dòng (mũi tên đi qua đúng các dòng khớp), header và cột
  số dòng cố định, mép **›** báo còn cột bị khuất. Bảng của `<table:file.csv>` và nội dung của `<file:path>` hiện sẵn ngay dưới step
  (kể cả khi nằm trong ô của bảng viết kèm step); bấm vào tham số để gập lại; bảng viết kèm step và khối `"""` hiện ngay dưới step, ô `<tên>` trong
  bảng cũng được điền giá trị. CSV đọc theo `csv_delimiter` và `gauge_data_dir`.
- **Concept**: bấm ▸ để mở concept ra các step bên trong, tham số của concept được thay bằng
  đối số của step gọi nó (và tiếp tục điền theo dòng dữ liệu). Nút **Concept** mở / thu tất cả.
- Step chưa có cài đặt được đánh dấu; bấm số dòng, tên scenario, `→ impl`, nhãn *concept* hay
  tên file dữ liệu để nhảy tới đó. **Giữ Ctrl / ⌘ và bấm** vào `<file:…>` / `<table:…>` để mở
  file đó ra sửa — giống trong trình soạn thảo code, nơi Ctrl/⌘+click lên tên file ở
  `table: file.csv`, `<file:…>`, `<table:…>` cũng mở file.
- **▶ Chạy dòng n** chạy specification với đúng dòng đang xem (`gauge run --table-rows n`);
  ▶ ở mỗi scenario chạy scenario đó.

### Mindmap các specification

Tool window **Gauge Mind Map** (lệnh **Gauge: Show Specifications Mind Map**, hoặc nút *Mind
Map* trong tool window Gauge): vẽ **một chiều từ trái sang phải**: dự án, rồi specification, rồi scenario.

- **Tìm theo tên**: ô tìm kiếm khớp tên specification, đường dẫn file hoặc tên scenario, không
  phân biệt hoa thường và dấu tiếng Việt (`dang nhap` tìm ra `Đăng nhập`); phần khớp được tô đậm.
- **Lọc theo tag**: bấm các tag (kèm số scenario); chế độ *Bất kỳ* / *Tất cả*; **Chạy theo tag đã chọn** gọi `gauge run --tags`. Enter trong ô tìm kiếm đi qua từng kết quả. Tag của
  specification được tính cho mọi scenario của nó.
- Bấm để chọn node, bấm đúp (hoặc Enter) để mở file tại đúng dòng, ▶ để chạy specification /
  scenario. Nút tròn cạnh specification để thu / mở các scenario; kéo để di chuyển, Ctrl + lăn
  chuột để thu phóng, *Vừa khung* để xem toàn bộ.
- **Theme ▾**: *IDE theme* (theo màu của IDE), *Colour per specification* (mỗi specification
  và scenario của nó một màu), *Paper*, *Night*, *Outline* (đen trắng để in). Theme được nhớ
  cho lần mở sau và ảnh xuất ra theo đúng theme đang dùng.
- **Export ▾ → PNG image / SVG image**: lưu **toàn bộ** bản đồ đang hiển thị (theo bộ lọc, trạng
  thái thu gọn hiện tại — không chỉ phần trong khung nhìn) thành ảnh qua hộp thoại lưu của IDE.
  PNG nét gấp đôi màn hình để dán vào tài liệu / slide / chat; SVG để phóng to tuỳ ý hoặc chỉnh sửa.

Thiết kế hai màn hình này đi từ kịch bản người dùng: xem [`docs/ux`](docs/ux/README.md).
Bằng chứng thao tác – kết quả – ảnh chụp cho từng tính năng: [`docs/evidence`](docs/evidence/README.md)
(sinh bởi `node tools/visual/run.js`).

### Tính năng thử nghiệm của Gauge

| Tính năng | Cách dùng |
| --- | --- |
| `allow_multiline_step` | Đặt trong `env/default/*.properties`; trình phân tích, tô màu và báo lỗi của plugin tuân theo. |
| `allow_filtered_parallel_execution` | Cài đặt **Tags run in parallel** (`gauge run --only`). |
| `enable_multithreading` | Được gợi ý và mô tả trong file properties. |

### Cho AI agent (MCP)

`gauge_list_specs`, `gauge_list_steps`, `gauge_validate` – đều chỉ đọc.

## Cài đặt

```sh
# Build (cần Rust và target wasm32-wasip2)
rustup target add wasm32-wasip2
cargo build --release --target wasm32-wasip2
cp target/wasm32-wasip2/release/openidea_plugin_gauge.wasm dist/plugin.wasm

# Kiểm tra, đóng gói, cài thử bằng CLI của OpenIDEA
openidea-plugin check .
openidea-plugin pack .
openidea-plugin link .        # cài bản đang phát triển vào IDE
```

`dist/plugin.wasm` đã được commit sẵn nên có thể `openidea-plugin link .` ngay.

### Phát hành (GitHub Actions)

Workflow `.github/workflows/release.yml` chạy khi đẩy một tag `v<phiên bản>`:

```sh
# 1. Sửa version trong plugin.toml và Cargo.toml, thêm đoạn "<phiên bản> — …" vào change-notes
# 2. Commit, đưa lên nhánh chính, rồi:
git tag v0.6.0
git push origin v0.6.0
```

Workflow kiểm tra tag khớp với `version` của `plugin.toml` và `Cargo.toml`, chạy unit test, build
component từ mã nguồn của tag, đóng gói bằng `openidea-plugin pack` (công cụ của bản OpenIDEA mà
plugin build theo), kiểm tra lại gói bằng `openidea-plugin check`, rồi tạo GitHub Release kèm
`sj96.gauge-<phiên bản>.oiplugin`, file `.sha256` và ghi chú lấy từ `change-notes`
(`node tools/release-notes.js <phiên bản>`). Tag có hậu tố (`v0.7.0-rc1`) thành pre-release.

Ký gói là tuỳ chọn: tạo khoá bằng `openidea-plugin keygen sj96.key` và lưu nội dung file vào secret
`PLUGIN_SIGNING_KEY` của repository; không có secret thì gói không ký (IDE cảnh báo khi cài).
Test tích hợp và test trong cửa sổ IDE không chạy trong workflow này (cần build cả OpenIDEA và
Gauge thật): chạy `node tools/test-report.js` trước khi gắn tag.

### Đưa lên kho plugin của OpenIDEA (marketplace)

Marketplace của OpenIDEA liệt kê plugin cộng đồng qua kho
[l0ng-ai/openidea-plugins](https://github.com/l0ng-ai/openidea-plugins): mỗi phiên bản là một pull
request ghi URL của gói đã phát hành và SHA-256 của nó; gói phải được ký. Thiết lập một lần:

1. Tạo khoá của publisher và giữ bí mật file: `openidea-plugin keygen sj96.key` (lệnh in ra public key).
2. Lưu nội dung `sj96.key` vào secret **`PLUGIN_SIGNING_KEY`** của repository
   (Settings › Secrets and variables › Actions).
3. Tạo một token của tài khoản GitHub sở hữu publisher, có quyền ghi vào fork của kho plugin và mở
   pull request (classic token: scope `public_repo`), lưu vào secret **`REGISTRY_TOKEN`**.

Từ đó mỗi tag `v<phiên bản>` (không phải pre-release): job `registry` của workflow tải lại gói từ
release, đối chiếu SHA-256, fork / đồng bộ kho plugin, thêm bảng `[[versions]]` vào
`plugins/sj96.gauge.toml` (lần đầu tạo cả `publishers/sj96.toml` với public key lấy từ chữ ký của
gói) rồi mở pull request. Maintainer của kho duyệt và merge; lần đầu (publisher mới, plugin mới) họ
xem mã nguồn và các quyền plugin xin. Sau khi merge, plugin xuất hiện trong
**Settings › Plugins › Marketplace** trong vòng khoảng một giờ.

Không có `REGISTRY_TOKEN` thì release vẫn được tạo, phần ghi chú của release có sẵn đoạn
`[[versions]]` để tự mở pull request. Không có `PLUGIN_SIGNING_KEY` thì gói không ký và không được
đưa lên kho. Tự tạo các file của kho trên máy: `node tools/registry-entry.js <thư mục kho> --id
sj96.gauge --version … --package <url> --sha256 … --repository <url>`.

Quyền plugin yêu cầu: `project.read`, `editor.read`, `editor.write`, `events`, `storage`,
`process:gauge`; tuỳ chọn `project.write` (tạo file specification / concept mới), `process:mvn`
và `process:gradle` (dự án Maven / Gradle: biên dịch test và chép dependency vào
`target/gauge-openidea` hoặc `build/gauge-openidea` để runner của Gauge thấy step trong thư viện;
không cấp thì plugin chỉ đọc mã nguồn của dự án như trước).

## Cài đặt (Settings › Gauge)

Cổng debug, bật/tắt code lens, kiểu format. Các mục về chạy (môi trường, tag, song song, chạy
lại, thứ tự, mức log, tham số bổ sung) là giá trị khởi đầu của các run configuration *Gauge: …*;
cấu hình đã sửa trong **Run › Edit Configurations…** giữ đối số riêng của nó.

## Phát triển

```sh
cargo test          # unit test, chạy với mock host của SDK
cargo clippy --all-targets
```

| Thư mục | Nội dung |
| --- | --- |
| `src/gauge` | Lexer / parser spec và concept (bám theo parser của Gauge), step value, formatter, bộ quét cài đặt step của 8 ngôn ngữ, properties. |
| `src/project.rs` | Tìm dự án Gauge, catalog step (đọc dần, lưu trong storage, cập nhật theo sự kiện file). |
| `src/editor` | Tô màu, completion, diagnostics, điều hướng, quick fix, document indexer. |
| `src/run.rs` | Cấu hình chạy, đối số ↔ tuỳ chọn của form run configuration. |
| `src/console.rs` | Đọc log của `gauge run` (dạng người đọc) thành cây test. |
| `src/plugin.rs` | Nối các phần trên với API của OpenIDEA: lệnh, view, MCP, Run Anything. |
| `src/preview.rs` | Dữ liệu cho trang preview: step, bảng, dòng dữ liệu, concept đã mở, nội dung file CSV / text. |
| `web/run` | Form của run configuration trong Edit Configurations (`openidea.runConfig`). |
| `web/preview`, `web/mindmap` | Hai trang giao diện (HTML/CSS/JS thuần, không cần build) chạy trong khung sandbox của IDE. |

## Kiểm thử

**Báo cáo tổng hợp: [`docs/TEST-REPORT.md`](docs/TEST-REPORT.md).** Sau mỗi thay đổi, chạy
`node tools/test-report.js` (thêm `--quick` để bỏ qua bộ tích hợp): lệnh build plugin, chạy
mọi bộ test rồi ghi lại file này — tổng số theo từng bộ, từng test đạt/không đạt, nguyên văn
lỗi, và phần *Since the last report* nêu test nào mới thêm, bị bỏ, vừa sửa được hay vừa hỏng
so với lần báo cáo trước (`docs/test-report.json` giữ kết quả để so sánh).

- **Unit test** (`cargo test`): logic của plugin với mock host của SDK.
- **Kiểm thử tích hợp** (`integration/`, xem `integration/README.md`): gói plugin thật
  (`plugin.toml` + `dist/plugin.wasm` + trang web) được cài vào **backend thật của OpenIDEA**
  (v0.1.57) và được điều khiển như IDE làm: cài đặt, editor, tool window và trang web, chạy,
  sự kiện, MCP, giới hạn.
- **Với Gauge thật** (`integration/tests/gauge.rs`, cài bằng `integration/gauge/setup.sh`):
  `gauge` 1.6 + Java runner + **html-report** + **json-report** chạy thật dự án
  `integration/gauge/project`; cây test plugin dựng từ log được đối chiếu với
  `reports/json-report/result.json` (tổng số, từng scenario, scenario lỗi và thông báo lỗi) và
  `reports/html-report/index.html`.
- **Kiểm thử trên cửa sổ OpenIDEA thật** (`integration/desktop/run.js`, ảnh ở
  [`docs/desktop-ide/`](docs/desktop-ide/README.md)): mở ứng dụng desktop OpenIDEA (build từ
  source) trên màn hình ảo, cài gói plugin qua *Install Plugin from Disk…*, rồi thao tác như
  người dùng — mở spec, rê chuột, preview, cây Gauge, **chạy bằng Gauge thật** và đối chiếu
  json-report / html-report, sửa run configuration trong Edit Configurations, mind map và
  export ảnh, gợi ý step — mỗi bước kiểm tra nội dung cửa sổ và chụp một ảnh. Không có gì được
  vẽ lại; chỉ hộp thoại chọn thư mục của hệ điều hành được bỏ qua.
- **Kiểm thử giao diện** (`tools/visual/`): các trang web của plugin trong trình duyệt, có ảnh chụp.

## Giới hạn đã biết

- Cây test được dựng từ log của `gauge run --simple-console --verbose`: không có thời gian
  của từng scenario (log không ghi), và một scenario được tính là đạt khi heading kế tiếp xuất
  hiện. Thêm `--machine-readable` vào *More arguments* sẽ làm cây test trống (form có cảnh báo).
- Cấu hình chạy do người dùng **tự thêm** từ kiểu *Gauge* (dấu +) chạy được và hiện log ở
  console, nhưng không đổ kết quả vào cây test: API 1.20 của OpenIDEA chỉ chuyển output cho
  plugin với các cấu hình *Gauge: …* do plugin cung cấp. Hãy sửa các cấu hình có sẵn.
- "Rerun" từng mục trong cây test dùng đối số từ Settings › Gauge, không đọc được đối số đã sửa
  của cấu hình (plugin không có API đọc cấu hình đang chọn).
- Icon là logo chính thức của Gauge, dựng lại dạng vector từ `Gauge-Logo.png` của repo
  getgauge/gauge (xem `NOTICE`); Gauge không phát hành bộ icon 16px riêng cho spec / concept.
- Cài đặt step được tìm bằng cách quét mã nguồn (annotation `@Step`, `step(...)`, …);
  text ghép từ hằng số hoặc biến không được nhận từ mã nguồn — nhưng nếu runner của Gauge có step
  đó thì plugin biết qua runner (xem *Step trong thư viện*), chỉ là không có chỗ để nhảy tới.
- Step của thư viện:
  - **Java / Kotlin**: đọc từ jar (đúng tên tham số, có class/method, mở được mã nguồn) cho dự
    án **Maven và Gradle**. Mở mã nguồn cần thư viện có **sources jar** (hoặc mã nguồn là một
    module của dự án đang mở); không có thì hover vẫn nêu class, method, jar và nói rõ là không
    có file để mở. Jar lớn hơn 16 MiB không được đọc (giới hạn của IDE). Find Usages từ file
    nguồn của thư viện chưa có.
  - **JavaScript, TypeScript, Python, Ruby**: thư viện là những file runner nói nó đọc
    (`STEP_IMPL_DIR`; với Ruby là `step_implementations`). Đã kiểm với runner thật: step trong
    package chỉ được `require` / `import` không phải step của Gauge — muốn dùng step của một
    package thì thêm thư mục của nó vào `STEP_IMPL_DIR` (ví dụ `tests, node_modules/shared-steps`).
    Danh sách file chỉ có sau khi runner trả lời (vài giây sau khi mở dự án lần đầu; phiên sau
    có ngay).
  - **Go**: daemon của Gauge kết thúc khi được hỏi với runner Go (gauge 1.6, gauge-go 0.5), nên
    plugin không hỏi mà đọc mã nguồn: mọi package của module và các package được import từ
    `vendor/` hoặc từ module được `replace` bằng thư mục. Module nằm trong module cache
    (`~/go/pkg/mod`, ngoài dự án IDE) không đọc được. Vì không có lời của runner, step ghép từ
    biến không được nhận.
  - **C#**: mã nguồn của các project được `ProjectReference`. **Chưa kiểm được với runner thật**
    (máy thử không có .NET SDK); step trong gói NuGet (DLL) không đọc được.
  - File nằm **ngoài dự án đang mở trong IDE** (ví dụ `STEP_IMPL_DIR = ../shared` khi IDE chỉ mở
    thư mục của dự án Gauge) plugin không đọc được: step đó vẫn được biết qua runner (không bị
    báo thiếu) nhưng không có chỗ để nhảy tới, và tên tham số là giá trị ở một chỗ dùng.
  - Dự án Gauge nằm trong **thư mục con** của dự án IDE: mọi tính năng của editor hoạt động,
    nhưng IDE chỉ nạp run configuration của plugin khi `manifest.json` nằm ở gốc dự án IDE, nên
    muốn chạy từ IDE hãy mở chính thư mục của dự án Gauge.
  - Lần đầu tiên plugin thấy một dự án, nó đọc mọi class của mọi jar (một lần; lần sau chỉ đọc
    jar thay đổi) và chờ tối đa 40 giây lúc khởi động; lâu hơn (Maven tải dependency) thì làm
    tiếp ở nền. Những lần sau, kết quả của phiên trước có ngay khi khởi động.
  - Runner được hỏi khi mở dự án, khi `pom.xml` hoặc file cài đặt step thay đổi, và bằng lệnh
    *Reload Steps from the Runner*. Trong lúc chờ câu trả lời đầu tiên của phiên (vài giây; lâu
    hơn khi Maven tải dependency lần đầu) plugin dùng câu trả lời của phiên trước nếu có, nếu
    chưa có thì tạm chưa báo "chưa có cài đặt". Dấu ở lề của file đang mở cập nhật ở lần sửa kế
    tiếp (IDE không có API để plugin yêu cầu vẽ lại).
  - Classpath cho lần **chạy**: IDE đọc run configuration khi mở dự án, nên ở phiên đầu tiên
    (khi `target/gauge-openidea` chưa có) cần mở lại dự án sau khi Maven chuẩn bị xong thì các
    lần chạy mới có classpath. Nếu môi trường của IDE đã có biến `gauge_custom_classpath` thì
    plugin dùng biến đó, không ghi đè.
  - Dependency được chép vào `target/gauge-openidea/<mã của pom>` (vài chục MB); `mvn clean`
    xoá, plugin tạo lại.
- OpenIDEA 1.20 không cho plugin đặt công tắc code/preview *ngay trong một tab* mà mặc định
  là code (kiểu công tắc đó luôn khởi đầu ở chế độ chia đôi), cũng không cho plugin tự ẩn
  tool window hay tự mở tab preview. Vì vậy preview nằm ở tool window bên cạnh code, còn tab
  preview riêng mở qua **Open With**.
- Preview dành cho file `*.spec`, không gắn với specification viết bằng `.md`. Bảng hiển thị tối đa 500 dòng đầu; file dữ liệu lớn hơn
  2 MB không được đọc.
---

## English

Gauge test framework support for OpenIDEA (0.1.57+, plugin API 1.20), as a sandboxed
WebAssembly component written in Rust. No language server is needed.

- **Editing**: `.spec` / `.cpt` languages (and `.md` specifications), highlighting, structure
  and folding, completion (steps, concepts, parameters, data files, tags, environment
  properties), problems as `gauge validate` reports them plus unimplemented / duplicate
  steps and concept problems, quick fixes (generate a step implementation in 8 languages,
  create or extract a concept), go to definition, hover, occurrences, gutter markers,
  formatting compatible with `gauge format`, project-wide Find Usages and Rename through the
  IDE's index (also from implementation source files).
- **Running**: gutter buttons and lenses, run configurations (all, parallel, failed, repeat,
  debug, validate), results in the IDE's test tree from `gauge run --machine-readable`,
  rerun of failed tests, run by tags / environment / folder, HTML report, a Gauge tool
  window, Run Anything (`gauge …`) and argument completion.
- **Data-driven preview**: `.spec` files open as code; the preview is a second mode, beside
  the code (the Preview button of the editor tab bar, `Ctrl+Alt+P`) or alone in a tab (Open
  With › Gauge Preview, with a Code button back). Step through
  the rows of the data table (inline or `table: file.csv`, per specification and per
  scenario) and see the row's values filled into the `<dynamic>` parameters; switch between
  values and parameter names; expand concepts with their arguments; open `<table:…>` /
  `<file:…>` parameters, inline tables and `"""` blocks in place; run the specification on
  the row shown (`--table-rows`).
- **Mind map**: a tool window with the project's specifications and their scenarios as a
  two-level mind map drawn left to right, with colour themes, with search by name (case and accent insensitive), tag filter (any /
  all), open, run, fold, pan and zoom.
- **Permissions, and why**: `project.read` (specifications, concepts, step implementations,
  data files), `editor.read` / `editor.write` (features of the open file, quick fixes, rename),
  `events` (follow files as they change), `storage` (the catalog of steps, the theme of the mind
  map), and `process:gauge` — a high-risk capability: the plugin starts the `gauge` program
  found on the `PATH`, and only that program, to run, debug and validate specifications
  (`gauge run`, `gauge validate`), format and refactor (`gauge format`, `gauge refactor`), and
  for `gauge init`, `gauge install`, `gauge version`. No network access is asked for.
  Optional: `project.write`, to create new specification and concept files; `process:mvn` —
  high-risk too: for a Maven project the plugin runs `mvn -q -B test-compile
  dependency:copy-dependencies` in it, so that Gauge's runner sees the steps of the
  project's dependencies. Without it only the sources of the project are read.
- **Releases**: pushing a tag `v<version>` builds, signs and publishes the package
  (`.github/workflows/release.yml`) and opens the pull request that lists it in OpenIDEA's
  marketplace registry.
- **Steps of libraries**: besides reading the sources, the plugin asks Gauge's own runner
  (`gauge daemon --lsp`) for the steps it has, so a step implemented in a dependency is not
  marked as missing, says where it comes from and is offered in completion. For a Maven
  project of the Java runner, `mvn test-compile dependency:copy-dependencies` prepares a
  short class path (`target/gauge-openidea`), which runs started in the IDE use too (Gradle:
  `build/gauge-openidea`). For the other runners the plugin reads the files the runner says it
  reads (`gauge/getImplFiles`), and for Go the packages the step files import. The
  plugin reads the `@Step` annotations in those jars when it starts, so a step reads as its
  author wrote it (parameter names included), names its class, method and jar, and opens its
  source (unpacked from the sources jar, or found in a module of the project).
- **Experimental Gauge features**: `allow_multiline_step`,
  `allow_filtered_parallel_execution` (`--only`), `enable_multithreading`.
- **MCP tools**: `gauge_list_specs`, `gauge_list_steps`, `gauge_validate`.

Build with `cargo build --release --target wasm32-wasip2`, copy the result to
`dist/plugin.wasm`, then `openidea-plugin check .` and `openidea-plugin link .`.

License: Apache-2.0.
