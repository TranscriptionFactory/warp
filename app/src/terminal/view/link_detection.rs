use std::ops::Deref;

use serde::{Serialize, Serializer};

use warpui::{platform::Cursor, ViewContext};

use crate::{
    send_telemetry_from_ctx,
    server::telemetry::{LinkOpenMethod, TelemetryEvent},
    terminal::{
        model::{
            grid::grid_handler::Link,
            index::Point,
            terminal_model::{WithinBlock, WithinModel},
            RespectObfuscatedSecrets,
        },
        TerminalModel,
    },
};

cfg_if::cfg_if! {
    if #[cfg(feature = "local_fs")] {
        use crate::{
            terminal::model::grid::grid_handler,
            terminal::ShellLaunchData,
            util::file::{FileLink, absolute_path_if_valid, ShellPathType},
            util::openable_file_type::FileTarget,
        };
        use std::path::PathBuf;
        use warp_util::path::CleanPathResult;
        use warp_util::path::LineAndColumnArg;
    }
}

use super::{FindLinkArg, TerminalEditor};

// "a/" and "b/" are prefixes specific to Git Diff
#[cfg(feature = "local_fs")]
const PREFIXES_TO_REMOVE: [&str; 2] = ["a/", "b/"];

/// "@" is a suffix that can be added to symlinks. It appears in Git Bash's default configuration
/// for `ls`.
#[cfg(feature = "local_fs")]
const SUFFIXES_TO_REMOVE: [&str; 1] = ["@"];

/// Highlighted link within a terminal model grid.
#[derive(Debug, Clone)]
pub enum GridHighlightedLink {
    Url(WithinModel<Link>),
    #[cfg(feature = "local_fs")]
    File(WithinModel<FileLink>),
    /// OSC 8 hyperlink span. Carries the URI directly because — unlike `Url`
    /// — it isn't recoverable from the cell text.
    Hyperlink {
        link: WithinModel<Link>,
        uri: String,
    },
}

impl GridHighlightedLink {
    pub fn contains(&self, position: &WithinModel<Point>) -> bool {
        match self {
            GridHighlightedLink::Url(url) => url.contains(position),
            #[cfg(feature = "local_fs")]
            GridHighlightedLink::File(file_link) => file_link.contains(position),
            GridHighlightedLink::Hyperlink { link, .. } => link.contains(position),
        }
    }

    pub fn tooltip_text(&self) -> String {
        match &self {
            #[cfg(feature = "local_fs")]
            GridHighlightedLink::File(file_link)
                if file_link
                    .get_inner()
                    .absolute_path()
                    .map(|path| path.is_dir())
                    .unwrap_or(false) =>
            {
                crate::t!("common-open-folder")
            }
            #[cfg(feature = "local_fs")]
            GridHighlightedLink::File(_) => crate::t!("common-open-file"),
            GridHighlightedLink::Url(_) => crate::t!("common-open-link"),
            GridHighlightedLink::Hyperlink { .. } => crate::t!("common-open-link"),
        }
    }
}

impl Serialize for GridHighlightedLink {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        match &self {
            GridHighlightedLink::Url(_) => {
                serializer.serialize_unit_variant("HighlightedLink", 0, "Url")
            }
            #[cfg(feature = "local_fs")]
            GridHighlightedLink::File(_) => {
                serializer.serialize_unit_variant("HighlightedLink", 1, "File")
            }
            GridHighlightedLink::Hyperlink { .. } => {
                serializer.serialize_unit_variant("HighlightedLink", 2, "Hyperlink")
            }
        }
    }
}

impl TryFrom<GridHighlightedLink> for Link {
    type Error = anyhow::Error;

    fn try_from(value: GridHighlightedLink) -> Result<Self, Self::Error> {
        match value {
            GridHighlightedLink::Url(WithinModel::AltScreen(url)) => Ok(url),
            #[cfg(feature = "local_fs")]
            GridHighlightedLink::File(WithinModel::AltScreen(file_link)) => Ok(file_link.link),
            GridHighlightedLink::Hyperlink {
                link: WithinModel::AltScreen(link),
                ..
            } => Ok(link),
            _ => Err(anyhow::anyhow!(
                "HighlightedLink is not within the alt screen"
            )),
        }
    }
}

impl TryFrom<GridHighlightedLink> for WithinBlock<Link> {
    type Error = anyhow::Error;

    fn try_from(value: GridHighlightedLink) -> Result<Self, Self::Error> {
        match value {
            GridHighlightedLink::Url(WithinModel::BlockList(url)) => Ok(url),
            #[cfg(feature = "local_fs")]
            GridHighlightedLink::File(WithinModel::BlockList(file_link)) => {
                Ok(file_link.map(|file_link| file_link.link))
            }
            GridHighlightedLink::Hyperlink {
                link: WithinModel::BlockList(link),
                ..
            } => Ok(link),
            _ => Err(anyhow::anyhow!(
                "HighlightedLink is not within the block list"
            )),
        }
    }
}

/// The highlighted_link state is synced with both the BlockList and AltScreen so that they can
/// use the highlighted_link to override the normal smart-selection behavior. The
/// highlighted_link can, for example, verify that a file path actually exists on disk, and
/// include file paths with spaces. Smart-select can do neither of those things.
/// Since this value must be kept in sync, we need to prevent any mutation of the value outside
/// of this wrapper.
#[derive(Debug, Default)]
pub struct HighlightedLinkOption {
    inner: Option<GridHighlightedLink>,
    /// True if the underlying content has changed such that the link may no longer be valid.
    invalidated: bool,
}

