//! Layer 1 — the package: what the IDE accepts when the plugin is installed, before any
//! of its code is asked anything.
mod common;
use common::{ID, Ide};

#[tokio::test(flavor = "multi_thread")]
async fn the_ide_installs_the_package_and_starts_it() {
    let ide = Ide::start();
    let listed = ide.plugins.list(Some(&ide.root));
    let plugin = listed.plugins.iter().find(|p| p.id == ID).expect("listed");
    println!("{}", serde_json::to_string_pretty(&plugin).unwrap());
    assert!(plugin.enabled && plugin.has_code);
    assert_eq!(plugin.error, None);
    let manifest = std::fs::read_to_string(common::repo().join("plugin.toml")).unwrap();
    assert!(manifest.contains(&format!("version = \"{}\"", plugin.version)));
}
