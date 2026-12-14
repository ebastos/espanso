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

use espanso_config::edit::{
    add_match, remove_match, save_raw_yaml, update_match, ConfigEditError, FileKind,
};

use super::editor::{EditorMode, MatchEditorState};
use super::items::{MatchItem, MatchKey};
use super::state::{FileFilter, MatchesState, MATCH_PAGE_SIZE};
use crate::views::sanitize_new_yaml_filename;

impl MatchesState {
    pub fn save_editor(&mut self) -> Result<String, String> {
        let Some(ed) = self.editor.as_mut() else {
            return Err("No match selected.".to_string());
        };
        if ed.is_read_only {
            return Err(set_editor_error(
                ed,
                "Package matches are read-only and cannot be edited.".to_string(),
            ));
        }

        let target_file = ed.target_file.clone();
        let file_name = ed.file_name.clone();
        if let Err(msg) = ensure_parent_dir(&target_file) {
            return Err(set_editor_error(ed, msg));
        }

        match ed.mode {
            EditorMode::Structured => {
                let yaml_match = match ed.to_yaml_match() {
                    Ok(m) => m,
                    Err(err) => return Err(set_editor_error(ed, err)),
                };
                let match_index = ed.match_index;
                let res = match match_index {
                    Some(idx) => update_match(&target_file, idx, &yaml_match),
                    None => add_match(&target_file, &yaml_match),
                };
                match res {
                    Ok(summary) => {
                        let saved_index =
                            match_index.unwrap_or_else(|| summary.match_count.saturating_sub(1));
                        self.pending_discard.clear();
                        self.reload_from_disk();
                        self.select_item_force(&MatchKey {
                            file: target_file,
                            index: saved_index,
                        });
                        Ok(format!("Saved match in {file_name}"))
                    }
                    Err(ConfigEditError::UnsupportedStructure(details)) => {
                        Err(handle_unsupported_structure(ed, &target_file, &details))
                    }
                    Err(err) => Err(set_editor_error(ed, err.to_string())),
                }
            }
            EditorMode::RawYaml => match ed.raw_yaml.save(&target_file, FileKind::Match) {
                Ok(()) => {
                    self.pending_discard.clear();
                    self.reload_from_disk();
                    if self
                        .selected_key
                        .as_ref()
                        .is_some_and(|k| !self.items.iter().any(|i| &i.key() == k))
                    {
                        self.selected_key = None;
                    }
                    if let Some(ed) = self.editor.as_mut() {
                        ed.is_dirty = false;
                        ed.offer_raw_yaml = false;
                        ed.validation_error = None;
                    }
                    Ok(format!("Saved {file_name}"))
                }
                Err(err) => Err(set_editor_error(ed, err.to_string())),
            },
        }
    }

    pub fn delete_selected_match(&mut self) -> Result<String, String> {
        let Some(ed) = self.editor.as_mut() else {
            return Err("No match selected.".to_string());
        };
        if ed.is_read_only {
            return Err(set_editor_error(
                ed,
                "Package matches are read-only and cannot be deleted.".to_string(),
            ));
        }
        let Some(idx) = ed.match_index else {
            return Err("Cannot delete an unsaved draft.".to_string());
        };

        let target_file = ed.target_file.clone();
        let file_name = ed.file_name.clone();
        match remove_match(&target_file, idx) {
            Ok(_) => {
                self.pending_discard.clear();
                self.reload_from_disk();
                let next_key = self
                    .items
                    .iter()
                    .find(|i| i.entry.file == target_file && i.entry.index >= idx)
                    .or_else(|| self.items.iter().rfind(|i| i.entry.file == target_file))
                    .or_else(|| self.items.first())
                    .map(MatchItem::key);
                if let Some(key) = next_key {
                    self.select_item_force(&key);
                } else {
                    self.selected_key = None;
                    self.editor = None;
                }
                Ok(format!("Deleted match from {file_name}"))
            }
            Err(ConfigEditError::UnsupportedStructure(details)) => {
                Err(handle_unsupported_structure(ed, &target_file, &details))
            }
            Err(err) => Err(set_editor_error(ed, err.to_string())),
        }
    }

    pub fn create_new_file(&mut self) -> Result<String, String> {
        let Some(raw_name) = self.new_file_input.as_deref() else {
            return Err("Enter a file name first.".to_string());
        };
        let sanitized = sanitize_new_yaml_filename(raw_name, "emails.yml").inspect_err(|err| {
            self.new_file_error = Some(err.clone());
        })?;
        let match_dir = self.config_dir.join("match");
        let target_path = match_dir.join(&sanitized);
        if target_path.exists() {
            let msg = format!("File '{sanitized}' already exists.");
            self.new_file_error = Some(msg.clone());
            return Err(msg);
        }
        std::fs::create_dir_all(&match_dir).map_err(|err| {
            let msg = format!("Failed to create match directory: {err}");
            self.new_file_error = Some(msg.clone());
            msg
        })?;
        save_raw_yaml(&target_path, FileKind::Match, "matches:\n").map_err(|err| {
            let msg = format!("Failed to create '{sanitized}': {err}");
            self.new_file_error = Some(msg.clone());
            msg
        })?;

        self.new_file_input = None;
        self.new_file_error = None;
        self.reload_from_disk();
        if !self.has_unsaved_changes() {
            self.selected_file_filter = FileFilter::File(target_path.clone());
            self.visible_limit = MATCH_PAGE_SIZE;
            self.rebuild_filtered_indices();
            self.selected_key = None;
            self.editor = Some(MatchEditorState::new_draft(target_path, sanitized.clone()));
        }
        Ok(format!("Created match/{sanitized}"))
    }
}

pub fn path_is_within(base: &Path, candidate: &Path) -> bool {
    if candidate.starts_with(base) {
        return true;
    }
    let Ok(cbase) = std::fs::canonicalize(base) else {
        return false;
    };
    if let Ok(ccand) = std::fs::canonicalize(candidate) {
        return ccand.starts_with(&cbase);
    }
    candidate
        .parent()
        .and_then(|p| std::fs::canonicalize(p).ok())
        .is_some_and(|cp| cp.starts_with(&cbase))
}

fn ensure_parent_dir(path: &Path) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|err| format!("Failed to create directory: {err}"))?;
    }
    Ok(())
}

fn set_editor_error(editor: &mut MatchEditorState, msg: String) -> String {
    editor.validation_error = Some(msg.clone());
    msg
}

fn handle_unsupported_structure(
    editor: &mut MatchEditorState,
    target_file: &Path,
    details: &str,
) -> String {
    editor.raw_yaml.load_from_file(target_file, "");
    editor.offer_raw_yaml = true;
    set_editor_error(
        editor,
        format!("This file uses a YAML layout that requires the Raw YAML Editor: {details}"),
    )
}
