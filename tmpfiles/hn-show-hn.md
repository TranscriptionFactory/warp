# Hacker News — Show HN

**Title** (79 chars):

Show HN: OpenWarp – a Warp terminal fork with no account and bring-your-own LLM

**URL:** https://github.com/TranscriptionFactory/warp

**Text:**

OpenWarp is a community fork of Warp's open-source client with the account
requirement and cloud dependency removed. Paste a base URL and an API key,
or point it at Ollama or LM Studio, and the AI features work. It speaks six
native protocols (OpenAI Chat and Responses, Anthropic, Gemini, DeepSeek,
Ollama) plus any OpenAI-compatible proxy. Your keys go in the OS keychain,
and conversations and agent history stay on your machine.

We changed the terminal too. In an SSH session, file links, the Markdown
and image viewers, and the code-review panel work on the remote host as
they do on your laptop. Inline images render through the kitty graphics
protocol.

Lineage: Warp, Inc. open-sourced their client. zerx-lab forked it to open
up the provider layer; you may remember that fork from
https://news.ycombinator.com/item?id=47970622. This repo forks the zerx-lab
fork, which has since taken its own branding and direction, and continues
under the OpenWarp name. We trade patches with them; several of the fixes
below landed there too.

What we added since that post:

- Binary releases for macOS (Apple Silicon), Linux (AppImage, deb, rpm,
  static CLI tarballs including aarch64), and Windows. The app checks
  GitHub Releases for updates.

- File links work over SSH. Cmd+click a path in an SSH session and the
  file opens in the app, as a local path does: text in an editor, Markdown
  in the rendered preview, images in a viewer that zooms and scrolls. That
  covers the paths Claude Code and Codex print and the file:// hyperlinks
  agent TUIs emit. With OpenWarp's helper on the host, the editor edits
  the remote file. Without it, in a plain ssh session with key auth, a
  click on an absolute path fetches the file over scp and opens a local
  copy.

- The rest of SSH: splitting a pane opens the new pane on the same host
  and directory, like a tmux split. The command palette searches remote
  files. The code-review panel diffs, commits, pushes, and opens PRs
  against a remote repo. zerx-lab built the SSH host manager and SFTP
  browser.

- Kitty graphics protocol on macOS and Linux: direct, file, and
  shared-memory transmission, Unicode placeholders (images survive tmux
  and zellij), animation, and placement crops, so an image a TUI crops
  while you scroll keeps its shape. We have not implemented relative
  placements or frames that composite onto an earlier frame.

- The terminal draws rounded corners, diagonals, braille, and powerline
  arrows itself, on top of upstream's seamless box drawing, so tables and
  agent UIs show no gaps between cells. A bundled Nerd Font renders the
  file icons in yazi and superfile with no font install.

- Voice input runs on your machine. Upstream sends audio to a cloud
  service; we run Whisper through Candle, a Rust ML framework, on Metal on
  Apple Silicon and on the CPU elsewhere. An M4 transcribes an 11-second
  clip in under 2 seconds. You download the model once, on first use, and
  your audio stays local.

- You can edit the system prompt, a minijinja template. Upstream assembles
  its prompt server-side. Anthropic requests carry cache breakpoints and
  OpenAI requests carry a stable cache key, so repeated context costs you
  less.

- We delete cloud code paths instead of switching them off. Billing,
  referral, cloud sync, and the cloud-agent subsystems are gone.

- A control subcommand drives the running app from a shell: it lists and
  runs actions, reports windows, tabs, and panes, and saves a screenshot
  of a window. You turn it on in settings.toml (macOS and Linux).

- Security: SSRF guards on webfetch and MCP OAuth discovery, shell-escaping
  fixes, an MCP client that refuses to forward your credentials to
  redirect targets, and an SFTP browser that checks the host key against
  known_hosts before it sends credentials.

What we keep from upstream:

- Warp's terminal: blocks, the editor-style input, workflows, the command
  palette, keybindings. Claude Code, Codex, and other CLI agents run inside
  the block model.

- We cherry-pick from Warp's repo. Recent rounds brought OSC 8
  hyperlinks, async scrollback search, history search ranked by recency
  and exit status, box-drawing glyphs without seams, and recovery when a
  shell drops its command-completion hook.

- We adapted upstream's run_agents orchestration to run locally. A BYOP
  agent can launch Warp, Claude Code, Codex, or OpenCode children in
  hidden local panes once you confirm.

On the naming question from the last thread: we are not affiliated with
Warp, Inc. Warp did open-source their client. This fork exists because
upstream requires an account, on a paid tier, to use your own model keys.
We kept upstream's dual AGPL-3.0/MIT license.

Still early, with rough edges. Feedback and issues welcome.

---

# Reddit — r/LocalLLaMA (primary)

**Title:**

OpenWarp: a fork of the Warp terminal with no account required — bring your
own keys or run fully local with Ollama

