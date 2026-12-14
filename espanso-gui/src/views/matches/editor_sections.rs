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
    button, checkbox, column, container, image, pick_list, row, space, text, text_editor,
    text_input,
};
use iced::{Alignment, ContentFit, Element, Font, Length, Padding};

use crate::theme::{
    card_container, danger_button, editor_style, input_style, picker_style, pill_button,
    secondary_button, subtle_panel_container, BadgeTone, EspansoColors,
};
use crate::views::widgets::{pill_badge, section_panel};

use super::editor::{
    CauseMode, EditorMessage, EffectMode, ForceModeChoice, MatchEditorState, UppercaseStyleChoice,
    VariableDraft, VariableTypeChoice,
};
use super::state::MatchesMessage;

pub fn edit_msg(msg: EditorMessage) -> MatchesMessage {
    MatchesMessage::Edit(msg)
}

fn mono_input<'a>(
    placeholder: &'a str,
    value: &'a str,
    size: u32,
    pad: [u16; 2],
    ro: bool,
    on_in: impl Fn(String) -> EditorMessage + 'a,
) -> text_input::TextInput<'a, MatchesMessage> {
    let mut input = text_input(placeholder, value)
        .font(Font::MONOSPACE)
        .size(size)
        .padding(Padding::from(pad))
        .style(input_style);
    if !ro {
        input = input.on_input(move |val| edit_msg(on_in(val)));
    }
    input
}

fn plain_input<'a>(
    placeholder: &'a str,
    value: &'a str,
    ro: bool,
    on_in: impl Fn(String) -> EditorMessage + 'a,
) -> text_input::TextInput<'a, MatchesMessage> {
    let mut input = text_input(placeholder, value)
        .size(13)
        .padding(Padding::from([6, 10]))
        .style(input_style);
    if !ro {
        input = input.on_input(move |val| edit_msg(on_in(val)));
    }
    input
}

fn ro_checkbox<'a>(
    checked: bool,
    label: &'a str,
    ro: bool,
    on_toggle: impl Fn(bool) -> EditorMessage + 'a,
) -> checkbox::Checkbox<'a, MatchesMessage> {
    let mut cb = checkbox(checked).label(label).text_size(12);
    if !ro {
        cb = cb.on_toggle(move |v| edit_msg(on_toggle(v)));
    }
    cb
}

pub fn view_cause_section<'a>(
    ed: &'a MatchEditorState,
    c: &EspansoColors,
) -> Element<'a, MatchesMessage> {
    let mut mode_row = row![
        text("Cause").size(13).color(c.text_secondary),
        space::horizontal()
    ]
    .spacing(8)
    .align_y(Alignment::Center);
    for mode in CauseMode::ALL {
        let mut btn = button(text(mode.label()).size(12))
            .padding(Padding::from([4, 10]))
            .style(pill_button(ed.cause_mode == mode));
        if !ed.is_read_only {
            btn = btn.on_press(edit_msg(EditorMessage::CauseModeChanged(mode)));
        }
        mode_row = mode_row.push(btn);
    }

    let mut section = column![mode_row].spacing(8);
    match ed.cause_mode {
        CauseMode::Triggers => {
            for (idx, trig) in ed.triggers.iter().enumerate() {
                let input = mono_input(
                    "e.g. :hello",
                    trig,
                    13,
                    [7, 10],
                    ed.is_read_only,
                    move |v| EditorMessage::TriggerChanged(idx, v),
                )
                .width(Length::Fill);
                let mut trig_row = row![input].spacing(6).align_y(Alignment::Center);
                if ed.triggers.len() > 1 && !ed.is_read_only {
                    trig_row = trig_row.push(
                        button(text("Remove").size(11))
                            .padding(Padding::from([6, 10]))
                            .style(secondary_button)
                            .on_press(edit_msg(EditorMessage::RemoveTrigger(idx))),
                    );
                }
                section = section.push(trig_row);
            }
            if !ed.is_read_only {
                section = section.push(
                    button(text("+ Add Trigger").size(12))
                        .padding(Padding::from([5, 10]))
                        .style(secondary_button)
                        .on_press(edit_msg(EditorMessage::AddTrigger)),
                );
            }
        }
        CauseMode::Regex => {
            section = section.push(
                mono_input(
                    "e.g. :date\\((?P<fmt>.*)\\)",
                    &ed.regex,
                    13,
                    [7, 10],
                    ed.is_read_only,
                    EditorMessage::RegexChanged,
                )
                .width(Length::Fill),
            );
        }
    }

    container(section)
        .padding(12)
        .width(Length::Fill)
        .style(subtle_panel_container)
        .into()
}

