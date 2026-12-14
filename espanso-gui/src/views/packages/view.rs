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

use espanso_package::HubPackageInfo;
use iced::widget::{
    button, checkbox, column, container, row, rule, scrollable, space, text, text_input,
};
use iced::{Alignment, Element, Font, Length, Padding, Theme};

use crate::theme::{
    chip_container, danger_button, divider_style, input_style, pill_button, primary_button,
    secondary_button, BadgeTone, EspansoColors,
};
use crate::views::widgets::{
    alert_banner, delete_confirm_row, pill_badge, search_bar, section_panel,
};

use super::ops::InstalledPackageItem;
use super::state::{PackagesMessage, PackagesState, PackagesTab};

struct PackageCardHeader<'a> {
    title: &'a str,
    name: &'a str,
    version: &'a str,
    author: &'a str,
    source_label: Option<String>,
    is_installed: bool,
    update_badge: Option<String>,
}

type BtnStyle = fn(&Theme, button::Status) -> button::Style;

#[must_use]
pub fn view<'a>(state: &'a PackagesState, theme: &Theme) -> Element<'a, PackagesMessage> {
    let c = EspansoColors::from_theme(theme);
    let mut top = column![view_toolbar(state)].spacing(10).width(Length::Fill);

    if let Some(err) = state.error.as_deref() {
        let banner = row![text(err).size(12).color(c.danger), space::horizontal()]
            .align_y(Alignment::Center)
            .width(Length::Fill);
        top = top.push(alert_banner(BadgeTone::Danger, banner));
    }
    if let Some(pkg) = state.busy_package.as_deref() {
        let msg = format!("Processing package '{pkg}'...");
        top = top.push(alert_banner(
            BadgeTone::Accent,
            row![text(msg).size(12).color(c.accent)].align_y(Alignment::Center),
        ));
    }
    if state.show_git_modal {
        top = top.push(view_git_modal(state, &c));
    }

    let body = match state.active_tab {
        PackagesTab::Installed => view_installed_tab(state, &c),
        PackagesTab::Hub => view_hub_tab(state, &c),
    };
    column![
        top,
        rule::horizontal(1).style(divider_style),
        container(body).width(Length::Fill).height(Length::Fill),
    ]
    .spacing(12)
    .width(Length::Fill)
    .height(Length::Fill)
    .into()
}

fn btn(label: &str, st: BtnStyle, msg: Option<PackagesMessage>) -> Element<'_, PackagesMessage> {
    let b = button(text(label).size(12))
        .padding(Padding::from([6, 11]))
        .style(st);
    match msg {
        Some(m) => b.on_press(m).into(),
        None => b.into(),
    }
}

fn btn_lg(label: &str, st: BtnStyle, msg: Option<PackagesMessage>) -> Element<'_, PackagesMessage> {
    let b = button(text(label).size(13))
        .padding(Padding::from([8, 14]))
        .style(st);
    match msg {
        Some(m) => b.on_press(m).into(),
        None => b.into(),
    }
}

fn view_toolbar(state: &PackagesState) -> Element<'_, PackagesMessage> {
    let inst_lbl = format!("Installed ({})", state.installed.len());
    let hub_lbl = if state.is_loading_hub && !state.hub_loaded {
        "Espanso Hub (...)".to_string()
    } else if state.hub_loaded {
        format!("Espanso Hub ({})", state.hub_packages.len())
    } else {
        "Espanso Hub".to_string()
    };

    let tab = |label: String, tab_kind: PackagesTab| {
        button(text(label).size(13))
            .padding(Padding::from([7, 12]))
            .style(pill_button(state.active_tab == tab_kind))
            .on_press(PackagesMessage::SelectTab(tab_kind))
    };

    let refresh_lbl = if state.is_loading_hub {
        "Refreshing..."
    } else {
        "Refresh Hub"
    };
    let can_refresh = !state.is_loading_hub && state.busy_package.is_none();
    let refresh_msg = can_refresh.then_some(PackagesMessage::RefreshHub);
    let git_msg = Some(PackagesMessage::ToggleGitModal(!state.show_git_modal));

    row![
        row![
            tab(inst_lbl, PackagesTab::Installed),
            tab(hub_lbl, PackagesTab::Hub)
        ]
        .spacing(6)
        .align_y(Alignment::Center),
        search_bar(
            None,
            &state.search_query,
            "Search packages by name, title, author, or description...",
            PackagesMessage::SearchChanged,
            PackagesMessage::SearchChanged(String::new()),
        ),
        btn_lg(refresh_lbl, secondary_button, refresh_msg),
        btn_lg("+ Install from Git", primary_button, git_msg),
    ]
    .spacing(10)
    .align_y(Alignment::Center)
    .width(Length::Fill)
    .into()
}

