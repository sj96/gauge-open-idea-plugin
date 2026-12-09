//! Names as the IDE shows them.

use std::borrow::Cow;

use unicode_normalization::{IsNormalized, UnicodeNormalization, is_nfc_quick};

/// `text` with one character for each letter (Unicode NFC).
///
/// Text typed on some systems (macOS) keeps accents as separate marks: "ê" and "́" for "ế".
/// The editor's font puts them on the letter; the fonts of the rest of the IDE (breadcrumb,
/// tree, tool windows) draw them beside it. Only for what is shown: the text of a file, the
/// places in it and the names given to Gauge stay as they are.
pub fn shown(text: &str) -> Cow<'_, str> {
    if text.is_ascii() || is_nfc_quick(text.chars()) == IsNormalized::Yes {
        Cow::Borrowed(text)
    } else {
        Cow::Owned(text.nfc().collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn separate_accent_marks_become_one_character_with_their_letter() {
        // "Phổ biến", "bằng", "nguồn tiền" as macOS writes them.
        let typed = "Pho\u{302}\u{309} bie\u{302}\u{301}n ba\u{306}\u{300}ng nguo\u{302}\u{300}n tie\u{302}\u{300}n";
        assert_eq!(shown(typed), "Phổ biến bằng nguồn tiền");
        // Half composed, as some editors leave it: "ê" with a separate acute.
        assert_eq!(shown("bi\u{ea}\u{301}n"), "biến");
        assert_eq!(shown(typed).chars().count(), "Phổ biến bằng nguồn tiền".chars().count());
    }

    #[test]
    fn text_already_composed_is_not_copied() {
        assert!(matches!(shown("Đăng nhập thành công"), Cow::Borrowed(_)));
        assert!(matches!(shown("Login works"), Cow::Borrowed(_)));
    }
}
