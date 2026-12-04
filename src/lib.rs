//! Gauge test framework support for OpenIDEA.

pub mod console;
pub mod editor;
pub mod gauge;
pub mod i18n;
pub mod paths;
pub mod plugin;
pub mod preview;
pub mod project;
mod run;

openidea_plugin::register_plugin!(
    plugin::Gauge,
    syntax,
    providers,
    completion_list,
    hover,
    diagnostics,
    language_features,
    indexing,
    views,
    execution_configurations,
    test_results,
    run_anything,
    run_configuration_completion,
    mcp,
);
