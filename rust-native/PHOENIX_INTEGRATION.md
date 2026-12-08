# Project Phoenix integration

Vesktop is using selected pieces of [Project Phoenix](https://github.com/RoxasYTB/project-phoenix) as a source of native Rust capabilities while preserving the Discord WebView and Vencord. Phoenix itself is a separate native GPUI Discord client. Importing its complete GPUI application would replace the WebView and would not preserve Vencord's DOM/Webpack plugin model.

## Upstream and licensing

- Upstream repository: https://github.com/RoxasYTB/project-phoenix
- Pinned source revision: `e52c6942a48b27ec3ee45df7bcbd21fe5f80a288`
- Phoenix is dual-licensed MIT OR Apache-2.0.
- Adapted deep-link and desktop-entry logic is attributed in [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md). The selected MIT license text is in [licenses/PHOENIX-MIT.txt](licenses/PHOENIX-MIT.txt).
- Optional Phoenix Cargo dependencies are pinned to the same revision so upstream changes cannot silently alter Vesktop's native runtime.

## Architecture

There are two separate layers:

1. **Vesktop WebView mode (default):** Discord's official web app remains the UI and session owner. Vencord's browser-side injection remains the extension layer. The Tauri host provides desktop behavior, window control, screen-share options and the OS integration.
2. **Phoenix native backend mode (opt-in):** The Phoenix REST client and Gateway can be started explicitly from the trusted local native settings window. This creates a separate Discord session and is never started automatically.

The Phoenix native settings page is packaged locally at `webview/native-settings.html`. It has its own Tauri capability. The remote Discord page can call only the limited commands required for its settings, window controls, external links and screen-share bridge. Privileged local settings and Phoenix backend commands verify that the invoking window is labelled `native-settings`.

## Component status

| Phoenix component | Intended Vesktop use | Current status |
|---|---|---|
| `phoenix-desktop/deeplink` | Discord protocol, channel/message links, invites and templates | Adapted; Windows and Linux protocol registration |
| `phoenix-desktop/tray` | Native tray menu, Open, Native Settings, Quit and close-to-tray | Tauri tray adapter; tray handle retained by app |
| `phoenix-desktop/autostart` | Launch at login on Windows, Linux and macOS | Adapted with per-platform startup entries |
| `phoenix-desktop/notify` | Native OS notifications | Tauri/notify-rust adapter and test action; Phoenix's message-aware notification rules are not yet ported |
| `phoenix-desktop/diagnostics` | Runtime and platform diagnostics | Privacy-conscious local report; omits credentials and message data |
| `phoenix-desktop/updater` | Check, download, install and roll back updates | Planned |
| `phoenix-desktop/keymap` / `keybinds` | Global shortcuts, push-to-talk and navigation | Planned |
| `phoenix-desktop/streamer` | Detect streaming apps and manage streamer mode | Planned |
| `phoenix-api` | REST, authentication helpers, models and Gateway | Optional Tauri adapter; explicit connection, currently Linux-only |
| `phoenix-backend` | Typed state/event contract between UI and Discord | Architecture adapted as a Tauri command/event boundary; GPUI-bound crate not linked |
| `phoenix-voice` | RTP, DAVE, Opus, voice/video and capture | Optional dependency only; not connected to Discord's WebView media tracks |
| `phoenix-base` | Startup timings, performance marks and memory trimming | Optional `phoenix-native-foundation` feature |
| `phoenix-model` | Snowflake IDs, users, messages, guild and channel models | Used transitively through `phoenix-api`; native UI does not consume models yet |
| `phoenix-media` | Attachment/media cache, image decoding and media helpers | Candidate for a future native media layer |
| `phoenix-text` | Markdown, mentions and formatting helpers | Candidate; Discord WebView remains the message renderer |
| `phoenix-theme` / `phoenix-i18n` | Shared design tokens and translations for native settings | Candidate for expanding the local settings UI |
| `phoenix-actions` | Guarded actions and reusable action semantics | Candidate for a native command layer |
| `phoenix-automation` | Local automation | Not enabled; would require separate permission and opt-in design |

## Build features

The ordinary preview remains the default:

```powershell
cargo run --manifest-path rust-native/Cargo.toml
```

Optional Phoenix features:

```powershell
# Phoenix performance marks and memory utilities
cargo run --manifest-path rust-native/Cargo.toml --features phoenix-native-foundation

# Explicit Phoenix REST + Gateway adapter
cargo run --manifest-path rust-native/Cargo.toml --features phoenix-native-backend

# Pull in Phoenix voice/audio dependencies for integration work
cargo check --manifest-path rust-native/Cargo.toml --features phoenix-native-voice
```

The native REST/Gateway adapter is currently **Linux-only**. The pinned upstream `ClientProperties::current()` and REST request headers still identify the client as Linux. On Windows and macOS the command returns an explicit unsupported-platform error instead of sending incorrect platform identity. Making Phoenix's API layer platform-aware is a prerequisite to enabling it there.

## Backend adapter

`rust-native/src/phoenix.rs` adapts the independent Phoenix REST client and Gateway to Tauri commands. It:

- Validates a supplied token with a REST `get_me` request.
- Keeps the token in memory only; it is not written to Vesktop settings, diagnostics or logs.
- Opens a Gateway only after explicit user action from the local settings page.
- Exposes a small current-user identity and a guild-list request.
- Emits gateway event type names only to the local settings window. It does not serialize event payloads, which can contain private message bodies and user data.
- Shuts down the old gateway when a replacement session is installed or the user disconnects.

This is an integration spike, not yet a replacement data source for Discord's WebView. It intentionally does not start in the background or duplicate the user's session automatically.

## Voice integration boundary

Phoenix's voice stack is a real transport implementation, not a drop-in replacement for browser WebRTC. Linking the crate is only the first step. A working Vesktop integration still needs a UI/session bridge for voice-state and voice-server updates, DAVE key state, codec negotiation, audio capture/playback, camera tracks, screen capture and incoming video. Until those pieces are implemented and tested against real calls, Vesktop continues to use Discord's WebView WebRTC stack.

## Validation

The Rust-native workflow checks formatting, the default app, the optional REST/Gateway feature, and Windows WebView2 compilation. Linux also needs the CEF toolchain and its binary download. The last known CEF CI attempt failed in the upstream downloader because a response exceeded its 10 MiB JSON reader limit; a successful build of this expanded branch has not yet been verified.

