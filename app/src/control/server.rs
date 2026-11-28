//! The control socket listener. While the `control_socket_enabled` setting is
//! on, the GUI app serves one request per connection on [`socket_path`] and
//! answers it on the main thread.

use std::fs::Permissions;
use std::os::unix::fs::PermissionsExt as _;
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::time::Duration;

use anyhow::{anyhow, Context as _};
use async_io::Async;
use futures::io::{AsyncBufReadExt as _, AsyncReadExt as _, AsyncWriteExt as _, BufReader};
use settings::Setting as _;
use warpui::keymap::DescriptionContext;
use warpui::r#async::executor::BackgroundTask;
use warpui::{AppContext, Entity, ModelContext, ModelSpawner, SingletonEntity, WindowId};

use crate::settings::ControlSettings;

use super::protocol::{ActionInfo, Reply, Request};
use super::{shot, socket_path, status};

/// The longest request line accepted, excluding the newline.
const MAX_REQUEST_BYTES: usize = 64 * 1024;

/// How long one connection may take from accept to the written reply.
const CONNECTION_TIMEOUT: Duration = Duration::from_secs(10);

/// Owns the listener while the setting is on. Registered only for the GUI
/// launch mode.
pub struct ControlServer {
    listener: Option<Listener>,
}

/// A bound socket and its accept loop. Dropping it stops the loop and removes
/// the socket file.
struct Listener {
    path: PathBuf,
    accept_task: BackgroundTask,
}

impl Drop for Listener {
    fn drop(&mut self) {
        self.accept_task.abort();
        match std::fs::remove_file(&self.path) {
            Ok(()) => log::info!("Control socket: stopped listening on {}", self.path.display()),
            Err(err) => log::warn!(
                "Control socket: could not remove {}: {err}",
                self.path.display()
            ),
        }
    }
}

impl Entity for ControlServer {
    type Event = ();
}

impl SingletonEntity for ControlServer {}

impl ControlServer {
    pub fn new(ctx: &mut ModelContext<Self>) -> Self {
        ctx.subscribe_to_model(&ControlSettings::handle(ctx), |me, _event, ctx| {
            me.apply_setting(ctx);
        });
        let mut me = Self { listener: None };
        me.apply_setting(ctx);
        me
    }

    /// Stops listening and removes the socket file.
    pub fn stop(&mut self) {
        self.listener = None;
    }

    fn apply_setting(&mut self, ctx: &mut ModelContext<Self>) {
        let enabled = *ControlSettings::as_ref(ctx).control_socket_enabled.value();
        if enabled && self.listener.is_none() {
            self.listener = start(ctx);
        } else if !enabled {
            self.stop();
        }
    }
}

fn start(ctx: &mut ModelContext<ControlServer>) -> Option<Listener> {
    let Some(path) = socket_path() else {
        log::warn!("Control socket: no config directory, so not listening");
        return None;
    };
    let listener = match bind(&path) {
        Ok(Some(listener)) => listener,
        Ok(None) => {
            log::info!(
                "Control socket: another instance serves {}, so not listening",
                path.display()
            );
            return None;
        }
        Err(err) => {
            log::error!("Control socket: {err:#}");
            return None;
        }
    };
    log::info!("Control socket: listening on {}", path.display());

    let spawner = ctx.spawner();
    let executor = ctx.background_executor();
    let connection_executor = executor.clone();
    let accept_task = executor.spawn(async move {
        let listener = match Async::new(listener) {
            Ok(listener) => listener,
            Err(err) => {
                log::error!("Control socket: could not register the listener: {err}");
                return;
            }
        };
        loop {
            match listener.accept().await {
                Ok((stream, _)) => connection_executor
                    .spawn(serve_connection(stream, spawner.clone()))
                    .detach(),
                Err(err) => log::error!("Control socket: accept error: {err}"),
            }
        }
    });
    Some(Listener { path, accept_task })
}

/// Binds `path` with owner-only permissions. Returns `None` when another
/// process accepts connections on it; a socket file nobody serves is stale
/// and is replaced.
fn bind(path: &Path) -> anyhow::Result<Option<UnixListener>> {
    if path.exists() {
        if UnixStream::connect(path).is_ok() {
            return Ok(None);
        }
        std::fs::remove_file(path)
            .with_context(|| format!("could not remove stale socket {}", path.display()))?;
    }
    let listener = UnixListener::bind(path)
        .with_context(|| format!("could not bind {}", path.display()))?;
    std::fs::set_permissions(path, Permissions::from_mode(0o600))
        .with_context(|| format!("could not set permissions on {}", path.display()))?;
    listener
        .set_nonblocking(true)
        .with_context(|| format!("could not make {} non-blocking", path.display()))?;
    Ok(Some(listener))
}

async fn serve_connection(stream: Async<UnixStream>, spawner: ModelSpawner<ControlServer>) {
    let timeout = async {
        async_io::Timer::after(CONNECTION_TIMEOUT).await;
        Err(anyhow!("timed out after {}s", CONNECTION_TIMEOUT.as_secs()))
    };
    if let Err(err) = futures_lite::future::or(exchange(&stream, spawner), timeout).await {
        log::warn!("Control socket: dropped a connection: {err:#}");
    }
}

