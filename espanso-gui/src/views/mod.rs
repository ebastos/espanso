/*
 * This file is part of espanso.
 *
 * Copyright (C) 2019-2026 Federico Terzi and the espanso contributors
 *
 * espanso is free software: you can redistribute it and/or modify
 * it under the terms of the GNU General Public License as published by
 * the Free Software Foundation, either version 3 of the License, or
 * (at your option) any later version.
 *
 * espanso is distributed in the hope that it will be useful,
 * but WITHOUT ANY WARRANTY; without even the implied warranty of
 * MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE.  See the
 * GNU General Public License for more details.
 *
 * You should have received a copy of the GNU General Public License
 * along with espanso.  If not, see <https://www.gnu.org/licenses/>.
 */

pub mod common;
pub mod logs;
pub mod matches;
pub mod packages;
pub mod raw_yaml;
pub mod settings;
pub mod status_bar;
pub mod tester;
pub mod widgets;

use std::path::Path;

/// Validates and normalizes a new match/profile YAML filename across platforms.
pub(crate) fn sanitize_new_yaml_filename(raw: &str, example: &str) -> Result<String, String> {
    if raw.chars().any(|c| c == '\0' || c.is_control()) {
        return Err("File name cannot contain control or null characters.".to_string());
    }
    if raw.ends_with(' ') {
        return Err("File name cannot end with a space.".to_string());
    }

    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err("File name cannot be empty.".to_string());
    }
    if trimmed == "."
        || trimmed.starts_with('.')
        || trimmed.ends_with('.')
        || trimmed.contains("..")
        || trimmed.contains('/')
        || trimmed.contains('\\')
        || trimmed
            .chars()
            .any(|c| matches!(c, ':' | '*' | '?' | '"' | '<' | '>' | '|'))
    {
        return Err(format!(
            "Enter a plain file name (e.g., {example}) without path separators or reserved characters."
        ));
    }

    let candidate = if Path::new(trimmed)
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("yml") || ext.eq_ignore_ascii_case("yaml"))
    {
        trimmed.to_string()
    } else {
        format!("{trimmed}.yml")
    };

    if candidate.ends_with('.') {
        return Err("File name cannot end with a period.".to_string());
    }

    let stem = Path::new(&candidate)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("");
    if stem.is_empty()
        || stem.ends_with(' ')
        || stem.ends_with('.')
        || is_windows_reserved_stem(stem)
    {
        return Err("Invalid or reserved file name.".to_string());
    }

    if Path::new(&candidate).file_name().and_then(|n| n.to_str()) != Some(candidate.as_str()) {
        return Err("Invalid file name.".to_string());
    }

    Ok(candidate)
}

fn is_windows_reserved_stem(stem: &str) -> bool {
    let upper = stem.to_ascii_uppercase();
    matches!(
        upper.as_str(),
        "CON"
            | "PRN"
            | "AUX"
            | "NUL"
            | "COM1"
            | "COM2"
            | "COM3"
            | "COM4"
            | "COM5"
            | "COM6"
            | "COM7"
            | "COM8"
            | "COM9"
            | "LPT1"
            | "LPT2"
            | "LPT3"
            | "LPT4"
            | "LPT5"
            | "LPT6"
            | "LPT7"
            | "LPT8"
            | "LPT9"
    )
}
