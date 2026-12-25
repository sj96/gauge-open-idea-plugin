//! Layer 5 — real Gauge. The specifications of `integration/gauge/project` are really run
//! by the `gauge` that `integration/gauge/setup.sh` installs (Java runner, html-report,
//! json-report): the plugin says what to run, Gauge runs it, the plugin reads Gauge's log
//! into the test tree, and the tree is judged against what Gauge's own reports say
//! (`reports/json-report/result.json`, `reports/html-report/index.html`).
mod common;
use common::{Ide, WINDOW};
use serde_json::Value;
use std::collections::BTreeMap;

const CONFIG: &str = "plugin:sj96.gauge:gauge.run";

/// The test tree the IDE builds of the events: suite → test → (status, failure message, line).
#[derive(Default, Debug)]
struct Tree {
    /// id → (name, parent id)
    names: BTreeMap<String, (String, Option<String>)>,
    /// (suite, test) → status
    results: BTreeMap<(String, String), String>,
    failures: BTreeMap<(String, String), (String, Option<(String, u32)>)>,
    output: String,
}

/// Runs `request` with real Gauge and gives its log to the plugin in pieces, as the IDE does.
fn run(ide: &Ide, request: &Value) -> (String, Tree) {
    let log = ide.execute(request);
    let mut tree = Tree::default();
    // The log arrives in pieces cut anywhere, not line by line.
    let mut rest = log.as_str();
    let mut events = Vec::new();
    while !rest.is_empty() {
        let mut cut = rest.len().min(97);
        while !rest.is_char_boundary(cut) {
            cut += 1;
        }
        let (chunk, tail) = rest.split_at(cut);
        rest = tail;
        events.extend(ide.plugins.parse_test_results(WINDOW, CONFIG, chunk.to_owned()).unwrap().expect("a test run"));
    }
    for event in events {
        let event = serde_json::to_value(&event).unwrap();
        let id = event["id"].as_str().unwrap_or_default().to_owned();
        let key = |tree: &Tree| {
            let (name, parent) = tree.names.get(&id).cloned().unwrap_or_default();
            let suite = parent.and_then(|p| tree.names.get(&p).map(|s| s.0.clone())).unwrap_or_default();
            (suite, name)
        };
        match event["type"].as_str().unwrap() {
            "suiteStarted" | "testStarted" => {
                let parent = event["parent"].as_str().map(str::to_owned);
                tree.names.insert(id, (event["name"].as_str().unwrap().to_owned(), parent));
            }
            "passed" => {
                // A suite passes too; only tests (they have a parent) are counted.
                if tree.names.get(&id).is_some_and(|n| n.1.is_some()) {
                    tree.results.insert(key(&tree), "passed".into());
                }
            }
            "failed" => {
                if tree.names.get(&id).is_some_and(|n| n.1.is_some()) {
                    let at = event["location"].as_object().map(|l| {
                        let line = l["range"]["start"]["line"].as_u64().unwrap_or(0) as u32;
                        (l["path"].as_str().unwrap_or_default().to_owned(), line)
                    });
                    tree.failures.insert(key(&tree), (event["message"].as_str().unwrap().to_owned(), at));
                    tree.results.insert(key(&tree), "failed".into());
                }
            }
            "skipped" => {
                tree.results.insert(key(&tree), "skipped".into());
            }
            "output" => tree.output.push_str(event["text"].as_str().unwrap_or_default()),
            _ => {}
        }
    }
    (log, tree)
}

/// What Gauge's json-report says of the run: (specification, scenario) → status. A scenario
/// run for each row of a data table is there once for each row.
fn json_report(ide: &Ide) -> (Value, Vec<(String, String, String, i64)>) {
    let text = std::fs::read_to_string(ide.path("reports/json-report/result.json")).expect("json-report wrote result.json");
    let report: Value = serde_json::from_str(&text).unwrap();
    let mut scenarios = Vec::new();
    for spec in report["specResults"].as_array().unwrap() {
        let file = spec["fileName"].as_str().unwrap().to_owned();
        for scenario in spec["scenarios"].as_array().unwrap() {
            scenarios.push((
                file.clone(),
                scenario["scenarioHeading"].as_str().unwrap().to_owned(),
                scenario["executionStatus"].as_str().unwrap().to_owned(),
                scenario["tableRowIndex"].as_i64().unwrap_or(-1),
            ));
        }
    }
    (report, scenarios)
}

