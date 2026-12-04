//! Layer 3 — tool windows and pages. The Gauge tree as the IDE renders it, and the
//! messages between the plugin's web pages and its code, both ways, through the IDE.
mod common;
use common::{ID, Ide};
use serde_json::{Value, json};

const SPEC: &str = "specs/orders/checkout.spec";

fn data(messages: &[Value]) -> &Value {
    messages.iter().find(|m| m["op"] == "data").unwrap_or_else(|| panic!("no data message in {messages:?}"))
}

#[tokio::test(flavor = "multi_thread")]
async fn the_gauge_tree_lists_specifications_and_scenarios() {
    let ide = Ide::start().await;
    let view = ide.plugins.render_view(ID, "specs", None, ide.invocation(None)).unwrap();
    let view = serde_json::to_value(&view).unwrap();
    let items = view["body"]["value"].as_array().expect("a tree");
    let specs: Vec<&str> =
        items.iter().filter(|i| i["parent"].is_null()).map(|i| i["label"].as_str().unwrap()).collect();
    assert_eq!(
        specs,
        ["Đăng nhập", "Hồ sơ cá nhân", "Đăng ký tài khoản", "Thanh toán đơn hàng", "Mã giảm giá", "Hoàn tiền"]
    );
    assert_eq!(items.len() - specs.len(), 15, "scenarios");
    let buttons: Vec<&str> = view["toolbar"].as_array().unwrap().iter().map(|b| b["id"].as_str().unwrap()).collect();
    assert_eq!(buttons, ["run-all", "run-parallel", "run-failed", "validate", "mindmap", "refresh"]);
}

#[tokio::test(flavor = "multi_thread")]
async fn the_preview_page_gets_the_specification_with_its_data() {
    let ide = Ide::start().await;
    ide.open(SPEC).await;
    let editor = ide.invocation(Some((SPEC, 0)));
    let messages = ide.page("preview-panel", json!({ "op": "load", "id": "1" }), editor.clone());
    let model = data(&messages);
    assert_eq!(model["id"], "1");
    assert_eq!(model["name"], "Thanh toán đơn hàng");
    assert_eq!(model["panel"], true);
    assert_eq!(model["data"]["rows"].as_array().map(Vec::len), Some(12), "rows of customers.csv");
    assert_eq!(model["profile"]["name"], "Default");
    // Nothing a page can use is larger than what the IDE lets a plugin post.
    assert!(model.to_string().len() < 1 << 20);

    // "Show in the code" and a click on a step go to the IDE, not to the page.
    ide.page("preview", json!({ "op": "code", "line": 8, "file": ide.path(SPEC) }), editor.clone());
    let opened = ide.events("editorOpen");
    assert_eq!(opened.len(), 1, "{:?}", ide.all_events());
    assert_eq!(opened[0]["asText"], true);
    assert!(opened[0]["path"].as_str().unwrap().ends_with(SPEC));
    ide.page("preview", json!({ "op": "open", "line": 12, "file": ide.path(SPEC) }), editor);
    let located = ide.events("openLocation");
    assert_eq!(located[0]["line"], 12, "{located:?}");
}

#[tokio::test(flavor = "multi_thread")]
async fn the_preview_tool_window_is_idle_without_a_specification() {
    let ide = Ide::start().await;
    let messages = ide.page("preview-panel", json!({ "op": "load", "id": "1" }), ide.invocation(None));
    assert_eq!(data(&messages)["idle"], true);
}

#[tokio::test(flavor = "multi_thread")]
async fn the_mind_map_page_gets_every_specification() {
    let ide = Ide::start().await;
    let mut model = Value::Null;
    for attempt in 0..25 {
        let messages = ide.page("mindmap", json!({ "op": "load", "id": attempt.to_string() }), ide.invocation(None));
        model = data(&messages).clone();
        if model["reading"] != true {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(200)).await;
    }
    let project = &model["projects"][0];
    assert_eq!(project["name"], "shop");
    assert_eq!(project["runner"], "java");
    assert_eq!(project["specs"].as_array().map(Vec::len), Some(6));
    let scenarios: usize =
        project["specs"].as_array().unwrap().iter().map(|s| s["scenarios"].as_array().unwrap().len()).sum();
    assert_eq!(scenarios, 15);
}

#[tokio::test(flavor = "multi_thread")]
async fn run_options_are_kept_by_the_ide_across_a_restart_of_the_plugin() {
    let ide = Ide::start().await;
    let first = ide.page("run-options", json!({ "op": "load", "id": "1" }), ide.invocation(None));
    let model = data(&first);
    assert_eq!(model["command"], "gauge run");
    assert_eq!(model["environments"], json!(["ci", "default", "staging"]));
    assert_eq!(model["options"]["profiles"][0]["name"], "Default");

    let options = json!({ "active": "smoke", "profiles": [
        { "id": "default", "name": "Default" },
        { "id": "smoke", "name": "Smoke on staging", "environments": ["staging"], "tags": "smoke & !slow",
          "parallel": true, "streams": 4, "retries": 2 },
    ]});
    let saved = ide.page("run-options", json!({ "op": "save", "id": "2", "options": options }), ide.invocation(None));
    let command = "gauge run --env staging --tags 'smoke & !slow' --parallel -n 4 --max-retries-count 2";
    assert_eq!(data(&saved)["command"], command);

    // The plugin is stopped and started again, as when the IDE restarts: the profiles
    // come back from the IDE's storage, not from the plugin's memory.
    ide.plugins.reload(ID).unwrap();
    let again = ide.page("run-options", json!({ "op": "load", "id": "3" }), ide.invocation(None));
    let model = data(&again);
    assert_eq!(model["options"]["active"], "smoke");
    assert_eq!(model["command"], command);
}

#[tokio::test(flavor = "multi_thread")]
async fn commands_reveal_the_tool_windows() {
    let ide = Ide::start().await;
    for (command, view) in [("run-options", "run-options"), ("mindmap", "mindmap"), ("preview", "preview-panel")] {
        ide.clear();
        ide.command(command, None, ide.invocation(Some((SPEC, 0))));
        let events = serde_json::to_string(&ide.all_events()).unwrap();
        assert!(events.contains(&format!("\"view\":\"{view}\"")), "{command}: {events}");
    }
}
