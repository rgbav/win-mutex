use windows::Win32::Foundation::*;
use windows::Win32::Security::{
    InitializeSecurityDescriptor, SetSecurityDescriptorDacl,
    PSECURITY_DESCRIPTOR, SECURITY_ATTRIBUTES, SECURITY_DESCRIPTOR,
};
use windows::Win32::System::Threading::{CreateMutexW, ReleaseMutex, WaitForSingleObject};
use windows::core::PCWSTR;

use crate::errors::WaitError;
use crate::identifier::MutexIdentifier;
use crate::timeout::LockTimeout;

/// A Windows system-wide mutex wrapper
pub struct WinSystemMutex {
    handle: HANDLE,
}

/// A guard that holds a lock on the mutex
/// 
/// The lock is automatically released when this guard is dropped.
pub struct WinSystemMutexGuard<'a> {
    mutex: &'a WinSystemMutex,
}

impl Drop for WinSystemMutexGuard<'_> {
    fn drop(&mut self) {
        unsafe {
            let _ = ReleaseMutex(self.mutex.handle);
        }
    }
}

impl WinSystemMutex {
    /// Builds a null-terminated UTF-16 mutex name with the appropriate kernel prefix.
    fn build_name(mutex_id: MutexIdentifier) -> Vec<u16> {
        (match mutex_id {
            MutexIdentifier::Global(name) => format!("Global\\{name}"),
            MutexIdentifier::Local(name) => format!("Local\\{name}"),
        })
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect()
    }

    /// Creates or opens a named system mutex with default security attributes.
    ///
    /// # Arguments
    ///
    /// * `mutex_id` - The mutex identifier (Global or Local scope with a name)
    ///
    /// # Returns
    ///
    /// Returns `Ok(WinSystemMutex)` on success, or `Err` if the mutex creation failed.
    pub fn new(mutex_id: MutexIdentifier) -> Result<Self, windows::core::Error> {
        let name_utf16 = Self::build_name(mutex_id);

        let handle = unsafe {
            CreateMutexW(
            None, // default security attributes
                false, // do not acquire immediately
                PCWSTR(name_utf16.as_ptr()), // name
            )
        }?;

        // TODO should the windows error be converted to an own type?

        Ok(Self { handle })
    }

    /// Creates or opens a named system mutex with a permissive NULL DACL.
    ///
    /// A NULL DACL grants full access to every user and session, so a
    /// lower-privileged process (e.g. a standard desktop app) can open the
    /// same `Global\` mutex that was created by a Windows service or an
    /// elevated process.
    ///
    /// # Arguments
    ///
    /// * `mutex_id` - The mutex identifier (Global or Local scope with a name)
    ///
    /// # Returns
    ///
    /// Returns `Ok(WinSystemMutex)` on success, or `Err` if the mutex creation
    /// or security-descriptor setup failed.
    ///
    /// # Security note
    ///
    /// A NULL DACL removes all access restrictions on the kernel object.
    /// Only use this for coordination primitives like mutexes, not for
    /// objects that guard sensitive data.
    pub fn new_permissive(mutex_id: MutexIdentifier) -> Result<Self, windows::core::Error> {
        let name_utf16 = Self::build_name(mutex_id);

        // Build a security descriptor with a NULL DACL.
        // Both `sd` and `sa` must stay alive until after CreateMutexW returns,
        // so they are kept on the same stack frame.
        let mut sd = SECURITY_DESCRIPTOR::default();
        unsafe {
            InitializeSecurityDescriptor(
                PSECURITY_DESCRIPTOR(&mut sd as *mut _ as *mut _),
                1, // SECURITY_DESCRIPTOR_REVISION
            )?;
            SetSecurityDescriptorDacl(
                PSECURITY_DESCRIPTOR(&mut sd as *mut _ as *mut _),
                true,  // DACL is present
                None,  // NULL DACL → grant full access to everyone
                false, // not a defaulted DACL
            )?;
        }

        let sa = SECURITY_ATTRIBUTES {
            nLength: std::mem::size_of::<SECURITY_ATTRIBUTES>() as u32,
            lpSecurityDescriptor: &mut sd as *mut _ as *mut _,
            bInheritHandle: false.into(),
        };

        let handle = unsafe {
            CreateMutexW(
                Some(&sa),
                false,
                PCWSTR(name_utf16.as_ptr()),
            )
        }?;

        Ok(Self { handle })
    }

