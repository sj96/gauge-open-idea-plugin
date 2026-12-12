//! The `.properties` files of a Gauge environment (`env/<name>/*.properties`) and the settings
//! Gauge and its runners read from them.

use std::ops::Range;

/// One `key = value` line.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Property {
    pub key: String,
    pub value: String,
    pub line: usize,
    pub key_span: Range<usize>,
    pub value_span: Range<usize>,
}

/// The properties of a file, in order. Comments (`#`, `!`) and lines without a key are skipped.
pub fn parse(text: &str) -> Vec<Property> {
    let mut properties = Vec::new();
    let mut offset = 0;
    for (line, raw) in text.split('\n').enumerate() {
        let start = offset;
        offset += raw.len() + 1;
        let content = raw.strip_suffix('\r').unwrap_or(raw);
        let trimmed = content.trim_start();
        if trimmed.is_empty() || trimmed.starts_with(['#', '!']) {
            continue;
        }
        let indent = content.len() - trimmed.len();
        let separator = trimmed.find(['=', ':']).unwrap_or(trimmed.len());
        let key = trimmed[..separator].trim_end();
        if key.is_empty() {
            continue;
        }
        let rest = trimmed.get(separator + 1..).unwrap_or_default();
        let value = rest.trim();
        let value_start = start + indent + (trimmed.len() - rest.len()) + (rest.len() - rest.trim_start().len());
        properties.push(Property {
            key: key.to_owned(),
            value: value.to_owned(),
            line,
            key_span: start + indent..start + indent + key.len(),
            value_span: value_start..value_start + value.len(),
        });
    }
    properties
}

/// The value of `key` among several files' properties: the last one wins, as in Gauge.
pub fn value<'a>(properties: &'a [Property], key: &str) -> Option<&'a str> {
    properties.iter().rev().find(|p| p.key == key).map(|p| p.value.as_str())
}

/// Gauge reads booleans with Go's `strconv.ParseBool`.
pub fn boolean(value: &str) -> Option<bool> {
    match value.trim() {
        "1" | "t" | "T" | "TRUE" | "true" | "True" => Some(true),
        "0" | "f" | "F" | "FALSE" | "false" | "False" => Some(false),
        _ => None,
    }
}

/// What kind of value a known property takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Boolean,
    Text,
    Path,
    Number,
    /// One of these values.
    Choice(&'static [&'static str]),
}

/// A property Gauge or one of its runners and plugins reads.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Known {
    pub key: &'static str,
    /// What Gauge uses when the property is not set.
    pub default: &'static str,
    pub kind: Kind,
    /// Not final: Gauge may change or remove it.
    pub experimental: bool,
    pub doc: &'static str,
    pub doc_vi: &'static str,
}

const fn known(key: &'static str, default: &'static str, kind: Kind, doc: &'static str, doc_vi: &'static str) -> Known {
    Known { key, default, kind, experimental: false, doc, doc_vi }
}

const fn experimental(key: &'static str, default: &'static str, doc: &'static str, doc_vi: &'static str) -> Known {
    Known { key, default, kind: Kind::Boolean, experimental: true, doc, doc_vi }
}

pub const SPECS_DIR: &str = "gauge_specs_dir";
pub const CONCEPTS_DIR: &str = "gauge_concepts_dir";
pub const DATA_DIR: &str = "gauge_data_dir";
pub const REPORTS_DIR: &str = "gauge_reports_dir";
pub const SPEC_EXTENSIONS: &str = "gauge_spec_file_extensions";
pub const MULTILINE_STEP: &str = "allow_multiline_step";
pub const STEP_IMPL_DIR: &str = "STEP_IMPL_DIR";

