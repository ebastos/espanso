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
use std::sync::Arc;

use espanso_config::edit::yaml_patch::format_yaml_match;
use espanso_config::edit::{MatchEntryRef, YAMLMatch, YAMLVariable};
use iced::widget::text_editor;
use serde_norway::Mapping;

use crate::views::raw_yaml::RawYamlEditor;

pub use super::types::{
    CauseMode, EditorMode, EffectMode, ForceModeChoice, ParamEntry, UppercaseStyleChoice,
    VariableDraft, VariableTypeChoice,
};

#[derive(Debug, Clone)]
pub enum EditorMessage {
    CauseModeChanged(CauseMode),
    TriggerChanged(usize, String),
    AddTrigger,
    RemoveTrigger(usize),
    RegexChanged(String),
    WordToggled(bool),
    LeftWordToggled(bool),
    RightWordToggled(bool),
    PropagateCaseToggled(bool),
    UppercaseStyleChanged(UppercaseStyleChoice),
    ForceModeChanged(ForceModeChoice),
    EffectModeChanged(EffectMode),
    TextEditorAction(text_editor::Action),
    ParagraphToggled(bool),
    ImagePathChanged(String),
    AddVariable,
    RemoveVariable(usize),
    VariableNameChanged(usize, String),
    VariableTypeChanged(usize, VariableTypeChoice),
    VariableCustomTypeChanged(usize, String),
    AddVariableParam(usize),
    RemoveVariableParam(usize, usize),
    VariableParamKeyChanged(usize, usize, String),
    VariableParamValueChanged(usize, usize, String),
    InsertVariableIntoText(usize),
    LabelChanged(String),
    SearchTermsChanged(String),
    ToggleYamlPreview,
    RawYamlAction(text_editor::Action),
}

pub struct MatchEditorState {
    pub target_file: PathBuf,
    pub file_name: String,
    pub match_index: Option<usize>,
    pub is_read_only: bool,
    pub is_dirty: bool,
    pub confirm_delete: bool,
    pub validation_error: Option<String>,
    pub offer_raw_yaml: bool,
    pub mode: EditorMode,
    pub show_yaml_preview: bool,
    pub cause_mode: CauseMode,
    pub triggers: Vec<String>,
    pub regex: String,
    pub word: bool,
    pub left_word: bool,
    pub right_word: bool,
    pub propagate_case: bool,
    pub uppercase_style: UppercaseStyleChoice,
    pub force_mode: ForceModeChoice,
    pub effect_mode: EffectMode,
    pub text_content: text_editor::Content,
    pub paragraph: bool,
    pub image_path: String,
    pub resolved_image_preview: Option<PathBuf>,
    pub form_fields_raw: Option<Mapping>,
    pub vars: Vec<VariableDraft>,
    pub label: String,
    pub search_terms: String,
    pub raw_yaml: RawYamlEditor,
}

impl MatchEditorState {
    #[must_use]
    pub fn new_draft(target_file: PathBuf, file_name: String) -> Self {
        Self {
            target_file,
            file_name,
            match_index: None,
            is_read_only: false,
            is_dirty: false,
            confirm_delete: false,
            validation_error: None,
            offer_raw_yaml: false,
            mode: EditorMode::Structured,
            show_yaml_preview: false,
            cause_mode: CauseMode::Triggers,
            triggers: vec![String::new()],
            regex: String::new(),
            word: false,
            left_word: false,
            right_word: false,
            propagate_case: false,
            uppercase_style: UppercaseStyleChoice::Default,
            force_mode: ForceModeChoice::Auto,
            effect_mode: EffectMode::PlainText,
            text_content: text_editor::Content::new(),
            paragraph: false,
            image_path: String::new(),
            resolved_image_preview: None,
            form_fields_raw: None,
            vars: Vec::new(),
            label: String::new(),
            search_terms: String::new(),
            raw_yaml: RawYamlEditor::new(),
        }
    }

