/*
 * Vesktop Rust Preview
 * Copyright (c) 2026 Vesktop contributors
 * SPDX-License-Identifier: GPL-3.0-or-later
 */

use serde_json::{Value, json};
use tauri::{AppHandle, Manager};

use crate::autostart;

pub fn collect(app: &AppHandle) -> Value {
    let webview_runtime = if cfg!(target_os = "linux") {
        "CEF"
    } else if cfg!(target_os = "windows") {
        "WebView2"
    } else if cfg!(target_os = "macos") {
        "WKWebView"
    } else {
        "Tauri Wry"
    };

    json!({
        "version": env!("CARGO_PKG_VERSION"),
        "os": std::env::consts::OS,
        "architecture": std::env::consts::ARCH,
        "webviewRuntime": webview_runtime,
        "processId": std::process::id(),
        "appDataDirectoryAvailable": app.path().app_data_dir().is_ok(),
        "autostartEnabled": autostart::is_enabled(),
        "phoenixFoundationCompiled": cfg!(feature = "phoenix-native-foundation"),
        "phoenixBackendCompiled": cfg!(feature = "phoenix-native-backend"),
        "phoenixVoiceCompiled": cfg!(feature = "phoenix-native-voice"),
        "note": "Diagnostics intentionally omit Discord tokens, cookies, message content, and account identifiers."
    })
}
