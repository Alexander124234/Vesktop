/*
 * Vesktop Rust Preview
 * Copyright (c) 2026 Vesktop contributors
 * SPDX-License-Identifier: GPL-3.0-or-later
 */

pub fn show(title: &str, body: &str) -> Result<(), String> {
    let title = title.trim();
    let body = body.trim();
    if title.is_empty() {
        return Err("Notification title cannot be empty.".to_owned());
    }

    notify_rust::Notification::new()
        .summary(title)
        .body(body)
        .show()
        .map(|_| ())
        .map_err(|error| format!("Could not show desktop notification: {error}"))
}
