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

use std::sync::Arc;
use std::time::{Duration, Instant};

use anyhow::Result;
use iced::theme::Mode;
use iced::widget::{column, container, operation, row, rule};
use iced::{Element, Length, Padding, Subscription, Task, Theme};

use crate::runtime::{
    query_status_snapshot, reload_worker_and_query_status, spawn_blocking_task, status_poll_stream,
};
use crate::theme::{build_theme, divider_style, BadgeTone, EspansoColors, ThemePreference};
use crate::views::common::ViewAction;
use crate::views::logs::{self, state::LogsTab, LogsEffect, LogsMessage, LogsState};
use crate::views::matches::{self, state::MatchesState, MatchesMessage};
use crate::views::packages::{self, PackagesEffect, PackagesMessage, PackagesState};
use crate::views::settings::{self, state::SettingsTab, SettingsMessage, SettingsState};
use crate::views::status_bar::{self, StatusBarMessage};
use crate::views::tester::{self, TesterMessage, TesterState};
use crate::views::widgets::{dismissible_banner, sidebar_panel};
use crate::{GuiIpcBridge, GuiLaunchOptions, GuiSection, WorkerStatusSnapshot};

const BANNER_LIFETIME: Duration = Duration::from_secs(6);
const POST_IPC_REFRESH_DELAY: Duration = Duration::from_millis(150);

pub type BannerKind = BadgeTone;

#[derive(Debug, Clone)]
pub struct Banner {
    pub kind: BannerKind,
    pub text: String,
    pub created_at: Instant,
}

pub struct EspansoApp {
    options: GuiLaunchOptions,
    active_section: GuiSection,
    theme_preference: ThemePreference,
    system_mode: Mode,
    status: WorkerStatusSnapshot,
    status_poll_in_flight: bool,
    matches: MatchesState,
    settings: SettingsState,
    packages: PackagesState,
    tester: TesterState,
    logs: LogsState,
    banner: Option<Banner>,
}

#[derive(Debug, Clone)]
pub enum AppMessage {
    Navigate(GuiSection),
    StatusBar(StatusBarMessage),
    Matches(MatchesMessage),
    Settings(SettingsMessage),
    Packages(PackagesMessage),
    Tester(TesterMessage),
    Logs(LogsMessage),
    Keyboard(iced::keyboard::Event),
    SystemThemeDetected(Mode),
    StatusTick,
    StatusLoaded(WorkerStatusSnapshot),
    IpcActionFinished {
        label: String,
        result: Result<(), String>,
        refresh_after: bool,
    },
    DismissBanner,
}

impl EspansoApp {
    pub fn new(options: GuiLaunchOptions) -> Self {
        Self {
            active_section: options.initial_section,
            matches: MatchesState::with_packages_dir(
                options.config_dir.clone(),
                options.packages_dir.clone(),
            ),
            settings: SettingsState::new(options.config_dir.clone()),
            packages: PackagesState::new(options.packages_dir.clone(), options.runtime_dir.clone()),
            tester: TesterState::with_packages_dir(
                options.config_dir.clone(),
                options.packages_dir.clone(),
            ),
            logs: LogsState::new(options.config_dir.clone(), options.runtime_dir.clone()),
            options,
            theme_preference: ThemePreference::System,
            system_mode: Mode::None,
            status: WorkerStatusSnapshot::default(),
            status_poll_in_flight: false,
            banner: None,
        }
    }

    pub(crate) fn boot(options: GuiLaunchOptions) -> (Self, Task<AppMessage>) {
        let mut app = Self::new(options);
        let init_status = app.spawn_status_refresh(None);
        let init_theme = iced::system::theme().map(AppMessage::SystemThemeDetected);
        (app, Task::batch([init_theme, init_status]))
    }

    fn spawn_status_refresh(&mut self, delay: Option<Duration>) -> Task<AppMessage> {
        if delay.is_none() && self.status_poll_in_flight {
            return Task::none();
        }
        self.status_poll_in_flight = true;
        let ipc = Arc::clone(&self.options.ipc);
        spawn_blocking_task(
            move || query_status_snapshot(&ipc, delay),
            |res| AppMessage::StatusLoaded(res.unwrap_or_default()),
        )
    }

    fn spawn_ipc_action<F>(
        &self,
        label: &'static str,
        error_prefix: &'static str,
        refresh_after: bool,
        op: F,
    ) -> Task<AppMessage>
    where
        F: FnOnce(&dyn GuiIpcBridge) -> Result<()> + Send + 'static,
    {
        let ipc = Arc::clone(&self.options.ipc);
        spawn_blocking_task(
            move || op(ipc.as_ref()).map_err(|err| format!("{error_prefix}: {err}")),
            move |res| AppMessage::IpcActionFinished {
                label: label.to_string(),
                result: res.unwrap_or_else(Err),
                refresh_after,
            },
        )
    }

