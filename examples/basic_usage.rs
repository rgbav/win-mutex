use std::process::exit;

use win_mutex::{LockTimeout, WaitError, WinSystemMutex, MutexIdentifier};

fn main() {
    // alternatively: WinSystemMutex::new_permissive(...)
    let mutex = WinSystemMutex::new(
        MutexIdentifier::Global("dcf25dfb-ed09-43a7-b3b5-83c0065e89f4".to_string())
    ).expect("Failed to create mutex");

    let lock_result = mutex.try_lock(LockTimeout::After(std::time::Duration::from_secs(5)));

    match lock_result {
        Ok(_guard) => {
            println!("First instance acquired the mutex.");
            println!("running...");
            std::thread::sleep(std::time::Duration::from_secs(5));
            println!("mutex will be released when _guard goes out of scope.");
        }
        Err(WaitError::Timeout) => {
            println!("Another instance is already running. Exiting.");
            exit(0);
        }
        Err(WaitError::Failed(code)) => {
            println!("Failed to acquire mutex (error code: {code}). Exiting.");
            exit(1);
        }
    }
}