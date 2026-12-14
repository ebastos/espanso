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

use super::*;
use crate::DaemonState;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Arc;
use tempdir::TempDir;

struct MockIpc {
    enabled: AtomicBool,
    reloads: AtomicUsize,
    errors: usize,
}

impl crate::GuiIpcBridge for MockIpc {
    fn query_status(&self) -> anyhow::Result<WorkerStatusSnapshot> {
        Ok(WorkerStatusSnapshot {
            daemon_state: if self.enabled.load(Ordering::SeqCst) {
                DaemonState::Running
            } else {
                DaemonState::Disabled
            },
            loaded_match_count: 5,
            non_fatal_error_count: self.errors,
            is_daemon_running: true,
        })
    }

    fn toggle_enabled(&self) -> anyhow::Result<()> {
        let prev = self.enabled.load(Ordering::SeqCst);
        self.enabled.store(!prev, Ordering::SeqCst);
        Ok(())
    }

    fn reload_worker(&self) -> anyhow::Result<()> {
        self.reloads.fetch_add(1, Ordering::SeqCst);
        Ok(())
    }

    fn is_daemon_running(&self) -> bool {
        true
    }
}

fn make_app(dir: &TempDir, ipc: Arc<MockIpc>) -> EspansoApp {
    let match_dir = dir.path().join("match");
    std::fs::create_dir_all(&match_dir).unwrap();
    std::fs::write(
        match_dir.join("base.yml"),
        "matches:\n  - trigger: \":a\"\n    replace: \"b\"\n",
    )
    .unwrap();

    EspansoApp::new(GuiLaunchOptions {
        config_dir: dir.path().to_path_buf(),
        packages_dir: dir.path().join("match").join("packages"),
        runtime_dir: dir.path().to_path_buf(),
        initial_section: GuiSection::Matches,
        version: "2.4.1".to_string(),
        icon_path: None,
        ipc,
    })
}

fn cmd_key_event(ch: &str, code: iced::keyboard::key::Code) -> iced::keyboard::Event {
    iced::keyboard::Event::KeyPressed {
        key: iced::keyboard::Key::Character(ch.into()),
        modified_key: iced::keyboard::Key::Character(ch.into()),
        physical_key: iced::keyboard::key::Physical::Code(code),
        location: iced::keyboard::Location::Standard,
        modifiers: iced::keyboard::Modifiers::COMMAND,
        text: None,
        repeat: false,
    }
}

#[test]
fn theme_returns_none_for_system_preference_and_concrete_for_explicit() {
    let dir = TempDir::new("espanso_gui_theme_test").unwrap();
    let ipc = Arc::new(MockIpc {
        enabled: AtomicBool::new(true),
        reloads: AtomicUsize::new(0),
        errors: 0,
    });
    let mut app = make_app(&dir, ipc);

    assert_eq!(app.theme_preference, ThemePreference::System);
    assert_eq!(app.system_mode, Mode::None);
    assert!(app.theme().is_none());
    assert_eq!(
        app.style(&Theme::Dark).background_color,
        EspansoColors::DARK.canvas_bg
    );
    assert_eq!(
        app.style(&Theme::Light).background_color,
        EspansoColors::LIGHT.canvas_bg
    );

    let _ = app.update(AppMessage::SystemThemeDetected(Mode::Dark));
    assert!(app.theme().is_none());
    assert!(app.effective_theme().extended_palette().is_dark);
    assert_eq!(
        app.style(&Theme::Light).background_color,
        EspansoColors::DARK.canvas_bg
    );

    let _ = app.update(AppMessage::SystemThemeDetected(Mode::Light));
    assert!(app.theme().is_none());
    assert!(!app.effective_theme().extended_palette().is_dark);
    assert_eq!(
        app.style(&Theme::Dark).background_color,
        EspansoColors::LIGHT.canvas_bg
    );

    let _ = app.update(AppMessage::StatusBar(StatusBarMessage::CycleTheme));
    assert_eq!(app.theme_preference, ThemePreference::Light);
    let light_theme = app.theme().expect("explicit Light should return Some");
    assert!(!light_theme.extended_palette().is_dark);
    assert_eq!(
        app.style(&Theme::Dark).background_color,
        EspansoColors::LIGHT.canvas_bg
    );

    let _ = app.update(AppMessage::StatusBar(StatusBarMessage::CycleTheme));
    assert_eq!(app.theme_preference, ThemePreference::Dark);
    let dark_theme = app.theme().expect("explicit Dark should return Some");
    assert!(dark_theme.extended_palette().is_dark);
    assert_eq!(
        app.style(&Theme::Light).background_color,
        EspansoColors::DARK.canvas_bg
    );

    let _ = app.update(AppMessage::StatusBar(StatusBarMessage::CycleTheme));
    assert_eq!(app.theme_preference, ThemePreference::System);
    assert!(app.theme().is_none());
}

