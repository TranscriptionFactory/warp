# Persistent SSH sessions — Tech Spec

Status: design decisions approved 2026-12-03 (in-band relay, 7-day detached
limit, Reconnect banner on relaunch, ask on pane close). Phase 1 of
daemon-owned PTYs. Local persistence
(shells that survive app quit on the same machine) is phase 2 and out of scope.
The tmux wrapper is not revived.

## Context

### Goal

A shell started over SSH keeps running on the host when the network drops, the
laptop sleeps, or the app quits. Warp reattaches to it later with the running
command, its output, and the block structure intact.

There is no `PRODUCT.md`. These invariants stand in for it and are referenced
from Testing:

1. A command running in an SSH pane keeps running on the host after the
   connection drops or the app quits.
2. Reconnecting the pane shows the running command as one block containing all
   of its output, up to the replay buffer limit.
3. Blocks that finished before the drop appear once: no duplicates, none lost.
4. A full-screen program (vim, htop) is drawn correctly after reattach.
5. Typing `exit` in the shell ends the session on the host. Closing the pane
   asks whether to end or keep it.
6. A detached session ends on its own after a configurable time (default 7 days).
7. With the feature off, SSH behaves exactly as today.

### How SSH works today

- **The user's `ssh` is the connection.** `warp_ssh_helper` runs
  `ssh -o ControlMaster=yes -o ControlPath=… -t host "<init script>"` in the
  pane's local shell (`app/assets/bundled/bootstrap/zsh_body.sh:902-917`). That
  foreground process carries the terminal bytes and is also the ControlMaster
  that everything else multiplexes over.
- **The remote server rides that master.** `SshTransport` runs
  `remote-server-proxy` on the host through the control socket
  (`app/src/remote_server/ssh_transport.rs:23-34`). The proxy starts or reuses
  `remote-server-daemon` and bridges stdio to
  `~/.warp/remote-server/{identity_key}/server.sock`
  (`app/src/remote_server/unix/mod.rs:1-60`). The daemon is the Warp binary
  itself, run with a subcommand (`app/src/lib.rs:341-355`,
  `crates/warp_cli/src/lib.rs:289-296`).
- **The daemon outlives a disconnect, for 10 minutes.** `GRACE_PERIOD`
  (`app/src/remote_server/server_model.rs:49`) starts when the last connection
  deregisters (`server_model.rs:540-579`).
- **The daemon has no terminal messages.** `ClientMessage` covers commands,
  files, buffers and repo metadata
  (`crates/remote_server/proto/remote_server.proto:13-37`).
- **Bootstrap is already deferred per pane.** `RemoteServerController` holds
  the bootstrap script from the `InitShell` hook until the remote server is
  connected, then writes it (`flush_stashed_bootstrap`,
  `app/src/terminal/writeable_pty/remote_server_controller.rs:67-90, 165, 394-397`).
  This is where an attach is substituted.
- **Blocks come from in-band hooks.** The shell emits `InitShell`,
  `Bootstrapped`, `Precmd`, `Preexec`, `CommandFinished` and `ExitShell` as
  `OSC 9278` sequences (`app/src/terminal/model/ansi/dcs_hooks.rs:90-131`,
  marker at `app/src/terminal/model/ansi/mod.rs:65`). Replaying raw bytes
  therefore replays block structure.
- **Restore is a snapshot.** `terminal_panes` stores cwd and launch data;
  `blocks` stores finished blocks (`crates/persistence/src/schema.rs:434-446`).
  A restored pane gets a new local shell.
- **Nothing reattaches.** When `ssh` dies the remote shell gets SIGHUP. The
  manager retries the remote-server channel twice
  (`crates/remote_server/src/manager.rs:31-36`), which cannot succeed once the
  master is gone.

## Proposed changes

### Decision: terminal bytes travel in-band, through a relay

When the pane's remote shell is ready, Warp writes
`exec <warp-binary> pty-attach …` into it instead of the bootstrap script. The
relay connects to the daemon and copies bytes both ways between its own
terminal and a PTY the daemon owns. This is the dtach/tmux-attach shape.

The alternative is to send terminal bytes as protobuf messages on the
remote-server channel, which is what herdr does. It was rejected for phase 1:

- The foreground `ssh` must exist anyway. It is the ControlMaster, and it is
  where password and 2FA prompts appear. Out-of-band bytes would leave its
  remote shell idle and require the pane to switch byte sources mid-session,
  which means changing `local_tty/event_loop.rs`.
- In-band keeps `local_tty::TerminalManager`, `PtyController` and the event
  loop untouched. The app only changes what it writes at bootstrap time.
- The cost is a second PTY on the host and no per-message offsets. The replay
  rule below is designed not to need offsets.

This differs from the earlier sketch (a new `TerminalManager` modelled on
`remote_tty`). That manager is not needed in phase 1.

### Daemon: PTY sessions

New module `app/src/remote_server/pty_sessions/` (Unix only), owned by
`ServerModel`.

- **`PtySession`**: PTY master fd, child pid, size, a replay buffer, a set of
  attached relays, `created_at`, `detached_since`.
