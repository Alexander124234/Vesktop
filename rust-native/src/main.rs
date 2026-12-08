/*
 * Vesktop Rust Preview
 * Copyright (c) 2026 Vesktop contributors
 * SPDX-License-Identifier: GPL-3.0-or-later
 */

mod autostart;
mod deep_link;
mod diagnostics;
mod media;
mod notifications;
mod phoenix;

use std::{fs, io::Write, path::PathBuf};

use media::{AudioLinkRequest, VenmicRuntime};
use serde_json::{Value, json};
use tauri::{
    AppHandle, Manager, WebviewUrl, WebviewWindow,
    menu::{Menu, MenuItem},
    tray::TrayIconBuilder,
    webview::{PermissionKind, PermissionResponse, WebviewWindowBuilder},
};
use tauri_plugin_opener::OpenerExt;
#[cfg(target_os = "linux")]
use tauri_runtime_cef::Cef;
use url::Url;
use std::sync::atomic::{AtomicBool, Ordering};

const DISCORD_APP_URL: &str = "https://discord.com/app";
const MAX_SETTINGS_BYTES: usize = 1024 * 1024;
const INIT_BRIDGE: &str = include_str!("../assets/bridge.js");
static TRAY_ENABLED: AtomicBool = AtomicBool::new(false);
static MINIMIZE_TO_TRAY: AtomicBool = AtomicBool::new(true);

fn settings_file(app: &AppHandle) -> Result<PathBuf, String> {
    let directory = app
        .path()
        .app_data_dir()
        .map_err(|error| format!("Could not resolve Vesktop data directory: {error}"))?;

    Ok(directory.join("settings.json"))
}

fn default_settings() -> Value {
    json!({
        "discordBranch": "stable",
        "hardwareAcceleration": true,
        "hardwareVideoAcceleration": false,
        "hardwareVideoEncoding": false,
        "nativeTitleBar": false,
        "staticTitle": false,
        "enableMenu": false,
        "enableShadow": true,
        "enableRoundedCorners": true,
        "tray": true,
        "minimizeToTray": true,
        "disableMinSize": false,
        "disableSmoothScroll": false,
        "appBadge": true,
        "openLinksWithElectron": false,
        "webRTCIPHandlingPolicy": "default",
    })
}

fn require_discord_main(window: &WebviewWindow) -> Result<(), String> {
    if window.label() == "main" {
        Ok(())
    } else {
        Err("This command is only available to the Discord WebView.".to_owned())
    }
}

#[tauri::command]
fn get_version(window: WebviewWindow) -> Result<String, String> {
    require_discord_main(&window)?;
    Ok(env!("CARGO_PKG_VERSION").to_owned())
}

