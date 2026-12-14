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

use std::path::Path;

use espanso_config::edit::yaml_patch::patch_config_key;
use espanso_config::edit::{list_config_files, save_raw_yaml, set_config_key, FileKind};
use espanso_config::util::{is_yaml_empty, parse_lenient};
use serde_norway::{Mapping, Value};

use super::schema::{find_setting, EnumOption, SettingKind};
use super::state::{default_initial_yaml, SettingsState, RAW_YAML_GUARD_ERROR};
use super::value::{build_new_profile_yaml, parse_text_draft_value, resolve_default_config_path};
use crate::views::common::paths_refer_to_same_file;
use crate::views::sanitize_new_yaml_filename;

impl SettingsState {
    pub fn reload_from_disk(&mut self) {
        self.profiles = list_config_files(&self.config_dir);
        self.profile_summaries.clear();

        let default_file = self.profiles.iter().find(|p| p.is_default).cloned();
        if let Some(def) = &default_file {
            match read_config_mapping(&def.path) {
                Ok(map) => {
                    self.default_mapping = map;
                    self.default_parse_error = None;
                }
                Err(err) => {
                    self.default_mapping = Mapping::new();
                    self.default_parse_error = Some(err);
                }
            }
        } else {
            self.default_mapping = Mapping::new();
            self.default_parse_error = None;
        }

        for profile in &self.profiles {
            if !profile.is_default {
                if let Ok(map) = read_config_mapping(&profile.path) {
                    self.profile_summaries
                        .insert(profile.path.clone(), summarize_app_filters(&map));
                }
            }
        }

        if !self
            .profiles
            .iter()
            .any(|p| paths_refer_to_same_file(&p.path, &self.selected_profile_path))
        {
            self.selected_profile_path = default_file
                .as_ref()
                .or_else(|| self.profiles.first())
                .map_or_else(
                    || resolve_default_config_path(&self.config_dir),
                    |p| p.path.clone(),
                );
        }

        self.refresh_selected_profile_from_disk();
    }

    pub(super) fn refresh_selected_profile_from_disk(&mut self) {
        if self.selected_profile_path.exists() {
            match read_config_mapping(&self.selected_profile_path) {
                Ok(map) => {
                    self.current_mapping = map;
                    self.current_parse_error = None;
                }
                Err(err) => {
                    self.current_mapping = Mapping::new();
                    self.current_parse_error = Some(err);
                }
            }
        } else {
            self.current_mapping = Mapping::new();
            self.current_parse_error = None;
        }

        if !self.raw_yaml.is_dirty {
            let fallback = default_initial_yaml(self.is_selected_default());
            self.raw_yaml
                .load_from_file(&self.selected_profile_path, &fallback);
        }
    }

    pub fn set_bool(&mut self, key: &'static str, value: bool) -> Result<String, String> {
        if self.raw_yaml.is_dirty {
            return Err(RAW_YAML_GUARD_ERROR.to_string());
        }
        let spec = find_setting(key).ok_or_else(|| format!("Unknown setting '{key}'"))?;
        if !matches!(spec.kind, SettingKind::Bool { .. }) {
            return Err(format!("Setting '{key}' is not a boolean option"));
        }

        self.write_config_key(key, Some(&Value::Bool(value)))?;
        self.draft_texts.remove(key);
        self.field_errors.remove(key);
        self.reload_from_disk();
        Ok(format!(
            "Updated '{}' in {}",
            spec.key,
            self.selected_profile_name()
        ))
    }

    pub fn set_enum(&mut self, key: &'static str, option: EnumOption) -> Result<String, String> {
        if self.raw_yaml.is_dirty {
            return Err(RAW_YAML_GUARD_ERROR.to_string());
        }
        let spec = find_setting(key).ok_or_else(|| format!("Unknown setting '{key}'"))?;
        if !matches!(spec.kind, SettingKind::Enum { .. }) {
            return Err(format!("Setting '{key}' is not an enum option"));
        }

        let value =
            (!option.yaml_value.is_empty()).then(|| Value::String(option.yaml_value.to_string()));
        self.write_config_key(key, value.as_ref())?;
        self.draft_texts.remove(key);
        self.field_errors.remove(key);
        self.reload_from_disk();
        Ok(format!(
            "Updated '{}' in {}",
            spec.key,
            self.selected_profile_name()
        ))
    }

