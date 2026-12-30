# Changelog

本文档记录 OpenWarp 各个发布版本的关键变更。仅收录功能性 commit,省略 dev / stable 等内部滚动 tag。

## [Unreleased]

## [v2026.12.30.1] — 2026-12-30

- **CommandCode works again**: CommandCode now rejects requests that have no session ID (`400 session_id_required`). Warp now sends a `CommandCode-Session-Id` header, with one ID for each conversation. OpenCode requests also use one ID for each conversation; before, each request had a new ID.
- **Prompt cache key for your own API keys**: Warp did not send `prompt_cache_key` when you used your own API key. OpenAI, Azure, OpenRouter, Venice and OpenCode now receive one key for each conversation, which helps them reuse cached prompts.
- **Extra Headers inputs are clearer**: In the provider settings, a long header value could show outside its input box. The text now stays inside the box, and the placeholders show which box takes the name and which takes the value.

## [v2026.12.21.1] — 2026-12-21

- **The CLI agent window keeps its size**: The floating CLI agent window went back to its default size for each new conversation. It now keeps the size you set, in the same window and after a restart.
- **Clicks pass through inline images**: An inline image drawn over the terminal stopped mouse clicks from reaching the terminal cells under it. Clicks on an image now go to the terminal.
- **Bash prompt hooks no longer hide the next command**: A hook added to `PROMPT_COMMAND` after Warp's own hook, for example `PROMPT_COMMAND+=(':')`, cleared the flag that tells Warp a new command starts. Warp then did not see the next command start. The flag now stays set through other prompt hooks.
- **MCP tool results keep structured content**: An MCP tool can return a `structuredContent` JSON object in addition to its text. The agent dropped that object, so it could miss record IDs that it needed for follow-up calls. The agent now receives the JSON with the tool result.
- **Restored conversations no longer repeat old commands**: When a conversation was restored, its saved commands counted as new finished commands. Later prompts could then attach the same command output to the agent again, and a shared session sent the restored history as new scrollback. Restored commands are now marked as history.
- **Security fixes**: Responses and SSE events from MCP Streamable HTTP servers are capped at 16 MiB, so a malicious server cannot use all memory (RUSTSEC-2026-0462). Dependencies with RustSec advisories, including `h2`, `tokio`, `url`, `crossbeam-epoch` and `zstd`, are updated. TLS connections always offer the post-quantum key exchange `X25519MLKEM768` first.

## [v2026.12.14.1] — 2026-12-14

- **Image support is advertised to agents over SSH**: Coding agents such as Codex draw inline images only when `KITTY_WINDOW_ID` is in their environment. A local shell had the variable, but a shell opened through the SSH wrapper did not, so an agent on the host fell back to text. The SSH wrapper now sets the variable on the host.

## [v2026.12.09.1] — 2026-12-09

- **File hyperlinks from remote programs open the remote file**: A `file://` hyperlink printed by a program in an SSH session, such as the file paths a coding agent prints, was handed to the local system. No such local file exists, so a click did nothing. The link now opens the file on the host, the same way a file-path link does.

## [v2026.12.08.1] — 2026-12-08