#[derive(Clone, Debug)]
pub enum RichContentLink {
    Url(String),
    #[cfg(feature = "local_fs")]
    FilePath {
        absolute_path: PathBuf,
        line_and_column_num: Option<LineAndColumnArg>,
        target_override: Option<FileTarget>,
    },
}

impl RichContentLink {
    pub fn tooltip_text(&self) -> String {
        match &self {
            #[cfg(feature = "local_fs")]
            RichContentLink::FilePath { absolute_path, .. } if absolute_path.is_dir() => {
                crate::t!("common-open-folder")
            }
            #[cfg(feature = "local_fs")]
            RichContentLink::FilePath { .. } => crate::t!("common-open-file"),
            RichContentLink::Url(_) => crate::t!("common-open-link"),
        }
    }
}

/// Where the session that owns a terminal file-path link runs. This decides how the link is
/// validated and where it opens.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum LinkSessionLocation {
    /// Validate and open paths on the local filesystem.
    Local,
    /// Remote-server session with a connected daemon: validate and open paths on the host.
    Remote(warp_core::HostId),
    /// Remote session without a connected daemon, but with a known SSH host. Its paths cannot
    /// be validated ahead of time, so path-shaped text is linked and fetched over `scp` when
    /// opened.
    RemoteOverScp,
    /// Output of a running plain `ssh` command in a local session, with a known SSH host.
    /// The remote working directory is unknown, so only absolute paths are linked; they are
    /// fetched over `scp` when opened.
    RemoteOverScpNoCwd,
    /// Remote session with neither a connected daemon nor a known SSH host.
    /// Its paths cannot be validated, so no file-path link is shown. Checking them against the
    /// local filesystem would highlight paths that do not exist on the host, or open the local
    /// file with the same path.
    RemoteUnavailable,
}

impl LinkSessionLocation {
    /// `session_is_local` is `None` when the session is unknown; that keeps the local behavior.
    fn new(
        session_is_local: Option<bool>,
        remote_host_id: Option<warp_core::HostId>,
        has_ssh_host: bool,
    ) -> Self {
        match (remote_host_id, session_is_local) {
            (Some(host_id), _) => Self::Remote(host_id),
            (None, Some(false)) if has_ssh_host => Self::RemoteOverScp,
            (None, Some(false)) => Self::RemoteUnavailable,
            (None, Some(true) | None) => Self::Local,
        }
    }

    /// The location of output printed by a plain `ssh` command that a local session ran.
    /// That output never belongs to the local filesystem. Its host is reachable only while
    /// the command still runs and names a host.
    fn for_plain_ssh(has_ssh_host: bool, is_running: bool) -> Self {
        if has_ssh_host && is_running {
            Self::RemoteOverScpNoCwd
        } else {
            Self::RemoteUnavailable
        }
    }
}

/// The path that a `file://` URI names on its host. `Url::to_file_path` rejects a URI that
/// carries a hostname, which terminal programs add to say which machine holds the file.
#[cfg(all(
    feature = "local_tty",
    feature = "local_fs",
    not(target_family = "wasm")
))]
fn file_url_path(uri: &str) -> Option<PathBuf> {
    let url = url::Url::parse(uri).ok()?;
    if url.scheme() != "file" {
        return None;
    }
    let path = urlencoding::decode(url.path()).ok()?;
    Some(PathBuf::from(path.into_owned()))
}

#[derive(Clone, Debug)]
pub struct RichContentLinkTooltipInfo {
    pub link: RichContentLink,
    pub position_id: String,
}

impl HighlightedLinkOption {
    /// Assigns the inner value and syncs it with the BlockList and AltScreen
    pub fn set(&mut self, link: GridHighlightedLink, model: &mut TerminalModel) {
        match &link {
            GridHighlightedLink::Url(within_model) => match within_model {
                WithinModel::BlockList(within_block) => {
                    let point_range = WithinBlock::new(
                        within_block.inner.range.clone(),
                        within_block.block_index,
                        within_block.grid,
                    );
                    model
                        .block_list_mut()
                        .set_smart_select_override(point_range);
                }
                WithinModel::AltScreen(link) => {
                    model
                        .alt_screen_mut()
                        .set_smart_select_override(link.range.clone());
                }
            },
            #[cfg(feature = "local_fs")]
            GridHighlightedLink::File(within_model) => match within_model {
                WithinModel::BlockList(within_block) => {
                    let point_range = WithinBlock::new(
                        within_block.inner.link.range.clone(),
                        within_block.block_index,
                        within_block.grid,
                    );
                    model
                        .block_list_mut()
                        .set_smart_select_override(point_range);
                }
                WithinModel::AltScreen(file_link) => {
                    model
                        .alt_screen_mut()
                        .set_smart_select_override(file_link.link.range.clone());
                }
            },
            GridHighlightedLink::Hyperlink {
                link: within_model, ..
            } => match within_model {
                WithinModel::BlockList(within_block) => {
                    let point_range = WithinBlock::new(
                        within_block.inner.range.clone(),
                        within_block.block_index,
                        within_block.grid,
                    );
                    model
                        .block_list_mut()
                        .set_smart_select_override(point_range);
                }
                WithinModel::AltScreen(link) => {
                    model
                        .alt_screen_mut()
                        .set_smart_select_override(link.range.clone());
                }
            },
        }
        self.inner = Some(link);
    }

    /// Wrapper method for Option::take that also keeps the derived state in the BlockList and
    /// AltScreen in sync
    pub fn take(&mut self, model: &mut TerminalModel) -> Option<GridHighlightedLink> {
        model.block_list_mut().clear_smart_select_override();
        model.alt_screen_mut().clear_smart_select_override();
        self.invalidated = false;
        self.inner.take()
    }

