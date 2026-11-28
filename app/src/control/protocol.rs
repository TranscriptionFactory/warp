//! Wire types of the control socket: one JSON line per request, one JSON line
//! per reply, one request per connection.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use warpui::WindowId;

/// A request from the `control` subcommand to the running app.
///
/// `window` selects a window by the id that `status` reports. When absent,
/// the request targets the active window.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "cmd", rename_all = "snake_case")]
pub enum Request {
    /// Lists the actions that `Do` accepts.
    Actions,
    /// Runs the action called `name` in the focused view of the window.
    Do {
        name: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        window: Option<WindowId>,
    },
    /// Reports the windows, tabs and panes.
    Status,
    /// Saves a PNG of the window's next rendered frame to the absolute `path`.
    Shot {
        path: PathBuf,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        window: Option<WindowId>,
    },
}

/// The reply to a [`Request`]: `{"ok":true,"result":…}` or
/// `{"ok":false,"error":"…"}`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Reply {
    pub ok: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub result: Option<serde_json::Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

impl Reply {
    pub fn ok(result: impl Serialize) -> Self {
        match serde_json::to_value(result) {
            Ok(result) => Self {
                ok: true,
                result: Some(result),
                error: None,
            },
            Err(err) => Self::error(format!("could not encode the reply: {err}")),
        }
    }

    pub fn error(error: impl Into<String>) -> Self {
        Self {
            ok: false,
            result: None,
            error: Some(error.into()),
        }
    }
}

/// One entry of the `Actions` result.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ActionInfo {
    pub name: String,
    pub description: String,
}

/// The `Status` result.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Status {
    pub windows: Vec<WindowStatus>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WindowStatus {
    pub id: WindowId,
    /// Whether this is the active window.
    pub active: bool,
    pub active_tab: usize,
    pub tabs: Vec<TabStatus>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TabStatus {
    pub title: Option<String>,
    /// The tab's panes in layout order, flattened.
    pub panes: Vec<PaneStatus>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PaneStatus {
    /// The pane's content kind in snake_case, such as `terminal`.
    pub kind: String,
    pub focused: bool,
    /// The working directory, for terminal panes that report one.
    pub cwd: Option<String>,
}

#[cfg(test)]
#[path = "protocol_tests.rs"]
mod tests;