pub fn view_options_section<'a>(
    ed: &'a MatchEditorState,
    c: &EspansoColors,
) -> Element<'a, MatchesMessage> {
    let checks_row = row![
        ro_checkbox(
            ed.word,
            "Word boundary",
            ed.is_read_only,
            EditorMessage::WordToggled
        ),
        ro_checkbox(
            ed.left_word,
            "Left word",
            ed.is_read_only,
            EditorMessage::LeftWordToggled
        ),
        ro_checkbox(
            ed.right_word,
            "Right word",
            ed.is_read_only,
            EditorMessage::RightWordToggled
        ),
        ro_checkbox(
            ed.propagate_case,
            "Propagate case",
            ed.is_read_only,
            EditorMessage::PropagateCaseToggled
        ),
    ]
    .spacing(12)
    .align_y(Alignment::Center)
    .wrap();

    let force_widget: Element<'a, MatchesMessage> = if ed.is_read_only {
        pill_badge(ed.force_mode.to_string(), BadgeTone::Neutral, c)
    } else {
        pick_list(ForceModeChoice::ALL, Some(ed.force_mode), |choice| {
            edit_msg(EditorMessage::ForceModeChanged(choice))
        })
        .text_size(12)
        .padding(Padding::from([5, 10]))
        .style(picker_style)
        .into()
    };

    let mut pickers_row = row![row![
        text("Injection mode:").size(12).color(c.text_muted),
        force_widget,
    ]
    .spacing(6)
    .align_y(Alignment::Center)]
    .spacing(16)
    .align_y(Alignment::Center);

    if ed.propagate_case {
        let style_widget: Element<'a, MatchesMessage> = if ed.is_read_only {
            pill_badge(ed.uppercase_style.to_string(), BadgeTone::Neutral, c)
        } else {
            pick_list(
                UppercaseStyleChoice::ALL,
                Some(ed.uppercase_style),
                |choice| edit_msg(EditorMessage::UppercaseStyleChanged(choice)),
            )
            .text_size(12)
            .padding(Padding::from([5, 10]))
            .style(picker_style)
            .into()
        };
        pickers_row = pickers_row.push(
            row![
                text("Uppercase style:").size(12).color(c.text_muted),
                style_widget,
            ]
            .spacing(6)
            .align_y(Alignment::Center),
        );
    }

    container(
        column![
            text("Options").size(13).color(c.text_secondary),
            checks_row,
            pickers_row.wrap(),
        ]
        .spacing(10),
    )
    .padding(12)
    .width(Length::Fill)
    .style(subtle_panel_container)
    .into()
}

