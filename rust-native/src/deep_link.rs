/*
 * Adapted from Discord Phoenix:
 * https://github.com/RoxasYTB/project-phoenix
 * Upstream revision: e52c6942a48b27ec3ee45df7bcbd21fe5f80a288
 *
 * Copyright (c) 2026 Discord Phoenix contributors
 * SPDX-License-Identifier: MIT
 *
 * See licenses/PHOENIX-MIT.txt and THIRD_PARTY_NOTICES.md.
 */

#[cfg(target_os = "linux")]
use std::path::{Path, PathBuf};
#[cfg(any(target_os = "linux", target_os = "windows"))]
use std::process::Command;

use url::Url;

pub const PROTOCOL: &str = "discord";

const WEB_HOSTS: [&str; 6] = [
    "discord.com",
    "www.discord.com",
    "ptb.discord.com",
    "canary.discord.com",
    "discordapp.com",
    "www.discordapp.com",
];
const INVITE_HOSTS: [&str; 2] = ["discord.gg", "www.discord.gg"];
const TEMPLATE_HOSTS: [&str; 2] = ["discord.new", "www.discord.new"];

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Target {
    Invite {
        code: String,
        event: Option<String>,
    },
    Template {
        code: String,
    },
    Channel {
        guild: Option<String>,
        channel: Option<String>,
        message: Option<String>,
    },
    Other(String),
}

fn snowflake(value: &str) -> Option<String> {
    value
        .parse::<u64>()
        .ok()
        .filter(|id| *id > 0)
        .map(|id| id.to_string())
}

fn decoded_path_parts(path: &str) -> Vec<String> {
    path.split('/')
        .filter(|part| !part.is_empty())
        .map(|part| {
            percent_encoding::percent_decode_str(part)
                .decode_utf8_lossy()
                .into_owned()
        })
        .collect()
}

fn route(path: &str, event: Option<String>) -> Target {
    let parts = decoded_path_parts(path);
    let parts = parts.iter().map(String::as_str).collect::<Vec<_>>();

    match parts.as_slice() {
        ["invite" | "invite-proxy", code, ..] => Target::Invite {
            code: (*code).to_owned(),
            event,
        },
        ["template", code, ..] => Target::Template {
            code: (*code).to_owned(),
        },
        ["channels", guild, rest @ ..] => {
            let guild_id = if *guild == "@me" {
                None
            } else if let Some(id) = snowflake(guild) {
                Some(id)
            } else {
                return Target::Other(path.to_owned());
            };

            // Thread links use the parent channel followed by /threads/<thread>.
            // Route to the thread itself, matching Phoenix's desktop behavior.
            let rest = match rest {
                [parent, "threads", thread, tail @ ..]
                    if snowflake(parent).is_some() && snowflake(thread).is_some() =>
                {
                    let mut routed = vec![*thread];
                    routed.extend_from_slice(tail);
                    routed
                }
                _ => rest.to_vec(),
            };

            let channel_id = rest.first().and_then(|id| snowflake(id));
            let message_id = channel_id
                .as_ref()
                .and_then(|_| rest.get(1).and_then(|id| snowflake(id)));

            Target::Channel {
                guild: guild_id,
                channel: channel_id,
                message: message_id,
            }
        }
        _ => Target::Other(format!("/{}", parts.join("/"))),
    }
}

pub fn parse(input: &str) -> Option<Target> {
    let url = Url::parse(input.trim()).ok()?;
    let host = url.host_str().unwrap_or_default().to_ascii_lowercase();
    let event = url
        .query_pairs()
        .find(|(key, _)| key == "event")
        .and_then(|(_, value)| snowflake(&value));

    match url.scheme() {
        PROTOCOL => Some(route(url.path(), event)),
        "http" | "https" if INVITE_HOSTS.contains(&host.as_str()) => {
            let code = decoded_path_parts(url.path()).into_iter().next()?;
            Some(Target::Invite { code, event })
        }
        "http" | "https" if TEMPLATE_HOSTS.contains(&host.as_str()) => {
            let code = decoded_path_parts(url.path()).into_iter().next()?;
            Some(Target::Template { code })
        }
        "http" | "https" if WEB_HOSTS.contains(&host.as_str()) => {
            match route(url.path(), event) {
                Target::Other(_) => None,
                target => Some(target),
            }
        }
        _ => None,
    }
}

