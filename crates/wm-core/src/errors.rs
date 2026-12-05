use thiserror::Error;

#[derive(Debug, Error)]
pub enum WmError {
    #[error("X11 error: {0}")]
    X11(#[from] x11rb::errors::ReplyError),
    #[error("X11 connection error: {0}")]
    X11Connect(#[from] x11rb::errors::ConnectError),
    #[error("X11 connection error: {0}")]
    X11Conn(#[from] x11rb::errors::ConnectionError),
    #[error("Another window manager is already running (SubstructureRedirect is taken)")]
    AnotherWmRunning,
    #[error("Anyhow: {0}")]
    Other(#[from] anyhow::Error),
}
