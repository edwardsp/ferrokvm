use thiserror::Error;

#[derive(Debug, Error)]
pub enum ControlError {
    #[error("{0}")]
    Invalid(String),
    #[error("input queue is full")]
    Busy,
    #[error("controller is stopped")]
    Stopped,
    #[error("device operation failed: {0}")]
    Device(String),
}
