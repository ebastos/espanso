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

use std::sync::{Arc, PoisonError, RwLock};

use espanso_engine::process::StatusObserver;

use crate::ipc::WorkerStatusPayload;

/// Tracks the live worker status across the engine and IPC server threads.
#[derive(Debug, Clone)]
pub struct WorkerStatusTracker {
    state: Arc<RwLock<WorkerStatusPayload>>,
}

impl WorkerStatusTracker {
    pub fn new(loaded_match_count: usize, non_fatal_error_count: usize) -> Self {
        Self {
            state: Arc::new(RwLock::new(WorkerStatusPayload {
                is_enabled: true,
                is_secure_input_enabled: false,
                secure_input_app: None,
                loaded_match_count,
                non_fatal_error_count,
            })),
        }
    }

    pub fn snapshot(&self) -> WorkerStatusPayload {
        self.state
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
}

impl StatusObserver for WorkerStatusTracker {
    fn on_enabled_changed(&self, is_enabled: bool) {
        let mut guard = self.state.write().unwrap_or_else(PoisonError::into_inner);
        guard.is_enabled = is_enabled;
    }

    fn on_secure_input_changed(&self, is_enabled: bool, app_name: Option<&str>) {
        let mut guard = self.state.write().unwrap_or_else(PoisonError::into_inner);
        guard.is_secure_input_enabled = is_enabled;
        guard.secure_input_app = if is_enabled {
            app_name.map(ToOwned::to_owned)
        } else {
            None
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn initializes_with_expected_defaults() {
        let tracker = WorkerStatusTracker::new(42, 3);
        assert_eq!(
            tracker.snapshot(),
            WorkerStatusPayload {
                is_enabled: true,
                is_secure_input_enabled: false,
                secure_input_app: None,
                loaded_match_count: 42,
                non_fatal_error_count: 3,
            }
        );
    }

    #[test]
    fn updates_enabled_and_secure_input_across_clones() {
        let tracker = WorkerStatusTracker::new(10, 0);
        let ipc_handle = tracker.clone();

        tracker.on_enabled_changed(false);
        assert!(!ipc_handle.snapshot().is_enabled);

        tracker.on_secure_input_changed(true, Some("1Password"));
        let snapshot = ipc_handle.snapshot();
        assert!(snapshot.is_secure_input_enabled);
        assert_eq!(snapshot.secure_input_app.as_deref(), Some("1Password"));

        tracker.on_secure_input_changed(false, Some("ignored"));
        let snapshot = ipc_handle.snapshot();
        assert!(!snapshot.is_secure_input_enabled);
        assert_eq!(snapshot.secure_input_app, None);

        tracker.on_enabled_changed(true);
        assert!(ipc_handle.snapshot().is_enabled);
    }

    #[test]
    fn recovers_gracefully_from_poisoned_lock() {
        let tracker = WorkerStatusTracker::new(5, 1);
        let poisoned_tracker = tracker.clone();

        let join_result = std::thread::spawn(move || {
            let _guard = poisoned_tracker.state.write().unwrap();
            panic!("simulated panic while holding write lock");
        })
        .join();
        assert!(join_result.is_err());

        tracker.on_enabled_changed(false);
        tracker.on_secure_input_changed(true, Some("Terminal"));
        assert_eq!(
            tracker.snapshot(),
            WorkerStatusPayload {
                is_enabled: false,
                is_secure_input_enabled: true,
                secure_input_app: Some("Terminal".to_string()),
                loaded_match_count: 5,
                non_fatal_error_count: 1,
            }
        );
    }
}
