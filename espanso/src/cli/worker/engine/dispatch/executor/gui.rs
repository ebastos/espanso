/*
 * This file is part of espanso.
 *
 * Copyright (C) 2019-2021 Federico Terzi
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

use anyhow::Result;
use espanso_engine::dispatch::GuiLauncher;
use thiserror::Error;

use crate::cli::PathsOverrides;

/// Launches the standalone Espanso GUI process with optional section and path overrides.
pub struct GuiLauncherAdapter {
    paths_overrides: PathsOverrides,
}

impl GuiLauncherAdapter {
    pub fn new(paths_overrides: PathsOverrides) -> Self {
        Self { paths_overrides }
    }
}

impl GuiLauncher for GuiLauncherAdapter {
    fn open(&self, section: Option<&str>) -> Result<()> {
        if !crate::gui::is_gui_feature_enabled() {
            return Err(GuiLauncherError::MissingGuiSupport.into());
        }

        crate::gui::spawn_gui_process(section, &self.paths_overrides, true)
    }
}

#[derive(Error, Debug)]
pub enum GuiLauncherError {
    #[error("attempt to open GUI, but this version of espanso is not compiled with GUI support")]
    MissingGuiSupport,
}

#[cfg(all(test, not(any(feature = "gui", feature = "gui-wayland"))))]
mod tests {
    use super::*;

    #[test]
    fn open_returns_missing_gui_support_when_disabled() {
        let adapter = GuiLauncherAdapter::new(PathsOverrides::default());
        let err = adapter.open(Some("settings")).unwrap_err();
        assert!(matches!(
            err.downcast_ref::<GuiLauncherError>(),
            Some(GuiLauncherError::MissingGuiSupport)
        ));
    }
}