- **Spawn** reuses the fork and login-shell code in
  `app/src/terminal/local_tty/unix.rs`. The shell starts with the same init
  script the SSH wrapper sends today, so it emits `InitShell` and bootstraps
  through the relay like any SSH shell. It also gets `WARP_PTY_SESSION=<id>`.
- **Replay buffer**: a byte ring, 8 MiB per session by default. A scanner
  watches for `OSC 9278` hooks and records:
  - the bytes of the latest `InitShell` and `Bootstrapped` hooks, kept outside
    the ring;
  - `prompt_offset`, the stream position of the latest `Precmd`.
- **Replay on attach** sends, in order:
  1. the saved `InitShell` hook, then the saved `Bootstrapped` hook;
  2. everything from `prompt_offset` to the present.

  Both hooks are needed. `TerminalModel::bootstrapped` returns early unless
  `init_shell` has set `pending_session_info` first
  (`app/src/terminal/model/terminal_model.rs:3271-3283, 3335-3388`).

  Blocks finished before `prompt_offset` are not resent: the app already has
  them, in the live pane or in the `blocks` table.
- **Overflow**: if the running command has produced more than the ring holds,
  replay sends the saved prompt-and-preexec header, a one-line truncation
  notice, then the retained tail starting at a line boundary.
- **Redraw**: after replay the daemon changes the PTY size by one row and back,
  so full-screen programs repaint.
- **Slow or absent relay**: the daemon never blocks on a relay. PTY output
  always goes into the ring; a relay that falls behind the ring is dropped and
  reattaches.
- **Size**: the most recently active relay sets the PTY size.

### Daemon: relay socket and protocol

Relays connect to a second socket, `pty.sock`, in the same private 0700
directory as `server.sock`. The stream is length-prefixed like the existing
protocol but separate from it, so terminal output never queues behind file
operations.

| Direction | Frame | Purpose |
| --- | --- | --- |
| relay → daemon | `Attach { session_id or new, cols, rows, cwd }` | first frame |
| daemon → relay | `Attached { session_id }` or `Error` | reply |
| both | `Data(bytes)` | terminal I/O |
| relay → daemon | `Resize { cols, rows }` | from SIGWINCH |
| daemon → relay | `Exited { status }` | shell ended |

### Relay: `pty-attach` subcommand

New `warp_cli` subcommand beside `RemoteServerProxy`
(`crates/warp_cli/src/lib.rs:289`). It puts its terminal in raw mode, sends
`Attach`, copies bytes, forwards SIGWINCH, restores the terminal and exits with
the shell's status. Before the first data byte it prints one new hook,
`PtyAttached { session_id, resumed }`, so the app learns the id.

### Control messages on the existing protocol

Added to `remote_server.proto` with new field numbers:

- `ListPtySessions` → id, cwd, foreground command, created, detached-since.
- `KillPtySession { session_id }`.
- `InitializeResponse.pty_protocol_version`, so the app can tell whether the
  daemon supports attach before it writes the `exec` line.

### Daemon lifetime

- The grace timer starts only when there are no connections **and** no live
  PTY sessions (`deregister_connection`, `server_model.rs:540`).
- A session detached for longer than the limit is sent SIGHUP. The limit is a
  new setting, `warpify.ssh.detached_session_ttl`, default 7 days, passed in
  `Attach`.

### App: attach instead of bootstrap

In `RemoteServerController`, at the point that calls `flush_stashed_bootstrap`
after `SessionConnected` (`remote_server_controller.rs:394-397`):

- If the feature is on and the daemon reports attach support, write
  `exec <binary> pty-attach --new` (or `--session <id>` when the pane has one)
  and move to a new `Attached` state.
- The inner shell then sends its own `InitShell`. In `Attached` state the
  controller flushes the bootstrap script straight away and does not rerun the
  binary check.
- When resuming an existing session, the replayed `InitShell` reaches the
  controller too. It must not write the bootstrap script: the shell is already
  bootstrapped and may be running a command. A `Resuming` state consumes that
  one `InitShell` and writes nothing.
- On any failure it falls back to today's path and writes the bootstrap into
  the SSH shell.

### App: detach and reattach

- **Detecting a drop**: the `ssh` block ends without an `ExitShell` hook from
  the inner shell. The pane keeps its session id and shows a banner with
  Reconnect and End session.
- **The unfinished block**: the block that was running when the drop happened
  is discarded at reattach. Replay recreates it from `prompt_offset` with its
  full output. This is what makes exact byte offsets unnecessary.
- **Reconnect** reruns the pane's original `ssh` invocation, recorded from the
  `SSH` hook's block. Auth prompts appear in the pane as usual. The controller
  then attaches with the saved id.
- **Session gone** (TTL passed, host rebooted): `Error` from the daemon. The
  relay starts a fresh session and the pane says so.

### Persistence

- New migration in `crates/persistence/migrations/` adding
  `pty_session_id TEXT NULL` and `ssh_reconnect_command TEXT NULL` to
  `terminal_panes`.
- Written in `save_pane_state` (`app/src/persistence/sqlite.rs:1254`), read
  into `TerminalPaneSnapshot` (`app/src/app_state.rs:216`).