#[tokio::test(flavor = "multi_thread")]
async fn the_test_tree_of_a_real_run_agrees_with_gauges_reports() {
    let ide = Ide::start_real().await;
    let request = ide.run_request("run-all", None, ide.invocation(None)).unwrap();
    // A log for people: no --machine-readable.
    let args: Vec<&str> = request["config"]["args"].as_array().unwrap().iter().map(|a| a.as_str().unwrap()).collect();
    assert_eq!(args, ["run", "--simple-console", "--verbose", "--hide-suggestion"]);
    let (log, tree) = run(&ide, &request);
    assert!(!log.trim_start().starts_with('{'), "the console shows messages, not JSON:\n{log}");
    assert!(log.contains("# Checkout") && log.contains("## Member discount"), "{log}");

    let (report, scenarios) = json_report(&ide);
    // The totals: what the tree shows is what Gauge counted.
    let count = |status: &str| tree.results.values().filter(|s| *s == status).count() as u64;
    assert_eq!(count("passed"), report["passedScenariosCount"].as_u64().unwrap(), "{tree:#?}\n{log}");
    assert_eq!(count("failed"), report["failedScenariosCount"].as_u64().unwrap(), "{tree:#?}\n{log}");
    assert_eq!(count("skipped"), report["skippedScenariosCount"].as_u64().unwrap());
    assert_eq!((count("passed"), count("failed")), (10, 1), "the fixture: 11 scenario runs, one really fails");
    assert_eq!(tree.results.len(), scenarios.len(), "one test for every scenario run\n{tree:#?}");

    // Scenario by scenario. Two specifications are both headed "Login": the tree names
    // each with its file, so that neither hides the other.
    let suites: Vec<&str> = tree.names.values().filter(|n| n.1.is_none()).map(|n| n.0.as_str()).collect();
    assert!(suites.contains(&"Login (specs/account/login.spec)"), "{suites:?}");
    assert!(suites.contains(&"Login (specs/admin/login.spec)"), "{suites:?}");
    let root = ide.root.to_string_lossy().to_string();
    for (file, scenario, status, row) in &scenarios {
        let rel = file.strip_prefix(&format!("{root}/")).unwrap_or(file);
        let found: Vec<_> = tree
            .results
            .iter()
            .filter(|((suite, test), _)| {
                let same_file = suite.contains(rel) || !suite.contains(".spec");
                let same_name = if *row >= 0 { test.starts_with(&format!("{scenario} [")) } else { test == scenario };
                same_file && same_name
            })
            .collect();
        assert!(!found.is_empty(), "{rel} › {scenario} is in Gauge's report, not in the tree: {:#?}", tree.results);
        assert!(found.iter().all(|(_, s)| *s == status), "{rel} › {scenario}: Gauge says {status}, the tree {found:?}");
        // A scenario of a data table: one test for each row Gauge ran it for.
        if *row >= 0 {
            let rows = scenarios.iter().filter(|s| s.0 == *file && s.1 == *scenario).count();
            assert_eq!(found.len(), rows, "{scenario}: {found:?}");
        }
    }

    // The failure: the message Gauge's report has, at the step that failed.
    let failed = scenarios.iter().find(|s| s.2 == "failed").unwrap();
    assert_eq!(failed.1, "Refund more than was paid");
    let (message, at) = &tree.failures[&("Refund".to_owned(), failed.1.clone())];
    let reported = report.to_string();
    assert!(message.contains("cannot refund 700: only 500 was paid"), "{message}");
    assert!(reported.contains("cannot refund 700: only 500 was paid"));
    let (path, line) = at.clone().expect("the failure has a place");
    assert!(path.ends_with("specs/orders/refund.spec"), "{path}");
    let text = ide.text("specs/orders/refund.spec");
    assert!(text.lines().nth(line as usize).unwrap().starts_with("* Refund \"700\""), "line {line}: {text}");
    // What the steps printed is the output of their test, as text.
    assert!(tree.output.contains("refunded 500"), "{}", tree.output);

    // The html-report of the same run: the page a person opens (Gauge: Open HTML Report).
    let html = std::fs::read_to_string(ide.path("reports/html-report/index.html")).expect("html-report wrote index.html");
    for heading in ["Checkout", "Refund", "Login"] {
        assert!(html.contains(heading), "the html report lists {heading}");
    }
    assert!(log.contains("Successfully generated html-report"), "{log}");
}