    pub fn commit_text(&mut self, key: &'static str) -> Result<String, String> {
        if self.raw_yaml.is_dirty {
            return Err(RAW_YAML_GUARD_ERROR.to_string());
        }
        let spec = find_setting(key).ok_or_else(|| format!("Unknown setting '{key}'"))?;
        let Some(draft) = self.draft_texts.get(key).cloned() else {
            return Ok(format!("No pending changes for '{}'", spec.key));
        };

        let yaml_val = match parse_text_draft_value(spec, &draft) {
            Ok(v) => v,
            Err(err) => {
                self.field_errors.insert(key, err.clone());
                return Err(err);
            }
        };

        if let Err(err) = self.write_config_key(key, yaml_val.as_ref()) {
            self.field_errors.insert(key, err.clone());
            return Err(err);
        }

        self.draft_texts.remove(key);
        self.field_errors.remove(key);
        self.reload_from_disk();
        Ok(format!(
            "Saved '{}' in {}",
            spec.key,
            self.selected_profile_name()
        ))
    }

    pub fn commit_all_text_drafts(&mut self) -> Result<String, String> {
        if self.raw_yaml.is_dirty {
            return Err(RAW_YAML_GUARD_ERROR.to_string());
        }
        let drafts: Vec<(&'static str, String)> = self
            .draft_texts
            .iter()
            .map(|(k, v)| (*k, v.clone()))
            .collect();
        if drafts.is_empty() {
            return Ok("No pending setting edits to save.".to_string());
        }

        let mut parsed_updates = Vec::with_capacity(drafts.len());
        let mut first_err: Option<String> = None;
        for (key, draft) in &drafts {
            let Some(spec) = find_setting(key) else {
                let err = format!("Unknown setting '{key}'");
                self.field_errors.insert(key, err.clone());
                first_err.get_or_insert(err);
                continue;
            };
            match parse_text_draft_value(spec, draft) {
                Ok(val) => {
                    self.field_errors.remove(key);
                    parsed_updates.push((*key, val));
                }
                Err(err) => {
                    self.field_errors.insert(key, err.clone());
                    first_err.get_or_insert(err);
                }
            }
        }
        if let Some(err) = first_err {
            return Err(err);
        }

        let mut candidate = if self.selected_profile_path.exists() {
            std::fs::read_to_string(&self.selected_profile_path)
                .map_err(|err| format!("Failed to read {}: {err}", self.selected_profile_name()))?
        } else {
            String::new()
        };
        for (key, val) in &parsed_updates {
            candidate =
                patch_config_key(&candidate, key, val.as_ref()).map_err(|err| err.to_string())?;
        }

        if let Some(parent) = self.selected_profile_path.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|err| format!("Failed to create config directory: {err}"))?;
        }
        save_raw_yaml(&self.selected_profile_path, FileKind::Config, &candidate)
            .map_err(|err| err.to_string())?;