    #[must_use]
    pub fn from_entry(
        entry: &MatchEntryRef,
        file_name: String,
        is_read_only: bool,
        config_dir: &Path,
    ) -> Self {
        let parsed = &entry.parsed;
        let (cause_mode, triggers, regex) = if let Some(regex) = &parsed.regex {
            (CauseMode::Regex, vec![String::new()], regex.clone())
        } else if let Some(triggers) = &parsed.triggers {
            let list = if triggers.is_empty() {
                vec![String::new()]
            } else {
                triggers.clone()
            };
            (CauseMode::Triggers, list, String::new())
        } else if let Some(trigger) = &parsed.trigger {
            (CauseMode::Triggers, vec![trigger.clone()], String::new())
        } else {
            (CauseMode::Triggers, vec![String::new()], String::new())
        };

        let (effect_mode, text_str, image_path) = if let Some(replace) = &parsed.replace {
            (EffectMode::PlainText, replace.clone(), String::new())
        } else if let Some(markdown) = &parsed.markdown {
            (EffectMode::Markdown, markdown.clone(), String::new())
        } else if let Some(html) = &parsed.html {
            (EffectMode::Html, html.clone(), String::new())
        } else if let Some(img) = &parsed.image_path {
            (EffectMode::Image, String::new(), img.clone())
        } else if let Some(form) = &parsed.form {
            (EffectMode::Form, form.clone(), String::new())
        } else {
            (EffectMode::PlainText, String::new(), String::new())
        };

        let mut text_content = text_editor::Content::with_text(&text_str);
        text_content.perform(text_editor::Action::Move(text_editor::Motion::DocumentEnd));

        let mut state = Self::new_draft(entry.file.clone(), file_name);
        state.match_index = Some(entry.index);
        state.is_read_only = is_read_only;
        state.cause_mode = cause_mode;
        state.triggers = triggers;
        state.regex = regex;
        state.word = parsed.word.unwrap_or(false);
        state.left_word = parsed.left_word.unwrap_or(false);
        state.right_word = parsed.right_word.unwrap_or(false);
        state.propagate_case = parsed.propagate_case.unwrap_or(false);
        state.uppercase_style = UppercaseStyleChoice::from_yaml(parsed.uppercase_style.as_deref());
        state.force_mode =
            ForceModeChoice::from_yaml(parsed.force_mode.as_deref(), parsed.force_clipboard);
        state.effect_mode = effect_mode;
        state.text_content = text_content;
        state.paragraph = parsed.paragraph.unwrap_or(false);
        state.image_path = image_path;
        state.form_fields_raw.clone_from(&parsed.form_fields);
        state.vars = parsed
            .vars
            .as_deref()
            .unwrap_or_default()
            .iter()
            .map(VariableDraft::from_yaml)
            .collect();
        state.label = parsed.label.clone().unwrap_or_default();
        state.search_terms = parsed
            .search_terms
            .as_deref()
            .unwrap_or_default()
            .join(", ");
        state.resolve_image_preview(config_dir);
        state
    }

    #[must_use]
    pub fn from_raw_file(
        target_file: PathBuf,
        file_name: String,
        is_read_only: bool,
        content: &str,
    ) -> Self {
        let mut state = Self::new_draft(target_file, file_name);
        state.is_read_only = is_read_only;
        state.mode = EditorMode::RawYaml;
        state.raw_yaml.load_str(content);
        state
    }

    #[must_use]
    pub fn has_unsaved_changes(&self) -> bool {
        !self.is_read_only && (self.is_dirty || self.raw_yaml.is_dirty)
    }

    pub fn resolve_image_preview(&mut self, config_dir: &Path) {
        self.resolved_image_preview = resolve_preview_path(config_dir, &self.image_path);
    }

    fn mark_dirty(&mut self) {
        self.is_dirty = true;
        self.validation_error = None;
        self.offer_raw_yaml = false;
    }

