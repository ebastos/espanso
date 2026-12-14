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
    button, column, container, pick_list, row, rule, scrollable, space, text, text_input,
};
use iced::{Alignment, Element, Font, Length, Padding, Theme};

use crate::theme::{
    badge_container, chip_container, divider_style, input_style, picker_style, secondary_button,
    subtle_panel_container, BadgeTone, EspansoColors,
};
use crate::views::widgets::{alert_banner, pill_badge, section_panel};

use super::engine::{TestDiagnostic, TestMatchHit, TesterEvaluation};
use super::state::{TesterMessage, TesterState};

#[must_use]
pub fn sandbox_input_id() -> iced::widget::Id {
    iced::widget::Id::new("tester-sandbox-input")
}

#[must_use]
pub fn view<'a>(state: &'a TesterState, theme: &Theme) -> Element<'a, TesterMessage> {
    let c = EspansoColors::from_theme(theme);

    let header = view_header(state, &c);
    let sandbox = view_sandbox(state, &c);

    let mut body = column![header, sandbox, rule::horizontal(1).style(divider_style)]
        .spacing(12)
        .width(Length::Fill);

    if let Some(eval) = &state.last_eval {
        body = body.push(view_evaluation(state, eval, &c));
    }

    container(scrollable(body).width(Length::Fill).height(Length::Fill))
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
}

fn view_header<'a>(state: &'a TesterState, c: &EspansoColors) -> Element<'a, TesterMessage> {
    let title_block = column![
        text("Live Trigger Tester").size(20).color(c.text_primary),
        text("Test triggers, word boundaries, regex captures, and variables safely against any profile.")
            .size(12)
            .color(c.text_muted),
    ]
    .spacing(3);

    let selected = state.selected_profile().cloned();
    let profile_picker = pick_list(state.profiles.as_slice(), selected, |opt| {
        TesterMessage::SelectProfile(opt.id)
    })
    .placeholder("Default")
    .text_size(13)
    .padding(Padding::from([6, 10]))
    .style(picker_style);

    let reload_btn = button(text("Reload").size(12))
        .padding(Padding::from([7, 12]))
        .style(secondary_button)
        .on_press(TesterMessage::Reload);

    let mut clear_btn = button(text("Clear").size(12))
        .padding(Padding::from([7, 12]))
        .style(secondary_button);
    if !state.input.is_empty() {
        clear_btn = clear_btn.on_press(TesterMessage::ClearInput);
    }

    let controls = row![
        text("Profile:").size(12).color(c.text_secondary),
        profile_picker,
        reload_btn,
        clear_btn,
    ]
    .spacing(8)
    .align_y(Alignment::Center);

    row![title_block, space::horizontal(), controls]
        .spacing(12)
        .align_y(Alignment::Center)
        .width(Length::Fill)
        .into()
}

fn view_sandbox<'a>(state: &'a TesterState, c: &EspansoColors) -> Element<'a, TesterMessage> {
    let input = text_input(
        "Type a trigger here (e.g. :espanso or :date)...",
        &state.input,
    )
    .id(sandbox_input_id())
    .on_input(TesterMessage::InputChanged)
    .font(Font::MONOSPACE)
    .padding(Padding::from([10, 14]))
    .size(15)
    .style(input_style)
    .width(Length::Fill);

    section_panel(
        column![
            row![
                text("Typing Sandbox").size(13).color(c.text_secondary),
                space::horizontal(),
                text(format!("{} chars", state.input.chars().count()))
                    .size(11)
                    .color(c.text_muted),
            ]
            .align_y(Alignment::Center)
            .width(Length::Fill),
            input,
        ]
        .spacing(8)
        .width(Length::Fill),
    )
}

fn view_evaluation<'a>(
    state: &'a TesterState,
    eval: &'a TesterEvaluation,
    c: &EspansoColors,
) -> Element<'a, TesterMessage> {
    if let Some(err) = &eval.load_error {
        return alert_banner(
            BadgeTone::Danger,
            column![
                text("Unable to load configuration")
                    .size(14)
                    .color(c.danger),
                text(err.as_str())
                    .font(Font::MONOSPACE)
                    .size(12)
                    .color(c.text_secondary),
            ]
            .spacing(6),
        );
    }

    let mut content = column![].spacing(12).width(Length::Fill);

    if eval.hits.is_empty() {
        content = content.push(view_diagnostic_card(state, eval, &eval.diagnostic, c));
    } else {
        for hit in &eval.hits {
            content = content.push(view_match_hit_card(
                hit,
                eval.evaluated_with_unsafe_vars,
                state.is_running_unsafe,
                c,
            ));
        }
    }

    if !eval.diagnostic.non_fatal_errors.is_empty() {
        let mut warn_col = column![text("Config / Match File Warnings")
            .size(12)
            .color(c.warning),]
        .spacing(4);
        for err in &eval.diagnostic.non_fatal_errors {
            warn_col = warn_col.push(
                text(err.as_str())
                    .font(Font::MONOSPACE)
                    .size(11)
                    .color(c.text_secondary),
            );
        }
        content = content.push(
            container(warn_col)
                .padding(12)
                .width(Length::Fill)
                .style(subtle_panel_container),
        );
    }

    content.into()
}

