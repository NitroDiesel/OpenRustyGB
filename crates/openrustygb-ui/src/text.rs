//! Text cleanup for strings that come from devices, file names, and manifests.

/// Longest string shown on one row, in characters.
const MAX_CHARS: usize = 256;

/// Make outside text safe to show on one line.
///
/// Control characters, line separators, and bidirectional overrides become
/// U+FFFD so a name cannot add lines or reorder the text around it. Long text is
/// cut with an ellipsis.
pub(crate) fn clean_text(text: &str) -> String {
    let mut characters = text.trim().chars();
    let mut out: String = characters
        .by_ref()
        .take(MAX_CHARS)
        .map(|character| {
            if is_unsafe_to_show(character) {
                char::REPLACEMENT_CHARACTER
            } else {
                character
            }
        })
        .collect();
    if characters.next().is_some() {
        out.push('…');
    }
    if out.is_empty() {
        out.push_str("(unnamed)");
    }
    out
}

fn is_unsafe_to_show(character: char) -> bool {
    character.is_control()
        || matches!(
            character,
            '\u{061C}'
                | '\u{200E}'
                | '\u{200F}'
                | '\u{2028}'..='\u{202E}'
                | '\u{2066}'..='\u{2069}'
        )
}

#[cfg(test)]
mod tests {
    use super::{MAX_CHARS, clean_text};

    #[test]
    fn outside_text_stays_on_one_line_and_keeps_its_direction() {
        assert_eq!(clean_text("Café 键盘"), "Café 键盘");
        assert_eq!(clean_text("a\nb\0c"), "a\u{FFFD}b\u{FFFD}c");
        assert_eq!(clean_text("gpj\u{202E}exe"), "gpj\u{FFFD}exe");
        assert_eq!(clean_text("  "), "(unnamed)");
    }

    #[test]
    fn long_text_is_cut_on_a_character_boundary() {
        assert_eq!(clean_text(&"é".repeat(MAX_CHARS)), "é".repeat(MAX_CHARS));
        let cut = clean_text(&"é".repeat(MAX_CHARS + 1));
        assert_eq!(cut.chars().count(), MAX_CHARS + 1);
        assert!(cut.ends_with('…'));
    }
}