fn view_git_modal<'a>(state: &'a PackagesState, c: &EspansoColors) -> Element<'a, PackagesMessage> {
    let can_submit = state.busy_package.is_none() && !state.is_loading_hub;
    let field = |lbl: &'a str, ph: &'a str, val: &'a str, on_in: fn(String) -> PackagesMessage| {
        let mut inp = text_input(ph, val)
            .on_input(on_in)
            .font(Font::MONOSPACE)
            .padding(Padding::from([7, 10]))
            .size(13)
            .style(input_style)
            .width(Length::Fill);
        if can_submit {
            inp = inp.on_submit(PackagesMessage::SubmitGitInstall);
        }
        column![text(lbl).size(12).color(c.text_secondary), inp].spacing(4)
    };

    let close_msg = Some(PackagesMessage::ToggleGitModal(false));
    let header = row![
        column![
            text("Install Package from Git Repository")
                .size(15)
                .color(c.text_primary),
            text("Only install external packages from repositories you trust.")
                .size(12)
                .color(c.text_muted),
        ]
        .spacing(2),
        space::horizontal(),
        btn("Close", secondary_button, close_msg.clone()),
    ]
    .align_y(Alignment::Center)
    .width(Length::Fill);

    let name_col = field(
        "Package Name",
        "Package name (e.g. my-snippets)",
        &state.git_name,
        PackagesMessage::GitNameChanged,
    );
    let url_col = field(
        "Git Repository URL",
        "Repository URL (e.g. https://github.com/user/espanso-package)",
        &state.git_url,
        PackagesMessage::GitUrlChanged,
    );
    let branch_col = field(
        "Branch (optional)",
        "Branch (optional, defaults to repo default)",
        &state.git_branch,
        PackagesMessage::GitBranchChanged,
    );

    let submit_msg = can_submit.then_some(PackagesMessage::SubmitGitInstall);
    let fields = column![
        row![
            name_col.width(Length::FillPortion(1)),
            url_col.width(Length::FillPortion(2))
        ]
        .spacing(10),
        row![branch_col.width(Length::Fixed(280.0)), space::horizontal()].align_y(Alignment::End),
        checkbox(state.use_native_git)
            .label("Use native git CLI (recommended for private repositories)")
            .text_size(12)
            .on_toggle(PackagesMessage::ToggleNativeGit),
        row![
            space::horizontal(),
            btn("Cancel", secondary_button, close_msg),
            btn_lg("Install Package", primary_button, submit_msg),
        ]
        .spacing(8)
        .align_y(Alignment::Center)
        .width(Length::Fill),
    ]
    .spacing(10);

    section_panel(column![header, rule::horizontal(1).style(divider_style), fields].spacing(10))
}

fn view_scrollable_cards<'a, T>(
    items: Vec<&'a T>,
    visible_limit: usize,
    render: impl Fn(&'a T) -> Element<'a, PackagesMessage>,
) -> Element<'a, PackagesMessage> {
    let total = items.len();
    let shown = visible_limit.min(total);
    let pad = Padding {
        top: 0.0,
        right: 8.0,
        bottom: 12.0,
        left: 0.0,
    };
    let mut cards = items
        .into_iter()
        .take(shown)
        .fold(column![].spacing(10).padding(pad), |col, item| {
            col.push(render(item))
        });
    if shown < total {
        cards = cards.push(
            button(text(format!("Showing {shown} of {total} — Load more")).size(12))
                .padding(Padding::from([8, 12]))
                .width(Length::Fill)
                .style(secondary_button)
                .on_press(PackagesMessage::LoadMore),
        );
    }
    scrollable(cards)
        .on_scroll(PackagesMessage::ListScrolled)
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
}

fn view_empty_state<'a>(
    title: &'a str,
    subtitle: String,
    action: Option<Element<'a, PackagesMessage>>,
    max_width: f32,
    c: &EspansoColors,
) -> Element<'a, PackagesMessage> {
    let mut col = column![
        text(title).size(16).color(c.text_primary),
        text(subtitle).size(13).color(c.text_secondary),
    ]
    .spacing(10)
    .align_x(Alignment::Start);
    if let Some(el) = action {
        col = col.push(el);
    }
    container(container(section_panel(col)).max_width(max_width))
        .width(Length::Fill)
        .height(Length::Fill)
        .center_x(Length::Fill)
        .center_y(Length::Fill)
        .into()
}