    pub fn apply(&mut self, msg: EditorMessage, config_dir: &Path) {
        match msg {
            EditorMessage::ToggleYamlPreview => {
                self.show_yaml_preview = !self.show_yaml_preview;
                return;
            }
            EditorMessage::TextEditorAction(action) => {
                let is_edit = action.is_edit();
                if self.is_read_only && is_edit {
                    return;
                }
                self.text_content.perform(action);
                if is_edit {
                    self.mark_dirty();
                }
                return;
            }
            EditorMessage::RawYamlAction(action) => {
                let is_edit = action.is_edit();
                self.raw_yaml.perform(action, self.is_read_only);
                if !self.is_read_only && is_edit {
                    self.validation_error = None;
                    self.offer_raw_yaml = false;
                }
                return;
            }
            _ => {}
        }

        if self.is_read_only {
            return;
        }

        match msg {
            EditorMessage::CauseModeChanged(m) => self.cause_mode = m,
            EditorMessage::TriggerChanged(i, v) => {
                let Some(slot) = self.triggers.get_mut(i) else {
                    return;
                };
                *slot = v;
            }
            EditorMessage::AddTrigger => self.triggers.push(String::new()),
            EditorMessage::RemoveTrigger(i) => {
                if self.triggers.len() <= 1 || i >= self.triggers.len() {
                    return;
                }
                self.triggers.remove(i);
            }
            EditorMessage::RegexChanged(v) => self.regex = v,
            EditorMessage::WordToggled(v) => self.word = v,
            EditorMessage::LeftWordToggled(v) => self.left_word = v,
            EditorMessage::RightWordToggled(v) => self.right_word = v,
            EditorMessage::PropagateCaseToggled(v) => self.propagate_case = v,
            EditorMessage::UppercaseStyleChanged(c) => self.uppercase_style = c,
            EditorMessage::ForceModeChanged(c) => self.force_mode = c,
            EditorMessage::EffectModeChanged(m) => {
                self.effect_mode = m;
                if m == EffectMode::Image {
                    self.resolve_image_preview(config_dir);
                }
            }
            EditorMessage::ParagraphToggled(v) => self.paragraph = v,
            EditorMessage::ImagePathChanged(p) => {
                self.image_path = p;
                self.resolve_image_preview(config_dir);
            }
            EditorMessage::AddVariable => self.vars.push(VariableDraft::new(self.vars.len())),
            EditorMessage::RemoveVariable(i) => {
                if i >= self.vars.len() {
                    return;
                }
                self.vars.remove(i);
            }
            EditorMessage::VariableNameChanged(i, n) => {
                let Some(v) = self.vars.get_mut(i) else {
                    return;
                };
                v.name = n;
            }
            EditorMessage::VariableTypeChanged(i, c) => {
                let Some(v) = self.vars.get_mut(i) else {
                    return;
                };
                v.params = c.default_params();
                v.var_type = c;
            }
            EditorMessage::VariableCustomTypeChanged(i, custom) => {
                let Some(v) = self.vars.get_mut(i) else {
                    return;
                };
                v.var_type = VariableTypeChoice::Custom(custom);
            }
            EditorMessage::AddVariableParam(i) => {
                let Some(v) = self.vars.get_mut(i) else {
                    return;
                };
                v.params.push(ParamEntry::new("", ""));
            }
            EditorMessage::RemoveVariableParam(vi, pi) => {
                let Some(v) = self.vars.get_mut(vi) else {
                    return;
                };
                if pi >= v.params.len() {
                    return;
                }
                v.params.remove(pi);
            }
            EditorMessage::VariableParamKeyChanged(vi, pi, k) => {
                let Some(p) = self.vars.get_mut(vi).and_then(|v| v.params.get_mut(pi)) else {
                    return;
                };
                p.key = k;
            }
            EditorMessage::VariableParamValueChanged(vi, pi, val) => {
                let Some(p) = self.vars.get_mut(vi).and_then(|v| v.params.get_mut(pi)) else {
                    return;
                };
                p.value = val;
            }
            EditorMessage::InsertVariableIntoText(i) => {
                let Some(trimmed) = self.vars.get(i).map(|v| v.name.trim().to_string()) else {
                    return;
                };
                if trimmed.is_empty() {
                    return;
                }
                let token = format!("{{{{{trimmed}}}}}");
                self.text_content
                    .perform(text_editor::Action::Edit(text_editor::Edit::Paste(
                        Arc::new(token),
                    )));
            }
            EditorMessage::LabelChanged(l) => self.label = l,
            EditorMessage::SearchTermsChanged(t) => self.search_terms = t,
            EditorMessage::ToggleYamlPreview
            | EditorMessage::TextEditorAction(_)
            | EditorMessage::RawYamlAction(_) => return,
        }
        self.mark_dirty();
    }

