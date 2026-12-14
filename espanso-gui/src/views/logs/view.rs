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

use iced::widget::{button, column, container, row, rule, scrollable, space, text, text_input};
use iced::{Alignment, Background, Border, Element, Font, Length, Padding, Theme};

use crate::theme::{
    card_container, chip_container, divider_style, input_style, pill_button, primary_button,
    secondary_button, subtle_panel_container, BadgeTone, EspansoColors,
};
use crate::views::widgets::{alert_banner, pill_badge, section_panel};

use super::state::{
    DiagnosticItem, LogEntry, LogLevel, LogLevelFilter, LogsMessage, LogsState, LogsTab,
    StatsPeriod, TopTriggerStat,
};

#[must_use]
pub fn view<'a>(state: &'a LogsState, theme: &Theme) -> Element<'a, LogsMessage> {
    let c = EspansoColors::from_theme(theme);

    let toolbar = view_toolbar(state, &c);
    let body: Element<'a, LogsMessage> = match state.active_tab {
        LogsTab::Diagnostics => view_diagnostics_tab(state, &c),
        LogsTab::Logs => view_logs_tab(state, &c),
        LogsTab::Stats => view_stats_tab(state, &c),
    };

    column![
        toolbar,
        rule::horizontal(1).style(divider_style),
        container(body).width(Length::Fill).height(Length::Fill),
    ]
    .spacing(12)
    .width(Length::Fill)
    .height(Length::Fill)
    .into()
}

fn view_toolbar<'a>(state: &'a LogsState, _c: &EspansoColors) -> Element<'a, LogsMessage> {
    let diag_count = state.total_diagnostic_errors();
    let diag_label = if diag_count > 0 {
        format!("Diagnostics ({diag_count})")
    } else {
        "Diagnostics".to_string()
    };

    let diag_tab = button(text(diag_label).size(13))
        .padding(Padding::from([7, 12]))
        .style(pill_button(state.active_tab == LogsTab::Diagnostics))
        .on_press(LogsMessage::SelectTab(LogsTab::Diagnostics));

    let logs_tab = button(text("Live Logs").size(13))
        .padding(Padding::from([7, 12]))
        .style(pill_button(state.active_tab == LogsTab::Logs))
        .on_press(LogsMessage::SelectTab(LogsTab::Logs));

    let stats_tab = button(text("Usage Stats").size(13))
        .padding(Padding::from([7, 12]))
        .style(pill_button(state.active_tab == LogsTab::Stats))
        .on_press(LogsMessage::SelectTab(LogsTab::Stats));

    let copy_btn = button(text("Copy Diagnostic Summary").size(13))
        .padding(Padding::from([8, 14]))
        .style(primary_button)
        .on_press(LogsMessage::CopyDiagnosticSummary);

    row![
        row![diag_tab, logs_tab, stats_tab]
            .spacing(6)
            .align_y(Alignment::Center),
        space::horizontal(),
        copy_btn,
    ]
    .spacing(10)
    .align_y(Alignment::Center)
    .width(Length::Fill)
    .into()
}

