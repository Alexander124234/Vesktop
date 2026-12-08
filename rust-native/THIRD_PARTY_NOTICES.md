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
No Phoenix GPUI UI, REST client, gateway, authentication, or voice implementation is included
in this first integration.