#[tauri::command]
fn get_settings(app: AppHandle, window: WebviewWindow) -> Result<Value, String> {
    require_discord_main(&window)?;
    let path = settings_file(&app)?;

    match fs::read_to_string(&path) {
        Ok(contents) => {
            let value: Value = serde_json::from_str(&contents)
                .map_err(|error| format!("Settings file is invalid JSON: {error}"))?;

            if !value.is_object() {
                return Err("Settings file must contain a JSON object.".to_owned());
            }

            Ok(value)
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(default_settings()),
        Err(error) => Err(format!("Could not read settings: {error}")),
    }
}

#[tauri::command]
fn save_settings(app: AppHandle, window: WebviewWindow, settings: Value) -> Result<(), String> {
    require_discord_main(&window)?;
    if !settings.is_object() {
        return Err("Settings must be a JSON object.".to_owned());
    }

    let contents = serde_json::to_vec_pretty(&settings)
        .map_err(|error| format!("Could not encode settings: {error}"))?;

    if contents.len() > MAX_SETTINGS_BYTES {
        return Err("Settings exceed the 1 MiB safety limit.".to_owned());
    }

    let path = settings_file(&app)?;
    let parent = path
        .parent()
        .ok_or_else(|| "Settings path has no parent directory.".to_owned())?;

    fs::create_dir_all(parent)
        .map_err(|error| format!("Could not create settings directory: {error}"))?;

    let mut temporary = tempfile::NamedTempFile::new_in(parent)
        .map_err(|error| format!("Could not create temporary settings file: {error}"))?;

    temporary
        .write_all(&contents)
        .map_err(|error| format!("Could not write settings: {error}"))?;

    temporary
        .persist(&path)
        .map_err(|error| format!("Could not replace settings file: {}", error.error))?;

    Ok(())
}

#[tauri::command]
fn minimize_window(window: WebviewWindow) -> Result<(), String> {
    require_discord_main(&window)?;
    window.minimize().map_err(|error| error.to_string())
}

#[tauri::command]
fn toggle_maximize_window(window: WebviewWindow) -> Result<(), String> {
    require_discord_main(&window)?;
    if window.is_maximized().map_err(|error| error.to_string())? {
        window.unmaximize().map_err(|error| error.to_string())
    } else {
        window.maximize().map_err(|error| error.to_string())
    }
}

#[tauri::command]
fn close_window(window: WebviewWindow) -> Result<(), String> {
    require_discord_main(&window)?;
    window.close().map_err(|error| error.to_string())
}

#[tauri::command]
fn focus_window(window: WebviewWindow) -> Result<(), String> {
    require_discord_main(&window)?;
    window.set_focus().map_err(|error| error.to_string())
}


fn require_native_settings(window: &WebviewWindow) -> Result<(), String> {
    if window.label() == "native-settings" {
        Ok(())
    } else {
        Err("This native command is only available from Vesktop's local settings window.".to_owned())
    }
}

#[tauri::command]
fn get_autostart_enabled(window: WebviewWindow) -> Result<bool, String> {
    require_native_settings(&window)?;
    Ok(autostart::is_enabled())
}

#[tauri::command]
fn set_autostart_enabled(window: WebviewWindow, enabled: bool) -> Result<(), String> {
    require_native_settings(&window)?;
    autostart::set_enabled(enabled)
}

#[tauri::command]
fn show_native_notification(window: WebviewWindow, title: String, body: String) -> Result<(), String> {
    require_native_settings(&window)?;
    notifications::show(&title, &body)
}

#[tauri::command]
fn get_diagnostics(app: AppHandle, window: WebviewWindow) -> Result<Value, String> {
    require_native_settings(&window)?;
    Ok(diagnostics::collect(&app))
}

fn init_tray<R: tauri::Runtime>(app: &tauri::App<R>) -> Result<(), Box<dyn std::error::Error>> {
    let open = MenuItem::with_id(app, "open", "Open Vesktop", true, None::<&str>)?;
    let settings = MenuItem::with_id(app, "native-settings", "Native Settings", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "Quit Vesktop", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&open, &settings, &quit])?;

    let mut builder = TrayIconBuilder::new()
        .menu(&menu)
        .tooltip("Vesktop")
        .on_menu_event(|app, event| match event.id().as_ref() {
            "open" => {
                if let Some(window) = app.get_webview_window("main") {
                    let _ = window.show();
                    let _ = window.set_focus();
                }
            }
            "native-settings" => {
                if let Some(window) = app.get_webview_window("native-settings") {
                    let _ = window.show();
                    let _ = window.set_focus();
                } else {
                    let _ = WebviewWindowBuilder::new(
                        app,
                        "native-settings",
                        WebviewUrl::App("native-settings.html".into())
                    )
                    .title("Vesktop Native Settings")
                    .inner_size(760.0, 620.0)
                    .min_inner_size(600.0, 480.0)
                    .build();
                }
            }
            "quit" => app.exit(0),
            _ => {}
        });

    if let Some(icon) = app.default_window_icon() {
        builder = builder.icon(icon.clone());
    }

    let tray = builder.build(app)?;
    // Keep the tray handle alive for the lifetime of the application.
    app.manage(tray);
    TRAY_ENABLED.store(true, Ordering::Release);
    Ok(())
}

