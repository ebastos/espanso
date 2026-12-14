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

use espanso_config::edit::{
    detect_trigger_conflicts, list_match_files, load_match_entries, MatchFileSummary,
    TriggerConflict,
};
use iced::widget::scrollable;

use super::editor::{EditorMessage, EditorMode, MatchEditorState};
use super::items::build_match_item;
use super::ops::path_is_within;
use super::MatchesAction;
use crate::views::common::{paths_refer_to_same_file, UnsavedGuard};

pub use super::items::{MatchItem, MatchKey};

pub const MATCH_PAGE_SIZE: usize = 80;

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum FileFilter {
    #[default]
    All,
    File(PathBuf),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PendingMatchNavigation {
    SwitchToRawYaml,
    SwitchToStructured,
    SelectMatch(MatchKey),
    NewMatch,
    SelectFileFilter(FileFilter),
    OpenRawYamlFile(PathBuf),
}

#[derive(Debug, Clone)]
pub enum MatchesMessage {
    SelectFileFilter(FileFilter),
    ToggleNewFileInput,
    NewFileNameChanged(String),
    CreateNewFile,
    CancelNewFile,
    SearchChanged(String),
    LoadMore,
    ListScrolled(scrollable::Viewport),
    SelectMatch(MatchKey),
    NewMatch,
    OpenRawYamlFile(PathBuf),
    ReloadFromDisk,
    TargetFileChanged(String),
    SwitchToRawYaml,
    SwitchToStructured,
    Save,
    Revert,
    SaveAndContinuePending,
    ConfirmDiscardPending,
    CancelDiscardPending,
    RequestDelete,
    ConfirmDelete,
    CancelDelete,
    Edit(EditorMessage),
}

pub fn update(state: &mut MatchesState, message: MatchesMessage) -> MatchesAction {
    match message {
        MatchesMessage::SelectFileFilter(filter) => state.select_file_filter(filter),
        MatchesMessage::ToggleNewFileInput => {
            state.new_file_input = state.new_file_input.is_none().then(String::new);
            state.new_file_error = None;
        }
        MatchesMessage::NewFileNameChanged(val) => {
            state.new_file_input = Some(val);
            state.new_file_error = None;
        }
        MatchesMessage::CreateNewFile => return state.create_new_file().into(),
        MatchesMessage::CancelNewFile => {
            state.new_file_input = None;
            state.new_file_error = None;
        }
        MatchesMessage::SearchChanged(query) => {
            state.search_query = query;
            state.visible_limit = MATCH_PAGE_SIZE;
            state.rebuild_filtered_indices();
        }
        MatchesMessage::LoadMore => {
            state.visible_limit = state.visible_limit.saturating_add(MATCH_PAGE_SIZE);
        }
        MatchesMessage::ListScrolled(viewport) => {
            if viewport.relative_offset().y >= 0.88 && state.visible_limit < state.filtered_count()
            {
                state.visible_limit = state.visible_limit.saturating_add(MATCH_PAGE_SIZE);
            }
        }
        MatchesMessage::SelectMatch(key) => state.select_item(&key),
        MatchesMessage::NewMatch => state.start_new_match(),
        MatchesMessage::OpenRawYamlFile(path) => state.open_raw_yaml_for_file(&path),
        MatchesMessage::ReloadFromDisk => {
            if state.has_unsaved_changes() {
                return MatchesAction::NotifyError(
                    "You have unsaved changes. Save or discard them before reloading from disk."
                        .to_string(),
                );
            }
            state.reload_from_disk();
            state.refresh_clean_editor_from_disk();
            return MatchesAction::NotifySuccess("Reloaded match files from disk".to_string());
        }
        MatchesMessage::TargetFileChanged(name) => state.change_target_file(&name),
        MatchesMessage::SwitchToRawYaml => state.switch_editor_to_raw_yaml(),
        MatchesMessage::SwitchToStructured => state.switch_editor_to_structured(),
        MatchesMessage::Save => return state.save_editor().into(),
        MatchesMessage::Revert => state.revert_editor(),
        MatchesMessage::SaveAndContinuePending => return state.save_and_continue_pending().into(),
        MatchesMessage::ConfirmDiscardPending => state.confirm_discard_pending(),
        MatchesMessage::CancelDiscardPending => state.cancel_discard_pending(),
        MatchesMessage::RequestDelete => {
            if let Some(ed) = state
                .editor
                .as_mut()
                .filter(|e| !e.is_read_only && e.match_index.is_some())
            {
                ed.confirm_delete = true;
            }
        }
        MatchesMessage::ConfirmDelete => return state.delete_selected_match().into(),
        MatchesMessage::CancelDelete => {
            if let Some(ed) = state.editor.as_mut() {
                ed.confirm_delete = false;
            }
        }
        MatchesMessage::Edit(msg) => {
            if let Some(ed) = state.editor.as_mut() {
                ed.apply(msg, &state.config_dir);
            }
        }
    }
    MatchesAction::None
}

pub struct MatchesState {
    pub config_dir: PathBuf,
    pub packages_dir: PathBuf,
    pub files: Vec<MatchFileSummary>,
    pub selected_file_filter: FileFilter,
    pub items: Vec<MatchItem>,
    filtered_indices: Vec<usize>,
    pub visible_limit: usize,
    pub file_load_errors: Vec<(String, String)>,
    pub conflicts: Vec<TriggerConflict>,
    pub search_query: String,
    pub selected_key: Option<MatchKey>,
    pub editor: Option<MatchEditorState>,
    pub pending_discard: UnsavedGuard<PendingMatchNavigation>,
    pub new_file_input: Option<String>,
    pub new_file_error: Option<String>,
}

impl MatchesState {
    #[cfg(test)]
    #[must_use]
    pub fn new(config_dir: PathBuf) -> Self {
        let packages_dir = config_dir.join("match").join("packages");
        Self::with_packages_dir(config_dir, packages_dir)
    }

    #[must_use]
    pub fn with_packages_dir(config_dir: PathBuf, packages_dir: PathBuf) -> Self {
        let mut state = Self {
            config_dir,
            packages_dir,
            files: Vec::new(),
            selected_file_filter: FileFilter::All,
            items: Vec::new(),
            filtered_indices: Vec::new(),
            visible_limit: MATCH_PAGE_SIZE,
            file_load_errors: Vec::new(),
            conflicts: Vec::new(),
            search_query: String::new(),
            selected_key: None,
            editor: None,
            pending_discard: UnsavedGuard::default(),
            new_file_input: None,
            new_file_error: None,
        };
        state.reload_from_disk();
        if let Some(first) = state.items.first().cloned() {
            state.select_item(&first.key());
        }
        state
    }

    pub fn reload_from_disk(&mut self) {
        self.files = list_match_files(&self.config_dir);
        self.conflicts = detect_trigger_conflicts(&self.config_dir);
        self.items.clear();
        self.file_load_errors.clear();

        let match_dir = self.config_dir.join("match");
        let conflict_map: BTreeMap<String, Vec<PathBuf>> = self
            .conflicts
            .iter()
            .map(|c| (c.trigger.clone(), c.locations.clone()))
            .collect();

        for file in &self.files {
            if let Some(err) = &file.parse_error {
                self.file_load_errors.push((file.name.clone(), err.clone()));
                continue;
            }
            match load_match_entries(&file.path) {
                Ok(entries) => {
                    for entry in entries {
                        self.items.push(build_match_item(
                            entry,
                            file.name.clone(),
                            file.is_package,
                            &conflict_map,
                            &match_dir,
                        ));
                    }
                }
                Err(err) => self
                    .file_load_errors
                    .push((file.name.clone(), err.to_string())),
            }
        }

        if let FileFilter::File(selected_path) = &self.selected_file_filter {
            if !self.files.iter().any(|f| &f.path == selected_path) {
                self.selected_file_filter = FileFilter::All;
                self.visible_limit = MATCH_PAGE_SIZE;
            }
        }
        self.rebuild_filtered_indices();
    }

    pub fn rebuild_filtered_indices(&mut self) {
        let query_lower = self.search_query.trim().to_lowercase();
        self.filtered_indices = self
            .items
            .iter()
            .enumerate()
            .filter(|(_, item)| match &self.selected_file_filter {
                FileFilter::All => true,
                FileFilter::File(path) => &item.entry.file == path,
            })
            .filter(|(_, item)| item.matches_query(&query_lower))
            .map(|(idx, _)| idx)
            .collect();
    }

    #[must_use]
    pub fn filtered_items(&self) -> Vec<&MatchItem> {
        self.filtered_indices
            .iter()
            .filter_map(|&idx| self.items.get(idx))
            .collect()
    }

    #[must_use]
    pub fn visible_filtered_items(&self) -> Vec<&MatchItem> {
        let end = self.visible_limit.min(self.filtered_indices.len());
        self.filtered_indices[..end]
            .iter()
            .filter_map(|&idx| self.items.get(idx))
            .collect()
    }

    #[must_use]
    pub fn filtered_count(&self) -> usize {
        self.filtered_indices.len()
    }

    #[must_use]
    pub fn writable_files(&self) -> Vec<&MatchFileSummary> {
        self.files.iter().filter(|f| !f.is_package).collect()
    }

    #[must_use]
    pub fn default_target_file(&self) -> (PathBuf, String) {
        if let FileFilter::File(path) = &self.selected_file_filter {
            if let Some(file) = self.files.iter().find(|f| &f.path == path && !f.is_package) {
                return (file.path.clone(), file.name.clone());
            }
        }
        if let Some(base) = self
            .files
            .iter()
            .find(|f| !f.is_package && (f.name == "base.yml" || f.name == "base.yaml"))
        {
            return (base.path.clone(), base.name.clone());
        }
        if let Some(first) = self.files.iter().find(|f| !f.is_package) {
            return (first.path.clone(), first.name.clone());
        }
        (
            self.config_dir.join("match").join("base.yml"),
            "base.yml".to_string(),
        )
    }

    #[must_use]
    pub fn file_name_for(&self, path: &Path) -> String {
        if let Some(found) = self
            .files
            .iter()
            .find(|f| paths_refer_to_same_file(&f.path, path))
        {
            return found.name.clone();
        }
        let match_dir = self.config_dir.join("match");
        path.strip_prefix(&match_dir)
            .unwrap_or(path)
            .to_string_lossy()
            .replace('\\', "/")
    }

    #[must_use]
    pub fn has_unsaved_changes(&self) -> bool {
        self.editor
            .as_ref()
            .is_some_and(MatchEditorState::has_unsaved_changes)
    }

    fn change_target_file(&mut self, file_name: &str) {
        let Some(found) = self
            .files
            .iter()
            .find(|f| !f.is_package && f.name == file_name)
            .cloned()
        else {
            return;
        };
        if let Some(ed) = self.editor.as_mut().filter(|e| !e.is_read_only) {
            ed.target_file = found.path;
            ed.file_name = found.name;
            ed.is_dirty = true;
        }
    }

    fn filter_unselects_editor(&self, filter: &FileFilter) -> bool {
        matches!(
            filter,
            FileFilter::File(path) if self.editor.as_ref().is_some_and(|ed| &ed.target_file != path)
        )
    }

    fn guard_or_run(&mut self, should_guard: bool, nav: PendingMatchNavigation) {
        if should_guard {
            self.pending_discard.set(nav);
            return;
        }
        self.pending_discard.clear();
        self.apply_pending_navigation(nav);
    }

    fn apply_pending_navigation(&mut self, nav: PendingMatchNavigation) {
        match nav {
            PendingMatchNavigation::SwitchToRawYaml => self.switch_editor_to_raw_yaml_force(),
            PendingMatchNavigation::SwitchToStructured => self.switch_editor_to_structured_force(),
            PendingMatchNavigation::SelectMatch(key) => self.select_item_force(&key),
            PendingMatchNavigation::NewMatch => self.start_new_match_force(),
            PendingMatchNavigation::SelectFileFilter(filter) => self.apply_file_filter(filter),
            PendingMatchNavigation::OpenRawYamlFile(path) => {
                self.open_raw_yaml_for_file_force(&path);
            }
        }
    }

    pub fn select_file_filter(&mut self, filter: FileFilter) {
        if self.selected_file_filter == filter {
            self.pending_discard.clear();
            return;
        }
        let dirty = self.filter_unselects_editor(&filter) && self.has_unsaved_changes();
        self.guard_or_run(dirty, PendingMatchNavigation::SelectFileFilter(filter));
    }

    fn apply_file_filter(&mut self, filter: FileFilter) {
        let unselects_editor = self.filter_unselects_editor(&filter);
        self.selected_file_filter = filter;
        self.visible_limit = MATCH_PAGE_SIZE;
        self.rebuild_filtered_indices();
        if unselects_editor || self.editor.is_none() {
            if let Some(first_key) = self.filtered_items().first().map(|item| item.key()) {
                self.select_item_force(&first_key);
            } else {
                self.selected_key = None;
                self.editor = None;
            }
        }
    }

    #[allow(dead_code)]
    pub fn select_package_filter(&mut self, pkg_name: &str) -> bool {
        let pkg_dir = self.packages_dir.join(pkg_name);
        let preferred = self
            .files
            .iter()
            .find(|f| {
                f.path.starts_with(&pkg_dir)
                    && f.path
                        .file_name()
                        .and_then(|n| n.to_str())
                        .is_some_and(|n| {
                            n.eq_ignore_ascii_case("package.yml")
                                || n.eq_ignore_ascii_case("package.yaml")
                        })
            })
            .or_else(|| self.files.iter().find(|f| f.path.starts_with(&pkg_dir)))
            .map(|f| f.path.clone());
        if let Some(path) = preferred {
            self.select_file_filter(FileFilter::File(path));
            true
        } else {
            false
        }
    }

    pub fn select_item(&mut self, key: &MatchKey) {
        if self.selected_key.as_ref() == Some(key)
            && self
                .editor
                .as_ref()
                .is_some_and(|ed| ed.mode == EditorMode::Structured)
        {
            self.pending_discard.clear();
            return;
        }
        self.guard_or_run(
            self.has_unsaved_changes(),
            PendingMatchNavigation::SelectMatch(key.clone()),
        );
    }

    pub(super) fn select_item_force(&mut self, key: &MatchKey) {
        if let Some(item) = self.items.iter().find(|i| &i.key() == key) {
            self.selected_key = Some(key.clone());
            self.editor = Some(MatchEditorState::from_entry(
                &item.entry,
                item.file_name.clone(),
                item.is_package,
                &self.config_dir,
            ));
        }
    }

    pub fn start_new_match(&mut self) {
        self.guard_or_run(self.has_unsaved_changes(), PendingMatchNavigation::NewMatch);
    }

    fn start_new_match_force(&mut self) {
        let (target_file, file_name) = self.default_target_file();
        self.selected_key = None;
        self.editor = Some(MatchEditorState::new_draft(target_file, file_name));
    }

    pub fn open_raw_yaml_for_file(&mut self, path: &Path) {
        self.guard_or_run(
            self.has_unsaved_changes(),
            PendingMatchNavigation::OpenRawYamlFile(path.to_path_buf()),
        );
    }

    fn open_raw_yaml_for_file_force(&mut self, path: &Path) {
        let file_name = self.file_name_for(path);
        let is_read_only = self
            .files
            .iter()
            .find(|f| paths_refer_to_same_file(&f.path, path))
            .is_some_and(|f| f.is_package)
            || path_is_within(&self.packages_dir, path);
        let content = std::fs::read_to_string(path).unwrap_or_else(|_| "matches:\n".to_string());
        self.selected_key = None;
        self.editor = Some(MatchEditorState::from_raw_file(
            path.to_path_buf(),
            file_name,
            is_read_only,
            &content,
        ));
    }

    pub fn switch_editor_to_raw_yaml(&mut self) {
        let Some(ed) = self.editor.as_ref() else {
            return;
        };
        if ed.mode == EditorMode::RawYaml {
            self.pending_discard.clear();
            return;
        }
        let dirty = ed.is_dirty && !ed.is_read_only && !ed.offer_raw_yaml;
        self.guard_or_run(dirty, PendingMatchNavigation::SwitchToRawYaml);
    }

    fn switch_editor_to_raw_yaml_force(&mut self) {
        if let Some(ed) = self.editor.as_mut() {
            reset_raw_yaml_from_disk(ed);
            ed.mode = EditorMode::RawYaml;
        }
    }

    pub fn switch_editor_to_structured(&mut self) {
        let Some(ed) = self.editor.as_ref() else {
            return;
        };
        if ed.mode == EditorMode::Structured {
            self.pending_discard.clear();
            return;
        }
        let dirty = ed.raw_yaml.is_dirty && !ed.is_read_only;
        self.guard_or_run(dirty, PendingMatchNavigation::SwitchToStructured);
    }

    fn switch_editor_to_structured_force(&mut self) {
        if let Some(key) = self.selected_key.clone() {
            if self.items.iter().any(|item| item.key() == key) {
                self.select_item_force(&key);
                return;
            }
        }
        if let Some(file) = self.editor.as_ref().map(|ed| ed.target_file.clone()) {
            if let Some(first_key) = self
                .items
                .iter()
                .find(|item| item.entry.file == file)
                .map(MatchItem::key)
            {
                self.select_item_force(&first_key);
                return;
            }
        }
        if let Some(ed) = self.editor.as_mut() {
            ed.mode = EditorMode::Structured;
            ed.raw_yaml.is_dirty = false;
            ed.is_dirty = false;
            ed.offer_raw_yaml = false;
            ed.validation_error = None;
        }
    }

    pub fn confirm_discard_pending(&mut self) {
        if let Some(action) = self.pending_discard.take() {
            self.apply_pending_navigation(action);
        }
    }

    pub fn cancel_discard_pending(&mut self) {
        self.pending_discard.clear();
    }

    pub fn save_and_continue_pending(&mut self) -> Result<String, String> {
        let pending = self.pending_discard.take();
        match self.save_editor() {
            Ok(msg) => {
                if let Some(nav) = pending {
                    self.apply_pending_navigation(nav);
                }
                Ok(msg)
            }
            Err(err) => {
                if let Some(nav) = pending {
                    self.pending_discard.set(nav);
                }
                Err(err)
            }
        }
    }

    pub fn refresh_clean_editor_from_disk(&mut self) {
        if self.has_unsaved_changes() {
            return;
        }
        let Some(mode) = self.editor.as_ref().map(|ed| ed.mode) else {
            return;
        };
        match mode {
            EditorMode::Structured => {
                if let Some(key) = self.selected_key.clone() {
                    if self.items.iter().any(|item| item.key() == key) {
                        self.select_item_force(&key);
                    } else if let Some(first) = self.items.first().map(MatchItem::key) {
                        self.select_item_force(&first);
                    } else {
                        self.selected_key = None;
                        self.editor = None;
                    }
                }
            }
            EditorMode::RawYaml => {
                if let Some(ed) = self.editor.as_mut() {
                    reset_raw_yaml_from_disk(ed);
                }
            }
        }
    }

    pub fn revert_editor(&mut self) {
        self.pending_discard.clear();
        let Some(ed) = self.editor.as_ref() else {
            return;
        };
        match ed.mode {
            EditorMode::Structured => {
                if let Some(key) = self.selected_key.clone() {
                    self.select_item_force(&key);
                } else {
                    self.editor = Some(MatchEditorState::new_draft(
                        ed.target_file.clone(),
                        ed.file_name.clone(),
                    ));
                }
            }
            EditorMode::RawYaml => {
                if let Some(ed) = self.editor.as_mut() {
                    reset_raw_yaml_from_disk(ed);
                }
            }
        }
    }
}

fn reset_raw_yaml_from_disk(ed: &mut MatchEditorState) {
    ed.raw_yaml.load_from_file(&ed.target_file, "matches:\n");
    ed.is_dirty = false;
    ed.offer_raw_yaml = false;
    ed.validation_error = None;
}