pub fn view_effect_section<'a>(
    ed: &'a MatchEditorState,
    c: &EspansoColors,
) -> Element<'a, MatchesMessage> {
    let mut tabs = row![
        text("Replacement").size(13).color(c.text_secondary),
        space::horizontal()
    ]
    .spacing(6)
    .align_y(Alignment::Center);
    for mode in EffectMode::ALL {
        let mut btn = button(text(mode.label()).size(12))
            .padding(Padding::from([4, 9]))
            .style(pill_button(ed.effect_mode == mode));
        if !ed.is_read_only {
            btn = btn.on_press(edit_msg(EditorMessage::EffectModeChanged(mode)));
        }
        tabs = tabs.push(btn);
    }

    let mut section = column![tabs].spacing(8);
    match ed.effect_mode {
        EffectMode::PlainText | EffectMode::Markdown | EffectMode::Html | EffectMode::Form => {
            let placeholder = match ed.effect_mode {
                EffectMode::PlainText => "Type replacement text (supports {{variables}})...",
                EffectMode::Markdown => "Type Markdown replacement...",
                EffectMode::Html => "Type HTML replacement...",
                EffectMode::Form => "Type form layout, e.g.\nName: [[name]]\nNotes: [[notes]]",
                EffectMode::Image => "",
            };
            section = section.push(
                text_editor(&ed.text_content)
                    .placeholder(placeholder)
                    .font(Font::MONOSPACE)
                    .size(13)
                    .padding(10)
                    .min_height(150)
                    .max_height(260)
                    .style(editor_style)
                    .on_action(|a| edit_msg(EditorMessage::TextEditorAction(a))),
            );
            if ed.effect_mode == EffectMode::Markdown {
                section = section.push(ro_checkbox(
                    ed.paragraph,
                    "Wrap as paragraph",
                    ed.is_read_only,
                    EditorMessage::ParagraphToggled,
                ));
            }
            if ed.effect_mode == EffectMode::Form {
                section = section.push(
                    text("Use [[field_name]] placeholders inside the form layout.")
                        .size(11)
                        .color(c.text_muted),
                );
            }
        }
        EffectMode::Image => {
            section = section.push(
                mono_input(
                    "/path/to/image.png or $CONFIG/images/logo.png",
                    &ed.image_path,
                    13,
                    [7, 10],
                    ed.is_read_only,
                    EditorMessage::ImagePathChanged,
                )
                .width(Length::Fill),
            );
            if let Some(preview_path) = &ed.resolved_image_preview {
                section = section.push(
                    container(
                        image(preview_path.as_path())
                            .content_fit(ContentFit::Contain)
                            .width(Length::Fixed(200.0))
                            .height(Length::Fixed(120.0)),
                    )
                    .padding(8)
                    .style(card_container),
                );
            } else {
                section = section.push(
                    text("Enter a valid image file path (PNG, JPG, GIF, WebP) to preview.")
                        .size(11)
                        .color(c.text_muted),
                );
            }
        }
    }

    container(section)
        .padding(12)
        .width(Length::Fill)
        .style(subtle_panel_container)
        .into()
}

pub fn view_variables_section<'a>(
    ed: &'a MatchEditorState,
    c: &EspansoColors,
) -> Element<'a, MatchesMessage> {
    let mut header = row![
        text(format!("Variables ({})", ed.vars.len()))
            .size(13)
            .color(c.text_secondary),
        space::horizontal(),
    ]
    .align_y(Alignment::Center);
    if !ed.is_read_only {
        header = header.push(
            button(text("+ Add Variable").size(12))
                .padding(Padding::from([4, 10]))
                .style(secondary_button)
                .on_press(edit_msg(EditorMessage::AddVariable)),
        );
    }

    let mut section = column![header].spacing(8);
    if ed.vars.is_empty() {
        section = section.push(
            text("No dynamic variables attached. Add date, shell, script, clipboard, choice, or random variables.")
                .size(12)
                .color(c.text_muted),
        );
    } else {
        for (var_idx, var) in ed.vars.iter().enumerate() {
            section = section.push(view_variable_card(ed, var_idx, var, c));
        }
    }

    container(section)
        .padding(12)
        .width(Length::Fill)
        .style(subtle_panel_container)
        .into()
}