#[tauri::command]
fn open_external_url(app: AppHandle, window: WebviewWindow, url: String) -> Result<(), String> {
    require_discord_main(&window)?;
    let parsed = Url::parse(&url).map_err(|error| format!("Invalid URL: {error}"))?;

    if !matches!(parsed.scheme(), "https" | "http" | "mailto") {
        return Err("Only HTTP, HTTPS, and mailto links can be opened externally.".to_owned());
    }

    app.opener()
        .open_url(parsed.as_str(), None::<&str>)
        .map_err(|error| format!("Could not open external link: {error}"))
}

#[tauri::command]
async fn media_list_audio_sources(
    app: AppHandle,
    window: WebviewWindow,
    granular: Option<bool>,
) -> Result<media::AudioSourcesResponse, String> {
    require_discord_main(&window)?;
    media::list_audio_sources(app, granular.unwrap_or(false)).await
}

#[tauri::command]
async fn media_start_audio_routing(
    app: AppHandle,
    window: WebviewWindow,
    request: AudioLinkRequest,
) -> Result<(), String> {
    require_discord_main(&window)?;
    media::start_audio_routing(app, request).await
}

#[tauri::command]
async fn media_unmute_audio_routing(app: AppHandle, window: WebviewWindow) -> Result<(), String> {
    require_discord_main(&window)?;
    media::unmute_audio_routing(app).await
}

#[tauri::command]
async fn media_stop_audio_routing(app: AppHandle, window: WebviewWindow) -> Result<(), String> {
    require_discord_main(&window)?;
    media::stop_audio_routing(app).await
}

fn is_discord_navigation(url: &Url) -> bool {
    if url.scheme() != "https" {
        return false;
    }

    let Some(host) = url.host_str() else {
        return false;
    };

    let host = host.to_ascii_lowercase();
    host == "discord.com"
        || host.ends_with(".discord.com")
        || host == "discordapp.com"
        || host.ends_with(".discordapp.com")
        || host == "discord.gg"
        || host.ends_with(".discord.gg")
        || host == "discord.new"
        || host.ends_with(".discord.new")
}

fn deep_link_target(args: &[String]) -> Option<Url> {
    deep_link::url_from_args(args)
        .and_then(|raw| deep_link::parse(&raw))
        .and_then(|target| deep_link::web_url(&target))
}

fn navigate_to_deep_link(window: &WebviewWindow, args: &[String]) {
    let Some(url) = deep_link_target(args) else {
        return;
    };

    if let Ok(encoded_url) = serde_json::to_string(url.as_str()) {
        let script = format!("window.location.assign({encoded_url});");
        if let Err(error) = window.eval(&script) {
            eprintln!("[Vesktop Rust] Could not open Discord deep link: {error}");
        }
    }
}