    #[cfg(test)]
    pub fn set_text_programmatic(&mut self, text: &str) {
        self.text_content = text_editor::Content::with_text(text);
        self.text_content
            .perform(text_editor::Action::Move(text_editor::Motion::DocumentEnd));
        self.mark_dirty();
    }

    #[cfg(test)]
    pub fn set_raw_yaml_programmatic(&mut self, yaml: &str) {
        self.raw_yaml.set_programmatic(yaml);
        self.validation_error = None;
        self.offer_raw_yaml = false;
    }

    pub fn to_yaml_match(&self) -> Result<YAMLMatch, String> {
        let mut out = YAMLMatch::default();
        match self.cause_mode {
            CauseMode::Triggers => {
                let cleaned: Vec<String> = self
                    .triggers
                    .iter()
                    .filter(|t| !t.is_empty())
                    .cloned()
                    .collect();
                match cleaned.len() {
                    0 => return Err("At least one non-empty trigger is required.".to_string()),
                    1 => out.trigger = Some(cleaned[0].clone()),
                    _ => out.triggers = Some(cleaned),
                }
            }
            CauseMode::Regex => {
                let trimmed = self.regex.trim();
                if trimmed.is_empty() {
                    return Err("Regex pattern cannot be empty.".to_string());
                }
                out.regex = Some(trimmed.to_string());
            }
        }

        let body = self.text_content.text();
        match self.effect_mode {
            EffectMode::PlainText => out.replace = Some(body),
            EffectMode::Markdown => {
                out.markdown = Some(body);
                out.paragraph = self.paragraph.then_some(true);
            }
            EffectMode::Html => out.html = Some(body),
            EffectMode::Image => {
                let path = self.image_path.trim();
                if path.is_empty() {
                    return Err("Image path cannot be empty.".to_string());
                }
                out.image_path = Some(path.to_string());
            }
            EffectMode::Form => {
                if body.trim().is_empty() {
                    return Err("Form layout cannot be empty.".to_string());
                }
                out.form = Some(body);
                out.form_fields.clone_from(&self.form_fields_raw);
            }
        }

        let parsed_vars: Vec<YAMLVariable> = self
            .vars
            .iter()
            .map(VariableDraft::to_yaml)
            .collect::<Result<_, _>>()?;
        if !parsed_vars.is_empty() {
            out.vars = Some(parsed_vars);
        }

        let label = self.label.trim();
        if !label.is_empty() {
            out.label = Some(label.to_string());
        }
        let terms: Vec<String> = self
            .search_terms
            .split(',')
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(ToString::to_string)
            .collect();
        if !terms.is_empty() {
            out.search_terms = Some(terms);
        }

        out.word = self.word.then_some(true);
        out.left_word = self.left_word.then_some(true);
        out.right_word = self.right_word.then_some(true);
        out.propagate_case = self.propagate_case.then_some(true);
        out.uppercase_style = self
            .propagate_case
            .then(|| self.uppercase_style.to_yaml())
            .flatten();
        out.force_mode = self.force_mode.to_yaml();
        Ok(out)
    }

    #[must_use]
    pub fn yaml_preview(&self) -> String {
        match self.to_yaml_match() {
            Ok(yaml_match) => format_yaml_match(&yaml_match, 2),
            Err(err) => format!("# Incomplete match:\n# {err}"),
        }
    }
}

fn resolve_preview_path(config_dir: &Path, raw_path: &str) -> Option<PathBuf> {
    let trimmed = raw_path.trim();
    if trimmed.is_empty() {
        return None;
    }
    let expanded = if trimmed.contains("$CONFIG") || trimmed.contains("%CONFIG%") {
        let base = config_dir
            .canonicalize()
            .unwrap_or_else(|_| config_dir.to_path_buf());
        let base_str = base.to_string_lossy();
        trimmed
            .replace("$CONFIG", &base_str)
            .replace("%CONFIG%", &base_str)
    } else {
        trimmed.to_string()
    };
    let normalized = if cfg!(target_os = "windows") {
        expanded.replace('/', "\\")
    } else {
        expanded
    };
    let path = PathBuf::from(normalized);
    path.is_file().then_some(path)
}
