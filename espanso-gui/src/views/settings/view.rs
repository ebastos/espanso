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
    text_input, toggler,
};
use iced::{Alignment, Element, Font, Length, Padding, Theme};

use crate::theme::{
    card_container, chip_container, danger_button, divider_style, editor_style, input_style,
    picker_style, pill_button, primary_button, secondary_button, subtle_panel_container, BadgeTone,
    EspansoColors,
};
use crate::views::widgets::{
    alert_banner, delete_confirm_row, pill_badge, search_bar, section_panel, unsaved_banner,
};

use super::profiles_view::view_profiles_column;
use super::schema::{SettingCategory, SettingKind, SettingSpec};
use super::state::{PendingSettingsAction, SettingsMessage, SettingsState, SettingsTab};
use super::value::{resolve_default_config_path, EffectiveSetting, ValueSource};

#[must_use]
pub fn view<'a>(state: &'a SettingsState, theme: &Theme) -> Element<'a, SettingsMessage> {
    let c = EspansoColors::from_theme(theme);

    row![
        container(view_profiles_column(state, &c))
            .width(Length::Fixed(276.0))
            .height(Length::Fill),
        rule::vertical(1).style(divider_style),
        container(view_editor_column(state, &c))
            .width(Length::Fill)
            .height(Length::Fill),
    ]
    .spacing(14)
    .width(Length::Fill)
    .height(Length::Fill)
    .into()
}

fn view_editor_column<'a>(
    state: &'a SettingsState,
    c: &EspansoColors,
) -> Element<'a, SettingsMessage> {
    let mut body = column![view_profile_header(state, c), view_category_tabs(state)].spacing(10);

    if state.pending_discard.is_active() {
        body = body.push(view_pending_discard_banner(state, c));
    }

    if let Some(def_err) = &state.default_parse_error {
        let already_shown_as_current = state.is_selected_default()
            && state.active_tab != SettingsTab::RawYaml
            && state.current_parse_error.is_some();
        if !already_shown_as_current {
            let default_name = state
                .default_profile_summary()
                .map_or("default.yml", |d| d.name.as_str());
            let default_path = state.default_profile_summary().map_or_else(
                || resolve_default_config_path(&state.config_dir),
                |d| d.path.clone(),
            );
            let mut err_row = row![
                text(format!(
                    "Parse error in {default_name} (inherited defaults may be incomplete): {def_err}"
                ))
                .size(12)
                .color(c.danger),
                space::horizontal(),
            ]
            .spacing(8)
            .align_y(Alignment::Center);
            if !state.is_selected_default() {
                err_row = err_row.push(
                    button(text(format!("Inspect {default_name}")).size(11))
                        .padding(Padding::from([4, 10]))
                        .style(secondary_button)
                        .on_press(SettingsMessage::SelectProfile(default_path)),
                );
            }
            body = body.push(alert_banner(BadgeTone::Danger, err_row));
        }
    }

    if state.active_tab == SettingsTab::RawYaml {
        body = body.push(view_raw_yaml_editor(state, c));
    } else {
        let search = search_bar(
            None,
            &state.search_query,
            "Filter settings by label, key, or description...",
            SettingsMessage::SearchChanged,
            SettingsMessage::SearchChanged(String::new()),
        );
        let mut search_row = row![search].spacing(8).align_y(Alignment::Center);
        if state.has_pending_text_drafts() {
            search_row = search_row.push(
                button(text("Save Pending Edits").size(12))
                    .padding(Padding::from([7, 12]))
                    .style(primary_button)
                    .on_press(SettingsMessage::CommitAllTextDrafts),
            );
        }
        body = body.push(search_row);

        if let Some(parse_err) = &state.current_parse_error {
            body = body.push(alert_banner(
                BadgeTone::Danger,
                row![
                    text(format!(
                        "Parse error in {}: {parse_err}",
                        state.selected_profile_name()
                    ))
                    .size(12)
                    .color(c.danger),
                    space::horizontal(),
                    button(text("Edit in Raw YAML").size(11))
                        .padding(Padding::from([4, 10]))
                        .style(secondary_button)
                        .on_press(SettingsMessage::SelectTab(SettingsTab::RawYaml)),
                ]
                .spacing(8)
                .align_y(Alignment::Center),
            ));
        }

        body = body.push(view_settings_cards(state, c));
    }

    section_panel(body.width(Length::Fill).height(Length::Fill))
}

