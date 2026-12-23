//! In-memory crash report store.
//!
//! Stores crash reports keyed by process ID in a bounded hash map, mirroring
//! AOSP's tombstoned crash queue behavior. Each PID maps to its most recent
//! crash report; older reports for the same PID are replaced.
//!
//! All operations are synchronized with an `RwLock`. Reads take a read lock;
//! writes take a write lock.

use std::collections::HashMap;
use std::sync::RwLock;

use crate::entry::{CrashReport, DumpType};
use crate::validation::{CrashError, validate_pid};

/// Maximum number of crash reports stored across all PIDs.
///
/// AOSP tombstoned stores up to 32 tombstones and 64 ANRs. We use a fixed limit
/// for simplicity; this can be made configurable later.
pub const MAX_CRASH_REPORTS: usize = 256;

/// Result type for store operations.
pub type StoreResult<T> = Result<T, CrashError>;

/// Thread-safe in-memory crash report store.
///
/// Each PID maps to its most recent `CrashReport`. When the store is full and a
/// new report for a new PID arrives, the oldest report is evicted.
#[derive(Debug, Default)]
pub struct CrashStore {
    /// Reports keyed by PID, in insertion order.
    reports: RwLock<HashMap<u32, CrashReport>>,
    /// Insertion order of PIDs (for eviction ordering).
    order: RwLock<Vec<u32>>,
}

impl CrashStore {
    /// Creates a new empty crash store.
    pub fn new() -> Self {
        Self::default()
    }

    /// Stores a crash report, replacing any existing report for the same PID.
    ///
    /// If the store is full and the PID is new, the oldest report is evicted.
    pub fn add(&self, report: &CrashReport) -> StoreResult<()> {
        validate_pid(report.pid)?;

        let mut reports = self
            .reports
            .write()
            .map_err(|_| CrashError::StorePoisoned)?;
        let mut order = self.order.write().map_err(|_| CrashError::StorePoisoned)?;

        // Replace existing report for this PID, or insert a new one.
        if let std::collections::hash_map::Entry::Occupied(mut e) = reports.entry(report.pid) {
            e.insert(report.clone());
            return Ok(());
        }

        // Evict oldest if at capacity.
        if reports.len() >= MAX_CRASH_REPORTS
            && let Some(oldest_pid) = order.first().cloned()
        {
            order.remove(0);
            reports.remove(&oldest_pid);
        }

        reports.insert(report.pid, report.clone());
        order.push(report.pid);
        Ok(())
    }

    /// Retrieves the crash report for a PID, if any.
    pub fn get(&self, pid: u32) -> StoreResult<Option<CrashReport>> {
        validate_pid(pid)?;
        let reports = self.reports.read().map_err(|_| CrashError::StorePoisoned)?;
        Ok(reports.get(&pid).cloned())
    }

    /// Removes the crash report for a PID, if any.
    ///
    /// Returns `true` if a report was removed, `false` if none existed.
    pub fn remove(&self, pid: u32) -> StoreResult<bool> {
        validate_pid(pid)?;
        let mut reports = self
            .reports
            .write()
            .map_err(|_| CrashError::StorePoisoned)?;
        let mut order = self.order.write().map_err(|_| CrashError::StorePoisoned)?;

        let removed = reports.remove(&pid).is_some();
        if removed {
            order.retain(|&p| p != pid);
        }
        Ok(removed)
    }

    /// Lists all crash reports as a vector, in insertion order (oldest first).
    pub fn list(&self) -> StoreResult<Vec<CrashReport>> {
        let reports = self.reports.read().map_err(|_| CrashError::StorePoisoned)?;
        let order = self.order.read().map_err(|_| CrashError::StorePoisoned)?;

        let mut result = Vec::with_capacity(order.len());
        for pid in order.iter() {
            if let Some(report) = reports.get(pid) {
                result.push(report.clone());
            }
        }
        Ok(result)
    }

    /// Returns the number of crash reports currently stored.
    pub fn len(&self) -> StoreResult<usize> {
        let reports = self.reports.read().map_err(|_| CrashError::StorePoisoned)?;
        Ok(reports.len())
    }

    /// Returns `true` if the store contains no reports.
    pub fn is_empty(&self) -> StoreResult<bool> {
        let reports = self.reports.read().map_err(|_| CrashError::StorePoisoned)?;
        Ok(reports.is_empty())
    }

    /// Clears all crash reports.
    pub fn clear_all(&self) -> StoreResult<usize> {
        let mut reports = self
            .reports
            .write()
            .map_err(|_| CrashError::StorePoisoned)?;
        let mut order = self.order.write().map_err(|_| CrashError::StorePoisoned)?;
        let count = reports.len();
        reports.clear();
        order.clear();
        Ok(count)
    }