pub const KNOWN: &[Known] = &[
    known(
        SPECS_DIR,
        "specs",
        Kind::Path,
        "Directories that hold the specifications, relative to the project root. Separate several with commas.",
        "Các thư mục chứa specification, tính từ gốc dự án. Nhiều thư mục cách nhau bằng dấu phẩy.",
    ),
    known(
        CONCEPTS_DIR,
        "",
        Kind::Path,
        "Directories that hold the concept files. When not set, concepts are read from the whole project.",
        "Các thư mục chứa file concept. Khi không đặt, concept được đọc từ toàn bộ dự án.",
    ),
    known(
        SPEC_EXTENSIONS,
        ".spec, .md",
        Kind::Text,
        "File extensions Gauge reads as specifications.",
        "Các phần mở rộng mà Gauge coi là file specification.",
    ),
    known(
        DATA_DIR,
        ".",
        Kind::Path,
        "Directory the paths of `<file:…>`, `<table:…>` and `table: …` are relative to.",
        "Thư mục gốc cho đường dẫn trong `<file:…>`, `<table:…>` và `table: …`.",
    ),
    known(
        REPORTS_DIR,
        "reports",
        Kind::Path,
        "Directory the reporting plugins write to.",
        "Thư mục để các plugin báo cáo ghi kết quả.",
    ),
    known(
        "overwrite_reports",
        "true",
        Kind::Boolean,
        "Overwrite the previous report. With `false` every run gets a directory named after its time.",
        "Ghi đè báo cáo trước. Với `false`, mỗi lần chạy có một thư mục riêng theo thời gian.",
    ),
    known(
        "screenshot_on_failure",
        "true",
        Kind::Boolean,
        "Take a screenshot when a step fails.",
        "Chụp màn hình khi một step thất bại.",
    ),
    known(
        "gauge_screenshots_dir",
        ".gauge/screenshots",
        Kind::Path,
        "Directory the runner stores screenshots in.",
        "Thư mục runner lưu ảnh chụp màn hình.",
    ),
    known(
        "logs_directory",
        "logs",
        Kind::Path,
        "Directory of `gauge.log` and `api.log`.",
        "Thư mục chứa `gauge.log` và `api.log`.",
    ),
    known(
        "gauge_clear_state_level",
        "scenario",
        Kind::Choice(&["suite", "spec", "scenario"]),
        "When the runner drops the objects it keeps between steps: after the suite, each spec or each scenario.",
        "Thời điểm runner xoá các đối tượng giữ giữa các step: sau cả suite, sau mỗi spec hoặc mỗi scenario.",
    ),
    known(
        "csv_delimiter",
        ",",
        Kind::Text,
        "Separator of the columns in CSV data files.",
        "Ký tự ngăn cách cột trong file dữ liệu CSV.",
    ),
    known(
        "allow_case_sensitive_tags",
        "false",
        Kind::Boolean,
        "Compare tags case-sensitively when filtering with `--tags`.",
        "Phân biệt hoa thường khi lọc theo `--tags`.",
    ),
    known(
        "save_execution_result",
        "false",
        Kind::Boolean,
        "Keep the result of the last run in `.gauge/executionStatus.json`.",
        "Lưu kết quả lần chạy gần nhất vào `.gauge/executionStatus.json`.",
    ),
    experimental(
        MULTILINE_STEP,
        "false",
        "Let a step continue on the following lines.",
        "Cho phép một step kéo dài sang các dòng tiếp theo.",
    ),
    experimental(
        "allow_scenario_datatable",
        "false",
        "Let a scenario have a data table of its own, under its heading: the scenario runs once for each row. Gauge's documentation asks for it; Gauge 1.6.44 runs such tables without it.",
        "Cho phép scenario có bảng dữ liệu riêng ngay dưới tên: scenario chạy một lần cho mỗi dòng. Tài liệu của Gauge yêu cầu bật; Gauge 1.6.44 chạy bảng này mà không cần.",
    ),
    experimental(
        "allow_filtered_parallel_execution",
        "false",
        "Let `--only` and `--tags` choose which scenarios run in parallel while the rest run in serial.",
        "Cho phép `--only` và `--tags` chọn scenario chạy song song, phần còn lại chạy tuần tự.",
    ),
    experimental(
        "enable_multithreading",
        "false",
        "Run parallel streams as threads of one runner instead of one runner process per stream.",
        "Chạy các luồng song song bằng thread trong một runner thay vì mỗi luồng một tiến trình runner.",
    ),
    known(
        "gauge_environment",
        "default",
        Kind::Text,
        "The environment in use. Gauge sets it; read it from the tests.",
        "Môi trường đang dùng. Gauge tự đặt; đọc giá trị này từ test.",
    ),
    known(
        "runner_connection_timeout",
        "30000",
        Kind::Number,
        "Milliseconds Gauge waits for the language runner to connect.",
        "Số mili giây Gauge chờ language runner kết nối.",
    ),
    known(
        "runner_request_timeout",
        "30000",
        Kind::Number,
        "Milliseconds Gauge waits for the runner to answer a request, such as executing a step.",
        "Số mili giây Gauge chờ runner trả lời một yêu cầu, ví dụ chạy một step.",
    ),
    known(
        "plugin_connection_timeout",
        "10000",
        Kind::Number,
        "Milliseconds Gauge waits for a plugin to connect.",
        "Số mili giây Gauge chờ một plugin kết nối.",
    ),
    known(
        "plugin_kill_timeout",
        "4000",
        Kind::Number,
        "Milliseconds Gauge waits for a plugin to stop before ending it.",
        "Số mili giây Gauge chờ plugin dừng trước khi buộc kết thúc.",
    ),
    known(
        "ide_request_timeout",
        "30000",
        Kind::Number,
        "Milliseconds Gauge waits for the runner to answer a request made for an IDE.",
        "Số mili giây Gauge chờ runner trả lời yêu cầu từ IDE.",
    ),
    known(
        "check_updates",
        "true",
        Kind::Boolean,
        "Tell when a newer Gauge or plugin is available.",
        "Thông báo khi có phiên bản Gauge hoặc plugin mới hơn.",
    ),
    known(
        "gauge_repository_url",
        "https://downloads.gauge.org/plugin",
        Kind::Text,
        "Where plugins are downloaded from.",
        "Nơi tải plugin về.",
    ),
    known(
        STEP_IMPL_DIR,
        "",
        Kind::Path,
        "Directories of the step implementations (JavaScript, TypeScript, Python, Ruby). Separate several with commas.",
        "Các thư mục chứa step implementation (JavaScript, TypeScript, Python, Ruby). Nhiều thư mục cách nhau bằng dấu phẩy.",
    ),
    known(
        "test_timeout",
        "1000",
        Kind::Number,
        "JavaScript: milliseconds a step may run before it fails.",
        "JavaScript: số mili giây một step được phép chạy trước khi bị coi là lỗi.",
    ),
    known(
        "GAUGE_PYTHON_COMMAND",
        "python",
        Kind::Text,
        "Python: the interpreter that runs the tests.",
        "Python: trình thông dịch dùng để chạy test.",
    ),
    known(
        "gauge_java_home",
        "",
        Kind::Path,
        "Java: the JDK that compiles and runs the tests, instead of `JAVA_HOME`.",
        "Java: JDK dùng để biên dịch và chạy test, thay cho `JAVA_HOME`.",
    ),
    known(
        "gauge_custom_build_path",
        "",
        Kind::Path,
        "Java: directories of compiled classes to use instead of compiling the sources.",
        "Java: các thư mục class đã biên dịch, dùng thay cho việc biên dịch mã nguồn.",
    ),
    known(
        "gauge_additional_libs",
        "libs/*",
        Kind::Path,
        "Java, C#: extra libraries on the class path of the tests.",
        "Java, C#: thư viện bổ sung trên class path của test.",
    ),
    known(
        "gauge_jvm_args",
        "",
        Kind::Text,
        "Java: arguments for the JVM that runs the tests.",
        "Java: tham số cho JVM chạy test.",
    ),
    known(
        "gauge_custom_compile_dir",
        "",
        Kind::Path,
        "Java: source directories to compile instead of `src/test/java`.",
        "Java: các thư mục mã nguồn cần biên dịch thay cho `src/test/java`.",
    ),
    known(
        "package_to_scan",
        "",
        Kind::Text,
        "Java: packages searched for step implementations and hooks.",
        "Java: các package được quét để tìm step implementation và hook.",
    ),
    known(
        "gauge_csharp_project_file",
        "",
        Kind::Path,
        "C#: the project file to build, when the project root has more than one.",
        "C#: file project cần build khi gốc dự án có nhiều file.",
    ),
    known(
        "gauge_csharp_project_config",
        "Release",
        Kind::Choice(&["Debug", "Release"]),
        "C#: the build configuration.",
        "C#: cấu hình build.",
    ),
    known(
        "gauge_minify_reports",
        "true",
        Kind::Boolean,
        "HTML report: minify the pages.",
        "HTML report: nén các trang báo cáo.",
    ),
];