fn view_installed_tab<'a>(
    state: &'a PackagesState,
    c: &EspansoColors,
) -> Element<'a, PackagesMessage> {
    if state.installed.is_empty() {
        let hub_msg = Some(PackagesMessage::SelectTab(PackagesTab::Hub));
        let git_msg = Some(PackagesMessage::ToggleGitModal(true));
        let actions = row![
            btn_lg("Browse Espanso Hub", primary_button, hub_msg),
            btn_lg("+ Install from Git", secondary_button, git_msg),
        ]
        .spacing(8);
        return view_empty_state(
            "No packages installed",
            "Browse Espanso Hub to discover community snippet packs, or install one from a Git repository.".into(),
            Some(actions.into()),
            540.0,
            c,
        );
    }
    let filtered = state.filtered_installed();
    if filtered.is_empty() {
        return view_empty_search(&state.search_query, c);
    }
    view_scrollable_cards(filtered, state.visible_limit, |pkg| {
        view_installed_card(state, pkg, c)
    })
}

fn view_package_card_header<'a>(
    header: PackageCardHeader<'a>,
    c: &EspansoColors,
) -> Element<'a, PackagesMessage> {
    let chip = |val: String, sz: u32| {
        container(text(val).font(Font::MONOSPACE).size(sz))
            .padding(Padding::from([2, 7]))
            .style(chip_container)
    };
    let mut left_header = row![
        text(header.title).size(16).color(c.text_primary),
        chip(header.name.to_string(), 12),
        chip(format_version_pill(header.version), 11),
    ]
    .spacing(8)
    .align_y(Alignment::Center);

    if let Some(source_label) = header.source_label {
        left_header = left_header.push(pill_badge(source_label, BadgeTone::Neutral, c));
    }
    if !header.author.trim().is_empty() {
        left_header = left_header.push(
            text(format!("by {}", header.author))
                .size(12)
                .color(c.text_muted),
        );
    }

    let mut badges = row![].spacing(6).align_y(Alignment::Center);
    if header.is_installed {
        badges = badges.push(pill_badge("Installed", BadgeTone::Success, c));
    }
    if let Some(update_label) = header.update_badge {
        badges = badges.push(pill_badge(update_label, BadgeTone::Warning, c));
    }

    row![left_header, space::horizontal(), badges]
        .spacing(10)
        .align_y(Alignment::Center)
        .width(Length::Fill)
        .into()
}

fn view_package_card_shell<'a>(
    header: PackageCardHeader<'a>,
    description: &'a str,
    detail: Option<String>,
    actions: Element<'a, PackagesMessage>,
    c: &EspansoColors,
) -> Element<'a, PackagesMessage> {
    let mut card_col = column![view_package_card_header(header, c)]
        .spacing(8)
        .width(Length::Fill);

    if !description.trim().is_empty() {
        card_col = card_col.push(text(description).size(13).color(c.text_secondary));
    }
    if let Some(detail_line) = detail {
        card_col = card_col.push(
            text(detail_line)
                .font(Font::MONOSPACE)
                .size(11)
                .color(c.text_muted),
        );
    }
    section_panel(card_col.push(actions))
}

fn view_installed_actions<'a>(
    state: &'a PackagesState,
    pkg_name: &'a str,
    prefix: Option<String>,
    update_btn_spec: Option<(&'a str, BtnStyle)>,
    c: &EspansoColors,
) -> Element<'a, PackagesMessage> {
    let uninstall_busy = state.busy_package.is_some();
    let install_busy = state.busy_package.is_some() || state.is_loading_hub;
    let mut actions = row![]
        .spacing(8)
        .align_y(Alignment::Center)
        .width(Length::Fill);

    if let Some(note) = prefix {
        actions = actions.push(text(note).size(11).color(c.text_muted));
    }
    let inspect_msg = Some(PackagesMessage::InspectMatches(pkg_name.to_string()));
    actions = actions.push(space::horizontal()).push(btn(
        "Inspect Matches",
        secondary_button,
        inspect_msg,
    ));

    if let Some((label, style)) = update_btn_spec {
        let upd_msg = (!install_busy).then(|| PackagesMessage::UpdatePackage(pkg_name.to_string()));
        actions = actions.push(btn(label, style, upd_msg));
    }

    let confirming = state.confirm_uninstall.as_deref() == Some(pkg_name);
    let ctrl = view_uninstall_controls(pkg_name, confirming, uninstall_busy, c);
    actions.push(ctrl).into()
}

fn view_installed_card<'a>(
    state: &'a PackagesState,
    pkg: &'a InstalledPackageItem,
    c: &EspansoColors,
) -> Element<'a, PackagesMessage> {
    let is_busy = state.busy_package.as_deref() == Some(pkg.name.as_str());
    let update_ver = state.available_hub_update(&pkg.name);
    let update_spec: (&str, BtnStyle) = if is_busy {
        ("Updating...", secondary_button)
    } else if update_ver.is_some() {
        ("Update", primary_button)
    } else {
        ("Check & Update", secondary_button)
    };

    let actions = view_installed_actions(state, &pkg.name, None, Some(update_spec), c);
    view_package_card_shell(
        PackageCardHeader {
            title: &pkg.title,
            name: &pkg.name,
            version: &pkg.version,
            author: &pkg.author,
            source_label: Some(pkg.source.display_label()),
            is_installed: true,
            update_badge: update_ver.map(|v| format!("Update available (v{v})")),
        },
        &pkg.description,
        pkg.source.detail_text(),
        actions,
        c,
    )
}