- **Image and markdown links open over SSH**: In a warpified SSH session, clicking a link to an image or markdown file fetched the file but then showed an empty pane. The fetched copy now opens in the image viewer or the markdown viewer.
- **Auto-Warpify no longer stalls other terminals**: The Auto-Warpify snippet in bash and zsh rc files now ends its escape sequence with `ESC \` instead of the raw `0x9C` byte, which other terminals do not treat as a terminator and which could freeze their output.

## [v2026.12.03.1] — 2026-12-03

- **Zoom and scroll images**: The image lightbox and the image file pane can now zoom in and out and scroll in both directions, so large images are no longer limited to the fitted view.
- **More CLI agents recognized**: Grok, Kimi, Kiro, Qoder, Crush, Hermes and Swival are now detected as CLI agent sessions. `claude auth` and `codex login`/`logout` no longer count as agent sessions, so they do not get the CLI-agent toolbar.
- **Faster Providers settings page**: Provider model lists with more than 20 models start collapsed and show 20 models per page, which keeps the page responsive for providers with hundreds of models.
- **Secret redaction covers newer API keys**: OpenAI and Anthropic keys with the `sk-proj-`, `sk-svcacct-`, `sk-admin-` and `sk-ant-admin` prefixes, and keys with base64url bodies, are now redacted in full.
- **Commands typed during startup are not lost**: A command entered before the shell finishes bootstrapping now waits for the final prompt instead of being dropped.
- **Tab key behavior setting shows the right value**: Settings > Features no longer shows "User defined" when Tab is bound to opening completions or accepting autosuggestions.
- **Less work in long agent conversations**: The agent status bar no longer adds a history subscription for each exchange, which removes one source of growing slowdown.
- **Security updates**: `rustls` 0.23.46, `zip` 9 and `aws-smithy-json` 0.62.7 fix published advisories, including CVE-2026-18140.

## [v2026.11.28.1] — 2026-11-28

- **More box-drawing glyphs fit their cell**: Double lines, dashed lines, mixed-weight junctions, rounded corners, diagonals, braille, the `⏺` step marker, and thin powerline arrows are now drawn by the terminal itself, so tables, charts, and agent UIs no longer show seams or gaps between cells.
- **Control the running app from a shell**: `control actions`, `control do <name>`, `control status`, and `control shot <path>` list and run actions, report windows, tabs and panes, and save a screenshot of a window. It is off by default; set `control_socket_enabled = true` under `[system]` in `settings.toml` to turn it on (macOS and Linux).
- **File links in a plain `ssh` session no longer open local files**: Output of an `ssh` command you run yourself was checked against your own disk, so a remote path opened the local file or folder of the same name. Absolute paths in that output are now fetched from the host over `scp`; relative paths are not linked, because the remote working directory is unknown.

## [v2026.11.19.1] — 2026-11-19

- **Voice input shortcut**: "Toggle Voice Input" is now a bindable action in Settings > Keyboard Shortcuts. It starts and stops voice input with any shortcut; the hold-to-talk key still works.
- **Antigravity replaces Gemini in coding-agent settings**: Settings and onboarding now name Antigravity (`agy`) instead of the retired Gemini CLI.
- **SSH file links report what they are doing**: Opening a file over `scp` now shows a fetching notice, gives up after 60 seconds, and no longer stalls when your SSH config starts a persistent master connection. Failed downloads in remote-server sessions show an error instead of doing nothing.

## [v2026.11.06.2] — 2026-11-06

- **Voice input works again, on your device**: Recordings are transcribed locally with Whisper instead of being discarded. Audio stays on your machine. The first use downloads a speech model (about 970 MB on macOS, 290 MB on Linux and Windows).
- **Inline images keep their shape when scrolled**: Images placed with the kitty graphics protocol now honor crop regions, so a tool that shows only part of an image draws that part instead of squeezing the whole image into the visible rows.
- **File links in SSH sessions**: In SSH sessions without the remote server, file paths are now clickable. OpenWarp fetches a fresh copy over `scp` and opens it locally, or shows an error if the host needs a password.
- **Intel Macs no longer supported**: Releases no longer include Intel macOS builds. `v2026.11.04.1` is the last release with an Intel DMG, and `v2026.10.30.1` is the last with an Intel CLI tarball.

## [v2026.11.04.1] — 2026-11-04

- **File icons in TUIs**: Icons in yazi, superfile and other Nerd Font tools now render out of the box. OpenWarp bundles Hack Nerd Font Mono and loads it the first time a Nerd Font icon appears, so no font install is needed.
- **Icon fonts as fallback fonts**: On macOS, icon-only monospace fonts such as Symbols Nerd Font Mono can now be chosen as the terminal fallback font. They are not offered as primary fonts.
- **SFTP verifies host keys**: The SFTP browser now checks the server's host key against `~/.ssh/known_hosts` before sending credentials, as `ssh` does. It refuses unknown hosts (connect once with `ssh` to save the key) and changed or `@revoked` keys. Hashed entries, `[host]:port` entries and wildcard patterns are supported, and the key type already on file is requested first.
- **SFTP browser in English**: The SFTP file browser's menus, column headers, transfer statuses, dialogs and error messages were hardcoded in Chinese. They now follow the app language (English, Simplified Chinese, Japanese), and low-level SFTP errors are in English.

## [v2026.10.30.1] — 2026-10-30

- **OpenWarp branding everywhere**: Banners, menus, onboarding, settings descriptions, error messages and AI prompts that still said "Zap" now say OpenWarp, matching the translated strings. The settings page also accepts the "OpenWarp Drive" and "OpenWarp Agent" section names it displays.
- **macOS Dock tile plugin now loads**: Its `Info.plist` named a class that didn't exist, so macOS never loaded the plugin. The plugin is now `OpenWarpDockTilePlugin` and names its class correctly.
- **Windows installer**: The CLI helper is now `openwarp-oss.cmd` (the old `zap-oss.cmd` is removed on upgrade). Uninstall removes the `Software\OpenWarp` registry key and the `openwarp\OpenWarp` data directories. The high-performance GPU exports now target the `openwarp-oss` binary.

## [v2026.10.28.1] — 2026-10-28

- **Kitty images under zellij and redrawing TUIs**: Erasing the screen now removes kitty image placements, as kitty does, so yazi previews in zellij no longer leave stale, shrunken copies after a resize or pane change. Re-placing an image under the same ids moves it instead of leaving a copy behind, which fixes duplicated images when scrolling omp output. Freed images now leave the image cache, which stops zellij's per-cell images from slowing Warp until it freezes.

## [v2026.10.26.1] — 2026-10-26

- **Local multi-agent orchestration**: BYOP agents can launch local Warp, Claude Code, Codex, and OpenCode children in hidden panes. Added a Run/Cancel confirmation card, installed-harness selection, live child statuses, and pill navigation. Warp children honor their requested model or inherit the parent's pane model without changing global preferences; CLI model overrides remain unsupported.
- **Terminal lifecycle recovery**: Recover missing command-completion hooks from Precmd metadata, reject duplicate lifecycle transitions, and preserve idle shell-less panes. Added recovery coverage for shared-session viewers and queued tmux commands.
- **Terminal rendering and search**: Render box-drawing glyphs without seams, search terminal output asynchronously, and rank command history using recency, session, and exit-status signals with space-separated AND matching.
- **Shell and CLI agent fixes**: Pin `$BASH` to the launched executable, ignore late subtask activation for finished blocks, accept Antigravity event aliases, and handle CLI agent stop failures.
- **Dependencies**: Update rustls-webpki to 0.103.16 and webpki roots to 1.0.10.

## [v2026.10.15.1] — 2026-10-15

- **终端 / OSC 8 超链接**:支持 OSC 8 超链接(移植自 warpdotdev #9850,默认开启)。程序输出的超链接文本此前被丢弃,现在会保留链接,悬停显示目标地址,Cmd+点击打开。
- **SSH / `~` 展开**:目录标签、`/open-file` 与路径补全中的 `~` 现在按当前会话的 home 目录展开;此前在 SSH 会话里 `~/x` 会被解析为本机 Mac 上的路径。
- **右侧提示符位置**:fish 与 PowerShell 的右侧提示符改为贴齐终端右边缘,不再套用 zsh 的一格缩进;zsh / Bash 行为不变。
- **标签重命名**:从标签右键菜单选择「重命名标签」/「重命名窗格」后,菜单关闭时不再抢走重命名输入框的焦点。
- **崩溃修复**:修复上下键浏览内联历史时的「Circular view update」崩溃;设置窗格或窗格组暂时不可用时,设置错误同步与撤销关闭清理改为跳过,不再崩溃。
## [v2026.10.14.1] — 2026-10-14

- **外部链接 / 文档**:此前点击「了解更多」等文档链接会弹出 -50 错误(上游把约 75 处 docs.warp.dev 链接清空为空串)。现已恢复原链接;空链接或无效链接会被记录日志并忽略,不再弹错。移除了指向 Warp 官方 Slack 与隐私政策的菜单项。
- **检查更新**:标签栏菜单与资源中心中的「检查更新」项现在可见,macOS 应用菜单新增「Check for Updates...」,均从 TranscriptionFactory/warp 的 GitHub Release 检查新版本。
- **终端 / SSH 文件链接**:文件链接的校验与打开目标改为由链接所在 block 的会话决定,而不是当前活动会话;没有 remote-server daemon 的远端会话(warpify 后的普通 SSH)不再用本地磁盘校验远端路径,因此不再出现误点亮或打开本地同名文件的情况(URL 链接不受影响)。
- **引用整理**:问题反馈、下载、Logo 链接及内置 `/feedback` skill 统一指向 TranscriptionFactory/warp。
## [v2026.10.12.1] — 2026-10-12

- **命令面板 / 远端文件搜索**:在已连接 remote-server 的 SSH 会话里,命令面板的文件搜索此前没有任何结果。现在会搜索远端仓库(或远端当前目录)的文件,选中后在远端编辑器中打开。
- **远端 Markdown 预览**:远端 Markdown 文件以渲染模式打开时不再显示空白;远端文件被修改(daemon 推送、其他 tab 中的编辑)后,预览会在约 300 ms 后增量刷新,并保留滚动位置。
- **终端 / 「在 Zap 中打开」**:remote-server SSH 会话中执行 `cat` / `bat` / `less` / `glow` 等命令查看文件后,现在也会出现「在 Zap 中打开」提示;路径在远端主机上校验,接受后在远端编辑器中打开。tmux、嵌套 ssh 等无 remote-server 的会话保持原行为。
- **代码审查 / 远端仓库**:在远端仓库的代码审查面板中点击文件(或在新 tab 中打开)此前会尝试打开本地同名路径并失败;现在会在远端编辑器中打开,并跳转到对应行。
## [v2026.10.10.1] — 2026-10-10

- **终端 / 远端文件链接**:在已连接 remote-server 的 SSH 会话里,此前只有当前目录下的直接子项能识别为文件链接,Claude Code、Codex 等输出的嵌套相对路径(`src/foo.rs:12`)和绝对路径都无法点击。现在这些路径会通过 daemon 校验后点亮。点击图片、PDF 等二进制文件时,会先下载到本地缓存,再用内置图片查看器或系统默认应用打开;文本文件仍在可编辑的远端编辑器中打开。
## [v2026.10.06.1] — 2026-10-06

- **终端 / SSH 分屏**:在 SSH 会话中拆分窗格(Cmd+D 或窗格菜单)时,新窗格此前总是本地 shell。现在新窗格会重新执行原窗格输入的同一条 `ssh …` 命令(原样保留 `-J`、`-p`、`-i`、ssh config 别名等),远端 shell 就绪后自动 `cd` 到原窗格的远端目录(仅在主机一致且输入框为空时执行)。旧版 SSH wrapper(默认)与 warpify 子 shell 两种路径都支持;本地会话、嵌套 ssh、`sshpass` / `gcloud` 等包装命令仍在本地拆分。可在「设置 → 功能」中关闭。
## [v2026.10.03.2] — 2026-10-03

- **终端 / kitty 图像**:补完 v2026.10.03.1 的细线修复。上一版虽按实际格尺寸计算图像大小,但渲染时仍按解码纹理的尺寸绘制,而纹理尺寸被截断为整数设备像素,缩放因此被抵消,zellij 逐格平铺的图像仍有行间细线。现在拉伸绘制的图像(kitty 全部如此)按放置尺寸绘制;保持宽高比的 iTerm 图像行为不变。
## [v2026.10.03.1] — 2026-10-03

- **终端 / kitty 图像**:客户端按 Warp 上报的整数像素格宽高(`CSI 14 t`、winsize,均截断取整)计算图像尺寸,但 Warp 此前按这些原始像素直接绘制,而实际行高常为小数(如 17.08px)。zellij 这类逐格平铺图像的客户端因此每隔十几行出现一条 1px 细线。现在 kitty 图像按「实际格尺寸 / 上报格尺寸」缩放,N 格大小的图像恰好覆盖 N 格;格尺寸为整数时行为不变。
## [v2026.09.28.1] — 2026-09-28

上游(warpdotdev)2026-09-28 同步:移植 10 个上游修复,外加 2 个本地 MCP 安全加固。

- **安全 / MCP**:用户为 MCP server 配置的自定义 header(API key、鉴权 token)此前会在 HTTP 重定向时被重放到重定向目标 —— reqwest 默认跟随 30x,而 rmcp 0.10.0 不把这些 header 标记为 sensitive,`remove_sensitive_headers()` 因此不会剥离它们;恶意或被劫持的 MCP server 只要回一个 30x 就能把凭据引到自己的 host(等同 CVE-2026-64684)。现在 MCP client 显式禁用重定向。
- **安全 / MCP OAuth**:OAuth 发现流程存在未经用户确认的 SSRF(GHSA-c9xm-49cp-xcr9)。rmcp 的 `extract_resource_metadata_url_from_header` 接受 server 在 `WWW-Authenticate: Bearer resource_metadata="..."` 里给出的任意绝对 URL 并直接 GET,而发现发生在 `start_authorization()` 内、早于浏览器同意界面 —— 恶意 MCP server 可在用户点下「授权」之前就让客户端去打 `169.254.169.254` 云元数据服务、localhost 服务或任意内网主机。现在 OAuth 发现改走独立的加固 client:自定义 DNS resolver 拦截环回 / 私有 / 链路本地 / 保留网段,并强制 resource metadata URL 与 issuer 同源。仍未覆盖:CVE-2026-63127(`ResourceServerMetadata` 缺 `resource` 字段导致的授权服务器混淆)需升级 rmcp 依赖本身。
- **崩溃修复 / 终端网格**:行尾字符被变体选择符从单宽提升为双宽时,晋升逻辑仍按行内情形处理、不为双宽 spacer 留格,产生不一致的宽字符元数据,随后 FlatStorage 重建行时越界读取并使后台处理崩溃。现在仅在零宽字符确实改变字素宽度时才套用宽字符布局:换行开启时把行尾字素移到下一行,关闭时去掉选择符保留窄字素(#15763)。
- **崩溃修复**:Code Review 面板重复的 discard 确认触发 `index out of bounds`(#15884);Agent 流式返回空文档更新时崩溃(#15720);字形缺 bounding box 时 `em_width` panic(部分 Windows 字体)(#15705);新增 `ViewHandle::try_update` 守卫 view 更新,view 已失效时不再 panic(#15695)。
- **UI / 终端**:关闭标签页右键菜单后恢复焦点(#16138);macOS 剪贴板识别 `public.tiff` 为图片数据(#16055);用户命令在无活跃 in-band 接收时启动,不再打印预期内的 reset 警告(CORE-3810);Windows 重新启用 LRC 进程活动信号(#15690)。
- **构建**:macOS bootstrap 脚本安装 protobuf(#15710)。

## [v2026.09.16.1] — 2026-09-16

- **AI / BYOP**:OpenCode Go(`opencode.ai/zen/go`)要求每个请求带 `x-opencode-session`,缺失时直接 400 `MissingSessionID`,此前所有 OpenCode Go 模型在 Zap 里都无法使用。现在对 opencode.ai host 自动注入:主对话流用 conversation token(与 `prompt_cache_key` 同源,同一会话内稳定),标题生成 / 主动 AI 等 one-shot 请求每次用新 UUID;用户在 provider extra headers 里手填的同名 header 优先,不覆盖。
- **AI / BYOP**:provider 级自定义 extra headers 此前只在主对话流出线,标题生成与主动 AI(prompt suggestions / next command 等)的 one-shot 请求会丢掉这些 header,导致需要自定义 header 鉴权的代理 / 网关(Cloudflare AI Gateway、Azure `api-key`、企业代理)在这些路径上静默失败。现在 `OneshotConfig` / `TitleGenInput` 携带并下发 provider 的 extra headers。

## [v2026.09.12.2] — 2026-09-12

- **分屏 / 标签页**:pane 头部三点菜单新增 “Move pane to its own tab”(将窗格移至独立标签页)。此前把 pane 头部拖到 workspace 标签上会误把两个 tab 合并进同一 pane group,而拆回去的唯一方法是再把 pane 头部拖到标签之间,极易二次误操作;现在处于分屏中的 pane 可在菜单里一键拆出,复用 BeforeTab 拖放逻辑(`remove_pane_for_move` + `add_tab_from_existing_pane`),新 tab 插入在原 tab 之后。终端 pane 先支持(en / zh-CN / ja 三语文案)。

## [v2026.09.12.1] — 2026-09-12

- **Code Review / 远端仓库**:代码评审面板的写路径(commit / push / 创建 PR)与 PR 查询不再只在本地跑 —— 此前在 warpified SSH 会话中,这些命令仍以本地 cwd 拼上远端仓库路径执行,于是要么失败、要么静默什么也没做。现在新增统一的远端命令执行器(`GitExecTarget::run_program` 与唯一的引用/转义实现 `build_remote_command`),全部 git 读 helper 连同 `gh pr view` / `gh pr create` 都按 exec target 执行;`gh` 在远端缺失或未认证时,git 操作下拉框显示禁用的 “Could not check for a PR on `<host>`”,Create PR 按钮同时禁用并给出带主机名的提示,不再把“查不到 PR”当成“分支没有 PR”
- **Code Review / 远端仓库**:未跟踪文件行数统计与 commit 信息 diff 改走 `git diff --no-index`(`count_untracked_lines_via_git`),远端目标不再读本地文件系统;merge/rebase 保护在远端改为刷新元数据时的一次 shell 探测并缓存结果(`MERGE_HEAD`/`CHERRY_PICK_HEAD`/`REVERT_HEAD`/`rebase-merge`/`rebase-apply`/`index.lock`);`GitDialog` 持有 `GitExecTarget` 而非 `PathBuf`,per-file 增量刷新携带 exec target
- **Code Review / PR 正文**:`gh pr create` 继续用 `--body <text>`(shell 转义已由单测覆盖引号、换行、`$` 与 unicode),并新增 64 KiB 上限,超限时在构造命令之前报错,不在远端落地临时文件

## [v2026.08.30.3] — 2026-08-31

- **构建修复**:v2026.08.30.2 的发布构建在 Linux/Windows 上编译失败(Rust 2024 edition 迁移在 macOS 上执行,未覆盖 cfg 平台专属代码):为 `env::set_var`/`remove_var` 补上 `unsafe` 块,平台 `extern` 块改为 `unsafe extern`,`#[no_mangle]` 改为 `#[unsafe(no_mangle)]`。v2026.08.30.2 未产出发布成品,其全部变更随本版本首次发布。

