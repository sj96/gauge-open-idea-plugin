//! Layer 2, through the IDE's own requests: the path a keystroke in the editor takes
//! (document → `lsp_completion` → the plugin's providers). The IDE keeps one set of
//! editor providers per process, so this file holds a single test.
mod common;
use common::{Ide, WINDOW};
use ide_core::Pos;

const SPEC: &str = "specs/orders/checkout.spec";

#[tokio::test(flavor = "multi_thread")]
async fn completion_reaches_the_editor_through_the_ides_own_request() {
    let ide = Ide::start().await;
    let doc = ide_host::ops::doc::doc_open(&ide.host, WINDOW, ide.path(SPEC)).await.unwrap();
    // The first answer may come while the project is still being read: it is marked
    // incomplete and the editor asks again as the user types on.
    let mut list = String::new();
    for attempt in 0..25 {
        let request = ide_core::RequestId(attempt + 1);
        let answer = ide_host::ops::lsp::lsp_completion(&ide.host, WINDOW, request, doc.id, Pos::new(6, 4), None).await;
        list = format!("attempt {attempt}: {}", serde_json::to_string(&answer.unwrap()).unwrap());
        if list.contains("Mở giỏ hàng của <customer>") {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(200)).await;
    }
    assert!(list.contains("Mở giỏ hàng của <customer>"), "{list}");
}