fn view_hub_tab<'a>(state: &'a PackagesState, c: &EspansoColors) -> Element<'a, PackagesMessage> {
    if state.is_loading_hub && !state.hub_loaded {
        return view_empty_state(
            "Loading Espanso Hub...",
            "Fetching the latest community package index.".into(),
            None,
            440.0,
            c,
        );
    }

    if !state.hub_loaded {
        let can_retry = !state.is_loading_hub && state.busy_package.is_none();
        let retry_msg = can_retry.then_some(PackagesMessage::RefreshHub);
        let retry = btn_lg("Retry", primary_button, retry_msg);
        return view_empty_state(
            "Espanso Hub index unavailable",
            "Unable to load the remote package index yet. Try refreshing.".into(),
            Some(retry),
            480.0,
            c,
        );
    }

    let filtered = state.filtered_hub();
    if filtered.is_empty() {
        return view_empty_search(&state.search_query, c);
    }
    view_scrollable_cards(filtered, state.visible_limit, |pkg| {
        view_hub_card(state, pkg, c)
    })
}

fn view_hub_card<'a>(
    state: &'a PackagesState,
    pkg: &'a HubPackageInfo,
    c: &EspansoColors,
) -> Element<'a, PackagesMessage> {
    let install_busy = state.busy_package.is_some() || state.is_loading_hub;
    let is_busy = state.busy_package.as_deref() == Some(pkg.name.as_str());
    let installed_item = state.find_installed(&pkg.name);
    let update_available = state.available_hub_update(&pkg.name).is_some();

    let actions = if let Some(inst) = installed_item {
        let note = format!("Installed version: {}", format_version_pill(&inst.version));
        let upd_spec = update_available.then(|| {
            let lbl = if is_busy { "Updating..." } else { "Update" };
            (lbl, primary_button as BtnStyle)
        });
        view_installed_actions(state, &pkg.name, Some(note), upd_spec, c)
    } else {
        let label = if is_busy { "Installing..." } else { "Install" };
        let msg = (!install_busy).then(|| PackagesMessage::InstallHubPackage {
            name: pkg.name.clone(),
            version: Some(pkg.version.clone()),
        });
        row![space::horizontal(), btn(label, primary_button, msg)]
            .spacing(8)
            .align_y(Alignment::Center)
            .width(Length::Fill)
            .into()
    };

    view_package_card_shell(
        PackageCardHeader {
            title: &pkg.title,
            name: &pkg.name,
            version: &pkg.version,
            author: &pkg.author,
            source_label: None,
            is_installed: installed_item.is_some(),
            update_badge: update_available.then(|| "Update available".to_string()),
        },
        &pkg.description,
        None,
        actions,
        c,
    )
}

fn view_uninstall_controls<'a>(
    package_name: &str,
    confirming: bool,
    disabled: bool,
    c: &EspansoColors,
) -> Element<'a, PackagesMessage> {
    if !confirming {
        let msg = (!disabled).then(|| PackagesMessage::RequestUninstall(package_name.to_owned()));
        return btn("Uninstall", danger_button, msg);
    }
    if disabled {
        let cancel_msg = Some(PackagesMessage::CancelUninstall);
        return row![
            text("Remove?").size(12).color(c.danger),
            btn("Confirm", danger_button, None),
            btn("Cancel", secondary_button, cancel_msg),
        ]
        .spacing(6)
        .align_y(Alignment::Center)
        .into();
    }
    delete_confirm_row(
        "Remove?",
        PackagesMessage::ConfirmUninstall(package_name.to_owned()),
        PackagesMessage::CancelUninstall,
        c,
    )
}

fn view_empty_search<'a>(query: &str, c: &EspansoColors) -> Element<'a, PackagesMessage> {
    let clear_msg = Some(PackagesMessage::SearchChanged(String::new()));
    let clear = btn("Clear Search", secondary_button, clear_msg);
    let msg = format!("No packages matched \"{}\".", query.trim());
    view_empty_state("No matching packages", msg, Some(clear), 440.0, c)
}

fn format_version_pill(version: &str) -> String {
    let trimmed = version.trim();
    if trimmed.is_empty() {
        "unknown".to_string()
    } else if trimmed.eq_ignore_ascii_case("legacy") || trimmed.starts_with(['v', 'V']) {
        trimmed.to_string()
    } else {
        format!("v{trimmed}")
    }
}