## [v2026.08.30.2] — 2026-08-30

- **Agent 体验**:Agent Mode 支持 Cmd-Up 浏览历史提示;原生输入工具栏新增文件浏览器 chip;运行状态展示当前模型;用户查询显示可复制的时间戳;`create_file` 支持显式覆盖已有文件。
- **长任务可靠性**:采集长时间运行命令的进程树活跃信号,避免 Agent 将仍然健康但暂时静默的命令误判为卡死并终止。
- **多 Agent 编排**:加入受 feature flag 保护的 M1 编排基础设施,包括编排事件与拓扑、子 Agent 跟踪、事件流以及本地 Claude Code/Codex 子进程衔接。当前 fork 未配置云端编排接口,因此云端传输保持禁用。

## [v2026.08.30.1] — 2026-08-30

上游(warpdotdev)2026-08-30 同步:移植 43 个上游修复(含 3 个执行中发现的前置依赖)。

- **安全 / 依赖**:`serde_with` 2.0.1→3.21.0(GHSA-7gcf-g7xr-8hxj)、`h2` 0.4.12→0.4.15(debug 构建 panic)、`diesel` 2.3.9→2.3.10;PowerShell 历史读取改为内嵌转义路径而非 `$args[0]`(收敛注入面);SSH wrapper 的远端 zsh env 脚本真正禁用 rc sourcing(`unset RCS` 对 zsh 选项是 no-op,改为 `unsetopt`)
- **终端 / Shell 集成**:POSIX shell 粘贴 CRLF 归一化;修复四个潜伏的 shell-integration bug;bash bootstrap 不再从 Bootstrapped payload 丢失 `shell_plugins`;zsh kill-buffer 在全部 keymap 重绑,修复 bootstrap 残留泄漏;zsh compadd shim 不再丢弃 `_describe` 聚簇 `-ld` 的描述;PSReadLine vi 编辑模式不再损坏提交的命令;classic completions 在用户编辑后不再陈旧;远端/SSH Tab 路径补全跟随符号链接;ctrl-/ 以 US (0x1f) 发送给终端;全局 flag(`--api-key`、`--debug`)置于子命令前不再解析报错
- **Windows**:PTY kill 时终止 ConPTY 根进程并关闭伪控制台(修复每关闭一个 pane 泄漏一个 shell 进程);停止每会话全进程表 CPU 采样(修复 DPC_WATCHDOG_VIOLATION);修复 PowerShell 5.1 登录 shell 命令
- **UI / Vim**:修复后台完成 block 的双光标;隐藏且不可重映射的 Alt+1 Project Explorer 绑定;Vim 模式 Enter 后 Find-in-File 输入框不可点击;代码编辑器 vim `d%`/`c%`/`y%` 与 `gg` 前置计数(`5gg` 跳第 5 行);小窗口上的非法 resizable 边界;全屏不再圆角;主窗口在另一显示器时 Quake 窗口首开即聚焦;从凭据错误打开设置时的 Circular view update(适配为本 fork 的 AWS Bedrock 凭据视图);拖动活动会话到新窗口时的终端卡顿;tab-config 生成命令中的 worktree 路径加引号
- **Markdown / 渲染**:粗体/斜体链接在尾随标点前断裂;notebooks/plans 的链接显示文本转义;HTML 注释剥离而非渲染为文本;本地 Markdown 图片与 AI block 本地文件图片在文件变更后刷新
- **字体 / 图形**:shaped glyph 转换应用 shaper 的 GPOS 偏移;修复 web keybinding chip 的 ⇧ 字形 fallback 错配(cosmic-text 钉到禁止 Hack 作 fallback donor 的修复);Intel ICL GT1 / TGL GT1 Vulkan 适配器在旧 Mesa 上降权、TGL GT2 加入允许列表(Linux 集显硬挂起/冻结)
- **性能 / 内存**:AIBlock 缓存 `is_passive`,避免昂贵的历史查找;code review 对巨型未跟踪文件的 diff 内存设上限;`FileTreeState.gitignores` Arc 化,停止逐事件深拷贝;AsyncSearcher 全量索引重建合并去重以约束内存;passive suggestions 文件路径探测对 block 输出设大小上限(修复高 CPU)
- **崩溃**:WorkflowDataSource 预览截断的 char-boundary panic