        let saved = parsed_updates.len();
        for (key, _) in &parsed_updates {
            self.draft_texts.remove(key);
            self.field_errors.remove(key);
        }
        self.reload_from_disk();
        Ok(format!(
            "Saved {saved} setting{} in {}",
            if saved == 1 { "" } else { "s" },
            self.selected_profile_name()
        ))
    }

    pub fn reset_key(&mut self, key: &'static str) -> Result<String, String> {
        if self.raw_yaml.is_dirty {
            return Err(RAW_YAML_GUARD_ERROR.to_string());
        }
        let spec = find_setting(key).ok_or_else(|| format!("Unknown setting '{key}'"))?;
        self.draft_texts.remove(key);
        self.field_errors.remove(key);

        if self.selected_profile_path.exists() {
            set_config_key(&self.selected_profile_path, key, None)
                .map_err(|err| err.to_string())?;
        }

        self.reload_from_disk();
        Ok(format!(
            "Reset '{}' in {} to inherit default",
            spec.key,
            self.selected_profile_name()
        ))
    }

    pub fn create_new_profile(&mut self) -> Result<String, String> {
        if self.new_profile.is_none() {
            return Err("Open the new app profile form first.".to_string());
        }
        let res = self.try_create_new_profile();
        if let Err(ref err) = res {
            if let Some(form) = self.new_profile.as_mut() {
                form.error = Some(err.clone());
            }
        }
        res
    }

    fn try_create_new_profile(&mut self) -> Result<String, String> {
        let draft = self
            .new_profile
            .clone()
            .ok_or_else(|| "Open the new app profile form first.".to_string())?;
        if self.has_unsaved_changes() {
            return Err(
                "Save or discard unsaved changes in the current profile before creating a new one."
                    .to_string(),
            );
        }

        let sanitized = normalize_new_profile_filename(&draft.name)?;
        let cfg_dir = self.config_dir.join("config");
        let target_path = cfg_dir.join(&sanitized);
        if target_path.exists() {
            return Err(format!("Profile '{sanitized}' already exists."));
        }

        std::fs::create_dir_all(&cfg_dir)
            .map_err(|err| format!("Failed to create config directory: {err}"))?;
        let yaml_content = build_new_profile_yaml(&draft)?;
        save_raw_yaml(&target_path, FileKind::Config, &yaml_content)
            .map_err(|err| err.to_string())?;

        self.new_profile = None;
        self.pending_discard.clear();
        self.raw_yaml.is_dirty = false;
        self.reload_from_disk();
        self.apply_select_profile(target_path);
        Ok(format!("Created app profile config/{sanitized}"))
    }

    pub fn request_delete_profile(&mut self) -> Result<(), String> {
        if self.is_selected_default() {
            return Err(format!(
                "{} cannot be deleted.",
                self.selected_profile_name()
            ));
        }
        if !self.selected_profile_path.exists() {
            return Err("Selected profile does not exist on disk.".to_string());
        }
        self.confirm_delete_profile = true;
        Ok(())
    }

    pub fn confirm_delete_selected_profile(&mut self) -> Result<String, String> {
        if self.is_selected_default() {
            self.confirm_delete_profile = false;
            return Err(format!(
                "{} cannot be deleted.",
                self.selected_profile_name()
            ));
        }
        let name = self.selected_profile_name();
        if self.selected_profile_path.exists() {
            std::fs::remove_file(&self.selected_profile_path)
                .map_err(|err| format!("Failed to delete '{name}': {err}"))?;
        }
        self.confirm_delete_profile = false;
        self.pending_discard.clear();
        self.draft_texts.clear();
        self.field_errors.clear();
        self.raw_yaml.is_dirty = false;
        self.selected_profile_path = self.default_profile_summary().map_or_else(
            || resolve_default_config_path(&self.config_dir),
            |d| d.path.clone(),
        );
        self.reload_from_disk();
        Ok(format!("Deleted app profile {name}"))
    }

    pub fn save_raw_yaml(&mut self) -> Result<String, String> {
        if let Some(parent) = self.selected_profile_path.parent() {
            if let Err(err) = std::fs::create_dir_all(parent) {
                let msg = format!("Failed to create config directory: {err}");
                self.raw_yaml.error = Some(msg.clone());
                return Err(msg);
            }
        }
        let name = self.selected_profile_name();
        self.raw_yaml
            .save(&self.selected_profile_path, FileKind::Config)
            .map_err(|err| err.to_string())?;
        self.pending_discard.clear();
        self.draft_texts.clear();
        self.field_errors.clear();
        self.reload_from_disk();
        Ok(format!("Saved config/{name}"))
    }

    pub fn revert_raw_yaml(&mut self) {
        self.pending_discard.clear();
        let fallback = default_initial_yaml(self.is_selected_default());
        self.raw_yaml
            .load_from_file(&self.selected_profile_path, &fallback);
    }

    fn write_config_key(&self, key: &str, value: Option<&Value>) -> Result<(), String> {
        if let Some(parent) = self.selected_profile_path.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|err| format!("Failed to create config directory: {err}"))?;
        }
        set_config_key(&self.selected_profile_path, key, value).map_err(|err| err.to_string())
    }
}

fn read_config_mapping(path: &Path) -> Result<Mapping, String> {
    let raw = std::fs::read_to_string(path).map_err(|err| err.to_string())?;
    let clean = raw.trim_start_matches('\u{FEFF}');
    if is_yaml_empty(clean) {
        return Ok(Mapping::new());
    }
    match parse_lenient::<Value>(clean) {
        Ok(Value::Mapping(map)) => Ok(map),
        Ok(Value::Null) => Ok(Mapping::new()),
        Ok(_) => Err("Configuration file root must be a YAML key-value mapping.".to_string()),
        Err(err) => Err(err.to_string()),
    }
}

fn summarize_app_filters(map: &Mapping) -> String {
    let mut parts = Vec::new();
    for (key, prefix) in [
        ("filter_class", "class"),
        ("filter_title", "title"),
        ("filter_exec", "exec"),
        ("filter_os", "os"),
    ] {
        if let Some(Value::String(val)) = map.get(Value::String(key.to_string())) {
            if !val.trim().is_empty() {
                parts.push(format!("{prefix}: {val}"));
            }
        }
    }
    if parts.is_empty() {
        "No app filters set".to_string()
    } else {
        parts.join(" | ")
    }
}

pub(super) fn normalize_new_profile_filename(raw: &str) -> Result<String, String> {
    let candidate = sanitize_new_yaml_filename(raw, "vscode.yml")?;
    if candidate.eq_ignore_ascii_case("default.yml")
        || candidate.eq_ignore_ascii_case("default.yaml")
    {
        return Err("'default.yml' is reserved for global configuration.".to_string());
    }
    Ok(candidate)
}