fn view_match_hit_card<'a>(
    hit: &'a TestMatchHit,
    evaluated_with_unsafe_vars: bool,
    is_running_unsafe: bool,
    c: &EspansoColors,
) -> Element<'a, TesterMessage> {
    let trigger_pill = container(
        text(hit.trigger_matched.as_str())
            .font(Font::MONOSPACE)
            .size(13),
    )
    .padding(Padding::from([4, 9]))
    .style(badge_container(c.accent_soft, c.accent, c.accent));

    let mode_badge = pill_badge(
        format!("Mode: {}", hit.injection_mode),
        BadgeTone::Neutral,
        c,
    );

    let mut top_row = row![trigger_pill, mode_badge]
        .spacing(8)
        .align_y(Alignment::Center);

    if let Some(label) = &hit.match_label {
        top_row = top_row.push(
            container(text(label.as_str()).size(11))
                .padding(Padding::from([4, 9]))
                .style(chip_container),
        );
    }

    top_row = top_row
        .push(space::horizontal())
        .push(text(hit.source_hint.as_str()).size(12).color(c.text_muted));

    let mut card_col = column![top_row.width(Length::Fill)]
        .spacing(10)
        .width(Length::Fill);

    if hit.has_unsafe_vars {
        let (banner_text, button_label) = if is_running_unsafe {
            (
                "Running shell / script variables in background...",
                "Running...",
            )
        } else if evaluated_with_unsafe_vars {
            (
                "Evaluated once with shell/script execution enabled. Next keystroke returns to safe preview.",
                "Run unsafe vars again",
            )
        } else {
            (
                "Shell / script variables were blocked in live preview for safety.",
                "Run unsafe vars",
            )
        };

        let mut run_btn = button(text(button_label).size(12))
            .padding(Padding::from([6, 12]))
            .style(secondary_button);
        if !is_running_unsafe {
            run_btn = run_btn.on_press(TesterMessage::RunUnsafeVars);
        }

        let security_banner = alert_banner(
            BadgeTone::Warning,
            row![
                text(banner_text).size(12).color(c.warning),
                space::horizontal(),
                run_btn,
            ]
            .spacing(10)
            .align_y(Alignment::Center)
            .width(Length::Fill),
        );

        card_col = card_col.push(security_banner);
    }

    if hit.has_form_vars {
        let form_note = container(
            text("Form controls are previewed with safe [form: <field>] placeholders without opening a dialog.")
                .size(12)
                .color(c.text_secondary),
        )
        .padding(Padding::from([6, 10]))
        .width(Length::Fill)
        .style(chip_container);
        card_col = card_col.push(form_note);
    }

    let output_header = if hit.cursor_offset.is_some() {
        row![
            text("Rendered Output").size(12).color(c.text_secondary),
            space::horizontal(),
            pill_badge("Cursor ($|$) positioned", BadgeTone::Accent, c),
        ]
        .align_y(Alignment::Center)
        .width(Length::Fill)
    } else {
        row![text("Rendered Output").size(12).color(c.text_secondary)].width(Length::Fill)
    };

    let output_body: Element<'a, TesterMessage> = if let Some(img_path) = &hit.image_path {
        column![
            text("Image Expansion").size(12).color(c.text_muted),
            text(img_path.as_str())
                .font(Font::MONOSPACE)
                .size(13)
                .color(c.text_primary),
        ]
        .spacing(4)
        .into()
    } else if hit.cursor_offset.is_some() {
        view_cursor_output(hit, c)
    } else {
        text(hit.rendered_output.as_str())
            .font(Font::MONOSPACE)
            .size(14)
            .color(c.text_primary)
            .into()
    };

    let output_box = container(
        column![output_header, output_body]
            .spacing(8)
            .width(Length::Fill),
    )
    .padding(12)
    .width(Length::Fill)
    .style(subtle_panel_container);

    card_col = card_col.push(output_box);

    if hit.image_path.is_none() && hit.raw_replace != hit.rendered_output {
        let template_row = row![
            text("Template:").size(11).color(c.text_muted),
            text(hit.raw_replace.as_str())
                .font(Font::MONOSPACE)
                .size(11)
                .color(c.text_secondary),
        ]
        .spacing(6)
        .align_y(Alignment::Center);
        card_col = card_col.push(template_row);
    }

    for warning in &hit.render_warnings {
        card_col = card_col.push(text(warning.as_str()).size(12).color(c.danger));
    }

    section_panel(card_col)
}

