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

use iced::widget::text_editor;
use serde_norway::Value;
use tempdir::TempDir;

use super::editor::{EditorMessage, EditorMode, VariableTypeChoice};
use super::state::{FileFilter, PendingMatchNavigation};
use super::{update, MatchesAction, MatchesMessage, MatchesState};

fn setup_temp_config() -> TempDir {
    let dir = TempDir::new("espanso_gui_matches_test").unwrap();
    let match_dir = dir.path().join("match");
    std::fs::create_dir_all(&match_dir).unwrap();
    std::fs::write(
        match_dir.join("base.yml"),
        "# Keep this comment\nmatches:\n  - trigger: \":hi\"\n    replace: \"hello world\"\n  - trigger: \":sig\"\n    label: \"Email signature\"\n    replace: \"Best regards\"\n",
    )
    .unwrap();
    dir
}

fn edit(state: &mut MatchesState, msg: EditorMessage) {
    update(state, MatchesMessage::Edit(msg));
}

#[test]
fn loads_and_filters_matches_from_temp_dir() {
    let dir = setup_temp_config();
    let mut state = MatchesState::new(dir.path().to_path_buf());
    assert_eq!(
        (
            state.files.len(),
            state.items.len(),
            state.filtered_items().len()
        ),
        (1, 2, 2)
    );

    update(
        &mut state,
        MatchesMessage::SearchChanged("signature".into()),
    );
    let filtered = state.filtered_items();
    assert_eq!(filtered.len(), 1);
    assert_eq!(filtered[0].triggers_display, vec![":sig"]);

    update(&mut state, MatchesMessage::SearchChanged(String::new()));
    assert_eq!(state.filtered_items().len(), 2);
}

#[test]
fn creates_new_match_preserving_existing_comments() {
    let dir = setup_temp_config();
    let base_yml = dir.path().join("match").join("base.yml");
    let mut state = MatchesState::new(dir.path().to_path_buf());

    update(&mut state, MatchesMessage::NewMatch);
    edit(&mut state, EditorMessage::TriggerChanged(0, ":brb".into()));
    state
        .editor
        .as_mut()
        .unwrap()
        .set_text_programmatic("Be right back!");
    edit(&mut state, EditorMessage::WordToggled(true));

    assert!(matches!(
        update(&mut state, MatchesMessage::Save),
        MatchesAction::NotifySuccess(_)
    ));
    assert_eq!(state.items.len(), 3);
    let disk = std::fs::read_to_string(&base_yml).unwrap();
    assert!(disk.contains("# Keep this comment"));
    assert!(
        disk.contains(":brb") && disk.contains("Be right back!") && disk.contains("word: true")
    );
}

#[test]
fn edits_existing_match_in_place() {
    let dir = setup_temp_config();
    let base_yml = dir.path().join("match").join("base.yml");
    let mut state = MatchesState::new(dir.path().to_path_buf());

    let first_key = state.items[0].key();
    update(&mut state, MatchesMessage::SelectMatch(first_key));
    state
        .editor
        .as_mut()
        .unwrap()
        .set_text_programmatic("hello updated");
    assert!(matches!(
        update(&mut state, MatchesMessage::Save),
        MatchesAction::NotifySuccess(_)
    ));

    let disk = std::fs::read_to_string(&base_yml).unwrap();
    assert!(disk.contains("# Keep this comment"));
    assert!(disk.contains("hello updated") && disk.contains("Best regards"));
}

#[test]
fn deletes_match_with_confirmation_and_preserves_neighbors() {
    let dir = setup_temp_config();
    let base_yml = dir.path().join("match").join("base.yml");
    let mut state = MatchesState::new(dir.path().to_path_buf());

    let first_key = state.items[0].key();
    update(&mut state, MatchesMessage::SelectMatch(first_key));
    update(&mut state, MatchesMessage::RequestDelete);
    assert!(state.editor.as_ref().unwrap().confirm_delete);
    assert!(matches!(
        update(&mut state, MatchesMessage::ConfirmDelete),
        MatchesAction::NotifySuccess(_)
    ));
    assert_eq!(state.items.len(), 1);

    let disk = std::fs::read_to_string(&base_yml).unwrap();
    assert!(disk.contains("# Keep this comment") && !disk.contains(":hi") && disk.contains(":sig"));
}

