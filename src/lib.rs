//! A simple wrapper for Windows system-wide mutexes.
//!
//! This crate provides a safe and idiomatic Rust interface to Windows named mutexes,
//! supporting both global (machine-wide) and local (session-specific) scopes.
//!
//! # Examples
//!
//! ```no_run
//! use win_mutex::{WinSystemMutex, MutexIdentifier};
//!
//! # fn main() -> Result<(), Box<dyn std::error::Error>> {
//! // Create a global mutex
//! let mutex = WinSystemMutex::new(MutexIdentifier::Global("MyMutex".to_string()))?;
//!
//! // Try to acquire the lock with a 5 second timeout
//! let _guard = mutex.try_lock(win_mutex::LockTimeout::After(std::time::Duration::from_secs(5)))?;
//!
//! // Lock is held while guard is in scope
//! println!("Mutex acquired!");
//! // Lock is automatically released when guard is dropped
//! # Ok(())
//! # }
//! ```

mod errors;
mod mutex;
mod identifier;
mod timeout;

pub use errors::*;
pub use mutex::{WinSystemMutex, WinSystemMutexGuard};
pub use identifier::MutexIdentifier;
pub use timeout::LockTimeout;