fn view_variable_card<'a>(
    ed: &'a MatchEditorState,
    var_idx: usize,
    var: &'a VariableDraft,
    c: &EspansoColors,
) -> Element<'a, MatchesMessage> {
    let name_input = mono_input("name", &var.name, 12, [5, 8], ed.is_read_only, move |val| {
        EditorMessage::VariableNameChanged(var_idx, val)
    })
    .width(Length::Fixed(140.0));

    let type_widget: Element<'a, MatchesMessage> = if ed.is_read_only {
        pill_badge(var.var_type.as_yaml_type(), BadgeTone::Neutral, c)
    } else {
        pick_list(
            VariableTypeChoice::STANDARD.as_slice(),
            Some(var.var_type.clone()),
            move |choice| edit_msg(EditorMessage::VariableTypeChanged(var_idx, choice)),
        )
        .text_size(12)
        .padding(Padding::from([5, 8]))
        .style(picker_style)
        .into()
    };

    let mut var_top = row![name_input, type_widget]
        .spacing(8)
        .align_y(Alignment::Center);
    if let VariableTypeChoice::Custom(custom) = &var.var_type {
        var_top = var_top.push(
            mono_input(
                "custom type",
                custom,
                12,
                [5, 8],
                ed.is_read_only,
                move |val| EditorMessage::VariableCustomTypeChanged(var_idx, val),
            )
            .width(Length::Fixed(110.0)),
        );
    }
    var_top = var_top.push(space::horizontal());
    if !ed.is_read_only && ed.effect_mode != EffectMode::Image {
        let insert_label = format!("Insert {{{{{}}}}}", var.name.trim());
        var_top = var_top.push(
            button(text(insert_label).size(11))
                .padding(Padding::from([4, 8]))
                .style(secondary_button)
                .on_press(edit_msg(EditorMessage::InsertVariableIntoText(var_idx))),
        );
    }
    if !ed.is_read_only {
        var_top = var_top.push(
            button(text("Remove").size(11))
                .padding(Padding::from([4, 8]))
                .style(danger_button)
                .on_press(edit_msg(EditorMessage::RemoveVariable(var_idx))),
        );
    }

    let mut var_col = column![var_top].spacing(8);
    for (p_idx, param) in var.params.iter().enumerate() {
        let key_in = mono_input(
            "param key",
            &param.key,
            12,
            [4, 8],
            ed.is_read_only,
            move |k| EditorMessage::VariableParamKeyChanged(var_idx, p_idx, k),
        )
        .width(Length::Fixed(130.0));
        let val_in = mono_input(
            "param value",
            &param.value,
            12,
            [4, 8],
            ed.is_read_only,
            move |v| EditorMessage::VariableParamValueChanged(var_idx, p_idx, v),
        )
        .width(Length::Fill);

        let mut p_row = row![key_in, text(":").size(12).color(c.text_muted), val_in]
            .spacing(6)
            .align_y(Alignment::Center);
        if !ed.is_read_only {
            p_row = p_row.push(
                button(text("×").size(12))
                    .padding(Padding::from([3, 7]))
                    .style(secondary_button)
                    .on_press(edit_msg(EditorMessage::RemoveVariableParam(var_idx, p_idx))),
            );
        }
        var_col = var_col.push(p_row);
    }
    if !ed.is_read_only {
        var_col = var_col.push(
            button(text("+ Add Param").size(11))
                .padding(Padding::from([3, 8]))
                .style(secondary_button)
                .on_press(edit_msg(EditorMessage::AddVariableParam(var_idx))),
        );
    }

    section_panel(var_col)
}

pub fn view_metadata_section<'a>(
    ed: &'a MatchEditorState,
    c: &EspansoColors,
) -> Element<'a, MatchesMessage> {
    let label_input = plain_input(
        "Optional human-readable label",
        &ed.label,
        ed.is_read_only,
        EditorMessage::LabelChanged,
    )
    .width(Length::Fill);
    let terms_input = plain_input(
        "Comma-separated search terms (e.g. email, work)",
        &ed.search_terms,
        ed.is_read_only,
        EditorMessage::SearchTermsChanged,
    )
    .width(Length::Fill);

    container(
        column![
            text("Metadata").size(13).color(c.text_secondary),
            row![
                column![text("Label").size(11).color(c.text_muted), label_input]
                    .spacing(4)
                    .width(Length::Fill),
                column![
                    text("Search Terms").size(11).color(c.text_muted),
                    terms_input
                ]
                .spacing(4)
                .width(Length::Fill),
            ]
            .spacing(12),
        ]
        .spacing(8),
    )
    .padding(12)
    .width(Length::Fill)
    .style(subtle_panel_container)
    .into()
}
