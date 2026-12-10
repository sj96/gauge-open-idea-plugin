//! Layer 6 — steps of a library. A Maven project (`integration/gauge/maven/shop`) uses steps
//! that a dependency implements (`integration/gauge/maven/library`, a jar in the local Maven
//! repository). The sources of the project do not show them: the plugin has the real `mvn`
//! prepare the class path and asks the real Gauge (`gauge daemon --lsp`, Java runner) which
//! steps it has. Judged against what `gauge validate` says of the same project.
mod common;
use common::{Ide, WINDOW};
use ide_core::{CancellationToken, Pos};

const SPEC: &str = "specs/shop.spec";
const WISHLIST: &str = "specs/wishlist.spec";

/// The tests install the same library and ask the same Gauge: one at a time.
static ONE_AT_A_TIME: std::sync::Mutex<()> = std::sync::Mutex::new(());

fn unimplemented(ide: &Ide, rel: &str) -> Vec<u32> {
    let found = ide.plugins.provide_diagnostics(&ide.doc(rel), &CancellationToken::new());
    let mut lines: Vec<u32> = found
        .iter()
        .flat_map(|(_, list)| list.iter())
        .filter(|d| d.message.contains("implementation not found"))
        .map(|d| d.range.start.line)
        .collect();
    lines.sort_unstable();
    lines
}

