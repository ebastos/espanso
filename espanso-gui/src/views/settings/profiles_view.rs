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
    button, checkbox, column, container, pick_list, row, rule, scrollable, space, text, text_input,
};
use iced::{Alignment, Element, Font, Length, Padding};

use crate::theme::{
    divider_style, input_style, picker_style, primary_button, secondary_button,
    selectable_card_button, subtle_panel_container, BadgeTone, EspansoColors,
};
use crate::views::common::paths_refer_to_same_file;
use crate::views::widgets::pill_badge;

use super::schema::FILTER_OS_OPTIONS;
use super::state::{NewAppProfileDraft, SettingsMessage, SettingsState};
use super::value::resolve_default_config_path;

pub(super) fn view_profiles_column<'a>(
    state: &'a SettingsState,
    c: &EspansoColors,
) -> Element<'a, SettingsMessage> {
    let header = row![
        column![
            text("Config Profiles").size(16).color(c.text_primary),
            text("Global defaults & app overrides")
                .size(11)
                .color(c.text_muted),
        ]
        .spacing(2),
        space::horizontal(),
        button(text("+ New App Profile").size(12))
            .padding(Padding::from([6, 10]))
            .style(primary_button)
            .on_press(SettingsMessage::ToggleNewProfileForm),
    ]
    .spacing(8)
    .align_y(Alignment::Center);

    let mut col = column![header].spacing(10).height(Length::Fill);
    if let Some(draft) = &state.new_profile {
        col = col.push(view_new_profile_form(draft, c));
    }

    let default_path = state.default_profile_summary().map_or_else(
        || resolve_default_config_path(&state.config_dir),
        |d| d.path.clone(),
    );
    let default_name = state
        .default_profile_summary()
        .map_or("default.yml", |d| d.name.as_str());
    let default_err = state
        .default_profile_summary()
        .and_then(|d| d.parse_error.as_deref());

    let mut default_badges = row![pill_badge("DEFAULT", BadgeTone::Accent, c)].spacing(4);
    if default_err.is_some() {
        default_badges = default_badges.push(pill_badge("ERR", BadgeTone::Danger, c));
    }

    let default_card = button(
        column![
            row![
                text("Default").size(14).color(c.text_primary),
                space::horizontal(),
                default_badges,
            ]
            .align_y(Alignment::Center)
            .width(Length::Fill),
            text(default_name)
                .font(Font::MONOSPACE)
                .size(11)
                .color(c.text_muted),
        ]
        .spacing(4)
        .width(Length::Fill),
    )
    .padding(Padding::from([10, 12]))
    .width(Length::Fill)
    .style(selectable_card_button(state.is_selected_default()))
    .on_press(SettingsMessage::SelectProfile(default_path));

    let app_profiles = state.app_profiles();
    let mut profile_list = column![
        default_card,
        rule::horizontal(1).style(divider_style),
        text(format!("App-Specific Profiles ({})", app_profiles.len()))
            .size(12)
            .color(c.text_muted),
    ]
    .spacing(8)
    .padding(Padding {
        top: 0.0,
        right: 6.0,
        bottom: 8.0,
        left: 0.0,
    });

    if app_profiles.is_empty() {
        profile_list = profile_list.push(
            container(
                column![
                    text("No app profiles yet").size(13).color(c.text_secondary),
                    text("Create an app profile to customize settings or disable Espanso for specific apps.")
                        .size(11)
                        .color(c.text_muted),
                ]
                .spacing(4),
            )
            .padding(10)
            .width(Length::Fill)
            .style(subtle_panel_container),
        );
    } else {
        for profile in app_profiles {
            let selected = paths_refer_to_same_file(&state.selected_profile_path, &profile.path);
            let mut badges = row![pill_badge("APP", BadgeTone::Neutral, c)].spacing(4);
            if profile.parse_error.is_some() {
                badges = badges.push(pill_badge("ERR", BadgeTone::Danger, c));
            }
            let summary_text = state
                .profile_summaries
                .get(&profile.path)
                .map_or("Unable to parse YAML", String::as_str);

            profile_list = profile_list.push(
                button(
                    column![
                        row![
                            text(profile.name.as_str())
                                .font(Font::MONOSPACE)
                                .size(13)
                                .color(c.text_primary),
                            space::horizontal(),
                            badges,
                        ]
                        .align_y(Alignment::Center)
                        .width(Length::Fill),
                        text(summary_text).size(11).color(c.text_muted),
                    ]
                    .spacing(4)
                    .width(Length::Fill),
                )
                .padding(Padding::from([10, 12]))
                .width(Length::Fill)
                .style(selectable_card_button(selected))
                .on_press(SettingsMessage::SelectProfile(profile.path.clone())),
            );
        }
    }

    col.push(
        scrollable(profile_list)
            .width(Length::Fill)
            .height(Length::Fill),
    )
    .width(Length::Fill)
    .into()
}

fn view_new_profile_form<'a>(
    draft: &'a NewAppProfileDraft,
    c: &EspansoColors,
) -> Element<'a, SettingsMessage> {
    let mono_input = |placeholder: &'a str, val: &'a str, msg: fn(String) -> SettingsMessage| {
        text_input(placeholder, val)
            .on_input(msg)
            .font(Font::MONOSPACE)
            .padding(Padding::from([5, 9]))
            .size(12)
            .style(input_style)
            .width(Length::Fill)
    };

    let name_in = text_input("Profile filename (e.g. vscode.yml)", &draft.name)
        .on_input(SettingsMessage::NewProfileNameChanged)
        .on_submit(SettingsMessage::CreateNewProfile)
        .padding(Padding::from([6, 9]))
        .size(12)
        .style(input_style)
        .width(Length::Fill);

    let os_picker = pick_list(
        FILTER_OS_OPTIONS,
        Some(draft.filter_os),
        SettingsMessage::NewProfileOsChanged,
    )
    .text_size(12)
    .padding(Padding::from([5, 8]))
    .style(picker_style)
    .width(Length::Fill);

    let mut form = column![
        text("New App Profile").size(13).color(c.text_primary),
        name_in,
        mono_input(
            "filter_title regex (optional)",
            &draft.filter_title,
            SettingsMessage::NewProfileTitleChanged
        ),
        mono_input(
            "filter_class regex (optional)",
            &draft.filter_class,
            SettingsMessage::NewProfileClassChanged
        ),
        mono_input(
            "filter_exec regex (optional)",
            &draft.filter_exec,
            SettingsMessage::NewProfileExecChanged
        ),
        row![text("OS:").size(12).color(c.text_muted), os_picker]
            .spacing(6)
            .align_y(Alignment::Center),
        checkbox(draft.disable_in_app)
            .label("Disable Espanso in this app (enable: false)")
            .text_size(12)
            .on_toggle(SettingsMessage::NewProfileDisableToggled),
    ]
    .spacing(7);

    if let Some(err) = &draft.error {
        form = form.push(text(err.as_str()).size(11).color(c.danger));
    }

    form = form.push(
        row![
            button(text("Create Profile").size(12))
                .padding(Padding::from([6, 12]))
                .style(primary_button)
                .on_press(SettingsMessage::CreateNewProfile),
            button(text("Cancel").size(12))
                .padding(Padding::from([6, 10]))
                .style(secondary_button)
                .on_press(SettingsMessage::CancelNewProfile),
        ]
        .spacing(8),
    );

    container(form)
        .padding(10)
        .width(Length::Fill)
        .style(subtle_panel_container)
        .into()
}
