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

use serde_norway::{Mapping, Number, Value};
use tempdir::TempDir;

use super::ops::normalize_new_profile_filename;
use super::schema::{SettingCategory, TOGGLE_KEY_OPTIONS};
use super::state::{update, PendingSettingsAction, SettingsMessage, SettingsState, SettingsTab};
use super::value::{format_mapping_summary, EffectiveSetting, ValueSource};
use super::SettingsAction;

fn setup_temp_settings() -> TempDir {
    let dir = TempDir::new("espanso_gui_settings_test").unwrap();
    let cfg_dir = dir.path().join("config");
    std::fs::create_dir_all(&cfg_dir).unwrap();
    std::fs::write(
        cfg_dir.join("default.yml"),
        "# Global Espanso Settings\nbackend: clipboard\nclipboard_threshold: 250\n",
    )
    .unwrap();
    std::fs::write(
        cfg_dir.join("vscode.yml"),
        "# VSCode overrides\nfilter_class: \"Code\"\nenable: false\n",
    )
    .unwrap();
    dir
}

fn draft(s: &mut SettingsState, key: &'static str, val: &str) {
    update(s, SettingsMessage::TextDraftChanged(key, val.to_string()));
}

fn select_tab(s: &mut SettingsState, tab: SettingsTab) {
    update(s, SettingsMessage::SelectTab(tab));
}

fn select_profile(s: &mut SettingsState, path: &Path) {
    update(s, SettingsMessage::SelectProfile(path.to_path_buf()));
}

fn commit(s: &mut SettingsState, key: &'static str) -> SettingsAction {
    update(s, SettingsMessage::CommitText(key))
}

fn save_pending(s: &mut SettingsState) -> SettingsAction {
    update(s, SettingsMessage::SaveAndContinuePending)
}

fn eff(s: &SettingsState, key: &str) -> EffectiveSetting {
    s.effective_setting(key).unwrap()
}

fn assert_ok(res: SettingsAction) {
    assert!(
        matches!(res, SettingsAction::NotifySuccess(_)),
        "expected NotifySuccess, got {res:?}"
    );
}

fn assert_err(res: SettingsAction) {
    assert!(
        matches!(res, SettingsAction::NotifyError(_)),
        "expected NotifyError, got {res:?}"
    );
}

#[test]
fn loads_default_and_app_profile_with_override_and_inheritance_detection() {
    let dir = setup_temp_settings();
    let mut state = SettingsState::new(dir.path().to_path_buf());

    assert_eq!(state.profiles.len(), 2);
    assert!(state.is_selected_default());
    assert_eq!(state.selected_profile_name(), "default.yml");

    let backend_default = state.effective_setting("backend").unwrap();
    assert_eq!(backend_default.source, ValueSource::Overridden);
    assert_eq!(backend_default.display_value, "Clipboard");

    let notif_default = state.effective_setting("show_notifications").unwrap();
    assert_eq!(notif_default.source, ValueSource::InheritedBuiltIn);
    assert_eq!(notif_default.display_value, "true");

    select_tab(
        &mut state,
        SettingsTab::Category(SettingCategory::AppMatching),
    );
    assert_eq!(state.visible_specs().len(), 0);

    let vscode_path = dir.path().join("config").join("vscode.yml");
    select_profile(&mut state, &vscode_path);
    assert!(!state.is_selected_default());
    assert_eq!(state.selected_profile_name(), "vscode.yml");

    let enable_eff = state.effective_setting("enable").unwrap();
    assert_eq!(enable_eff.source, ValueSource::Overridden);
    assert!(!enable_eff.effective_bool());

    let filter_class_eff = state.effective_setting("filter_class").unwrap();
    assert_eq!(filter_class_eff.source, ValueSource::Overridden);
    assert_eq!(filter_class_eff.display_value, "Code");

    let backend_app = state.effective_setting("backend").unwrap();
    assert_eq!(backend_app.source, ValueSource::InheritedFromDefault);
    assert_eq!(backend_app.display_value, "Clipboard");
    assert_eq!(backend_app.inherited_from_display, "Clipboard");

    let threshold_app = state.effective_setting("clipboard_threshold").unwrap();
    assert_eq!(threshold_app.source, ValueSource::InheritedFromDefault);
    assert_eq!(threshold_app.display_value, "250");

    let undo_app = state.effective_setting("undo_backspace").unwrap();
    assert_eq!(undo_app.source, ValueSource::InheritedBuiltIn);
    assert_eq!(undo_app.display_value, "true");
}

