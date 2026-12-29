use std::{collections::HashSet, path::PathBuf};
pub(super) fn describe_change(before: &[String], after: &[String]) -> String {
    let old: HashSet<_> = before.iter().collect();
    let new: HashSet<_> = after.iter().collect();
    let added = new.difference(&old).count();
    let removed = old.difference(&new).count();
    match (added, removed) {
        (0, 0) => "Checked. No changes to this list.".to_string(),
        (_, 0) => format!("List updated: {added} added."),
        (0, _) => format!("List updated: {removed} removed."),
        _ => format!("List updated: {added} added, {removed} removed."),
    }
}

/// Rows that contain every word of the filter, ignoring case.
pub(super) fn matching(rows: &[String], filter: &str) -> Vec<usize> {
    let filter = filter.to_lowercase();
    let words: Vec<_> = filter.split_whitespace().collect();
    rows.iter()
        .enumerate()
        .filter(|(_, row)| {
            let row = row.to_lowercase();
            words.iter().all(|word| row.contains(word))
        })
        .map(|(index, _)| index)
        .collect()
}

/// Folder typed by the user. Explorer's "Copy as path" adds quotes.
pub(super) fn folder_from_input(input: &str) -> Option<PathBuf> {
    let input = input.trim();
    let input = input
        .strip_prefix('"')
        .and_then(|rest| rest.strip_suffix('"'))
        .unwrap_or(input);
    (!input.is_empty()).then(|| PathBuf::from(input))
}

pub(super) fn hex([red, green, blue]: [u8; 3]) -> String {
    format!("#{red:02X}{green:02X}{blue:02X}")
}

/// Six hex digits, with or without `#`.
pub(super) fn parse_hex(text: &str) -> Option<[u8; 3]> {
    let text = text.trim();
    let digits = text.strip_prefix('#').unwrap_or(text);
    if digits.len() != 6 || !digits.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return None;
    }
    let [_, red, green, blue] = u32::from_str_radix(digits, 16).ok()?.to_be_bytes();
    Some([red, green, blue])
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn hex_requires_a_complete_rgb_value() {
        assert_eq!(parse_hex(" #Ab1234 "), Some([171, 18, 52]));
        for value in ["#", "fff", "#00000000", "?0102", "RGB123"] {
            assert!(parse_hex(value).is_none());
        }
        for c in [[0, 0, 0], [5, 130, 230], [255, 255, 255]] {
            assert_eq!(parse_hex(&hex(c)), Some(c));
        }
    }
    fn two_devices() -> Vec<String> {
        vec![
            "Example Keyboard (046D:C33F)".to_string(),
            "Example Mouse (03F0:0B97)".to_string(),
        ]
    }

    #[test]
    fn change_summary_ignores_order() {
        let mut reversed = two_devices();
        reversed.reverse();
        assert_eq!(
            describe_change(&two_devices(), &reversed),
            "Checked. No changes to this list."
        );
    }

    #[test]
    fn filter_needs_every_word() {
        let rows = two_devices();
        assert_eq!(matching(&rows, ""), [0, 1]);
        assert_eq!(matching(&rows, " EXAMPLE  046d "), [0]);
        assert_eq!(matching(&rows, "mouse 046d"), Vec::<usize>::new());
    }

    #[test]
    fn folder_input_drops_quotes_and_blanks() {
        assert_eq!(
            folder_from_input(" \"C:\\My Plugins\" "),
            Some(PathBuf::from("C:\\My Plugins"))
        );
        assert_eq!(folder_from_input("\"\""), None);
        assert_eq!(folder_from_input("  "), None);
    }
}
