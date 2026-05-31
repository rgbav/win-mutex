
#[derive(Debug, thiserror::Error)]
pub enum WaitError {
    #[error("timeout waiting for mutex")]
    Timeout,
    #[error("failed to wait for mutex - error code: {0}")]
    Failed(u32),
}