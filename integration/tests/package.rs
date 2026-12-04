//! Layer 1 — the package. What the IDE accepts when the plugin is installed from a
//! directory: the manifest, the component's link against the host's API, the declared
//! contributions and the files they point to.
mod common;
use common::{ID, Ide};
use std::collections::BTreeMap;

#[tokio::test(flavor = "multi_thread")]
async fn the_ide_installs_the_package_and_lists_it_without_warnings() {
    let ide = Ide::start().await;
    let listed = ide.plugins.list(Some(&ide.root));
    let plugin = listed.plugins.iter().find(|p| p.id == ID).expect("the plugin is listed");
    assert!(plugin.enabled && plugin.has_code);
    assert_eq!(plugin.error, None);
    let info = serde_json::to_value(plugin).unwrap();
    assert_eq!(info["warnings"], serde_json::json!([]), "the IDE warns about the package");
    // What is installed is what the manifest of the repository says.
    let manifest = std::fs::read_to_string(common::repo().join("plugin.toml")).unwrap();
    assert!(manifest.contains(&format!("version = \"{}\"", plugin.version)));
    // Every capability the code needs was asked for and is granted.
    for capability in &plugin.capabilities {
        let capability = serde_json::to_value(capability).unwrap();
        assert_eq!(capability["granted"], true, "{capability}");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn every_contribution_of_the_manifest_is_registered() {
    let ide = Ide::start().await;
    let listed = ide.plugins.list(Some(&ide.root));
    let plugin = listed.plugins.iter().find(|p| p.id == ID).unwrap();
    let mut points: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for c in &plugin.contributions {
        let c = serde_json::to_value(c).unwrap();
        points
            .entry(c["point"].as_str().unwrap().to_owned())
            .or_default()
            .push(c["label"].as_str().unwrap().to_owned());
    }
    let labels = |point: &str| points.get(point).cloned().unwrap_or_default();
    assert_eq!(labels("views"), ["Gauge", "Gauge Mind Map", "Gauge Preview"]);
    assert_eq!(labels("runAnything"), ["Gauge"]);
    assert_eq!(labels("settings"), ["Gauge"]);
    assert_eq!(labels("snippets"), ["gauge", "gauge-concept"]);
    for point in
        ["commands", "menus", "keymaps", "languages", "providers", "customEditors", "runConfigurations", "mcpTools"]
    {
        assert!(!labels(point).is_empty(), "nothing registered for {point}: {:?}", points.keys());
    }
    // The form of Gauge's run configurations in Run › Edit Configurations…
    assert_eq!(labels("runConfigTypes"), ["Gauge"], "{:?}", points.keys());
    for command in ["Gauge: Preview Specification", "Gauge: Rerun Failed Scenarios"] {
        assert!(labels("commands").iter().any(|c| c == command), "{command} in {:?}", labels("commands"));
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn the_installed_package_holds_every_file_the_manifest_points_to() {
    let ide = Ide::start().await;
    let listed = ide.plugins.list(Some(&ide.root));
    let plugin = listed.plugins.iter().find(|p| p.id == ID).unwrap();
    let installed = std::path::PathBuf::from(serde_json::to_value(&plugin.path).unwrap().as_str().unwrap());
    let manifest = std::fs::read_to_string(installed.join("plugin.toml")).unwrap();
    let mut checked = 0;
    for line in manifest.lines() {
        let Some((key, value)) = line.split_once(" = ") else { continue };
        let value = value.trim().trim_matches('"');
        let is_file =
            matches!(key.trim(), "path" | "schema" | "web" | "wasm" | "icon" | "icon-dark") && value.contains('.');
        if is_file {
            assert!(installed.join(value).is_file(), "{key} = {value} is not in the installed package");
            checked += 1;
        }
    }
    assert!(checked >= 15, "only {checked} files checked");
    // The pages load their script and style from beside them.
    for page in ["preview", "mindmap", "run"] {
        for file in ["index.html", "app.js", "style.css"] {
            assert!(installed.join("web").join(page).join(file).is_file(), "web/{page}/{file}");
        }
    }
}