#[test]
fn async_status_and_ipc_action_updates_work_without_blocking_ui() {
    let dir = TempDir::new("espanso_gui_app_test").unwrap();
    let ipc = Arc::new(MockIpc {
        enabled: AtomicBool::new(true),
        reloads: AtomicUsize::new(0),
        errors: 2,
    });
    let mut app = make_app(&dir, ipc.clone());

    // EspansoApp::new stays fast & synchronous without running IPC.
    assert_eq!(app.status.daemon_state, DaemonState::Stopped);
    assert!(!app.status_poll_in_flight);

    // StatusTick marks in-flight and StatusLoaded clears it.
    let _ = app.update(AppMessage::StatusTick);
    assert!(app.status_poll_in_flight);

    let snapshot = ipc.query_status().unwrap();
    let _ = app.update(AppMessage::StatusLoaded(snapshot));
    assert!(!app.status_poll_in_flight);
    assert_eq!(app.status.daemon_state, DaemonState::Running);
    assert_eq!(app.status.non_fatal_error_count, 2);

    // ToggleEnabled dispatches off-UI-thread task; completion triggers delayed refresh.
    let _ = app.update(AppMessage::StatusBar(StatusBarMessage::ToggleEnabled));
    let _ = app.update(AppMessage::IpcActionFinished {
        label: "Toggled Espanso expansion state.".to_string(),
        result: Ok(()),
        refresh_after: true,
    });
    assert!(app.status_poll_in_flight);
    assert_eq!(
        app.banner.as_ref().map(|b| (&b.kind, b.text.as_str())),
        Some((&BannerKind::Success, "Toggled Espanso expansion state."))
    );

    let _ = app.update(AppMessage::IpcActionFinished {
        label: "Unused".to_string(),
        result: Err("Unable to toggle Espanso: pipe closed".to_string()),
        refresh_after: false,
    });
    assert_eq!(
        app.banner.as_ref().map(|b| (&b.kind, b.text.as_str())),
        Some((&BannerKind::Danger, "Unable to toggle Espanso: pipe closed"))
    );

    let _ = app.update(AppMessage::StatusBar(StatusBarMessage::OpenLogs));
    assert_eq!(app.active_section, GuiSection::Logs);
}

