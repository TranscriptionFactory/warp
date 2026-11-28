//! The `shot` request: saves a PNG of a window's next rendered frame.
//!
//! The capture completes on the render path after the main-thread call that
//! requests it, so the wait and the PNG write run off the main thread.

use std::path::{Path, PathBuf};
use std::time::Duration;

use anyhow::{ensure, Context as _};
use futures::channel::oneshot;
use warpui::integration::capture_recorder::save_captured_frame_as_png;
use warpui::platform::CapturedFrame;
use warpui::{AppContext, ModelSpawner, WindowId};

use super::protocol::Reply;
use super::server::{resolve_window, ControlServer};

/// How long a requested frame may take to arrive.
const FRAME_TIMEOUT: Duration = Duration::from_secs(5);

/// A requested capture that has not arrived yet.
struct PendingShot {
    window_id: WindowId,
    frame: oneshot::Receiver<CapturedFrame>,
}

/// Answers [`super::protocol::Request::Shot`]: requests a capture on the main
/// thread, then waits for the frame and writes it to `path` here.
pub(super) async fn shot(
    path: PathBuf,
    window: Option<WindowId>,
    spawner: &ModelSpawner<ControlServer>,
) -> Reply {
    if !path.is_absolute() {
        return Reply::error(format!("{}: the path must be absolute", path.display()));
    }
    let pending = match spawner
        .spawn(move |_, app| request_capture(window, app))
        .await
    {
        Ok(Ok(pending)) => pending,
        Ok(Err(reply)) => return reply,
        Err(_) => return Reply::error("the app is shutting down"),
    };
    let window_id = pending.window_id;
    let timeout = async {
        async_io::Timer::after(FRAME_TIMEOUT).await;
        None
    };
    let frame = match futures_lite::future::or(async { Some(pending.frame.await) }, timeout).await
    {
        Some(Ok(frame)) => frame,
        Some(Err(_)) => {
            return Reply::error(format!("{window_id}: the window closed before a frame was rendered"))
        }
        None => {
            return Reply::error(format!(
                "{window_id}: no frame was rendered within {}s; the window may be hidden or minimized",
                FRAME_TIMEOUT.as_secs()
            ))
        }
    };
    match write_png(&frame, &path) {
        Ok(()) => Reply::ok(serde_json::json!({
            "path": path.to_string_lossy(),
            "width": frame.width,
            "height": frame.height,
        })),
        Err(err) => Reply::error(format!("{window_id}: {err:#}")),
    }
}

/// Asks the window to capture its next frame and schedules that frame.
fn request_capture(window: Option<WindowId>, app: &mut AppContext) -> Result<PendingShot, Reply> {
    let window_id = resolve_window(window, app)?;
    let Some(platform_window) = app.windows().platform_window(window_id) else {
        return Err(Reply::error(format!("window {window_id} has no platform window")));
    };
    let (tx, frame) = oneshot::channel();
    platform_window
        .as_ctx()
        .request_frame_capture(Box::new(move |frame| {
            let _ = tx.send(frame);
        }));
    platform_window.as_ctx().request_redraw();
    Ok(PendingShot { window_id, frame })
}

/// Writes `frame` to a temporary sibling of `path` and renames it into place,
/// so a reader never sees a partial PNG. The parent directory must exist.
fn write_png(frame: &CapturedFrame, path: &Path) -> anyhow::Result<()> {
    let parent = path
        .parent()
        .with_context(|| format!("{}: the path has no parent directory", path.display()))?;
    ensure!(
        parent.is_dir(),
        "{}: the directory {} does not exist",
        path.display(),
        parent.display()
    );
    let file_name = path
        .file_name()
        .with_context(|| format!("{}: the path has no file name", path.display()))?;
    let mut temp_name = std::ffi::OsString::from(".");
    temp_name.push(file_name);
    temp_name.push(format!(".{}.tmp", std::process::id()));
    let temp = parent.join(temp_name);

    let result = save_captured_frame_as_png(frame, &temp)
        .and_then(|()| std::fs::rename(&temp, path).map_err(Into::into));
    if let Err(err) = result {
        if let Err(remove_err) = std::fs::remove_file(&temp) {
            if remove_err.kind() != std::io::ErrorKind::NotFound {
                log::warn!(
                    "Control socket: could not remove {}: {remove_err}",
                    temp.display()
                );
            }
        }
        return Err(err.context(format!("could not write {}", path.display())));
    }
    Ok(())
}

#[cfg(test)]
#[path = "shot_tests.rs"]
mod tests;
