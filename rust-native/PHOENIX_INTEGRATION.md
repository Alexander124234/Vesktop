# Project Phoenix integration plan

Vesktop is retaining its Discord WebView and Vencord compatibility. Project Phoenix is a
separate native GPUI Discord client with its own REST/gateway backend and voice implementation.
Replacing the WebView with Phoenix's GPUI app would be a different product and would not
preserve Vencord's DOM/Webpack plugin model.

## Upstream

- Repository: https://github.com/RoxasYTB/project-phoenix
- Inspected revision: `e52c6942a48b27ec3ee45df7bcbd21fe5f80a288`
- Upstream is dual-licensed MIT OR Apache-2.0. Adapted code in this branch selects MIT;
  see [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).

## Integration boundary

Use Phoenix as a source of small, isolated native-client modules and design patterns, not as
a second Discord UI running beside Vesktop.

### First integration

- Adapt `phoenix-desktop/src/deeplink/mod.rs` URL parsing and target extraction.
- Register the `discord://` protocol on Windows and Linux.
- Route accepted channel, message, invite, and template links into the existing Discord WebView.
- Keep external or unsupported URLs out of the internal navigation path.

### Next candidates

1. Port Phoenix autostart behavior behind a Vesktop-owned settings command, with platform-specific
   implementations and tests.
2. Port the platform-neutral portions of Phoenix's desktop notifications and diagnostics.
3. Evaluate Phoenix voice transport as a separate experiment only after comparing DAVE, codec,
   capture, and device behavior with the existing browser WebRTC stack.

## What is deliberately not imported yet

- `phoenix-app`, GPUI components, and Phoenix's native screen tree: these replace the web
  renderer and would not run Vencord's existing UI patches.
- `phoenix-backend` and `phoenix-api`: they own an independent user-account login, REST client,
  and gateway connection. Running that alongside Discord's own web session would duplicate
  authentication and realtime traffic without providing a proven benefit to the current shell.
- `phoenix-voice`: a real native voice engine is a possible future direction, but it is not a
  drop-in replacement for WebRTC. It must be integrated with the existing UI and tested for
  DAVE, codec negotiation, camera, screen share, and audio-device behavior.

This keeps every integration incremental and reversible, and avoids pulling Phoenix's full
38-crate application into Vesktop just to reuse one desktop feature.


## Desktop commands

The native shell exposes a separate local `native-settings.html` window for enabling/disabling
autostart, testing native notifications, viewing a privacy-conscious diagnostics snapshot and
optionally starting the Phoenix REST/gateway adapter. The remote Discord WebView is restricted
to its own settings, window-control, external-link and screen-share bridge commands; native
settings and backend commands check the invoking window label before running. Autostart writes
platform-specific startup entries and launches Vesktop normally at sign-in. The tray menu has
Open, Native Settings and Quit actions. The tray handle is retained by the app, and close-to-tray
is only enabled when the tray itself was successfully created.

## Backend contract

The Phoenix backend crate itself is GPUI-coupled, so the Tauri shell does not link its GPUI app
types. Instead, `rust-native/src/phoenix.rs` adapts the lower-level Phoenix REST client and
Gateway into Tauri commands/events. It returns a minimal current-user identity, exposes a guild
list, and sends gateway event *types only* to the WebView. It does not serialize gateway debug
payloads because message events may contain private content.


## Platform boundary

The pinned Phoenix `ClientProperties::current()` and REST request header implementation still
identifies the client as Linux. For that reason, the Tauri Phoenix REST/gateway connect command is
currently enabled only on Linux. On Windows and macOS it returns an explicit error until the
upstream platform identity and request headers are made platform-aware. Vesktop's WebView,
native tray, autostart, notifications, deep links and local settings window remain separate from
that restriction.