#[test]
fn keyboard_shortcuts_and_reload_sync_work() {
    let dir = TempDir::new("espanso_gui_shortcuts_test").unwrap();
    let cfg_dir = dir.path().join("config");
    std::fs::create_dir_all(&cfg_dir).unwrap();
    std::fs::write(cfg_dir.join("default.yml"), "enable: true\n").unwrap();

    let ipc = Arc::new(MockIpc {
        enabled: AtomicBool::new(true),
        reloads: AtomicUsize::new(0),
        errors: 0,
    });
    let mut app = make_app(&dir, ipc);

    // Navigate away to Settings
    let _ = app.update(AppMessage::Navigate(GuiSection::Settings));
    assert_eq!(app.active_section, GuiSection::Settings);

    // Ctrl/Cmd+K switches back to Matches
    let _ = app.update(AppMessage::Keyboard(cmd_key_event(
        "k",
        iced::keyboard::key::Code::KeyK,
    )));
    assert_eq!(app.active_section, GuiSection::Matches);

    // Ctrl/Cmd+N creates a new match draft on Matches
    let _ = app.update(AppMessage::Keyboard(cmd_key_event(
        "n",
        iced::keyboard::key::Code::KeyN,
    )));
    assert!(app.matches.selected_key.is_none());
    assert!(app.matches.editor.as_ref().unwrap().match_index.is_none());

    // Fill draft and save with Ctrl/Cmd+S
    let _ = app.update(AppMessage::Matches(MatchesMessage::Edit(
        crate::views::matches::editor::EditorMessage::TriggerChanged(0, ":kb".to_string()),
    )));
    app.matches
        .editor
        .as_mut()
        .unwrap()
        .set_text_programmatic("keyboard saved");
    let _ = app.update(AppMessage::Keyboard(cmd_key_event(
        "s",
        iced::keyboard::key::Code::KeyS,
    )));
    assert_eq!(app.matches.items.len(), 2);
    assert!(
        std::fs::read_to_string(dir.path().join("match").join("base.yml"))
            .unwrap()
            .contains(":kb")
    );

    // Edit Raw YAML in Settings and save with Ctrl/Cmd+S
    let _ = app.update(AppMessage::Navigate(GuiSection::Settings));
    let _ = app.update(AppMessage::Settings(SettingsMessage::SelectTab(
        SettingsTab::RawYaml,
    )));
    app.settings
        .set_raw_yaml_programmatic("enable: false\nbackend: clipboard\n");
    let _ = app.update(AppMessage::Keyboard(cmd_key_event(
        "s",
        iced::keyboard::key::Code::KeyS,
    )));
    assert!(!app.settings.raw_yaml.is_dirty);
    assert!(!app
        .settings
        .effective_setting("enable")
        .unwrap()
        .effective_bool());

    // External disk edits to both match & config are picked up by Ctrl/Cmd+R
    std::fs::write(
        dir.path().join("match").join("base.yml"),
        "matches:\n  - trigger: \":ext\"\n    replace: \"disk\"\n",
    )
    .unwrap();
    std::fs::write(cfg_dir.join("default.yml"), "enable: true\n").unwrap();
    let _ = app.update(AppMessage::Keyboard(cmd_key_event(
        "r",
        iced::keyboard::key::Code::KeyR,
    )));
    assert_eq!(app.matches.items.len(), 1);
    assert_eq!(app.matches.items[0].triggers_display, vec![":ext"]);
    assert!(app
        .settings
        .effective_setting("enable")
        .unwrap()
        .effective_bool());
}

#[test]
fn reload_while_dirty_preserves_unsaved_match_and_settings_buffers() {
    let dir = TempDir::new("espanso_gui_dirty_reload_test").unwrap();
    let cfg_dir = dir.path().join("config");
    std::fs::create_dir_all(&cfg_dir).unwrap();
    std::fs::write(cfg_dir.join("default.yml"), "enable: true\n").unwrap();

    let ipc = Arc::new(MockIpc {
        enabled: AtomicBool::new(true),
        reloads: AtomicUsize::new(0),
        errors: 0,
    });
    let mut app = make_app(&dir, ipc.clone());

    // Dirty match structured buffer
    app.matches
        .editor
        .as_mut()
        .unwrap()
        .set_text_programmatic("unsaved match edit");
    assert!(app.matches.has_unsaved_changes());

    // Dirty settings raw YAML buffer
    let _ = app.update(AppMessage::Settings(SettingsMessage::SelectTab(
        SettingsTab::RawYaml,
    )));
    app.settings
        .set_raw_yaml_programmatic("enable: false\n# unsaved raw edit\n");
    assert!(app.settings.has_unsaved_changes());

    // Trigger Ctrl/Cmd+R and StatusBar ReloadWorker while dirty
    let _ = app.update(AppMessage::Keyboard(cmd_key_event(
        "r",
        iced::keyboard::key::Code::KeyR,
    )));
    assert_eq!(
        app.banner.as_ref().map(|b| &b.kind),
        Some(&BannerKind::Warning)
    );
    assert_eq!(ipc.reloads.load(Ordering::SeqCst), 0);
    assert_eq!(
        app.matches.editor.as_ref().unwrap().text_content.text(),
        "unsaved match edit"
    );
    assert!(app.matches.editor.as_ref().unwrap().is_dirty);
    assert!(app.settings.raw_yaml.is_dirty);
    assert_eq!(
        app.settings.raw_yaml.text(),
        "enable: false\n# unsaved raw edit\n"
    );

    let _ = app.update(AppMessage::StatusBar(StatusBarMessage::ReloadWorker));
    assert_eq!(ipc.reloads.load(Ordering::SeqCst), 0);
    assert!(app.settings.raw_yaml.is_dirty);
    assert_eq!(
        app.matches.editor.as_ref().unwrap().text_content.text(),
        "unsaved match edit"
    );
}
