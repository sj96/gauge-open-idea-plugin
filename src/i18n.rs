//! Text the plugin makes at run time, in English or Vietnamese after the IDE's language.

/// `en` or `vi`, after the IDE's language.
pub fn tr<'a>(en: &'a str, vi: &'a str) -> &'a str {
    if openidea_plugin::host::locale().to_ascii_lowercase().starts_with("vi") { vi } else { en }
}
