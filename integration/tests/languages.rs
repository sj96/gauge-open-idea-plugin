//! Layer 7 — steps from outside the project's own step files, for every runner that can be
//! installed here. Each workspace of `integration/gauge/languages` has a Gauge project (`shop`)
//! whose specifications use steps of a package, of a folder shared with other projects or of
//! another module, and one step (`Pay with a card`) that only *looks* implemented: it is in a
//! file the step files merely load. The plugin asks the real Gauge with the real runner, and
//! is judged against what `gauge validate` and a run say of the same project.
mod common;
use common::Ide;
use ide_core::{CancellationToken, Pos};

const SPEC: &str = "shop/specs/shop.spec";
const WISHLIST: &str = "shop/specs/wishlist.spec";

/// The runners are heavy and the IDE's environment is the process's: one at a time.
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

/// What the step on a line of shop.spec opens: the file (relative to the workspace) and the
/// text of the line.
fn opens(ide: &Ide, line: u32) -> (String, String) {
    let targets = ide.plugins.provide_definition(&ide.doc(SPEC), Pos::new(line, 6));
    assert_eq!(targets.len(), 1, "line {line}: {targets:?}");
    let source = std::fs::read_to_string(&targets[0].path).expect("the file the step opens");
    let text = source.lines().nth(targets[0].range.start.line as usize).unwrap_or_default().trim().to_owned();
    let rel = targets[0].path.strip_prefix(&ide.root).unwrap_or(&targets[0].path).to_string_lossy().into_owned();
    (rel, text)
}

/// `library` and `closing`: where "Open the shop as <user>" and "Shut the shop" are written,
/// and how the hover names where the first comes from.
async fn check(language: &str, library: (&str, &str), closing: &str, origin: &str) {
    let _alone = ONE_AT_A_TIME.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let ide = Ide::start_language(language).await;
    ide.open(SPEC).await;
    let said = ide.command("reload-steps", Some(&ide.place(SPEC, 0)), ide.invocation(None)).unwrap_or_default();
    println!("{language} reload-steps: {said}");

    // As Gauge: every step of shop.spec is implemented; the one only loaded is not.
    assert_eq!(unimplemented(&ide, SPEC), Vec::<u32>::new(), "{said}");
    assert_eq!(unimplemented(&ide, WISHLIST), [4], "{said}");

    // The step of the library reads as its author wrote it and opens its source.
    let hover = ide.plugins.provide_hover(&ide.doc(SPEC), Pos::new(3, 6)).into_iter().map(|h| h.markdown).collect::<String>();
    println!("{language} hover: {hover}");
    assert!(hover.contains("`Open the shop as <user>`"), "{hover}");
    assert!(hover.contains(origin), "{hover}");
    let (file, text) = opens(&ide, 3);
    assert_eq!(file, library.0);
    assert!(text.contains(library.1), "{text}");
    assert_eq!(opens(&ide, 5).0, closing);
    assert_eq!(opens(&ide, 4).0, opens_own(language));

    // Gauge's own verdict on the same project, and a run of the steps of the library. (Run
    // straight from the project's folder: the IDE reads a plugin's run configurations only
    // for a `manifest.json` at the root of its project, and this one is in `shop`.)
    let shop = ide.path("shop").to_string_lossy().into_owned();
    let gauge = |args: &[&str]| ide.execute(&serde_json::json!({ "config": { "args": args, "cwd": shop } }));
    let verdict = gauge(&["validate", "specs"]);
    let missing: Vec<&str> = verdict.lines().filter(|l| l.starts_with("[ValidationError]")).collect();
    assert!(missing.len() == 1 && missing[0].contains("Pay with a card"), "{verdict}");
    let log = gauge(&["run", "--simple-console", "specs/shop.spec"]);
    assert!(log.contains("shop opened by An") && log.contains("shop closed"), "{log}");
    assert!(log.contains("Specifications:\t1 executed\t1 passed\t0 failed\t0 skipped"), "{log}");
}

fn opens_own(language: &str) -> &'static str {
    match language {
        "js" => "shop/tests/step_implementation.js",
        "ts" => "shop/tests/StepImplementation.ts",
        "python" => "shop/step_impl/steps.py",
        "ruby" => "shop/step_implementations/steps.rb",
        _ => "shop/stepImpl/steps.go",
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn javascript_steps_of_a_package_and_of_a_shared_folder() {
    let library = ("shop/node_modules/shared-steps/index.js", r#"step("Open the shop as <user>""#);
    check("js", library, "shared/closing.js", "`shared-steps@1.2.0`").await;
}

#[tokio::test(flavor = "multi_thread")]
async fn typescript_steps_of_a_shared_folder() {
    let library = ("shared/ShopSteps.ts", r#"@Step("Open the shop as <user>")"#);
    check("ts", library, "shared/ShopSteps.ts", "`shared`").await;
}

#[tokio::test(flavor = "multi_thread")]
async fn python_steps_of_a_shared_folder() {
    let library = ("shared/shop_steps.py", r#"@step("Open the shop as <user>")"#);
    check("python", library, "shared/shop_steps.py", "`shared`").await;
}

#[tokio::test(flavor = "multi_thread")]
async fn ruby_steps_of_a_file_linked_into_the_step_folder() {
    let library = ("shop/step_implementations/shop_steps.rb", "step 'Open the shop as <user>'");
    check("ruby", library, "shop/step_implementations/shop_steps.rb", "shop_steps.rb").await;
}

#[tokio::test(flavor = "multi_thread")]
async fn go_steps_of_a_package_of_another_module() {
    let library = ("shared/steplib/steps.go", r#"gauge.Step("Open the shop as <user>""#);
    check("go", library, "shared/steplib/steps.go", "`example.com/shared/steplib`").await;
}
