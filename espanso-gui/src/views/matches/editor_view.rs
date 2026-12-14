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

use iced::widget::{
    button, column, container, pick_list, row, rule, scrollable, space, text, text_editor,
};
use iced::{Alignment, Element, Font, Length, Padding};

use crate::theme::{
    card_container, danger_button, divider_style, editor_style, picker_style, pill_button,
    primary_button, secondary_button, subtle_panel_container, BadgeTone, EspansoColors,
};
use crate::views::widgets::{alert_banner, delete_confirm_row, pill_badge, unsaved_banner};

use super::editor::{EditorMessage, EditorMode, MatchEditorState};
use super::editor_sections::{
    edit_msg, view_cause_section, view_effect_section, view_metadata_section, view_options_section,
    view_variables_section,
};
use super::state::{MatchesMessage, MatchesState};

pub fn view_editor_pane<'a>(
    state: &'a MatchesState,
    c: &EspansoColors,
) -> Element<'a, MatchesMessage> {
    let Some(ed) = &state.editor else {
        return container(
            column![
                text("Select a match to edit")
                    .size(17)
                    .color(c.text_primary),
                text("Choose any match from the list or click + New Match to create one.")
                    .size(13)
                    .color(c.text_muted),
            ]
            .spacing(8)
            .align_x(Alignment::Center),
        )
        .width(Length::Fill)
        .height(Length::Fill)
        .center_x(Length::Fill)
        .center_y(Length::Fill)
        .into();
    };

    let mut body = column![view_editor_header(state, ed, c)]
        .spacing(10)
        .width(Length::Fill);

    if state.pending_discard.is_active() {
        body = body.push(unsaved_banner(
            "You have unsaved changes.",
            "Save & Continue",
            "Discard & Continue",
            MatchesMessage::SaveAndContinuePending,
            MatchesMessage::ConfirmDiscardPending,
            MatchesMessage::CancelDiscardPending,
            c,
        ));
    }

    if ed.is_read_only {
        body = body.push(alert_banner(
            BadgeTone::Neutral,
            text("Read-only package match: installed packages cannot be modified directly. Create an override in your match/*.yml files instead.")
                .size(12)
                .color(c.text_secondary)
                .wrapping(text::Wrapping::WordOrGlyph),
        ));
    }

    if let Some(err) = &ed.validation_error {
        let mut err_row = row![text(err.as_str())
            .size(12)
            .color(c.danger)
            .wrapping(text::Wrapping::WordOrGlyph)
            .width(Length::Fill)]
        .spacing(10)
        .align_y(Alignment::Center);
        if ed.offer_raw_yaml && ed.mode == EditorMode::Structured {
            err_row = err_row.push(
                button(text("Switch to Raw YAML").size(12))
                    .padding(Padding::from([4, 10]))
                    .style(secondary_button)
                    .on_press(MatchesMessage::SwitchToRawYaml),
            );
        }
        body = body.push(alert_banner(BadgeTone::Danger, err_row));
    }

    let editor_scroll: Element<'a, MatchesMessage> = match ed.mode {
        EditorMode::RawYaml => view_raw_yaml_editor(ed, c),
        EditorMode::Structured => view_structured_editor(ed, c),
    };

    container(
        column![
            body,
            rule::horizontal(1).style(divider_style),
            container(editor_scroll)
                .width(Length::Fill)
                .height(Length::Fill),
            rule::horizontal(1).style(divider_style),
            view_editor_footer(ed, c),
        ]
        .spacing(10)
        .width(Length::Fill)
        .height(Length::Fill),
    )
    .padding(14)
    .width(Length::Fill)
    .height(Length::Fill)
    .style(card_container)
    .into()
}

