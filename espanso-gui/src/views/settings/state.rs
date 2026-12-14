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
use std::path::{Path, PathBuf};

use espanso_config::edit::ConfigFileSummary;
use iced::widget::text_editor;
use serde_norway::Mapping;

use super::schema::{EnumOption, SettingCategory, SettingSpec, FILTER_OS_OPTIONS, SETTINGS_SCHEMA};
use super::value::{resolve_default_config_path, resolve_effective_setting, EffectiveSetting};
use super::SettingsAction;
use crate::views::common::{paths_refer_to_same_file, UnsavedGuard};
use crate::views::raw_yaml::RawYamlEditor;

pub(super) const RAW_YAML_GUARD_ERROR: &str =
    "Unsaved Raw YAML changes — save or discard them before editing form fields or switching profiles.";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SettingsTab {
    Category(SettingCategory),
    RawYaml,
}

impl Default for SettingsTab {
    fn default() -> Self {
        Self::Category(SettingCategory::General)
    }
}

#[derive(Debug, Clone)]
pub struct NewAppProfileDraft {
    pub name: String,
    pub filter_title: String,
    pub filter_class: String,
    pub filter_exec: String,
    pub filter_os: EnumOption,
    pub disable_in_app: bool,
    pub error: Option<String>,
}

impl Default for NewAppProfileDraft {
    fn default() -> Self {
        Self {
            name: String::new(),
            filter_title: String::new(),
            filter_class: String::new(),
            filter_exec: String::new(),
            filter_os: FILTER_OS_OPTIONS[0],
            disable_in_app: false,
            error: None,
        }
    }
}

