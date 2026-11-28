//! Driving a running window from a shell: the `control` subcommand sends one
//! JSON request over a Unix socket and prints the reply.

use std::path::PathBuf;

pub mod client;
pub mod protocol;
pub mod server;
mod shot;
mod status;

/// The socket the running app listens on, inside the channel's config
/// directory so that builds of different channels do not share it.
pub fn socket_path() -> Option<PathBuf> {
    warp_core::paths::warp_home_config_dir().map(|dir| dir.join("control.sock"))
}
