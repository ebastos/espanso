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

use std::path::Path;

use crate::{
    ipc::{create_ipc_client_to_worker, IPCEvent, WorkerStatusPayload},
    lock::acquire_worker_lock,
};

use super::{CliModule, CliModuleArgs};
use anyhow::{bail, Result};
use espanso_ipc::IPCClient;

pub fn new() -> CliModule {
    CliModule {
        requires_paths: true,
        subcommand: "cmd".to_string(),
        entry: cmd_main,
        ..Default::default()
    }
}

fn cmd_main(args: CliModuleArgs) -> i32 {
    let cli_args = args.cli_args.expect("missing cli_args");
    let paths = args.paths.expect("missing paths");

    if let Some(subcommand_matches) = cli_args.subcommand_matches("status") {
        let as_json = subcommand_matches.is_present("json");
        match query_worker_status(&paths.runtime) {
            Ok(status) => {
                if as_json {
                    match serde_json::to_string_pretty(&status) {
                        Ok(json) => println!("{json}"),
                        Err(error) => {
                            eprintln!("unable to serialize status, error: {error:?}");
                            return 2;
                        }
                    }
                } else {
                    println!("{}", format_status_human(&status));
                }
                return 0;
            }
            Err(error) => {
                eprintln!("unable to query status, error: {error:?}");
                return 2;
            }
        }
    }

    #[allow(unused_variables)]
    let event = if cli_args.subcommand_matches("enable").is_some() {
        IPCEvent::EnableRequest
    } else if cli_args.subcommand_matches("disable").is_some() {
        IPCEvent::DisableRequest
    } else if cli_args.subcommand_matches("toggle").is_some() {
        IPCEvent::ToggleRequest
    } else if cli_args.subcommand_matches("search").is_some() {
        IPCEvent::OpenSearchBar
    } else if let Some(subcommand_matches) = cli_args.subcommand_matches("gui") {
        if !crate::gui::is_gui_feature_enabled() {
            eprintln!(
                "This build of espanso was not compiled with GUI support. Recompile with `--features gui` (or `--features gui-wayland` on Linux Wayland) to enable `espanso cmd gui`."
            );
            return 1;
        }
        let section = subcommand_matches
            .value_of("section")
            .map(ToOwned::to_owned);
        IPCEvent::OpenGui(section)
    } else if let Some(subcommand_matches) = cli_args.subcommand_matches("search") {
        IPCEvent::OpenConfigFolder
    } else {
        eprintln!("unknown command, please run `espanso cmd --help` to see a list of valid ones.");
        return 1;
    };

    if let Err(error) = send_event_to_worker(&paths.runtime, event) {
        eprintln!("unable to send command, error: {error:?}");
        return 2;
    }

    0
}

fn connect_to_worker(runtime_path: &Path) -> Result<impl IPCClient<IPCEvent>> {
    if acquire_worker_lock(runtime_path).is_some() {
        bail!("Worker process is not running, please start Espanso first.")
    }

    create_ipc_client_to_worker(runtime_path)
}

fn send_event_to_worker(runtime_path: &Path, event: IPCEvent) -> Result<()> {
    let mut client = connect_to_worker(runtime_path)?;
    client.send_async(event)
}

fn query_worker_status(runtime_path: &Path) -> Result<WorkerStatusPayload> {
    let mut client = connect_to_worker(runtime_path)?;
    match client.send_sync(IPCEvent::QueryStatus)? {
        IPCEvent::StatusResponse(status) => Ok(status),
        unexpected => bail!("unexpected IPC response from worker: {:?}", unexpected),
    }
}

fn format_status_human(status: &WorkerStatusPayload) -> String {
    let secure_input = match (
        status.is_secure_input_enabled,
        status.secure_input_app.as_deref(),
    ) {
        (true, Some(app)) => format!("true ({app})"),
        (true, None) => "true".to_string(),
        (false, _) => "false".to_string(),
    };

    format!(
        "enabled: {}\nsecure_input: {}\nmatches: {}\nerrors: {}",
        status.is_enabled, secure_input, status.loaded_match_count, status.non_fatal_error_count
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn format_status_human_without_secure_input() {
        let status = WorkerStatusPayload {
            is_enabled: true,
            is_secure_input_enabled: false,
            secure_input_app: None,
            loaded_match_count: 12,
            non_fatal_error_count: 0,
        };
        assert_eq!(
            format_status_human(&status),
            "enabled: true\nsecure_input: false\nmatches: 12\nerrors: 0"
        );
    }

    #[test]
    fn format_status_human_with_secure_input_app() {
        let status = WorkerStatusPayload {
            is_enabled: false,
            is_secure_input_enabled: true,
            secure_input_app: Some("1Password".to_string()),
            loaded_match_count: 3,
            non_fatal_error_count: 2,
        };
        assert_eq!(
            format_status_human(&status),
            "enabled: false\nsecure_input: true (1Password)\nmatches: 3\nerrors: 2"
        );
    }
}
