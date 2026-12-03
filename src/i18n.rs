//! Text the plugin makes at run time. The interface is in English.

/// The English text. The Vietnamese one is kept beside it for a language setting to come.
pub fn tr<'a>(en: &'a str, _vi: &'a str) -> &'a str {
    en
}