fn view_cursor_output<'a>(hit: &'a TestMatchHit, c: &EspansoColors) -> Element<'a, TesterMessage> {
    let (before, after_opt) = hit.cursor_parts();
    let after = after_opt.unwrap_or("");

    let (prev_lines, cur_before) = before.rsplit_once('\n').unzip();
    let cur_before = cur_before.unwrap_or(before);

    let (cur_after, next_lines) = after.split_once('\n').unzip();
    let cur_after = cur_after.unwrap_or(after);

    let caret_badge = container(text("|").font(Font::MONOSPACE).size(12))
        .padding(Padding::from([0, 4]))
        .style(badge_container(c.accent_soft, c.accent, c.accent));

    let mut cursor_line = row![].spacing(0).align_y(Alignment::Center);
    if !cur_before.is_empty() {
        cursor_line = cursor_line.push(
            text(cur_before)
                .font(Font::MONOSPACE)
                .size(14)
                .color(c.text_primary),
        );
    }
    cursor_line = cursor_line.push(caret_badge);
    if !cur_after.is_empty() {
        cursor_line = cursor_line.push(
            text(cur_after)
                .font(Font::MONOSPACE)
                .size(14)
                .color(c.text_primary),
        );
    }

    let mut lines_col = column![].spacing(2).width(Length::Fill);
    if let Some(prev) = prev_lines {
        lines_col = lines_col.push(
            text(prev)
                .font(Font::MONOSPACE)
                .size(14)
                .color(c.text_primary),
        );
    }
    lines_col = lines_col.push(cursor_line);
    if let Some(next) = next_lines {
        lines_col = lines_col.push(
            text(next)
                .font(Font::MONOSPACE)
                .size(14)
                .color(c.text_primary),
        );
    }

    lines_col.into()
}

fn view_diagnostic_card<'a>(
    state: &'a TesterState,
    eval: &'a TesterEvaluation,
    diagnostic: &'a TestDiagnostic,
    c: &EspansoColors,
) -> Element<'a, TesterMessage> {
    let match_count_label = if diagnostic.active_match_count == 1 {
        "1 active match".to_string()
    } else {
        format!("{} active matches", diagnostic.active_match_count)
    };

    let header_row = row![
        text(if diagnostic.profile_disabled {
            "Profile Disabled"
        } else if state.input.is_empty() {
            "Ready to Test"
        } else {
            "No Match Fired"
        })
        .size(15)
        .color(c.text_primary),
        space::horizontal(),
        container(text(format!("{} · {}", eval.profile.label, match_count_label)).size(11))
            .padding(Padding::from([3, 8]))
            .style(chip_container),
    ]
    .align_y(Alignment::Center)
    .width(Length::Fill);

    let mut col = column![header_row].spacing(10).width(Length::Fill);

    if diagnostic.profile_disabled {
        for hint in &diagnostic.hints {
            col = col.push(alert_banner(
                BadgeTone::Warning,
                text(hint.as_str()).size(13).color(c.warning),
            ));
        }
    } else if !diagnostic.hints.is_empty() {
        let mut hints_col = column![].spacing(6).width(Length::Fill);
        for hint in &diagnostic.hints {
            hints_col = hints_col.push(text(hint.as_str()).size(13).color(c.text_primary));
        }
        col = col.push(
            container(hints_col)
                .padding(12)
                .width(Length::Fill)
                .style(subtle_panel_container),
        );
    } else if state.input.is_empty() {
        col = col.push(
            text("Start typing in the sandbox above to see live expansions, injection mode, cursor placement, and word-boundary hints.")
                .size(13)
                .color(c.text_muted),
        );
    } else {
        col = col.push(
            text("No trigger or regex matched the end of the current sandbox input.")
                .size(13)
                .color(c.text_muted),
        );
    }

    section_panel(col)
}
