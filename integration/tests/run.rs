//! Layer 4 — running. What the IDE is asked to start, argument by argument, when the user
//! runs from the gutter, the preview, the run options or Run Anything; and how the output
//! of a run becomes the test tree. `gauge` itself is a stand-in: no specification is run.
mod common;
use common::{ID, Ide, WINDOW};
use serde_json::{Value, json};

const SPEC: &str = "specs/orders/checkout.spec";
const BASE: [&str; 3] = ["run", "--machine-readable", "--hide-suggestion"];

fn args(request: &Value) -> Vec<String> {
    request["config"]["args"].as_array().unwrap().iter().map(|a| a.as_str().unwrap().to_owned()).collect()
}

fn with(extra: &[&str]) -> Vec<String> {
    BASE.iter().chain(extra).map(|a| (*a).to_owned()).collect()
}

fn save_profile(ide: &Ide, profile: Value) {
    let options = json!({ "active": "p", "profiles": [profile] });
    ide.page("run-options", json!({ "op": "save", "id": "s", "options": options }), ide.invocation(None));
}

#[tokio::test(flavor = "multi_thread")]
async fn the_ide_lists_the_run_configurations_of_the_project() {
    let ide = Ide::start().await;
    let configs = serde_json::to_value(ide.plugins.run_detection().detect(&ide.root)).unwrap();
    let names: Vec<&str> = configs.as_array().unwrap().iter().map(|c| c["name"].as_str().unwrap()).collect();
    assert_eq!(
        names,
        [
            "Gauge: Specifications",
            "Gauge: Specifications in Parallel",
            "Gauge: Failed Scenarios",
            "Gauge: Repeat Last Run",
            "Gauge: Debug Specifications",
            "Gauge: Validate",
        ]
    );
    for config in configs.as_array().unwrap() {
        assert_eq!(config["command"], "gauge");
        assert_eq!(config["cwd"], ide.root.to_string_lossy().as_ref());
        assert!(config["id"].as_str().unwrap().starts_with("plugin:sj96.gauge:gauge."));
    }
    // A Java runner waits for a remote debugger on the configured port.
    let debug = configs.as_array().unwrap().iter().find(|c| c["id"] == "plugin:sj96.gauge:gauge.debug").unwrap();
    assert_eq!(debug["env"]["GAUGE_DEBUG_OPTS"], "5005");
}

#[tokio::test(flavor = "multi_thread")]
async fn the_gutter_button_runs_the_scenario_under_it() {
    let ide = Ide::start().await;
    let request = ide.run_request("run-at", Some(&ide.place(SPEC, 23)), ide.invocation(None)).unwrap();
    assert_eq!(request["kind"], "run");
    assert_eq!(request["debug"], false);
    assert_eq!(request["config"]["id"], "plugin:sj96.gauge:gauge.run");
    assert_eq!(request["config"]["isTest"], true);
    assert_eq!(args(&request), with(&["specs/orders/checkout.spec:24"]));

    // The caret inside a scenario: that scenario, by the line of its heading.
    let request = ide.run_request("run-scenario", None, ide.invocation(Some((SPEC, 12)))).unwrap();
    assert_eq!(args(&request), with(&["specs/orders/checkout.spec:9"]));
    // The whole file, and the whole project.
    let request = ide.run_request("run-file", None, ide.invocation(Some((SPEC, 12)))).unwrap();
    assert_eq!(args(&request), with(&["specs/orders/checkout.spec"]));
    let request = ide.run_request("run-all", None, ide.invocation(None)).unwrap();
    assert_eq!(args(&request), with(&[]));
}

