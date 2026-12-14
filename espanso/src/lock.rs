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
use fs2::FileExt;
use std::{
    fs::{File, OpenOptions},
    path::{Path, PathBuf},
};

const DAEMON_LOCK_NAME: &str = "espanso-daemon";
const WORKER_LOCK_NAME: &str = "espanso-worker";
#[cfg_attr(not(any(feature = "gui", feature = "gui-wayland")), allow(dead_code))]
const GUI_LOCK_NAME: &str = "espanso-gui";

fn lock_file_path(runtime_dir: &Path, name: &str) -> PathBuf {
    runtime_dir.join(format!("{name}.lock"))
}

pub struct Lock {
    lock_file: File,
}

impl Lock {
    #[allow(dead_code)]
    pub fn release(self) -> Result<()> {
        fs2::FileExt::unlock(&self.lock_file)?;
        Ok(())
    }

    fn try_acquire(runtime_dir: &Path, name: &str) -> std::io::Result<Option<Lock>> {
        let lock_file_path = lock_file_path(runtime_dir, name);
        let lock_file = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(&lock_file_path)?;
        if lock_file.try_lock_exclusive().is_ok() {
            Ok(Some(Lock { lock_file }))
        } else {
            Ok(None)
        }
    }

    fn acquire(runtime_dir: &Path, name: &str) -> Option<Lock> {
        let lock_file_path = lock_file_path(runtime_dir, name);
        Self::try_acquire(runtime_dir, name).unwrap_or_else(|err| {
            panic!(
                "unable to create reference to lock file {}: {err}",
                lock_file_path.display()
            )
        })
    }
}

impl Drop for Lock {
    fn drop(&mut self) {
        fs2::FileExt::unlock(&self.lock_file)
            .unwrap_or_else(|_| panic!("unable to unlock lock_file: {:?}", self.lock_file));
    }
}

pub fn acquire_daemon_lock(runtime_dir: &Path) -> Option<Lock> {
    Lock::acquire(runtime_dir, DAEMON_LOCK_NAME)
}

pub fn acquire_worker_lock(runtime_dir: &Path) -> Option<Lock> {
    Lock::acquire(runtime_dir, WORKER_LOCK_NAME)
}

#[cfg_attr(not(any(feature = "gui", feature = "gui-wayland")), allow(dead_code))]
pub fn acquire_gui_lock(runtime_dir: &Path) -> Option<Lock> {
    Lock::acquire(runtime_dir, GUI_LOCK_NAME)
}

/// Non-panicking probe that checks whether the daemon lock is currently held.
#[cfg_attr(not(any(feature = "gui", feature = "gui-wayland")), allow(dead_code))]
pub fn is_daemon_lock_held(runtime_dir: &Path) -> bool {
    match Lock::try_acquire(runtime_dir, DAEMON_LOCK_NAME) {
        Ok(Some(lock)) => {
            drop(lock);
            false
        }
        Ok(None) => true,
        Err(_) => false,
    }
}

#[cfg(target_os = "macos")]
pub fn clear_daemon_lock(runtime_dir: &Path) -> Result<()> {
    let lock_file_path = lock_file_path(runtime_dir, DAEMON_LOCK_NAME);
    if lock_file_path.exists() {
        std::fs::remove_file(&lock_file_path)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempdir::TempDir;

    #[test]
    fn acquire_gui_lock_prevents_concurrent_acquisition_until_released() {
        let dir = TempDir::new("espansoguilock").unwrap();
        let runtime = dir.path();

        let lock = acquire_gui_lock(runtime);
        assert!(lock.is_some());
        assert!(runtime.join("espanso-gui.lock").exists());

        assert!(acquire_gui_lock(runtime).is_none());

        drop(lock);
        assert!(acquire_gui_lock(runtime).is_some());
    }

    #[test]
    fn is_daemon_lock_held_tracks_lock_state_and_handles_missing_dir() {
        let dir = TempDir::new("espansodaemonprobe").unwrap();
        let runtime = dir.path();

        assert!(!is_daemon_lock_held(runtime));

        let lock = acquire_daemon_lock(runtime);
        assert!(lock.is_some());
        assert!(is_daemon_lock_held(runtime));

        drop(lock);
        assert!(!is_daemon_lock_held(runtime));

        let missing = runtime.join("does-not-exist");
        assert!(!is_daemon_lock_held(&missing));
    }

    #[test]
    fn acquire_does_not_truncate_existing_lock_file() {
        let dir = TempDir::new("espansolocknotrunc").unwrap();
        let lock_path = lock_file_path(dir.path(), WORKER_LOCK_NAME);
        std::fs::write(&lock_path, b"sentinel").unwrap();

        let lock = acquire_worker_lock(dir.path());
        assert!(lock.is_some());
        assert_eq!(std::fs::read(&lock_path).unwrap(), b"sentinel");
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn clear_daemon_lock_allows_takeover_while_stale_lock_is_held() {
        let dir = TempDir::new("espansolock").unwrap();
        let runtime = dir.path();

        // An orphaned daemon acquires the lock and keeps holding it.
        let orphan = acquire_daemon_lock(runtime);
        assert!(orphan.is_some());

        // A new daemon can't acquire the lock while the orphan holds it.
        assert!(acquire_daemon_lock(runtime).is_none());

        // Clearing the stale lock file lets the new daemon take over, even
        // though the orphan is still holding its (now unlinked) lock file.
        clear_daemon_lock(runtime).unwrap();
        let takeover = acquire_daemon_lock(runtime);
        assert!(takeover.is_some());

        // Keep the orphan alive until the end so the assertion above proves
        // the inode swap works, not that the orphan simply released.
        drop(orphan);
    }
}
