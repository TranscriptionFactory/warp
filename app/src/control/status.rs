//! Builds the `status` reply from the workspace snapshots that session
//! restoration also uses.

use warpui::{AppContext, SingletonEntity as _, WindowId};

use crate::app_state::{LeafContents, PaneNodeSnapshot, TabSnapshot, WindowSnapshot};
use crate::root_view::quake_mode_window_id;
use crate::workspace::WorkspaceRegistry;

use super::protocol::{PaneStatus, Status, TabStatus, WindowStatus};

/// The window a request without a window id targets: the active window, else
/// the most recently active one while the app is in the background, else the
/// newest workspace window (a restored window is neither until it is shown).
pub(super) fn target_window(app: &AppContext) -> Option<WindowId> {
    let windows = app.windows();
    windows
        .active_window()
        .or_else(|| windows.frontmost_window_id())
        .or_else(|| {
            app.window_ids()
                .filter(|window_id| {
                    WorkspaceRegistry::as_ref(app)
                        .get(*window_id, app)
                        .is_some_and(|workspace| !workspace.as_ref(app).is_tab_drag_preview())
                })
                .max()
        })
}

/// Reports every workspace window, paired with its id by snapshotting each
/// window's own workspace. Tab-drag preview windows are left out.
pub(super) fn status(app: &AppContext) -> Status {
    let active_window_id = target_window(app);
    let quake_mode_id = quake_mode_window_id();
    let windows = app
        .window_ids()
        .filter_map(|window_id| {
            let workspace = WorkspaceRegistry::as_ref(app).get(window_id, app)?;
            let workspace = workspace.as_ref(app);
            if workspace.is_tab_drag_preview() {
                return None;
            }
            let snapshot = workspace.snapshot(window_id, quake_mode_id == Some(window_id), app);
            Some(window_status(
                window_id,
                active_window_id == Some(window_id),
                &snapshot,
            ))
        })
        .collect();
    Status { windows }
}

fn window_status(id: WindowId, active: bool, snapshot: &WindowSnapshot) -> WindowStatus {
    WindowStatus {
        id,
        active,
        active_tab: snapshot.active_tab_index,
        tabs: snapshot.tabs.iter().map(tab_status).collect(),
    }
}

fn tab_status(tab: &TabSnapshot) -> TabStatus {
    let mut panes = Vec::new();
    push_leaves(&tab.root, &mut panes);
    TabStatus {
        title: tab.custom_title.clone(),
        panes,
    }
}

/// Appends the leaves under `node` to `panes`, depth first in layout order.
fn push_leaves(node: &PaneNodeSnapshot, panes: &mut Vec<PaneStatus>) {
    match node {
        PaneNodeSnapshot::Branch(branch) => {
            for (_, child) in &branch.children {
                push_leaves(child, panes);
            }
        }
        PaneNodeSnapshot::Leaf(leaf) => panes.push(PaneStatus {
            kind: kind(&leaf.contents).to_owned(),
            focused: leaf.is_focused,
            cwd: match &leaf.contents {
                LeafContents::Terminal(terminal) => terminal.cwd.clone(),
                _ => None,
            },
        }),
    }
}

fn kind(contents: &LeafContents) -> &'static str {
    match contents {
        LeafContents::Terminal(_) => "terminal",
        LeafContents::Notebook(_) => "notebook",
        LeafContents::Image { .. } => "image",
        LeafContents::AIDocument(_) => "ai_document",
        LeafContents::Code(_) => "code",
        LeafContents::EnvVarCollection(_) => "env_var_collection",
        LeafContents::Workflow(_) => "workflow",
        LeafContents::Settings(_) => "settings",
        LeafContents::AIFact(_) => "ai_fact",
        LeafContents::ExecutionProfileEditor => "execution_profile_editor",
        LeafContents::CodeReview(_) => "code_review",
        LeafContents::AmbientAgent(_) => "ambient_agent",
        LeafContents::Welcome { .. } => "welcome",
        LeafContents::GetStarted => "get_started",
        LeafContents::SshServer { .. } => "ssh_server",
        LeafContents::Sftp { .. } => "sftp",
    }
}

#[cfg(test)]
#[path = "status_tests.rs"]
mod tests;
