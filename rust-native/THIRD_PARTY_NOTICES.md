# Third-party notices

## Discord Phoenix deep-link implementation

This Vesktop preview adapts the Discord URL parsing and routing-target conversion from
[Discord Phoenix](https://github.com/RoxasYTB/project-phoenix), specifically
`crates/phoenix-desktop/src/deeplink/mod.rs`.

- Upstream revision: `e52c6942a48b27ec3ee45df7bcbd21fe5f80a288`
- Upstream copyright: Copyright (c) 2026 Discord Phoenix contributors
- License selected for this adaptation: MIT
- License text: [licenses/PHOENIX-MIT.txt](licenses/PHOENIX-MIT.txt)

The implementation was adapted to Vesktop's Tauri window and uses the same Discord URL
families while translating accepted links to a `https://discord.com/` URL before navigation.
The Phoenix GPUI UI is not included. The REST client and Gateway are now optional Cargo
dependencies behind `phoenix-native-backend`, with a Tauri adapter in `rust-native/src/phoenix.rs`.
The voice crate is an optional dependency behind `phoenix-native-voice`, but its media pipeline
is not yet connected to Discord's WebView tracks.


## Additional Project Phoenix-derived components

The Linux autostart desktop-entry quoting in `rust-native/src/autostart.rs` is adapted from
`crates/phoenix-desktop/src/autostart.rs` at the same upstream revision. Its attribution and
the selected MIT license above also apply to that adapted portion.

Optional Cargo dependencies `phoenix-api`, `phoenix-base`, and `phoenix-voice` are fetched
from Project Phoenix revision `e52c6942a48b27ec3ee45df7bcbd21fe5f80a288`. Those upstream
crates declare dual licensing under MIT OR Apache-2.0; see the upstream repository's
[MIT](https://github.com/RoxasYTB/project-phoenix/blob/main/LICENSE-MIT) and
[Apache-2.0](https://github.com/RoxasYTB/project-phoenix/blob/main/LICENSE-APACHE) license texts.
