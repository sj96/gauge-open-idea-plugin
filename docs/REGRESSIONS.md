# Lỗi đã xảy ra và test của từng lỗi

Quy tắc: mỗi lỗi đã xảy ra được sửa kèm một test hỏng nếu lỗi quay lại. Bảng này liệt kê từng lỗi và test tương ứng. Khi sửa một lỗi mới: thêm test, thử bỏ bản sửa để thấy test hỏng, rồi thêm một dòng vào đây.

Nơi đặt test:

- **unit** — `#[test]` trong `src/` (`cargo test --lib`)
- **integration** — `integration/tests/*.rs`, plugin đã đóng gói trong backend thật của OpenIDEA, Gauge thật
- **desktop** — `integration/desktop/run.js`, cửa sổ OpenIDEA thật (cảnh D1…D23); tên là câu chữ của kiểm tra
- **pages** — `tools/visual/run.js`, trang preview và mind map trong trình duyệt

Cột "Đã thử bỏ bản sửa": *có* nghĩa là đã tạm bỏ bản sửa và thấy test hỏng. Để trống nghĩa là test nhắm đúng điều kiện gây lỗi nhưng chưa được thử theo cách đó.

## Chạy và cấu hình chạy

| Lỗi | Phiên bản | Test | Đã thử bỏ bản sửa |
| --- | --- | --- | --- |
| Chạy khi IDE chưa nạp cấu hình chạy: hiện lỗi nội bộ, bấm ở gutter thì không hiện gì | 0.4.2 | unit `a_run_the_ide_has_no_configuration_for_says_what_to_do`; desktop "The plugin explains: reopen the project, then run again" | có (0.9.2: bản sửa chỉ nhận ra câu chữ của IDE, nay nhận cả loại lỗi "not found") |
| File tạo sau khi IDE đọc cấu hình (hoặc dự án chưa đọc xong) không chạy được: "not found" | 0.9.2 | unit `a_file_without_a_run_configuration_of_its_own_is_run_by_the_shared_one` | |
| Tiêu đề trong log không tìm ra file vì dự án chưa được đọc trước khi chạy | 0.5.0 | integration `the_test_tree_of_a_real_run_agrees_with_gauges_reports` | |
| Form cấu hình đo thiếu chiều cao, "More options" bị cắt | 0.6.0 | desktop "After typing … "More options" is still in view, not cut off" | |
| Console của một test có dòng trống, thụt lề, tab | 0.6.0 | unit `reads_the_log_gauge_prints` | |
| Các dòng sau một dòng bảng dữ liệu bị hỏng bị nuốt vào nội dung lỗi | 0.9.1 | unit `the_rows_after_a_row_that_failed_are_tests_too`; integration `tests/gauge.rs` | |
| Chạy từ IDE hỏng: runner Java không có class path của Maven | 0.7.0 | unit `the_class_path_of_a_maven_project_is_short`; integration `tests/maven.rs` | |
| Chạy một file chép tiêu đề của mọi spec | 0.9.2 | unit `a_large_project_answers_with_a_part_of_what_it_knows` (catalog của một file có 1 spec) | |
| Hộp "Run with tags" ghép mọi tag của dự án | 0.9.2 | unit, cùng test (30 tag trong dòng nhắc) | |

## Step của thư viện và runner