#[test]
fn detects_trigger_conflicts_and_guards_read_only_packages() {
    let dir = setup_temp_config();
    let pkg_dir = dir.path().join("match").join("packages").join("emoji");
    std::fs::create_dir_all(&pkg_dir).unwrap();
    std::fs::write(
        pkg_dir.join("_manifest.yml"),
        "name: emoji\nversion: 0.1.0\n",
    )
    .unwrap();
    let pkg_file = pkg_dir.join("package.yml");
    let pkg_original = "matches:\n  - trigger: \":hi\"\n    replace: \"👋\"\n";
    std::fs::write(&pkg_file, pkg_original).unwrap();

    let mut state = MatchesState::new(dir.path().to_path_buf());
    assert_eq!(state.conflicts.len(), 1);
    assert!(state
        .items
        .iter()
        .all(|i| i.has_conflict == (i.triggers_display == vec![":hi"])));

    let pkg_item = state.items.iter().find(|i| i.is_package).unwrap().key();
    update(&mut state, MatchesMessage::SelectMatch(pkg_item));
    assert!(state.editor.as_ref().unwrap().is_read_only);

    edit(
        &mut state,
        EditorMessage::TextEditorAction(text_editor::Action::Edit(text_editor::Edit::Insert('x'))),
    );
    assert!(matches!(
        update(&mut state, MatchesMessage::Save),
        MatchesAction::NotifyError(_)
    ));
    assert!(matches!(
        update(&mut state, MatchesMessage::ConfirmDelete),
        MatchesAction::NotifyError(_)
    ));
    assert_eq!(std::fs::read_to_string(&pkg_file).unwrap(), pkg_original);
}

#[test]
fn raw_yaml_rejects_invalid_input_without_modifying_disk() {
    let dir = setup_temp_config();
    let base_yml = dir.path().join("match").join("base.yml");
    let original = std::fs::read_to_string(&base_yml).unwrap();
    let mut state = MatchesState::new(dir.path().to_path_buf());

    update(&mut state, MatchesMessage::SwitchToRawYaml);
    state
        .editor
        .as_mut()
        .unwrap()
        .set_raw_yaml_programmatic("matches: [unclosed");
    assert!(matches!(
        update(&mut state, MatchesMessage::Save),
        MatchesAction::NotifyError(_)
    ));
    assert!(state.editor.as_ref().unwrap().validation_error.is_some());
    assert_eq!(std::fs::read_to_string(&base_yml).unwrap(), original);

    state
        .editor
        .as_mut()
        .unwrap()
        .set_raw_yaml_programmatic("matches:\n  - trigger: \":raw\"\n    replace: \"ok\"\n");
    assert!(matches!(
        update(&mut state, MatchesMessage::Save),
        MatchesAction::NotifySuccess(_)
    ));
    assert_eq!(state.items.len(), 1);
    assert_eq!(state.items[0].triggers_display, vec![":raw"]);
}

#[test]
fn creates_new_file_and_inserts_variable_into_text() {
    let dir = setup_temp_config();
    let mut state = MatchesState::new(dir.path().to_path_buf());

    update(&mut state, MatchesMessage::ToggleNewFileInput);
    update(
        &mut state,
        MatchesMessage::NewFileNameChanged("work".into()),
    );
    assert!(matches!(
        update(&mut state, MatchesMessage::CreateNewFile),
        MatchesAction::NotifySuccess(_)
    ));
    assert!(dir.path().join("match").join("work.yml").is_file());

    edit(&mut state, EditorMessage::TriggerChanged(0, ":now".into()));
    edit(&mut state, EditorMessage::AddVariable);
    edit(
        &mut state,
        EditorMessage::VariableNameChanged(0, "today".into()),
    );
    edit(
        &mut state,
        EditorMessage::VariableTypeChanged(0, VariableTypeChoice::Date),
    );
    state
        .editor
        .as_mut()
        .unwrap()
        .set_text_programmatic("Date: ");
    edit(&mut state, EditorMessage::InsertVariableIntoText(0));

    assert!(matches!(
        update(&mut state, MatchesMessage::Save),
        MatchesAction::NotifySuccess(_)
    ));
    let work_disk = std::fs::read_to_string(dir.path().join("match").join("work.yml")).unwrap();
    assert!(work_disk.contains("Date: {{today}}") && work_disk.contains("type: date"));
}

