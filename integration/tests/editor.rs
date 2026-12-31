//! Layer 2 — the editor. A specification of the project as the IDE's editor sees it: every
//! answer comes from `dist/plugin.wasm` running in the IDE's sandbox, through the calls the
//! editor makes.
mod common;
use common::{ID, Ide, WINDOW};
use ide_core::{CancellationToken, LanguageId, Pos, Range};

const SPEC: &str = "specs/orders/checkout.spec";

#[tokio::test(flavor = "multi_thread")]
async fn files_open_in_the_plugins_languages() {
    let ide = Ide::start().await;
    let spec = ide_host::ops::doc::doc_open(&ide.host, WINDOW, ide.path(SPEC)).await.unwrap();
    assert_eq!(spec.language.as_str(), "gauge");
    let concept = ide_host::ops::doc::doc_open(&ide.host, WINDOW, ide.path("specs/concepts/shop.cpt")).await.unwrap();
    assert_eq!(concept.language.as_str(), "gauge-concept");
}

#[tokio::test(flavor = "multi_thread")]
async fn code_is_coloured_with_kinds_the_default_schemes_colour() {
    let ide = Ide::start().await;
    let text = ide.text(SPEC);
    let tokens = ide.plugins.syntax_provider().highlights(&LanguageId::new("gauge"), &text).expect("highlights");
    let kind_of = |needle: &str| {
        let at = text.find(needle).unwrap() as u32;
        tokens.iter().find(|t| t.start <= at && at < t.end).map(|t| t.kind.clone())
    };
    assert_eq!(kind_of("Thanh toán đơn hàng").as_deref(), Some("keyword"));
    assert_eq!(kind_of("Áp dụng ưu đãi").as_deref(), Some("function"));
    assert_eq!(kind_of("<email>").as_deref(), Some("property"));
    assert_eq!(kind_of("customers.csv").as_deref(), Some("string-special"));
    assert_eq!(kind_of("\"Xác nhận đơn hàng\"").as_deref(), Some("string"));
    // Plain step text is not a token; these kinds look like plain text in the default schemes.
    assert_eq!(kind_of("Đăng nhập với email"), None);
    for token in &tokens {
        assert!(!["variable", "type", "operator", "parameter"].contains(&token.kind.as_str()), "{token:?}");
        assert!(token.start < token.end && token.end as usize <= text.len());
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn structure_and_folds() {
    let ide = Ide::start().await;
    let text = ide.text(SPEC);
    let syntax = ide.plugins.syntax_provider();
    let outline = syntax.outline(&LanguageId::new("gauge"), &text).unwrap();
    let names: Vec<&str> = outline.iter().map(|s| s.name.as_str()).collect();
    assert_eq!(
        names,
        ["Thanh toán đơn hàng", "Áp dụng ưu đãi theo hạng thành viên", "Tính phí giao hàng", "Gửi email xác nhận"]
    );
    assert!(outline[1..].iter().all(|s| s.parent == Some(0)));
    let folds = syntax.folding(&LanguageId::new("gauge"), &text).unwrap();
    assert!(folds.iter().any(|f| (f.start_line, f.end_line) == (8, 21)), "{folds:?}");
}

#[tokio::test(flavor = "multi_thread")]
async fn completion_offers_steps_concepts_and_columns() {
    let ide = Ide::start().await;
    let doc = ide.doc(SPEC);
    let labels = |at: Pos| -> Vec<String> {
        ide.plugins.provide_completion(&doc, at, None).into_iter().map(|(_, item)| item.label).collect()
    };
    let steps = labels(Pos::new(6, 4));
    assert!(steps.iter().any(|l| l == "Mở giỏ hàng của <customer>"), "{steps:?}");
    assert!(steps.iter().any(|l| l == "Mở trang <page>"), "{steps:?}");
    // Inside `<`: the columns of the data table.
    let line = doc.text.lines().nth(5).unwrap();
    let col = line.encode_utf16().count() as u32 - "email>".encode_utf16().count() as u32;
    let columns = labels(Pos::new(5, col));
    for column in ["name", "email", "tier", "city", "cart_total"] {
        assert!(columns.iter().any(|l| l == column), "{column} in {columns:?}");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn hover_definition_markers_and_links() {
    let ide = Ide::start().await;
    let doc = ide.doc(SPEC);
    let hover = ide.plugins.provide_hover(&doc, Pos::new(12, 10));
    assert!(hover[0].markdown.starts_with("**Concept** `Thanh toán giỏ hàng trị giá <total>"), "{}", hover[0].markdown);
    // Where it is defined is a link that opens the file at that line (it was text in code letters).
    assert!(hover[0].markdown.contains("Defined in [specs/concepts/shop.cpt:1](file://"), "{}", hover[0].markdown);
    assert!(hover[0].markdown.contains("specs/concepts/shop.cpt#L1)"), "{}", hover[0].markdown);
    // A data file: its content, named by its path in the project.
    let file = ide.plugins.provide_hover(&doc, Pos::new(3, 10));
    assert!(file[0].markdown.contains("data/customers.csv"), "{}", file[0].markdown);
    assert!(
        !file[0].markdown.contains(&*ide.root.to_string_lossy()),
        "an absolute path is shown: {}",
        file[0].markdown
    );

    let definition = ide.plugins.provide_definition(&doc, Pos::new(12, 10));
    assert_eq!(definition[0].path, ide.path("specs/concepts/shop.cpt"));
    assert_eq!(definition[0].range.start.line, 0);

    let markers = ide.plugins.provide_line_markers(&doc);
    let on = |line: u32| markers.iter().find(|(_, m)| m.line == line).map(|(_, m)| m.icon.clone().unwrap_or_default());
    // A step this project implements has no marker (one on every line said nothing); a
    // concept keeps its own.
    assert_eq!(on(5), None, "a step of the project's own code has no marker");
    assert_eq!(on(6).as_deref(), Some("navigate"));
    assert_eq!(on(34), None, "a step without implementation has no marker");

    let links = ide.plugins.language_document_links(&doc);
    let targets: Vec<String> =
        links.iter().map(|l| serde_json::to_value(l).unwrap()["target"].as_str().unwrap().to_owned()).collect();
    for file in ["data/customers.csv", "data/shipping_fees.csv", "data/invoice_note.txt"] {
        assert!(targets.iter().any(|t| t.ends_with(file)), "{file} in {targets:?}");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn problems_are_reported_like_gauge_validate() {
    let ide = Ide::start().await;
    // A step that is not in the sources is called unimplemented once Gauge's runner had its
    // say (a library may implement it). The stand-in `gauge` has no runner: the plugin sees
    // that at once or the next time it is called, and then says everything.
    let mut found = serde_json::Value::Null;
    for _ in 0..20 {
        // (The step nothing implements is published, the error of the file is answered.)
        found = serde_json::to_value(ide.problems(SPEC)).unwrap();
        if found.to_string().contains("implementation not found") {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(250)).await;
    }
    let list = found.as_array().unwrap();
    let summary: Vec<(String, String, u64)> = list
        .iter()
        .map(|d| {
            (
                d["severity"].as_str().unwrap().to_owned(),
                d["message"].as_str().unwrap().to_owned(),
                d["range"]["start"]["line"].as_u64().unwrap(),
            )
        })
        .collect();
    assert_eq!(
        summary,
        [
            ("error".to_owned(), "Dynamic parameter <voucher> could not be resolved".to_owned(), 34),
            ("warning".to_owned(), "Step implementation not found".to_owned(), 34),
        ]
    );
    // A specification Gauge can parse has no error, whatever its steps lack.
    let other = ide.plugins.provide_diagnostics(&ide.doc("specs/account/login.spec"), &CancellationToken::new());
    let other = serde_json::to_string(&other).unwrap();
    assert!(!other.contains("\"severity\":\"error\""), "{other}");
}

#[tokio::test(flavor = "multi_thread")]
async fn run_buttons_lenses_and_quick_fixes() {
    let ide = Ide::start().await;
    let doc = ide.doc(SPEC);
    let gutter = serde_json::to_value(ide.plugins.language_gutter_actions(&doc, Some(&ide.root))).unwrap();
    let lines = |command: &str, icon: &str| -> Vec<u64> {
        let all = gutter.as_array().unwrap().iter();
        all.filter(|g| g[1]["command"] == command && g[1]["icon"] == icon).map(|g| g[1]["line"].as_u64().unwrap()).collect()
    };
    assert_eq!(lines("run-at", "run"), [0, 8, 23, 30]);
    // The first line of a table, and a step that takes a CSV file: the button that opens
    // it as a grid. A step that takes a text file: the button that opens the file.
    assert_eq!(lines("edit-table", "db-table"), [15, 26]);
    assert_eq!(lines("open-data", "file-text"), [28]);
    assert_eq!(gutter.as_array().unwrap().len(), 7, "{gutter}");

    let lenses = serde_json::to_value(ide.plugins.language_code_lenses(&doc)).unwrap();
    let titles: Vec<&str> = lenses.as_array().unwrap().iter().map(|l| l[1]["title"].as_str().unwrap()).collect();
    assert_eq!(titles.iter().filter(|t| **t == "▶ Run").count(), 4, "{titles:?}");
    assert_eq!(titles.iter().filter(|t| **t == "Debug").count(), 4, "{titles:?}");

    let at = Range::new(Pos::new(34, 5), Pos::new(34, 5));
    let fixes: Vec<String> = ide.plugins.provide_code_actions(&doc, at).into_iter().map(|(_, a)| a.title).collect();
    assert!(fixes.iter().any(|t| t.starts_with("Create step implementation")), "{fixes:?}");
    assert!(fixes.iter().any(|t| t.starts_with("Create concept")), "{fixes:?}");
}

#[tokio::test(flavor = "multi_thread")]
async fn format_lays_a_specification_out_like_gauge_format() {
    let ide = Ide::start().await;
    let untidy = "# Thanh toán\ntags: a,b\n*   Mở trang \"giỏ hàng\"\n## Hoá đơn\n* Hoá đơn hiển thị các dòng\n   |Mục|Giá trị|\n   |-|-|\n   |Kênh|website|\n";
    std::fs::write(ide.path("specs/untidy.spec"), untidy).unwrap();
    let doc = ide.doc("specs/untidy.spec");
    let options = serde_json::from_value(serde_json::json!({ "tabSize": 3, "insertSpaces": true })).unwrap();
    let edits = ide.plugins.language_format(ID, &doc, None, options).unwrap();
    let text: String = edits.iter().map(|e| e.new_text.clone()).collect();
    assert!(!edits.is_empty());
    assert!(text.contains("tags: a, b"), "{text}");
    assert!(text.contains("* Mở trang \"giỏ hàng\""), "{text}");
    // Gauge measures a header in bytes: columns with accented headers come out wider.
    assert!(text.contains("\n\n   |Mục  |Giá trị   |\n   |-----|----------|\n   |Kênh |website   |\n"), "{text:?}");
}
