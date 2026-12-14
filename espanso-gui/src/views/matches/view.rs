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

use iced::widget::{button, column, container, row, rule, scrollable, space, text, text_input, Id};
use iced::{Alignment, Element, Font, Length, Padding, Theme};

use crate::theme::{
    chip_container, divider_style, input_style, pill_button, primary_button, secondary_button,
    selectable_card_button, BadgeTone, EspansoColors,
};
use crate::views::widgets::{alert_banner, pill_badge, search_bar, section_panel};

use super::editor_view::view_editor_pane;
use super::state::{FileFilter, MatchItem, MatchesMessage, MatchesState};

#[must_use]
pub fn view<'a>(state: &'a MatchesState, theme: &Theme) -> Element<'a, MatchesMessage> {
    let c = EspansoColors::from_theme(theme);
    let visible = state.visible_filtered_items();

    let mut top_section = column![view_toolbar(state), view_file_bar(state, &c)].spacing(10);
    if let Some(new_name) = &state.new_file_input {
        top_section = top_section.push(view_new_file_bar(
            new_name,
            state.new_file_error.as_deref(),
            &c,
        ));
    }
    if !state.file_load_errors.is_empty() {
        top_section = top_section.push(view_file_errors_strip(state, &c));
    }

    let split = row![
        container(view_match_list(state, &visible, &c))
            .width(Length::FillPortion(2))
            .height(Length::Fill),
        rule::vertical(1).style(divider_style),
        container(view_editor_pane(state, &c))
            .width(Length::FillPortion(3))
            .height(Length::Fill),
    ]
    .spacing(14)
    .height(Length::Fill);

    column![top_section, rule::horizontal(1).style(divider_style), split]
        .spacing(12)
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
}

#[must_use]
pub fn search_input_id() -> Id {
    Id::new("matches-search-input")
}

fn view_toolbar(state: &MatchesState) -> Element<'_, MatchesMessage> {
    let search = search_bar(
        Some(search_input_id()),
        &state.search_query,
        "Search triggers, regex, labels, or replacements...",
        MatchesMessage::SearchChanged,
        MatchesMessage::SearchChanged(String::new()),
    );

    let new_match_btn = button(text("+ New Match").size(13))
        .padding(Padding::from([8, 14]))
        .style(primary_button)
        .on_press(MatchesMessage::NewMatch);

    let new_file_btn = button(text("+ New File").size(13))
        .padding(Padding::from([8, 12]))
        .style(secondary_button)
        .on_press(MatchesMessage::ToggleNewFileInput);

    let refresh_btn = button(text("Refresh").size(13))
        .padding(Padding::from([8, 12]))
        .style(secondary_button)
        .on_press(MatchesMessage::ReloadFromDisk);

    row![search, new_match_btn, new_file_btn, refresh_btn]
        .spacing(8)
        .align_y(Alignment::Center)
        .width(Length::Fill)
        .into()
}

fn view_file_bar<'a>(state: &'a MatchesState, c: &EspansoColors) -> Element<'a, MatchesMessage> {
    let mut pills = row![
        button(text(format!("All ({})", state.items.len())).size(12))
            .padding(Padding::from([5, 11]))
            .style(pill_button(matches!(
                state.selected_file_filter,
                FileFilter::All
            )))
            .on_press(MatchesMessage::SelectFileFilter(FileFilter::All))
    ]
    .spacing(6)
    .align_y(Alignment::Center);

    for file in &state.files {
        let is_selected = matches!(
            &state.selected_file_filter,
            FileFilter::File(path) if path == &file.path
        );
        let mut label_row = row![text(format!("{} ({})", file.name, file.match_count)).size(12)]
            .spacing(6)
            .align_y(Alignment::Center);
        if file.is_package {
            label_row = label_row.push(pill_badge("PKG", BadgeTone::Neutral, c));
        }
        if file.parse_error.is_some() {
            label_row = label_row.push(pill_badge("ERR", BadgeTone::Danger, c));
        }

        pills = pills.push(
            button(label_row)
                .padding(Padding::from([5, 10]))
                .style(pill_button(is_selected))
                .on_press(MatchesMessage::SelectFileFilter(FileFilter::File(
                    file.path.clone(),
                ))),
        );
    }

    scrollable(pills)
        .direction(scrollable::Direction::Horizontal(
            scrollable::Scrollbar::new().width(4).scroller_width(4),
        ))
        .width(Length::Fill)
        .into()
}

