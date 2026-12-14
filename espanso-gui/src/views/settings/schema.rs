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

use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SettingCategory {
    General,
    InjectionAndClipboard,
    SearchAndShortcuts,
    AppMatching,
    PlatformAndAdvanced,
}

impl SettingCategory {
    pub const ALL: [Self; 5] = [
        Self::General,
        Self::InjectionAndClipboard,
        Self::SearchAndShortcuts,
        Self::AppMatching,
        Self::PlatformAndAdvanced,
    ];

    #[must_use]
    pub const fn tab_label(self) -> &'static str {
        match self {
            Self::General => "General",
            Self::InjectionAndClipboard => "Injection",
            Self::SearchAndShortcuts => "Search",
            Self::AppMatching => "App Filter",
            Self::PlatformAndAdvanced => "Advanced",
        }
    }

    #[must_use]
    pub const fn heading(self) -> &'static str {
        match self {
            Self::General => "General",
            Self::InjectionAndClipboard => "Injection & Clipboard",
            Self::SearchAndShortcuts => "Search & Shortcuts",
            Self::AppMatching => "App Matching",
            Self::PlatformAndAdvanced => "Platform & Advanced",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EnumOption {
    pub yaml_value: &'static str,
    pub label: &'static str,
}

impl fmt::Display for EnumOption {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.label)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SettingKind {
    Bool {
        default: bool,
    },
    Enum {
        options: &'static [EnumOption],
        default_yaml: &'static str,
    },
    Int {
        default: i64,
        signed: bool,
    },
    OptionalInt,
    OptionalString {
        placeholder: &'static str,
    },
    StringList {
        placeholder: &'static str,
        flow_json: bool,
    },
    RawNote,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SettingSpec {
    pub key: &'static str,
    pub label: &'static str,
    pub description: &'static str,
    pub category: SettingCategory,
    pub kind: SettingKind,
    pub default_display: &'static str,
    pub app_specific_only: bool,
}

pub const TOGGLE_KEY_OPTIONS: &[EnumOption] = &[
    EnumOption {
        yaml_value: "OFF",
        label: "OFF",
    },
    EnumOption {
        yaml_value: "CTRL",
        label: "CTRL",
    },
    EnumOption {
        yaml_value: "ALT",
        label: "ALT",
    },
    EnumOption {
        yaml_value: "SHIFT",
        label: "SHIFT",
    },
    EnumOption {
        yaml_value: "META",
        label: "META",
    },
    EnumOption {
        yaml_value: "LEFT_CTRL",
        label: "LEFT_CTRL",
    },
    EnumOption {
        yaml_value: "RIGHT_CTRL",
        label: "RIGHT_CTRL",
    },
    EnumOption {
        yaml_value: "LEFT_ALT",
        label: "LEFT_ALT",
    },
    EnumOption {
        yaml_value: "RIGHT_ALT",
        label: "RIGHT_ALT",
    },
    EnumOption {
        yaml_value: "LEFT_SHIFT",
        label: "LEFT_SHIFT",
    },
    EnumOption {
        yaml_value: "RIGHT_SHIFT",
        label: "RIGHT_SHIFT",
    },
    EnumOption {
        yaml_value: "LEFT_META",
        label: "LEFT_META",
    },
    EnumOption {
        yaml_value: "RIGHT_META",
        label: "RIGHT_META",
    },
];

pub const BACKEND_OPTIONS: &[EnumOption] = &[
    EnumOption {
        yaml_value: "auto",
        label: "Auto",
    },
    EnumOption {
        yaml_value: "inject",
        label: "Inject",
    },
    EnumOption {
        yaml_value: "clipboard",
        label: "Clipboard",
    },
];

pub const FILTER_OS_OPTIONS: &[EnumOption] = &[
    EnumOption {
        yaml_value: "",
        label: "Any OS",
    },
    EnumOption {
        yaml_value: "linux",
        label: "linux",
    },
    EnumOption {
        yaml_value: "macos",
        label: "macos",
    },
    EnumOption {
        yaml_value: "windows",
        label: "windows",
    },
];

pub const SETTINGS_SCHEMA: &[SettingSpec] = &[
    // General
    SettingSpec {
        key: "enable",
        label: "Enable Espanso",
        description: "Enable or disable text expansion for this configuration profile.",
        category: SettingCategory::General,
        kind: SettingKind::Bool { default: true },
        default_display: "true",
        app_specific_only: false,
    },
    SettingSpec {
        key: "auto_restart",
        label: "Auto Restart on Config Change",
        description: "Automatically reload the worker when configuration or match files change on disk.",
        category: SettingCategory::General,
        kind: SettingKind::Bool { default: true },
        default_display: "true",
        app_specific_only: false,
    },
    SettingSpec {
        key: "toggle_key",
        label: "Toggle Key",
        description: "Modifier key that pauses or resumes Espanso when double-pressed.",
        category: SettingCategory::General,
        kind: SettingKind::Enum {
            options: TOGGLE_KEY_OPTIONS,
            default_yaml: "OFF",
        },
        default_display: "OFF",
        app_specific_only: false,
    },
    SettingSpec {
        key: "show_notifications",
        label: "Show Notifications",
        description: "Display desktop notifications for status changes and important alerts.",
        category: SettingCategory::General,
        kind: SettingKind::Bool { default: true },
        default_display: "true",
        app_specific_only: false,
    },
    SettingSpec {
        key: "show_icon",
        label: "Show System Tray Icon",
        description: "Show the Espanso icon in the macOS menu bar or Windows system tray.",
        category: SettingCategory::General,
        kind: SettingKind::Bool { default: true },
        default_display: "true",
        app_specific_only: false,
    },
    SettingSpec {
        key: "undo_backspace",
        label: "Undo Expansion on Backspace",
        description: "Revert the most recent expansion if Backspace is pressed immediately afterward.",
        category: SettingCategory::General,
        kind: SettingKind::Bool { default: true },
        default_display: "true",
        app_specific_only: false,
    },
    SettingSpec {
        key: "preserve_clipboard",
        label: "Preserve Clipboard",
        description: "Restore previous clipboard contents after expanding via the Clipboard backend.",
        category: SettingCategory::General,
        kind: SettingKind::Bool { default: true },
        default_display: "true",
        app_specific_only: false,
    },
    // Injection & Clipboard
    SettingSpec {
        key: "backend",
        label: "Injection Backend",
        description: "Choose whether expansions simulate keystrokes (Inject), paste via Clipboard, or switch automatically (Auto).",
        category: SettingCategory::InjectionAndClipboard,
        kind: SettingKind::Enum {
            options: BACKEND_OPTIONS,
            default_yaml: "auto",
        },
        default_display: "Auto",
        app_specific_only: false,
    },
    SettingSpec {
        key: "clipboard_threshold",
        label: "Clipboard Threshold",
        description: "Character count above which Auto mode switches to the Clipboard backend.",
        category: SettingCategory::InjectionAndClipboard,
        kind: SettingKind::Int {
            default: 100,
            signed: false,
        },
        default_display: "100",
        app_specific_only: false,
    },
    SettingSpec {
        key: "pre_paste_delay",
        label: "Pre-Paste Delay (ms)",
        description: "Milliseconds to wait after copying text to the clipboard before triggering the paste shortcut.",
        category: SettingCategory::InjectionAndClipboard,
        kind: SettingKind::Int {
            default: 100,
            signed: false,
        },
        default_display: "100",
        app_specific_only: false,
    },
    SettingSpec {
        key: "paste_shortcut_event_delay",
        label: "Paste Shortcut Event Delay (ms)",
        description: "Milliseconds between modifier and key events when simulating the paste shortcut.",
        category: SettingCategory::InjectionAndClipboard,
        kind: SettingKind::Int {
            default: 10,
            signed: false,
        },
        default_display: "10",
        app_specific_only: false,
    },
    SettingSpec {
        key: "restore_clipboard_delay",
        label: "Restore Clipboard Delay (ms)",
        description: "Milliseconds to wait after pasting before restoring the previous clipboard content.",
        category: SettingCategory::InjectionAndClipboard,
        kind: SettingKind::Int {
            default: 300,
            signed: false,
        },
        default_display: "300",
        app_specific_only: false,
    },
    SettingSpec {
        key: "paste_shortcut",
        label: "Custom Paste Shortcut",
        description: "Override the shortcut used to paste expansions (for example CTRL+SHIFT+V in terminals).",
        category: SettingCategory::InjectionAndClipboard,
        kind: SettingKind::OptionalString {
            placeholder: "e.g. CTRL+SHIFT+V",
        },
        default_display: "OS default",
        app_specific_only: false,
    },
    SettingSpec {
        key: "inject_delay",
        label: "Inject Delay (ms)",
        description: "Optional delay in milliseconds between text injection events if characters are dropped.",
        category: SettingCategory::InjectionAndClipboard,
        kind: SettingKind::OptionalInt,
        default_display: "unset",
        app_specific_only: false,
    },
    SettingSpec {
        key: "key_delay",
        label: "Key Delay (ms)",
        description: "Optional delay in milliseconds between key events if trigger backspaces are missed.",
        category: SettingCategory::InjectionAndClipboard,
        kind: SettingKind::OptionalInt,
        default_display: "unset",
        app_specific_only: false,
    },
    // Search & Shortcuts
    SettingSpec {
        key: "search_shortcut",
        label: "Search Bar Shortcut",
        description: "Global hotkey that opens the Espanso Search UI (set to 'off' to disable).",
        category: SettingCategory::SearchAndShortcuts,
        kind: SettingKind::OptionalString {
            placeholder: "e.g. ALT+SPACE or off",
        },
        default_display: "ALT+SPACE",
        app_specific_only: false,
    },
    SettingSpec {
        key: "search_trigger",
        label: "Search Bar Trigger",
        description: "Optional typed trigger string that opens the Espanso Search UI.",
        category: SettingCategory::SearchAndShortcuts,
        kind: SettingKind::OptionalString {
            placeholder: "e.g. :search",
        },
        default_display: "unset",
        app_specific_only: false,
    },
    SettingSpec {
        key: "word_separators",
        label: "Word Separators",
        description: "JSON/YAML array of characters that mark word boundaries for word triggers.",
        category: SettingCategory::SearchAndShortcuts,
        kind: SettingKind::StringList {
            placeholder: r#"e.g. [" ", ",", ".", ";", ":", "!", "?"]"#,
            flow_json: true,
        },
        default_display: "22 standard separators",
        app_specific_only: false,
    },
    // App Matching (App-Specific Profiles only)
    SettingSpec {
        key: "filter_title",
        label: "Window Title Regex",
        description: "Regular expression matched against the focused window title.",
        category: SettingCategory::AppMatching,
        kind: SettingKind::OptionalString {
            placeholder: "e.g. Visual Studio Code",
        },
        default_display: "any title",
        app_specific_only: true,
    },
    SettingSpec {
        key: "filter_class",
        label: "Window Class Regex",
        description: "Regular expression matched against the focused window class or app identifier.",
        category: SettingCategory::AppMatching,
        kind: SettingKind::OptionalString {
            placeholder: "e.g. Code",
        },
        default_display: "any class",
        app_specific_only: true,
    },
    SettingSpec {
        key: "filter_exec",
        label: "Executable Path Regex",
        description: "Regular expression matched against the focused application executable path.",
        category: SettingCategory::AppMatching,
        kind: SettingKind::OptionalString {
            placeholder: "e.g. /usr/bin/alacritty",
        },
        default_display: "any executable",
        app_specific_only: true,
    },
    SettingSpec {
        key: "filter_os",
        label: "Operating System Filter",
        description: "Restrict this app profile to a specific operating system.",
        category: SettingCategory::AppMatching,
        kind: SettingKind::Enum {
            options: FILTER_OS_OPTIONS,
            default_yaml: "",
        },
        default_display: "Any OS",
        app_specific_only: true,
    },
    SettingSpec {
        key: "use_standard_includes",
        label: "Use Standard Match Includes",
        description: "Include the standard match/*.yml files in addition to custom includes.",
        category: SettingCategory::AppMatching,
        kind: SettingKind::Bool { default: true },
        default_display: "true",
        app_specific_only: true,
    },
    SettingSpec {
        key: "extra_includes",
        label: "Extra Include Globs",
        description: "Comma-separated relative glob patterns for additional match files to load in this profile.",
        category: SettingCategory::AppMatching,
        kind: SettingKind::StringList {
            placeholder: "e.g. ../match/vscode.yml",
            flow_json: false,
        },
        default_display: "none",
        app_specific_only: true,
    },
    SettingSpec {
        key: "extra_excludes",
        label: "Extra Exclude Globs",
        description: "Comma-separated relative glob patterns for match files to exclude in this profile.",
        category: SettingCategory::AppMatching,
        kind: SettingKind::StringList {
            placeholder: "e.g. ../match/base.yml",
            flow_json: false,
        },
        default_display: "none",
        app_specific_only: true,
    },
    // Platform & Advanced
    SettingSpec {
        key: "apply_patch",
        label: "Apply Built-in App Patches",
        description: "Apply Espanso's built-in compatibility patches for known applications.",
        category: SettingCategory::PlatformAndAdvanced,
        kind: SettingKind::Bool { default: true },
        default_display: "true",
        app_specific_only: false,
    },
    SettingSpec {
        key: "disable_x11_fast_inject",
        label: "Disable X11 Fast Inject",
        description: "Use XTestFakeKeyEvent instead of XSendEvent on Linux X11 when applications reject synthetic events.",
        category: SettingCategory::PlatformAndAdvanced,
        kind: SettingKind::Bool { default: false },
        default_display: "false",
        app_specific_only: false,
    },
    SettingSpec {
        key: "evdev_modifier_delay",
        label: "evdev Modifier Delay (ms)",
        description: "Extra delay in milliseconds when injecting modifier keys on Wayland/evdev.",
        category: SettingCategory::PlatformAndAdvanced,
        kind: SettingKind::OptionalInt,
        default_display: "unset",
        app_specific_only: false,
    },
    SettingSpec {
        key: "x11_use_xclip_backend",
        label: "Use xclip Clipboard Backend (X11)",
        description: "Use the external xclip command instead of Espanso's built-in X11 clipboard module.",
        category: SettingCategory::PlatformAndAdvanced,
        kind: SettingKind::Bool { default: false },
        default_display: "false",
        app_specific_only: false,
    },
    SettingSpec {
        key: "win32_exclude_orphan_events",
        label: "Exclude Win32 Orphan Events",
        description: "Ignore keyboard events without an explicit HID device source on Windows.",
        category: SettingCategory::PlatformAndAdvanced,
        kind: SettingKind::Bool { default: true },
        default_display: "true",
        app_specific_only: false,
    },
    SettingSpec {
        key: "win32_keyboard_layout_cache_interval",
        label: "Win32 Layout Cache Interval (ms)",
        description: "Maximum time in milliseconds to cache the active Windows keyboard layout.",
        category: SettingCategory::PlatformAndAdvanced,
        kind: SettingKind::Int {
            default: 2000,
            signed: true,
        },
        default_display: "2000",
        app_specific_only: false,
    },
    SettingSpec {
        key: "keyboard_layout",
        label: "Wayland RMLVO Keyboard Layout",
        description: "Nested mapping (rules, model, layout, variant, options) overriding Wayland keyboard detection. Edit in Raw YAML.",
        category: SettingCategory::PlatformAndAdvanced,
        kind: SettingKind::RawNote,
        default_display: "auto-detected",
        app_specific_only: false,
    },
    SettingSpec {
        key: "max_form_width",
        label: "Max Form Width (px)",
        description: "Maximum width in pixels for Espanso form dialog windows.",
        category: SettingCategory::PlatformAndAdvanced,
        kind: SettingKind::Int {
            default: 700,
            signed: false,
        },
        default_display: "700",
        app_specific_only: false,
    },
    SettingSpec {
        key: "max_form_height",
        label: "Max Form Height (px)",
        description: "Maximum height in pixels for Espanso form dialog windows.",
        category: SettingCategory::PlatformAndAdvanced,
        kind: SettingKind::Int {
            default: 500,
            signed: false,
        },
        default_display: "500",
        app_specific_only: false,
    },
    SettingSpec {
        key: "max_regex_buffer_size",
        label: "Max Regex Buffer Size",
        description: "Maximum number of recently typed characters retained for regex trigger matching.",
        category: SettingCategory::PlatformAndAdvanced,
        kind: SettingKind::Int {
            default: 30,
            signed: false,
        },
        default_display: "30",
        app_specific_only: false,
    },
];

#[must_use]
pub fn find_setting(key: &str) -> Option<&'static SettingSpec> {
    SETTINGS_SCHEMA.iter().find(|spec| spec.key == key)
}

#[must_use]
pub fn match_enum_option(options: &'static [EnumOption], raw: &str) -> Option<EnumOption> {
    let trimmed = raw.trim();
    options
        .iter()
        .copied()
        .find(|opt| opt.yaml_value.eq_ignore_ascii_case(trimmed))
        .or_else(|| match trimmed.to_ascii_lowercase().as_str() {
            "cmd" => options.iter().copied().find(|opt| opt.yaml_value == "META"),
            "left_cmd" => options
                .iter()
                .copied()
                .find(|opt| opt.yaml_value == "LEFT_META"),
            "right_cmd" => options
                .iter()
                .copied()
                .find(|opt| opt.yaml_value == "RIGHT_META"),
            _ => None,
        })
}