    pub fn invalidate(&mut self) {
        self.invalidated = true;
    }

    pub fn is_invalidated(&self) -> bool {
        self.invalidated
    }

    pub fn clone_inner(&self) -> Option<GridHighlightedLink> {
        self.inner.clone()
    }
}

impl Deref for HighlightedLinkOption {
    type Target = Option<GridHighlightedLink>;

    fn deref(&self) -> &Self::Target {
        &self.inner
    }
}

impl super::TerminalView {
    pub(super) fn maybe_link_hover(
        &mut self,
        position: &Option<WithinModel<Point>>,
        from_editor: TerminalEditor,
        ctx: &mut ViewContext<Self>,
    ) {
        // Do not highlight the url while selecting text or blocks, or if the window is not active.
        if self.terminal_is_selecting(&self.model.lock(), ctx)
            || self.is_navigated_away_from_window(ctx)
        {
            if self.highlighted_link.take(&mut self.model.lock()).is_some() {
                ctx.reset_cursor();
                ctx.notify();
            }
            return;
        }

        // If the mouse isn't in the terminal view, we're not hovering any link.
        let Some(position) = position else {
            if self.highlighted_link.take(&mut self.model.lock()).is_some() {
                ctx.reset_cursor();
                // Clear last_hover_fragment_boundary when mouse is out of block bounds.
                self.last_hover_fragment_boundary = None;
                ctx.notify();
            }
            return;
        };

        // If the mouse is still on top of the previous highlighted link and that link is
        // still valid, we can keep highlighting it.
        if let Some(link) = self.highlighted_link.as_ref() {
            if link.contains(position) && !self.highlighted_link.is_invalidated() {
                // If already hovering on a highlighted link, return.
                return;
            }
        }

        // Updating the cursor shape repeatedly can cause flashing, so we only set it once, and only
        // when necessary.
        let mut new_cursor_shape = None;

        // If a link is highlighted and it's invalidated or we're not hovering it, remove that
        // hover and look for a new one.
        if self.highlighted_link.is_some() {
            // Remove the current highlighted link because we are no longer
            // hovering over it.
            self.highlighted_link.take(&mut self.model.lock());
            new_cursor_shape = Some(Cursor::Arrow);
        }

        let (hyperlink_at_point, url_at_point, new_fragment_boundary) = {
            let model = self.model.lock();
            // OSC 8 wins over auto-detected URLs on the same cell, so check for
            // a hyperlink first and only run the urlocator scan when no OSC 8
            // span covers `position`.
            let hyperlink_at_point = model.hyperlink_at_point(position);
            let url_at_point = if hyperlink_at_point.is_none() {
                model.url_at_point(position)
            } else {
                None
            };
            (
                hyperlink_at_point,
                url_at_point,
                model.fragment_boundary_at_point(position),
            )
        };

        match (
            hyperlink_at_point,
            url_at_point,
            &self.last_hover_fragment_boundary,
        ) {
            (Some((link, uri)), _, _) => {
                self.highlighted_link.set(
                    GridHighlightedLink::Hyperlink { link, uri },
                    &mut self.model.lock(),
                );
                new_cursor_shape = Some(Cursor::PointingHand);
            }
            (None, Some(url), _) => {
                self.highlighted_link
                    .set(GridHighlightedLink::Url(url), &mut self.model.lock());
                new_cursor_shape = Some(Cursor::PointingHand);
            }
            // Only scan for links if the mouse hovered on a new word.
            (_, _, Some(last_hover_fragment_boundary))
                if !last_hover_fragment_boundary.contains(position) =>
            {
                // Use try_send to return an error directly when the channel is full
                // instead of blocking main thread.
                let _ = self.find_link_tx.try_send(FindLinkArg {
                    position: *position,
                    from_editor,
                });
            }
            // If there's no last hover fragment boundary, we scan for links.
            (_, _, None) => {
                let _ = self.find_link_tx.try_send(FindLinkArg {
                    position: *position,
                    from_editor,
                });
            }
            _ => (),
        };

        if let Some(new_cursor_shape) = new_cursor_shape {
            ctx.set_cursor_shape(new_cursor_shape);
            ctx.notify();
        }

        self.last_hover_fragment_boundary = Some(new_fragment_boundary);
    }

    #[cfg_attr(not(feature = "local_fs"), allow(unused_variables))]
    pub(super) fn handle_find_link(
        &mut self,
        find_link_arg: FindLinkArg,
        ctx: &mut ViewContext<Self>,
    ) {
        let FindLinkArg {
            position,
            from_editor,
        } = find_link_arg;

        // Already highlighted the hovered link, returning.
        if self
            .highlighted_link
            .as_ref()
            .is_some_and(|url| url.contains(&position))
        {
            #[cfg_attr(not(feature = "local_fs"), allow(clippy::needless_return))]
            return;
        }

        #[cfg(feature = "local_fs")]
        self.scan_for_file_path(position, from_editor, ctx);
    }

    pub(super) fn open_highlighted_link(
        &mut self,
        link: &GridHighlightedLink,
        ctx: &mut ViewContext<Self>,
    ) {
        self.dismiss_tooltips(ctx);
        ctx.focus(&self.input);
        ctx.notify();

        send_telemetry_from_ctx!(
            TelemetryEvent::OpenLink {
                link: link.clone(),
                open_with: LinkOpenMethod::ToolTip
            },
            ctx
        );
        match link {
            #[cfg(feature = "local_fs")]
            GridHighlightedLink::File(link) => {
                self.open_grid_file_link(link, ctx);
            }
            GridHighlightedLink::Url(url) => {
                let uri = self
                    .model
                    .lock()
                    .link_at_range(url, RespectObfuscatedSecrets::No);
                ctx.open_url(&uri);
            }
            GridHighlightedLink::Hyperlink { link, uri } => {
                self.open_grid_hyperlink(link, uri, ctx);
            }
        };
    }

