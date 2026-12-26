//! Process-local stand-in for native `CorsairDeviceGuard`.
//!
//! Native Acquire/Release is a named Windows mutex
//! `Global\\CorsairLinkReadWriteGuardMutex`. Non-Windows native is a no-op.
//! This crate serializes Corsair lighting access in-process without opening
//! devices.

#![forbid(unsafe_code)]

use std::sync::{Mutex, MutexGuard};

/// Native `CreateMutex` name used on Windows.
pub const WINDOWS_MUTEX_NAME: &str = "Global\\CorsairLinkReadWriteGuardMutex";

/// Serializes Corsair controller access the way native `CorsairDeviceGuard` does
/// on Windows, using a process-local mutex on every host.
#[derive(Debug)]
pub struct CorsairDeviceGuard {
    lock: Mutex<()>,
}

impl Default for CorsairDeviceGuard {
    fn default() -> Self {
        Self::new()
    }
}

impl CorsairDeviceGuard {
    #[must_use]
    pub const fn new() -> Self {
        Self {
            lock: Mutex::new(()),
        }
    }

    /// Native `Acquire`.
    ///
    /// # Panics
    ///
    /// Panics if the mutex is poisoned.
    pub fn acquire(&self) -> MutexGuard<'_, ()> {
        self.lock.lock().expect("Corsair device guard poisoned")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_mutex_name_matches_native() {
        assert_eq!(WINDOWS_MUTEX_NAME, "Global\\CorsairLinkReadWriteGuardMutex");
    }

    #[test]
    fn acquire_is_reentrant_after_drop() {
        let guard = CorsairDeviceGuard::new();
        drop(guard.acquire());
        drop(guard.acquire());
    }
}
