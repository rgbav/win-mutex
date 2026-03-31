
#[derive(Debug, thiserror::Error)]
pub enum WaitError {
    #[error("Timeout waiting for mutex")]
    Timeout,
    #[error("Failed to wait for mutex. Error code: {0}")]
    Failed(u32),
}