#[test]
fn unsaved_edit_guards_block_transitions_until_saved_or_discarded() {
    let dir = setup_temp_config();
    let work_yml = dir.path().join("match").join("work.yml");
    std::fs::write(
        &work_yml,
        "matches:\n  - trigger: \":wk\"\n    replace: \"work\"\n",
    )
    .unwrap();

    let mut state = MatchesState::new(dir.path().to_path_buf());
    let first_key = state.items[0].key();
    let second_key = state.items[1].key();

    state
        .editor
        .as_mut()
        .unwrap()
        .set_text_programmatic("unsaved structured text");
    assert!(state.has_unsaved_changes());

    update(&mut state, MatchesMessage::SwitchToRawYaml);
    assert_eq!(
        state.pending_discard.pending(),
        Some(&PendingMatchNavigation::SwitchToRawYaml)
    );
    assert_eq!(state.editor.as_ref().unwrap().mode, EditorMode::Structured);

    update(&mut state, MatchesMessage::CancelDiscardPending);
    assert!(!state.pending_discard.is_active());

    update(&mut state, MatchesMessage::SelectMatch(second_key.clone()));
    assert_eq!(state.selected_key, Some(first_key));
    update(&mut state, MatchesMessage::ConfirmDiscardPending);
    assert_eq!(state.selected_key, Some(second_key));
    assert!(!state.has_unsaved_changes());

    state
        .editor
        .as_mut()
        .unwrap()
        .set_text_programmatic("saved via continue");
    update(
        &mut state,
        MatchesMessage::SelectFileFilter(FileFilter::File(work_yml.clone())),
    );
    assert!(matches!(
        update(&mut state, MatchesMessage::SaveAndContinuePending),
        MatchesAction::NotifySuccess(_)
    ));
    assert!(!state.pending_discard.is_active());
    assert_eq!(state.selected_file_filter, FileFilter::File(work_yml));
    assert!(
        std::fs::read_to_string(dir.path().join("match").join("base.yml"))
            .unwrap()
            .contains("saved via continue")
    );

    update(&mut state, MatchesMessage::SwitchToRawYaml);
    state
        .editor
        .as_mut()
        .unwrap()
        .set_raw_yaml_programmatic("matches:\n  - trigger: \":raw2\"\n    replace: \"kept\"\n");
    update(&mut state, MatchesMessage::SwitchToStructured);
    assert_eq!(
        state.pending_discard.pending(),
        Some(&PendingMatchNavigation::SwitchToStructured)
    );
    assert!(matches!(
        update(&mut state, MatchesMessage::Save),
        MatchesAction::NotifySuccess(_)
    ));
    assert!(!state.has_unsaved_changes() && !state.pending_discard.is_active());
}

#[test]
fn filename_sanitizer_rejects_cross_platform_invalid_names() {
    let dir = setup_temp_config();
    let mut state = MatchesState::new(dir.path().to_path_buf());
    for bad in [
        "",
        "   ",
        "bad\0name",
        "bad\nname",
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
        "../evil",
        "foo..bar",
        ".",
        ".hidden",
        "trailing.",
        "trailing.yml.",
        "trailing ",
        "space .yml",
        "CON",
        "nul.yml",
    ] {
        state.new_file_input = Some(bad.to_string());
        assert!(
            matches!(
                update(&mut state, MatchesMessage::CreateNewFile),
                MatchesAction::NotifyError(_)
            ),
            "expected '{bad}' rejected"
        );
        assert!(state.new_file_error.is_some());
    }
}

#[test]
fn preserves_space_delimited_trigger_verbatim_on_save() {
    let dir = setup_temp_config();
    let base_yml = dir.path().join("match").join("base.yml");
    let mut state = MatchesState::new(dir.path().to_path_buf());

    update(&mut state, MatchesMessage::NewMatch);
    edit(&mut state, EditorMessage::TriggerChanged(0, " teh ".into()));
    state
        .editor
        .as_mut()
        .unwrap()
        .set_text_programmatic(" the ");
    assert!(matches!(
        update(&mut state, MatchesMessage::Save),
        MatchesAction::NotifySuccess(_)
    ));

    assert!(state
        .items
        .iter()
        .any(|i| i.triggers_display == vec![" teh "]));
    let reloaded = MatchesState::new(dir.path().to_path_buf());
    assert!(reloaded
        .items
        .iter()
        .any(|i| i.triggers_display == vec![" teh "]));
    assert!(std::fs::read_to_string(base_yml)
        .unwrap()
        .contains("\" teh \""));
}