## [v2026.08.12.1] — 2026-08-12

- **上下文 Chip / Git**:修复慢仓库下 `git` 子进程堆积 —— 两个 git chip 沿用默认 shell 运行策略(timeout 为 `None`,命令跑在 `Timer::never()` 下),且每次周期 tick 都会 abort 上一条命令再起一条;abort 并不保证回收子进程(阻塞在不可中断读上的进程要等 syscall 返回才响应 kill,远端 executor 更无法向子进程发信号),于是每 30s tick 累积一个并发 `git`。现在两个 git chip 统一 5s 超时(与 GitHub PR chip 一致),且上一条命令未返回时跳过本次周期 tick
- **上下文 Chip / Git**:修复只带分支 chip 的 prompt 逐 pane 轮询 git —— 终端视图的订阅门控只认 `GitDiffStats`,而 `is_updated_externally` 同时对 `GitDiffStats` 与 `ShellGitBranch` 抑制定时器,这类 prompt 于是既拿不到每仓库共享的 watcher、也没被抑制定时器;两处改为统一走 `ContextChipKind::is_git_status_driven`,两份列表不再漂移
- **诊断**:chip 命令日志新增 session id —— 此前只记录命令与 cwd,无法区分“同一个 pane 刷新两次”与“两个 pane 各刷新一次”,而这正是判断冗余 git 轮询属于调度 bug 还是每 pane 预期行为的依据
- 已知未解决:每个 pane 各自持有 `CurrentPrompt`,同一仓库下 N 个 pane 仍会跑 N 个独立轮询器;去重涉及模型归属变更,待与上游协调

