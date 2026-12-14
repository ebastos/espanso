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

use super::CliModule;

pub fn new() -> CliModule {
    #[cfg(feature = "espanso-gui")]
    let entry = enabled::gui_main;
    #[cfg(not(feature = "espanso-gui"))]
    let entry = disabled::gui_main;

    CliModule {
        requires_paths: true,
        enable_logs: false,
        // `iced`/`winit` must initialize macOS's `NSApplication` (using `WinitApplication`
        // with `ActivationPolicy::Regular`, which shows the Dock icon automatically).
        // Calling `convert_to_foreground_app()` beforehand initializes standard `NSApplication`
        // and causes `winit` to panic on startup.
        show_in_dock: false,
        requires_linux_capabilities: false,
        subcommand: "gui".to_string(),
        entry,
        ..Default::default()
    }
}

#[cfg(feature = "espanso-gui")]
mod enabled {
    use std::{
        path::{Path, PathBuf},
        sync::Arc,
    };

    use anyhow::{bail, Context, Result};
    use espanso_gui::{
        DaemonState, GuiIpcBridge, GuiLaunchOptions, GuiSection, WorkerStatusSnapshot,
    };
    use espanso_ipc::IPCClient;

    use crate::{
        cli::CliModuleArgs,
        ipc::{create_ipc_client_to_worker, IPCEvent},
        lock::{acquire_gui_lock, is_daemon_lock_held},
    };

    struct EspansoIpcBridge {
        runtime_dir: PathBuf,
    }

    fn connect_to_worker(runtime_dir: &Path) -> Result<impl IPCClient<IPCEvent>> {
        create_ipc_client_to_worker(runtime_dir)
            .context("Worker process is not running, please start Espanso first.")
    }

    impl GuiIpcBridge for EspansoIpcBridge {
        fn query_status(&self) -> Result<WorkerStatusSnapshot> {
            let is_daemon_running = self.is_daemon_running();
            let Ok(mut client) = create_ipc_client_to_worker(&self.runtime_dir) else {
                return Ok(WorkerStatusSnapshot {
                    daemon_state: DaemonState::Stopped,
                    loaded_match_count: 0,
                    non_fatal_error_count: 0,
                    is_daemon_running,
                });
            };

            match client.send_sync(IPCEvent::QueryStatus)? {
                IPCEvent::StatusResponse(payload) => {
                    let daemon_state = if payload.is_secure_input_enabled {
                        DaemonState::SecureInput(payload.secure_input_app)
                    } else if payload.is_enabled {
                        DaemonState::Running
                    } else {
                        DaemonState::Disabled
                    };
                    Ok(WorkerStatusSnapshot {
                        daemon_state,
                        loaded_match_count: payload.loaded_match_count,
                        non_fatal_error_count: payload.non_fatal_error_count,
                        is_daemon_running,
                    })
                }
                unexpected => bail!("unexpected IPC response from worker: {unexpected:?}"),
            }
        }

        fn toggle_enabled(&self) -> Result<()> {
            let mut client = connect_to_worker(&self.runtime_dir)?;
            client.send_async(IPCEvent::ToggleRequest)
        }

        fn reload_worker(&self) -> Result<()> {
            let mut client = connect_to_worker(&self.runtime_dir)?;
            client.send_async(IPCEvent::ReloadRequest)
        }

        fn is_daemon_running(&self) -> bool {
            is_daemon_lock_held(&self.runtime_dir)
        }
    }

    pub(super) fn gui_main(args: CliModuleArgs) -> i32 {
        let paths = args.paths.expect("missing paths in gui main");
        let Some(_gui_lock) = acquire_gui_lock(&paths.runtime) else {
            println!("Espanso GUI is already running.");
            return 0;
        };

        let _ = crate::config::populate_default_config(&paths.config);

        let initial_section = args
            .cli_args
            .as_ref()
            .and_then(|cli_args| cli_args.value_of("section"))
            .and_then(GuiSection::parse)
            .unwrap_or_default();

        let icon_path = crate::icon::load_icon_paths(&paths.runtime)
            .ok()
            .and_then(|icons| icons.logo.or(icons.logo_no_background));

        let options = GuiLaunchOptions {
            config_dir: paths.config,
            packages_dir: paths.packages,
            runtime_dir: paths.runtime.clone(),
            initial_section,
            version: crate::VERSION.to_string(),
            icon_path,
            ipc: Arc::new(EspansoIpcBridge {
                runtime_dir: paths.runtime,
            }),
        };

        if let Err(err) = espanso_gui::run(options) {
            eprintln!("Espanso GUI failed: {err}");
            return 1;
        }

        0
    }
}

#[cfg(not(feature = "espanso-gui"))]
mod disabled {
    use crate::cli::CliModuleArgs;

    pub(super) fn gui_main(_: CliModuleArgs) -> i32 {
        eprintln!(
            "This build of espanso was not compiled with GUI support. Recompile with `--features gui` (or `--features gui-wayland` on Linux Wayland) to enable `espanso gui`."
        );
        1
    }
}