/// Reads one request line, answers it on the main thread and writes the reply
/// as one JSON line.
async fn exchange(
    stream: &Async<UnixStream>,
    spawner: ModelSpawner<ControlServer>,
) -> anyhow::Result<()> {
    let mut bytes = Vec::new();
    BufReader::new(stream.take(MAX_REQUEST_BYTES as u64 + 1))
        .read_until(b'\n', &mut bytes)
        .await
        .context("could not read the request")?;
    let reply = match parse_request(&bytes) {
        Ok(Request::Shot { path, window }) => shot::shot(path, window, &spawner).await,
        Ok(request) => spawner
            .spawn(move |_, ctx| handle_request(request, ctx))
            .await
            .unwrap_or_else(|_| Reply::error("the app is shutting down")),
        Err(reply) => reply,
    };
    let mut line = serde_json::to_vec(&reply).context("could not encode the reply")?;
    line.push(b'\n');
    let mut writer = stream;
    writer
        .write_all(&line)
        .await
        .context("could not write the reply")?;
    Ok(())
}

/// Parses one request line, with or without its trailing newline.
fn parse_request(bytes: &[u8]) -> Result<Request, Reply> {
    let line = bytes.strip_suffix(b"\n").unwrap_or(bytes);
    if line.len() > MAX_REQUEST_BYTES {
        return Err(Reply::error(format!(
            "bad request: longer than {MAX_REQUEST_BYTES} bytes"
        )));
    }
    serde_json::from_slice(line).map_err(|err| Reply::error(format!("bad request: {err}")))
}

fn handle_request(request: Request, app: &mut AppContext) -> Reply {
    match request {
        Request::Actions => Reply::ok(actions(app)),
        Request::Do { name, window } => do_action(&name, window, app),
        Request::Status => Reply::ok(status::status(app)),
        Request::Shot { .. } => Reply::error("shot is answered outside handle_request"),
    }
}

/// The editable bindings by name, with the description the command palette
/// shows. A name registered more than once is listed once.
fn actions(app: &AppContext) -> Vec<ActionInfo> {
    let mut actions: Vec<ActionInfo> = app
        .editable_bindings()
        .map(|binding| ActionInfo {
            name: binding.name.to_owned(),
            description: binding
                .description
                .resolve(app, DescriptionContext::Default)
                .into_owned(),
        })
        .collect();
    actions.sort_by(|a, b| a.name.cmp(&b.name));
    actions.dedup_by(|a, b| a.name == b.name);
    actions
}

/// The requested window, or the target window when the request names none.
pub(super) fn resolve_window(
    window: Option<WindowId>,
    app: &AppContext,
) -> Result<WindowId, Reply> {
    match window {
        Some(window_id) if app.window_ids().any(|id| id == window_id) => Ok(window_id),
        Some(window_id) => Err(Reply::error(format!("unknown window: {window_id}"))),
        None => status::target_window(app).ok_or_else(|| Reply::error("no window is open")),
    }
}

/// Dispatches the named binding's action to the focused view of the window,
/// as the command palette does.
fn do_action(name: &str, window: Option<WindowId>, app: &mut AppContext) -> Reply {
    let Some(action) = app
        .get_binding_by_name(name)
        .map(|binding| binding.action.clone())
    else {
        return Reply::error(format!("unknown action: {name}"));
    };
    // Actions run in a window's view, so a request that names no window while
    // none is open gets a new one, as the app menu does.
    let opened_window = window.is_none() && status::target_window(app).is_none();
    let window_id = if opened_window {
        // The new window is not yet active, so it is found by its id.
        let existing: Vec<WindowId> = app.window_ids().collect();
        app.dispatch_global_action("root_view:open_new", &());
        let Some(window_id) = app.window_ids().find(|id| !existing.contains(id)) else {
            return Reply::error("no window is open and a new one could not be opened");
        };
        window_id
    } else {
        match resolve_window(window, app) {
            Ok(window_id) => window_id,
            Err(reply) => return reply,
        }
    };
    // The focused view's responder chain takes the action first. A window that
    // has not been laid out yet has no such chain, so its workspace is tried
    // next.
    let focused_chain = app
        .focused_view_id(window_id)
        .zip(app.presenter(window_id))
        .map(|(view_id, presenter)| presenter.borrow().ancestors(view_id));
    let workspace_chain = crate::workspace::WorkspaceRegistry::as_ref(app)
        .get(window_id, app)
        .map(|workspace| vec![workspace.id()]);
    let dispatched = [focused_chain, workspace_chain]
        .into_iter()
        .flatten()
        .any(|chain| app.dispatch_typed_action(window_id, &chain, action.as_ref(), log::Level::Info));
    Reply::ok(serde_json::json!({ "dispatched": dispatched, "opened_window": opened_window }))
}

#[cfg(test)]
#[path = "server_tests.rs"]
mod tests;