    /// Attempts to acquire the mutex.
    ///
    /// # Arguments
    ///
    /// * `timeout` - A [`LockTimeout`] controlling how long to wait:
    ///   [`LockTimeout::Immediate`] returns right away,
    ///   [`LockTimeout::After`] waits up to a given [`Duration`](std::time::Duration),
    ///   [`LockTimeout::Infinite`] blocks until the mutex is available.
    ///
    /// # Returns
    ///
    /// Returns `Ok(WinSystemMutexGuard)` if the mutex was acquired, or `Err(WaitError)` otherwise.
    pub fn try_lock(&self, timeout: LockTimeout) -> Result<WinSystemMutexGuard<'_>, WaitError> {
        let result = unsafe { WaitForSingleObject(self.handle, timeout.as_millis_u32()) };

        match result {
            WAIT_OBJECT_0 => Ok(WinSystemMutexGuard { mutex: self }),
            WAIT_ABANDONED => Ok(WinSystemMutexGuard { mutex: self }),
            WAIT_TIMEOUT => Err(WaitError::Timeout),
            _ => Err(WaitError::Failed(result.0)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Arc, Barrier};

    // --- Creation ---

    #[test]
    fn new_local_succeeds() {
        let result = WinSystemMutex::new(MutexIdentifier::Local("win-mutex-test-new-local".to_string()));
        assert!(result.is_ok());
    }

    #[test]
    fn new_global_succeeds() {
        let result = WinSystemMutex::new(MutexIdentifier::Global("win-mutex-test-new-global".to_string()));
        assert!(result.is_ok());
    }

    #[test]
    fn new_permissive_local_succeeds() {
        let result = WinSystemMutex::new_permissive(MutexIdentifier::Local("win-mutex-test-permissive-local".to_string()));
        assert!(result.is_ok());
    }

    #[test]
    fn new_permissive_global_succeeds() {
        let result = WinSystemMutex::new_permissive(MutexIdentifier::Global("win-mutex-test-permissive-global".to_string()));
        assert!(result.is_ok());
    }

    // --- Locking ---

    #[test]
    fn try_lock_succeeds() {
        let mutex = WinSystemMutex::new(MutexIdentifier::Local("win-mutex-test-lock-success".to_string())).unwrap();
        assert!(mutex.try_lock(LockTimeout::Immediate).is_ok());
    }

    /// Windows mutexes are recursive per-thread, so contention must be tested
    /// across two threads: one holds the lock while the other times out.
    #[test]
    fn try_lock_times_out_when_held() {
        let name = "win-mutex-test-timeout";
        let lock_held = Arc::new(Barrier::new(2));
        let test_done = Arc::new(Barrier::new(2));

        let b_held = Arc::clone(&lock_held);
        let b_done = Arc::clone(&test_done);

        let holder = std::thread::spawn(move || {
            let mutex = WinSystemMutex::new(MutexIdentifier::Local(name.to_string())).unwrap();
            let _guard = mutex.try_lock(LockTimeout::Infinite).unwrap();
            b_held.wait(); // signal: lock is held
            b_done.wait(); // keep lock until main thread is done testing
        });

        lock_held.wait(); // wait until the thread holds the lock

        let mutex2 = WinSystemMutex::new(MutexIdentifier::Local(name.to_string())).unwrap();
        let result = mutex2.try_lock(LockTimeout::Immediate); // should time out immediately
        assert!(matches!(result, Err(WaitError::Timeout)));

        test_done.wait(); // let the holder thread finish
        holder.join().unwrap();
    }

    /// Verify that dropping the guard releases the lock so another thread can acquire it.
    #[test]
    fn guard_releases_on_drop() {
        let name = "win-mutex-test-release";
        let mutex = WinSystemMutex::new(MutexIdentifier::Local(name.to_string())).unwrap();

        {
            let _guard = mutex.try_lock(LockTimeout::Immediate).unwrap();
        } // _guard dropped here → ReleaseMutex called

        let thread_acquired = Arc::new(Barrier::new(2));
        let b = Arc::clone(&thread_acquired);

        let thread = std::thread::spawn(move || {
            let m = WinSystemMutex::new(MutexIdentifier::Local(name.to_string())).unwrap();
            let result = m.try_lock(LockTimeout::After(std::time::Duration::from_millis(200)));
            b.wait();
            result.is_ok()
        });

        thread_acquired.wait();
        assert!(thread.join().unwrap(), "Expected to acquire mutex after guard was dropped");
    }

    // TODO test with multiple different users. Maybe only possible with integration test on Windows Server?
}