    fn set_banner(&mut self, kind: BannerKind, text: String) {
        self.banner = Some(Banner {
            kind,
            text,
            created_at: Instant::now(),
        });
    }

    fn notify_outcome(
        &mut self,
        outcome: Result<String, String>,
        refresh: bool,
    ) -> Task<AppMessage> {
        match outcome {
            Ok(text) => {
                self.set_banner(BannerKind::Success, text);
                if refresh {
                    self.tester.reload();
                    self.logs.reload_diagnostics();
                    return self.spawn_status_refresh(None);
                }
            }
            Err(text) => self.set_banner(BannerKind::Danger, text),
        }
        Task::none()
    }

    fn handle_view_action(
        &mut self,
        action: ViewAction,
        refresh_after_save: bool,
    ) -> Task<AppMessage> {
        match action {
            ViewAction::None => Task::none(),
            ViewAction::NotifySuccess(text) => self.notify_outcome(Ok(text), refresh_after_save),
            ViewAction::NotifyError(text) => self.notify_outcome(Err(text), false),
        }
    }

    fn reload_all(&mut self) -> Task<AppMessage> {
        if self.matches.has_unsaved_changes() || self.settings.has_unsaved_changes() {
            self.set_banner(
                BannerKind::Warning,
                "You have unsaved edits. Save or discard them before reloading from disk.".into(),
            );
            return Task::none();
        }
        self.matches.reload_from_disk();
        self.matches.refresh_clean_editor_from_disk();
        self.settings.reload_from_disk();
        self.packages.reload_installed();
        self.tester.reload();
        self.logs.reload_all();
        self.spawn_ipc_action(
            "Requested worker configuration reload and refreshed files.",
            "Unable to reload worker",
            true,
            |ipc| ipc.reload_worker(),
        )
    }

    fn handle_packages_effect(&mut self, effect: PackagesEffect) -> Task<AppMessage> {
        match effect {
            PackagesEffect::None => Task::none(),
            PackagesEffect::FetchHubIndex { force_refresh } => {
                let dir = self.packages.runtime_dir.clone();
                spawn_blocking_task(
                    move || packages::execute_fetch_hub_index(&dir, force_refresh),
                    |r| {
                        AppMessage::Packages(PackagesMessage::HubIndexLoaded(r.unwrap_or_else(Err)))
                    },
                )
            }
            PackagesEffect::InstallPackage(req) => {
                let (pdir, rdir, name) = (
                    self.packages.packages_dir.clone(),
                    self.packages.runtime_dir.clone(),
                    req.name.clone(),
                );
                spawn_blocking_task(
                    move || packages::execute_install(&pdir, &rdir, &req),
                    move |r| {
                        AppMessage::Packages(PackagesMessage::InstallFinished {
                            name,
                            result: r.unwrap_or_else(Err),
                        })
                    },
                )
            }
            PackagesEffect::InspectPackageMatches(pkg) => {
                self.active_section = GuiSection::Matches;
                if !self.matches.select_package_filter(&pkg) {
                    self.set_banner(
                        BannerKind::Warning,
                        format!("No match files found for package '{pkg}'."),
                    );
                }
                Task::none()
            }
            PackagesEffect::NotifySuccess(text) => {
                self.matches.reload_from_disk();
                self.matches.refresh_clean_editor_from_disk();
                self.tester.reload();
                self.logs.reload_diagnostics();
                self.set_banner(BannerKind::Success, text);
                self.status_poll_in_flight = true;
                let ipc = Arc::clone(&self.options.ipc);
                spawn_blocking_task(
                    move || reload_worker_and_query_status(&ipc, POST_IPC_REFRESH_DELAY),
                    |res| AppMessage::StatusLoaded(res.unwrap_or_default()),
                )
            }
            PackagesEffect::NotifyError(text) => {
                self.set_banner(BannerKind::Danger, text);
                Task::none()
            }
        }
    }

    fn handle_logs_effect(&mut self, effect: LogsEffect) -> Task<AppMessage> {
        match effect {
            LogsEffect::None => Task::none(),
            LogsEffect::CopyToClipboard(text) => {
                self.set_banner(
                    BannerKind::Success,
                    "Copied diagnostic summary to clipboard".into(),
                );
                iced::clipboard::write(text)
            }
            LogsEffect::OpenRawFile {
                path,
                is_config_file,
            } => {
                if is_config_file {
                    self.active_section = GuiSection::Settings;
                    self.settings.open_raw_yaml_for_profile(path);
                } else {
                    self.active_section = GuiSection::Matches;
                    self.matches.open_raw_yaml_for_file(&path);
                }
                Task::none()
            }
        }
    }