    pub(super) fn open_rich_content_link(
        &mut self,
        link: &RichContentLink,
        ctx: &mut ViewContext<Self>,
    ) {
        self.dismiss_tooltips(ctx);
        ctx.focus(&self.input);
        ctx.notify();

        match link {
            #[cfg(feature = "local_fs")]
            RichContentLink::FilePath {
                absolute_path,
                line_and_column_num,
                target_override,
            } => {
                if let Some(target_override) = target_override {
                    self.open_file_path_with_target(
                        absolute_path.clone(),
                        target_override.clone(),
                        *line_and_column_num,
                        self.active_block_session_id(),
                        ctx,
                    );
                } else {
                    self.open_file_path(
                        absolute_path.clone(),
                        *line_and_column_num,
                        self.active_block_session_id(),
                        ctx,
                    );
                }
            }
            RichContentLink::Url(url) => {
                ctx.open_url(url);
            }
        };
    }
}

// A collection of link detection functions that are only valid on platforms
// where we can spawn a local tty.
#[cfg(feature = "local_fs")]
impl super::TerminalView {
    /// OpenWarp:判断给定会话是否是 remote-server(SSH)会话。
    ///
    /// 当 `local_tty` 未启用 / 在 wasm 上 / `SshRemoteServer` feature flag 关闭时,
    /// 一律返回 `false`,即保持本地行为完全不变。
    pub(super) fn session_is_remote(
        &self,
        session_id: Option<crate::terminal::model::session::SessionId>,
        ctx: &warpui::AppContext,
    ) -> bool {
        self.session_remote_host_id(session_id, ctx).is_some()
    }

    /// Returns the `HostId` of the given session if it is a remote-server session with a
    /// connected daemon.
    pub(super) fn session_remote_host_id(
        &self,
        session_id: Option<crate::terminal::model::session::SessionId>,
        ctx: &warpui::AppContext,
    ) -> Option<warp_core::HostId> {
        #[cfg(all(feature = "local_tty", not(target_family = "wasm")))]
        {
            use warpui::SingletonEntity as _;

            use crate::features::FeatureFlag;
            use crate::remote_server::manager::RemoteServerManager;

            if FeatureFlag::SshRemoteServer.is_enabled() {
                if let Some(session_id) = session_id {
                    return RemoteServerManager::handle(ctx)
                        .as_ref(ctx)
                        .host_id_for_session(session_id)
                        .cloned();
                }
            }
        }

        let _ = (session_id, ctx);
        None
    }

    /// The session that owns the block (or alt screen) the link location is in.
    pub(super) fn link_session_id<T>(
        &self,
        location: &WithinModel<T>,
    ) -> Option<crate::terminal::model::session::SessionId> {
        match location {
            WithinModel::AltScreen(_) => self.active_block_session_id(),
            WithinModel::BlockList(inner) => self
                .model
                .lock()
                .block_list()
                .block_at(inner.block_index)
                .and_then(|block| block.session_id()),
        }
    }

    pub(super) fn link_session_location(
        &self,
        session_id: Option<crate::terminal::model::session::SessionId>,
        ctx: &warpui::AppContext,
    ) -> LinkSessionLocation {
        let session_is_local = session_id
            .and_then(|session_id| self.sessions.as_ref(ctx).get(session_id))
            .map(|session| session.is_local());
        LinkSessionLocation::new(
            session_is_local,
            self.session_remote_host_id(session_id, ctx),
            self.session_ssh_target(session_id, ctx).is_some(),
        )
    }

    /// Where the files named at the given link location live. A session that looks local
    /// still shows remote output while it runs a plain `ssh` command.
    pub(super) fn link_location<T>(
        &self,
        location: &WithinModel<T>,
        ctx: &warpui::AppContext,
    ) -> LinkSessionLocation {
        let session_location = self.link_session_location(self.link_session_id(location), ctx);
        if session_location != LinkSessionLocation::Local {
            return session_location;
        }
        match self.plain_ssh_at(location) {
            Some((ssh, is_running)) => {
                LinkSessionLocation::for_plain_ssh(ssh.host.is_some(), is_running)
            }
            None => LinkSessionLocation::Local,
        }
    }

    /// The interactive `ssh` command whose block (or alt screen) holds the link location,
    /// and whether that command is still running.
    fn plain_ssh_at<T>(
        &self,
        location: &WithinModel<T>,
    ) -> Option<(crate::terminal::ssh::util::InteractiveSshCommand, bool)> {
        let model = self.model.lock();
        let block = match location {
            WithinModel::AltScreen(_) => model.block_list().active_block(),
            WithinModel::BlockList(inner) => model.block_list().block_at(inner.block_index)?,
        };
        let ssh =
            crate::terminal::ssh::util::parse_interactive_ssh_command(&block.command_to_string())?;
        Some((ssh, block.is_active_and_long_running()))
    }

    /// The host and port to fetch a clicked file from over `scp`, when the link location is
    /// output of a running plain `ssh` command in a local session.
    pub(super) fn plain_ssh_scp_target<T>(
        &self,
        location: &WithinModel<T>,
        ctx: &warpui::AppContext,
    ) -> Option<(String, Option<String>)> {
        if self.link_location(location, ctx) != LinkSessionLocation::RemoteOverScpNoCwd {
            return None;
        }
        let (ssh, _) = self.plain_ssh_at(location)?;
        Some((ssh.host?, ssh.port))
    }

