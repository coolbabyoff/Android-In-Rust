//! In-memory property store.
//!
//! Stores key-value system properties in a thread-safe hash map, with optional
//! namespace support mirroring AOSP property namespaces (system, vendor, product,
//! system_ext, odm, oem). No namespace-specific restrictions are enforced yet —
//! those are deferred until the namespace design is studied against AOSP.

use std::collections::HashMap;
use std::sync::RwLock;

use crate::validation::{PropertyError, validate_property_name, validate_property_value};

/// Maximum length of a property name (in characters, excluding null terminator).
pub const MAX_NAME_LEN: usize = 31;

/// Maximum length of a property value (in characters, excluding null terminator).
pub const MAX_VALUE_LEN: usize = 91;

/// A single property entry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Property {
    pub name: String,
    pub value: String,
}

/// Result type for store operations.
pub type StoreResult<T> = Result<T, PropertyError>;

/// Thread-safe in-memory property store.
///
/// All operations are synchronized with an `RwLock`. Reads (get, list) take a
/// read lock; writes (set, remove) take a write lock.
#[derive(Debug, Default)]
pub struct PropertyStore {
    /// Properties keyed by name.
    properties: RwLock<HashMap<String, String>>,
}

impl PropertyStore {
    /// Creates a new empty property store.
    pub fn new() -> Self {
        Self::default()
    }

    /// Retrieves the value of a property by name.
    ///
    /// Returns `Ok(None)` if the property does not exist.
    pub fn get(&self, name: &str) -> StoreResult<Option<String>> {
        let properties = self
            .properties
            .read()
            .map_err(|_| PropertyError::StorePoisoned)?;
        Ok(properties.get(name).cloned())
    }

    /// Sets a property to a value, creating it if it does not exist.
    ///
    /// The name and value are validated before insertion. Returns the previous
    /// value if the property already existed.
    pub fn set(&self, name: &str, value: &str) -> StoreResult<Option<String>> {
        validate_property_name(name)?;
        validate_property_value(value)?;

        let mut properties = self
            .properties
            .write()
            .map_err(|_| PropertyError::StorePoisoned)?;
        Ok(properties.insert(name.to_string(), value.to_string()))
    }

    /// Removes a property by name.
    ///
    /// Returns `Ok(None)` if the property did not exist.
    pub fn remove(&self, name: &str) -> StoreResult<Option<String>> {
        let mut properties = self
            .properties
            .write()
            .map_err(|_| PropertyError::StorePoisoned)?;
        Ok(properties.remove(name))
    }

    /// Lists all properties as `(name, value)` pairs.
    pub fn list(&self) -> StoreResult<Vec<Property>> {
        let properties = self
            .properties
            .read()
            .map_err(|_| PropertyError::StorePoisoned)?;
        Ok(properties
            .iter()
            .map(|(name, value)| Property {
                name: name.clone(),
                value: value.clone(),
            })
            .collect())
    }

    /// Returns the number of properties in the store.
    pub fn len(&self) -> StoreResult<usize> {
        let properties = self
            .properties
            .read()
            .map_err(|_| PropertyError::StorePoisoned)?;
        Ok(properties.len())
    }

    /// Returns `true` if the store contains no properties.
    pub fn is_empty(&self) -> StoreResult<bool> {
        let properties = self
            .properties
            .read()
            .map_err(|_| PropertyError::StorePoisoned)?;
        Ok(properties.is_empty())
    }

    /// Checks whether a property with the given name exists.
    pub fn contains(&self, name: &str) -> StoreResult<bool> {
        let properties = self
            .properties
            .read()
            .map_err(|_| PropertyError::StorePoisoned)?;
        Ok(properties.contains_key(name))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn set_and_get() {
        let store = PropertyStore::new();
        assert!(store.is_empty().unwrap());
        assert_eq!(store.len().unwrap(), 0);

        let prev = store.set("ro.build.version.release", "15").unwrap();
        assert_eq!(prev, None);
        assert!(!store.is_empty().unwrap());
        assert_eq!(store.len().unwrap(), 1);

        let val = store.get("ro.build.version.release").unwrap();
        assert_eq!(val, Some("15".to_string()));
    }

    #[test]
    fn set_returns_previous_value() {
        let store = PropertyStore::new();
        store.set("ro.product.model", "Pixel 8").unwrap();
        let prev = store.set("ro.product.model", "Pixel 9").unwrap();
        assert_eq!(prev, Some("Pixel 8".to_string()));
        assert_eq!(
            store.get("ro.product.model").unwrap(),
            Some("Pixel 9".to_string())
        );
    }

    #[test]
    fn get_missing_returns_none() {
        let store = PropertyStore::new();
        assert_eq!(store.get("ro.does.not.exist").unwrap(), None);
    }

    #[test]
    fn remove_existing() {
        let store = PropertyStore::new();
        store.set("persist.sys.locale", "en-US").unwrap();
        let removed = store.remove("persist.sys.locale").unwrap();
        assert_eq!(removed, Some("en-US".to_string()));
        assert_eq!(store.get("persist.sys.locale").unwrap(), None);
    }

    #[test]
    fn remove_missing_returns_none() {
        let store = PropertyStore::new();
        assert_eq!(store.remove("no.such.property").unwrap(), None);
    }

    #[test]
    fn list_returns_all() {
        let store = PropertyStore::new();
        store.set("a", "1").unwrap();
        store.set("b", "2").unwrap();
        store.set("c", "3").unwrap();

        let props = store.list().unwrap();
        assert_eq!(props.len(), 3);

        let names: Vec<&str> = props.iter().map(|p| p.name.as_str()).collect();
        assert!(names.contains(&"a"));
        assert!(names.contains(&"b"));
        assert!(names.contains(&"c"));
    }

    #[test]
    fn rejects_invalid_name() {
        let store = PropertyStore::new();
        assert!(store.set("", "value").is_err());
        assert!(store.set("123bad", "value").is_err());
        assert!(store.set("has-dash", "value").is_err());
        assert!(store.set(&"a".repeat(32), "value").is_err());
    }

    #[test]
    fn rejects_invalid_value() {
        let store = PropertyStore::new();
        assert!(store.set("valid.name", &"x".repeat(92)).is_err());
        assert!(store.set("valid.name", "short value").is_ok());
    }
}
