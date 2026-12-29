/// A portable profile stem shared by the editor, demo and on-disk storage.
///
/// # Errors
/// Returns a user-facing reason if the name would be rejected on any platform.
pub fn validate_profile_name(name: &str) -> Result<(), &'static str> {
    if name.is_empty()
        || name.len() > 250
        || name.trim() != name
        || name.chars().count() > 64
        || !name
            .chars()
            .all(|c| c.is_alphanumeric() || matches!(c, ' ' | '-' | '_'))
    {
        return Err(
            "Use 1–64 letters, numbers, spaces, hyphens or underscores. Remove leading or trailing spaces.",
        );
    }
    if !(3..=5).contains(&name.len()) {
        return Ok(());
    }
    let upper = name.to_ascii_uppercase();
    if matches!(upper.as_str(), "CON" | "AUX" | "PRN" | "NUL")
        || ["COM", "LPT"].iter().any(|prefix| {
            upper.strip_prefix(prefix).is_some_and(|suffix| {
                suffix.chars().count() == 1 && "0123456789¹²³".contains(suffix)
            })
        })
    {
        return Err("Choose a different name. This one is reserved by Windows.");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::validate_profile_name;

    #[test]
    fn names_are_portable_between_preview_and_disk() {
        for name in ["aUx", "LPT¹", "COM1", "night/", " sunset", ""] {
            assert!(validate_profile_name(name).is_err());
        }
        for name in ["COM10", "淡藍色", "Dusk 2", "Été"] {
            assert!(validate_profile_name(name).is_ok());
        }
        assert!(validate_profile_name(&"A".repeat(65)).is_err());
    }
}