| Lỗi | Phiên bản | Test | Đã thử bỏ bản sửa |
| --- | --- | --- | --- |
| Step của dependency bị báo chưa có implementation | 0.7.0 | integration `steps_of_a_maven_dependency_are_known_from_gauges_runner`; unit `a_step_only_the_runner_has_is_a_step_of_a_library` | |
| Runner đang nạp trả lời thiếu, step bị báo thiếu nhầm | 0.7.0 | unit `asks_gauge_for_its_steps_and_for_the_steps_without_implementation` | |
| Step của thư viện mang giá trị của nơi dùng (`<An>`) thay vì `<user>` | 0.8.0 | unit `a_step_read_from_a_jar_reads_as_its_author_wrote_it_and_opens_its_source` | |
| Không mở được mã nguồn của step thư viện | 0.8.0 | integration `tests/maven.rs`; desktop "The caret is on the implementation" | |
| Thư viện chỉ được đọc khi mở một spec | 0.8.0 | integration `the_libraries_are_asked_for_when_the_ide_starts_and_there_with_the_first_questions_of_the_editor` | |
| Step trong file chỉ được require/import bị coi là đã có | 0.9.0 | unit `the_files_the_runner_reads_are_libraries_and_what_a_step_file_requires_is_not`; integration `tests/languages.rs` | |
| Lỗi step hiện trước khi runner trả lời (báo thiếu nhầm) | 0.9.0 | integration `the_runner_is_asked_in_the_background_when_a_specification_is_opened` | |
| Decorator TypeScript đã biên dịch sang JavaScript không được đọc | 0.9.0 | unit `typescript_decorators_compiled_to_javascript` | |
| File thư viện đang mở trong editor định nghĩa step hai lần | 0.9.0 | unit `a_library_file_opened_in_an_editor_does_not_define_its_steps_twice` | |
| Step chưa có implementation không được gạch chân trong file mở lúc runner còn đang được hỏi, khi runner không thêm step nào | 0.9.2 (có từ 0.7.0) | unit `shows_the_problems_held_back_once_the_runner_answers_nothing_new`; desktop D24 (2.500 spec) và D22 "its step that nobody wrote is underlined without a key being pressed…" | có |
| Câu trả lời của runner đến lúc người dùng không thao tác thì không được nhận (IDE không có timer cho plugin): gạch chân chỉ hiện ở phím bấm kế tiếp; ở lần mở sau runner không được hỏi | 0.9.2 (có từ 0.7.0) | desktop D24 "its step that nobody wrote is underlined without a key being pressed…" (2.500 spec, chờ không thao tác) | có (hỏng 2 lần liên tiếp, chờ 75 s) |
| Lần gọi do plugin tự xin chờ runner 120 ms, rồi đọc dự án lớn của cửa sổ khác tới 1,5 s mỗi lần: mất mũi tên chạy, màu, cảnh báo | 0.9.2 (lỗi của chính bản sửa ở dòng trên, chưa phát hành) | cả bộ desktop (D3, D14, D17, D18 hỏng với bản lỗi: 186/195) | có (báo cáo 581/590) |
| Find usages không tìm thấy gì với step có dấu tiếng Việt viết rời (NFD): mẫu tìm kiếm đặt `\` trước dấu và IDE từ chối mẫu | 0.9.2 (chưa phát hành, lỗi của thay đổi "không index step của spec") | unit `finds_usages_from_an_implementation` (mẫu của step NFD), desktop D14 "both specifications are listed…" | có (desktop hỏng 2 lần trước khi sửa) |
| Đặt Gauge home trong khi IDE đã có sẵn `GAUGE_HOME`: run configuration mang biến trùng, IDE từ chối và không lần chạy nào khởi động | 0.9.2 (chưa phát hành, lỗi của thiết lập Gauge home) | unit `gauge_is_started_with_the_home_of_the_settings`, desktop D25 "The run starts and passes as before…" | có (desktop hỏng với bản chưa sửa: 16/17) |
| Runner của dự án nhỏ không còn được hỏi (điều kiện "danh sách đứng yên" áp cho mọi cỡ) | 0.9.2 | unit `lists_again_while_the_ide_fills_its_index`; integration `tests/maven.rs`, `tests/languages.rs` | |
| Daemon của Gauge được khởi động cho dự án rất lớn và dùng hết bộ nhớ máy | 0.9.2 | unit `the_runner_of_a_very_large_project_is_not_asked`; desktop D22 "no daemon of Gauge runs for this project" | |
| Runner có thể được hỏi khi danh sách file của dự án lớn chưa đứng yên (phần đầu đã đọc xong) | 0.9.2 | unit `lists_again_while_the_ide_fills_its_index` | có (test tìm ra lỗi) |

## Trình soạn thảo

| Lỗi | Phiên bản | Test | Đã thử bỏ bản sửa |
| --- | --- | --- | --- |
| Loại token mà scheme mặc định không tô màu | 0.3.3 | integration `code_is_coloured_with_kinds_the_default_schemes_colour` | |
| Hover hiện đường dẫn tuyệt đối | 0.3.3 | integration `hover_definition_markers_and_links` | |
| Giữ Ctrl: chỉ phần chữ giữa hai tham số là link | 0.9.1 | unit `describes_and_marks` | |
| *Create step implementation*: không hỏi tạo ở đâu (chỉ hỏi khi có nhiều file), không tạo được file mới, không mở code sau khi tạo | 0.9.3 | unit `a_missing_step_is_created_where_the_user_says_and_the_code_opens`, `places_a_step_and_says_where_to_write_on`, `offers_a_place_for_a_new_file`; desktop D32 | tính năng mới: test không biên dịch nếu thiếu |
| Step vừa tạo vẫn bị gạch chân cho tới khi file được sửa lần nữa (plugin không coi file mình ghi là thay đổi của dự án) | 0.9.3 | unit `a_missing_step_is_created_where_the_user_says_and_the_code_opens` (phần cuối); desktop D32 | có: bỏ bản sửa thì test trượt |
| Stub TypeScript viết kiểu JavaScript (`step(...)`), gauge-ts không nhận | 0.9.3 | unit `places_a_step_and_says_where_to_write_on` | |
| Ctrl+click vào tham số của step không mở implementation | 0.9.1 | desktop "the implementation of the step opens, at its line" | |
| Ghi chú khi giữ Ctrl hiện markdown thô | 0.9.1 | không thể quay lại: link không còn mang ghi chú (kiểu `DocumentLink` không có trường đó) | |
| Concept không được dùng bị làm mờ giữa các tiêu đề khác | 0.9.1 | unit `a_concept_nothing_uses_is_not_faded`; desktop "every concept heading has the same colour, the unused ones too" | |
| Hai lens trái ngược trên một concept | 0.9.1 | unit `every_concept_has_one_lens_also_one_nothing_uses`; desktop "one lens per concept…" | |
| `=====` dưới tiêu đề `#` có màu của comment | 0.9.1 | unit `a_rule_under_a_heading_has_the_colour_of_the_heading_and_a_concept_is_named_from_its_mark` | |
| Tên spec và tên scenario gần như cùng màu | 0.9.2 | unit `colours_a_specification`; integration `tests/editor.rs` | |
| Popup hover của ô trong bảng của step nằm ở chữ của step | 0.9.2 | unit `a_hover_in_the_table_of_a_step_is_at_the_cell` | |
| Format không làm gì qua Reformat Code, không có phím riêng | 0.9.2 | desktop D21; integration `tests/editor.rs` | |
| File mở sau khi IDE nghỉ (plugin khởi động lại, dự án lớn) không có màu | 0.9.1 | desktop D14 "the file has its colours" (1.286 spec, nghỉ 330 s) | |
| Preview chậm hơn lúc gõ 520–950 ms | 0.9.2 | desktop D17 "at most 450 ms after its last key" | |