fn view_diagnostics_tab<'a>(state: &'a LogsState, c: &EspansoColors) -> Element<'a, LogsMessage> {
    let error_count = state.total_diagnostic_errors();
    let file_count = state.diagnostics.len();

    let (status_title, status_sub, badge_tone, badge_label) = if state.fatal_error.is_some() {
        (
            "Fatal Configuration Error",
            "Espanso could not finish loading your configuration.",
            BadgeTone::Danger,
            "FATAL".to_string(),
        )
    } else if error_count > 0 {
        (
            "Config Validation Issues Detected",
            "Fix the files below in Raw YAML and reload to clear warnings.",
            BadgeTone::Warning,
            format!("{error_count} error(s) in {file_count} file(s)"),
        )
    } else {
        (
            "Configuration Valid",
            "All configuration profiles and match files parsed without errors.",
            BadgeTone::Success,
            "OK".to_string(),
        )
    };

    let summary_card = section_panel(
        row![
            column![
                row![
                    text(status_title).size(16).color(c.text_primary),
                    pill_badge(badge_label, badge_tone, c),
                ]
                .spacing(10)
                .align_y(Alignment::Center),
                text(status_sub).size(12).color(c.text_muted),
            ]
            .spacing(4),
            space::horizontal(),
            button(text("Refresh").size(12))
                .padding(Padding::from([7, 12]))
                .style(secondary_button)
                .on_press(LogsMessage::RefreshDiagnostics),
        ]
        .spacing(12)
        .align_y(Alignment::Center)
        .width(Length::Fill),
    );

    let mut content = column![summary_card].spacing(12).width(Length::Fill);

    if let Some(fatal) = &state.fatal_error {
        content = content.push(alert_banner(
            BadgeTone::Danger,
            text(fatal.as_str()).size(12).color(c.danger),
        ));
    }

    if state.diagnostics.is_empty() {
        content = content.push(
            container(
                text("No configuration or match validation errors found.")
                    .size(13)
                    .color(c.text_secondary),
            )
            .padding(18)
            .width(Length::Fill)
            .style(subtle_panel_container),
        );
    } else {
        for item in &state.diagnostics {
            content = content.push(view_diagnostic_card(item, c));
        }
    }

    scrollable(content)
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
}

fn view_diagnostic_card<'a>(
    item: &'a DiagnosticItem,
    c: &EspansoColors,
) -> Element<'a, LogsMessage> {
    let kind_label = if item.is_config_file {
        "CONFIG"
    } else {
        "MATCH"
    };

    let header = row![
        row![
            text(item.display_name.as_str())
                .size(14)
                .font(Font::MONOSPACE)
                .color(c.text_primary),
            pill_badge(kind_label, BadgeTone::Neutral, c),
        ]
        .spacing(8)
        .align_y(Alignment::Center),
        space::horizontal(),
        button(text("Open Raw YAML").size(12))
            .padding(Padding::from([6, 12]))
            .style(secondary_button)
            .on_press(LogsMessage::OpenRawFile {
                path: item.file.clone(),
                is_config_file: item.is_config_file,
            }),
    ]
    .spacing(10)
    .align_y(Alignment::Center)
    .width(Length::Fill);

    let mut err_col = column![].spacing(6).width(Length::Fill);
    for err in &item.errors {
        err_col = err_col.push(
            text(err.as_str())
                .size(12)
                .font(Font::MONOSPACE)
                .color(c.danger),
        );
    }

    let err_panel = container(err_col)
        .padding(10)
        .width(Length::Fill)
        .style(subtle_panel_container);

    section_panel(column![header, err_panel].spacing(10).width(Length::Fill))
}

