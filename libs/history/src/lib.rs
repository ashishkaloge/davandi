//! Davandi's saved history: the SQLite file, and the numbers worked out from it.

pub mod db;
pub mod report;
pub mod youtube;

use std::sync::{Mutex, MutexGuard, PoisonError};

/// A panic elsewhere can't leave the database half-written, since every change is one
/// transaction, so a poisoned lock is safe to keep using.
pub fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}
