/*
 * Vesktop Rust Preview
 * Copyright (c) 2026 Vesktop contributors
 * SPDX-License-Identifier: GPL-3.0-or-later
 *
 * Linux desktop-entry quoting is adapted from Discord Phoenix:
 * https://github.com/RoxasYTB/project-phoenix
 */

use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
};

#[cfg(target_os = "macos")]
const APP_ID: &str = "dev.vencord.vesktop.rust";
#[cfg(target_os = "windows")]
const WINDOWS_VALUE: &str = "VesktopRust";

fn current_executable() -> Result<PathBuf, String> {
    std::env::current_exe().map_err(|error| format!("Could not resolve Vesktop executable: {error}"))
}

fn atomic_write(path: &Path, contents: &str) -> Result<(), String> {
    let parent = path.parent().ok_or_else(|| "Autostart path has no parent directory.".to_owned())?;
    fs::create_dir_all(parent).map_err(|error| format!("Could not create autostart directory: {error}"))?;

    let mut temporary = tempfile::NamedTempFile::new_in(parent)
        .map_err(|error| format!("Could not create temporary autostart file: {error}"))?;
    temporary.write_all(contents.as_bytes())
        .map_err(|error| format!("Could not write autostart file: {error}"))?;
    temporary.persist(path)
        .map_err(|error| format!("Could not install autostart file: {}", error.error))?;
    Ok(())
}

#[cfg(target_os = "linux")]
fn autostart_dir() -> Option<PathBuf> {
    std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
        .or_else(|| std::env::var_os("HOME").map(PathBuf::from).map(|home| home.join(".config")))
        .map(|config| config.join("autostart"))
}

#[cfg(target_os = "linux")]
fn desktop_exec_arg(executable: &Path) -> String {
    let value = executable.to_string_lossy();
    let mut result = String::from("\"");
    for character in value.chars() {
        if matches!(character, '"' | '\\' | '$' | '`') {
            result.push('\\');
        }
        if character == '%' {
            result.push_str("%%");
        } else {
            result.push(character);
        }
    }
    result.push('"');
    result
}

#[cfg(target_os = "linux")]
fn linux_entry(executable: &Path) -> String {
    format!(
        "[Desktop Entry]\nType=Application\nName=Vesktop\nComment=Discord desktop client\nExec={} --start-minimized\nTerminal=false\nStartupNotify=false\nX-GNOME-Autostart-enabled=true\n",
        desktop_exec_arg(executable)
    )
}

#[cfg(target_os = "linux")]
pub fn is_enabled() -> bool {
    autostart_dir().is_some_and(|dir| dir.join("vesktop-rust.desktop").is_file())
}

#[cfg(target_os = "linux")]
pub fn set_enabled(enabled: bool) -> Result<(), String> {
    let dir = autostart_dir().ok_or_else(|| "Could not resolve XDG config directory.".to_owned())?;
    let path = dir.join("vesktop-rust.desktop");
    if enabled {
        atomic_write(&path, &linux_entry(&current_executable()?))
    } else {
        match fs::remove_file(path) {
            Ok(()) => Ok(()),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(error) => Err(format!("Could not remove autostart entry: {error}")),
        }
    }
}

#[cfg(target_os = "windows")]
pub fn is_enabled() -> bool {
    use std::process::Command;
    Command::new("reg.exe")
        .args(["query", r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run", "/v", WINDOWS_VALUE])
        .output()
        .is_ok_and(|output| output.status.success())
}

#[cfg(target_os = "windows")]
pub fn set_enabled(enabled: bool) -> Result<(), String> {
    use std::process::Command;

    let key = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";
    let mut command = Command::new("reg.exe");
    if enabled {
        let executable = current_executable()?;
        let value = format!("\"{}\" --start-minimized", executable.display());
        command.args(["add", key, "/v", WINDOWS_VALUE, "/t", "REG_SZ", "/d", &value, "/f"]);
    } else {
        if !is_enabled() {
            return Ok(());
        }
        command.args(["delete", key, "/v", WINDOWS_VALUE, "/f"]);
    }

    let output = command.output().map_err(|error| format!("Could not update Windows autostart: {error}"))?;
    if output.status.success() {
        Ok(())
    } else {
        Err(format!("Windows rejected the autostart change: {}", String::from_utf8_lossy(&output.stderr).trim()))
    }
}

#[cfg(target_os = "macos")]
fn launch_agent_path() -> Option<PathBuf> {
    std::env::var_os("HOME")
        .map(PathBuf::from)
        .map(|home| home.join("Library/LaunchAgents").join(format!("{APP_ID}.plist")))
}

#[cfg(target_os = "macos")]
fn xml_escape(value: &str) -> String {
    value.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;').replace('"', "&quot;").replace(''', "&apos;")
}

#[cfg(target_os = "macos")]
pub fn is_enabled() -> bool {
    launch_agent_path().is_some_and(|path| path.is_file())
}

#[cfg(target_os = "macos")]
pub fn set_enabled(enabled: bool) -> Result<(), String> {
    let path = launch_agent_path().ok_or_else(|| "Could not resolve the macOS home directory.".to_owned())?;
    if !enabled {
        return match fs::remove_file(path) {
            Ok(()) => Ok(()),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(error) => Err(format!("Could not remove LaunchAgent: {error}")),
        };
    }

    let executable = xml_escape(&current_executable()?.to_string_lossy());
    let plist = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n<plist version=\"1.0\"><dict>\n<key>Label</key><string>{APP_ID}</string>\n<key>ProgramArguments</key><array><string>{executable}</string><string>--start-minimized</string></array>\n<key>RunAtLoad</key><true/>\n<key>ProcessType</key><string>Interactive</string>\n</dict></plist>\n"
    );
    atomic_write(&path, &plist)
}

#[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
pub fn is_enabled() -> bool {
    false
}

#[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
pub fn set_enabled(_: bool) -> Result<(), String> {
    Err("Autostart is not supported on this platform.".to_owned())
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use super::*;

    #[test]
    fn desktop_entry_quotes_paths_and_escapes_percent() {
        let entry = linux_entry(Path::new("/home/a user/Vesktop % build"));
        assert!(entry.contains("Exec=\"/home/a user/Vesktop %% build\" --start-minimized\n"));
        assert!(entry.contains("X-GNOME-Autostart-enabled=true"));
    }

    #[test]
    fn percent_and_shell_metacharacters_are_escaped() {
        let path = Path::new("/tmp/a \"b\" $c `d` %");
        let arg = desktop_exec_arg(path);
        assert!(arg.starts_with('"') && arg.ends_with('"'));
        assert!(arg.contains("%%"));
        assert!(arg.contains("\\\""));
        assert!(arg.contains("\\$"));
        assert!(arg.contains("\\`"));
    }
}
