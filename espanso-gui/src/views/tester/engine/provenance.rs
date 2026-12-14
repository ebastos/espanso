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

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;

use espanso_config::config::{Config, ConfigStore};
use espanso_config::edit::load_match_entries;
use espanso_config::matches::{Match, MatchCause, MatchEffect};

use super::ProfileOption;

pub(crate) fn build_ordered_configs(
    config_store: &dyn ConfigStore,
) -> Vec<(ProfileOption, Arc<dyn Config>)> {
    let default_cfg = config_store.default();
    let default_id = default_cfg.id();

    let mut custom_cfgs: Vec<Arc<dyn Config>> = config_store
        .configs()
        .into_iter()
        .filter(|cfg| cfg.id() != default_id)
        .collect();
    custom_cfgs.sort_by(|a, b| {
        format_profile_label(a.label(), false)
            .to_lowercase()
            .cmp(&format_profile_label(b.label(), false).to_lowercase())
            .then_with(|| a.label().cmp(b.label()))
    });

    let mut ordered = Vec::with_capacity(1 + custom_cfgs.len());
    ordered.push((
        ProfileOption {
            id: 0,
            label: format_profile_label(default_cfg.label(), true),
        },
        default_cfg,
    ));

    for (idx, cfg) in custom_cfgs.into_iter().enumerate() {
        ordered.push((
            ProfileOption {
                id: i32::try_from(idx + 1).unwrap_or(i32::MAX),
                label: format_profile_label(cfg.label(), false),
            },
            cfg,
        ));
    }

    ordered
}

fn format_profile_label(raw_label: &str, is_default: bool) -> String {
    let display = if raw_label.contains('/') || raw_label.contains('\\') {
        Path::new(raw_label)
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or(raw_label)
    } else {
        raw_label
    };

    if is_default {
        if display.eq_ignore_ascii_case("default.yml")
            || display.eq_ignore_ascii_case("default.yaml")
            || display.eq_ignore_ascii_case("default")
        {
            format!("Default ({display})")
        } else {
            format!("{display} (Default)")
        }
    } else {
        display.to_string()
    }
}

pub(crate) fn select_profile(
    ordered_configs: &[(ProfileOption, Arc<dyn Config>)],
    profile_id: Option<i32>,
) -> (ProfileOption, Arc<dyn Config>) {
    if let Some(id) = profile_id {
        if let Some((opt, cfg)) = ordered_configs.iter().find(|(opt, _)| opt.id == id) {
            return (opt.clone(), Arc::clone(cfg));
        }
        if let Some((opt, cfg)) = ordered_configs.iter().find(|(_, cfg)| cfg.id() == id) {
            return (opt.clone(), Arc::clone(cfg));
        }
    }

    ordered_configs
        .first()
        .map(|(opt, cfg)| (opt.clone(), Arc::clone(cfg)))
        .expect("default config must exist")
}

pub(crate) fn build_file_index(
    config_dir: &Path,
    packages_dir: &Path,
    config_store: &dyn ConfigStore,
) -> BTreeMap<String, String> {
    let mut index = BTreeMap::new();
    let mut paths: Vec<String> = config_store.get_all_match_paths().into_iter().collect();
    paths.sort();

    for path_str in paths {
        let path = Path::new(&path_str);
        let file_label = format_match_file_label(config_dir, packages_dir, path, &path_str);

        if let Ok(entries) = load_match_entries(path) {
            for entry in entries {
                let parsed = &entry.parsed;
                let effect_key = parsed
                    .replace
                    .as_deref()
                    .or(parsed.markdown.as_deref())
                    .or(parsed.html.as_deref())
                    .or(parsed.form.as_deref())
                    .or(parsed.image_path.as_deref())
                    .unwrap_or("");

                if let Some(trigger) = &parsed.trigger {
                    index
                        .entry(format!("T:{trigger}:{effect_key}"))
                        .or_insert_with(|| file_label.clone());
                }
                if let Some(triggers) = &parsed.triggers {
                    for trigger in triggers {
                        index
                            .entry(format!("T:{trigger}:{effect_key}"))
                            .or_insert_with(|| file_label.clone());
                    }
                }
                if let Some(regex) = &parsed.regex {
                    index
                        .entry(format!("R:{regex}:{effect_key}"))
                        .or_insert_with(|| file_label.clone());
                }
            }
        }
    }
    index
}

pub(crate) fn format_match_file_label(
    config_dir: &Path,
    packages_dir: &Path,
    path: &Path,
    fallback: &str,
) -> String {
    let match_dir = config_dir.join("match");
    let canonical_path = path.canonicalize().ok();

    let strip = |base: &Path| -> Option<String> {
        let rel = path.strip_prefix(base).ok().or_else(|| {
            let canon_base = base.canonicalize().ok()?;
            canonical_path.as_deref()?.strip_prefix(&canon_base).ok()
        })?;
        let s = rel.to_str()?;
        (!s.is_empty()).then(|| s.replace('\\', "/"))
    };

    if let Some(rel) = strip(&match_dir) {
        return rel;
    }
    if let Some(rel) = strip(packages_dir) {
        return format!("packages/{rel}");
    }
    if let Some(rel) = strip(config_dir) {
        return rel;
    }

    path.file_name()
        .and_then(|n| n.to_str())
        .unwrap_or(fallback)
        .to_string()
}

fn resolve_file_for_match<'a>(
    m: &Match,
    file_index: &'a BTreeMap<String, String>,
) -> Option<&'a str> {
    let effect_key = match &m.effect {
        MatchEffect::Text(text) => text.replace.as_str(),
        MatchEffect::Image(img) => img.path.as_str(),
        MatchEffect::None => "",
    };

    let lookup_prefix = |prefix: &str| -> Option<&'a str> {
        file_index
            .range(prefix.to_string()..)
            .take_while(|(k, _)| k.starts_with(prefix))
            .map(|(_, file)| file.as_str())
            .next()
    };

    match &m.cause {
        MatchCause::Trigger(cause) => {
            for trigger in &cause.triggers {
                if let Some(file) = file_index.get(&format!("T:{trigger}:{effect_key}")) {
                    return Some(file.as_str());
                }
                if let Some(file) = lookup_prefix(&format!("T:{trigger}:")) {
                    return Some(file);
                }
            }
            None
        }
        MatchCause::Regex(cause) => file_index
            .get(&format!("R:{}:{effect_key}", cause.regex))
            .map(String::as_str)
            .or_else(|| lookup_prefix(&format!("R:{}:", cause.regex))),
        MatchCause::None => None,
    }
}

pub(crate) fn format_source_hint(m: &Match, file_index: &BTreeMap<String, String>) -> String {
    let kind = match &m.cause {
        MatchCause::Trigger(c) => {
            if c.left_word && c.right_word {
                "Word trigger"
            } else if c.left_word {
                "Left-word trigger"
            } else if c.right_word {
                "Right-word trigger"
            } else {
                "Trigger"
            }
        }
        MatchCause::Regex(c) => {
            return match resolve_file_for_match(m, file_index) {
                Some(file) => format!("Regex /{}/ · {file}", c.regex),
                None => format!("Regex /{}/", c.regex),
            };
        }
        MatchCause::None => "Match",
    };

    match resolve_file_for_match(m, file_index) {
        Some(file) => format!("{kind} · {file}"),
        None => format!("{kind} ({})", m.cause.long_description()),
    }
}