#[test]
fn variable_params_sequence_and_echo_true_roundtrip_without_corruption() {
    let dir = TempDir::new("espanso_gui_var_roundtrip").unwrap();
    let match_dir = dir.path().join("match");
    std::fs::create_dir_all(&match_dir).unwrap();
    std::fs::write(
        match_dir.join("base.yml"),
        "matches:\n  - trigger: \":rand\"\n    replace: \"{{pick}} {{flag}}\"\n    vars:\n      - name: pick\n        type: random\n        params:\n          choices:\n            - one\n            - two\n      - name: flag\n        type: echo\n        params:\n          echo: \"false\"\n      - name: now\n        type: date\n        params:\n          offset: 60\n          trim: false\n",
    )
    .unwrap();

    let mut state = MatchesState::new(dir.path().to_path_buf());
    assert_eq!(
        state.editor.as_ref().unwrap().vars[0].params[0].value,
        "[\"one\",\"two\"]"
    );

    edit(
        &mut state,
        EditorMessage::VariableParamValueChanged(0, 0, "[\"one\",\"two\",\"three\"]".into()),
    );
    edit(
        &mut state,
        EditorMessage::VariableParamValueChanged(1, 0, "true".into()),
    );
    edit(
        &mut state,
        EditorMessage::VariableParamValueChanged(2, 0, "120".into()),
    );
    edit(
        &mut state,
        EditorMessage::VariableParamValueChanged(2, 1, "true".into()),
    );

    let vars = state
        .editor
        .as_ref()
        .unwrap()
        .to_yaml_match()
        .unwrap()
        .vars
        .unwrap();
    assert_eq!(
        vars[0].params.get(Value::String("choices".into())),
        Some(&Value::Sequence(vec![
            Value::String("one".into()),
            Value::String("two".into()),
            Value::String("three".into())
        ]))
    );
    assert_eq!(
        vars[1].params.get(Value::String("echo".into())),
        Some(&Value::String("true".into()))
    );
    assert_eq!(
        vars[2].params.get(Value::String("offset".into())),
        Some(&Value::Number(120.into()))
    );
    assert_eq!(
        vars[2].params.get(Value::String("trim".into())),
        Some(&Value::Bool(true))
    );

    assert!(matches!(
        update(&mut state, MatchesMessage::Save),
        MatchesAction::NotifySuccess(_)
    ));
    let reloaded = MatchesState::new(dir.path().to_path_buf());
    let reloaded_vars = reloaded.items[0].entry.parsed.vars.as_ref().unwrap();
    assert!(
        matches!(reloaded_vars[0].params.get(Value::String("choices".into())), Some(Value::Sequence(v)) if v.len() == 3)
    );
    assert_eq!(
        reloaded_vars[1].params.get(Value::String("echo".into())),
        Some(&Value::String("true".into()))
    );
}

#[test]
fn read_only_text_editor_allows_navigation_and_blocks_edits() {
    let dir = setup_temp_config();
    let pkg_dir = dir.path().join("match").join("packages").join("ro");
    std::fs::create_dir_all(&pkg_dir).unwrap();
    std::fs::write(pkg_dir.join("_manifest.yml"), "name: ro\nversion: 0.1.0\n").unwrap();
    std::fs::write(
        pkg_dir.join("package.yml"),
        "matches:\n  - trigger: \":ro\"\n    replace: \"readonly body\"\n",
    )
    .unwrap();

    let mut state = MatchesState::new(dir.path().to_path_buf());
    let pkg_key = state.items.iter().find(|i| i.is_package).unwrap().key();
    update(&mut state, MatchesMessage::SelectMatch(pkg_key));
    assert!(state.editor.as_ref().unwrap().is_read_only);

    edit(
        &mut state,
        EditorMessage::TextEditorAction(text_editor::Action::SelectAll),
    );
    assert!(state
        .editor
        .as_ref()
        .unwrap()
        .text_content
        .selection()
        .is_some());
    assert!(!state.has_unsaved_changes());

    edit(
        &mut state,
        EditorMessage::TextEditorAction(text_editor::Action::Edit(text_editor::Edit::Insert('X'))),
    );
    assert_eq!(
        state.editor.as_ref().unwrap().text_content.text(),
        "readonly body"
    );
    assert!(!state.has_unsaved_changes());
}

