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

use espanso_config::edit::{save_raw_yaml, ConfigEditError, FileKind};
use iced::widget::text_editor;

pub struct RawYamlEditor {
    pub content: text_editor::Content,
    pub is_dirty: bool,
    pub error: Option<String>,
}

impl Default for RawYamlEditor {
    fn default() -> Self {
        Self::new()
    }
}

impl RawYamlEditor {
    #[must_use]
    pub fn new() -> Self {
        Self {
            content: text_editor::Content::new(),
            is_dirty: false,
            error: None,
        }
    }

    pub fn load_str(&mut self, text: &str) {
        self.content = text_editor::Content::with_text(text);
        self.is_dirty = false;
        self.error = None;
    }

    pub fn load_from_file(&mut self, path: &Path, fallback: &str) {
        let text = std::fs::read_to_string(path).unwrap_or_else(|_| fallback.to_string());
        self.load_str(&text);
    }

    pub fn perform(&mut self, action: text_editor::Action, read_only: bool) {
        let is_edit = action.is_edit();
        if read_only && is_edit {
            return;
        }
        self.content.perform(action);
        if is_edit {
            self.is_dirty = true;
            self.error = None;
        }
    }

    #[must_use]
    pub fn text(&self) -> String {
        self.content.text()
    }

    pub fn save(&mut self, path: &Path, kind: FileKind) -> Result<(), ConfigEditError> {
        let yaml = self.text();
        match save_raw_yaml(path, kind, &yaml) {
            Ok(()) => {
                self.is_dirty = false;
                self.error = None;
                Ok(())
            }
            Err(err) => {
                self.error = Some(err.to_string());
                Err(err)
            }
        }
    }

    #[cfg(test)]
    pub fn set_programmatic(&mut self, text: &str) {
        self.content = text_editor::Content::with_text(text);
        self.is_dirty = true;
        self.error = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempdir::TempDir;

    #[test]
    fn read_only_allows_navigation_and_blocks_edits() {
        let mut editor = RawYamlEditor::new();
        editor.load_str("matches:\n  - trigger: \":a\"\n    replace: \"b\"\n");
        assert!(!editor.is_dirty);

        editor.perform(text_editor::Action::SelectAll, true);
        assert!(editor.content.selection().is_some());
        assert!(!editor.is_dirty);

        editor.perform(
            text_editor::Action::Edit(text_editor::Edit::Insert('X')),
            true,
        );
        assert!(!editor.is_dirty);
        assert!(!editor.text().contains('X'));
    }

    #[test]
    fn editable_tracks_dirty_and_saves_validated_yaml() {
        let dir = TempDir::new("espanso_gui_raw_yaml_test").unwrap();
        let file = dir.path().join("base.yml");
        let mut editor = RawYamlEditor::new();
        editor.load_from_file(&file, "matches: []\n");
        assert_eq!(editor.text(), "matches: []\n");

        editor.perform(text_editor::Action::SelectAll, false);
        editor.perform(
            text_editor::Action::Edit(text_editor::Edit::Insert('x')),
            false,
        );
        assert!(editor.is_dirty);
        assert!(editor.save(&file, FileKind::Match).is_err());
        assert!(editor.error.is_some());
        assert!(editor.is_dirty);

        editor.set_programmatic("matches:\n  - trigger: \":ok\"\n    replace: \"yes\"\n");
        assert!(editor.save(&file, FileKind::Match).is_ok());
        assert!(!editor.is_dirty);
        assert!(editor.error.is_none());
        assert!(std::fs::read_to_string(&file).unwrap().contains(":ok"));
    }
}