## [v2026.08.08.1] — 2026-08-08

- **UI / 标签页**:修复跨窗口标签合并后 pane 视图滞留、渲染路径读取该视图导致的 panic/SIGABRT 崩溃(2026-08-07)—— `is_pane_being_dragged` / `any_pane_being_dragged` 改用 `try_as_ref` 解析,视图不可达时按“未拖拽”处理而非 panic
- **诊断**:视图读取路径的 panic(“circular view reference” / “window does not exist”)与失败的跨窗口视图迁移现在报出视图标识、所属窗口与可能原因(`describe_missing_view`),`transfer_view_tree_to_window` 不再静默跳过无法迁移的视图 —— 即视图滞留发生的确切时刻
- **日志**:修复每次崩溃都会销毁解释该次崩溃的日志 —— 崩溃时暂存到 `openwarp.log.old.temp` 的日志,下次启动会在初始化阶段同步轮转进 `.old.N` 链,不再被新日志改名覆盖

## [v2026.08.06.1] — 2026-08-06

- **UI**:修复输入建议列表在视图销毁与最后一帧布局竞争时的 panic/SIGABRT 崩溃 —— `visible_items` 通道接收端已随视图关闭,`try_send` 失败从 `expect` 改为 debug 日志
- **标签页 / 分屏**:拖拽非活动标签页到当前标签的某个 pane 上,可将其内容合并为分屏 —— 按落点象限决定分屏方向(中心默认右分屏),多 pane 标签页整组相邻迁移,源标签页随最后一个 pane 移出自动关闭;悬停在 pane 上时不再误触发拆出新窗口(跨越 pane 分隔条时保持粘滞),拖回标签栏恢复排序、拖出窗口仍为拆出新窗口