#[derive(Debug, Clone)]
pub enum SettingsMessage {
    SelectProfile(PathBuf),
    SelectTab(SettingsTab),
    SearchChanged(String),
    ReloadFromDisk,
    SetBool(&'static str, bool),
    SetEnum(&'static str, EnumOption),
    TextDraftChanged(&'static str, String),
    CommitText(&'static str),
    DiscardText(&'static str),
    CommitAllTextDrafts,
    ResetKey(&'static str),
    ToggleNewProfileForm,
    NewProfileNameChanged(String),
    NewProfileTitleChanged(String),
    NewProfileClassChanged(String),
    NewProfileExecChanged(String),
    NewProfileOsChanged(EnumOption),
    NewProfileDisableToggled(bool),
    CreateNewProfile,
    CancelNewProfile,
    RequestDeleteProfile,
    ConfirmDeleteProfile,
    CancelDeleteProfile,
    RawYamlAction(text_editor::Action),
    SaveRawYaml,
    RevertRawYaml,
    SaveAndContinuePending,
    DiscardAndContinuePending,
    CancelPendingAction,
}

#[derive(Debug, Clone)]
pub enum PendingSettingsAction {
    SelectProfile(PathBuf),
    SelectTab(SettingsTab),
    #[allow(dead_code)]
    OpenRawYamlProfile(PathBuf),
    ReloadFromDisk,
}

pub struct SettingsState {
    pub config_dir: PathBuf,
    pub profiles: Vec<ConfigFileSummary>,
    pub selected_profile_path: PathBuf,
    pub active_tab: SettingsTab,
    pub search_query: String,
    pub default_mapping: Mapping,
    pub default_parse_error: Option<String>,
    pub current_mapping: Mapping,
    pub current_parse_error: Option<String>,
    pub profile_summaries: BTreeMap<PathBuf, String>,
    pub draft_texts: BTreeMap<&'static str, String>,
    pub field_errors: BTreeMap<&'static str, String>,
    pub new_profile: Option<NewAppProfileDraft>,
    pub confirm_delete_profile: bool,
    pub raw_yaml: RawYamlEditor,
    pub pending_discard: UnsavedGuard<PendingSettingsAction>,
}

impl SettingsState {
    #[must_use]
    pub fn new(config_dir: PathBuf) -> Self {
        let selected_profile_path = resolve_default_config_path(&config_dir);
        let mut state = Self {
            config_dir,
            profiles: Vec::new(),
            selected_profile_path,
            active_tab: SettingsTab::default(),
            search_query: String::new(),
            default_mapping: Mapping::new(),
            default_parse_error: None,
            current_mapping: Mapping::new(),
            current_parse_error: None,
            profile_summaries: BTreeMap::new(),
            draft_texts: BTreeMap::new(),
            field_errors: BTreeMap::new(),
            new_profile: None,
            confirm_delete_profile: false,
            raw_yaml: RawYamlEditor::new(),
            pending_discard: UnsavedGuard::default(),
        };
        state.reload_from_disk();
        state
    }

    #[must_use]
    pub fn is_selected_default(&self) -> bool {
        if let Some(summary) = self
            .profiles
            .iter()
            .find(|p| paths_refer_to_same_file(&p.path, &self.selected_profile_path))
        {
            return summary.is_default;
        }
        is_default_filename(&self.selected_profile_path)
    }

    #[must_use]
    pub fn selected_profile_name(&self) -> String {
        if let Some(summary) = self
            .profiles
            .iter()
            .find(|p| paths_refer_to_same_file(&p.path, &self.selected_profile_path))
        {
            return summary.name.clone();
        }
        self.selected_profile_path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("default.yml")
            .to_string()
    }

    #[must_use]
    pub fn default_profile_summary(&self) -> Option<&ConfigFileSummary> {
        self.profiles.iter().find(|p| p.is_default)
    }

    #[must_use]
    pub fn app_profiles(&self) -> Vec<&ConfigFileSummary> {
        self.profiles.iter().filter(|p| !p.is_default).collect()
    }

    #[must_use]
    pub fn has_pending_text_drafts(&self) -> bool {
        !self.draft_texts.is_empty()
    }

    #[must_use]
    pub fn has_unsaved_changes(&self) -> bool {
        self.raw_yaml.is_dirty || self.has_pending_text_drafts()
    }

    pub fn select_profile(&mut self, path: PathBuf) {
        if paths_refer_to_same_file(&self.selected_profile_path, &path) {
            self.pending_discard.clear();
            return;
        }
        if self.has_unsaved_changes() {
            self.pending_discard
                .set(PendingSettingsAction::SelectProfile(path));
            return;
        }
        self.pending_discard.clear();
        self.apply_select_profile(path);
    }

    pub(super) fn apply_select_profile(&mut self, path: PathBuf) {
        self.selected_profile_path = path;
        self.draft_texts.clear();
        self.field_errors.clear();
        self.confirm_delete_profile = false;
        self.raw_yaml.is_dirty = false;
        self.raw_yaml.error = None;
        self.refresh_selected_profile_from_disk();
    }

    pub fn select_tab(&mut self, tab: SettingsTab) {
        if self.active_tab == tab {
            self.pending_discard.clear();
            return;
        }
        if (self.raw_yaml.is_dirty && tab != SettingsTab::RawYaml)
            || (tab == SettingsTab::RawYaml && self.has_pending_text_drafts())
        {
            self.pending_discard
                .set(PendingSettingsAction::SelectTab(tab));
            return;
        }
        self.pending_discard.clear();
        self.apply_select_tab(tab);
    }

    fn apply_select_tab(&mut self, tab: SettingsTab) {
        if tab == SettingsTab::RawYaml && !self.raw_yaml.is_dirty {
            let fallback = default_initial_yaml(self.is_selected_default());
            self.raw_yaml
                .load_from_file(&self.selected_profile_path, &fallback);
        }
        self.active_tab = tab;
    }

    #[allow(dead_code)]
    pub fn open_raw_yaml_for_profile(&mut self, path: PathBuf) {
        if paths_refer_to_same_file(&self.selected_profile_path, &path)
            && self.active_tab == SettingsTab::RawYaml
        {
            self.pending_discard.clear();
            return;
        }
        if self.has_unsaved_changes() {
            self.pending_discard
                .set(PendingSettingsAction::OpenRawYamlProfile(path));
            return;
        }
        self.pending_discard.clear();
        self.apply_open_raw_yaml_profile(path);
    }

    fn apply_open_raw_yaml_profile(&mut self, path: PathBuf) {
        let target = self
            .profiles
            .iter()
            .find(|p| paths_refer_to_same_file(&p.path, &path))
            .map_or(path, |p| p.path.clone());
        if !paths_refer_to_same_file(&self.selected_profile_path, &target) {
            self.apply_select_profile(target);
        }
        self.apply_select_tab(SettingsTab::RawYaml);
    }

    #[must_use]
    pub fn visible_specs(&self) -> Vec<&'static SettingSpec> {
        let is_default = self.is_selected_default();
        let query = self.search_query.trim().to_lowercase();

        SETTINGS_SCHEMA
            .iter()
            .filter(|spec| !(is_default && spec.app_specific_only))
            .filter(|spec| {
                if !query.is_empty() {
                    return spec.key.to_lowercase().contains(&query)
                        || spec.label.to_lowercase().contains(&query)
                        || spec.description.to_lowercase().contains(&query);
                }
                match self.active_tab {
                    SettingsTab::Category(cat) => spec.category == cat,
                    SettingsTab::RawYaml => false,
                }
            })
            .collect()
    }

    #[must_use]
    pub fn effective_setting(&self, key: &str) -> Option<EffectiveSetting> {
        resolve_effective_setting(
            key,
            self.is_selected_default(),
            &self.current_mapping,
            &self.default_mapping,
        )
    }

    pub fn edit_text(&mut self, key: &'static str, value: String) {
        let matches_committed = self
            .effective_setting(key)
            .is_some_and(|eff| eff.committed_text() == value);
        if matches_committed {
            self.draft_texts.remove(key);
        } else {
            self.draft_texts.insert(key, value);
        }
        self.field_errors.remove(key);
    }

    pub fn discard_text(&mut self, key: &'static str) {
        self.draft_texts.remove(key);
        self.field_errors.remove(key);
    }

    #[cfg(test)]
    pub fn set_raw_yaml_programmatic(&mut self, yaml: &str) {
        self.raw_yaml.set_programmatic(yaml);
    }

    pub fn save_and_continue_pending(&mut self) -> Result<Option<String>, String> {
        let saved_msg = if self.raw_yaml.is_dirty {
            let pending = self.pending_discard.take();
            match self.save_raw_yaml() {
                Ok(msg) => {
                    if let Some(action) = pending {
                        self.pending_discard.set(action);
                    }
                    Some(msg)
                }
                Err(err) => {
                    if let Some(action) = pending {
                        self.pending_discard.set(action);
                    }
                    return Err(err);
                }
            }
        } else if self.has_pending_text_drafts() {
            Some(self.commit_all_text_drafts()?)
        } else {
            None
        };

        let Some(action) = self.pending_discard.take() else {
            return Ok(saved_msg);
        };
        let action_msg = self.execute_pending_action(action, false)?;
        Ok(action_msg.or(saved_msg))
    }

    pub fn discard_and_continue_pending(&mut self) -> Result<Option<String>, String> {
        let Some(action) = self.pending_discard.take() else {
            return Ok(None);
        };
        if self.raw_yaml.is_dirty {
            self.revert_raw_yaml();
        }
        self.execute_pending_action(action, true)
    }

    pub fn cancel_pending_action(&mut self) {
        self.pending_discard.clear();
    }

    fn execute_pending_action(
        &mut self,
        action: PendingSettingsAction,
        discard_drafts: bool,
    ) -> Result<Option<String>, String> {
        match action {
            PendingSettingsAction::SelectProfile(path) => {
                self.apply_select_profile(path);
                Ok(None)
            }
            PendingSettingsAction::SelectTab(tab) => {
                if discard_drafts && tab == SettingsTab::RawYaml {
                    self.draft_texts.clear();
                    self.field_errors.clear();
                }
                self.apply_select_tab(tab);
                Ok(None)
            }
            PendingSettingsAction::OpenRawYamlProfile(path) => {
                if discard_drafts {
                    self.draft_texts.clear();
                    self.field_errors.clear();
                }
                self.apply_open_raw_yaml_profile(path);
                Ok(None)
            }
            PendingSettingsAction::ReloadFromDisk => {
                if discard_drafts {
                    self.draft_texts.clear();
                    self.field_errors.clear();
                }
                self.reload_from_disk();
                Ok(Some(
                    "Reloaded configuration profiles from disk".to_string(),
                ))
            }
        }
    }
}

pub fn update(state: &mut SettingsState, message: SettingsMessage) -> SettingsAction {
    match message {
        SettingsMessage::SelectProfile(path) => {
            state.select_profile(path);
            SettingsAction::None
        }
        SettingsMessage::SelectTab(tab) => {
            state.select_tab(tab);
            SettingsAction::None
        }
        SettingsMessage::SearchChanged(query) => {
            state.search_query = query;
            SettingsAction::None
        }
        SettingsMessage::ReloadFromDisk => {
            if state.has_unsaved_changes() {
                state
                    .pending_discard
                    .set(PendingSettingsAction::ReloadFromDisk);
                SettingsAction::NotifyError(
                    "Unsaved changes — save or discard them before reloading from disk."
                        .to_string(),
                )
            } else {
                state.reload_from_disk();
                SettingsAction::NotifySuccess(
                    "Reloaded configuration profiles from disk".to_string(),
                )
            }
        }
        SettingsMessage::SetBool(key, val) => state.set_bool(key, val).into(),
        SettingsMessage::SetEnum(key, option) => state.set_enum(key, option).into(),
        SettingsMessage::TextDraftChanged(key, text) => {
            state.edit_text(key, text);
            SettingsAction::None
        }
        SettingsMessage::CommitText(key) => state.commit_text(key).into(),
        SettingsMessage::DiscardText(key) => {
            state.discard_text(key);
            SettingsAction::None
        }
        SettingsMessage::CommitAllTextDrafts => state.commit_all_text_drafts().into(),
        SettingsMessage::ResetKey(key) => state.reset_key(key).into(),
        SettingsMessage::ToggleNewProfileForm => {
            state.new_profile = state
                .new_profile
                .is_none()
                .then(NewAppProfileDraft::default);
            SettingsAction::None
        }
        SettingsMessage::NewProfileNameChanged(name) => edit_new_profile(state, |f| f.name = name),
        SettingsMessage::NewProfileTitleChanged(title) => {
            edit_new_profile(state, |f| f.filter_title = title)
        }
        SettingsMessage::NewProfileClassChanged(class) => {
            edit_new_profile(state, |f| f.filter_class = class)
        }
        SettingsMessage::NewProfileExecChanged(exec) => {
            edit_new_profile(state, |f| f.filter_exec = exec)
        }
        SettingsMessage::NewProfileOsChanged(os) => edit_new_profile(state, |f| f.filter_os = os),
        SettingsMessage::NewProfileDisableToggled(disabled) => {
            if let Some(form) = state.new_profile.as_mut() {
                form.disable_in_app = disabled;
            }
            SettingsAction::None
        }
        SettingsMessage::CreateNewProfile => state.create_new_profile().into(),
        SettingsMessage::CancelNewProfile => {
            state.new_profile = None;
            SettingsAction::None
        }
        SettingsMessage::RequestDeleteProfile => match state.request_delete_profile() {
            Ok(()) => SettingsAction::None,
            Err(err) => SettingsAction::NotifyError(err),
        },
        SettingsMessage::ConfirmDeleteProfile => state.confirm_delete_selected_profile().into(),
        SettingsMessage::CancelDeleteProfile => {
            state.confirm_delete_profile = false;
            SettingsAction::None
        }
        SettingsMessage::RawYamlAction(action) => {
            state.raw_yaml.perform(action, false);
            SettingsAction::None
        }
        SettingsMessage::SaveRawYaml => state.save_raw_yaml().into(),
        SettingsMessage::RevertRawYaml => {
            state.revert_raw_yaml();
            SettingsAction::None
        }
        SettingsMessage::SaveAndContinuePending => match state.save_and_continue_pending() {
            Ok(Some(msg)) => SettingsAction::NotifySuccess(msg),
            Ok(None) => SettingsAction::None,
            Err(err) => SettingsAction::NotifyError(err),
        },
        SettingsMessage::DiscardAndContinuePending => match state.discard_and_continue_pending() {
            Ok(Some(msg)) => SettingsAction::NotifySuccess(msg),
            Ok(None) => SettingsAction::None,
            Err(err) => SettingsAction::NotifyError(err),
        },
        SettingsMessage::CancelPendingAction => {
            state.cancel_pending_action();
            SettingsAction::None
        }
    }
}

fn edit_new_profile(
    state: &mut SettingsState,
    f: impl FnOnce(&mut NewAppProfileDraft),
) -> SettingsAction {
    if let Some(form) = state.new_profile.as_mut() {
        f(form);
        form.error = None;
    }
    SettingsAction::None
}

pub(super) fn default_initial_yaml(is_default: bool) -> String {
    if is_default {
        "# Espanso global configuration\n".to_string()
    } else {
        "# App-specific Espanso configuration\n".to_string()
    }
}

fn is_default_filename(path: &Path) -> bool {
    path.file_name().and_then(|n| n.to_str()).is_some_and(|n| {
        n.eq_ignore_ascii_case("default.yml") || n.eq_ignore_ascii_case("default.yaml")
    })
}