**Body:**

Warp open-sourced their terminal client a while back, but the upstream build
still requires an account (and a paid plan) to use your own LLM providers.
OpenWarp is a community fork that removes that: no login, no cloud calls, an
open provider layer. It builds on the zerx-lab community fork, which has
since taken its own branding; this repo continues under the OpenWarp name,
and we trade patches with them. We also port fixes from Warp's repo on a
regular cadence.

In practice:

- **Local models work out of the box.** Point it at Ollama
  (`http://localhost:11434/v1`) or LM Studio; no API key needed.
- **Any OpenAI-compatible endpoint works**, with native protocol support
  for OpenAI, Anthropic, Gemini, and DeepSeek. We verified OpenRouter,
  Groq, and Together.
- **Keys stay on your machine** in the OS keychain, and conversations and
  agent history stay local too. We delete the cloud code paths from the
  codebase instead of toggling them off.
- **You edit the system prompt yourself.** It is a minijinja template;
  upstream assembles theirs server-side.
- **Voice input runs locally too.** Whisper runs through Candle, a Rust ML
  framework: `small.en` on Metal on Apple Silicon, `base.en` on the CPU
  elsewhere. An M4 transcribes an 11-second clip in under 2 seconds. You
  download the model once from Hugging Face, and your audio stays on your
  machine.
- **Prompt caching is on.** Anthropic requests carry cache breakpoints and
  OpenAI requests carry a stable cache key. Per-provider extra headers
  reach title generation and suggestions too, so gateways that
  authenticate with a custom header work.
- **MCP credentials stay with the server you gave them to.** The MCP
  client refuses redirects, and OAuth discovery blocks loopback and
  private addresses.
- **CLI agents run in the terminal UI.** Claude Code, Codex, and others run
  inside Warp's block model, and OpenWarp also detects Grok, Kimi, Kiro,
  Qoder, Crush, Hermes, and Swival sessions. Cmd+click a file path an
  agent prints and the file opens in the app. The terminal supports the
  kitty graphics protocol on macOS and Linux, so tools that draw images
  inline work.
- **Your GPU box is covered.** Cmd+click works over SSH: a path or
  `file://` link an agent prints on a remote host opens the remote file,
  with Markdown and images in their viewers. You also get an SSH host
  manager, an SFTP browser, and a code-review panel that diffs, commits,
  pushes, and opens PRs on the remote host.

Binary releases cover macOS (Apple Silicon), Linux (AppImage/deb/rpm), and
Windows.

Repo: https://github.com/TranscriptionFactory/warp
Releases: https://github.com/TranscriptionFactory/warp/releases

Not affiliated with Warp, Inc. We kept upstream's license (AGPL-3.0/MIT).
Early days; bug reports welcome.

---

# Reddit — r/commandline (variant)

**Title:**

OpenWarp – a de-clouded fork of the Warp terminal: no account, BYO AI
provider (or none), built-in SSH manager and SFTP browser

**Body:**

OpenWarp is a fork of Warp's open-source client with the account requirement
and cloud dependency stripped out. It keeps Warp's terminal fundamentals
(blocks, editor-style input, command palette) and drops the mandatory login.

- No account, no vendor-cloud telemetry. AI is optional and bring-your-own:
  any OpenAI-compatible endpoint, or Ollama for local models.
- Kitty graphics protocol on macOS and Linux, including Unicode
  placeholders (images work through tmux), animation, and placement crops
- Cmd+click a file path or `file://` hyperlink to open the file in-app, on
  your machine or in an SSH session; plain `ssh` sessions fetch it over scp
- In-app image viewer (zoom, two-axis scroll) and Markdown preview, for
  local and remote files
- Box-drawing, braille, and powerline glyphs the terminal draws itself,
  plus a bundled Nerd Font for file icons in yazi and superfile
- On-device voice input with Whisper; your audio stays on your machine
- Built-in SSH host manager (with tmux integration) and SFTP file browser
- Code-review panel that diffs, commits, pushes, and opens PRs on remote
  hosts over SSH
- Drag a tab onto a pane to split it, move a pane to its own tab, drag
  tabs between windows
- Per-window themes; Warp's blocks, workflows, and keybindings preserved
- A `control` subcommand that scripts the running app: run actions, list
  windows, tabs, and panes, save a screenshot (off by default)
- Security fixes: SSRF guards on webfetch and MCP OAuth discovery, shell
  escaping, no MCP credentials sent to redirect targets, and SFTP host-key
  checks against `known_hosts`
- OSC 8 hyperlinks, async scrollback search, ranked history search
- Fixes ported from Warp's repo on a regular cadence
- Binaries for macOS/Linux/Windows: https://github.com/TranscriptionFactory/warp/releases

AGPL-3.0/MIT, unchanged from upstream. Not affiliated with Warp, Inc.
Pre-release quality; feedback welcome.
