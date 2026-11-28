use std::path::PathBuf;

use clap::Subcommand;

/// Drives a running window through its control socket.
#[derive(Debug, Clone, PartialEq, Eq, Subcommand)]
pub enum ControlCommand {
    /// List the actions that `do` accepts.
    Actions,

    /// Run an action in the focused view of a window.
    Do {
        /// Name of the action, as listed by `actions`.
        name: String,
        /// Window id, as reported by `status`. Defaults to the active window.
        #[arg(long)]
        window: Option<usize>,
    },

    /// Report the windows, tabs and panes.
    Status,

    /// Save a PNG of a window's next rendered frame.
    Shot {
        /// File to write.
        path: PathBuf,
        /// Window id, as reported by `status`. Defaults to the active window.
        #[arg(long)]
        window: Option<usize>,
    },
}

#[cfg(test)]
#[path = "control_tests.rs"]
mod tests;