fn view_new_file_bar<'a>(
    name: &'a str,
    err: Option<&'a str>,
    c: &EspansoColors,
) -> Element<'a, MatchesMessage> {
    let input = text_input("New match filename (e.g. emails.yml)", name)
        .on_input(MatchesMessage::NewFileNameChanged)
        .on_submit(MatchesMessage::CreateNewFile)
        .padding(Padding::from([6, 10]))
        .size(13)
        .style(input_style)
        .width(Length::Fixed(260.0));

    let create_btn = button(text("Create File").size(12))
        .padding(Padding::from([6, 12]))
        .style(primary_button)
        .on_press(MatchesMessage::CreateNewFile);

    let cancel_btn = button(text("Cancel").size(12))
        .padding(Padding::from([6, 10]))
        .style(secondary_button)
        .on_press(MatchesMessage::CancelNewFile);

    let mut content = column![row![input, create_btn, cancel_btn]
        .spacing(8)
        .align_y(Alignment::Center)]
    .spacing(6);

    if let Some(error_msg) = err {
        content = content.push(text(error_msg).size(12).color(c.danger));
    }

    section_panel(content)
}

fn view_file_errors_strip<'a>(
    state: &'a MatchesState,
    c: &EspansoColors,
) -> Element<'a, MatchesMessage> {
    let mut col = column![
        text("Some match files could not be loaded into the structured editor:")
            .size(12)
            .color(c.warning)
    ]
    .spacing(4);

    for (name, err) in &state.file_load_errors {
        let mut r = row![text(format!("{name}: {err}"))
            .size(11)
            .color(c.text_secondary)
            .wrapping(text::Wrapping::WordOrGlyph)]
        .spacing(8)
        .align_y(Alignment::Center);
        if let Some(file) = state.files.iter().find(|f| &f.name == name) {
            r = r.push(
                button(text("Open Raw YAML").size(11))
                    .padding(Padding::from([3, 8]))
                    .style(secondary_button)
                    .on_press(MatchesMessage::OpenRawYamlFile(file.path.clone())),
            );
        }
        col = col.push(r);
    }

    alert_banner(BadgeTone::Warning, col)
}

fn view_match_list<'a>(
    state: &'a MatchesState,
    visible: &[&'a MatchItem],
    c: &EspansoColors,
) -> Element<'a, MatchesMessage> {
    let total_filtered = state.filtered_count();
    let header = row![
        text(format!("Matches ({total_filtered})"))
            .size(13)
            .color(c.text_muted),
        space::horizontal(),
    ]
    .align_y(Alignment::Center);

    if visible.is_empty() {
        let empty = container(
            column![
                text("No matches found").size(15).color(c.text_secondary),
                text("Try adjusting your search or create a new match.")
                    .size(12)
                    .color(c.text_muted),
                button(text("+ Create Match").size(13))
                    .padding(Padding::from([7, 14]))
                    .style(primary_button)
                    .on_press(MatchesMessage::NewMatch),
            ]
            .spacing(8)
            .align_x(Alignment::Center),
        )
        .padding(24)
        .width(Length::Fill)
        .center_x(Length::Fill);

        return column![header, empty]
            .spacing(8)
            .width(Length::Fill)
            .height(Length::Fill)
            .into();
    }

    let mut list_col = column![].spacing(8).padding(Padding {
        top: 0.0,
        right: 6.0,
        bottom: 8.0,
        left: 0.0,
    });

    for item in visible {
        let is_selected = state.selected_key.as_ref() == Some(&item.key());
        list_col = list_col.push(view_match_card(item, is_selected, c));
    }

    if state.visible_limit < total_filtered {
        let shown = visible.len();
        list_col = list_col.push(
            button(text(format!("Showing {shown} of {total_filtered} — Load more")).size(12))
                .padding(Padding::from([8, 12]))
                .width(Length::Fill)
                .style(secondary_button)
                .on_press(MatchesMessage::LoadMore),
        );
    }

    column![
        header,
        scrollable(list_col)
            .on_scroll(MatchesMessage::ListScrolled)
            .width(Length::Fill)
            .height(Length::Fill),
    ]
    .spacing(8)
    .width(Length::Fill)
    .height(Length::Fill)
    .into()
}