fn view_logs_tab<'a>(state: &'a LogsState, c: &EspansoColors) -> Element<'a, LogsMessage> {
    let mut filter_pills = row![].spacing(6).align_y(Alignment::Center);
    for level in LogLevelFilter::ALL {
        filter_pills = filter_pills.push(
            button(text(level.label()).size(12))
                .padding(Padding::from([6, 11]))
                .style(pill_button(state.level_filter == level))
                .on_press(LogsMessage::SetLevelFilter(level)),
        );
    }

    let search = text_input("Filter log lines...", &state.log_search_query)
        .on_input(LogsMessage::SearchChanged)
        .padding(Padding::from([7, 11]))
        .size(13)
        .style(input_style)
        .width(Length::Fill);

    let mut search_row = row![search].spacing(6).align_y(Alignment::Center);
    if !state.log_search_query.is_empty() {
        search_row = search_row.push(
            button(text("Clear").size(12))
                .padding(Padding::from([6, 10]))
                .style(secondary_button)
                .on_press(LogsMessage::SearchChanged(String::new())),
        );
    }

    let refresh_btn = button(text("Refresh").size(12))
        .padding(Padding::from([7, 12]))
        .style(secondary_button)
        .on_press(LogsMessage::RefreshLogs);

    let controls = row![filter_pills, search_row, refresh_btn]
        .spacing(10)
        .align_y(Alignment::Center)
        .width(Length::Fill);

    let (visible, total) = state.visible_log_entries();
    let shown = visible.len();
    let count_caption = if !state.log_file_exists {
        "espanso.log not found yet".to_string()
    } else if state.log_truncated {
        format!(
            "Showing {shown} of {total} matching lines ({} buffered, tail capped)",
            state.log_entries.len()
        )
    } else if total != state.log_entries.len() {
        format!(
            "Showing {shown} of {total} matching lines ({} total)",
            state.log_entries.len()
        )
    } else {
        format!("Showing {shown} of {total} lines")
    };

    let body: Element<'a, LogsMessage> = if let Some(err) = &state.log_read_error {
        alert_banner(
            BadgeTone::Danger,
            text(err.as_str()).size(13).color(c.danger),
        )
    } else if !state.log_file_exists {
        container(
            column![
                text("No log file found").size(15).color(c.text_primary),
                text("Start the Espanso daemon to generate espanso.log in the runtime directory.")
                    .size(12)
                    .color(c.text_muted),
            ]
            .spacing(6),
        )
        .padding(18)
        .width(Length::Fill)
        .style(subtle_panel_container)
        .into()
    } else if visible.is_empty() {
        container(
            text("No log lines match the current level or search filter.")
                .size(13)
                .color(c.text_muted),
        )
        .padding(18)
        .width(Length::Fill)
        .style(subtle_panel_container)
        .into()
    } else {
        let mut lines_col = column![].spacing(3).width(Length::Fill);
        if shown < total {
            lines_col = lines_col.push(
                button(text(format!("Show older lines ({shown} of {total})")).size(12))
                    .padding(Padding::from([6, 12]))
                    .width(Length::Fill)
                    .style(secondary_button)
                    .on_press(LogsMessage::ShowMoreLogs),
            );
        }
        for entry in visible {
            lines_col = lines_col.push(view_log_line(entry, c));
        }
        container(
            scrollable(lines_col)
                .width(Length::Fill)
                .height(Length::Fill),
        )
        .padding(12)
        .width(Length::Fill)
        .height(Length::Fill)
        .style(subtle_panel_container)
        .into()
    };

    column![
        controls,
        text(count_caption).size(11).color(c.text_muted),
        body,
    ]
    .spacing(8)
    .width(Length::Fill)
    .height(Length::Fill)
    .into()
}

fn view_log_line<'a>(entry: &'a LogEntry, c: &EspansoColors) -> Element<'a, LogsMessage> {
    let color = match entry.level {
        LogLevel::Error => c.danger,
        LogLevel::Warn => c.warning,
        LogLevel::Info => c.text_primary,
        LogLevel::Debug | LogLevel::Other => c.text_muted,
    };

    text(entry.raw.as_str())
        .size(12)
        .font(Font::MONOSPACE)
        .color(color)
        .into()
}

