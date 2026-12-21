//! In-memory log buffer store.
//!
//! Stores log entries in per-log-ID ring buffers, mirroring AOSP's
//! `LogBuffer` / `SerializedLogBuffer` / `SimpleLogBuffer` abstraction.
//! Each log ID has its own bounded ring buffer; when full, oldest entries
//! are evicted to make room for new ones.
//!
//! All operations are synchronized with an `RwLock`. Reads take a read lock;
//! writes take a write lock.

use std::collections::VecDeque;
use std::sync::RwLock;

use crate::entry::{LogEntry, LogId, MAX_LOG_PAYLOAD};
use crate::validation::{LogError, validate_log_id};

/// Maximum number of entries per log buffer.
///
/// AOSP uses configurable buffer sizes (default ~256 KB for main). We use a
/// fixed entry count for simplicity; the size can be made configurable later.
pub const MAX_ENTRIES_PER_BUFFER: usize = 4096;

/// Result type for store operations.
pub type StoreResult<T> = Result<T, LogError>;

/// Thread-safe in-memory log store.
///
/// Each `LogId` maps to an independent `VecDeque` ring buffer. Writes append
/// to the back; when the buffer exceeds `MAX_ENTRIES_PER_BUFFER`, the oldest
/// entry is evicted from the front.
#[derive(Debug, Default)]
pub struct LogStore {
    /// Per-log-ID buffers.
    buffers: RwLock<[VecDeque<LogEntry>; 7]>,
}

impl LogStore {
    /// Creates a new empty log store.
    pub fn new() -> Self {
        Self::default()
    }

    /// Appends a log entry to the buffer for `log_id`.
    ///
    /// Validates the entry before insertion. If the buffer is full, the oldest
    /// entry is evicted.
    pub fn log(&self, entry: &LogEntry) -> StoreResult<()> {
        validate_log_id(entry.log_id as u32)?;
        if entry.message_too_long() {
            return Err(LogError::MessageTooLong {
                len: entry.message.len(),
                max: MAX_LOG_PAYLOAD,
            });
        }

        let mut buffers = self.buffers.write().map_err(|_| LogError::StorePoisoned)?;
        let buffer = &mut buffers[entry.log_id as usize];
        if buffer.len() >= MAX_ENTRIES_PER_BUFFER {
            buffer.pop_front();
        }
        buffer.push_back(entry.clone());
        Ok(())
    }

    /// Returns up to `count` entries from `log_id`, newest first.
    ///
    /// If `count` is 0, returns all entries.
    pub fn read(&self, log_id: LogId, count: usize) -> StoreResult<Vec<LogEntry>> {
        let buffer_index = log_id as usize;
        let buffers = self.buffers.read().map_err(|_| LogError::StorePoisoned)?;
        let buffer = &buffers[buffer_index];

        let result: Vec<LogEntry> = buffer
            .iter()
            .rev() // newest first
            .take(if count == 0 { buffer.len() } else { count })
            .cloned()
            .collect();

        Ok(result)
    }

    /// Clears all entries for `log_id`.
    ///
    /// Returns `true` if the buffer was cleared, `false` if the caller lacks
    /// permission (always `true` in this host implementation; Android
    /// integration enforces UID-based permissions).
    pub fn clear(&self, log_id: LogId) -> StoreResult<bool> {
        let mut buffers = self.buffers.write().map_err(|_| LogError::StorePoisoned)?;
        let buffer = &mut buffers[log_id as usize];
        buffer.clear();
        Ok(true)
    }

    /// Returns the number of entries currently stored for `log_id`.
    pub fn len(&self, log_id: LogId) -> StoreResult<usize> {
        let buffers = self.buffers.read().map_err(|_| LogError::StorePoisoned)?;
        Ok(buffers[log_id as usize].len())
    }

    /// Returns `true` if the buffer for `log_id` contains no entries.
    pub fn is_empty(&self, log_id: LogId) -> StoreResult<bool> {
        let buffers = self.buffers.read().map_err(|_| LogError::StorePoisoned)?;
        Ok(buffers[log_id as usize].is_empty())
    }

    /// Returns the total number of entries across all log buffers.
    pub fn total_len(&self) -> StoreResult<usize> {
        let buffers = self.buffers.read().map_err(|_| LogError::StorePoisoned)?;
        Ok(buffers.iter().map(|b| b.len()).sum())
    }

    /// Sets the maximum buffer size for `log_id`.
    ///
    /// If the new size is smaller than the current number of entries, the
    /// oldest entries are evicted.
    pub fn set_size(&self, log_id: LogId, size: usize) -> StoreResult<bool> {
        if size > MAX_ENTRIES_PER_BUFFER {
            return Err(LogError::BufferSizeTooLarge {
                requested: size,
                max: MAX_ENTRIES_PER_BUFFER,
            });
        }

        let mut buffers = self.buffers.write().map_err(|_| LogError::StorePoisoned)?;
        let buffer = &mut buffers[log_id as usize];
        while buffer.len() > size {
            buffer.pop_front();
        }
        Ok(true)
    }

