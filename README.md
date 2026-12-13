# Agent Atrium

Agent Atrium is a native Rust companion for AI agents running in your terminals. Each session gets a pixel-art character in a shared open room. Agents sit at the central desks while working and use the aisles to move between the desks and the corners. When an agent needs an answer, it heads to the coffee or tea area and its row moves to the top of the roster.

| State | Room area | What it means |
| --- | --- | --- |
| Working | Desks | Claude is responding, using tools, or preparing context. |
| Input | Tea / Coffee | Claude needs an answer or another user response. |
| Approval | Approval | A tool permission prompt needs a decision. |
| Idle | Idle | Claude is ready for a prompt. |
| Done | Done | The current turn finished. |
| Failed | Failed | Claude ended the turn with an API error. |
| Stopped | Stopped | The turn was interrupted or Claude paused at a usage limit. |
| Closed | Closed | The Claude session ended. |

Each area shows its count. The roster lists every session and puts requests for input, approvals, and failures first. Select a row to see the reason.

## Install on Windows

Download the Windows x64 Setup executable from [GitHub Releases](https://github.com/Rameez087/agent-atrium/releases). Run Setup once, then open **Agent Atrium** from the Start menu. Keep **Claude Code status integration** checked for live approval, input, failure, and interruption events. The Start menu shortcut opens the GUI without starting a terminal. Setup installs for the current user and registers Agent Atrium in **Settings → Apps → Installed apps**.

The separate command-line executable is available as `%LOCALAPPDATA%\Programs\Agent Commons\agent-commons.exe` with the default installation directory. To update, close Agent Atrium and run the new installer in the same directory. Your settings are stored separately from the installed program.

Setup is currently unsigned. Windows SmartScreen may warn about unfamiliar downloads. Published builds include a SHA-256 checksum alongside the installer.

## Illustrated rooms in 0.6.0

Press **T** and choose Sakura Dojo, Axolotl Lagoon or Ember Keep. The three rooms share six illustrated companions. **S** cycles appearances for a selected agent. The status strip counts the whole roster. Up to 29 characters fit in an illustrated room, and selecting an overflow row brings that agent into view. A question mark signals input, an exclamation mark signals approval, and an X signals failure.

The normal desktop renders at 1280×800. Start with `open --compact` for a 640×400 buffer and a smaller backdrop. The artwork uses a single decoded room cache. To reproduce the headless Linux renderer stress test, run `cargo test --release --lib --locked repeated_room_switches -- --ignored --nocapture`. Set BENCH_SCALE to 1 or 2 and BENCH_AGENTS to 50 or 500.

## Rooms and ambience

Press **T** or click the room name to open the eleven-room gallery beside the agent roster. Use the arrow keys to move, **Enter** to select, and **Esc** to close the gallery. All rooms share the same status areas and agent roster, with a different environment, cast, and soundscape.

Ember Keep is an original dark-fantasy hall with a glowing fire pit, cloaked characters, and drifting sparks.

![Ember Keep with 50 demo agents](screenshots/ember-keep.png)

[View the other ten rooms](screenshots/rooms.png)

Click a state heading in the desktop room to filter the roster, then click it again to reset. Counts include agents beyond the visible seats. Hover over a character or roster row for the longer name and activity. Illustrated rooms also show short nameplates. Activity uses the latest available event, with generic descriptions for unknown tools.

Sound starts off. Click or drag the volume bar and release to apply the percentage. The bracket keys adjust by five points. Play and Mute remember the last nonzero level. Press **A** or click **Sound**, then choose **Follow room**, **Campfire**, **Window rain**, **Wind**, **Forest birds**, **Running water**, **Room tone**, **Lo-fi**, **Fire + lo-fi**, or **Rain + lo-fi**. A fixed preset keeps playing when you change rooms. Press **V** to mute or unmute and use **[** and **]** to adjust the level. The local browser dashboard also has a sound picker and volume slider.

Recordings and music are bundled offline under CC0. See [Audio credits](assets/audio/CREDITS.md). Windows plays audio natively, and Linux and macOS desktop playback use FFplay when installed.

See the [room research and art direction](tasks/room-research.md) for the settings, inspiration, and review criteria.

## Run the 50-agent demo

Install [Rust](https://www.rust-lang.org/tools/install). On Windows use the stable MSVC toolchain and the Visual Studio C++ build tools. macOS needs Xcode Command Line Tools. On Debian or Ubuntu install `build-essential`, `pkg-config`, and `libx11-dev`. On Linux the window uses X11 or XWayland.

```sh
cargo install --path . --locked
agent-commons open --demo 50
```

Browse rooms with **T**, search with **/**, cycle status filters with **F**, and move through the roster with **Page Up** and **Page Down**. Click a sprite or a row to inspect it. **M** pauses walking and scenery motion. Start with `open --compact` for a 640×400 window or `open --still` for reduced motion.

## Fullscreen and terminal windows on Windows

Resize or maximize the dashboard with the window controls. Click **Fullscreen** or press **F11** to fill the current monitor. Press **F11** again, or **Esc**, to restore the previous window size and position.

Windows scans open terminal tabs at startup and roughly every six seconds. A distinct chat name matching exactly one terminal tab can link immediately. A selected agent shows **Linked** when a binding exists. Subagents use their parent session’s terminal. Double-click an agent or its roster row to bring its existing terminal window forward and select the tab. A unique tab title that matches the Claude chat name can be used immediately. For native Windows Claude sessions, Agent Atrium also checks the console attached to the Claude process. A distinct console title can identify a tab with a different name from the chat. For tabs with generic or duplicate titles, leave Agent Atrium open and use each local Claude chat as usual. It links a chat automatically after two prompt submissions observed in the same foreground tab. Existing Claude sessions can stay open. Agent Atrium reads only the session ID and submission time from Claude's prompt history for linking.

To link a quiet chat immediately, select it in Agent Atrium and press **L**. Switch to the terminal window, select the agent's tab, and leave it selected until the seven-second countdown ends. Automatically learned links can reopen after a dashboard restart while the same native Claude and terminal processes are still running.

Windows Terminal uses its accessibility tab identifiers. Warp uses its saved session layout and default **Ctrl+1** through **Ctrl+8** tab shortcuts. Enable session restoration in Warp. If Warp has multiple windows with the same size and position, move one so Agent Atrium can distinguish their saved layouts.

## Agent skins

Click an agent or its roster row. Press **S** or click **Skin** at the bottom of the roster to cycle through the looks.

| Skin | Accessory |
| --- | --- |
| Captain | Navy and ivory cap |
| Scout | Mint bandana |
| Scholar | Lilac glasses |
| Pilot | Amber goggles and coral scarf |
| Royal | Gold crown and purple mantle |

![Agent skins in Axolotl Lagoon](screenshots/agent-skins.png)

Each skin adds a high-contrast color beneath the sprite and a distinct shape in its roster row. Cycle back to **Original** to reset a skin. The live dashboard remembers each session’s look after a restart, a chat rename, or a theme switch. The demo starts with a mix of skins and keeps any edits for that demo run. The browser dashboard displays the current skins.

## Discover Claude Code sessions already open

Open the live dashboard while Claude Code is running in Warp, Windows Terminal, or another terminal. Agent Atrium reads the Claude data on the machine and follows sessions independently of which terminal launched them. Native Claude sessions with a live registry entry stay visible even when they go quiet. Claude versions without a live registry entry can be discovered from transcripts modified within the last 30 minutes. The scanner refreshes about every two seconds.

The dashboard checks both `~/.claude` and `CLAUDE_CONFIG_DIR`. To watch additional local Claude installations, set `AGENT_COMMONS_CLAUDE_DIRS` to a Windows semicolon-separated or Unix colon-separated list of Claude config folders, then launch Agent Atrium from that shell. You can include a WSL Claude folder, for example:

```powershell
$env:AGENT_COMMONS_CLAUDE_DIRS = '\\wsl.localhost\Ubuntu\home\your-linux-user\.claude'
.\agent-commons.exe open
```

Use a reachable mount for remote Claude transcripts, or run Agent Atrium on the remote machine. Mounted transcripts use recent activity because their processes belong to another host. The app does not open SSH connections or read terminal history.

Agent Atrium displays names you gave chats with Claude Code's `/rename` or a short ID for unnamed sessions. Transcript discovery can infer work, turn completion and explicit questions. Install the status integration for permission prompts and other events that may never appear in a transcript. Setup merges its handlers into the current Claude configuration without replacing your other hooks. If an already-open Claude terminal has not picked up the integration, review the configuration in Claude Code's `/hooks` menu. Prompt and response text stays out of Agent Atrium records.

## Track real agents

Start the live window with `agent-commons`. In each terminal, give the session a unique ID and an optional display name.

```sh
agent-commons run review --name "Release review" -- codex
agent-commons run docs --name "Documentation" -- claude
```

If Codex is installed through npm on Windows and the wrapper cannot find it, use `codex.cmd` as the program name. The subprocess uses the original terminal for its input and output. The wrapper reports process start, success, and failure for any command. To see individual turns, approvals, and delegated tasks, connect the CLI's lifecycle hooks.

1. Run `agent-commons hooks claude` or `agent-commons hooks codex` to print the provider-specific JSON.
2. Merge the events into your own `hooks` object. Claude Code accepts it in `~/.claude/settings.json`. Codex accepts it in `~/.codex/hooks.json`. Preserve any existing hooks and use a current CLI version that supports the listed events.
3. Make sure `agent-commons` is on the provider's PATH. Restart the agent. Use Codex's `/hooks` menu to review and trust the monitoring commands if prompted.

The hooks publish status metadata and leave approval decisions to you in the originating terminal. With hooks installed, unwrapped sessions also appear by workspace name. Hook support depends on the events emitted by each CLI. A generic subprocess needs explicit status updates to distinguish waiting from working.

```sh
agent-commons set review waiting --detail "Review the migration plan in the terminal"
agent-commons set review done --detail "Migration plan reviewed"
agent-commons forget review
```

Each ID owns one local status record. Unix systems use the platform's local user state folder, and Windows uses `%LOCALAPPDATA%\agent-commons`. Set `AGENT_COMMONS_DIR` to use a separate roster. Status records persist until forgotten and hold the latest state, display label, time, and optional parent and detail. If a session is killed without a shutdown event, its last state stays on the board until updated or forgotten.

## Optional browser view

```sh
agent-commons serve --demo 50
```

Open [http://127.0.0.1:8765](http://127.0.0.1:8765) for a read-only view with room snapshots and a live roster. Leave off `--demo 50` to use your local agent states. The desktop application runs independently and opens no listener.

## Rendering and verification

The desktop uses a software framebuffer (about 1 MiB compact or 4 MiB normal) and a 12 FPS cap. The operating system scales the window. On Linux x86-64, the older 0.5.0 release build used about 8 MiB of resident memory with 50 demo agents in a 1280×800 Xvfb window. This measured the app process and excluded Xvfb and the terminal agents. Footprints vary by operating system.

```sh
cargo test --locked
cargo build --release --locked
agent-commons snapshot dojo.png --demo 50
agent-commons snapshot office.png --theme office --demo 50
```

The source includes a Windows, macOS, and Linux build workflow. See [Pixel Agents](https://github.com/pixel-agents-hq/pixel-agents) for the original inspiration. Agent Atrium uses its own scene and character art.

MIT licensed.
