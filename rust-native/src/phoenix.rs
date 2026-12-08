/*
 * Vesktop Rust Preview
 * Copyright (c) 2026 Vesktop contributors
 * SPDX-License-Identifier: GPL-3.0-or-later
 *
 * Adapter boundary for Project Phoenix's API and gateway crates.
 * Upstream source: https://github.com/RoxasYTB/project-phoenix
 * Reviewed revision: e52c6942a48b27ec3ee45df7bcbd21fe5f80a288
 */

use serde_json::{Value, json};
use tauri::{Emitter, State, WebviewWindow};

#[derive(Default)]
pub struct Runtime {
    #[cfg(feature = "phoenix-native-backend")]
    inner: std::sync::Mutex<Option<Session>>,
}

#[cfg(feature = "phoenix-native-backend")]
struct Session {
    rest: phoenix_api::RestClient,
    gateway: phoenix_api::GatewayHandle,
}

#[cfg(feature = "phoenix-native-backend")]
fn gateway_event_type(event: &phoenix_api::GatewayEvent) -> &'static str {
    use phoenix_api::GatewayEvent;
    match event {
        GatewayEvent::Connected { .. } => "connected",
        GatewayEvent::HeartbeatAck { .. } => "heartbeat_ack",
        GatewayEvent::Disconnected { .. } => "disconnected",
        GatewayEvent::Reconnecting { .. } => "reconnecting",
        GatewayEvent::SessionReset => "session_reset",
        GatewayEvent::Fatal { .. } => "fatal",
        GatewayEvent::Ready(_) => "ready",
        GatewayEvent::ReadySupplemental(_) => "ready_supplemental",
        GatewayEvent::Resumed => "resumed",
        GatewayEvent::UserUpdate(_) => "user_update",
        GatewayEvent::GuildCreate(_) => "guild_create",
        GatewayEvent::GuildUpdate(_) => "guild_update",
        GatewayEvent::GuildDelete(_) => "guild_delete",
        GatewayEvent::ChannelCreate(_) => "channel_create",
        GatewayEvent::ChannelUpdate(_) => "channel_update",
        GatewayEvent::ChannelDelete(_) => "channel_delete",
        GatewayEvent::ThreadCreate(_) => "thread_create",
        GatewayEvent::ThreadUpdate(_) => "thread_update",
        GatewayEvent::ThreadDelete(_) => "thread_delete",
        GatewayEvent::MessageCreate(_) => "message_create",
        GatewayEvent::MessageUpdate(_) => "message_update",
        GatewayEvent::MessageDelete(_) => "message_delete",
        GatewayEvent::MessageDeleteBulk(_) => "message_delete_bulk",
        GatewayEvent::MessageReactionAdd(_) => "message_reaction_add",
        GatewayEvent::MessageReactionRemove(_) => "message_reaction_remove",
        GatewayEvent::TypingStart(_) => "typing_start",
        GatewayEvent::PresenceUpdate(_) => "presence_update",
        GatewayEvent::RelationshipAdd(_) => "relationship_add",
        GatewayEvent::RelationshipRemove(_) => "relationship_remove",
        GatewayEvent::VoiceStateUpdate(_) => "voice_state_update",
        GatewayEvent::VoiceServerUpdate(_) => "voice_server_update",
        GatewayEvent::SoundboardSounds(_) => "soundboard_sounds",
        GatewayEvent::SoundboardSoundUpsert(_) => "soundboard_sound_upsert",
        GatewayEvent::SoundboardSoundDelete(_) => "soundboard_sound_delete",
        GatewayEvent::VoiceChannelEffectSend(_) => "voice_channel_effect_send",
        GatewayEvent::StreamCreate(_) => "stream_create",
        GatewayEvent::StreamUpdate(_) => "stream_update",
        GatewayEvent::StreamServerUpdate(_) => "stream_server_update",
        GatewayEvent::StreamDelete(_) => "stream_delete",
        GatewayEvent::PassiveUpdate(_) => "passive_update",
        GatewayEvent::ChannelUnreads { .. } => "channel_unreads",
        GatewayEvent::VoiceStateUpdateBatch(_) => "voice_state_update_batch",
        GatewayEvent::PresencesReplace(_) => "presences_replace",
        GatewayEvent::PresencesReset { .. } => "presences_reset",
        GatewayEvent::DeletedEntityIds(_) => "deleted_entity_ids",
        GatewayEvent::StateUpdate(_) => "state_update",
        GatewayEvent::LastMessages(_) => "last_messages",
        GatewayEvent::ChannelMemberCountUpdate(_) => "channel_member_count_update",
        GatewayEvent::ForumUnreads(_) => "forum_unreads",
        GatewayEvent::PollVoteAddMany(_) => "poll_vote_add_many",
        GatewayEvent::Unknown { .. } => "unknown",
        _ => "other",
    }
}

