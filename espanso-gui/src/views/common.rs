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

use std::path::Path;

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum ViewAction {
    #[default]
    None,
    NotifySuccess(String),
    NotifyError(String),
}

impl From<Result<String, String>> for ViewAction {
    fn from(res: Result<String, String>) -> Self {
        match res {
            Ok(msg) => Self::NotifySuccess(msg),
            Err(err) => Self::NotifyError(err),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnsavedGuard<T> {
    pending: Option<T>,
}

impl<T> Default for UnsavedGuard<T> {
    fn default() -> Self {
        Self { pending: None }
    }
}

impl<T> UnsavedGuard<T> {
    pub fn set(&mut self, action: T) {
        self.pending = Some(action);
    }
    pub fn take(&mut self) -> Option<T> {
        self.pending.take()
    }
    pub fn clear(&mut self) {
        self.pending = None;
    }
    pub const fn pending(&self) -> Option<&T> {
        self.pending.as_ref()
    }
    pub const fn is_active(&self) -> bool {
        self.pending.is_some()
    }
}

/// Compares two paths by identity, falling back to canonical paths when possible.
pub fn paths_refer_to_same_file(a: &Path, b: &Path) -> bool {
    a == b
        || matches!(
            (std::fs::canonicalize(a), std::fs::canonicalize(b)),
            (Ok(ca), Ok(cb)) if ca == cb
        )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn common_helpers_work() {
        use ViewAction::{NotifyError, NotifySuccess};
        assert_eq!(ViewAction::from(Ok("a".into())), NotifySuccess("a".into()));
        assert_eq!(ViewAction::from(Err("b".into())), NotifyError("b".into()));
        let mut g = UnsavedGuard::default();
        g.set(42_u8);
        assert!(g.is_active() && g.pending() == Some(&42) && g.take() == Some(42));
        g.set(7_u8);
        g.clear();
        assert!(!g.is_active());
        let d = tempdir::TempDir::new("gui_common").unwrap();
        let f = d.path().join("a.yml");
        std::fs::File::create(&f).unwrap();
        assert!(paths_refer_to_same_file(&f, &d.path().join("./a.yml")));
        assert!(!paths_refer_to_same_file(&f, &d.path().join("b.yml")));
    }
}