fn view_pending_discard_banner<'a>(
    state: &'a SettingsState,
    c: &EspansoColors,
) -> Element<'a, SettingsMessage> {
    let (message, save_label, discard_label) = if state.raw_yaml.is_dirty {
        (
            "Unsaved Raw YAML changes — save or discard them before editing form fields or switching profiles.",
            "Save Raw YAML",
            "Discard Raw YAML",
        )
    } else if state.has_pending_text_drafts() {
        let message = match state.pending_discard.pending() {
            Some(PendingSettingsAction::SelectTab(SettingsTab::RawYaml)) => {
                "Unsaved field changes — save or discard them before switching to Raw YAML."
            }
            Some(PendingSettingsAction::ReloadFromDisk) => {
                "Unsaved field changes — save or discard them before reloading from disk."
            }
            _ => "Unsaved field changes — save or discard them before switching profiles.",
        };
        (message, "Save Field Changes", "Discard Field Changes")
    } else {
        (
            "You have unsaved setting edits — save or discard them before switching profiles.",
            "Save Edits",
            "Discard Edits",
        )
    };

    unsaved_banner(
        message,
        save_label,
        discard_label,
        SettingsMessage::SaveAndContinuePending,
        SettingsMessage::DiscardAndContinuePending,
        SettingsMessage::CancelPendingAction,
        c,
    )
}

fn view_profile_header<'a>(
    state: &'a SettingsState,
    c: &EspansoColors,
) -> Element<'a, SettingsMessage> {
    let profile_name = state.selected_profile_name();
    let is_default = state.is_selected_default();
    let default_name = state
        .default_profile_summary()
        .map_or("default.yml", |d| d.name.as_str());

    let title = if is_default {
        format!("Global Settings ({profile_name})")
    } else {
        format!("App Profile: {profile_name}")
    };
    let subtitle = if is_default {
        format!(
            "Applies globally across all applications unless overridden in an app profile  |  config/{profile_name}"
        )
    } else {
        format!(
            "Inherits unset values from {default_name} and Espanso defaults  |  config/{profile_name}"
        )
    };

    let left = column![
        text(title).size(17).color(c.text_primary),
        text(subtitle).size(12).color(c.text_muted),
    ]
    .spacing(2);

    let mut right = row![button(text("Reload").size(12))
        .padding(Padding::from([6, 10]))
        .style(secondary_button)
        .on_press(SettingsMessage::ReloadFromDisk)]
    .spacing(8)
    .align_y(Alignment::Center);

    if !is_default {
        if state.confirm_delete_profile {
            right = right.push(delete_confirm_row(
                "Delete profile?",
                SettingsMessage::ConfirmDeleteProfile,
                SettingsMessage::CancelDeleteProfile,
                c,
            ));
        } else {
            right = right.push(
                button(text("Delete Profile").size(12))
                    .padding(Padding::from([6, 12]))
                    .style(danger_button)
                    .on_press(SettingsMessage::RequestDeleteProfile),
            );
        }
    }

    row![left, space::horizontal(), right]
        .spacing(12)
        .align_y(Alignment::Center)
        .width(Length::Fill)
        .into()
}

fn view_category_tabs(state: &SettingsState) -> Element<'_, SettingsMessage> {
    let mut tabs = row![].spacing(6).align_y(Alignment::Center);
    for cat in SettingCategory::ALL {
        let active = state.active_tab == SettingsTab::Category(cat);
        tabs = tabs.push(
            button(text(cat.tab_label()).size(12))
                .padding(Padding::from([6, 12]))
                .style(pill_button(active))
                .on_press(SettingsMessage::SelectTab(SettingsTab::Category(cat))),
        );
    }

    let raw_label = if state.raw_yaml.is_dirty {
        "Raw YAML *"
    } else {
        "Raw YAML"
    };
    tabs = tabs.push(
        button(text(raw_label).size(12))
            .padding(Padding::from([6, 12]))
            .style(pill_button(state.active_tab == SettingsTab::RawYaml))
            .on_press(SettingsMessage::SelectTab(SettingsTab::RawYaml)),
    );

    scrollable(tabs)
        .direction(scrollable::Direction::Horizontal(
            scrollable::Scrollbar::new().width(4).scroller_width(4),
        ))
        .width(Length::Fill)
        .into()
}

