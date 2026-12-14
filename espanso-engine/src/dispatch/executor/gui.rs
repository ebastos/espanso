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

use crate::event::EventType;
use crate::{dispatch::Executor, event::Event};
use anyhow::Result;
use log::error;

pub trait GuiLauncher {
    fn open(&self, section: Option<&str>) -> Result<()>;
}

pub struct GuiExecutor<'a> {
    launcher: &'a dyn GuiLauncher,
}

impl<'a> GuiExecutor<'a> {
    pub fn new(launcher: &'a dyn GuiLauncher) -> Self {
        Self { launcher }
    }
}

impl Executor for GuiExecutor<'_> {
    fn execute(&self, event: &Event) -> bool {
        if let EventType::ShowGui(section) = &event.etype {
            if let Err(error) = self.launcher.open(section.as_deref()) {
                error!("gui launcher reported an error: {error:?}");
            }

            return true;
        }

        false
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use anyhow::anyhow;

    use super::*;

    struct MockGuiLauncher {
        calls: RefCell<Vec<Option<String>>>,
        should_fail: bool,
    }

    impl MockGuiLauncher {
        fn new(should_fail: bool) -> Self {
            Self {
                calls: RefCell::new(Vec::new()),
                should_fail,
            }
        }
    }

    impl GuiLauncher for MockGuiLauncher {
        fn open(&self, section: Option<&str>) -> Result<()> {
            self.calls.borrow_mut().push(section.map(ToOwned::to_owned));
            if self.should_fail {
                Err(anyhow!("failed to launch GUI"))
            } else {
                Ok(())
            }
        }
    }

    #[test]
    fn opens_gui_with_none_section() {
        let launcher = MockGuiLauncher::new(false);
        let executor = GuiExecutor::new(&launcher);
        let event = Event::caused_by(1, EventType::ShowGui(None));

        assert!(executor.execute(&event));
        assert_eq!(*launcher.calls.borrow(), vec![None]);
    }

    #[test]
    fn opens_gui_with_some_section() {
        let launcher = MockGuiLauncher::new(false);
        let executor = GuiExecutor::new(&launcher);
        let event = Event::caused_by(2, EventType::ShowGui(Some("settings".to_string())));

        assert!(executor.execute(&event));
        assert_eq!(*launcher.calls.borrow(), vec![Some("settings".to_string())]);
    }

    #[test]
    fn returns_true_even_when_launcher_errors() {
        let launcher = MockGuiLauncher::new(true);
        let executor = GuiExecutor::new(&launcher);
        let event = Event::caused_by(3, EventType::ShowGui(None));

        assert!(executor.execute(&event));
        assert_eq!(*launcher.calls.borrow(), vec![None]);
    }

    #[test]
    fn ignores_other_events() {
        let launcher = MockGuiLauncher::new(false);
        let executor = GuiExecutor::new(&launcher);
        let event = Event::caused_by(4, EventType::ShowLogs);

        assert!(!executor.execute(&event));
        assert!(launcher.calls.borrow().is_empty());
    }
}