## Preview, mind map, cây

| Lỗi | Phiên bản | Test | Đã thử bỏ bản sửa |
| --- | --- | --- | --- |
| Cây, preview, mind map không theo file đã lưu | 0.4.1 | integration `a_saved_specification_updates_the_tree_and_the_pages`; unit `follows_file_changes` | |
| Nút Preview không có icon | 0.4.2 | desktop D4 "The button of the preview shows its icon" | |
| Chạy từ preview nhưng preview không cho biết kết quả (phải nhìn sang cửa sổ Run) | 0.9.4 | unit `the_preview_shows_the_last_run_and_goes_with_the_caret`; trang P31; desktop D6 "preview-last-run", "preview-run-from-preview" | tính năng mới |
| Preview cạnh code không đi theo con trỏ: sửa scenario cuối file phải tự cuộn preview | 0.9.4 | unit như trên (phần cuối); trang P32; desktop D6 "preview-follows-caret" | tính năng mới |
| Khung hẹp: phần điều khiển chiếm 5–6 dòng, nút `Name` bị cắt, chữ của step bị ngắt sớm vì `→ impl :12` vô hình vẫn giữ chỗ | 0.9.4 | trang P30; desktop D6 "preview-last-run" (một dòng, lựa chọn nằm sau View) | chưa thử bỏ bản sửa |
| Ctrl+click vào `<file:…>` trong preview không mở file | 0.6.0 | pages "Giữ Ctrl và bấm `<file:invoice_note.txt>`…" | |
| Mind map 1.284 spec là một dải đường nối dày đặc | 0.9.1 | pages "43 thư mục → 43 đường nối…" | |
| Tên tiếng Việt dạng NFD bị rời dấu | 0.9.1 | unit `src/shown.rs`; pages; desktop | |
| Thanh tag nhiều tag vẽ lại và nhảy | 0.9.1 | pages "× bỏ tag đó khỏi bộ lọc, các tag khác đứng yên" | |
| Mở hàng nghìn nút thì vẽ tất cả | 0.9.1 | pages (chỉ vẽ phần trong tầm nhìn) | |
| Tear down đọc như một phần của scenario cuối | 0.9.2 | pages; unit `teardown` | |
| Các lỗi thiết kế của preview (thanh dòng trôi mất, nhãn sai nguyên nhân, bảng bị cắt, hai nút All, mũi tên giống nút chạy, bộ lọc lệch với mũi tên, bảng không 5 dòng) | 0.2.0–0.9.2 | pages, mỗi lỗi một kiểm tra (xem `docs/ux/README.md` mục 2, 6, 18, 19) | |

## Dự án lớn và hiệu năng

