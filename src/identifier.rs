/// Identifies the scope and name of a mutex.
#[derive(Debug, Clone)]
pub enum MutexIdentifier {
    /// A mutex visible across all user sessions on the machine.
    /// Requires elevated privileges or appropriate ACL permissions.
    Global(String),
    
    /// A mutex visible only to the current user session (fast user switching).
    Local(String),
}