pub fn web_url(target: &Target) -> Option<Url> {
    let mut url = Url::parse("https://discord.com/").ok()?;

    {
        let mut segments = url.path_segments_mut().ok()?;
        segments.clear();

        match target {
            Target::Invite { code, .. } => {
                segments.push("invite");
                segments.push(code);
            }
            Target::Template { code } => {
                segments.push("template");
                segments.push(code);
            }
            Target::Channel {
                guild,
                channel,
                message,
            } => {
                segments.push("channels");
                segments.push(guild.as_deref().unwrap_or("@me"));
                if let Some(channel) = channel {
                    segments.push(channel);
                }
                if let Some(message) = message {
                    segments.push(message);
                }
            }
            Target::Other(_) => return None,
        }
    }

    if let Target::Invite {
        event: Some(event),
        ..
    } = target
    {
        url.query_pairs_mut().append_pair("event", event);
    }

    Some(url)
}

pub fn url_from_args(args: &[String]) -> Option<String> {
    if let Some(option_at) = args.iter().position(|arg| arg == "--url") {
        if let Some(separator_at) = args.iter().position(|arg| arg == "--") {
            if separator_at >= option_at {
                return args.get(separator_at + 1).cloned();
            }
        }
    }

    let prefix = format!("{PROTOCOL}://");
    args.iter()
        .find(|arg| arg.to_ascii_lowercase().starts_with(&prefix))
        .cloned()
}

pub fn initial_url(args: &[String]) -> Option<Url> {
    let raw = url_from_args(args)?;
    let target = parse(&raw)?;
    web_url(&target)
}

