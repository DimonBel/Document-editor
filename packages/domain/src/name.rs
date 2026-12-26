use crate::error::{DomainError, DomainResult};

pub const MAX_NAME_CHARS: usize = 200;

/// The rule for anything a person names: documents and rooms. Returns the
/// trimmed value.
pub fn validate_name(value: &str, what: &str) -> DomainResult<String> {
    let trimmed = value.trim();
    let problem = if trimmed.is_empty() {
        "is empty"
    } else if trimmed.chars().count() > MAX_NAME_CHARS {
        "is longer than 200 characters"
    } else if trimmed.chars().any(char::is_control) {
        "contains control characters"
    } else {
        return Ok(trimmed.to_string());
    };
    Err(DomainError::Validation(format!("{what} {problem}")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validate_name_trims_the_value() {
        assert_eq!(validate_name("  Notes  ", "title").unwrap(), "Notes");
    }

    #[test]
    fn validate_name_rejects_blank_long_and_control_input() {
        assert!(validate_name("   ", "title").is_err());
        assert!(validate_name(&"x".repeat(MAX_NAME_CHARS + 1), "title").is_err());
        assert!(validate_name("a\0b", "title").is_err());
    }

    #[test]
    fn validate_name_counts_characters_rather_than_bytes() {
        assert!(validate_name(&"é".repeat(MAX_NAME_CHARS), "title").is_ok());
    }
}