fn require_native_settings(window: &WebviewWindow) -> Result<(), String> {
    if window.label() == "native-settings" {
        Ok(())
    } else {
        Err("Phoenix backend access is restricted to Vesktop's local settings window.".to_owned())
    }
}

#[tauri::command]
pub async fn connect(window: WebviewWindow, runtime: State<'_, Runtime>, token: String) -> Result<Value, String> {
    require_native_settings(&window)?;

    #[cfg(not(feature = "phoenix-native-backend"))]
    {
        let _ = (window, runtime, token);
        Err("The Phoenix native backend is not included in this build. Rebuild with --features phoenix-native-backend.".to_owned())
    }

    #[cfg(all(feature = "phoenix-native-backend", not(target_os = "linux")))]
    {
        let _ = (window, runtime, token);
        Err("The pinned Phoenix REST client currently hard-codes Linux client properties and request headers. Native REST/gateway mode is Linux-only until the upstream API layer is made platform-aware.".to_owned())
    }

    #[cfg(all(feature = "phoenix-native-backend", target_os = "linux"))]
    {
        let token = token.trim().to_owned();
        if token.is_empty() {
            return Err("A Discord session token is required.".to_owned());
        }

        // Validate the supplied credential before opening a native gateway session.
        // The token is never written to Vesktop settings or returned to JavaScript.
        let properties = phoenix_api::ClientProperties::current();
        let rest = phoenix_api::RestClient::new(token.clone(), properties.clone());
        let user = rest.get_me().await.map_err(|error| format!("Phoenix REST authentication failed: {error}"))?;

        let mut config = phoenix_api::GatewayConfig::new(token);
        config.properties = properties;
        let (gateway, mut events) = phoenix_api::Gateway::spawn(config);

        let event_window = window.clone();
        tauri::async_runtime::spawn(async move {
            while let Some(event) = events.recv().await {
                // Send only an event kind. Never stringify gateway payloads: they can contain
                // private message bodies and user data.
                let _ = event_window.emit("vesktop:phoenix-gateway", json!({ "type": gateway_event_type(&event) }));
            }
        });

        let mut slot = runtime.inner.lock().map_err(|_| "Phoenix backend state is unavailable.".to_owned())?;
        if let Some(old) = slot.take() {
            old.gateway.shutdown();
        }
        *slot = Some(Session { rest, gateway });

        Ok(json!({
            "id": user.id.to_string(),
            "username": user.username,
            "globalName": user.global_name
        }))
    }
}

#[tauri::command]
pub async fn get_guilds(window: WebviewWindow, runtime: State<'_, Runtime>) -> Result<Value, String> {
    require_native_settings(&window)?;

    #[cfg(not(feature = "phoenix-native-backend"))]
    {
        let _ = (window, runtime);
        Err("The Phoenix native backend is not included in this build. Rebuild with --features phoenix-native-backend.".to_owned())
    }

    #[cfg(feature = "phoenix-native-backend")]
    {
        let rest = {
            let slot = runtime.inner.lock().map_err(|_| "Phoenix backend state is unavailable.".to_owned())?;
            slot.as_ref().map(|session| session.rest.clone())
                .ok_or_else(|| "Phoenix is not connected.".to_owned())?
        };
        let guilds = rest.get_guilds().await.map_err(|error| format!("Could not load Discord servers: {error}"))?;
        serde_json::to_value(guilds).map_err(|error| format!("Could not serialize server list: {error}"))
    }
}

#[tauri::command]
pub fn disconnect(window: WebviewWindow, runtime: State<'_, Runtime>) -> Result<(), String> {
    require_native_settings(&window)?;

    #[cfg(not(feature = "phoenix-native-backend"))]
    {
        let _ = (window, runtime);
        Ok(())
    }

    #[cfg(feature = "phoenix-native-backend")]
    {
        let mut slot = runtime.inner.lock().map_err(|_| "Phoenix backend state is unavailable.".to_owned())?;
        if let Some(session) = slot.take() {
            session.gateway.shutdown();
        }
        Ok(())
    }
}