#[tokio::test(flavor = "multi_thread")]
async fn the_active_profile_is_part_of_every_run_the_ide_starts() {
    let ide = Ide::start().await;
    save_profile(
        &ide,
        json!({ "id": "p", "name": "Smoke", "environments": ["staging", "ci"], "tags": "smoke & !slow",
                "tableRows": "1-3", "parallel": true, "streams": 4, "retries": 2, "verbose": true }),
    );
    let profile = [
        "--env",
        "staging,ci",
        "--tags",
        "smoke & !slow",
        "--table-rows",
        "1-3",
        "--parallel",
        "-n",
        "4",
        "--max-retries-count",
        "2",
        "--verbose",
    ];
    let request = ide.run_request("run-at", Some(&ide.place(SPEC, 8)), ide.invocation(None)).unwrap();
    let expected: Vec<&str> = profile.iter().copied().chain(["specs/orders/checkout.spec:9"]).collect();
    assert_eq!(args(&request), with(&expected));

    // The row chosen in the preview replaces the rows of the profile.
    ide.open(SPEC).await;
    let row = json!({ "op": "run", "line": 8, "rows": "5", "file": ide.path(SPEC) });
    let request = ide.page_run_request("preview", row, ide.invocation(Some((SPEC, 0)))).unwrap();
    let line = args(&request).join(" ");
    assert!(line.contains("--table-rows 5 specs/orders/checkout.spec:9"), "{line}");
    assert!(!line.contains("1-3"), "{line}");

    // One process to attach to: a debug run is not parallel. `--failed` takes nothing else.
    let request = ide.run_request("debug-at", Some(&ide.place(SPEC, 8)), ide.invocation(None)).unwrap();
    assert!(!args(&request).contains(&"--parallel".to_owned()), "{:?}", args(&request));
    assert_eq!(request["config"]["env"]["GAUGE_DEBUG_OPTS"], "5005");
    let request = ide.run_request("run-failed", None, ide.invocation(None)).unwrap();
    assert_eq!(args(&request), ["run", "--failed", "--machine-readable"]);

    // The buttons of the run options page.
    let manifest = ide.path("manifest.json");
    let request = ide
        .page_run_request("run-options", json!({ "op": "run-all", "manifest": manifest }), ide.invocation(None))
        .unwrap();
    assert_eq!(args(&request), with(&profile));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_project_that_is_not_trusted_runs_nothing() {
    let ide = Ide::start_untrusted().await;
    let refused = ide.run_request("run-at", Some(&ide.place(SPEC, 8)), ide.invocation(None)).unwrap_err();
    assert!(refused.contains("Restricted Mode"), "{refused}");
    assert!(ide.plugins.run_detection().detect(&ide.root).is_empty());
    // Reading still works: the editor features do not need trust.
    let doc = ide.doc(SPEC);
    assert!(!ide.plugins.provide_completion(&doc, ide_core::Pos::new(6, 4), None).is_empty());
}

#[tokio::test(flavor = "multi_thread")]
async fn the_output_of_a_run_becomes_the_test_tree() {
    let ide = Ide::start().await;
    let config = "plugin:sj96.gauge:gauge.run";
    ide.run_request("run-all", None, ide.invocation(None)).unwrap();
    let output = ide.sample_output();
    // The output arrives in pieces, cut anywhere.
    let middle = output.char_indices().nth(output.chars().count() / 2).unwrap().0;
    let mut events = Vec::new();
    for chunk in [&output[..middle], &output[middle..]] {
        events.extend(
            ide.plugins.parse_test_results(WINDOW, config, chunk.to_owned()).unwrap().expect("a test configuration"),
        );
    }
    let shown: Vec<String> = events.iter().map(|e| format!("{e:?}")).collect();
    let count = |what: &str| shown.iter().filter(|e| e.contains(what)).count();
    assert_eq!(count("Passed("), 2);
    assert_eq!(count("Failed("), 1);
    assert!(shown.iter().any(|e| e.starts_with("Failed(") && e.contains("Step implementation not found")));

    // "Rerun" on one scenario of the tree: only that scenario, with the options of the run.
    let tests = vec![vec!["Thanh toán đơn hàng".to_owned(), "Gửi email xác nhận".to_owned()]];
    let again = ide.plugins.select_tests(WINDOW, config, tests).unwrap().expect("arguments");
    // By the path Gauge reported it with.
    let scenario = format!("{}:31", ide.path(SPEC).to_string_lossy());
    assert_eq!(again, with(&[&scenario]));
}

#[tokio::test(flavor = "multi_thread")]
async fn run_anything_suggests_and_runs_gauge_lines() {
    let ide = Ide::start().await;
    let root = Some(ide.root.clone());
    let suggest = |text: &str| -> Vec<String> {
        ide.plugins
            .run_anything_suggest(ID, WINDOW, root.clone(), "gauge", text)
            .unwrap()
            .into_iter()
            .map(|i| i.label)
            .collect()
    };
    // Specifications are suggested once the project was read (nothing is read while the
    // user types); the Gauge tree does that.
    ide.plugins.render_view(ID, "specs", None, ide.invocation(None)).unwrap();
    let flags = suggest("gauge run --");
    assert!(flags.contains(&"gauge run --failed".to_owned()), "{flags:?}");
    let specs = suggest("gauge run specs/orders/ch");
    assert!(specs.iter().any(|s| s.ends_with("specs/orders/checkout.spec")), "{specs:?}");
    // Lines of another program never reach the plugin.
    assert!(ide.plugins.run_anything_suggest(ID, WINDOW, root.clone(), "npm", "npm run").is_err());
}