fn view_editor_header<'a>(
    state: &'a MatchesState,
    ed: &'a MatchEditorState,
    c: &EspansoColors,
) -> Element<'a, MatchesMessage> {
    let title = if ed.mode == EditorMode::RawYaml {
        format!("Raw YAML: {}", ed.file_name)
    } else if ed.match_index.is_none() {
        "New Match".to_string()
    } else if ed.is_read_only {
        "Inspect Package Match".to_string()
    } else {
        "Edit Match".to_string()
    };

    let mut title_row = row![text(title).size(17).color(c.text_primary)]
        .spacing(8)
        .align_y(Alignment::Center);
    if ed.has_unsaved_changes() {
        title_row = title_row.push(pill_badge("Unsaved", BadgeTone::Warning, c));
    }

    let mut left = column![title_row].spacing(4);
    let writable_names: Vec<String> = state
        .writable_files()
        .iter()
        .map(|f| f.name.clone())
        .collect();
    if ed.match_index.is_none() && ed.mode == EditorMode::Structured && !writable_names.is_empty() {
        let file_picker = pick_list(
            writable_names,
            Some(ed.file_name.clone()),
            MatchesMessage::TargetFileChanged,
        )
        .text_size(12)
        .padding(Padding::from([4, 8]))
        .style(picker_style);
        left = left.push(
            row![
                text("Target file:").size(12).color(c.text_muted),
                file_picker
            ]
            .spacing(6)
            .align_y(Alignment::Center),
        );
    } else {
        left = left.push(
            text(format!("File: match/{}", ed.file_name))
                .size(12)
                .color(c.text_muted),
        );
    }

    let mut right = row![
        button(text("Structured").size(12))
            .padding(Padding::from([5, 10]))
            .style(pill_button(ed.mode == EditorMode::Structured))
            .on_press(MatchesMessage::SwitchToStructured),
        button(text("Raw YAML").size(12))
            .padding(Padding::from([5, 10]))
            .style(pill_button(ed.mode == EditorMode::RawYaml))
            .on_press(MatchesMessage::SwitchToRawYaml),
    ]
    .spacing(6)
    .align_y(Alignment::Center);

    if ed.mode == EditorMode::Structured {
        let lbl = if ed.show_yaml_preview {
            "Hide YAML"
        } else {
            "YAML Preview"
        };
        right = right.push(
            button(text(lbl).size(12))
                .padding(Padding::from([5, 10]))
                .style(pill_button(ed.show_yaml_preview))
                .on_press(edit_msg(EditorMessage::ToggleYamlPreview)),
        );
    }

    row![left, space::horizontal(), right]
        .spacing(12)
        .align_y(Alignment::Center)
        .width(Length::Fill)
        .into()
}

fn view_raw_yaml_editor<'a>(
    ed: &'a MatchEditorState,
    c: &EspansoColors,
) -> Element<'a, MatchesMessage> {
    let editor = text_editor(&ed.raw_yaml.content)
        .placeholder("matches:\n  - trigger: \":hi\"\n    replace: \"hello\"")
        .font(Font::MONOSPACE)
        .size(13)
        .padding(10)
        .height(Length::Fill)
        .style(editor_style)
        .on_action(|a| edit_msg(EditorMessage::RawYamlAction(a)));

    column![
        text("Full-file YAML mode validates syntax and regexes atomically before writing to disk.")
            .size(12)
            .color(c.text_muted),
        editor,
    ]
    .spacing(8)
    .width(Length::Fill)
    .height(Length::Fill)
    .into()
}

fn view_structured_editor<'a>(
    ed: &'a MatchEditorState,
    c: &EspansoColors,
) -> Element<'a, MatchesMessage> {
    let mut content = column![
        view_cause_section(ed, c),
        view_options_section(ed, c),
        view_effect_section(ed, c),
        view_variables_section(ed, c),
        view_metadata_section(ed, c),
    ]
    .spacing(16)
    .padding(Padding {
        top: 4.0,
        right: 8.0,
        bottom: 12.0,
        left: 0.0,
    })
    .width(Length::Fill);

    if ed.show_yaml_preview {
        content = content.push(
            column![
                text("Live YAML Preview").size(12).color(c.text_muted),
                container(
                    text(ed.yaml_preview())
                        .font(Font::MONOSPACE)
                        .size(12)
                        .color(c.text_primary)
                )
                .padding(10)
                .width(Length::Fill)
                .style(subtle_panel_container),
            ]
            .spacing(6)
            .width(Length::Fill),
        );
    }

    scrollable(content)
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
}

fn view_editor_footer<'a>(
    ed: &'a MatchEditorState,
    c: &EspansoColors,
) -> Element<'a, MatchesMessage> {
    let mut left = row![].spacing(8).align_y(Alignment::Center);
    if ed.mode == EditorMode::Structured && ed.match_index.is_some() && !ed.is_read_only {
        if ed.confirm_delete {
            left = left.push(delete_confirm_row(
                "Delete this match?",
                MatchesMessage::ConfirmDelete,
                MatchesMessage::CancelDelete,
                c,
            ));
        } else {
            left = left.push(
                button(text("Delete").size(13))
                    .padding(Padding::from([7, 12]))
                    .style(danger_button)
                    .on_press(MatchesMessage::RequestDelete),
            );
        }
    }

    let mut revert_btn = button(text("Revert").size(13))
        .padding(Padding::from([7, 14]))
        .style(secondary_button);
    if ed.has_unsaved_changes() {
        revert_btn = revert_btn.on_press(MatchesMessage::Revert);
    }

    let mut save_btn = button(text("Save").size(13))
        .padding(Padding::from([7, 16]))
        .style(primary_button);
    if !ed.is_read_only {
        save_btn = save_btn.on_press(MatchesMessage::Save);
    }

    row![
        left,
        space::horizontal(),
        row![revert_btn, save_btn]
            .spacing(8)
            .align_y(Alignment::Center),
    ]
    .spacing(12)
    .align_y(Alignment::Center)
    .width(Length::Fill)
    .into()
}
