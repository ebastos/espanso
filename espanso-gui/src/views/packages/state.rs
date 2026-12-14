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

use std::path::PathBuf;

use espanso_package::HubPackageInfo;
use iced::widget::scrollable;

use super::ops::{
    build_update_request, delete_installed_package, load_installed_packages, validate_git_inputs,
    InstallRequest, InstalledPackageItem,
};

pub const PACKAGE_PAGE_SIZE: usize = 60;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PackagesTab {
    #[default]
    Installed,
    Hub,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PackagesEffect {
    None,
    FetchHubIndex { force_refresh: bool },
    InstallPackage(InstallRequest),
    InspectPackageMatches(String),
    NotifySuccess(String),
    NotifyError(String),
}

#[derive(Debug, Clone)]
pub enum PackagesMessage {
    SelectTab(PackagesTab),
    SearchChanged(String),
    LoadMore,
    ListScrolled(scrollable::Viewport),
    RefreshHub,
    HubIndexLoaded(Result<Vec<HubPackageInfo>, String>),
    InstallHubPackage {
        name: String,
        version: Option<String>,
    },
    UpdatePackage(String),
    RequestUninstall(String),
    CancelUninstall,
    ConfirmUninstall(String),
    InspectMatches(String),
    ToggleGitModal(bool),
    GitNameChanged(String),
    GitUrlChanged(String),
    GitBranchChanged(String),
    ToggleNativeGit(bool),
    SubmitGitInstall,
    InstallFinished {
        #[allow(dead_code)] // Populated by app.rs when constructing the message
        name: String,
        result: Result<String, String>,
    },
}

pub struct PackagesState {
    pub packages_dir: PathBuf,
    pub runtime_dir: PathBuf,
    pub active_tab: PackagesTab,
    pub search_query: String,
    pub visible_limit: usize,
    pub installed: Vec<InstalledPackageItem>,
    pub hub_packages: Vec<HubPackageInfo>,
    pub hub_loaded: bool,
    pub is_loading_hub: bool,
    pub busy_package: Option<String>,
    pub pending_git_install: bool,
    pub confirm_uninstall: Option<String>,
    pub show_git_modal: bool,
    pub git_name: String,
    pub git_url: String,
    pub git_branch: String,
    pub use_native_git: bool,
    pub error: Option<String>,
}

impl PackagesState {
    /// Creates a new `PackagesState` and loads installed packages synchronously from local disk.
    /// Does not perform any network I/O on startup.
    #[must_use]
    pub fn new(packages_dir: PathBuf, runtime_dir: PathBuf) -> Self {
        let mut state = Self {
            packages_dir,
            runtime_dir,
            active_tab: PackagesTab::Installed,
            search_query: String::new(),
            visible_limit: PACKAGE_PAGE_SIZE,
            installed: Vec::new(),
            hub_packages: Vec::new(),
            hub_loaded: false,
            is_loading_hub: false,
            busy_package: None,
            pending_git_install: false,
            confirm_uninstall: None,
            show_git_modal: false,
            git_name: String::new(),
            git_url: String::new(),
            git_branch: String::new(),
            use_native_git: false,
            error: None,
        };
        state.reload_installed();
        state
    }

    pub fn reload_installed(&mut self) {
        match load_installed_packages(&self.packages_dir) {
            Ok(items) => {
                self.installed = items;
                self.error = None;
            }
            Err(err) => {
                self.error = Some(err);
            }
        }
    }

    #[must_use]
    pub fn filtered_installed(&self) -> Vec<&InstalledPackageItem> {
        let query_lower = self.search_query.trim().to_lowercase();
        self.installed
            .iter()
            .filter(|item| item.matches_query(&query_lower))
            .collect()
    }

    #[must_use]
    pub fn filtered_hub(&self) -> Vec<&HubPackageInfo> {
        let query_lower = self.search_query.trim().to_lowercase();
        if query_lower.is_empty() {
            return self.hub_packages.iter().collect();
        }
        self.hub_packages
            .iter()
            .filter(|pkg| hub_package_matches_query(pkg, &query_lower))
            .collect()
    }

    #[must_use]
    pub fn active_filtered_count(&self) -> usize {
        let query_lower = self.search_query.trim().to_lowercase();
        match self.active_tab {
            PackagesTab::Installed => self
                .installed
                .iter()
                .filter(|item| item.matches_query(&query_lower))
                .count(),
            PackagesTab::Hub if query_lower.is_empty() => self.hub_packages.len(),
            PackagesTab::Hub => self
                .hub_packages
                .iter()
                .filter(|pkg| hub_package_matches_query(pkg, &query_lower))
                .count(),
        }
    }

    #[must_use]
    pub fn find_installed(&self, name: &str) -> Option<&InstalledPackageItem> {
        self.installed.iter().find(|item| item.name == name)
    }

    #[must_use]
    pub fn find_hub(&self, name: &str) -> Option<&HubPackageInfo> {
        self.hub_packages.iter().find(|pkg| pkg.name == name)
    }

    #[must_use]
    pub fn available_hub_update(&self, name: &str) -> Option<&str> {
        let installed = self.find_installed(name)?;
        if installed.is_git_source() {
            return None;
        }
        let hub = self.find_hub(name)?;
        if espanso_package::is_newer_version(&hub.version, &installed.version) {
            Some(hub.version.as_str())
        } else {
            None
        }
    }
}

pub fn update(state: &mut PackagesState, message: PackagesMessage) -> PackagesEffect {
    match message {
        PackagesMessage::SelectTab(tab) => {
            state.active_tab = tab;
            state.visible_limit = PACKAGE_PAGE_SIZE;
            state.confirm_uninstall = None;
            if tab == PackagesTab::Hub
                && !state.hub_loaded
                && !state.is_loading_hub
                && state.busy_package.is_none()
            {
                state.is_loading_hub = true;
                state.error = None;
                PackagesEffect::FetchHubIndex {
                    force_refresh: false,
                }
            } else {
                PackagesEffect::None
            }
        }
        PackagesMessage::SearchChanged(query) => {
            state.search_query = query;
            state.visible_limit = PACKAGE_PAGE_SIZE;
            PackagesEffect::None
        }
        PackagesMessage::LoadMore => {
            state.visible_limit = state.visible_limit.saturating_add(PACKAGE_PAGE_SIZE);
            PackagesEffect::None
        }
        PackagesMessage::ListScrolled(viewport) => {
            if viewport.relative_offset().y >= 0.88
                && state.visible_limit < state.active_filtered_count()
            {
                state.visible_limit = state.visible_limit.saturating_add(PACKAGE_PAGE_SIZE);
            }
            PackagesEffect::None
        }
        PackagesMessage::RefreshHub => {
            if state.is_loading_hub || state.busy_package.is_some() {
                return PackagesEffect::None;
            }
            state.is_loading_hub = true;
            state.error = None;
            PackagesEffect::FetchHubIndex {
                force_refresh: true,
            }
        }
        PackagesMessage::HubIndexLoaded(result) => {
            state.is_loading_hub = false;
            match result {
                Ok(packages) => {
                    state.hub_packages = packages;
                    state.hub_loaded = true;
                    state.error = None;
                }
                Err(err) => {
                    state.error = Some(err);
                }
            }
            PackagesEffect::None
        }
        PackagesMessage::InstallHubPackage { name, version } => {
            if state.busy_package.is_some() || state.is_loading_hub {
                return PackagesEffect::None;
            }
            if let Err(err) = espanso_package::validate_package_name(&name) {
                state.error = Some(err);
                return PackagesEffect::None;
            }
            state.busy_package = Some(name.clone());
            state.pending_git_install = false;
            state.confirm_uninstall = None;
            state.error = None;
            PackagesEffect::InstallPackage(InstallRequest {
                name,
                version,
                existing_version: None,
                git_repo_url: None,
                git_branch: None,
                use_native_git: false,
                force: false,
                refresh_index: false,
                from_git_modal: false,
            })
        }
        PackagesMessage::UpdatePackage(name) => {
            if state.busy_package.is_some() || state.is_loading_hub {
                return PackagesEffect::None;
            }
            let request = match build_update_request(&state.packages_dir, name) {
                Ok(req) => req,
                Err(err) => {
                    state.error = Some(err);
                    return PackagesEffect::None;
                }
            };
            state.busy_package = Some(request.name.clone());
            state.pending_git_install = false;
            state.confirm_uninstall = None;
            state.error = None;
            PackagesEffect::InstallPackage(request)
        }
        PackagesMessage::RequestUninstall(name) => {
            if state.busy_package.is_some() {
                return PackagesEffect::None;
            }
            state.confirm_uninstall = Some(name);
            PackagesEffect::None
        }
        PackagesMessage::CancelUninstall => {
            state.confirm_uninstall = None;
            PackagesEffect::None
        }
        PackagesMessage::ConfirmUninstall(name) => {
            state.confirm_uninstall = None;
            if state.busy_package.is_some() {
                return PackagesEffect::None;
            }
            if let Err(err) = espanso_package::validate_package_name(&name) {
                state.error = Some(err.clone());
                return PackagesEffect::NotifyError(err);
            }
            match delete_installed_package(&state.packages_dir, &name) {
                Ok(()) => {
                    state.reload_installed();
                    PackagesEffect::NotifySuccess(format!("Uninstalled package '{name}'."))
                }
                Err(err) => {
                    state.error = Some(err.clone());
                    PackagesEffect::NotifyError(err)
                }
            }
        }
        PackagesMessage::InspectMatches(name) => PackagesEffect::InspectPackageMatches(name),
        PackagesMessage::ToggleGitModal(show) => {
            state.show_git_modal = show;
            if !show {
                state.error = None;
            }
            PackagesEffect::None
        }
        PackagesMessage::GitNameChanged(name) => {
            state.git_name = name;
            PackagesEffect::None
        }
        PackagesMessage::GitUrlChanged(url) => {
            state.git_url = url;
            PackagesEffect::None
        }
        PackagesMessage::GitBranchChanged(branch) => {
            state.git_branch = branch;
            PackagesEffect::None
        }
        PackagesMessage::ToggleNativeGit(use_native_git) => {
            state.use_native_git = use_native_git;
            PackagesEffect::None
        }
        PackagesMessage::SubmitGitInstall => {
            if state.busy_package.is_some() || state.is_loading_hub {
                return PackagesEffect::None;
            }
            let (name, url, branch) =
                match validate_git_inputs(&state.git_name, &state.git_url, &state.git_branch) {
                    Ok(validated) => validated,
                    Err(err) => {
                        state.error = Some(err);
                        return PackagesEffect::None;
                    }
                };
            state.busy_package = Some(name.clone());
            state.pending_git_install = true;
            state.confirm_uninstall = None;
            state.show_git_modal = false;
            state.error = None;
            PackagesEffect::InstallPackage(InstallRequest {
                name,
                version: None,
                existing_version: None,
                git_repo_url: Some(url),
                git_branch: branch,
                use_native_git: state.use_native_git,
                force: false,
                refresh_index: false,
                from_git_modal: true,
            })
        }
        PackagesMessage::InstallFinished { name: _, result } => {
            let was_git_modal = state.pending_git_install;
            state.busy_package = None;
            state.pending_git_install = false;
            match result {
                Ok(msg) => {
                    state.error = None;
                    if was_git_modal {
                        state.git_name.clear();
                        state.git_url.clear();
                        state.git_branch.clear();
                        state.use_native_git = false;
                    }
                    state.reload_installed();
                    PackagesEffect::NotifySuccess(msg)
                }
                Err(err) => {
                    state.error = Some(err.clone());
                    PackagesEffect::NotifyError(err)
                }
            }
        }
    }
}

fn hub_package_matches_query(pkg: &HubPackageInfo, query_lower: &str) -> bool {
    pkg.name.to_lowercase().contains(query_lower)
        || pkg.title.to_lowercase().contains(query_lower)
        || pkg.author.to_lowercase().contains(query_lower)
        || pkg.description.to_lowercase().contains(query_lower)
}
