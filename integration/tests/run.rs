//! Layer 4 — running. What the IDE is asked to start, argument by argument, when the user
//! runs from the gutter, the preview or Run Anything, and the form of a run configuration in
//! Edit Configurations. `gauge` itself is a stand-in here: no specification is run (real
//! runs, and the test tree they make, are in `gauge.rs`).
mod common;
use common::{ID, Ide, WINDOW};
use serde_json::{Value, json};

const SPEC: &str = "specs/orders/checkout.spec";
const BASE: [&str; 4] = ["run", "--simple-console", "--verbose", "--hide-suggestion"];

fn args_of(request: &Value) -> Vec<String> {
    request["config"]["args"].as_array().unwrap().iter().map(|a| a.as_str().unwrap().to_owned()).collect()
}

fn with(extra: &[&str]) -> Vec<String> {
    BASE.iter().chain(extra).map(|a| (*a).to_owned()).collect()
}

#[tokio::test(flavor = "multi_thread")]
async fn the_ide_lists_the_run_configurations_of_the_project() {
    let ide = Ide::start().await;
    let configs = serde_json::to_value(ide.plugins.run_detection().detect(&ide.root)).unwrap();
    let names: Vec<&str> = configs.as_array().unwrap().iter().map(|c| c["name"].as_str().unwrap()).collect();
    // One for each folder and each specification too: the IDE names the tab of a run after
    // its configuration, so a run of one file is told from a run of another.
    let own = ["Gauge: specs", "Gauge: specs/account", "Gauge: specs/orders", "Gauge: login.spec", "Gauge: checkout.spec", "Gauge: refund.spec"];
    for name in own {
        assert!(names.contains(&name), "{name} in {names:?}");
    }
    let checkout = configs.as_array().unwrap().iter().find(|c| c["name"] == "Gauge: checkout.spec").unwrap();
    assert_eq!(checkout["args"].as_array().unwrap().last().unwrap(), "specs/orders/checkout.spec");
    assert_eq!(checkout["isTest"], true);
    assert_eq!(
        names[..6],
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
    assert_eq!(args_of(&request), with(&["specs/orders/checkout.spec:24"]));

    // The caret inside a scenario: that scenario, by the line of its heading.
    let request = ide.run_request("run-scenario", None, ide.invocation(Some((SPEC, 12)))).unwrap();
    assert_eq!(args_of(&request), with(&["specs/orders/checkout.spec:9"]));
    // The whole file, and the whole project.
    let request = ide.run_request("run-file", None, ide.invocation(Some((SPEC, 12)))).unwrap();
    assert_eq!(args_of(&request), with(&["specs/orders/checkout.spec"]));
    assert_eq!(request["config"]["name"], "Gauge: checkout.spec", "the tab of the run is named after the file");
    let request = ide.run_request("run-all", None, ide.invocation(None)).unwrap();
    assert_eq!(args_of(&request), with(&[]));
}

#[tokio::test(flavor = "multi_thread")]
async fn the_form_of_a_run_configuration_turns_arguments_into_fields_and_back() {
    let ide = Ide::start().await;
    // The IDE declares the form for Gauge's configurations (Run › Edit Configurations…).
    let manifest = std::fs::read_to_string(common::repo().join("plugin.toml")).unwrap();
    assert!(manifest.contains("[[contributes.runConfigTypes]]") && manifest.contains("matchConfigPrefix = \"gauge.\""));
    // The form's page asks the plugin, through the IDE, what the arguments mean.
    let args = with(&["--env", "ci", "--parallel", "-n", "2", "--color"]);
    let model = ide.page("run-config", json!({ "op": "load", "id": "1", "args": args }), ide.invocation(None));
    let model = model.iter().find(|m| m["op"] == "data").expect("an answer");
    assert_eq!(model["shape"], "run");
    assert_eq!(model["options"]["environments"], json!(["ci"]));
    assert_eq!((&model["options"]["parallel"], &model["options"]["streams"]), (&json!(true), &json!(2)));
    assert_eq!(model["options"]["arguments"], "--color");
    assert_eq!(model["environments"], json!(["ci", "default", "staging"]), "what the project offers");
    // The user changes fields: the arguments the page hands back to the IDE.
    let options = json!({ "environments": ["staging", "ci"], "tags": "smoke & !slow", "tableRows": "1-3",
                          "parallel": true, "streams": 4, "retries": 2 });
    let saved = ide.page("run-config", json!({ "op": "save", "id": "2", "args": args, "options": options }), ide.invocation(None));
    let saved = saved.iter().find(|m| m["op"] == "data").expect("an answer");
    let expected = with(&[
        "--env", "staging,ci", "--tags", "smoke & !slow", "--table-rows", "1-3", "--parallel", "-n", "4",
        "--max-retries-count", "2",
    ]);
    assert_eq!(saved["args"], json!(expected));

    // What a run asks for itself comes after the configuration's arguments: the row chosen
    // in the preview.
    ide.open(SPEC).await;
    let row = json!({ "op": "run", "line": 8, "rows": "5", "file": ide.path(SPEC) });
    let request = ide.page_run_request("preview", row, ide.invocation(Some((SPEC, 0)))).unwrap();
    let line = args_of(&request).join(" ");
    assert!(line.ends_with("--table-rows 5 specs/orders/checkout.spec:9"), "{line}");

    // A Java runner waits for a debugger; `--failed` takes nothing else.
    let request = ide.run_request("debug-at", Some(&ide.place(SPEC, 8)), ide.invocation(None)).unwrap();
    assert_eq!(request["config"]["env"]["GAUGE_DEBUG_OPTS"], "5005");
    let request = ide.run_request("run-failed", None, ide.invocation(None)).unwrap();
    assert_eq!(args_of(&request), ["run", "--failed", "--simple-console", "--verbose"]);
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

/// The Project view's menu: Run / Debug on what is selected there, a folder or several files.
#[tokio::test(flavor = "multi_thread")]
async fn the_selection_of_the_project_view_runs_as_one_run_of_the_ide() {
    let ide = Ide::start().await;
    let manifest = std::fs::read_to_string(common::repo().join("plugin.toml")).unwrap();
    for command in ["run-selection", "debug-selection"] {
        let entry = format!("menu = \"projectView.context\"\ncommand = \"{command}\"\nwhen");
        assert!(manifest.contains(&entry), "{command} is directly in the Project view's menu, not in a submenu");
    }
    let selected = |paths: &[&str]| {
        let mut invocation = ide.invocation(None);
        invocation.selected_paths = paths.iter().map(|rel| ide.path(rel)).collect();
        invocation
    };
    let first = |rel: &str| ide.path(rel).to_string_lossy().into_owned();

    // A folder: everything in it.
    let request = ide.run_request("run-selection", Some(&first("specs/orders")), selected(&["specs/orders"])).unwrap();
    assert_eq!(request["config"]["name"], "Gauge: specs/orders", "the tab of the run is named after the folder");
    assert_eq!(request["config"]["isTest"], true, "the IDE's test tree, Rerun and Stop");
    assert_eq!(args_of(&request), with(&["specs/orders"]));

    // Several files and a folder, selected together: one run for all of them. What is not a
    // specification is left out and said; a file inside a selected folder is not run twice.
    let many = ["specs/orders/checkout.spec", "specs/account/login.spec", "specs/account", "data/customers.csv"];
    let request = ide.run_request("run-selection", Some(&first(many[0])), selected(&many)).unwrap();
    assert_eq!(args_of(&request), with(&["specs/orders/checkout.spec", "specs/account"]));
    assert_eq!(request["config"]["name"], "Gauge: Specifications", "several things: the shared configuration");
    assert_eq!(request["debug"], false);

    // Debug, the same way.
    let two = ["specs/orders/checkout.spec", "specs/orders/discount.spec"];
    let request = ide.run_request("debug-selection", Some(&first(two[0])), selected(&two)).unwrap();
    assert_eq!(request["config"]["id"], "plugin:sj96.gauge:gauge.debug");
    let args = args_of(&request);
    assert!(args.ends_with(&["specs/orders/checkout.spec".to_owned(), "specs/orders/discount.spec".to_owned()]), "{args:?}");

    // Nothing of Gauge in the selection: said, nothing started.
    let none = ["data/customers.csv", "README.md"];
    let error = ide.run_request("run-selection", Some(&first(none[0])), selected(&none)).unwrap_err();
    assert!(error.contains("Nothing to run in the selection"), "{error}");
}