#[tokio::test(flavor = "multi_thread")]
async fn steps_of_a_maven_dependency_are_known_from_gauges_runner() {
    let _alone = ONE_AT_A_TIME.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let ide = Ide::start_maven().await;
    ide.open(SPEC).await;

    // The user asks Gauge's runner now (the plugin also does so by itself in the background).
    let said = ide.command("reload-steps", Some(&ide.place(SPEC, 0)), ide.invocation(None)).unwrap_or_default();
    println!("reload-steps: {said}");
    assert!(said.contains("5 step implementations, 4 of them in libraries"), "{said}");
    assert!(!said.contains("mvn"), "Maven prepared the class path without a problem: {said}");

    // Maven compiled the tests and copied the dependencies where the class path points.
    assert!(ide.path("target/test-classes/shop/Steps.class").is_file());
    let copied = std::fs::read_dir(ide.path("target/gauge-openidea")).unwrap().next().unwrap().unwrap().path();
    assert!(copied.join("shared-steps-1.0.0.jar").is_file(), "{}", copied.display());

    // The steps of the library are implemented; the one nobody wrote is not.
    assert_eq!(unimplemented(&ide, SPEC), Vec::<u32>::new());
    assert_eq!(unimplemented(&ide, WISHLIST), [4]);

    // Gauge's own verdict on the same project, with the same class path.
    // The IDE lists the run configurations again (as when the project is opened).
    ide.plugins.refresh_run_configurations(&ide.root);
    let configs = serde_json::to_value(ide.plugins.run_detection().detect(&ide.root)).unwrap();
    println!("{}", configs.as_array().unwrap().iter().map(|c| c["name"].to_string()).collect::<Vec<_>>().join(", "));
    let validate = configs.as_array().unwrap().iter().find(|c| c["name"] == "Gauge: Validate").unwrap().clone();
    let classpath = validate["env"]["gauge_custom_classpath"].as_str().expect("the class path of the runs").to_owned();
    assert!(classpath.len() < 4096 && classpath.ends_with("/*"), "{classpath}");
    let verdict = ide.execute(&serde_json::json!({ "config": { "args": ["validate"], "env": validate["env"] } }));
    let missing: Vec<&str> = verdict.lines().filter(|l| l.starts_with("[ValidationError]")).collect();
    assert_eq!(missing.len(), 1, "{verdict}");
    assert!(missing[0].contains("wishlist.spec:5") && missing[0].contains("Pay with a card"), "{verdict}");

    // The steps were read from the jar: named as their author wrote them, whatever value the
    // specification uses, with the class and the jar.
    let hover = ide.plugins.provide_hover(&ide.doc(SPEC), Pos::new(3, 6)).into_iter().map(|h| h.markdown).collect::<String>();
    println!("hover: {hover}");
    assert!(hover.contains("`Open the shop as <user>`"), "{hover}");
    assert!(hover.contains("`SharedSteps.open` — `shared-steps-1.0.0.jar`"), "{hover}");
    // Maven unpacked the sources of that jar: the step opens its implementation.
    let targets = ide.plugins.provide_definition(&ide.doc(SPEC), Pos::new(3, 6));
    assert_eq!(targets.len(), 1, "{targets:?}");
    let source = std::fs::read_to_string(&targets[0].path).expect("the source of the library");
    let line = source.lines().nth(targets[0].range.start.line as usize).unwrap_or_default();
    assert!(targets[0].path.to_string_lossy().ends_with("-sources/com/acme/steps/SharedSteps.java"), "{}", targets[0].path.display());
    assert!(line.contains(r#"@Step("Open the shop as <user>")"#), "{line}");
    // An alias of a step goes to the same method.
    let alias = ide.plugins.provide_definition(&ide.doc(SPEC), Pos::new(5, 6));
    let line = source.lines().nth(alias[0].range.start.line as usize).unwrap_or_default();
    assert!(line.contains(r#"@Step({"Close the shop", "Shut the shop"})"#), "{line}");

    // A step of the library that no specification uses yet is offered while typing.
    let doc = ide_plugin::ProviderDocument { text: "# New\n\n## One\n* Never".into(), ..ide.doc(SPEC) };
    let offers: Vec<(String, Option<String>)> = ide
        .plugins
        .provide_completion(&doc, Pos::new(3, 7), None)
        .into_iter()
        .map(|(_, item)| (item.label, item.detail))
        .collect();
    assert!(
        offers.contains(&("Never used anywhere <thing>".to_owned(), Some("Library".to_owned()))),
        "{offers:?}"
    );

    // A run started in the IDE has the class path: the library's steps run.
    let request = ide.run_request("run-file", Some(&ide.place(SPEC, 0)), ide.invocation(None)).unwrap();
    assert_eq!(request["config"]["env"]["gauge_custom_classpath"], classpath.as_str());
    let log = ide.execute(&request);
    assert!(log.contains("shop opened by An") && log.contains("shop closed"), "{log}");
    assert!(log.contains("Specifications:\t1 executed\t1 passed\t0 failed\t0 skipped"), "{log}");
    let _ = WINDOW;
}

#[tokio::test(flavor = "multi_thread")]
async fn the_runner_is_asked_in_the_background_when_a_specification_is_opened() {
    let _alone = ONE_AT_A_TIME.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let ide = Ide::start_maven().await;
    ide.open(SPEC).await;
    // Right away nothing is known of the library: its steps are not called unimplemented
    // while the runner has not answered.
    assert_eq!(unimplemented(&ide, SPEC), Vec::<u32>::new(), "no warning before the runner answered");
    // Each request of the editor is a chance for the plugin to see the answer; the step
    // nobody wrote is reported once it is there.
    let start = std::time::Instant::now();
    let mut found = Vec::new();
    while start.elapsed() < std::time::Duration::from_secs(120) {
        tokio::time::sleep(std::time::Duration::from_millis(500)).await;
        ide.clear();
        found = unimplemented(&ide, WISHLIST);
        let pushed: Vec<String> =
            ide.all_events().iter().map(|e| e.to_string()).filter(|e| e.contains("implementation not found")).collect();
        if !found.is_empty() || !pushed.is_empty() {
            println!("answered after {:?}: provider {found:?}, pushed {}", start.elapsed(), pushed.len());
            break;
        }
    }
    assert_eq!(unimplemented(&ide, WISHLIST), [4]);
    assert_eq!(unimplemented(&ide, SPEC), Vec::<u32>::new());
    let _ = found;
}

#[tokio::test(flavor = "multi_thread")]
async fn the_libraries_are_asked_for_when_the_ide_starts_and_there_with_the_first_questions_of_the_editor() {
    let _alone = ONE_AT_A_TIME.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let ide = Ide::start_maven().await;
    // The project is open and the workbench is ready (the IDE has listed the run
    // configurations, as it does when a project opens): no file is opened, no command is run.
    let start = std::time::Instant::now();
    let plugins = ide.plugins.clone();
    tokio::task::spawn_blocking(move || plugins.startup_finished());
    let unpacked = || {
        let folders = std::fs::read_dir(ide.path("target/gauge-openidea")).ok()?;
        let sources = folders.flatten().map(|f| f.path().join("com/acme/steps/SharedSteps.java")).find(|f| f.is_file());
        sources
    };
    // The plugin does not wait for Maven and the runner (it would hold the colours of every
    // file opened meanwhile): it takes their answers with the questions of the editor.
    while unpacked().is_none() && start.elapsed() < std::time::Duration::from_secs(120) {
        tokio::time::sleep(std::time::Duration::from_millis(250)).await;
        let _ = ide.plugins.provide_definition(&ide.doc(SPEC), Pos::new(3, 6));
    }
    let source = unpacked().expect("the plugin had Maven unpack the sources of the step library by itself");
    println!("sources of the library after {:?}: {}", start.elapsed(), source.display());

    // The first question the editor asks has its answer: where the step of the library is.
    let mut targets = Vec::new();
    while targets.is_empty() && start.elapsed() < std::time::Duration::from_secs(120) {
        tokio::time::sleep(std::time::Duration::from_millis(250)).await;
        targets = ide.plugins.provide_definition(&ide.doc(SPEC), Pos::new(3, 6));
    }
    println!("definition after {:?}", start.elapsed());
    assert_eq!(targets.len(), 1);
    assert_eq!(targets[0].path, source);
    let hover = ide.plugins.provide_hover(&ide.doc(SPEC), Pos::new(3, 6)).into_iter().map(|h| h.markdown).collect::<String>();
    assert!(hover.contains("`Open the shop as <user>`"), "{hover}");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_gradle_project_gets_the_same_from_gradle() {
    let _alone = ONE_AT_A_TIME.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let ide = Ide::start_gradle().await;
    ide.open(SPEC).await;
    let said = ide.command("reload-steps", Some(&ide.place(SPEC, 0)), ide.invocation(None)).unwrap_or_default();
    println!("reload-steps: {said}");
    assert!(said.contains("5 step implementations, 4 of them in libraries"), "{said}");
    assert!(!said.contains("gradle"), "Gradle prepared the class path without a problem: {said}");

    // Gradle compiled the tests and copied the dependencies; the plugin read the jar.
    assert!(ide.path("build/classes/java/test/shop/Steps.class").is_file());
    assert_eq!(unimplemented(&ide, SPEC), Vec::<u32>::new());
    assert_eq!(unimplemented(&ide, WISHLIST), [4]);
    let hover = ide.plugins.provide_hover(&ide.doc(SPEC), Pos::new(3, 6)).into_iter().map(|h| h.markdown).collect::<String>();
    assert!(hover.contains("`Open the shop as <user>`") && hover.contains("`SharedSteps.open` — `shared-steps-1.0.0.jar`"), "{hover}");
    // Gradle unpacked the sources of that jar: the step opens its implementation.
    let targets = ide.plugins.provide_definition(&ide.doc(SPEC), Pos::new(3, 6));
    assert_eq!(targets.len(), 1, "{targets:?}");
    let source = std::fs::read_to_string(&targets[0].path).expect("the source of the library");
    let line = source.lines().nth(targets[0].range.start.line as usize).unwrap_or_default();
    assert!(targets[0].path.to_string_lossy().contains("/build/gauge-openidea/"), "{}", targets[0].path.display());
    assert!(line.contains(r#"@Step("Open the shop as <user>")"#), "{line}");

    // Gauge's own verdict with the class path the runs get, and a run of the library's steps.
    ide.plugins.refresh_run_configurations(&ide.root);
    let request = ide.run_request("run-file", Some(&ide.place(SPEC, 0)), ide.invocation(None)).unwrap();
    let classpath = request["config"]["env"]["gauge_custom_classpath"].as_str().expect("the class path of the runs");
    assert!(classpath.contains("/build/classes/java/test") && classpath.ends_with("/*"), "{classpath}");
    let verdict = ide.execute(&serde_json::json!({ "config": { "args": ["validate"], "env": request["config"]["env"] } }));
    let missing: Vec<&str> = verdict.lines().filter(|l| l.starts_with("[ValidationError]")).collect();
    assert!(missing.len() == 1 && missing[0].contains("Pay with a card"), "{verdict}");
    let log = ide.execute(&request);
    assert!(log.contains("shop opened by An") && log.contains("shop closed"), "{log}");
    assert!(log.contains("Specifications:\t1 executed\t1 passed\t0 failed\t0 skipped"), "{log}");
}