    fn handle_keyboard_event(&mut self, event: iced::keyboard::Event) -> Task<AppMessage> {
        let iced::keyboard::Event::KeyPressed {
            key,
            physical_key,
            modifiers,
            repeat: false,
            ..
        } = event
        else {
            return Task::none();
        };
        if !modifiers.command() || modifiers.alt() || modifiers.shift() {
            return Task::none();
        }
        match key.to_latin(physical_key) {
            Some('k' | 'K') => {
                self.active_section = GuiSection::Matches;
                let id = matches::view::search_input_id();
                Task::batch([operation::focus(id.clone()), operation::select_all(id)])
            }
            Some('n' | 'N') if self.active_section == GuiSection::Matches => {
                let action = matches::update(&mut self.matches, MatchesMessage::NewMatch);
                self.handle_view_action(action, true)
            }
            Some('s' | 'S') => match self.active_section {
                GuiSection::Matches if self.matches.has_unsaved_changes() => {
                    let action = matches::update(&mut self.matches, MatchesMessage::Save);
                    self.handle_view_action(action, true)
                }
                GuiSection::Settings => {
                    let msg = if self.settings.active_tab == SettingsTab::RawYaml
                        && self.settings.raw_yaml.is_dirty
                    {
                        Some(SettingsMessage::SaveRawYaml)
                    } else if self.settings.has_pending_text_drafts() {
                        Some(SettingsMessage::CommitAllTextDrafts)
                    } else {
                        None
                    };
                    msg.map_or_else(Task::none, |m| {
                        let action = settings::update(&mut self.settings, m);
                        self.handle_view_action(action, true)
                    })
                }
                _ => Task::none(),
            },
            Some('r' | 'R') => self.reload_all(),
            _ => Task::none(),
        }
    }

    pub fn update(&mut self, message: AppMessage) -> Task<AppMessage> {
        match message {
            AppMessage::Navigate(section) => {
                self.active_section = section;
                if section == GuiSection::Logs {
                    match self.logs.active_tab {
                        LogsTab::Diagnostics => self.logs.reload_diagnostics(),
                        LogsTab::Logs => self.logs.reload_logs(),
                        LogsTab::Stats => self.logs.reload_stats(),
                    }
                }
                Task::none()
            }
            AppMessage::StatusBar(msg) => self.handle_status_bar(msg),
            AppMessage::Matches(msg) => {
                let action = matches::update(&mut self.matches, msg);
                self.handle_view_action(action, true)
            }
            AppMessage::Settings(msg) => {
                let action = settings::update(&mut self.settings, msg);
                self.handle_view_action(action, true)
            }
            AppMessage::Packages(msg) => {
                let e = packages::update(&mut self.packages, msg);
                self.handle_packages_effect(e)
            }
            AppMessage::Tester(msg) => {
                let action = tester::update(&mut self.tester, msg);
                let action_task = self.handle_view_action(action, false);
                if let Some(req) = self.tester.take_pending_unsafe_request() {
                    let profile_id = req.profile_id;
                    let eval_task = spawn_blocking_task(
                        move || {
                            tester::evaluate_unsafe_snapshot(
                                req.config_dir,
                                req.packages_dir,
                                req.profile_id,
                                req.input,
                            )
                        },
                        move |res| {
                            let eval = res.unwrap_or_else(|err| {
                                tester::TesterEvaluation::error(profile_id, err, true)
                            });
                            AppMessage::Tester(TesterMessage::UnsafeEvalFinished(eval))
                        },
                    );
                    Task::batch([action_task, eval_task])
                } else {
                    action_task
                }
            }
            AppMessage::Logs(msg) => {
                let e = logs::update(&mut self.logs, msg, &self.options.version, &self.status);
                self.handle_logs_effect(e)
            }
            AppMessage::Keyboard(event) => self.handle_keyboard_event(event),
            AppMessage::SystemThemeDetected(mode) => {
                self.system_mode = mode;
                Task::none()
            }
            AppMessage::StatusTick => {
                if self.active_section == GuiSection::Logs && self.logs.active_tab == LogsTab::Logs
                {
                    self.logs.reload_logs();
                }
                if self
                    .banner
                    .as_ref()
                    .is_some_and(|b| b.created_at.elapsed() >= BANNER_LIFETIME)
                {
                    self.banner = None;
                }
                self.spawn_status_refresh(None)
            }
            AppMessage::StatusLoaded(snapshot) => {
                self.status_poll_in_flight = false;
                self.status = snapshot;
                Task::none()
            }
            AppMessage::IpcActionFinished {
                label,
                result,
                refresh_after,
            } => {
                match result {
                    Ok(()) => self.set_banner(BannerKind::Success, label),
                    Err(err) => self.set_banner(BannerKind::Danger, err),
                }
                if refresh_after {
                    self.spawn_status_refresh(Some(POST_IPC_REFRESH_DELAY))
                } else {
                    Task::none()
                }
            }
            AppMessage::DismissBanner => {
                self.banner = None;
                Task::none()
            }
        }
    }