    /// Returns the number of reports for a specific dump type.
    pub fn count_by_type(&self, dump_type: DumpType) -> StoreResult<usize> {
        let reports = self.reports.read().map_err(|_| CrashError::StorePoisoned)?;
        Ok(reports
            .values()
            .filter(|r| r.dump_type == dump_type)
            .count())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn add_and_get() {
        let store = CrashStore::new();
        assert!(store.is_empty().unwrap());
        assert_eq!(store.len().unwrap(), 0);

        let report = CrashReport::new(1234, 1234, DumpType::Tombstone, 1000, None);
        store.add(&report).unwrap();

        assert!(!store.is_empty().unwrap());
        assert_eq!(store.len().unwrap(), 1);

        let retrieved = store.get(1234).unwrap();
        assert_eq!(retrieved, Some(report));
    }

    #[test]
    fn get_missing_returns_none() {
        let store = CrashStore::new();
        assert_eq!(store.get(9999).unwrap(), None);
    }

    #[test]
    fn add_replaces_existing() {
        let store = CrashStore::new();

        let report1 = CrashReport::new(1234, 1234, DumpType::Tombstone, 1000, None);
        store.add(&report1).unwrap();

        let report2 = CrashReport::new(1234, 1234, DumpType::NativeBacktrace, 2000, None);
        store.add(&report2).unwrap();

        assert_eq!(store.len().unwrap(), 1);
        let retrieved = store.get(1234).unwrap();
        assert_eq!(retrieved, Some(report2));
    }

    #[test]
    fn remove_existing() {
        let store = CrashStore::new();
        let report = CrashReport::new(1234, 1234, DumpType::Tombstone, 1000, None);
        store.add(&report).unwrap();

        assert!(store.remove(1234).unwrap());
        assert_eq!(store.get(1234).unwrap(), None);
        assert!(store.is_empty().unwrap());
    }

    #[test]
    fn remove_missing_returns_false() {
        let store = CrashStore::new();
        assert!(!store.remove(9999).unwrap());
    }

    #[test]
    fn list_returns_all_in_order() {
        let store = CrashStore::new();

        store
            .add(&CrashReport::new(100, 100, DumpType::Tombstone, 1000, None))
            .unwrap();
        store
            .add(&CrashReport::new(
                200,
                200,
                DumpType::NativeBacktrace,
                2000,
                None,
            ))
            .unwrap();
        store
            .add(&CrashReport::new(
                300,
                300,
                DumpType::JavaBacktrace,
                3000,
                None,
            ))
            .unwrap();

        let reports = store.list().unwrap();
        assert_eq!(reports.len(), 3);
        assert_eq!(reports[0].pid, 100);
        assert_eq!(reports[1].pid, 200);
        assert_eq!(reports[2].pid, 300);
    }

    #[test]
    fn clear_all() {
        let store = CrashStore::new();
        store
            .add(&CrashReport::new(100, 100, DumpType::Tombstone, 1000, None))
            .unwrap();
        store
            .add(&CrashReport::new(
                200,
                200,
                DumpType::NativeBacktrace,
                2000,
                None,
            ))
            .unwrap();

        assert_eq!(store.clear_all().unwrap(), 2);
        assert!(store.is_empty().unwrap());
        assert_eq!(store.len().unwrap(), 0);
    }

    #[test]
    fn count_by_type() {
        let store = CrashStore::new();

        store
            .add(&CrashReport::new(100, 100, DumpType::Tombstone, 1000, None))
            .unwrap();
        store
            .add(&CrashReport::new(200, 200, DumpType::Tombstone, 2000, None))
            .unwrap();
        store
            .add(&CrashReport::new(
                300,
                300,
                DumpType::NativeBacktrace,
                3000,
                None,
            ))
            .unwrap();

        assert_eq!(store.count_by_type(DumpType::Tombstone).unwrap(), 2);
        assert_eq!(store.count_by_type(DumpType::NativeBacktrace).unwrap(), 1);
        assert_eq!(store.count_by_type(DumpType::JavaBacktrace).unwrap(), 0);
    }

    #[test]
    fn rejects_invalid_pid() {
        let store = CrashStore::new();
        let report = CrashReport::new(0, 0, DumpType::Tombstone, 1000, None);
        assert!(store.add(&report).is_err());
    }

    #[test]
    fn evicts_oldest_when_full() {
        let store = CrashStore::new();

        // Fill the store to capacity with distinct PIDs.
        for i in 0..MAX_CRASH_REPORTS as u32 {
            store
                .add(&CrashReport::new(
                    i + 1,
                    i + 1,
                    DumpType::Tombstone,
                    i.into(),
                    None,
                ))
                .unwrap();
        }
        assert_eq!(store.len().unwrap(), MAX_CRASH_REPORTS);

        // Add one more for a new PID — the oldest (PID 1) should be evicted.
        store
            .add(&CrashReport::new(
                MAX_CRASH_REPORTS as u32 + 1,
                MAX_CRASH_REPORTS as u32 + 1,
                DumpType::Tombstone,
                MAX_CRASH_REPORTS as u64,
                None,
            ))
            .unwrap();

        assert_eq!(store.len().unwrap(), MAX_CRASH_REPORTS);
        assert!(store.get(1).unwrap().is_none());
        assert!(store.get(MAX_CRASH_REPORTS as u32 + 1).unwrap().is_some());
    }
}