#[tokio::test(flavor = "multi_thread")]
async fn one_scenario_run_from_the_gutter_is_the_only_one_gauge_runs() {
    let ide = Ide::start_real().await;
    let text = ide.text("specs/orders/refund.spec");
    let line = text.lines().position(|l| l.starts_with("## Refund more than was paid")).unwrap() as u32;
    let request = ide.run_request("run-at", Some(&ide.place("specs/orders/refund.spec", line)), ide.invocation(None)).unwrap();
    let (log, tree) = run(&ide, &request);
    let (report, scenarios) = json_report(&ide);
    assert_eq!(scenarios.len(), 1, "{log}");
    assert_eq!((scenarios[0].1.as_str(), scenarios[0].2.as_str()), ("Refund more than was paid", "failed"));
    assert_eq!(report["failedScenariosCount"], 1);
    assert_eq!(tree.results.len(), 1, "{tree:#?}");
    assert_eq!(tree.results[&("Refund".to_owned(), "Refund more than was paid".to_owned())], "failed");

    // "Rerun" on that test in the tree: the arguments the plugin gives run it again.
    let tests = vec![vec!["Refund".to_owned(), "Refund more than was paid".to_owned()]];
    let again = ide.plugins.select_tests(WINDOW, CONFIG, tests).unwrap().expect("arguments");
    let mut request = request.clone();
    request["config"]["args"] = serde_json::json!(again);
    let (_, tree) = run(&ide, &request);
    assert_eq!(tree.results.len(), 1, "{tree:#?}");
    let (_, scenarios) = json_report(&ide);
    assert_eq!(scenarios.len(), 1);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_row_chosen_in_the_preview_is_the_only_row_gauge_runs() {
    let ide = Ide::start_real().await;
    let spec = "specs/orders/checkout.spec";
    ide.open(spec).await;
    let text = ide.text(spec);
    let line = text.lines().position(|l| l.starts_with("## Member discount")).unwrap();
    let row = serde_json::json!({ "op": "run", "line": line, "rows": "2", "file": ide.path(spec) });
    let request = ide.page_run_request("preview", row, ide.invocation(Some((spec, 0)))).unwrap();
    let (log, tree) = run(&ide, &request);
    let (report, scenarios) = json_report(&ide);
    // Row 2 of customers.csv is Binh; Gauge counts rows from 0 in its report, and lists the
    // rows it left out as skipped.
    let scenarios: Vec<_> = scenarios.into_iter().filter(|s| s.2 != "skipped").collect();
    assert_eq!(scenarios.len(), 1, "{log}");
    assert_eq!((scenarios[0].1.as_str(), scenarios[0].3), ("Member discount", 1));
    assert_eq!(report["passedScenariosCount"], 1);
    assert_eq!(tree.results.len(), 1, "{tree:#?}");
    let name = &tree.results.keys().next().unwrap().1;
    assert!(name.starts_with("Member discount [") && name.contains("Binh"), "{name}");
}

/// A data table under the heading of a scenario (not of the specification): Gauge runs that
/// scenario once for each row, and the other scenarios of the file once.
#[tokio::test(flavor = "multi_thread")]
async fn a_scenario_with_its_own_data_table_is_one_test_for_each_row() {
    let ide = Ide::start_real().await;
    let rel = "specs/account/greeting.spec";
    let text = "# Greeting\n\n## Greets by name\n\n   |name|words          |\n   |----|---------------|\n   |amy |Hello, amy     |\n   |zed |Good bye, zed  |\n   |bob |Hello, bob     |\n\n* Sign in as <name>\n* The greeting reads <words>\n* Sign out\n\n## Greets one\n* Sign in as \"amy\"\n* Sign out\n";
    std::fs::write(ide.path(rel), text).unwrap();
    ide.open(rel).await;

    // The editor: the parameters of the steps are the columns of the scenario's table.
    let problems = ide.plugins.provide_diagnostics(&ide.doc(rel), &ide_core::CancellationToken::new());
    // (The note on the table that carries Edit Table… is no problem.)
    let messages: Vec<String> = problems
        .iter()
        .flat_map(|(_, list)| list.iter())
        .map(|d| d.message.clone())
        .filter(|m| !m.starts_with("Table: "))
        .collect();
    assert!(messages.is_empty(), "{messages:?}");
    let column = ide.plugins.provide_definition(&ide.doc(rel), ide_core::Pos::new(10, 15));
    assert_eq!(column.len(), 1, "{column:?}");
    assert_eq!((column[0].range.start.line, column[0].range.start.col), (4, 4), "<name> leads to the column of the table");

    let request = ide.run_request("run-file", Some(&ide.place(rel, 0)), ide.invocation(None)).unwrap();
    let (log, tree) = run(&ide, &request);
    let text = std::fs::read_to_string(ide.path("reports/json-report/result.json")).unwrap();
    let report: Value = serde_json::from_str(&text).unwrap();
    // What Gauge says it ran: (scenario, row of its own table, status).
    let mut ran: Vec<(String, i64, String)> = Vec::new();
    for scenario in report["specResults"][0]["scenarios"].as_array().unwrap() {
        ran.push((
            scenario["scenarioHeading"].as_str().unwrap().to_owned(),
            scenario["scenarioTableRowIndex"].as_i64().unwrap_or(-1),
            scenario["executionStatus"].as_str().unwrap().to_owned(),
        ));
    }
    ran.sort();
    println!("Gauge: {ran:?}\nthe tree: {:?}", tree.results);
    assert_eq!(ran.iter().filter(|r| r.0 == "Greets by name").map(|r| r.1).collect::<Vec<_>>(), [0, 1, 2], "{log}");
    assert_eq!(tree.results.len(), ran.len(), "one test for every run of a scenario\n{tree:#?}\n{log}");
    for (scenario, row, status) in &ran {
        let found: Vec<_> = tree
            .results
            .iter()
            .filter(|((_, test), _)| if *row >= 0 { test.starts_with(&format!("{scenario} [")) } else { test == scenario })
            .collect();
        assert!(!found.is_empty(), "{scenario} is not in the tree: {:#?}", tree.results);
        if *row < 0 {
            assert_eq!(found[0].1, status);
        }
    }
    // Row by row: the second greeting is wrong; the tree says which row it is, and the row
    // after it is a test of its own.
    let rows: Vec<(&String, &String)> = tree.results.iter().filter(|((_, t), _)| t.starts_with("Greets by name [")).map(|((_, t), s)| (t, s)).collect();
    assert_eq!(rows.len(), 3, "{rows:?}");
    let failed: Vec<&&String> = rows.iter().filter(|(_, s)| *s == "failed").map(|(t, _)| t).collect();
    assert_eq!(failed.len(), ran.iter().filter(|r| r.2 == "failed").count(), "{rows:?}");
    assert_eq!(failed.len(), 1, "{rows:?}");
    assert!(failed[0].contains("zed"), "{rows:?}");
    assert!(rows.iter().any(|(t, s)| t.contains("bob") && *s == "passed"), "{rows:?}");
}