fn view_stats_tab<'a>(state: &'a LogsState, c: &EspansoColors) -> Element<'a, LogsMessage> {
    let mut period_pills = row![].spacing(6).align_y(Alignment::Center);
    for period in StatsPeriod::ALL {
        period_pills = period_pills.push(
            button(text(period.label()).size(12))
                .padding(Padding::from([6, 11]))
                .style(pill_button(state.stats_period == period))
                .on_press(LogsMessage::SelectStatsPeriod(period)),
        );
    }

    let header = row![
        text("Period:").size(12).color(c.text_secondary),
        period_pills,
        space::horizontal(),
        button(text("Refresh").size(12))
            .padding(Padding::from([7, 12]))
            .style(secondary_button)
            .on_press(LogsMessage::RefreshStats),
    ]
    .spacing(8)
    .align_y(Alignment::Center)
    .width(Length::Fill);

    let content: Element<'a, LogsMessage> = if !state.stats.db_exists {
        section_panel(
            column![
                text("Usage statistics are not enabled yet")
                    .size(16)
                    .color(c.text_primary),
                text("No stats.db file was found in your Espanso config directory. All statistics stay strictly local on your machine.")
                    .size(13)
                    .color(c.text_secondary),
                container(
                    text("Add the following to config/default.yml and reload Espanso:\n\nstats:\n  enabled: true")
                        .size(12)
                        .font(Font::MONOSPACE)
                        .color(c.text_primary),
                )
                .padding(12)
                .width(Length::Fill)
                .style(subtle_panel_container),
            ]
            .spacing(10),
        )
    } else if let Some(err) = &state.stats.error {
        alert_banner(
            BadgeTone::Danger,
            text(err.as_str()).size(13).color(c.danger),
        )
    } else {
        let total_card = container(
            column![
                text("Total Expansions").size(12).color(c.text_muted),
                text(state.stats.total_expansions.to_string())
                    .size(28)
                    .color(c.accent),
            ]
            .spacing(4),
        )
        .padding(16)
        .width(Length::FillPortion(1))
        .style(card_container);

        let unique_card = container(
            column![
                text("Unique Triggers").size(12).color(c.text_muted),
                text(state.stats.unique_triggers.to_string())
                    .size(28)
                    .color(c.text_primary),
            ]
            .spacing(4),
        )
        .padding(16)
        .width(Length::FillPortion(1))
        .style(card_container);

        let metrics_row = row![total_card, unique_card]
            .spacing(12)
            .width(Length::Fill);

        let max_count = state
            .stats
            .top_triggers
            .iter()
            .map(|item| item.count)
            .max()
            .unwrap_or(1)
            .max(1);

        let mut top_col = column![text("Top 20 Triggers").size(15).color(c.text_primary)]
            .spacing(10)
            .width(Length::Fill);

        if state.stats.top_triggers.is_empty() {
            top_col = top_col.push(
                text("No expansions recorded for this period.")
                    .size(13)
                    .color(c.text_muted),
            );
        } else {
            for (idx, item) in state.stats.top_triggers.iter().enumerate() {
                top_col = top_col.push(view_top_trigger_row(idx + 1, item, max_count, c));
            }
        }

        let top_card = section_panel(top_col);

        scrollable(
            column![metrics_row, top_card]
                .spacing(12)
                .width(Length::Fill),
        )
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
    };

    column![header, content]
        .spacing(12)
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
}

fn view_top_trigger_row<'a>(
    rank: usize,
    item: &'a TopTriggerStat,
    max_count: i64,
    c: &EspansoColors,
) -> Element<'a, LogsMessage> {
    let count_units = u128::try_from(item.count.max(0)).unwrap_or(0);
    let max_units = u128::try_from(max_count.max(1)).unwrap_or(1);
    let filled_units = ((count_units * 1000) / max_units).clamp(1, 1000) as u16;
    let empty_units = 1000u16.saturating_sub(filled_units);

    let bar_fill = container(space::Space::new().height(10)).style(move |theme: &Theme| {
        let colors = EspansoColors::from_theme(theme);
        container::Style {
            background: Some(Background::Color(colors.accent)),
            border: Border {
                radius: 5.0.into(),
                ..Border::default()
            },
            ..container::Style::default()
        }
    });

    let bar_track_row = if empty_units == 0 {
        row![bar_fill.width(Length::Fill)].width(Length::Fill)
    } else {
        row![
            bar_fill.width(Length::FillPortion(filled_units)),
            space::horizontal().width(Length::FillPortion(empty_units)),
        ]
        .width(Length::Fill)
    };

    let bar_track = container(bar_track_row)
        .width(Length::Fill)
        .height(Length::Fixed(10.0))
        .style(move |theme: &Theme| {
            let colors = EspansoColors::from_theme(theme);
            container::Style {
                background: Some(Background::Color(colors.surface_alt)),
                border: Border {
                    radius: 5.0.into(),
                    ..Border::default()
                },
                ..container::Style::default()
            }
        });

    row![
        text(format!("#{rank}"))
            .size(12)
            .color(c.text_muted)
            .width(Length::Fixed(32.0)),
        container(
            text(item.trigger.as_str())
                .size(12)
                .font(Font::MONOSPACE)
                .color(c.text_primary),
        )
        .padding(Padding::from([3, 8]))
        .width(Length::Fixed(170.0))
        .style(chip_container),
        bar_track,
        text(item.count.to_string())
            .size(13)
            .font(Font::MONOSPACE)
            .color(c.text_secondary)
            .width(Length::Fixed(56.0)),
    ]
    .spacing(10)
    .align_y(Alignment::Center)
    .width(Length::Fill)
    .into()
}