#[test]
fn image_preview_resolves_config_var_without_panicking() {
    let dir = setup_temp_config();
    let images_dir = dir.path().join("images");
    std::fs::create_dir_all(&images_dir).unwrap();
    std::fs::write(images_dir.join("logo.png"), b"fake-png").unwrap();

    let mut state = MatchesState::new(dir.path().to_path_buf());
    update(&mut state, MatchesMessage::NewMatch);
    edit(
        &mut state,
        EditorMessage::ImagePathChanged("$CONFIG/images/logo.png".into()),
    );
    assert!(state
        .editor
        .as_ref()
        .unwrap()
        .resolved_image_preview
        .as_ref()
        .is_some_and(|p| p.is_file()));

    edit(
        &mut state,
        EditorMessage::ImagePathChanged("$CONFIG/images/missing.png".into()),
    );
    assert!(state
        .editor
        .as_ref()
        .unwrap()
        .resolved_image_preview
        .is_none());
}

#[test]
fn unsupported_structure_raw_yaml_switch_succeeds_when_dirty() {
    let dir = setup_temp_config();
    let flow_yml = dir.path().join("match").join("flow.yml");
    std::fs::write(
        &flow_yml,
        "matches: [{ trigger: \":flow\", replace: \"ok\" }]\n",
    )
    .unwrap();

    let mut state = MatchesState::new(dir.path().to_path_buf());
    update(&mut state, MatchesMessage::NewMatch);
    update(
        &mut state,
        MatchesMessage::TargetFileChanged("flow.yml".into()),
    );
    edit(&mut state, EditorMessage::TriggerChanged(0, ":new".into()));
    state
        .editor
        .as_mut()
        .unwrap()
        .set_text_programmatic("dirty edit");
    assert!(state.editor.as_ref().unwrap().is_dirty);

    let save_res = update(&mut state, MatchesMessage::Save);
    assert!(matches!(save_res, MatchesAction::NotifyError(_)));
    assert!(state.editor.as_ref().unwrap().offer_raw_yaml);
    assert!(state.editor.as_ref().unwrap().is_dirty);

    update(&mut state, MatchesMessage::SwitchToRawYaml);
    assert_eq!(state.editor.as_ref().unwrap().mode, EditorMode::RawYaml);
    assert!(!state.pending_discard.is_active());
}

#[test]
fn open_raw_yaml_for_file_keeps_canonicalized_package_path_read_only() {
    let dir = setup_temp_config();
    let pkg_dir = dir.path().join("match").join("packages").join("demo");
    std::fs::create_dir_all(&pkg_dir).unwrap();
    std::fs::write(
        pkg_dir.join("_manifest.yml"),
        "name: demo\nversion: 0.1.0\n",
    )
    .unwrap();
    let pkg_file = pkg_dir.join("package.yml");
    std::fs::write(
        &pkg_file,
        "matches:\n  - trigger: \":demo\"\n    replace: \"pkg\"\n",
    )
    .unwrap();

    let mut state = MatchesState::new(dir.path().to_path_buf());
    let canonical_pkg = std::fs::canonicalize(&pkg_file).unwrap();
    update(&mut state, MatchesMessage::OpenRawYamlFile(canonical_pkg));
    assert_eq!(state.editor.as_ref().unwrap().mode, EditorMode::RawYaml);
    assert!(state.editor.as_ref().unwrap().is_read_only);
    assert!(matches!(
        update(&mut state, MatchesMessage::Save),
        MatchesAction::NotifyError(_)
    ));
}

#[test]
fn filtered_indices_cache_caps_visible_items_expands_and_resets() {
    use std::fmt::Write as _;
    let dir = TempDir::new("espanso_gui_matches_paging").unwrap();
    let match_dir = dir.path().join("match");
    std::fs::create_dir_all(&match_dir).unwrap();
    let mut yaml = String::from("matches:\n");
    for i in 0..170 {
        let _ = writeln!(yaml, "  - trigger: \":m{i:03}\"\n    replace: \"val{i}\"");
    }
    std::fs::write(match_dir.join("base.yml"), yaml).unwrap();

    let mut state = MatchesState::new(dir.path().to_path_buf());
    assert_eq!(state.filtered_count(), 170);
    assert_eq!(state.visible_limit, 80);
    assert_eq!(state.visible_filtered_items().len(), 80);
    assert!(state.items[0].search_blob.contains(":m000"));

    update(&mut state, MatchesMessage::LoadMore);
    assert_eq!(state.visible_limit, 160);
    assert_eq!(state.visible_filtered_items().len(), 160);

    update(&mut state, MatchesMessage::SearchChanged(":m0".into()));
    assert_eq!(state.visible_limit, 80);
    assert_eq!(state.filtered_count(), 100);
    assert_eq!(state.visible_filtered_items().len(), 80);
}