    /// The host and port of the SSH connection that the given session runs in, when known.
    pub(super) fn session_ssh_target(
        &self,
        session_id: Option<crate::terminal::model::session::SessionId>,
        ctx: &warpui::AppContext,
    ) -> Option<(String, Option<String>)> {
        let session = self.sessions.as_ref(ctx).get(session_id?)?;
        let ssh = session
            .as_ref()
            .subshell_info()
            .as_ref()?
            .ssh_connection_info
            .as_ref()?;
        Some((ssh.host.clone()?, ssh.port.clone()))
    }

    /// Opens a `file://` hyperlink whose location is remote. The URI names a file on that
    /// host, which the local URL opener cannot reach, so it opens the way a file-path link
    /// in that location does. Returns `false`, doing nothing, for any other URI and for a
    /// local location.
    #[cfg(all(
        feature = "local_tty",
        feature = "local_fs",
        not(target_family = "wasm")
    ))]
    pub(super) fn open_remote_file_hyperlink(
        &mut self,
        link: &WithinModel<Link>,
        uri: &str,
        ctx: &mut ViewContext<Self>,
    ) -> bool {
        let Some(path) = file_url_path(uri) else {
            return false;
        };
        let session_id = self.link_session_id(link);
        match (self.link_location(link, ctx), session_id) {
            (LinkSessionLocation::Local, _) => return false,
            // The path is not validated: the host says whether it is a file or a directory.
            (LinkSessionLocation::Remote(_), Some(remote_session_id)) => {
                let resolved_path = path.clone();
                let open_resolved = move |me: &mut Self, ctx: &mut ViewContext<Self>| {
                    let exists = me
                        .remote_resolved_paths
                        .get(&(remote_session_id, resolved_path.clone()))
                        .is_some_and(|entry| entry.is_dir.is_some());
                    if exists {
                        me.open_file_path(resolved_path, None, session_id, ctx);
                    } else {
                        me.show_error_toast(
                            format!(
                                "Could not open {}: not found on the remote host",
                                resolved_path.display()
                            ),
                            ctx,
                        );
                    }
                };
                if !self.resolve_remote_paths(
                    remote_session_id,
                    vec![path.clone()],
                    ctx,
                    open_resolved,
                ) {
                    self.show_error_toast(
                        format!(
                            "Could not open {}: the remote server is not connected",
                            path.display()
                        ),
                        ctx,
                    );
                }
            }
            (LinkSessionLocation::RemoteOverScpNoCwd, _) => {
                if let Some((host, port)) = self.plain_ssh_scp_target(link, ctx) {
                    self.fetch_and_open_over_scp(host, port, &path, None, ctx);
                }
            }
            (LinkSessionLocation::RemoteOverScp, _) => {
                self.open_file_path(path, None, session_id, ctx);
            }
            (LinkSessionLocation::RemoteUnavailable, _)
            | (LinkSessionLocation::Remote(_), None) => {
                self.show_error_toast(
                    format!(
                        "Could not open {}: the remote host of this session is not reachable",
                        path.display()
                    ),
                    ctx,
                );
            }
        }
        true
    }

    /// OpenWarp:取得远端会话某个 cwd 的目录列表。
    ///
    /// 命中缓存则直接返回 `Some(..)`;未命中则异步发起 daemon
    /// `ListDirectory` RPC 拉取该目录列表,本轮返回 `None`(不高亮),
    /// 拉取完成后写入缓存并 `ctx.notify()` 触发 re-render 把链接点亮。
    ///
    /// 缓存保持有界:拉取新 cwd 时清掉所有旧条目,只保留当前 cwd。
    #[cfg(all(
        feature = "local_tty",
        feature = "local_fs",
        not(target_family = "wasm")
    ))]
    fn remote_cwd_listing(
        &mut self,
        session_id: crate::terminal::model::session::SessionId,
        cwd: &str,
        ctx: &mut ViewContext<Self>,
    ) -> Option<std::sync::Arc<crate::util::file::RemoteDirListing>> {
        use std::path::PathBuf;
        use std::sync::Arc;

        use warpui::SingletonEntity as _;

        use crate::remote_server::manager::RemoteServerManager;
        use crate::util::file::RemoteDirListing;

        let cwd_path = PathBuf::from(cwd);
        // 缓存按 (会话, cwd) 复合键索引,避免不同 host 的相同路径互相串扰。
        let cache_key = (session_id, cwd_path.clone());

        // 命中缓存(已就绪或拉取中)直接返回。
        if let Some(entry) = self.remote_dir_listing_cache.get(&cache_key) {
            return entry.clone();
        }

        // 取该会话的 daemon 客户端。
        let client = RemoteServerManager::handle(ctx)
            .as_ref(ctx)
            .client_for_session(session_id)
            .cloned()?;

        // 拉取新 cwd:超出容量上限时按插入顺序 FIFO 淘汰最旧条目,
        // 然后插入 `None` 占位(标记拉取中)。`MAX_ENTRIES` 选 8 足够覆盖
        // 用户在终端里常切的几个工作目录,避免每次切回都要 RPC。
        const MAX_ENTRIES: usize = 8;
        while self.remote_dir_listing_cache.len() >= MAX_ENTRIES {
            // shift_remove_index 保持插入顺序;FIFO 头部是最旧的。
            self.remote_dir_listing_cache.shift_remove_index(0);
        }
        self.remote_dir_listing_cache
            .insert(cache_key.clone(), None);

        let cwd_for_request = cwd.to_string();
        let cwd_for_store = cwd_path.clone();
        let key_for_store = cache_key.clone();
        ctx.spawn(
            async move { client.list_directory(cwd_for_request).await },
            move |me, result, ctx| {
                use crate::remote_server::proto::list_directory_response;

                // 拉取期间用户可能已经切换 cwd / 清空缓存,只有占位还在才写入。
                if !me.remote_dir_listing_cache.contains_key(&key_for_store) {
                    return;
                }
                match result {
                    Ok(resp) => match resp.result {
                        Some(list_directory_response::Result::Success(success)) => {
                            let entries = success
                                .entries
                                .into_iter()
                                .map(|e| (e.name, e.is_dir))
                                .collect();
                            let listing =
                                Arc::new(RemoteDirListing::new(cwd_for_store.clone(), entries));
                            me.remote_dir_listing_cache
                                .insert(key_for_store.clone(), Some(listing));
                            // 列表到达,触发 re-render 让链接重新扫描并点亮。
                            ctx.notify();
                        }
                        Some(list_directory_response::Result::Error(err)) => {
                            log::warn!(
                                "远端 ListDirectory 失败 {cwd_for_store:?}: {}",
                                err.message
                            );
                            // 拉取失败:移除占位,下次悬停时会重试。
                            me.remote_dir_listing_cache.shift_remove(&key_for_store);
                        }
                        None => {
                            me.remote_dir_listing_cache.shift_remove(&key_for_store);
                        }
                    },
                    Err(err) => {
                        log::warn!("远端 ListDirectory RPC 出错 {cwd_for_store:?}: {err}");
                        me.remote_dir_listing_cache.shift_remove(&key_for_store);
                    }
                }
            },
        );

        None
    }

    /// OpenWarp:组装远端会话的链接校验快照(cwd 列表 + `ResolvePath` 结果)。
    #[cfg(all(
        feature = "local_tty",
        feature = "local_fs",
        not(target_family = "wasm")
    ))]
    fn remote_link_validation(
        &mut self,
        session_id: crate::terminal::model::session::SessionId,
        cwd: &str,
        ctx: &mut ViewContext<Self>,
    ) -> crate::util::file::RemoteLinkValidation {
        let resolved = self
            .remote_resolved_paths
            .iter()
            .filter(|((sid, _), entry)| *sid == session_id && entry.is_fresh())
            .map(|((_, path), entry)| (path.clone(), entry.is_dir))
            .collect();
        crate::util::file::RemoteLinkValidation {
            cwd_listing: self.remote_cwd_listing(session_id, cwd, ctx),
            resolved: std::sync::Arc::new(resolved),
            unresolved: Default::default(),
        }
    }

    /// OpenWarp:对链接扫描中两个缓存都答不上来的候选路径发起 daemon `ResolvePath`。
    ///
    /// 结果写入 `remote_resolved_paths`。如果鼠标仍停在同一个词上,重新扫描,
    /// 把刚确认存在的路径点亮。每个候选只查一次(不存在的结果过期后再查),
    /// 所以重新扫描最终会停止。
    #[cfg(all(
        feature = "local_tty",
        feature = "local_fs",
        not(target_family = "wasm")
    ))]
    fn resolve_remote_link_candidates(
        &mut self,
        session_id: crate::terminal::model::session::SessionId,
        candidates: Vec<PathBuf>,
        find_link_arg: FindLinkArg,
        ctx: &mut ViewContext<Self>,
    ) {
        use super::RemoteResolvedPath;

        // 一次悬停最多查这么多个路径,控制 RPC 数量。
        const MAX_RESOLVES_PER_SCAN: usize = 8;

        let mut to_resolve: Vec<PathBuf> = Vec::new();
        for path in candidates {
            if to_resolve.len() >= MAX_RESOLVES_PER_SCAN {
                break;
            }
            let known = self
                .remote_resolved_paths
                .get(&(session_id, path.clone()))
                .is_some_and(RemoteResolvedPath::is_fresh);
            if !known && !to_resolve.contains(&path) {
                to_resolve.push(path);
            }
        }
        self.resolve_remote_paths(session_id, to_resolve, ctx, move |me, ctx| {
            let still_hovering = me
                .last_hover_fragment_boundary
                .as_ref()
                .is_some_and(|boundary| boundary.contains(&find_link_arg.position));
            if still_hovering {
                me.scan_for_file_path(find_link_arg.position, find_link_arg.from_editor, ctx);
            }
        });
    }

    /// OpenWarp:对 `to_resolve` 中的远端绝对路径发起 daemon `ResolvePath`,结果写入
    /// `remote_resolved_paths`,全部到达后调用 `on_resolved`。
    ///
    /// 返回 `false` 表示没有发起查询(列表为空或会话没有 daemon 客户端),
    /// 此时 `on_resolved` 不会被调用。
    #[cfg(all(
        feature = "local_tty",
        feature = "local_fs",
        not(target_family = "wasm")
    ))]
    pub(super) fn resolve_remote_paths(
        &mut self,
        session_id: crate::terminal::model::session::SessionId,
        to_resolve: Vec<PathBuf>,
        ctx: &mut ViewContext<Self>,
        on_resolved: impl FnOnce(&mut Self, &mut ViewContext<Self>) + 'static,
    ) -> bool {
        use warpui::SingletonEntity as _;

        use super::RemoteResolvedPath;
        use crate::remote_server::manager::RemoteServerManager;

        // 缓存上限,超出后按插入顺序 FIFO 淘汰。
        const MAX_ENTRIES: usize = 512;

        if to_resolve.is_empty() {
            return false;
        }
        let Some(client) = RemoteServerManager::handle(ctx)
            .as_ref(ctx)
            .client_for_session(session_id)
            .cloned()
        else {
            return false;
        };

        while self.remote_resolved_paths.len() + to_resolve.len() > MAX_ENTRIES {
            self.remote_resolved_paths.shift_remove_index(0);
        }
        // 先写入"不存在"占位,避免查询期间重复发起同一个 RPC。
        for path in &to_resolve {
            self.remote_resolved_paths
                .insert((session_id, path.clone()), RemoteResolvedPath::new(None));
        }

        ctx.spawn(
            async move {
                futures::future::join_all(to_resolve.into_iter().map(|path| {
                    let client = client.clone();
                    async move {
                        let result = client
                            .resolve_path(path.to_string_lossy().into_owned())
                            .await;
                        (path, result)
                    }
                }))
                .await
            },
            move |me, results, ctx| {
                use crate::remote_server::proto::{resolve_path_response, FileSystemEntryKind};

                for (path, result) in results {
                    let is_dir = match result.map(|resp| resp.result) {
                        Ok(Some(resolve_path_response::Result::Success(success))) => {
                            Some(success.kind == FileSystemEntryKind::Directory as i32)
                        }
                        _ => None,
                    };
                    me.remote_resolved_paths
                        .insert((session_id, path), RemoteResolvedPath::new(is_dir));
                }
                on_resolved(me, ctx);
            },
        );
        true
    }

    /// Scans the terminal model at the given position to see if it is
    /// contained within a path that should be linkified.
    fn scan_for_file_path(
        &mut self,
        position: WithinModel<Point>,
        from_editor: TerminalEditor,
        ctx: &mut ViewContext<Self>,
    ) {
        use crate::util::file::LinkValidationContext;

        // OpenWarp:判断被悬停 block 所属会话是否是 remote-server 会话。
        // 远端会话的文件不在本地磁盘上,需要用 `LinkValidationContext::Remote`
        // 携带 daemon 拉取来的真实目录列表做精确校验。
        let block_session_id = self.link_session_id(&position);
        let location = self.link_location(&position, ctx);

        // For AltScreen we scan for relative path with the current working directory.
        // For BlockList we scan for relative path with the pwd of the hovered block.
        //
        // OpenWarp:远端会话的 block `pwd()` 是 shell-integration 上报的远端 cwd,
        // 拼接后即得到正确的远端绝对路径,因此远端 block 也参与扫描(不再跳过)。
        // A remote session with no daemon and no known SSH host has no way to reach
        // its files, so it gets no file-path links.
        let pwd_to_scan_for = match (&location, position) {
            (LinkSessionLocation::RemoteUnavailable, _) => None,
            // Only absolute paths are linked, so the working directory is never used.
            (LinkSessionLocation::RemoteOverScpNoCwd, _) => Some(String::new()),
            // 远端会话:`pwd()` 返回的是 shell-integration 上报的远端活动 cwd。
            (
                LinkSessionLocation::Remote(_) | LinkSessionLocation::RemoteOverScp,
                WithinModel::AltScreen(_),
            ) => self.pwd(),
            (LinkSessionLocation::Local, WithinModel::AltScreen(_)) => self.pwd_if_local(ctx),
            (
                LinkSessionLocation::Local
                | LinkSessionLocation::Remote(_)
                | LinkSessionLocation::RemoteOverScp,
                WithinModel::BlockList(inner),
            ) => self
                .model
                .lock()
                .block_list()
                .block_at(inner.block_index)
                .and_then(|block| block.pwd().map(String::from)),
        };

        // OpenWarp:远端会话用缓存的远端文件信息精确校验;本地会话保持 `Local`。
        let validation_ctx = match (&location, &pwd_to_scan_for, block_session_id) {
            #[cfg(all(feature = "local_tty", not(target_family = "wasm")))]
            (LinkSessionLocation::Remote(_), Some(cwd), Some(session_id)) => {
                LinkValidationContext::Remote(self.remote_link_validation(session_id, cwd, ctx))
            }
            (LinkSessionLocation::RemoteOverScp, _, _) => LinkValidationContext::Unverified,
            (LinkSessionLocation::RemoteOverScpNoCwd, _, _) => {
                LinkValidationContext::UnverifiedAbsolute
            }
            _ => LinkValidationContext::Local,
        };
        // 扫描结束后取出两个缓存都答不上来的候选路径,交给 daemon 查询。
        let unresolved = match &validation_ctx {
            LinkValidationContext::Remote(remote) => Some(remote.unresolved.clone()),
            LinkValidationContext::Local
            | LinkValidationContext::Unverified
            | LinkValidationContext::UnverifiedAbsolute => None,
        };

        match pwd_to_scan_for {
            // Check if we are hovering on any file path. Don't scan for file path
            // if user is hovering from an editor like vim or nano.
            Some(path) if matches!(from_editor, TerminalEditor::No) => {
                let possible_paths = self.model.lock().possible_file_paths_at_point(position);
                let max_columns = self.size_info.columns;
                // 用被悬停 block 自己的 launch data,避免跨会话/host/WSL 时
                // 用错 shell 规则解析路径。
                let shell_launch_data = block_session_id
                    .and_then(|session_id| self.sessions.as_ref(ctx).get(session_id))
                    .and_then(|session| session.launch_data().cloned());

                // Using the thread builder instead of ctx.spawn here so that the previous
                // scanning job will be dropped once there is a new scanning job created.
                let (tx, rx) = futures::channel::oneshot::channel();
                self.file_link_scanning_join_handle = std::thread::Builder::new()
                    .name("Compute file paths".into())
                    .spawn(move || {
                        let paths = Self::compute_valid_paths(
                            &path,
                            possible_paths,
                            max_columns,
                            shell_launch_data,
                            validation_ctx,
                        );
                        let _ = tx.send(paths);
                    })
                    .map_err(|e| {
                        log::error!("Unable to spawn thread {e:?}");
                    })
                    .ok();

                let _ = ctx.spawn(
                    async move { rx.await.ok().flatten() },
                    move |me, link_result, ctx| {
                        me.handle_file_link_completed(link_result, ctx);
                        #[cfg(all(feature = "local_tty", not(target_family = "wasm")))]
                        if let (Some(unresolved), Some(session_id)) = (unresolved, block_session_id)
                        {
                            let candidates = std::mem::take(
                                &mut *unresolved.lock().unwrap_or_else(|e| e.into_inner()),
                            );
                            if !candidates.is_empty() {
                                me.resolve_remote_link_candidates(
                                    session_id,
                                    candidates,
                                    FindLinkArg {
                                        position,
                                        from_editor,
                                    },
                                    ctx,
                                );
                            }
                        }
                        #[cfg(not(all(feature = "local_tty", not(target_family = "wasm"))))]
                        let _ = unresolved;
                    },
                );
            }
            _ if self.highlighted_link.take(&mut self.model.lock()).is_some() => {
                ctx.reset_cursor();
                ctx.notify();
            }
            _ => (),
        };
    }

    fn compute_valid_paths(
        working_directory: &str,
        possible_paths: impl Iterator<Item = WithinModel<grid_handler::PossiblePath>>,
        max_columns: usize,
        shell_launch_data: Option<ShellLaunchData>,
        validation_ctx: crate::util::file::LinkValidationContext,
    ) -> Option<GridHighlightedLink> {
        let mut link = None;
        'path_loop: for within_model_possible_path in possible_paths {
            let possible_path = within_model_possible_path.get_inner();
            // We want to check if the clean path result is a valid path and get the canonical
            // absolute path back.
            let absolute_path = absolute_path_if_valid(
                &possible_path.path,
                ShellPathType::ShellNative(working_directory.to_string()),
                shell_launch_data.as_ref(),
                &validation_ctx,
            );

            if let Some(absolute_path) = absolute_path {
                link = Some(Self::create_valid_link(
                    absolute_path,
                    possible_path.path.line_and_column_num,
                    possible_path.range.clone(),
                    &within_model_possible_path,
                ));
                break;
            }

            for prefix in PREFIXES_TO_REMOVE {
                if let Some(new_possible_path) = possible_path.path.path.strip_prefix(prefix) {
                    let new_possible_cleaned_path = CleanPathResult {
                        path: new_possible_path.into(),
                        line_and_column_num: possible_path.path.line_and_column_num,
                    };
                    let absolute_path = absolute_path_if_valid(
                        &new_possible_cleaned_path,
                        ShellPathType::ShellNative(working_directory.to_string()),
                        shell_launch_data.as_ref(),
                        &validation_ctx,
                    );

                    // check if new_possible_path is valid
                    if let Some(absolute_path) = absolute_path {
                        let new_start_point = possible_path
                            .range
                            .start()
                            .wrapping_add(max_columns, prefix.len());

                        link = Some(Self::create_valid_link(
                            absolute_path,
                            new_possible_cleaned_path.line_and_column_num,
                            new_start_point..=*possible_path.range.end(),
                            &within_model_possible_path,
                        ));

                        // break outer_loop
                        break 'path_loop;
                    }
                }
            }

            for suffix in SUFFIXES_TO_REMOVE {
                if let Some(new_possible_path) = possible_path.path.path.strip_suffix(suffix) {
                    let new_possible_cleaned_path = CleanPathResult {
                        path: new_possible_path.into(),
                        line_and_column_num: possible_path.path.line_and_column_num,
                    };
                    let absolute_path = absolute_path_if_valid(
                        &new_possible_cleaned_path,
                        ShellPathType::ShellNative(working_directory.to_string()),
                        shell_launch_data.as_ref(),
                        &validation_ctx,
                    );

                    // check if new_possible_path is valid
                    if let Some(absolute_path) = absolute_path {
                        let new_end_point = possible_path
                            .range
                            .end()
                            .wrapping_sub(max_columns, suffix.len());

                        link = Some(Self::create_valid_link(
                            absolute_path,
                            new_possible_cleaned_path.line_and_column_num,
                            *possible_path.range.start()..=new_end_point,
                            &within_model_possible_path,
                        ));

                        // break outer_loop
                        break 'path_loop;
                    }
                }
            }
        }

        link.map(GridHighlightedLink::File)
    }

    fn create_valid_link(
        absolute_path: PathBuf,
        line_and_column_num: Option<LineAndColumnArg>,
        path_range: std::ops::RangeInclusive<Point>,
        possible_path: &WithinModel<grid_handler::PossiblePath>,
    ) -> WithinModel<FileLink> {
        let inner_link = FileLink {
            link: Link {
                range: path_range,
                is_empty: false,
            },
            absolute_path,
            line_and_column_num,
        };

        match possible_path {
            WithinModel::AltScreen(_) => WithinModel::AltScreen(inner_link),
            WithinModel::BlockList(inner) => {
                WithinModel::BlockList(WithinBlock::new(inner_link, inner.block_index, inner.grid))
            }
        }
    }

    fn handle_file_link_completed(
        &mut self,
        link_result: Option<GridHighlightedLink>,
        ctx: &mut ViewContext<Self>,
    ) {
        let mut model = self.model.lock();
        if self.highlighted_link.take(&mut model).is_some() {
            ctx.reset_cursor();
            ctx.notify();
        }

        if let Some(new_link) = link_result {
            self.highlighted_link.set(new_link, &mut model);
            ctx.set_cursor_shape(Cursor::PointingHand);
            ctx.notify();
        }
    }
}

#[cfg(test)]
#[path = "link_detection_tests.rs"]
mod tests;