fn view_settings_cards<'a>(
    state: &'a SettingsState,
    c: &EspansoColors,
) -> Element<'a, SettingsMessage> {
    let specs = state.visible_specs();
    if specs.is_empty() {
        let empty = if state.is_selected_default()
            && state.search_query.trim().is_empty()
            && state.active_tab == SettingsTab::Category(SettingCategory::AppMatching)
        {
            column![
                text("App Matching applies only to app-specific profiles")
                    .size(15)
                    .color(c.text_primary),
                text("Select an app profile on the left or create one to configure window title, class, executable, or OS filters.")
                    .size(12)
                    .color(c.text_muted),
                button(text("+ New App Profile").size(13))
                    .padding(Padding::from([7, 14]))
                    .style(primary_button)
                    .on_press(SettingsMessage::ToggleNewProfileForm),
            ]
            .spacing(10)
            .align_x(Alignment::Center)
        } else {
            column![
                text("No matching settings")
                    .size(15)
                    .color(c.text_secondary),
                text("Try clearing or adjusting the search filter.")
                    .size(12)
                    .color(c.text_muted),
            ]
            .spacing(6)
            .align_x(Alignment::Center)
        };

        return container(empty)
            .padding(28)
            .width(Length::Fill)
            .height(Length::Fill)
            .center_x(Length::Fill)
            .center_y(Length::Fill)
            .into();
    }

    let mut list_col = column![].spacing(10).padding(Padding {
        top: 2.0,
        right: 8.0,
        bottom: 12.0,
        left: 0.0,
    });

    if !state.search_query.trim().is_empty() {
        list_col = list_col.push(
            text(format!(
                "Showing {} matching settings across categories",
                specs.len()
            ))
            .size(12)
            .color(c.text_muted),
        );
    } else if let SettingsTab::Category(cat) = state.active_tab {
        list_col = list_col.push(text(cat.heading()).size(13).color(c.text_secondary));
    }

    for spec in specs {
        if let Some(eff) = state.effective_setting(spec.key) {
            list_col = list_col.push(view_setting_card(state, spec, &eff, c));
        }
    }

    scrollable(list_col)
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
}

fn view_setting_card<'a>(
    state: &'a SettingsState,
    spec: &'static SettingSpec,
    eff: &EffectiveSetting,
    c: &EspansoColors,
) -> Element<'a, SettingsMessage> {
    let key_badge = container(
        text(spec.key)
            .font(Font::MONOSPACE)
            .size(11)
            .color(c.text_secondary),
    )
    .padding(Padding::from([2, 7]))
    .style(chip_container);

    let mut title_row = row![
        text(spec.label).size(14).color(c.text_primary),
        key_badge,
        space::horizontal(),
    ]
    .spacing(8)
    .align_y(Alignment::Center)
    .width(Length::Fill);

    match eff.source {
        ValueSource::Overridden => {
            title_row = title_row
                .push(pill_badge("Overridden", BadgeTone::Accent, c))
                .push(
                    button(text("Reset").size(11))
                        .padding(Padding::from([3, 9]))
                        .style(secondary_button)
                        .on_press(SettingsMessage::ResetKey(spec.key)),
                );
        }
        ValueSource::InheritedFromDefault => {
            let default_name = state
                .default_profile_summary()
                .map_or("default.yml", |d| d.name.as_str());
            title_row = title_row.push(pill_badge(
                format!("Inherited ({default_name}): {}", eff.inherited_from_display),
                BadgeTone::Neutral,
                c,
            ));
        }
        ValueSource::InheritedBuiltIn => {
            title_row = title_row.push(pill_badge(
                format!("Inherited (built-in): {}", eff.inherited_from_display),
                BadgeTone::Neutral,
                c,
            ));
        }
    }

    let mut card_col = column![
        title_row,
        text(spec.description).size(12).color(c.text_secondary),
        view_setting_control(state, spec, eff, c),
    ]
    .spacing(8);

    if let Some(err) = state.field_errors.get(spec.key) {
        card_col = card_col.push(text(err.as_str()).size(11).color(c.danger));
    }

    container(card_col)
        .padding(12)
        .width(Length::Fill)
        .style(subtle_panel_container)
        .into()
}