    fn handle_status_bar(&mut self, msg: StatusBarMessage) -> Task<AppMessage> {
        match msg {
            StatusBarMessage::ToggleEnabled => self.spawn_ipc_action(
                "Toggled Espanso expansion state.",
                "Unable to toggle Espanso",
                true,
                |ipc| ipc.toggle_enabled(),
            ),
            StatusBarMessage::ReloadWorker => self.reload_all(),
            StatusBarMessage::OpenConfigFolder => {
                if let Err(err) = opener::open(&self.options.config_dir) {
                    self.set_banner(
                        BannerKind::Danger,
                        format!("Failed to open config folder: {err}"),
                    );
                }
                Task::none()
            }
            StatusBarMessage::CycleTheme => {
                self.theme_preference = self.theme_preference.next();
                Task::none()
            }
            StatusBarMessage::OpenLogs => {
                self.active_section = GuiSection::Logs;
                self.logs.active_tab = LogsTab::Diagnostics;
                self.logs.reload_diagnostics();
                Task::none()
            }
        }
    }

    pub(crate) fn theme(&self) -> Option<Theme> {
        match self.theme_preference {
            ThemePreference::System => None,
            ThemePreference::Light | ThemePreference::Dark => {
                Some(build_theme(self.theme_preference, self.system_mode))
            }
        }
    }

    fn effective_theme(&self) -> Theme {
        build_theme(self.theme_preference, self.system_mode)
    }

    pub(crate) fn style(&self, theme: &Theme) -> iced::theme::Style {
        let is_dark = match self.theme_preference {
            ThemePreference::System if self.system_mode == Mode::None => {
                theme.extended_palette().is_dark
            }
            ThemePreference::System => self.system_mode == Mode::Dark,
            ThemePreference::Light => false,
            ThemePreference::Dark => true,
        };
        let c = EspansoColors::for_mode(is_dark);
        iced::theme::Style {
            background_color: c.canvas_bg,
            text_color: c.text_primary,
        }
    }

    pub(crate) fn subscription(&self) -> Subscription<AppMessage> {
        Subscription::batch([
            iced::system::theme_changes().map(AppMessage::SystemThemeDetected),
            Subscription::run(status_poll_stream),
            iced::keyboard::listen().map(AppMessage::Keyboard),
        ])
    }

    pub fn view(&self) -> Element<'_, AppMessage> {
        let theme = self.effective_theme();
        let c = EspansoColors::from_theme(&theme);
        let top_bar = status_bar::view(&self.status, self.theme_preference, &theme)
            .map(AppMessage::StatusBar);
        let mut workspace = column![top_bar, rule::horizontal(1).style(divider_style)]
            .width(Length::Fill)
            .height(Length::Fill);

        if let Some(banner) = &self.banner {
            workspace = workspace.push(
                container(dismissible_banner(
                    banner.kind,
                    &banner.text,
                    AppMessage::DismissBanner,
                    &c,
                ))
                .padding(Padding::ZERO.top(10.0).right(18.0).left(18.0))
                .width(Length::Fill),
            );
        }

        let content: Element<'_, AppMessage> = match self.active_section {
            GuiSection::Matches => matches::view(&self.matches, &theme).map(AppMessage::Matches),
            GuiSection::Settings => {
                settings::view(&self.settings, &theme).map(AppMessage::Settings)
            }
            GuiSection::Packages => {
                packages::view(&self.packages, &theme).map(AppMessage::Packages)
            }
            GuiSection::Tester => tester::view(&self.tester, &theme).map(AppMessage::Tester),
            GuiSection::Logs => logs::view(&self.logs, &theme).map(AppMessage::Logs),
        };
        workspace = workspace.push(
            container(content)
                .padding(18)
                .width(Length::Fill)
                .height(Length::Fill),
        );

        let sidebar = sidebar_panel(
            self.active_section,
            &self.options.version,
            AppMessage::Navigate,
            AppMessage::StatusTick,
            &c,
        );
        row![sidebar, rule::vertical(1).style(divider_style), workspace]
            .width(Length::Fill)
            .height(Length::Fill)
            .into()
    }
}

#[cfg(test)]
#[path = "app_tests.rs"]
mod tests;