- On app relaunch a pane with a saved session shows the Reconnect banner above
  its restored blocks. It does not connect on its own, because that could
  raise auth prompts in every restored pane at once.

### Flag and setting

- `FeatureFlag::PersistentSshSessions`, in `DOGFOOD_FLAGS` first
  (`crates/warp_features/src/lib.rs:772`).
- Setting `warpify.ssh.persist_sessions`, default on when the flag is on,
  beside `use_ssh_tmux_wrapper` (`app/src/terminal/warpify/settings.rs:56-64`).
- Requires `SshRemoteServer`. The tmux wrapper path takes precedence if a user
  has turned it on.

## End-to-end flow

```mermaid
sequenceDiagram
    participant App as Warp pane
    participant SSH as ssh (foreground, ControlMaster)
    participant Relay as pty-attach (host)
    participant D as remote-server-daemon (host)
    participant Sh as shell (host)

    App->>SSH: user runs ssh host
    SSH-->>App: InitShell hook
    App->>D: connect over control socket, Initialize
    App->>SSH: exec warp pty-attach --new
    Relay->>D: Attach(new)
    D->>Sh: spawn on daemon-owned PTY
    Sh-->>App: InitShell, then bootstrap, via Relay and SSH
    Note over SSH: network drops, ssh and relay die
    Note over D,Sh: shell keeps running, output goes to the ring
    App->>SSH: Reconnect reruns ssh host
    App->>SSH: exec warp pty-attach --session id
    Relay->>D: Attach(id)
    D-->>App: InitShell and Bootstrapped hooks, then bytes from the last prompt
```

## Testing and validation

- **Unit, daemon** (`pty_sessions`): ring wraparound; hook scanner finds
  `InitShell`, `Bootstrapped` and `Precmd` across chunk boundaries; replay content for the
  normal and overflow cases; TTL expiry; grace timer does not start while a
  session lives (extends `server_model_tests.rs`).
- **Unit, app**: `RemoteServerController` transitions for attach, inner
  `InitShell`, and fallback (extends the existing controller tests);
  migration round-trip for the two new columns.
- **Integration** (`crates/integration`, using a local `sshd` or the relay run
  directly against a daemon): each maps to an invariant above.
  - Start `sleep 300; echo done`, kill the relay, reattach: the command is
    still running and finishes in one block (1, 2).
  - Run three commands, drop, reattach: three finished blocks, not six (3).
  - Open vim, drop, reattach: the screen is redrawn (4).
  - `exit` ends the session and `ListPtySessions` is empty (5).
  - Feature off: the bytes written at bootstrap are identical to today (7).
- **Manual**: against the `warp-dev` VM. Sleep the Mac mid-command, wake,
  reconnect. Quit the app mid-command, relaunch, reconnect. Password-auth host.
  Host where the binary is not installed. Invariant 6 with the TTL set to one
  minute.

## Risks and mitigations

- **Session state on reattach is only partly traced.** Reading
  `TerminalModel` shows `Bootstrapped` alone is ignored, so replay sends
  `InitShell` first. Still unproven: that `plan_lifecycle_transition` accepts a
  second `InitShell` for a session id the pane has already seen, and that the
  `Precmd` after it lands in the right block. Build a throwaway prototype of
  exactly this before the rest (step 1 below). If it fails, the fallback is
  for the app to re-register the session explicitly from the `PtyAttached`
  hook.
- **Daemon upgrade ends sessions.** A new app version reinstalls the binary
  and replaces the daemon. Phase 1: if the daemon reports live sessions, the
  app warns before updating and offers to keep using the old daemon for
  attach. The long-term fix is one holder process per PTY that outlives the
  daemon, which is how herdr-core appears to work.
- **The daemon is coupled to the hook format.** The scanner must match
  `OSC 9278` framing. The daemon and app are the same binary, so the parser is
  shared, but an old daemon can meet a newer shell bootstrap. The scanner only
  needs hook names, which have been stable.
- **Leftover shells on hosts.** Mitigated by the TTL, the End session action
  and `ListPtySessions`.
- **Double PTY.** Flow control and window size pass through two terminals.
  Kitty graphics and large pastes need a manual check.

## Implementation order

1. Prototype: daemon PTY, relay, hard-coded attach, replay of
   `InitShell` + `Bootstrapped` + last prompt. Answers the first risk.
2. Daemon `pty_sessions`, `pty.sock`, relay subcommand, lifetime change.
3. Proto control messages and version field.
4. Controller attach path behind the flag, with fallback.
5. Detach banner, reconnect, discard-and-replay of the unfinished block.
6. Persistence columns and the relaunch banner.

Steps 2-3 (host side) and 4-5 (app side) can be built in parallel once step 1
fixes the relay protocol.

## Follow-ups

- Phase 2: local sessions. The terminal server keeps PTYs and outlives the
  app; the pane's local PTY runs the same relay.
- A session picker to attach a new pane to a detached session.
- Per-PTY holder processes so daemon upgrades keep sessions.
- Retire the tmux wrapper once this is the default.