| Lỗi | Phiên bản | Test | Đã thử bỏ bản sửa |
| --- | --- | --- | --- |
| "exceeded its CPU budget": một lần đọc chỉ bị giới hạn bởi đồng hồ | 0.9.2 | unit `one_call_reads_a_bounded_amount_whatever_the_clock_says` | |
| Chỉ thấy 10.000 spec (IDE cắt câu trả lời) | 0.9.2 | unit `lists_more_files_than_the_ide_gives_for_one_pattern`, `lists_a_hundred_thousand_files_with_few_questions`; desktop D22 | |
| Đứng ở khoảng 2.000 spec khi IDE còn điền index (không hỏi lại danh sách) | 0.9.2 | unit `lists_again_while_the_ide_fills_its_index`; desktop D22 | |
| Plugin bị dừng lúc khởi động / trong một câu hỏi của editor vì đọc hay lập chỉ mục cả dự án | 0.9.2 | unit `a_question_of_the_editor_reads_a_piece_and_the_text_once`; desktop D22 "the IDE did not stop the plugin…" | |
| Vượt 256 MiB: văn bản của step giữ riêng cho từng spec | 0.9.2 | unit `keeps_the_text_of_a_step_once` | |
| Vượt 256 MiB: gửi cả cây | 0.9.2 | unit `shows_a_large_project_folder_by_folder` | |
| Gần giới hạn bộ nhớ thì plugin bị IDE dừng thay vì ngừng đọc | 0.9.2 | unit `stops_reading_when_memory_is_short` | |
| Cả plugin bị chặn trong một task dài nhiều phút; không có giới hạn 5 phút | 0.9.2 | unit `stops_reading_by_itself_after_the_limit` | |
| Mỗi lần mở đọc lại cả dự án | 0.9.2 | unit `a_large_project_starts_from_the_cache_of_the_last_session`; desktop D22 (lần mở sau) | |
| Mỗi câu hỏi của editor ghi một phần cache ra đĩa | 0.9.2 | unit `writes_the_cache_only_in_calls_with_time` | |
| Văn bản không đổi vẫn bị phân tích lại ở mỗi câu hỏi | 0.9.2 | unit `a_question_of_the_editor_reads_a_piece_and_the_text_once` | có (test tìm ra: việc đọc các file khác của dự án làm văn bản bị phân tích lại) |
| Kiểm tra tham chiếu vòng dựng lại đồ thị cho từng concept | 0.9.2 | unit `makes_the_graph_of_the_concepts_once_for_a_file` | |
| Lens của concept duyệt cả danh mục; gợi ý tag gửi mọi tag; danh sách cấu hình giữ mọi spec | 0.9.2 | unit `a_large_project_answers_with_a_part_of_what_it_knows` | |
| Kết quả khác nhau theo cỡ dự án (hai bên các ngưỡng 1.000, 2.000, 3.000) | 0.9.2 | unit `answers_the_same_in_a_small_project`, `…_around_a_thousand_files`, `…_around_two_thousand_specifications`, `…_around_three_thousand_specifications`; desktop D22 | |
| Popup khi rê chuột lên step viết bằng dấu rời (macOS) hiện dấu lệch khỏi chữ — tìm ra từ một lần kiểm thử desktop D13 trượt không đều | 0.9.2 | unit `the_hover_names_a_step_with_composed_letters` | ✓ |
| Preview chậm hơn cần thiết sau khi gõ: trang phải hỏi lại plugin để lấy nội dung mới (thêm một vòng, khoảng 15–70 ms) | 0.9.2 | desktop D17 (phần của plugin ≤ 100 ms, đo bằng đồng hồ của chính trang) | |
| Reformat Code của IDE (Ctrl+Alt+L) không định dạng file spec, concept: IDE chỉ gọi formatter của plugin khi người dùng đã chọn nó trong Settings | 0.9.2 | unit `the_reformat_code_of_the_ide_formats_a_specification`; desktop D21 (spec và concept, chưa chọn gì trong Settings) | ✓ |
| File mở trong lúc plugin đọc một dự án rất lớn không có màu: IDE chờ màu 50 ms, một lần, câu trả lời đến muộn bị bỏ. Giờ trong lúc dự án còn đang được đọc, plugin tự tô màu (decoration) theo màu mặc định của scheme, nằm dưới màu của IDE | 0.9.2 | unit `a_colour_of_the_user_marks_the_part`; desktop D22 và `MID_WITH_HUGE=1 ONLY=sizes` | ✓ |
| File mở trong những giây đầu của một dự án lớn (trước khi các file cài đặt step được đọc) không có gạch chân "step chưa ai viết" cho đến khi spec cuối cùng được đọc xong (nhiều phút với 20.000 spec) — tìm ra từ check desktop D22 trượt không đều | 0.9.3 | unit `shows_the_problems_of_a_file_once_the_implementations_are_read`; desktop D22, `MID_WITH_HUGE=1 ONLY=sizes` | ✓ |
| Đường dẫn của `<table:…>`/`<file:…>` bắt đầu bằng `/` bị coi là tính từ gốc dự án; Gauge coi là đường dẫn tuyệt đối (kiểm bằng `gauge validate`: `<table:/users.csv>` không tìm thấy dù `data/users.csv` có). Plugin không báo lỗi ở chỗ Gauge báo, và từ chối đường dẫn tuyệt đối nằm trong dự án | 0.9.3 | unit `project::tests::data_files` |✓ |
| File CSV mà Gauge từ chối (một hàng thiếu giá trị, dấu nháy sai chỗ) không bị báo: step chỉ hỏng khi chạy. Tên cột bị cắt khoảng trắng trong khi Gauge giữ nguyên (`name ,age` → `<name>` được coi là có, Gauge báo không có); dòng chú thích `#` ở đầu file bị coi là hàng tên cột | 0.9.3 | unit `project::tests::data_files`, `editor::table::tests::reads_a_csv_file_as_a_grid`; desktop D27 |✓ |
| Step vẫn bị gạch đỏ "file doesn't exist" sau khi file dữ liệu đã được tạo: IDE chỉ hỏi lại lỗi của một file khi chính file đó đổi. Lỗi về file dữ liệu giờ do plugin tự công bố và công bố lại khi file dữ liệu đổi — tìm ra khi thử trong cửa sổ thật | 0.9.3 | unit `the_csv_file_of_a_step_is_edited_as_a_grid`; desktop D27 | ✓ |
| Dòng lens phía trên một dòng nằm sau các step (bảng của step, step thứ hai trở đi) bị IDE vẽ dồn lên trên step đầu tiên của scenario (IDE coi các dòng `* …` phía trên là chú thích của khai báo). Vì lens không đứng đúng dòng được, mỗi lens nói rõ nó của cái gì (**Edit users.csv**, **Edit table of “tên step”**), và mọi bảng, mọi step có file dữ liệu có thêm nút ở lề trái đúng dòng — tìm ra khi thử trong cửa sổ thật | 0.9.3 | unit `a_table_carries_the_action_to_edit_it`, `the_csv_file_of_a_step_is_edited_as_a_grid`; desktop D27 |✓ |
| Với hai cửa sổ IDE mở hai dự án, tool window Gauge Preview của cửa sổ này hiện specification đang được gõ ở cửa sổ kia: IDE gửi thông điệp của một view tới view đó ở mọi cửa sổ, và từ 0.9.2 plugin gửi kèm nội dung mới theo mỗi thay đổi. Mỗi nội dung giờ ghi cửa sổ (dự án) của nó, trang bỏ qua nội dung của cửa sổ khác — tìm ra khi check desktop D18 trượt trong hai lần chạy báo cáo đầy đủ (ảnh cho thấy `login.spec` của cảnh trước trong cửa sổ `dashes-shop`) | 0.9.3 | unit `plugin::tests` (model có `window`); trang C3 "Preview của cửa sổ này giữ nguyên `login.spec`" | ✓ |
| Step nằm trong dependency của Maven bị báo "chưa cài đặt" trong dự án lớn (trên 10.000 file), reload Maven hay mở lại IDE cũng vậy: với dự án cỡ này plugin không hỏi daemon của Gauge, và bỏ luôn cả việc chạy Maven chép jar để đọc step. Giờ dự án lớn vẫn được chạy Maven (không khởi động daemon), bắt đầu ngay khi biết dự án lớn (trước đó phải chờ danh sách file đứng yên, 5 phút), lượt đang chạy không bị bỏ dở khi danh sách file được liệt kê lại; và khi không chạy được `mvn`/`gradle` (chưa cấp quyền, không có trên PATH, build lỗi) plugin báo một lần kèm cách xử lý, trước đây im lặng — người dùng báo | 0.9.3 | unit `the_libraries_of_a_project_too_large_for_the_daemon_are_still_read`; desktop D28 (bản cũ: 10/13 sau 341 giây, bản mới 13/13) |✓ |
| Step viết trong một module Maven khác của cùng dự án (module `tests` phụ thuộc module `steps`) bị báo "chưa cài đặt": plugin chỉ đọc dependency dưới dạng jar do `mvn` chép, mà module anh em chưa `install` thì `mvn` chạy riêng cho module `tests` lỗi. Mã nguồn của module đó nằm ngay trong dự án của IDE: plugin giờ đọc `pom.xml`, lần theo dependency tới các module trong dự án (cả gián tiếp) và đọc mã nguồn Java/Kotlin của chúng như file step của dự án, không cần `mvn`, mọi cỡ dự án; đổi `pom.xml` hay mã nguồn của module thì đọc lại — người dùng báo | 0.9.3 | unit `the_sources_of_the_maven_modules_a_java_project_depends_on_are_read`; desktop D29 (bản cũ 9/14, bản mới 14/14) |✓ |
| Dependency kiểu `test-jar` (nơi step dùng chung hay nằm) không được đọc step: danh sách của `dependency:list` chỉ được nhận dòng kiểu `jar` — tìm ra khi rà đường đọc dependency | 0.9.3 | unit `a_test_jar_is_a_jar_to_read` |✓ |
| Khi `mvn` lỗi, thông báo chỉ ghi `mvn: exit 1.`: các dòng `[ERROR]` Maven in ra trước khi kết thúc đã bị bỏ ở lần đọc trước. Giờ thông báo kèm hai dòng lỗi đầu của Maven/Gradle — tìm ra khi thử D29 trong cửa sổ thật | 0.9.3 | unit `the_first_errors_of_a_failed_build_are_told`; desktop D29 |✓ |
| Thêm dependency vào build mà step của nó vẫn thiếu cho tới khi mở lại IDE: plugin không hề đăng ký nghe thay đổi của file build (`pom.xml`, `*.gradle`, `*.gradle.kts`, `gradle.properties`, `*.versions.toml`) với IDE, chỉ nghe file step và spec; và chỉ xét `pom.xml` của chính dự án Gauge, không xét pom cha, pom của module khác hay lệnh Reload của IDE. Giờ mọi file build trong dự án của IDE thay đổi (lưu trong IDE hay đổi trên đĩa), và các lệnh Reload All Maven Projects / Reload Gradle Project, đều làm `mvn`/`gradle` chép lại dependency và plugin đọc lại step — người dùng báo | 0.9.3 | unit `dependencies_are_read_again_when_any_build_file_changes_or_the_ide_reloads_the_build`; desktop D30 (bản cũ 11/14, bản mới 14/14) |✓ |
| Step đã bị gạch "chưa cài đặt" vẫn bị gạch sau khi dependency chứa nó được thêm (và ngược lại), cho tới khi gõ vào file: lỗi này được *trả lời* cho editor, mà IDE chỉ hỏi lại khi nội dung file đổi. Giờ lỗi "Step implementation not found" được plugin *publish* (như lỗi data file) và nói lại cho các file đang làm việc mỗi khi step của dự án thay đổi — tìm ra khi thử D30 trong cửa sổ thật | 0.9.3 | unit `a_step_a_dependency_brings_loses_its_problem_without_an_edit`; desktop D30 |✓ |
| Scope của dependency: step được đọc từ dependency ở mọi scope của Maven (`compile`, `provided`, `runtime`, `test`, `system`, optional, trong profile); với Gradle trước đây chỉ `testRuntimeClasspath`, nên `compileOnly` bị bỏ, giờ gồm cả class path lúc biên dịch — người dùng yêu cầu | 0.9.3 | unit `steps_are_read_from_dependencies_of_every_scope`; desktop D30 (scope `provided`); Gradle `compileOnly` chạy tay với script của plugin |✓ |
| Edit Table hiện chữ `null` lạc ngay trên lưới (chỗ của dòng ghi chú khi không có ghi chú) — tìm ra khi review thiết kế | 0.9.3 | desktop D26 (đọc mọi chữ của hộp thoại) | |
| ✕ trên thanh tiêu đề của Edit Table đóng hộp thoại và bỏ những gì đã gõ mà không hỏi (Cancel thì có hỏi). IDE đóng ngay, plugin không chặn được; giờ hộp thoại mở lại với nội dung đã gõ và hỏi *Keep editing / Discard* — review thiết kế | 0.9.3 | unit `a_dialog_closed_with_unwritten_changes_comes_back_and_asks` (đỏ khi gỡ sửa); desktop D26 (bấm ✕ thật) | ✓ |
| Hộp thoại mở lại sau ✕ hiện bảng cũ, không phải nội dung đã gõ: trang của hộp thoại tự hỏi bảng khi mở và nhận câu trả lời không kèm bản nháp — tìm ra khi thử trong cửa sổ thật (unit test đạt, cửa sổ thật trượt) | 0.9.3 | unit như trên (thêm bước trang tự hỏi `load`); desktop D26 | ✓ |
| Bấm nút bảng của step có file CSV hơn 2.000 hàng (hoặc có ô nhiều dòng): không có gì xảy ra, không một lời. Giờ có thông báo nói file có bao nhiêu hàng, lưới giữ được bao nhiêu, kèm nút **Open <file>** mở file dạng văn bản — review thiết kế | 0.9.3 | unit `a_data_file_the_grid_cannot_show_says_why_and_offers_the_file` (đỏ khi gỡ sửa); desktop D31 | ✓ |
| Apply của Edit Table khi file CSV đang mở ở một tab: thay đổi nằm trong tab đó dưới dạng chưa lưu, Gauge vẫn đọc file cũ, không ai nói gì. Giờ Apply luôn ghi ra đĩa; nếu tab đó đang có thay đổi chưa lưu thì từ chối và nói phải làm gì — review thiết kế | 0.9.3 | unit `apply_never_leaves_a_csv_file_unsaved_in_a_tab` (đỏ với mã cũ); desktop D31 (đĩa có thay đổi, tab hiện đúng, không còn dấu chưa lưu) | ✓ |
| `Debug` đứng trước `Run` phía trên tiêu đề (IDE xếp theo bảng chữ cái, plugin không đặt được thứ tự). Giờ là `▶ Run  Debug` — review thiết kế | 0.9.3 | unit `the_csv_file_of_a_step_is_edited_as_a_grid` (tên lens); desktop D3, D27 (thứ tự trên màn hình) | ✓ |
| Năm hành động của data file dồn một hàng theo bảng chữ cái trên step đầu tiên (`Create members.csv · Edit uneven.csv · Edit users.csv · Open mail.txt`), không biết cái nào của step nào. Giờ chữ chỉ đứng trên chính step của nó; các step khác dùng nút ở lề, ghi chú cuối dòng và hover — review thiết kế | 0.9.3 | unit như trên; desktop D27 | ✓ |
| `file not found` cuối dòng màu xám như ghi chú thường. Giờ màu lỗi — review thiết kế | 0.9.3 | unit như trên (style `error`); desktop D27 (màu đo trên màn hình) | ✓ |
| Popup lỗi của data file lặp câu "File … doesn't exist" hai lần và dùng đường dẫn tuyệt đối dài hai dòng. Giờ một câu, đường dẫn tính từ dự án (`data/members.csv`) — review thiết kế | 0.9.3 | unit như trên; desktop D27 | ✓ |
| Hover của step cộc lốc (`discount — src/…/Steps.java:43`, không nói `discount` là gì) và không mở được mã. Giờ là câu "Implemented by the method `discount` in [file:dòng]", file là liên kết mở đúng dòng — review thiết kế | 0.9.3 | unit `describes_and_marks`; integration `hover_definition_markers_and_links`, `steps_of_a_maven_dependency_…`; desktop D3 | ✓ |
| Mọi step đều có dấu "đã cài đặt" ở lề nên dấu không còn nói gì, lại đứng cạnh nút của data file. Giờ chỉ step là concept hoặc của thư viện mới có dấu — review thiết kế | 0.9.3 | unit `describes_and_marks` (đỏ khi gỡ sửa); integration như trên; desktop D3, D27 | ✓ |
| Cây Gauge không mang kết quả chạy, và ghi tên file trùng với tiêu đề (`Checkout checkout.spec`, bị cắt). Giờ spec và scenario có dấu đạt/hỏng của lần chạy gần nhất, spec hỏng ghi `N failed`, dòng cuối ghi tổng; tên file chỉ hiện khi khác tiêu đề — review thiết kế | 0.9.3 | unit `the_tree_shows_how_the_last_run_ended` (đỏ khi gỡ sửa), `shows_the_specifications`; desktop D5, D6 (chạy Gauge thật) | ✓ |
| Thanh công cụ cửa sổ Gauge có hai nút ▷ giống hệt nhau và tooltip ngắn. Giờ mỗi nút một hình riêng và tooltip nói việc nó làm — review thiết kế | 0.9.3 | unit `shows_the_specifications`; desktop D5 (không hai nút nào cùng hình) | |
| Preview: ba kiểu nút chạy không phân biệt được, `Both/Values/Parameters` không nhãn, `▸ Concepts` trông như nút chạy. Giờ `▶ Run specification / Run all rows / Run row N / Run`, nhãn *Parameters show*, ô chọn *Expand concepts* — review thiết kế | 0.9.3 | trang (tools/visual) | |
| Mind map mở ra đã bị cắt dù vừa được ở 70–85 %; nút `#` và `⟳` không rõ nghĩa. Giờ mở vừa khung khi còn đọc được (≥ 70 %), nút có chữ *Tags*, *Reload* — review thiết kế | 0.9.3 | trang (tools/visual: M1-3 mở trọn, vẫn giữ cỡ đọc được ở khung hẹp) | |
| Settings: "Ask the runner for the steps of libraries" là từ của Gauge; "Format without inserting empty lines" không có giải thích; màu cú pháp chỉ vào được từ menu chuột phải. Giờ "Read steps from libraries", mọi mục có giải thích, trang có nút **Syntax Colours…** — review thiết kế | 0.9.3 | desktop D25 | |
| Syntax Colours không có nút đóng (chỉ ✕), ô chọn ghi `Inherit values from: Keyword`, danh sách không nói phần tử nào đang dùng màu gì. Giờ có **Done**, ô *Use the IDE's colour*, danh sách ghi mã màu riêng hoặc *IDE colour* — review thiết kế | 0.9.3 | desktop D25; trang (tools/visual) | |
| Thông báo "Maven không chạy được" không có lối đi tiếp. Giờ có nút **Try again** — review thiết kế | 0.9.3 | unit (thông báo build có nút) | ✓ |
| Thông báo "file quá lớn" chỉ ghi giới hạn (`A table of at most 50 columns and 2000 rows is edited here.`), không nói file này có bao nhiêu hàng — tìm ra khi xem ảnh D31 bằng mắt người dùng | 0.9.3 | desktop D31 | |
| Bấm **Discard** trong Edit Table, thỉnh thoảng hộp thoại hiện lại và hỏi lần nữa: trang đang đóng mất focus nên gửi thêm "còn thay đổi" sau lời "discard" (lỗi của chính bản sửa ✕ ở trên) — tìm ra từ check desktop D26 trượt một lần trong lần chạy đầy đủ | 0.9.3 | unit `a_dialog_closed_with_unwritten_changes_comes_back_and_asks` (thêm bước "draft đến sau discard"; đỏ trước khi sửa); desktop D26 | ✓ |
| Cùng lỗi trên, đường thứ hai: khi máy bận, tin "hộp thoại đã đóng" của IDE tới plugin trước lời "discard" của trang, nên hộp thoại vẫn hiện lại (chỉ trượt trong lần chạy đầy đủ, chạy riêng thì đạt). Giờ trang chờ plugin xác nhận đã nghe "discard" rồi mới đóng cửa sổ | 0.9.3 | unit như trên (plugin trả lời `left`); desktop D26 trong lần chạy đầy đủ | ✓ |
| Form cấu hình chạy: ghi chú mới dài hơn (`+ the file or scenario you run`) ép dòng lệnh thành 4 dòng trong form hẹp của IDE — tìm ra từ check desktop D8 (form cao 261 px, giới hạn 260) | 0.9.3 | desktop D8; trang form (tools/visual/options.js) | |
| Đầu trang preview cồng kềnh: thanh trên chứa cả nhóm *Parameters show* và ô *Open concepts*, thanh dòng hai tầng (nguồn bảng + bản ghi) — người dùng báo. Giờ hai dòng mỏng: tên file · ▶ Run · ⚙ (các lựa chọn hiển thị nằm trong menu ⚙), rồi dòng dữ liệu trên một dòng | 0.9.4 | trang P1, P30 (thanh ≤ 36 px, menu ⚙ mở đè lên trang và đóng bằng Escape); desktop D4, D6 | ✓ |
| Preview hẹp: nhãn `not implemented` cùng dòng ép chữ của step thành mỗi dòng một chữ cái — tìm ra khi xem ảnh bảng 12 cột | 0.9.4 | trang P33 (chữ step rộng > 150 px); desktop D33 | ✓ |
| Bảng nhiều cột / giá trị dài làm preview rối — người dùng báo: giá trị dài thành khối nhiều dòng trong step, một cột dài chiếm hết bề rộng bảng, không đọc được trọn một dòng dữ liệu. Giờ giá trị > 40 ký tự bị cắt bằng … (bấm để xem trọn, tooltip có đủ), bấm dòng dữ liệu để mở thành danh sách mọi cột, cột bảng tối đa ~20em | 0.9.4 | trang P33 (`tools/visual/wide`, 8 dòng × 12 cột); desktop D33 (`ONLY=wide`) | ✓ |
| Console khi chạy chỉ một màu — người dùng báo (plugin chạy Gauge với `--simple-console` để đọc được kết quả). Giờ plugin đưa cho IDE các luật tô màu log của Gauge: specification, scenario, lỗi, tổng kết | 0.9.4 | unit `colours_the_log_gauge_prints_and_nothing_else`, `the_preview_shows_the_last_run_and_goes_with_the_caret` (luật được đăng ký); desktop D6 bước *run-log-colours* | ✓ |
| Luật tô màu bị IDE từ chối cả danh sách vì một mẫu có hai phép lặp trùng nhau (`\S+\(.*\)`), và plugin bỏ qua lỗi trong im lặng: log vẫn một màu — tìm ra ở desktop D6 | 0.9.4 | desktop D6 bước *run-log-colours* (trượt 4 check trước khi sửa); lỗi giờ ghi vào output **Gauge** | ✓ |
| Output của riêng một test hỏng (chọn test trong cây) vẫn một màu dù log chung đã có màu: các dòng ở đó không còn thụt lề của Gauge nên luật không khớp — tìm ra khi ghép ảnh trước/sau. Giờ plugin tự tô đỏ phần báo lỗi của step hỏng | 0.9.4 | unit `reads_the_log_gauge_prints` (phần *What failed is red*); desktop D6 bước *failed-test-log* | ✓ |
| Step vừa tạo bằng *Create step implementation* vẫn bị gạch chân mãi, khoảng một lần trong ba (có từ 0.9.3): plugin chỉ báo lại các step chưa cài đặt khi câu trả lời của runner hoặc thư viện đổi, không phải khi một file step / concept đổi — tìm ra từ báo cáo test đầy đủ (desktop D32 trượt, chờ 90 s vẫn gạch chân) | 0.9.4 | unit `a_missing_step_is_created_where_the_user_says_and_the_code_opens` (phần *Said by the plugin itself*, trượt khi bỏ bản sửa); desktop D32 (4/4 sau khi sửa) | ✓ |
| Bản sửa ở dòng trên làm plugin xin IDE gọi lại liên tục trong lúc dự án 20.000 specification còn đang đọc: file vừa mở không có màu, step chưa cài đặt không được gạch chân — tìm ra từ báo cáo test đầy đủ (chưa từng phát hành). Giờ chỉ xin gọi lại cho dự án nhỏ | 0.9.4 | desktop D22 (`ONLY=huge`: trượt 2 check với bản lỗi, 19/19 sau khi sửa), `ONLY=mid` 18/18 | ✓ |
| Output của một test hỏng in báo cáo lỗi hai lần (các dòng `Failed Step … Stacktrace` rồi lại thông báo lỗi của IDE, cả stack trace), phần lặp lại một màu. Giờ báo cáo lỗi chỉ là thông báo lỗi, in một lần, màu đỏ; preview vẫn nhận chữ thường — người dùng báo "console log cần tối ưu" | 0.9.4 | unit `reads_the_log_gauge_prints`, `the_preview_shows_the_last_run_and_goes_with_the_caret` (phần *told the failure once, in red*); desktop D6 bước *failed-test-log* | ✓ |
| Mã màu ANSI do chương trình in ra (16 màu, 256 màu, màu RGB, nền, stderr) phải hiện thành màu trong log của lần chạy — người dùng yêu cầu; chưa có kiểm tra nào | 0.9.4 | desktop D34 (`ONLY=ansi`) | ✓ |
| Kiểm tra độ trễ preview (D17) đo sai khi IDE giao một từ thành hai lần đổi: lấy lần vẽ cuối trừ lần đổi đầu, nên thỉnh thoảng trượt (240 ms) dù mỗi lần vẽ đều nhanh | 0.9.4 | desktop D17 đo từng lần đổi tới lần vẽ kế tiếp | ✓ |
| Màu của log quá nghèo — người dùng báo: chỉ tiêu đề và lỗi có màu; step, giá trị, dòng chương trình in ra và các con số tổng kết giống hệt nhau, output của riêng một test gần như một màu. Giờ dấu đầu dòng của step xanh dương, giá trị xanh lá, step trong concept làm mờ, thông báo lỗi đậm, stack trace mờ, mỗi con số tổng kết một màu; output của một test tô cùng cách | 0.9.4 | unit `colours_the_log_gauge_prints_and_nothing_else` (áp luật như IDE áp), `paints_the_output_of_a_test`, `reads_the_log_gauge_prints`; desktop D6 bước *run-log-colours* | ✓ |

