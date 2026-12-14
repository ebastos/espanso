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

use iced::widget::{button, container, row, space, text};
use iced::{Alignment, Element, Length, Padding, Theme};

use crate::theme::{
    badge_container, dot_container, secondary_button, topbar_container, transparent_badge_button,
    BadgeTone, EspansoColors, ThemePreference,
};
use crate::views::widgets::pill_badge;
use crate::{DaemonState, WorkerStatusSnapshot};

#[derive(Debug, Clone)]
pub enum StatusBarMessage {
    ToggleEnabled,
    ReloadWorker,
    OpenConfigFolder,
    CycleTheme,
    OpenLogs,
}

#[must_use]
pub fn view<'a>(
    status: &'a WorkerStatusSnapshot,
    theme_preference: ThemePreference,
    theme: &Theme,
) -> Element<'a, StatusBarMessage> {
    let c = EspansoColors::from_theme(theme);

    let (dot_color, status_bg, status_fg, status_label) = match &status.daemon_state {
        DaemonState::Running => (c.success, c.success_soft, c.success, "Running".to_string()),
        DaemonState::Disabled => (c.warning, c.warning_soft, c.warning, "Paused".to_string()),
        DaemonState::SecureInput(Some(app)) => (
            c.warning,
            c.warning_soft,
            c.warning,
            format!("SecureInput ({app})"),
        ),
        DaemonState::SecureInput(None) => (
            c.warning,
            c.warning_soft,
            c.warning,
            "SecureInput".to_string(),
        ),
        DaemonState::Stopped => (
            c.danger,
            c.danger_soft,
            c.danger,
            if status.is_daemon_running {
                "Worker Stopped".to_string()
            } else {
                "Stopped".to_string()
            },
        ),
    };

    let status_pill = container(
        row![
            container(space::Space::new().width(8).height(8)).style(dot_container(dot_color)),
            text(status_label).size(13),
        ]
        .spacing(7)
        .align_y(Alignment::Center),
    )
    .padding(Padding::from([5, 11]))
    .style(badge_container(status_bg, status_fg, dot_color));

    let match_count_text = if status.loaded_match_count == 1 {
        "1 match".to_string()
    } else {
        format!("{} matches", status.loaded_match_count)
    };
    let match_badge = pill_badge(match_count_text, BadgeTone::Neutral, &c);

    let mut left_group = row![status_pill, match_badge]
        .spacing(10)
        .align_y(Alignment::Center);

    if status.non_fatal_error_count > 0 {
        let error_label = if status.non_fatal_error_count == 1 {
            "1 config warning".to_string()
        } else {
            format!("{} config warnings", status.non_fatal_error_count)
        };
        let error_badge = button(text(error_label).size(12))
            .padding(Padding::from([4, 10]))
            .style(transparent_badge_button(c.danger_soft, c.danger, c.danger))
            .on_press(StatusBarMessage::OpenLogs);
        left_group = left_group.push(error_badge);
    }

    let toggle_label = match status.daemon_state {
        DaemonState::Disabled => "Resume",
        DaemonState::Running | DaemonState::SecureInput(_) | DaemonState::Stopped => "Pause",
    };
    let worker_alive = !matches!(status.daemon_state, DaemonState::Stopped);

    let mut toggle_btn = button(text(toggle_label).size(13))
        .padding(Padding::from([6, 12]))
        .style(secondary_button);
    if worker_alive {
        toggle_btn = toggle_btn.on_press(StatusBarMessage::ToggleEnabled);
    }

    let mut reload_btn = button(text("Reload").size(13))
        .padding(Padding::from([6, 12]))
        .style(secondary_button);
    if worker_alive {
        reload_btn = reload_btn.on_press(StatusBarMessage::ReloadWorker);
    }

    let folder_btn = button(text("Open Folder").size(13))
        .padding(Padding::from([6, 12]))
        .style(secondary_button)
        .on_press(StatusBarMessage::OpenConfigFolder);

    let theme_btn = button(text(format!("Theme: {}", theme_preference.label())).size(13))
        .padding(Padding::from([6, 12]))
        .style(secondary_button)
        .on_press(StatusBarMessage::CycleTheme);

    let right_group = row![toggle_btn, reload_btn, folder_btn, theme_btn]
        .spacing(8)
        .align_y(Alignment::Center);

    container(
        row![left_group, space::horizontal(), right_group]
            .spacing(12)
            .align_y(Alignment::Center)
            .width(Length::Fill),
    )
    .padding(Padding::from([10, 18]))
    .width(Length::Fill)
    .style(topbar_container)
    .into()
}
