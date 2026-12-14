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

use std::{collections::HashMap, path::Path, process::Command};

use anyhow::Result;

use crate::cli::{util::CommandExt, PathsOverrides};

pub mod modulo;

/// Returns whether standalone GUI support is compiled into this binary.
pub const fn is_gui_feature_enabled() -> bool {
    cfg!(any(feature = "gui", feature = "gui-wayland"))
}

/// Builds the command to invoke `espanso gui` with optional section and path overrides.
pub fn build_gui_command(
    exec_path: &Path,
    section: Option<&str>,
    paths_overrides: &PathsOverrides,
) -> Command {
    let mut command = Command::new(exec_path);
    command.arg("gui");
    if let Some(section) = section {
        command.arg(section);
    }
    command.with_paths_overrides(paths_overrides);
    crate::util::set_command_flags(&mut command);
    command
}

/// Spawns `espanso gui` in a subprocess, optionally reaping it on a background thread.
pub fn spawn_gui_process(
    section: Option<&str>,
    paths_overrides: &PathsOverrides,
    reap_child: bool,
) -> Result<()> {
    let exec_path = std::env::current_exe()?;
    let mut command = build_gui_command(&exec_path, section, paths_overrides);
    let mut child = command.spawn()?;
    if reap_child {
        if let Err(err) = std::thread::Builder::new()
            .name("gui-reaper".to_string())
            .spawn(move || {
                let _ = child.wait();
            })
        {
            log::warn!("unable to spawn gui-reaper thread: {err}");
        }
    }
    Ok(())
}

pub trait SearchUI {
    fn show(&self, items: &[SearchItem], hint: Option<&str>) -> Result<Option<String>>;
}

#[derive(Debug)]
pub struct SearchItem {
    pub id: String,
    pub label: String,
    pub tag: Option<String>,
    pub additional_search_terms: Vec<String>,
    pub is_builtin: bool,
}

pub trait FormUI {
    fn show(
        &self,
        layout: &str,
        fields: &HashMap<String, FormField>,
    ) -> Result<Option<HashMap<String, String>>>;
}

#[derive(Debug)]
pub enum FormField {
    Text {
        default: Option<String>,
        multiline: bool,
    },
    Choice {
        default: Option<String>,
        values: Vec<String>,
    },
    List {
        default: Option<String>,
        values: Vec<String>,
        separator: String,
    },
}

pub trait TextUI {
    fn show_text(&self, title: &str, text: &str) -> Result<()>;
    fn show_file(&self, title: &str, path: &Path) -> Result<()>;
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;

    #[test]
    fn build_gui_command_forwards_section_and_path_overrides() {
        let overrides = PathsOverrides {
            config: Some(PathBuf::from("/tmp/cfg")),
            runtime: Some(PathBuf::from("/tmp/rt")),
            packages: Some(PathBuf::from("/tmp/pkg")),
        };

        let cmd = build_gui_command(Path::new("/usr/bin/espanso"), Some("matches"), &overrides);
        assert_eq!(cmd.get_program(), "/usr/bin/espanso");
        let args: Vec<_> = cmd
            .get_args()
            .map(|arg| arg.to_string_lossy().into_owned())
            .collect();
        assert_eq!(args, vec!["gui", "matches"]);

        let envs: Vec<_> = cmd
            .get_envs()
            .filter_map(|(k, v)| {
                v.map(|val| {
                    (
                        k.to_string_lossy().into_owned(),
                        val.to_string_lossy().into_owned(),
                    )
                })
            })
            .collect();
        assert!(envs.contains(&("ESPANSO_CONFIG_DIR".to_string(), "/tmp/cfg".to_string())));
        assert!(envs.contains(&("ESPANSO_PACKAGE_DIR".to_string(), "/tmp/pkg".to_string())));
        assert!(envs.contains(&("ESPANSO_RUNTIME_DIR".to_string(), "/tmp/rt".to_string())));
    }

    #[test]
    fn build_gui_command_omits_section_when_none() {
        let cmd = build_gui_command(
            Path::new("/usr/bin/espanso"),
            None,
            &PathsOverrides::default(),
        );
        let args: Vec<_> = cmd
            .get_args()
            .map(|arg| arg.to_string_lossy().into_owned())
            .collect();
        assert_eq!(args, vec!["gui"]);
    }
}
