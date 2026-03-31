use std::time::Duration;

/// Controls how long [`crate::WinSystemMutex::try_lock`] waits to acquire the mutex.
///
/// # Examples
///
/// ```no_run
/// use win_mutex::{WinSystemMutex, MutexIdentifier, LockTimeout};
/// use std::time::Duration;
///
/// # fn main() -> Result<(), Box<dyn std::error::Error>> {
/// let mutex = WinSystemMutex::new(MutexIdentifier::Local("my-mutex".to_string()))?;
///
/// // Poll once; fail immediately if not available
/// let _ = mutex.try_lock(LockTimeout::Immediate);
///
/// // Wait up to 5 seconds
/// let _ = mutex.try_lock(LockTimeout::After(Duration::from_secs(5)));
///
/// // Block until the mutex is available
/// let _ = mutex.try_lock(LockTimeout::Infinite);
/// # Ok(())
/// # }
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LockTimeout {
    /// Return immediately if the mutex is not available.
    Immediate,

    /// Wait up to the given duration before giving up.
    ///
    /// Millisecond precision; sub-millisecond values are truncated to 0 ms
    /// (i.e. treated as [`LockTimeout::Immediate`]).
    After(Duration),

    /// Block until the mutex becomes available.
    Infinite,
}

impl LockTimeout {
    /// Converts to the millisecond value expected by `WaitForSingleObject`.
    pub(crate) fn as_millis_u32(&self) -> u32 {
        match self {
            LockTimeout::Immediate => 0,
            LockTimeout::After(d) => d.as_millis().min(u32::MAX as u128) as u32,
            LockTimeout::Infinite => u32::MAX, // INFINITE
        }
    }
}

