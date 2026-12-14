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

use std::path::{Path, PathBuf};

use espanso_config::edit::yaml_patch::patch_config_key;
use serde_norway::{Mapping, Number, Value};

use super::schema::{find_setting, match_enum_option, EnumOption, SettingKind, SettingSpec};
use super::state::NewAppProfileDraft;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ValueSource {
    Overridden,
    InheritedFromDefault,
    InheritedBuiltIn,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EffectiveSetting {
    pub spec: &'static SettingSpec,
    pub source: ValueSource,
    pub raw_value: Option<Value>,
    pub display_value: String,
    pub inherited_from_display: String,
}

impl EffectiveSetting {
    #[must_use]
    pub fn effective_bool(&self) -> bool {
        match self.raw_value {
            Some(Value::Bool(b)) => b,
            _ => matches!(self.spec.kind, SettingKind::Bool { default: true }),
        }
    }

    #[must_use]
    pub fn effective_enum(&self) -> Option<EnumOption> {
        let SettingKind::Enum {
            options,
            default_yaml,
        } = self.spec.kind
        else {
            return None;
        };
        self.raw_value
            .as_ref()
            .and_then(Value::as_str)
            .and_then(|raw| match_enum_option(options, raw))
            .or_else(|| match_enum_option(options, default_yaml))
            .or_else(|| options.first().copied())
    }

    #[must_use]
    pub fn committed_text(&self) -> String {
        let present = self
            .raw_value
            .as_ref()
            .and_then(|v| format_present_value(self.spec, v));
        match (self.spec.kind, present) {
            (SettingKind::Bool { .. } | SettingKind::Enum { .. }, _) => self.display_value.clone(),
            (_, Some(formatted)) => formatted,
            (SettingKind::Int { default, .. }, None) => default.to_string(),
            (SettingKind::RawNote, None) => self.spec.default_display.to_string(),
            (_, None) => String::new(),
        }
    }
}

#[must_use]
pub fn resolve_effective_setting(
    key: &str,
    is_default: bool,
    current_mapping: &Mapping,
    default_mapping: &Mapping,
) -> Option<EffectiveSetting> {
    let spec = find_setting(key)?;
    let yaml_key = Value::String(spec.key.to_string());
    let (source, raw_value) = if let Some(val) = current_mapping.get(&yaml_key) {
        (ValueSource::Overridden, Some(val.clone()))
    } else if let Some(def_val) = (!is_default && !spec.app_specific_only)
        .then(|| default_mapping.get(&yaml_key))
        .flatten()
    {
        (ValueSource::InheritedFromDefault, Some(def_val.clone()))
    } else {
        (ValueSource::InheritedBuiltIn, None)
    };
    let display_value = raw_value
        .as_ref()
        .and_then(|v| format_present_value(spec, v))
        .unwrap_or_else(|| spec.default_display.to_string());
    let inherited_from_display = if source == ValueSource::InheritedFromDefault {
        display_value.clone()
    } else {
        spec.default_display.to_string()
    };
    Some(EffectiveSetting {
        spec,
        source,
        raw_value,
        display_value,
        inherited_from_display,
    })
}

pub fn parse_text_draft_value(spec: &SettingSpec, raw: &str) -> Result<Option<Value>, String> {
    let trimmed = raw.trim();
    match spec.kind {
        SettingKind::Int { .. } if trimmed.is_empty() => Err(format!(
            "Enter an integer for '{}' (or click Reset to inherit the default).",
            spec.key
        )),
        SettingKind::Int { signed, .. } => parse_int_value(spec.key, trimmed, signed).map(Some),
        SettingKind::OptionalInt => (!trimmed.is_empty())
            .then(|| parse_int_value(spec.key, trimmed, false))
            .transpose(),
        SettingKind::OptionalString { .. } => {
            Ok((!trimmed.is_empty()).then(|| Value::String(trimmed.to_string())))
        }
        SettingKind::StringList { flow_json, .. } => {
            let items: Vec<String> = if flow_json {
                let expected = r#"Expected a JSON/YAML array like [" ", ",", "."]"#;
                if !trimmed.starts_with('[') {
                    return Err(format!("Invalid '{}' format. {expected}.", spec.key));
                }
                serde_norway::from_str(trimmed)
                    .map_err(|err| format!("Invalid '{}' array ({err}). {expected}.", spec.key))?
            } else {
                raw.split(',')
                    .map(str::trim)
                    .filter(|item| !item.is_empty())
                    .map(str::to_string)
                    .collect()
            };
            Ok(Some(Value::Sequence(
                items.into_iter().map(Value::String).collect(),
            )))
        }
        SettingKind::Bool { .. } | SettingKind::Enum { .. } | SettingKind::RawNote => {
            Err(format!("'{}' is not edited as text.", spec.key))
        }
    }
}

fn parse_int_value(key: &str, trimmed: &str, signed: bool) -> Result<Value, String> {
    if signed {
        trimmed
            .parse::<i64>()
            .map(Number::from)
            .map_err(|_| format!("'{key}' requires a whole number."))
    } else {
        trimmed
            .parse::<usize>()
            .map(Number::from)
            .map_err(|_| format!("'{key}' requires a non-negative integer."))
    }
    .map(Value::Number)
}

#[must_use]
pub fn format_yaml_value_for_input(value: &Value) -> Option<String> {
    match value {
        Value::String(s) => Some(s.clone()),
        Value::Number(n) => Some(n.to_string()),
        Value::Bool(b) => Some(b.to_string()),
        Value::Null => Some("null".to_string()),
        _ => None,
    }
}

#[must_use]
pub fn format_mapping_summary(map: &Mapping) -> String {
    if map.is_empty() {
        return "{}".to_string();
    }
    map.iter()
        .filter_map(|(k, v)| {
            let vs = format_yaml_value_for_input(v).or_else(|| serde_json::to_string(v).ok())?;
            Some(format!("{}={vs}", format_yaml_value_for_input(k)?))
        })
        .collect::<Vec<_>>()
        .join(", ")
}

#[must_use]
pub fn resolve_default_config_path(config_dir: &Path) -> PathBuf {
    let cfg = config_dir.join("config");
    let (yml, yaml) = (cfg.join("default.yml"), cfg.join("default.yaml"));
    if yml.is_file() || !yaml.is_file() {
        yml
    } else {
        yaml
    }
}

pub fn build_new_profile_yaml(draft: &NewAppProfileDraft) -> Result<String, String> {
    let mut yaml = "# App-specific Espanso configuration\n".to_string();
    for (key, raw_val) in [
        ("filter_title", draft.filter_title.trim()),
        ("filter_class", draft.filter_class.trim()),
        ("filter_exec", draft.filter_exec.trim()),
        ("filter_os", draft.filter_os.yaml_value),
    ] {
        if !raw_val.is_empty() {
            let val = Value::String(raw_val.to_string());
            yaml = patch_config_key(&yaml, key, Some(&val)).map_err(|err| err.to_string())?;
        }
    }
    if draft.disable_in_app {
        yaml = patch_config_key(&yaml, "enable", Some(&Value::Bool(false)))
            .map_err(|err| err.to_string())?;
    }
    Ok(yaml)
}

fn format_present_value(spec: &SettingSpec, value: &Value) -> Option<String> {
    match (spec.kind, value) {
        (SettingKind::Bool { .. }, Value::Bool(b)) => Some(b.to_string()),
        (SettingKind::Enum { options, .. }, Value::String(s)) => Some(
            match_enum_option(options, s).map_or_else(|| s.clone(), |opt| opt.label.to_string()),
        ),
        (SettingKind::Int { .. } | SettingKind::OptionalInt, Value::Number(n)) => {
            Some(n.to_string())
        }
        (SettingKind::OptionalString { .. }, Value::String(s)) => Some(s.clone()),
        (SettingKind::StringList { flow_json, .. }, Value::Sequence(seq)) => {
            let items: Vec<String> = seq
                .iter()
                .filter(|v| !matches!(v, Value::Null))
                .filter_map(format_yaml_value_for_input)
                .collect();
            Some(if flow_json {
                serde_json::to_string(&items).unwrap_or_else(|_| "[]".into())
            } else {
                items.join(", ")
            })
        }
        (SettingKind::RawNote, Value::Mapping(map)) => Some(format_mapping_summary(map)),
        _ => None,
    }
}