#[cfg_attr(target_os = "linux", tauri_runtime_cef::cef_entry_point)]
fn main() {
    // Windows uses Tauri/Wry with the installed Microsoft Edge WebView2 Runtime.
    // Linux keeps CEF because WebKitGTK is not a reliable Discord call runtime.
    let builder = tauri::Builder::default();

    #[cfg(target_os = "linux")]
    let builder = builder.runtime(
        Cef::default()
            // Keep Chromium's real Chrome/platform UA tokens and add Vesktop's product
            // token. Replacing the whole UA would make browser feature detection fail.
            .user_agent_product(format!("Vesktop/{}", env!("CARGO_PKG_VERSION")))
            // Discord should remain signed in when the app is restarted.
            .persist_session_cookies(true),
    );

    // Tauri 3 requires an explicit runtime. Windows uses WebView2 through Wry;
    // macOS uses WKWebView. Linux continues to use the CEF runtime above.
    #[cfg(not(target_os = "linux"))]
    let builder = builder.runtime(tauri_runtime_wry::Wry::default());

    let app = builder
        .manage(VenmicRuntime::default())
        .manage(phoenix::Runtime::default())
        .plugin(tauri_plugin_single_instance::init(|app, args, _cwd| {
            if let Some(window) = app.get_webview_window("main") {
                navigate_to_deep_link(&window, &args);
                let _ = window.show();
                let _ = window.set_focus();
            }
        }))
        .plugin(tauri_plugin_opener::init())
        .on_permission_request(|_webview, kind| {
            match kind {
                // Keep display capture under the embedded browser's native picker.
                // Do not auto-grant the entire desktop from the app callback.
                PermissionKind::DisplayCapture => PermissionResponse::Default,
                // Let Chromium ask the user for microphone/camera permission.
                PermissionKind::Camera | PermissionKind::Microphone => PermissionResponse::Default,
                // Leave unrelated permissions to Chromium's normal policy.
                _ => PermissionResponse::Default,
            }
        })
        .invoke_handler(tauri::generate_handler![
            get_version,
            get_settings,
            save_settings,
            minimize_window,
            toggle_maximize_window,
            close_window,
            focus_window,
            open_external_url,
            media_list_audio_sources,
            media_start_audio_routing,
            media_unmute_audio_routing,
            media_stop_audio_routing,
            get_autostart_enabled,
            set_autostart_enabled,
            show_native_notification,
            get_diagnostics,
            phoenix::connect,
            phoenix::get_guilds,
            phoenix::disconnect
        ])
        .setup(|app| {
            let opener_handle = app.handle().clone();

            let settings = get_settings(app.handle().clone()).unwrap_or_else(|_| default_settings());
            let tray_enabled = settings.get("tray").and_then(Value::as_bool).unwrap_or(true);
            let minimize_to_tray = settings.get("minimizeToTray").and_then(Value::as_bool).unwrap_or(true);
            MINIMIZE_TO_TRAY.store(minimize_to_tray, Ordering::Release);
            if tray_enabled {
                init_tray(app)?;
            }

            #[cfg(any(target_os = "linux", target_os = "windows"))]
            if let Err(error) = deep_link::register_protocol() {
                eprintln!("[Vesktop Rust] Could not register the discord:// protocol: {error}");
            }

            let args = std::env::args().collect::<Vec<_>>();
            let initial_deep_link = deep_link::initial_url(&args);
            let start_minimized = args.iter().any(|arg| arg == "--start-minimized") && initial_deep_link.is_none();
            let discord_url = initial_deep_link
                .unwrap_or_else(|| Url::parse(DISCORD_APP_URL).expect("DISCORD_APP_URL is valid"));

            WebviewWindowBuilder::new(app, "main", WebviewUrl::External(discord_url))
                .title("Vesktop")
                .visible(!start_minimized)
                .inner_size(1280.0, 800.0)
                .min_inner_size(940.0, 500.0)
                .initialization_script(INIT_BRIDGE)
                .on_navigation(move |url| {
                    if is_discord_navigation(url) {
                        return true;
                    }

                    if matches!(url.scheme(), "https" | "http" | "mailto") {
                        let _ = opener_handle.opener().open_url(url.as_str(), None::<&str>);
                    }

                    false
                })
                .build()?;

            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("Vesktop webview runtime failed to build");

    #[cfg(feature = "phoenix-native-foundation")]
    {
        phoenix_base::perf::start();
        phoenix_base::perf::mark("vesktop_runtime_started");
        phoenix_base::memory::init();
    }

    app.run(|app_handle, event| {
        if let tauri::RunEvent::WindowEvent { label, event, .. } = event {
            match event {
                tauri::WindowEvent::CloseRequested { api, .. }
                    if TRAY_ENABLED.load(Ordering::Acquire)
                        && ((label == "main" && MINIMIZE_TO_TRAY.load(Ordering::Acquire)) || label == "native-settings") =>
                {
                    api.prevent_close();
                    if let Some(window) = app_handle.get_webview_window(&label) {
                        let _ = window.hide();
                    }
                }
                tauri::WindowEvent::Focused(false) if label == "main" => {
                    #[cfg(feature = "phoenix-native-foundation")]
                    phoenix_base::memory::release_soon();
                }
                _ => {}
            }
        }
    });
}