#[test]
fn setting_bool_enum_int_and_string_list_persists_comment_preserving_yaml() {
    let dir = setup_temp_settings();
    let default_yml = dir.path().join("config").join("default.yml");
    let mut state = SettingsState::new(dir.path().to_path_buf());

    assert_ok(update(
        &mut state,
        SettingsMessage::SetBool("show_icon", false),
    ));
    let toggle_ctrl = TOGGLE_KEY_OPTIONS
        .iter()
        .copied()
        .find(|o| o.yaml_value == "CTRL")
        .unwrap();
    assert_ok(update(
        &mut state,
        SettingsMessage::SetEnum("toggle_key", toggle_ctrl),
    ));

    draft(&mut state, "clipboard_threshold", "420");
    assert_ok(commit(&mut state, "clipboard_threshold"));
    draft(&mut state, "word_separators", r#"[" ", ",", "."]"#);
    assert_ok(commit(&mut state, "word_separators"));

    let disk = std::fs::read_to_string(&default_yml).unwrap();
    assert!(disk.contains("# Global Espanso Settings"));
    assert!(disk.contains("show_icon: false"));
    assert!(disk.contains("toggle_key: CTRL"));
    assert!(disk.contains("clipboard_threshold: 420"));
    assert!(disk.contains("word_separators:"));

    assert_eq!(eff(&state, "show_icon").source, ValueSource::Overridden);
    assert!(!eff(&state, "show_icon").effective_bool());
    assert_eq!(eff(&state, "toggle_key").display_value, "CTRL");
    assert_eq!(eff(&state, "clipboard_threshold").display_value, "420");
    assert_eq!(
        eff(&state, "word_separators").committed_text(),
        r#"[" ",",","."]"#
    );
}

#[test]
fn word_separators_preserves_spaces_commas_and_tabs_on_round_trip() {
    let dir = setup_temp_settings();
    let default_yml = dir.path().join("config").join("default.yml");
    let original = std::fs::read_to_string(&default_yml).unwrap();
    let mut state = SettingsState::new(dir.path().to_path_buf());

    draft(&mut state, "word_separators", "., ;, !");
    assert_err(commit(&mut state, "word_separators"));
    assert!(state
        .field_errors
        .get("word_separators")
        .is_some_and(|m| m.contains(r#"[" ", ",", "."]"#)));
    assert_eq!(std::fs::read_to_string(&default_yml).unwrap(), original);

    draft(&mut state, "word_separators", r#"[" ", ",", ".", "\t"]"#);
    assert_ok(commit(&mut state, "word_separators"));

    let eff = state.effective_setting("word_separators").unwrap();
    assert_eq!(
        eff.raw_value,
        Some(Value::Sequence(vec![
            Value::String(" ".to_string()),
            Value::String(",".to_string()),
            Value::String(".".to_string()),
            Value::String("\t".to_string()),
        ]))
    );
    assert_eq!(eff.committed_text(), r#"[" ",",",".","\t"]"#);

    let reloaded = SettingsState::new(dir.path().to_path_buf());
    assert_eq!(
        reloaded
            .effective_setting("word_separators")
            .unwrap()
            .committed_text(),
        r#"[" ",",",".","\t"]"#
    );
}

#[test]
fn commit_all_text_drafts_is_atomic_when_any_draft_is_invalid() {
    let dir = setup_temp_settings();
    let default_yml = dir.path().join("config").join("default.yml");
    let original = std::fs::read_to_string(&default_yml).unwrap();
    let mut state = SettingsState::new(dir.path().to_path_buf());

    draft(&mut state, "clipboard_threshold", "999");
    draft(&mut state, "pre_paste_delay", "not_an_int");

    assert_err(update(&mut state, SettingsMessage::CommitAllTextDrafts));
    assert_eq!(std::fs::read_to_string(&default_yml).unwrap(), original);
    assert!(state.field_errors.contains_key("pre_paste_delay"));
    assert!(!state.field_errors.contains_key("clipboard_threshold"));
    assert_eq!(state.draft_texts.len(), 2);

    draft(&mut state, "pre_paste_delay", "150");
    assert_ok(update(&mut state, SettingsMessage::CommitAllTextDrafts));
    assert!(!state.has_pending_text_drafts());

    let updated = std::fs::read_to_string(&default_yml).unwrap();
    assert!(updated.contains("clipboard_threshold: 999"));
    assert!(updated.contains("pre_paste_delay: 150"));
}

#[test]
fn text_draft_changed_backspacing_to_committed_value_clears_dirty_state() {
    let dir = setup_temp_settings();
    let mut state = SettingsState::new(dir.path().to_path_buf());

    draft(&mut state, "clipboard_threshold", "500");
    assert!(state.has_pending_text_drafts());

    draft(&mut state, "clipboard_threshold", "250");
    assert!(!state.has_pending_text_drafts());
    assert!(!state.has_unsaved_changes());

    draft(&mut state, "paste_shortcut", "CTRL+V");
    assert!(state.has_pending_text_drafts());
    draft(&mut state, "paste_shortcut", "");
    assert!(!state.has_pending_text_drafts());
}

#[test]
fn open_raw_yaml_for_profile_matches_canonical_paths() {
    let dir = setup_temp_settings();
    let default_yml = dir.path().join("config").join("default.yml");
    let vscode_yml = dir.path().join("config").join("vscode.yml");
    let canonical_default = std::fs::canonicalize(&default_yml).unwrap();
    let dot_vscode = dir.path().join("config").join(".").join("vscode.yml");

    let mut state = SettingsState::new(dir.path().to_path_buf());
    select_tab(&mut state, SettingsTab::RawYaml);
    state.set_raw_yaml_programmatic("enable: false\n");

    state.open_raw_yaml_for_profile(canonical_default);
    assert!(!state.pending_discard.is_active());

    state.open_raw_yaml_for_profile(dot_vscode);
    assert!(matches!(
        state.pending_discard.pending(),
        Some(PendingSettingsAction::OpenRawYamlProfile(_))
    ));
    update(&mut state, SettingsMessage::DiscardAndContinuePending);
    assert_eq!(state.selected_profile_path, vscode_yml);
    assert_eq!(state.active_tab, SettingsTab::RawYaml);
}

#[test]
fn resetting_overridden_key_removes_it_without_touching_comments() {
    let dir = setup_temp_settings();
    let vscode_yml = dir.path().join("config").join("vscode.yml");
    let mut state = SettingsState::new(dir.path().to_path_buf());

    select_profile(&mut state, &vscode_yml);
    assert_eq!(
        state.effective_setting("enable").unwrap().source,
        ValueSource::Overridden
    );
    assert_ok(update(&mut state, SettingsMessage::ResetKey("enable")));

    let disk = std::fs::read_to_string(&vscode_yml).unwrap();
    assert!(disk.contains("# VSCode overrides"));
    assert!(disk.contains("filter_class: \"Code\""));
    assert!(!disk.contains("enable:"));

    let enable_eff = state.effective_setting("enable").unwrap();
    assert_eq!(enable_eff.source, ValueSource::InheritedBuiltIn);
    assert!(enable_eff.effective_bool());
}

#[test]
fn creates_new_app_profile_and_rejects_path_traversal() {
    let dir = setup_temp_settings();
    let mut state = SettingsState::new(dir.path().to_path_buf());

    update(&mut state, SettingsMessage::ToggleNewProfileForm);
    update(
        &mut state,
        SettingsMessage::NewProfileNameChanged("../evil".into()),
    );
    assert_err(update(&mut state, SettingsMessage::CreateNewProfile));
    assert!(!dir.path().join("evil.yml").exists());
    assert!(state
        .new_profile
        .as_ref()
        .and_then(|d| d.error.as_ref())
        .is_some());

    update(
        &mut state,
        SettingsMessage::NewProfileNameChanged("default.yml".into()),
    );
    assert_err(update(&mut state, SettingsMessage::CreateNewProfile));

    update(
        &mut state,
        SettingsMessage::NewProfileNameChanged("alacritty".into()),
    );
    update(
        &mut state,
        SettingsMessage::NewProfileClassChanged("Alacritty".into()),
    );
    update(&mut state, SettingsMessage::NewProfileDisableToggled(true));
    assert_ok(update(&mut state, SettingsMessage::CreateNewProfile));

    let alacritty_yml = dir.path().join("config").join("alacritty.yml");
    assert!(alacritty_yml.is_file());
    assert_eq!(state.selected_profile_path, alacritty_yml);
    assert!(!state.is_selected_default());
    assert_eq!(eff(&state, "filter_class").display_value, "Alacritty");
    assert!(!eff(&state, "enable").effective_bool());
}

#[test]
fn rejects_deletion_of_default_and_respects_default_yaml_on_app_delete() {
    let dir = TempDir::new("espanso_gui_default_yaml_test").unwrap();
    let cfg_dir = dir.path().join("config");
    std::fs::create_dir_all(&cfg_dir).unwrap();
    let default_yaml = cfg_dir.join("default.yaml");
    let vscode_yml = cfg_dir.join("vscode.yml");
    std::fs::write(&default_yaml, "enable: true\n").unwrap();
    std::fs::write(&vscode_yml, "filter_class: \"Code\"\n").unwrap();

    let mut state = SettingsState::new(dir.path().to_path_buf());
    assert_eq!(state.selected_profile_path, default_yaml);
    assert_err(update(&mut state, SettingsMessage::RequestDeleteProfile));
    assert!(!state.confirm_delete_profile);
    assert_err(update(&mut state, SettingsMessage::ConfirmDeleteProfile));
    assert!(default_yaml.is_file());

    select_profile(&mut state, &vscode_yml);
    assert_eq!(
        update(&mut state, SettingsMessage::RequestDeleteProfile),
        SettingsAction::None
    );
    assert!(state.confirm_delete_profile);
    assert_ok(update(&mut state, SettingsMessage::ConfirmDeleteProfile));
    assert!(!vscode_yml.exists());
    assert!(state.is_selected_default());
    assert_eq!(state.selected_profile_path, default_yaml);
}

#[test]
fn raw_yaml_rejects_invalid_filter_regex_without_corrupting_disk() {
    let dir = setup_temp_settings();
    let vscode_yml = dir.path().join("config").join("vscode.yml");
    let original = std::fs::read_to_string(&vscode_yml).unwrap();
    let mut state = SettingsState::new(dir.path().to_path_buf());

    select_profile(&mut state, &vscode_yml);
    select_tab(&mut state, SettingsTab::RawYaml);

    state.set_raw_yaml_programmatic("filter_title: \"[unclosed\"\nenable: false\n");
    assert_err(update(&mut state, SettingsMessage::SaveRawYaml));
    assert!(state.raw_yaml.error.is_some());
    assert_eq!(std::fs::read_to_string(&vscode_yml).unwrap(), original);

    state.set_raw_yaml_programmatic("filter_title: \"VS ?Code\"\nenable: true\n");
    assert_ok(update(&mut state, SettingsMessage::SaveRawYaml));
    assert!(state.raw_yaml.error.is_none());
    assert!(!state.raw_yaml.is_dirty);
    assert_eq!(
        state
            .effective_setting("filter_title")
            .unwrap()
            .display_value,
        "VS ?Code"
    );
}

#[test]
fn raw_yaml_dirty_guards_structured_writes_tab_and_profile_switches() {
    let dir = setup_temp_settings();
    let default_yml = dir.path().join("config").join("default.yml");
    let vscode_yml = dir.path().join("config").join("vscode.yml");
    let original_default = std::fs::read_to_string(&default_yml).unwrap();
    let mut state = SettingsState::new(dir.path().to_path_buf());

    select_tab(&mut state, SettingsTab::RawYaml);
    let edited_yaml = "# Custom raw comment\nbackend: inject\nshow_icon: false\n";
    state.set_raw_yaml_programmatic(edited_yaml);
    assert!(state.raw_yaml.is_dirty);

    select_tab(&mut state, SettingsTab::Category(SettingCategory::General));
    assert_eq!(state.active_tab, SettingsTab::RawYaml);
    assert!(state.pending_discard.is_active());
    update(&mut state, SettingsMessage::CancelPendingAction);
    assert!(!state.pending_discard.is_active());

    select_profile(&mut state, &vscode_yml);
    assert_eq!(state.selected_profile_path, default_yml);
    assert!(state.pending_discard.is_active());
    update(&mut state, SettingsMessage::CancelPendingAction);

    // Structured writes refuse to touch disk and do not set pending_discard
    assert_err(update(
        &mut state,
        SettingsMessage::SetBool("show_icon", true),
    ));
    assert!(!state.pending_discard.is_active());
    assert_eq!(
        std::fs::read_to_string(&default_yml).unwrap(),
        original_default
    );

    assert_err(update(&mut state, SettingsMessage::ResetKey("backend")));
    draft(&mut state, "clipboard_threshold", "333");
    assert_err(commit(&mut state, "clipboard_threshold"));
    assert_err(update(&mut state, SettingsMessage::ReloadFromDisk));
    assert!(state.raw_yaml.is_dirty);
    assert_eq!(state.raw_yaml.text(), edited_yaml);

    select_profile(&mut state, &vscode_yml);
    assert_ok(save_pending(&mut state));
    assert_eq!(state.selected_profile_path, vscode_yml);
    assert!(!state.raw_yaml.is_dirty);
    assert_eq!(std::fs::read_to_string(&default_yml).unwrap(), edited_yaml);
}

#[test]
fn select_profile_and_raw_yaml_tab_guard_uncommitted_text_drafts() {
    let dir = setup_temp_settings();
    let default_yml = dir.path().join("config").join("default.yml");
    let vscode_yml = dir.path().join("config").join("vscode.yml");
    let original_default = std::fs::read_to_string(&default_yml).unwrap();
    let mut state = SettingsState::new(dir.path().to_path_buf());
    let initial_tab = state.active_tab;

    draft(&mut state, "clipboard_threshold", "not_a_number");
    select_tab(&mut state, SettingsTab::RawYaml);
    assert_eq!(state.active_tab, initial_tab);
    assert!(matches!(
        state.pending_discard.pending(),
        Some(PendingSettingsAction::SelectTab(SettingsTab::RawYaml))
    ));

    assert_err(save_pending(&mut state));
    assert_eq!(state.active_tab, initial_tab);
    assert!(state.field_errors.contains_key("clipboard_threshold"));
    assert_eq!(
        std::fs::read_to_string(&default_yml).unwrap(),
        original_default
    );

    assert_eq!(
        update(&mut state, SettingsMessage::DiscardAndContinuePending),
        SettingsAction::None
    );
    assert_eq!(state.active_tab, SettingsTab::RawYaml);
    assert!(!state.has_pending_text_drafts());

    select_tab(&mut state, initial_tab);
    draft(&mut state, "clipboard_threshold", "555");
    select_profile(&mut state, &vscode_yml);
    assert_eq!(state.selected_profile_path, default_yml);
    assert_ok(save_pending(&mut state));
    assert_eq!(state.selected_profile_path, vscode_yml);
    assert!(std::fs::read_to_string(&default_yml)
        .unwrap()
        .contains("clipboard_threshold: 555"));
}

#[test]
fn format_mapping_summary_and_filename_sanitizer_handle_all_types() {
    let mut map = Mapping::new();
    map.insert(Value::String("layout".into()), Value::String("us".into()));
    map.insert(
        Value::String("variant".into()),
        Value::Number(Number::from(2)),
    );
    map.insert(Value::String("strict".into()), Value::Bool(true));
    assert_eq!(
        format_mapping_summary(&map),
        "layout=us, variant=2, strict=true"
    );

    let bad_names = [
        "",
        "   ",
        "bad\0",
        "bad\n",
        "a/b",
        "a\\b",
        "a:b",
        "a*b",
        "a?b",
        "a\"b",
        "a<b",
        "a>b",
        "a|b",
        "..",
        ".",
        ".hidden",
        "foo.",
        "foo ",
        "foo .yml",
        "COM1",
        "default.yml",
    ];
    for bad in bad_names {
        assert!(normalize_new_profile_filename(bad).is_err());
    }
    assert_eq!(
        normalize_new_profile_filename("alacritty").unwrap(),
        "alacritty.yml"
    );
}
