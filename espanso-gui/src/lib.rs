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

mod app;
mod runtime;
mod theme;
mod views;

use std::path::PathBuf;
use std::sync::Arc;

use anyhow::{Context, Result};
use iced::{window, Size};
use log::warn;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum GuiSection {
    #[default]
    Matches,
    Settings,
    Packages,
    Tester,
    Logs,
}

impl GuiSection {
    pub const ALL: [Self; 5] = [
        Self::Matches,
        Self::Settings,
        Self::Packages,
        Self::Tester,
        Self::Logs,
    ];

    #[must_use]
    pub fn parse(raw: &str) -> Option<Self> {
        match raw.trim().to_lowercase().as_str() {
            "matches" => Some(Self::Matches),
            "settings" => Some(Self::Settings),
            "packages" => Some(Self::Packages),
            "tester" => Some(Self::Tester),
            "logs" => Some(Self::Logs),
            _ => None,
        }
    }

    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Matches => "Matches",
            Self::Settings => "Settings",
            Self::Packages => "Packages",
            Self::Tester => "Tester",
            Self::Logs => "Logs",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DaemonState {
    Running,
    Disabled,
    SecureInput(Option<String>),
    Stopped,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorkerStatusSnapshot {
    pub daemon_state: DaemonState,
    pub loaded_match_count: usize,
    pub non_fatal_error_count: usize,
    pub is_daemon_running: bool,
}

impl Default for WorkerStatusSnapshot {
    fn default() -> Self {
        Self {
            daemon_state: DaemonState::Stopped,
            loaded_match_count: 0,
            non_fatal_error_count: 0,
            is_daemon_running: false,
        }
    }
}

pub trait GuiIpcBridge: Send + Sync {
    fn query_status(&self) -> Result<WorkerStatusSnapshot>;
    fn toggle_enabled(&self) -> Result<()>;
    fn reload_worker(&self) -> Result<()>;
    fn is_daemon_running(&self) -> bool;
}

#[derive(Clone)]
pub struct GuiLaunchOptions {
    pub config_dir: PathBuf,
    pub packages_dir: PathBuf,
    pub runtime_dir: PathBuf,
    pub initial_section: GuiSection,
    pub version: String,
    pub icon_path: Option<PathBuf>,
    pub ipc: Arc<dyn GuiIpcBridge>,
}

pub fn run(options: GuiLaunchOptions) -> Result<()> {
    let icon = options.icon_path.as_deref().and_then(|path| {
        window::icon::from_file(path)
            .map_err(|err| warn!("unable to load window icon {}: {err}", path.display()))
            .ok()
    });
    let window_settings = window::Settings {
        size: Size::new(1160.0, 760.0),
        min_size: Some(Size::new(860.0, 560.0)),
        icon,
        ..window::Settings::default()
    };
    iced::application(
        move || app::EspansoApp::boot(options.clone()),
        app::EspansoApp::update,
        app::EspansoApp::view,
    )
    .title("Espanso")
    .theme(app::EspansoApp::theme)
    .style(app::EspansoApp::style)
    .subscription(app::EspansoApp::subscription)
    .window(window_settings)
    .centered()
    .run()
    .context("failed to run iced GUI application")
}