pub fn known_property(key: &str) -> Option<&'static Known> {
    KNOWN.iter().find(|k| k.key == key)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_properties() {
        let text = "# comment\n! other\n\ngauge_specs_dir = specs, more specs \r\n  a:b\nflag\n=novalue\nx==y\n";
        let properties = parse(text);
        let pairs: Vec<_> = properties.iter().map(|p| (p.key.as_str(), p.value.as_str(), p.line)).collect();
        assert_eq!(
            pairs,
            [("gauge_specs_dir", "specs, more specs", 3), ("a", "b", 4), ("flag", "", 5), ("x", "=y", 7)]
        );
        for p in &properties {
            assert_eq!(&text[p.key_span.clone()], p.key);
            assert_eq!(&text[p.value_span.clone()], p.value);
        }
        assert_eq!(value(&properties, "a"), Some("b"));
        assert_eq!(value(&properties, "missing"), None);
    }

    #[test]
    fn the_last_value_wins() {
        let properties = parse("a = 1\na = 2\n");
        assert_eq!(value(&properties, "a"), Some("2"));
    }

    #[test]
    fn booleans_as_go_reads_them() {
        assert_eq!(boolean(" true "), Some(true));
        assert_eq!(boolean("F"), Some(false));
        assert_eq!(boolean("yes"), None);
    }

    #[test]
    fn known_properties_are_consistent() {
        for (i, k) in KNOWN.iter().enumerate() {
            assert!(KNOWN[..i].iter().all(|other| other.key != k.key), "{} is listed twice", k.key);
            assert!(!k.doc.is_empty() && !k.doc_vi.is_empty());
            if let Kind::Choice(values) = k.kind {
                assert!(values.contains(&k.default), "{}", k.key);
            }
            if k.kind == Kind::Boolean {
                assert!(boolean(k.default).is_some(), "{}", k.key);
            }
        }
        assert!(known_property(MULTILINE_STEP).unwrap().experimental);
    }
}
