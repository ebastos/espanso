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
use std::time::Duration;

use iced::futures::{channel::mpsc, channel::oneshot, SinkExt, Stream, StreamExt};
use iced::Task;
use log::warn;

use crate::app::AppMessage;
use crate::{DaemonState, GuiIpcBridge, WorkerStatusSnapshot};

pub const STATUS_POLL_INTERVAL: Duration = Duration::from_secs(3);

pub fn spawn_blocking_task<T, F, M>(work: F, map: M) -> Task<AppMessage>
where
    T: Send + 'static,
    F: FnOnce() -> T + Send + 'static,
    M: FnOnce(Result<T, String>) -> AppMessage + Send + 'static,
{
    Task::perform(
        async move {
            let (tx, rx) = oneshot::channel();
            if let Err(err) = std::thread::Builder::new()
                .name("espanso-gui-worker".to_string())
                .spawn(move || {
                    let _ = tx.send(work());
                })
            {
                return Err(format!("Failed to spawn background worker thread: {err}"));
            }
            rx.await
                .map_err(|_| "Background worker task terminated unexpectedly.".to_string())
        },
        map,
    )
}

pub fn query_status_snapshot(
    ipc: &Arc<dyn GuiIpcBridge>,
    delay: Option<Duration>,
) -> WorkerStatusSnapshot {
    if let Some(wait) = delay.filter(|d| !d.is_zero()) {
        std::thread::sleep(wait);
    }
    match ipc.query_status() {
        Ok(snapshot) => snapshot,
        Err(err) => {
            warn!("failed to query worker status: {err}");
            WorkerStatusSnapshot {
                daemon_state: DaemonState::Stopped,
                loaded_match_count: 0,
                non_fatal_error_count: 0,
                is_daemon_running: ipc.is_daemon_running(),
            }
        }
    }
}

pub fn reload_worker_and_query_status(
    ipc: &Arc<dyn GuiIpcBridge>,
    delay: Duration,
) -> WorkerStatusSnapshot {
    if let Err(err) = ipc.reload_worker() {
        warn!("failed to reload worker after package change: {err}");
    }
    query_status_snapshot(ipc, Some(delay))
}

pub fn status_poll_stream() -> impl Stream<Item = AppMessage> {
    iced::stream::channel(2, |mut tx: mpsc::Sender<AppMessage>| async move {
        let (stop_tx, stop_rx) = std::sync::mpsc::channel::<()>();
        let (mut tick_tx, mut tick_rx) = mpsc::channel::<()>(2);
        let spawned = std::thread::Builder::new()
            .name("espanso-gui-status-poll".to_string())
            .spawn(move || loop {
                match stop_rx.recv_timeout(STATUS_POLL_INTERVAL) {
                    Ok(()) | Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => break,
                    Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {
                        if let Err(err) = tick_tx.try_send(()) {
                            if err.is_disconnected() {
                                break;
                            }
                        }
                    }
                }
            });
        if let Err(err) = spawned {
            warn!("failed to spawn status polling thread: {err}");
            return;
        }
        while tick_rx.next().await.is_some() {
            if tx.send(AppMessage::StatusTick).await.is_err() {
                break;
            }
        }
        let _ = stop_tx.send(());
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    struct FailingIpc;
    impl GuiIpcBridge for FailingIpc {
        fn query_status(&self) -> anyhow::Result<WorkerStatusSnapshot> {
            Err(anyhow::anyhow!("socket unavailable"))
        }
        fn toggle_enabled(&self) -> anyhow::Result<()> {
            Ok(())
        }
        fn reload_worker(&self) -> anyhow::Result<()> {
            Ok(())
        }
        fn is_daemon_running(&self) -> bool {
            true
        }
    }

    #[test]
    fn query_status_snapshot_falls_back_cleanly_on_error() {
        let ipc: Arc<dyn GuiIpcBridge> = Arc::new(FailingIpc);
        let snapshot = query_status_snapshot(&ipc, None);
        assert_eq!(snapshot.daemon_state, DaemonState::Stopped);
        assert!(snapshot.is_daemon_running);
        assert_eq!(snapshot.loaded_match_count, 0);
        assert_eq!(snapshot.non_fatal_error_count, 0);
    }
}