## Không phải lỗi của plugin, vẫn có kiểm tra giữ nguyên hiện trạng

- Backspace dưới bảng thụt lề nối dòng (giới hạn của IDE): desktop D16.
- Preview phủ 91 % cửa sổ ở zoom 110 % (ảnh người dùng gửi): chưa tái hiện được trên Linux; desktop D23 chỉ giữ hành vi trên Linux. **Chưa có test nào tái hiện lỗi này.**
- Syntax Colours: màu vừa chọn chưa hiện ngay trong file đang mở, chỉ hiện từ lần đổi nội dung kế tiếp của file đó hoặc khi mở lại (IDE chỉ hỏi plugin màu của một file khi nội dung file đổi, plugin không có cách yêu cầu hỏi lại; thử trong cửa sổ thật: plugin gửi màu thành công nhưng IDE vẫn vẽ màu cũ của nó bên trong). Hộp thoại nói rõ điều này; desktop D25 kiểm câu đó và kiểm màu hiện sau khi gõ.
- Output của riêng một test (chọn test trong cây) không có màu ANSI của chương trình: IDE giao cho plugin từng dòng log đã bỏ mã màu (`ConsoleModel.onLine(text)`), plugin không có cách lấy lại. Log chung (**Show all output**) có đủ màu. Desktop D34 giữ hiện trạng: dòng đó vẫn đọc được, không lộ mã.
