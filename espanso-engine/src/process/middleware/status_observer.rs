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

use super::super::Middleware;
use crate::event::{Event, EventType};

pub trait StatusObserver {
    fn on_enabled_changed(&self, is_enabled: bool);
    fn on_secure_input_changed(&self, is_enabled: bool, app_name: Option<&str>);
}

pub struct StatusObserverMiddleware<'a> {
    observer: &'a dyn StatusObserver,
}

impl<'a> StatusObserverMiddleware<'a> {
    pub fn new(observer: &'a dyn StatusObserver) -> Self {
        Self { observer }
    }
}

impl Middleware for StatusObserverMiddleware<'_> {
    fn name(&self) -> &'static str {
        "status_observer"
    }

    fn next(&self, event: Event, _: &mut dyn FnMut(Event)) -> Event {
        match &event.etype {
            EventType::Enabled => self.observer.on_enabled_changed(true),
            EventType::Disabled => self.observer.on_enabled_changed(false),
            EventType::SecureInputEnabled(evt) => {
                self.observer
                    .on_secure_input_changed(true, Some(evt.app_name.as_str()));
            }
            EventType::SecureInputDisabled => {
                self.observer.on_secure_input_changed(false, None);
            }
            _ => {}
        }

        event
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use crate::event::internal::SecureInputEnabledEvent;

    use super::*;

    #[derive(Debug, PartialEq, Eq)]
    enum Observation {
        EnabledChanged(bool),
        SecureInputChanged(bool, Option<String>),
    }

    struct MockStatusObserver {
        observations: RefCell<Vec<Observation>>,
    }

    impl MockStatusObserver {
        fn new() -> Self {
            Self {
                observations: RefCell::new(Vec::new()),
            }
        }
    }

    impl StatusObserver for MockStatusObserver {
        fn on_enabled_changed(&self, is_enabled: bool) {
            self.observations
                .borrow_mut()
                .push(Observation::EnabledChanged(is_enabled));
        }

        fn on_secure_input_changed(&self, is_enabled: bool, app_name: Option<&str>) {
            self.observations
                .borrow_mut()
                .push(Observation::SecureInputChanged(
                    is_enabled,
                    app_name.map(ToOwned::to_owned),
                ));
        }
    }

    #[test]
    fn observes_enabled_and_disabled_and_forwards_untouched() {
        let observer = MockStatusObserver::new();
        let middleware = StatusObserverMiddleware::new(&observer);
        let mut dispatched = Vec::new();

        let enabled_out = middleware.next(Event::caused_by(10, EventType::Enabled), &mut |evt| {
            dispatched.push(evt);
        });
        assert_eq!(enabled_out.source_id, 10);
        assert!(matches!(enabled_out.etype, EventType::Enabled));

        let disabled_out = middleware.next(Event::caused_by(11, EventType::Disabled), &mut |evt| {
            dispatched.push(evt);
        });
        assert_eq!(disabled_out.source_id, 11);
        assert!(matches!(disabled_out.etype, EventType::Disabled));

        assert!(dispatched.is_empty());
        assert_eq!(
            *observer.observations.borrow(),
            vec![
                Observation::EnabledChanged(true),
                Observation::EnabledChanged(false),
            ]
        );
    }

    #[test]
    fn observes_secure_input_enabled_and_disabled_and_forwards_untouched() {
        let observer = MockStatusObserver::new();
        let middleware = StatusObserverMiddleware::new(&observer);
        let mut dispatched = Vec::new();

        let secure_enabled_out = middleware.next(
            Event::caused_by(
                20,
                EventType::SecureInputEnabled(SecureInputEnabledEvent {
                    app_name: "1Password".to_string(),
                    app_path: "/Applications/1Password.app".to_string(),
                }),
            ),
            &mut |evt| {
                dispatched.push(evt);
            },
        );
        assert_eq!(secure_enabled_out.source_id, 20);
        assert!(matches!(
            secure_enabled_out.etype,
            EventType::SecureInputEnabled(ref evt)
                if evt.app_name == "1Password" && evt.app_path == "/Applications/1Password.app"
        ));

        let secure_disabled_out = middleware.next(
            Event::caused_by(21, EventType::SecureInputDisabled),
            &mut |evt| {
                dispatched.push(evt);
            },
        );
        assert_eq!(secure_disabled_out.source_id, 21);
        assert!(matches!(
            secure_disabled_out.etype,
            EventType::SecureInputDisabled
        ));

        assert!(dispatched.is_empty());
        assert_eq!(
            *observer.observations.borrow(),
            vec![
                Observation::SecureInputChanged(true, Some("1Password".to_string())),
                Observation::SecureInputChanged(false, None),
            ]
        );
    }

    #[test]
    fn ignores_unrelated_events_and_forwards_untouched() {
        let observer = MockStatusObserver::new();
        let middleware = StatusObserverMiddleware::new(&observer);
        let mut dispatched = Vec::new();

        let out = middleware.next(Event::caused_by(30, EventType::Heartbeat), &mut |evt| {
            dispatched.push(evt);
        });
        assert_eq!(out.source_id, 30);
        assert!(matches!(out.etype, EventType::Heartbeat));
        assert!(dispatched.is_empty());
        assert!(observer.observations.borrow().is_empty());
    }
}
