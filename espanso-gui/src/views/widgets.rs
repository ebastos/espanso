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

use iced::widget::{button, column, container, row, rule, space, text, text_input, Id};
use iced::{Alignment, Element, Length, Padding};

use crate::theme::{
    badge_container, banner_container, card_container, danger_button, divider_style, input_style,
    nav_button, primary_button, secondary_button, sidebar_container, BadgeTone, EspansoColors,
};
use crate::GuiSection;

pub fn pill_badge<'a, M: 'a>(
    label: impl text::IntoFragment<'a>,
    tone: BadgeTone,
    c: &EspansoColors,
) -> Element<'a, M> {
    let (bg, fg, border_color) = tone.colors(c);
    container(text(label).size(12))
        .padding(Padding::from([4, 10]))
        .style(badge_container(bg, fg, border_color))
        .into()
}

pub fn alert_banner<'a, M: 'a>(
    tone: BadgeTone,
    content: impl Into<Element<'a, M>>,
) -> Element<'a, M> {
    container(content)
        .padding(Padding::from([8, 12]))
        .width(Length::Fill)
        .style(banner_container(tone))
        .into()
}

pub fn dismissible_banner<'a, M: Clone + 'a>(
    tone: BadgeTone,
    message: &'a str,
    on_dismiss: M,
    c: &EspansoColors,
) -> Element<'a, M> {
    let fg = tone.colors(c).1;
    alert_banner(
        tone,
        row![
            text(message).size(13).color(fg),
            space::horizontal(),
            button(text("Dismiss").size(11))
                .padding(Padding::from([3, 8]))
                .style(secondary_button)
                .on_press(on_dismiss),
        ]
        .spacing(10)
        .align_y(Alignment::Center)
        .width(Length::Fill),
    )
}

#[allow(clippy::too_many_arguments)]
pub fn unsaved_banner<'a, M: Clone + 'a>(
    message: &'a str,
    save_label: &'a str,
    discard_label: &'a str,
    on_save: M,
    on_discard: M,
    on_stay: M,
    c: &EspansoColors,
) -> Element<'a, M> {
    alert_banner(
        BadgeTone::Warning,
        row![
            text(message).size(12).color(c.warning),
            space::horizontal(),
            button(text(save_label).size(12))
                .padding(Padding::from([5, 10]))
                .style(primary_button)
                .on_press(on_save),
            button(text(discard_label).size(12))
                .padding(Padding::from([5, 10]))
                .style(danger_button)
                .on_press(on_discard),
            button(text("Stay").size(12))
                .padding(Padding::from([5, 10]))
                .style(secondary_button)
                .on_press(on_stay),
        ]
        .spacing(8)
        .align_y(Alignment::Center)
        .width(Length::Fill),
    )
}

pub fn delete_confirm_row<'a, M: Clone + 'a>(
    prompt: &'a str,
    on_confirm: M,
    on_cancel: M,
    c: &EspansoColors,
) -> Element<'a, M> {
    row![
        text(prompt).size(12).color(c.danger),
        button(text("Confirm").size(12))
            .padding(Padding::from([6, 12]))
            .style(danger_button)
            .on_press(on_confirm),
        button(text("Cancel").size(12))
            .padding(Padding::from([6, 12]))
            .style(secondary_button)
            .on_press(on_cancel),
    ]
    .spacing(6)
    .align_y(Alignment::Center)
    .into()
}

pub fn search_bar<'a, M: Clone + 'a>(
    id: Option<Id>,
    value: &'a str,
    placeholder: &'a str,
    on_input: impl Fn(String) -> M + 'a,
    on_clear: M,
) -> Element<'a, M> {
    let mut input = text_input(placeholder, value)
        .on_input(on_input)
        .padding(Padding::from([8, 12]))
        .size(14)
        .style(input_style)
        .width(Length::Fill);
    if let Some(id) = id {
        input = input.id(id);
    }

    let mut bar = row![input].spacing(8).align_y(Alignment::Center);
    if !value.is_empty() {
        bar = bar.push(
            button(text("Clear").size(12))
                .padding(Padding::from([7, 10]))
                .style(secondary_button)
                .on_press(on_clear),
        );
    }
    bar.width(Length::Fill).into()
}

pub fn section_panel<'a, M: 'a>(content: impl Into<Element<'a, M>>) -> Element<'a, M> {
    container(content)
        .padding(16)
        .width(Length::Fill)
        .style(card_container)
        .into()
}

pub fn sidebar_panel<'a, M: Clone + 'a>(
    active_section: GuiSection,
    version: &'a str,
    on_navigate: impl Fn(GuiSection) -> M,
    on_refresh: M,
    c: &EspansoColors,
) -> Element<'a, M> {
    let brand = column![
        text("Espanso").size(20).color(c.text_primary),
        text("Text Expander").size(12).color(c.text_muted),
    ]
    .spacing(2);
    let nav_col = GuiSection::ALL
        .iter()
        .fold(column![].spacing(6), |col, &s| {
            col.push(
                button(text(s.label()).size(14))
                    .padding(Padding::from([9, 12]))
                    .width(Length::Fill)
                    .style(nav_button(active_section == s))
                    .on_press(on_navigate(s)),
            )
        });
    let footer = column![
        rule::horizontal(1).style(divider_style),
        button(text("Refresh Status").size(12))
            .padding(Padding::from([6, 10]))
            .width(Length::Fill)
            .style(secondary_button)
            .on_press(on_refresh),
        text(format!("v{version}")).size(11).color(c.text_muted),
    ]
    .spacing(8);

    container(
        column![brand, nav_col, space::vertical(), footer]
            .spacing(18)
            .width(Length::Fill)
            .height(Length::Fill),
    )
    .padding(16)
    .width(Length::Fixed(200.0))
    .height(Length::Fill)
    .style(sidebar_container)
    .into()
}