fn view_setting_control<'a>(
    state: &'a SettingsState,
    spec: &'static SettingSpec,
    eff: &EffectiveSetting,
    c: &EspansoColors,
) -> Element<'a, SettingsMessage> {
    match spec.kind {
        SettingKind::Bool { .. } => {
            let current = eff.effective_bool();
            toggler(current)
                .label(if current { "Enabled" } else { "Disabled" })
                .size(18)
                .text_size(13)
                .on_toggle(move |val| SettingsMessage::SetBool(spec.key, val))
                .into()
        }
        SettingKind::Enum { options, .. } => pick_list(options, eff.effective_enum(), move |opt| {
            SettingsMessage::SetEnum(spec.key, opt)
        })
        .text_size(13)
        .padding(Padding::from([6, 10]))
        .style(picker_style)
        .width(Length::Fixed(240.0))
        .into(),
        SettingKind::Int { .. }
        | SettingKind::OptionalInt
        | SettingKind::OptionalString { .. }
        | SettingKind::StringList { .. } => {
            let current_text = state
                .draft_texts
                .get(spec.key)
                .cloned()
                .unwrap_or_else(|| eff.committed_text());
            let placeholder = match spec.kind {
                SettingKind::Int { .. } => "Enter integer value",
                SettingKind::OptionalInt => "Unset (enter integer in ms)",
                SettingKind::OptionalString { placeholder }
                | SettingKind::StringList { placeholder, .. } => placeholder,
                _ => "",
            };
            let input = text_input(placeholder, &current_text)
                .on_input(move |val| SettingsMessage::TextDraftChanged(spec.key, val))
                .on_submit(SettingsMessage::CommitText(spec.key))
                .font(Font::MONOSPACE)
                .size(13)
                .padding(Padding::from([6, 10]))
                .style(input_style)
                .width(Length::Fill);

            let mut row_el = row![input].spacing(8).align_y(Alignment::Center);
            if state.draft_texts.contains_key(spec.key) {
                row_el = row_el
                    .push(
                        button(text("Apply").size(12))
                            .padding(Padding::from([6, 12]))
                            .style(primary_button)
                            .on_press(SettingsMessage::CommitText(spec.key)),
                    )
                    .push(
                        button(text("Discard").size(12))
                            .padding(Padding::from([6, 10]))
                            .style(secondary_button)
                            .on_press(SettingsMessage::DiscardText(spec.key)),
                    );
            }
            row_el.into()
        }
        SettingKind::RawNote => row![
            container(
                text(eff.committed_text())
                    .font(Font::MONOSPACE)
                    .size(12)
                    .color(c.text_secondary),
            )
            .padding(Padding::from([6, 10]))
            .style(card_container)
            .width(Length::Fill),
            button(text("Edit in Raw YAML").size(12))
                .padding(Padding::from([6, 12]))
                .style(secondary_button)
                .on_press(SettingsMessage::SelectTab(SettingsTab::RawYaml)),
        ]
        .spacing(8)
        .align_y(Alignment::Center)
        .width(Length::Fill)
        .into(),
    }
}

fn view_raw_yaml_editor<'a>(
    state: &'a SettingsState,
    c: &EspansoColors,
) -> Element<'a, SettingsMessage> {
    let mut col = column![
        text("Full-file config YAML editor. Syntax and filter regexes are validated atomically before saving.")
            .size(12)
            .color(c.text_muted),
    ]
    .spacing(8)
    .height(Length::Fill);

    if let Some(err) = &state.raw_yaml.error {
        col = col.push(alert_banner(
            BadgeTone::Danger,
            text(err.as_str()).size(12).color(c.danger),
        ));
    }

    let editor = text_editor(&state.raw_yaml.content)
        .placeholder("# Espanso configuration\n")
        .font(Font::MONOSPACE)
        .size(13)
        .padding(10)
        .height(Length::Fill)
        .style(editor_style)
        .on_action(SettingsMessage::RawYamlAction);

    let mut revert_btn = button(text("Revert").size(13))
        .padding(Padding::from([7, 14]))
        .style(secondary_button);
    if state.raw_yaml.is_dirty {
        revert_btn = revert_btn.on_press(SettingsMessage::RevertRawYaml);
    }

    let footer = row![
        text(if state.raw_yaml.is_dirty {
            "Unsaved changes"
        } else {
            "Up to date with disk"
        })
        .size(12)
        .color(if state.raw_yaml.is_dirty {
            c.warning
        } else {
            c.text_muted
        }),
        space::horizontal(),
        revert_btn,
        button(text("Save YAML").size(13))
            .padding(Padding::from([7, 16]))
            .style(primary_button)
            .on_press(SettingsMessage::SaveRawYaml),
    ]
    .spacing(8)
    .align_y(Alignment::Center)
    .width(Length::Fill);

    col.push(editor)
        .push(rule::horizontal(1).style(divider_style))
        .push(footer)
        .width(Length::Fill)
        .into()
}