## [v2026.07.30.1] — 2026-07-30

- **终端 / 图形**:补全 kitty graphics 协议 —— Unicode 占位符(`U=1`,tmux 透传与 ratatui-image 可用)、动画(`a=f` 帧传输 + `a=a` 播放控制,合成类操作以 `ENOTSUPP:` 报告)、全部删除指定符(`d=a/i/n/c/p/q/x/y/z/r` 及大写形式,修复未知 `d=` 误触发全量删除的 bug);回复改用规范错误码(`ENOENT:`/`EINVAL:` 等)并回显 `p=`/`I=`,prompt 阶段的支持探测(`a=q`)不再被静默丢弃;修复零高图片在 release 构建下越界回绕导致的挂起/OOM;每图动画帧数与字节数设上限,防内存滥用
- **渲染**:`draw_image` 支持源矩形采样(Metal/wgpu 双后端);占位符渲染按行合批,无虚拟放置时零逐格开销;iTerm 协议传输的 GIF 开始播放(此前解码后被丢弃)
- **构建**:`iterm_images` 由 build.rs 强注 cfg 改为 Cargo default feature,Windows 行为保持不变(无图片)

## [v2026.07.25.1] — 2026-07-25

- **UI**:视图更新落空时的 panic 改为报出视图类型、实体 ID、目标窗口以及视图实际所在窗口,区分"真正的重入更新"与"跨窗口移动/窗口关闭后残留的视图";`ViewHandle::window_id` 回退到创建窗口时按视图打一次 warn 日志,使残留视图在崩溃前即可观测
- **文档 / 许可**:fork 新增 crate 声明 workspace license;迁移指南改为以 OpenWarp 为目标;README 补充下载章节并同步各语言翻译