fn view_match_card<'a>(
    item: &'a MatchItem,
    is_selected: bool,
    c: &EspansoColors,
) -> Element<'a, MatchesMessage> {
    let mut trigger_chips = row![].spacing(5).align_y(Alignment::Center);

    if !item.triggers_display.is_empty() {
        for trig in item.triggers_display.iter().take(3) {
            trigger_chips = trigger_chips.push(
                container(
                    text(truncate_chip_label(trig, 18))
                        .font(Font::MONOSPACE)
                        .size(12),
                )
                .padding(Padding::from([2, 7]))
                .style(chip_container),
            );
        }
        if item.triggers_display.len() > 3 {
            trigger_chips = trigger_chips.push(
                text(format!("+{}", item.triggers_display.len() - 3))
                    .size(11)
                    .color(c.text_muted),
            );
        }
    } else if let Some(regex) = &item.regex_display {
        let label = format!("/{}/", truncate_chip_label(regex, 16));
        trigger_chips = trigger_chips.push(
            container(text(label).font(Font::MONOSPACE).size(12))
                .padding(Padding::from([2, 7]))
                .style(chip_container),
        );
    } else {
        trigger_chips = trigger_chips.push(
            container(text("(no trigger)").size(12).color(c.text_muted))
                .padding(Padding::from([2, 7]))
                .style(chip_container),
        );
    }

    let mut badges = row![].spacing(4).align_y(Alignment::Center);
    if item.has_conflict {
        badges = badges.push(pill_badge("Conflict", BadgeTone::Warning, c));
    }
    if item.is_package {
        badges = badges.push(pill_badge("PKG", BadgeTone::Neutral, c));
    }

    let top_row = row![container(trigger_chips.wrap()).width(Length::Fill), badges,]
        .spacing(6)
        .align_y(Alignment::Center)
        .width(Length::Fill);

    let preview = text(item.preview_line.as_str())
        .size(13)
        .color(c.text_secondary)
        .wrapping(text::Wrapping::WordOrGlyph);

    let meta_text = if item.has_conflict && !item.conflict_files.is_empty() {
        format!(
            "{}  |  Duplicate trigger in: {}",
            item.file_name,
            item.conflict_files.join(", ")
        )
    } else {
        item.file_name.clone()
    };
    let footer = text(meta_text)
        .size(11)
        .color(c.text_muted)
        .wrapping(text::Wrapping::WordOrGlyph);

    let card_content = column![top_row, preview, footer]
        .spacing(6)
        .width(Length::Fill);

    button(card_content)
        .padding(Padding::from([10, 12]))
        .width(Length::Fill)
        .style(selectable_card_button(is_selected))
        .on_press(MatchesMessage::SelectMatch(item.key()))
        .into()
}

fn truncate_chip_label(input: &str, max_chars: usize) -> String {
    let mut chars = input.chars();
    let head: String = chars.by_ref().take(max_chars).collect();
    if chars.next().is_some() {
        format!("{head}…")
    } else {
        head
    }
}
