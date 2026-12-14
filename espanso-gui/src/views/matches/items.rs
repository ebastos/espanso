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

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use espanso_config::edit::MatchEntryRef;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MatchKey {
    pub file: PathBuf,
    pub index: usize,
}

#[derive(Debug, Clone)]
pub struct MatchItem {
    pub entry: MatchEntryRef,
    pub file_name: String,
    pub is_package: bool,
    pub triggers_display: Vec<String>,
    pub regex_display: Option<String>,
    pub preview_line: String,
    pub has_conflict: bool,
    pub conflict_files: Vec<String>,
    pub search_blob: String,
}

impl MatchItem {
    #[must_use]
    pub fn key(&self) -> MatchKey {
        MatchKey {
            file: self.entry.file.clone(),
            index: self.entry.index,
        }
    }

    #[must_use]
    pub fn matches_query(&self, query_lower: &str) -> bool {
        query_lower.is_empty() || self.search_blob.contains(query_lower)
    }
}

pub fn build_match_item(
    entry: MatchEntryRef,
    file_name: String,
    is_package: bool,
    conflict_map: &BTreeMap<String, Vec<PathBuf>>,
    match_dir: &Path,
) -> MatchItem {
    let parsed = &entry.parsed;
    let triggers_display = if let Some(trigger) = &parsed.trigger {
        vec![trigger.clone()]
    } else if let Some(triggers) = &parsed.triggers {
        triggers.clone()
    } else {
        Vec::new()
    };

    let mut conflict_files_set = BTreeSet::new();
    for trig in &triggers_display {
        if let Some(locations) = conflict_map.get(trig) {
            for loc in locations.iter().filter(|loc| *loc != &entry.file) {
                let other_name = loc
                    .strip_prefix(match_dir)
                    .unwrap_or(loc)
                    .to_string_lossy()
                    .replace('\\', "/");
                conflict_files_set.insert(other_name);
            }
        }
    }
    let conflict_files: Vec<String> = conflict_files_set.into_iter().collect();

    let raw_preview = parsed
        .label
        .as_deref()
        .or(parsed.replace.as_deref())
        .or(parsed.markdown.as_deref())
        .or(parsed.html.as_deref())
        .or(parsed.form.as_deref())
        .or(parsed.image_path.as_deref())
        .unwrap_or("(empty match)");
    let preview_line = single_line_truncate(raw_preview, 72);
    let regex_display = parsed.regex.clone();

    let search_blob = {
        let mut parts: Vec<&str> = triggers_display.iter().map(String::as_str).collect();
        if let Some(terms) = &parsed.search_terms {
            parts.extend(terms.iter().map(String::as_str));
        }
        for opt in [
            &parsed.regex,
            &parsed.label,
            &parsed.replace,
            &parsed.markdown,
            &parsed.html,
            &parsed.form,
            &parsed.image_path,
        ]
        .into_iter()
        .flatten()
        {
            parts.push(opt.as_str());
        }
        parts.push(preview_line.as_str());
        parts.push(file_name.as_str());
        parts.join(" ").to_lowercase()
    };

    MatchItem {
        entry,
        file_name,
        is_package,
        triggers_display,
        regex_display,
        preview_line,
        has_conflict: !conflict_files.is_empty(),
        conflict_files,
        search_blob,
    }
}

fn single_line_truncate(input: &str, max_chars: usize) -> String {
    let single: String = input
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .collect::<Vec<_>>()
        .join(" ");
    let mut chars = single.chars();
    let truncated: String = chars.by_ref().take(max_chars).collect();
    if chars.next().is_some() {
        format!("{truncated}...")
    } else if truncated.is_empty() {
        "(empty)".to_string()
    } else {
        truncated
    }
}