## [v2026.07.21.2] — 2026-07-21

- **发布**:Linux oss 包名 `zap`/`zap-cli` 更名为 `openwarp`/`openwarp-cli`(deb/rpm/arch 包名、`/opt` 安装目录、`/usr/bin` 符号链接与包元数据同步更名),并修复 desktop 启动器 `Exec=openwarp` 指向不存在的 `/usr/bin/zap` 符号链接的问题

## [v2026.07.21.1] — 2026-07-21

- **发布**:Linux aarch64 CLI 交叉编译 strip 改为目标感知(优先 llvm-strip,回落 aarch64-linux-gnu-strip),修复 host `strip` 无法识别 aarch64 ELF 导致的发布中断

## [v2026.07.16.1] — 2026-07-16

- **UI**:修复输入框及提示建议视图跨窗口移动时的结构父子关系,避免子视图残留在旧窗口
- **安装**:README 补充 macOS Gatekeeper 隔离属性清理方法
- **发布**:Linux aarch64 CLI 交叉编译仅启用实际使用的 Deflate ZIP 后端,避免误链接 x86_64 `liblzma`

- **AI / BYOP**:port opencode `applyCaching`,启用 prompt caching;`write_to_long_running_shell_command` 在 line 模式下拒绝嵌入 LF;BYOP LRC monitor fallback 改走 silent subtask;`cancel_execution` 50ms 窗口内 sender 泄漏修复(#134 follow-up,#137)
- **云端剥离 Phase 1–2**:增加 `cloud-disabled` channel 谓词;清理 billing/pricing、referral/reward、cloud sharing dialog UI;退订 RTC UpdateManager;退役 notebook/folder sync queue
- **平台**:修复 Spotlight/Finder/Launchpad 启动 macOS 时的 panic;`run_shell_command` stdout 兜底回退至 command grid
- **基建**:`.gitattributes` 强制 LF;新增 stale bot 与 Claude Code GitHub workflow
- **编辑器**:代码/Markdown 查看器新增 15 种语言语法高亮(Dart、Zig、SCSS、R、Julia、OCaml、Erlang、Nix、Groovy、Solidity、GraphQL、Protobuf、Clojure、Elm、CMake)

## [v2026.05.06.preview] — 2026-05-06

- **AI**
  - 集成 DeepSeek CLI agent,提升 LSP 安装可靠性
  - LSP 改为全局 `enabled_lsp_servers` setting,移除 `/index` 命令与 codebase indexing runtime
  - `/plan` 真实复刻 Plan Mode(system prompt + 工具硬护栏)
  - Agent dynamic tool whitelist、`persist_conversations` setting、auto-approve 下 `ask_user_question` 始终询问
  - BYOP 支持 provider extra headers
- **修复**
  - `apply_file_diffs` schema 从 `const` 改为 `enum` 适配 Gemini
  - SSE 卡顿根因——genai gzip 默认关闭 + workflow 拆分
  - 无云端环境下计划文件夹笔记本立即创建
- **品牌**:logo 与图标改用白色背景;BYOP 模式隐藏 credits/billing UI

## [v2026.05.04.preview] — 2026-05-04

- **SSH Manager**:数据层 + 持久化 + keychain 落地;UI/UX 完整接入(面板 + 中央 Pane + 拖拽 + 折叠 + Connect + Command Palette)
- **AI**:区分模型"无建议"输出并完善提示系统;BYOP 历史多模态扩展到 PDF/audio,opencode 风格 ERROR 替换;UserQuery.context.images 全链路保活
- **UI**:标题栏搜索框可隐藏开关;键位设置编辑态与快捷键徽章对比度修复
- **i18n**:剩余主要界面固定文案汉化;`/model` 默认绑定 `alt-shift-/`
- **修复**:Anthropic adapter 默认带 1M context beta header;BYOP ToolCall 首帧即 emit 占位卡;OpenAI-strict provider 禁回传 `reasoning_content`
- **基建**:CI 修复 `.deb` 构建并启用 PR 测试

## [v2026.05.03.preview(.2/.3/.4)] — 2026-05-03

- **上游同步**:合入大批 warp-upstream commit(tab 跨窗口拖拽、shell 脚本识别、IME cursor、远程服务器初始化重构、SSH remote-server 自动升级、跨窗口 tab drag 等);建立 rerere + `zap-ours` 合并驱动;新增黑名单文档
- **AI / BYOP**:工具参数 type-mismatched 输出的 coerce 层;suspicious backslash 扫描收紧消除 ls/diff 误报
- **i18n**:中文国际化补齐(设置面板等)
- **网站**:GitHub 地址统一为 `zerx-lab/warp`;移动端横向溢出修复
- **修复**:Windows 任务栏 ICO 与上游格式对齐;NLD in terminal 默认 true 恢复中文输入自动入 AI

## [v2026.05.02.preview] — 2026-05-02

- **AI / BYOP**
  - 完成会话压缩闭环——`byop_compaction` 模块、settings 持久化、auto prune、overflow 透传,1:1 复刻 opencode
  - reasoning effort 从 provider settings 迁移到输入框 picker
  - 多模态附件能力接入 BYOP 路径
  - 本地 BYOP webfetch / websearch 与 Exa 集成
  - 按模型标识选择系统提示模板,新增多份模板
- **隐私 / 云端剥离**
  - 物理删 P4 易剥离死代码(anonymous_id / EXPERIMENT_ID_HEADER / settings 同步 / app_focus)
  - 切断闭源遥测、Sentry、anonymous_id、Settings 同步四条外发链路
  - 三个隐私开关默认值 true → false
  - `cloud_conversations` 两波清理(UI / 隐私 / FeatureFlag / AIClient / cargo feature)
- **重构**:移除 blocklist 人工智能响应评分及埋点;移除 `agent_attribution` 与 Oz changelog toggle
- **CI**:周构建改为正式发布并规范 tag

## [v2026.05.01.preview] — 2026-05-01

- **云端剥离**:物理删 6 个云端 LLM tool + child_agent + orchestration;物理删 share modal 三件套与 billing denied modal;website 换单色 logo
- **AI**
  - Workflow Autofill 接入 BYOP one-shot
  - BYOP LRC 后续轮持续注入上下文 + sanitize 强化 + 控制键 token
  - 聊天流增加远程登录会话提示与推理回传
  - genai 错误映射细化为 Stream / Other variants
  - chat stream adapter,修复 ToolCall None 处理
- **平台**:`warpui_core` 避免重复扫描系统字体;同步命令无条件禁用 pager,改用 `PAGER=cat` 保留真实退出码
- **网站**:全站组件与 i18n 重构,Tailwind 与全局样式同步

## [v2026.04.30.oss] — 2026-04-30

- **CI**:CHANNEL `preview` → `oss`,修 Windows / macOS 构建失败
- **重构**:删除 cloud_mode 残留代码与设置

## [v2026.04.30.preview] — 2026-04-30

Zap 社区分支首个预览版本。

- **品牌与定位**:Zap 改名 + logo 重制 + 社区分支 README
- **BYOP**
  - `async-openai` → `genai`,支持 5 种原生协议显式绑定
  - Providers 子页 + models.dev 数据源 + 快速添加搜索框
  - prompt 模板精简
- **去中心化清理**:移除 `UseComputer` / `RequestComputerUse` 工具、Drive `Create team` / `Join team` 入口、referral 相关代码
- **i18n**:Fluent 基础设施 + 12 个 settings_view 文件翻译;ai / features / teams 三页 i18n 补全
- **网站**:新增 BYOP 落地页(Astro + Tailwind, 中英双语);响应式优化
- **AI**:CJK 输入分类、reasoning 拆分、BYOP tool_call 诊断、LRC tag-in 合成虚拟 subagent + 浮窗 spawn 链路
- **CI**:Release 显式声明 `contents: write` 权限修 403

[Unreleased]: https://github.com/TranscriptionFactory/warp/compare/v2026.07.21.1...HEAD
[v2026.07.21.1]: https://github.com/TranscriptionFactory/warp/compare/v2026.07.16.1...v2026.07.21.1
[v2026.07.16.1]: https://github.com/TranscriptionFactory/warp/compare/v2026.05.06.preview...v2026.07.16.1
[v2026.05.06.preview]: https://github.com/TranscriptionFactory/warp/compare/v2026.05.04.preview...v2026.05.06.preview
[v2026.05.04.preview]: https://github.com/TranscriptionFactory/warp/compare/v2026.05.03.preview.4...v2026.05.04.preview
[v2026.05.03.preview(.2/.3/.4)]: https://github.com/TranscriptionFactory/warp/compare/v2026.05.02.preview...v2026.05.03.preview.4
[v2026.05.02.preview]: https://github.com/TranscriptionFactory/warp/compare/v2026.05.01.preview...v2026.05.02.preview
[v2026.05.01.preview]: https://github.com/TranscriptionFactory/warp/compare/v2026.04.30.oss...v2026.05.01.preview
[v2026.04.30.oss]: https://github.com/TranscriptionFactory/warp/compare/v2026.04.30.preview...v2026.04.30.oss
[v2026.04.30.preview]: https://github.com/TranscriptionFactory/warp/releases/tag/v2026.04.30.preview
