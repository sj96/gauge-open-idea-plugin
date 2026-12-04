//! Layer 5 — the plugin over time: what the IDE tells it (a file saved, an editor
//! focused), what AI agents ask it over MCP, and that it starts, stops and answers within
//! the limits the IDE sets.
mod common;
use common::{ID, Ide};
use ide_core::CancellationToken;
use ide_plugin::WorkbenchEvent;
use serde_json::json;

const SPEC: &str = "specs/orders/checkout.spec";

fn labels(ide: &Ide) -> Vec<String> {
    let view = ide.plugins.render_view(ID, "specs", None, ide.invocation(None)).unwrap();
    let view = serde_json::to_value(&view).unwrap();
    view["body"]["value"].as_array().unwrap().iter().map(|i| i["label"].as_str().unwrap().to_owned()).collect()
}

#[tokio::test(flavor = "multi_thread")]
async fn a_saved_specification_updates_the_tree_and_the_pages() {
    let ide = Ide::start().await;
    assert!(!labels(&ide).contains(&"Xuất hoá đơn".to_owned()));
    // Subscriptions are made when the plugin starts; the tree started it.
    ide.clear();
    ide.append_and_save(SPEC, "\n## Xuất hoá đơn\n* Mở trang \"hoá đơn\"\n").await;
    assert!(labels(&ide).contains(&"Xuất hoá đơn".to_owned()), "{:?}", labels(&ide));
    let events = serde_json::to_string(&ide.all_events()).unwrap();
    assert!(events.contains("viewChanged") || events.contains("\\\"op\\\":\\\"changed\\\""), "{events}");
}

#[tokio::test(flavor = "multi_thread")]
async fn the_preview_tool_window_follows_the_focused_editor() {
    let ide = Ide::start().await;
    // The page asked once: the plugin runs and has subscribed to the editor's events.
    ide.open(SPEC).await;
    ide.open("specs/account/login.spec").await;
    ide.page("preview-panel", json!({ "op": "load", "id": "1" }), ide.invocation(Some((SPEC, 0))));
    ide.clear();
    let other = ide.path("specs/account/login.spec").to_string_lossy().into_owned();
    ide.deliver(vec![WorkbenchEvent::EditorFocused(Some(other))]);
    let told = ide.page_messages("preview-panel");
    assert!(told.iter().any(|m| m["op"] == "changed"), "{:?}", ide.all_events());
    // The page asks again and gets the specification that has the focus now.
    let messages = ide.page(
        "preview-panel",
        json!({ "op": "load", "id": "2" }),
        ide.invocation(Some(("specs/account/login.spec", 0))),
    );
    assert_eq!(messages.iter().find(|m| m["op"] == "data").unwrap()["name"], "Đăng nhập");
}

#[tokio::test(flavor = "multi_thread")]
async fn ai_agents_read_the_project_over_mcp() {
    let ide = Ide::start().await;
    let tools: Vec<String> = ide.plugins.mcp_tools(&ide.root).into_iter().map(|t| t.2.name).collect();
    assert_eq!(tools, ["sj96_gauge__gauge_list_specs", "sj96_gauge__gauge_list_steps", "sj96_gauge__gauge_validate"]);
    let cancel = CancellationToken::new();
    let specs = ide.plugins.call_mcp_tool(ID, "gauge_list_specs", "{}", ide.invocation(None), &cancel).unwrap();
    assert!(specs.contains("specs/orders/checkout.spec") && specs.contains("Thanh toán đơn hàng"), "{specs}");
    let steps = ide.plugins.call_mcp_tool(ID, "gauge_list_steps", "{}", ide.invocation(None), &cancel).unwrap();
    assert!(steps.contains("Mở giỏ hàng của <customer>"), "{steps}");
}

#[tokio::test(flavor = "multi_thread")]
async fn the_plugin_stays_within_the_ides_limits() {
    let ide = Ide::start().await;
    // Everything a user does in a short session.
    let doc = ide.doc(SPEC);
    for line in 0..30 {
        ide.plugins.provide_completion(&doc, ide_core::Pos::new(line, 2), None);
        ide.plugins.provide_hover(&doc, ide_core::Pos::new(line, 4));
    }
    ide.plugins.provide_diagnostics(&doc, &CancellationToken::new());
    ide.page("mindmap", json!({ "op": "load", "id": "1" }), ide.invocation(None));
    ide.open(SPEC).await;
    ide.page("preview", json!({ "op": "load", "id": "1" }), ide.invocation(Some((SPEC, 0))));
    let listed = ide.plugins.list(Some(&ide.root));
    let plugin = serde_json::to_value(listed.plugins.iter().find(|p| p.id == ID).unwrap()).unwrap();
    let stats = &plugin["stats"];
    println!("stats: {stats}");
    assert_eq!(stats["errors"], 0, "{stats}");
    assert_eq!(stats["crashes"], 0, "{stats}");
    assert_eq!(stats["slowCalls"], 0, "{stats}");
    assert!(stats["calls"].as_u64().unwrap() > 60, "{stats}");
    assert_eq!(plugin["error"], serde_json::Value::Null);

    // Disabled, nothing answers; enabled again, everything is back.
    ide.plugins.set_enabled(ID, false).unwrap();
    assert!(ide.plugins.provide_completion(&doc, ide_core::Pos::new(6, 4), None).is_empty());
    ide.plugins.set_enabled(ID, true).unwrap();
    assert!(!ide.plugins.provide_completion(&doc, ide_core::Pos::new(6, 4), None).is_empty());
}