#[cfg(target_os = "windows")]
pub fn register_protocol() -> Result<(), String> {
    let executable = std::env::current_exe().map_err(|error| error.to_string())?;
    let executable = executable.to_string_lossy().into_owned();
    let key = format!(r"HKCU\Software\Classes\{PROTOCOL}");
    let icon = format!("\"{executable}\",0");
    let command = format!("\"{executable}\" --url -- \"%1\"");

    let values = [
        (key.clone(), None, "URL:Discord Protocol".to_owned()),
        (key.clone(), Some("URL Protocol"), String::new()),
        (format!("{key}\\DefaultIcon"), None, icon),
        (
            format!("{key}\\shell\\open\\command"),
            None,
            command,
        ),
    ];

    for (registry_key, value_name, data) in values {
        let mut command = Command::new("reg.exe");
        command.args(["add", &registry_key, "/f"]);

        if let Some(name) = value_name {
            command.args(["/v", name]);
        } else {
            command.arg("/ve");
        }

        let status = command
            .args(["/d", &data])
            .status()
            .map_err(|error| format!("Could not update {registry_key}: {error}"))?;

        if !status.success() {
            return Err(format!("Windows registry refused to register {registry_key}."));
        }
    }

    Ok(())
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
fn data_home() -> Option<PathBuf> {
    std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
        .or_else(|| std::env::var_os("HOME").map(PathBuf::from).map(|home| home.join(".local/share")))
}

#[cfg(target_os = "linux")]
pub fn register_protocol() -> Result<(), String> {
    let executable = std::env::current_exe().map_err(|error| error.to_string())?;
    let applications = data_home()
        .ok_or_else(|| "Could not resolve the XDG data directory.".to_owned())?
        .join("applications");
    std::fs::create_dir_all(&applications)
        .map_err(|error| format!("Could not create {}: {error}", applications.display()))?;

    let desktop_file = applications.join("vesktop-rust.desktop");
    let temporary_file = applications.join(".vesktop-rust.desktop.tmp");
    let entry = format!(
        "[Desktop Entry]\nType=Application\nName=Vesktop\nNoDisplay=true\nTerminal=false\nExec={} --url -- %u\nMimeType=x-scheme-handler/discord;\n",
        desktop_exec_arg(&executable)
    );

    std::fs::write(&temporary_file, entry)
        .map_err(|error| format!("Could not write the Discord protocol entry: {error}"))?;
    std::fs::rename(&temporary_file, &desktop_file)
        .map_err(|error| format!("Could not install the Discord protocol entry: {error}"))?;

    let status = Command::new("xdg-mime")
        .args([
            "default",
            "vesktop-rust.desktop",
            "x-scheme-handler/discord",
        ])
        .status()
        .map_err(|error| format!("Could not run xdg-mime: {error}"))?;

    if !status.success() {
        return Err("xdg-mime could not register the discord:// handler.".to_owned());
    }

    Ok(())
}

#[cfg(target_os = "macos")]
pub fn register_protocol() -> Result<(), String> {
    Err(
        "The discord URL scheme must be declared in the macOS app bundle's Info.plist."
            .to_owned(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn channel(
        guild: Option<&str>,
        channel: Option<&str>,
        message: Option<&str>,
    ) -> Target {
        Target::Channel {
            guild: guild.map(str::to_owned),
            channel: channel.map(str::to_owned),
            message: message.map(str::to_owned),
        }
    }

    #[test]
    fn protocol_links_parse_channels_messages_and_threads() {
        assert_eq!(
            parse("discord://-/channels/1369382919948210248/1574797385463496724"),
            Some(channel(
                Some("1369382919948210248"),
                Some("1574797385463496724"),
                None
            ))
        );
        assert_eq!(
            parse("discord:///channels/1/2/3"),
            Some(channel(Some("1"), Some("2"), Some("3")))
        );
        assert_eq!(
            parse("discord://app/channels/@me/42"),
            Some(channel(None, Some("42"), None))
        );
        assert_eq!(
            parse("discord://-/channels/@me"),
            Some(channel(None, None, None))
        );
        assert_eq!(
            parse("https://discord.com/channels/1/2/threads/3/4"),
            Some(channel(Some("1"), Some("3"), Some("4")))
        );
    }

    #[test]
    fn invites_and_templates_are_restricted_to_discord_domains() {
        assert_eq!(
            parse("https://discord.gg/cS8CHeVv"),
            Some(Target::Invite {
                code: "cS8CHeVv".into(),
                event: None
            })
        );
        assert_eq!(
            parse("https://discord.gg/ev?event=77"),
            Some(Target::Invite {
                code: "ev".into(),
                event: Some("77".into())
            })
        );
        assert_eq!(
            parse("https://discord.com/invite/abc-1"),
            Some(Target::Invite {
                code: "abc-1".into(),
                event: None
            })
        );
        assert_eq!(
            parse("https://discord.new/hgM48av5Q69A"),
            Some(Target::Template {
                code: "hgM48av5Q69A".into()
            })
        );
        assert_eq!(parse("https://evil.example/channels/1/2"), None);
        assert_eq!(parse("https://discord.com/app"), None);
        assert_eq!(parse("not a URL"), None);
    }

    #[test]
    fn parsed_targets_become_safe_discord_web_urls() {
        let target = parse("discord://-/channels/1/2/3").unwrap();
        assert_eq!(
            web_url(&target).unwrap().as_str(),
            "https://discord.com/channels/1/2/3"
        );

        let target = parse("https://discord.gg/abc?event=77").unwrap();
        assert_eq!(
            web_url(&target).unwrap().as_str(),
            "https://discord.com/invite/abc?event=77"
        );

        assert!(web_url(&Target::Other("/settings".into())).is_none());
    }

    #[test]
    fn launch_arguments_support_url_separator_and_direct_protocol_argument() {
        let args = [
            "vesktop-rust.exe".to_owned(),
            "--url".to_owned(),
            "--".to_owned(),
            "discord://-/channels/1/2".to_owned(),
        ];
        assert_eq!(
            url_from_args(&args).as_deref(),
            Some("discord://-/channels/1/2")
        );

        let args = ["discord://-/invite/abc".to_owned()];
        assert_eq!(
            url_from_args(&args).as_deref(),
            Some("discord://-/invite/abc")
        );
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn desktop_exec_argument_quotes_special_characters() {
        assert_eq!(
            desktop_exec_arg(Path::new("/home/a user/Vesktop % test")),
            "\"/home/a user/Vesktop %% test\""
        );
    }
}
