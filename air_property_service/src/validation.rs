//! Property name and value validation.
//!
//! Mirrors AOSP property semantics from `system/core/init/`:
//! - Property names: must start with a letter or underscore, then contain only
//!   letters, digits, underscores, or dots; max 31 characters.
//! - Property values: max 91 characters.

/// Error returned when a property name or value is invalid.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PropertyError {
    /// The property store's lock is poisoned (a thread panicked while holding it).
    StorePoisoned,
    /// A property name failed validation.
    InvalidName(PropertyNameError),
    /// A property value failed validation.
    InvalidValue(PropertyValueError),
}

impl std::fmt::Display for PropertyError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            PropertyError::StorePoisoned => write!(f, "property store lock is poisoned"),
            PropertyError::InvalidName(e) => write!(f, "invalid property name: {e}"),
            PropertyError::InvalidValue(e) => write!(f, "invalid property value: {e}"),
        }
    }
}

impl std::error::Error for PropertyError {}

/// Error returned when a property name fails validation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PropertyNameError {
    Empty,
    InvalidFirstChar(char),
    InvalidChar(char),
    TooLong { len: usize, max: usize },
}

impl std::fmt::Display for PropertyNameError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            PropertyNameError::Empty => write!(f, "property name is empty"),
            PropertyNameError::InvalidFirstChar(c) => {
                write!(f, "first character '{c}' is not a letter or underscore")
            }
            PropertyNameError::InvalidChar(c) => {
                write!(
                    f,
                    "character '{c}' is not a letter, digit, underscore, or dot"
                )
            }
            PropertyNameError::TooLong { len, max } => {
                write!(f, "property name is {len} characters, max {max}")
            }
        }
    }
}

impl std::error::Error for PropertyNameError {}

/// Error returned when a property value fails validation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PropertyValueError {
    TooLong { len: usize, max: usize },
}

impl std::fmt::Display for PropertyValueError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            PropertyValueError::TooLong { len, max } => {
                write!(f, "property value is {len} characters, max {max}")
            }
        }
    }
}

impl std::error::Error for PropertyValueError {}

/// Validates a property name against AOSP semantics.
///
/// Rules:
/// - Must not be empty.
/// - First character must be a letter (`a`-`z`, `A`-`Z`) or underscore (`_`).
/// - Remaining characters must be letters, digits, underscores, or dots (`.`).
/// - Length must not exceed `MAX_NAME_LEN` (31).
pub fn validate_property_name(name: &str) -> Result<(), PropertyError> {
    if name.is_empty() {
        return Err(PropertyError::InvalidName(PropertyNameError::Empty));
    }

    let len = name.chars().count();
    if len > super::store::MAX_NAME_LEN {
        return Err(PropertyError::InvalidName(PropertyNameError::TooLong {
            len,
            max: super::store::MAX_NAME_LEN,
        }));
    }

    let mut chars = name.chars();
    let first = chars.next().expect("name is non-empty");
    if !first.is_ascii_alphabetic() && first != '_' {
        return Err(PropertyError::InvalidName(
            PropertyNameError::InvalidFirstChar(first),
        ));
    }

    for c in chars {
        if !(c.is_ascii_alphanumeric() || c == '_' || c == '.') {
            return Err(PropertyError::InvalidName(PropertyNameError::InvalidChar(
                c,
            )));
        }
    }

    Ok(())
}

/// Validates a property value against AOSP semantics.
///
/// Rules:
/// - Length must not exceed `MAX_VALUE_LEN` (91).
pub fn validate_property_value(value: &str) -> Result<(), PropertyError> {
    let len = value.chars().count();
    if len > super::store::MAX_VALUE_LEN {
        return Err(PropertyError::InvalidValue(PropertyValueError::TooLong {
            len,
            max: super::store::MAX_VALUE_LEN,
        }));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn valid_names() {
        assert!(validate_property_name("ro.build.version.release").is_ok());
        assert!(validate_property_name("_private.prop").is_ok());
        assert!(validate_property_name("a").is_ok());
        assert!(validate_property_name("persist.sys.locale").is_ok());
        assert!(validate_property_name("net.dns1").is_ok());
    }

    #[test]
    fn invalid_names() {
        assert!(validate_property_name("").is_err());
        assert!(validate_property_name("123start").is_err());
        assert!(validate_property_name("has-dash").is_err());
        assert!(validate_property_name("has space").is_err());
        assert!(validate_property_name(&"a".repeat(32)).is_err());
    }

    #[test]
    fn valid_values() {
        assert!(validate_property_value("").is_ok());
        assert!(validate_property_value("15").is_ok());
        assert!(validate_property_value(&"x".repeat(91)).is_ok());
    }

    #[test]
    fn invalid_values() {
        assert!(validate_property_value(&"x".repeat(92)).is_err());
    }
}