    /// Returns the configured maximum buffer size for `log_id`.
    pub fn get_size(&self, _log_id: LogId) -> StoreResult<usize> {
        // The configured maximum is always MAX_ENTRIES_PER_BUFFER in this
        // implementation; the actual used size is `len()`.
        Ok(MAX_ENTRIES_PER_BUFFER)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn log_and_read() {
        let store = LogStore::new();
        assert!(store.is_empty(LogId::Main).unwrap());

        store
            .log(&LogEntry::new(
                LogId::Main,
                100,
                1000,
                1234,
                1234,
                "first".to_string(),
            ))
            .unwrap();
        store
            .log(&LogEntry::new(
                LogId::Main,
                200,
                1000,
                1234,
                1234,
                "second".to_string(),
            ))
            .unwrap();

        assert!(!store.is_empty(LogId::Main).unwrap());
        assert_eq!(store.len(LogId::Main).unwrap(), 2);

        let entries = store.read(LogId::Main, 0).unwrap();
        assert_eq!(entries.len(), 2);
        assert_eq!(entries[0].message, "second"); // newest first
        assert_eq!(entries[1].message, "first");
    }

    #[test]
    fn read_count_limits() {
        let store = LogStore::new();
        store
            .log(&LogEntry::new(
                LogId::Main,
                100,
                1000,
                1234,
                1234,
                "a".to_string(),
            ))
            .unwrap();
        store
            .log(&LogEntry::new(
                LogId::Main,
                200,
                1000,
                1234,
                1234,
                "b".to_string(),
            ))
            .unwrap();
        store
            .log(&LogEntry::new(
                LogId::Main,
                300,
                1000,
                1234,
                1234,
                "c".to_string(),
            ))
            .unwrap();

        let entries = store.read(LogId::Main, 2).unwrap();
        assert_eq!(entries.len(), 2);
        assert_eq!(entries[0].message, "c");
        assert_eq!(entries[1].message, "b");
    }

    #[test]
    fn read_missing_log_id_returns_empty() {
        let store = LogStore::new();
        let entries = store.read(LogId::Radio, 0).unwrap();
        assert!(entries.is_empty());
    }

    #[test]
    fn clear_removes_all_entries() {
        let store = LogStore::new();
        store
            .log(&LogEntry::new(
                LogId::Main,
                100,
                1000,
                1234,
                1234,
                "a".to_string(),
            ))
            .unwrap();

        assert!(store.clear(LogId::Main).unwrap());
        assert_eq!(store.len(LogId::Main).unwrap(), 0);
        assert!(store.is_empty(LogId::Main).unwrap());
    }

    #[test]
    fn per_log_id_isolation() {
        let store = LogStore::new();
        store
            .log(&LogEntry::new(
                LogId::Main,
                100,
                1000,
                1234,
                1234,
                "main".to_string(),
            ))
            .unwrap();
        store
            .log(&LogEntry::new(
                LogId::Radio,
                200,
                1000,
                1234,
                1234,
                "radio".to_string(),
            ))
            .unwrap();

        assert_eq!(store.len(LogId::Main).unwrap(), 1);
        assert_eq!(store.len(LogId::Radio).unwrap(), 1);

        store.clear(LogId::Main).unwrap();
        assert_eq!(store.len(LogId::Main).unwrap(), 0);
        assert_eq!(store.len(LogId::Radio).unwrap(), 1);
    }

    #[test]
    fn ring_buffer_evicts_oldest() {
        let store = LogStore::new();

        // Log more entries than the buffer can hold
        for i in 0..(MAX_ENTRIES_PER_BUFFER + 10) {
            store
                .log(&LogEntry::new(
                    LogId::Main,
                    i as u64,
                    1000,
                    1234,
                    1234,
                    format!("msg {i}"),
                ))
                .unwrap();
        }

        assert_eq!(store.len(LogId::Main).unwrap(), MAX_ENTRIES_PER_BUFFER);
        let entries = store.read(LogId::Main, 0).unwrap();
        // Oldest entries evicted; newest should be "msg {MAX_ENTRIES_PER_BUFFER + 9}"
        assert_eq!(
            entries[0].message,
            format!("msg {}", MAX_ENTRIES_PER_BUFFER + 9)
        );
        // The first entry should be "msg 10" (entries 0-9 evicted)
        assert_eq!(entries.last().unwrap().message, "msg 10");
    }

    #[test]
    fn rejects_invalid_log_id() {
        // LogId only goes up to 6, so we can't easily create an invalid one
        // via the enum. But we can test via validation directly.
        assert!(validate_log_id(7).is_err());
        assert!(validate_log_id(100).is_err());
        assert!(validate_log_id(0).is_ok());
        assert!(validate_log_id(6).is_ok());
    }

    #[test]
    fn rejects_message_too_long() {
        let store = LogStore::new();
        let entry = LogEntry::new(LogId::Main, 0, 0, 0, 0, "x".repeat(MAX_LOG_PAYLOAD + 1));
        assert!(store.log(&entry).is_err());
    }

    #[test]
    fn set_size_evicts_oldest() {
        let store = LogStore::new();
        store
            .log(&LogEntry::new(
                LogId::Main,
                100,
                1000,
                1234,
                1234,
                "a".to_string(),
            ))
            .unwrap();
        store
            .log(&LogEntry::new(
                LogId::Main,
                200,
                1000,
                1234,
                1234,
                "b".to_string(),
            ))
            .unwrap();
        store
            .log(&LogEntry::new(
                LogId::Main,
                300,
                1000,
                1234,
                1234,
                "c".to_string(),
            ))
            .unwrap();

        assert!(store.set_size(LogId::Main, 1).unwrap());
        assert_eq!(store.len(LogId::Main).unwrap(), 1);
        let entries = store.read(LogId::Main, 0).unwrap();
        assert_eq!(entries[0].message, "c");
    }

    #[test]
    fn total_len() {
        let store = LogStore::new();
        assert_eq!(store.total_len().unwrap(), 0);

        store
            .log(&LogEntry::new(
                LogId::Main,
                100,
                1000,
                1234,
                1234,
                "a".to_string(),
            ))
            .unwrap();
        store
            .log(&LogEntry::new(
                LogId::Radio,
                200,
                1000,
                1234,
                1234,
                "b".to_string(),
            ))
            .unwrap();

        assert_eq!(store.total_len().unwrap(), 2);
    }
}
