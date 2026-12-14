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

use iced::border;
use iced::theme::{Mode, Palette};
use iced::widget::{button, container, pick_list, rule, text_editor, text_input};
use iced::{Background, Border, Color, Shadow, Theme, Vector};

/// Espanso signature teal accent (`#00AB91`).
pub const ACCENT: Color = Color::from_rgb(0.0, 0.671, 0.569);
pub const ACCENT_HOVER: Color = Color::from_rgb(0.0, 0.584, 0.494);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ThemePreference {
    #[default]
    System,
    Light,
    Dark,
}

impl ThemePreference {
    #[must_use]
    pub const fn next(self) -> Self {
        match self {
            Self::System => Self::Light,
            Self::Light => Self::Dark,
            Self::Dark => Self::System,
        }
    }

    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::System => "Auto",
            Self::Light => "Light",
            Self::Dark => "Dark",
        }
    }

    #[must_use]
    pub fn is_dark(self, system_mode: Mode) -> bool {
        match self {
            Self::System => system_mode == Mode::Dark,
            Self::Light => false,
            Self::Dark => true,
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct EspansoColors {
    pub sidebar_bg: Color,
    pub canvas_bg: Color,
    pub card_bg: Color,
    pub card_selected_bg: Color,
    pub surface_alt: Color,
    pub input_bg: Color,
    pub chip_bg: Color,
    pub border_subtle: Color,
    pub border_strong: Color,
    pub accent: Color,
    pub accent_hover: Color,
    pub accent_soft: Color,
    pub text_primary: Color,
    pub text_secondary: Color,
    pub text_muted: Color,
    pub text_on_accent: Color,
    pub success: Color,
    pub success_soft: Color,
    pub warning: Color,
    pub warning_soft: Color,
    pub danger: Color,
    pub danger_soft: Color,
}

impl EspansoColors {
    pub const LIGHT: Self = Self {
        sidebar_bg: Color::from_rgb(0.953, 0.961, 0.973),
        canvas_bg: Color::from_rgb(0.973, 0.980, 0.988),
        card_bg: Color::WHITE,
        card_selected_bg: Color::from_rgb(0.925, 0.992, 0.976),
        surface_alt: Color::from_rgb(0.945, 0.961, 0.976),
        input_bg: Color::WHITE,
        chip_bg: Color::from_rgb(0.929, 0.949, 0.969),
        border_subtle: Color::from_rgb(0.886, 0.910, 0.941),
        border_strong: Color::from_rgb(0.796, 0.835, 0.882),
        accent: ACCENT,
        accent_hover: ACCENT_HOVER,
        accent_soft: Color::from_rgba(0.0, 0.671, 0.569, 0.12),
        text_primary: Color::from_rgb(0.059, 0.090, 0.165),
        text_secondary: Color::from_rgb(0.278, 0.333, 0.412),
        text_muted: Color::from_rgb(0.392, 0.455, 0.545),
        text_on_accent: Color::WHITE,
        success: Color::from_rgb(0.016, 0.471, 0.341),
        success_soft: Color::from_rgba(0.063, 0.725, 0.506, 0.14),
        warning: Color::from_rgb(0.706, 0.325, 0.035),
        warning_soft: Color::from_rgba(0.961, 0.620, 0.043, 0.16),
        danger: Color::from_rgb(0.863, 0.149, 0.149),
        danger_soft: Color::from_rgba(0.937, 0.267, 0.267, 0.14),
    };

    pub const DARK: Self = Self {
        sidebar_bg: Color::from_rgb(0.078, 0.094, 0.122),
        canvas_bg: Color::from_rgb(0.102, 0.122, 0.157),
        card_bg: Color::from_rgb(0.133, 0.157, 0.204),
        card_selected_bg: Color::from_rgb(0.102, 0.200, 0.200),
        surface_alt: Color::from_rgb(0.161, 0.188, 0.243),
        input_bg: Color::from_rgb(0.090, 0.110, 0.141),
        chip_bg: Color::from_rgb(0.169, 0.200, 0.259),
        border_subtle: Color::from_rgb(0.180, 0.216, 0.282),
        border_strong: Color::from_rgb(0.247, 0.294, 0.380),
        accent: ACCENT,
        accent_hover: ACCENT_HOVER,
        accent_soft: Color::from_rgba(0.0, 0.671, 0.569, 0.18),
        text_primary: Color::from_rgb(0.945, 0.961, 0.976),
        text_secondary: Color::from_rgb(0.796, 0.835, 0.882),
        text_muted: Color::from_rgb(0.580, 0.639, 0.722),
        text_on_accent: Color::WHITE,
        success: Color::from_rgb(0.204, 0.827, 0.600),
        success_soft: Color::from_rgba(0.063, 0.725, 0.506, 0.18),
        warning: Color::from_rgb(0.984, 0.749, 0.141),
        warning_soft: Color::from_rgba(0.961, 0.620, 0.043, 0.18),
        danger: Color::from_rgb(0.973, 0.443, 0.443),
        danger_soft: Color::from_rgba(0.937, 0.267, 0.267, 0.18),
    };

    #[must_use]
    pub const fn for_mode(is_dark: bool) -> Self {
        if is_dark {
            Self::DARK
        } else {
            Self::LIGHT
        }
    }

    #[must_use]
    pub fn from_theme(theme: &Theme) -> Self {
        Self::for_mode(theme.extended_palette().is_dark)
    }
}

#[must_use]
pub fn build_theme(preference: ThemePreference, system_mode: Mode) -> Theme {
    let dark = preference.is_dark(system_mode);
    let colors = EspansoColors::for_mode(dark);

    let palette = Palette {
        background: colors.canvas_bg,
        text: colors.text_primary,
        primary: colors.accent,
        success: colors.success,
        warning: colors.warning,
        danger: colors.danger,
    };

    if dark {
        Theme::custom("Espanso Dark", palette)
    } else {
        Theme::custom("Espanso Light", palette)
    }
}

pub fn sidebar_container(theme: &Theme) -> container::Style {
    let c = EspansoColors::from_theme(theme);
    container::Style {
        background: Some(Background::Color(c.sidebar_bg)),
        text_color: Some(c.text_primary),
        border: Border {
            color: c.border_subtle,
            width: 0.0,
            radius: border::Radius::default(),
        },
        shadow: Shadow::default(),
        snap: true,
    }
}

pub fn topbar_container(theme: &Theme) -> container::Style {
    let c = EspansoColors::from_theme(theme);
    container::Style {
        background: Some(Background::Color(c.card_bg)),
        text_color: Some(c.text_primary),
        border: Border {
            color: c.border_subtle,
            width: 0.0,
            radius: border::Radius::default(),
        },
        shadow: Shadow::default(),
        snap: true,
    }
}

pub fn card_container(theme: &Theme) -> container::Style {
    let c = EspansoColors::from_theme(theme);
    container::Style {
        background: Some(Background::Color(c.card_bg)),
        text_color: Some(c.text_primary),
        border: Border {
            color: c.border_subtle,
            width: 1.0,
            radius: 10.0.into(),
        },
        shadow: Shadow {
            color: Color::from_rgba(0.0, 0.0, 0.0, 0.04),
            offset: Vector::new(0.0, 1.0),
            blur_radius: 4.0,
        },
        snap: true,
    }
}

pub fn subtle_panel_container(theme: &Theme) -> container::Style {
    let c = EspansoColors::from_theme(theme);
    container::Style {
        background: Some(Background::Color(c.surface_alt)),
        text_color: Some(c.text_primary),
        border: Border {
            color: c.border_subtle,
            width: 1.0,
            radius: 8.0.into(),
        },
        shadow: Shadow::default(),
        snap: true,
    }
}

pub fn chip_container(theme: &Theme) -> container::Style {
    let c = EspansoColors::from_theme(theme);
    container::Style {
        background: Some(Background::Color(c.chip_bg)),
        text_color: Some(c.text_primary),
        border: Border {
            color: c.border_subtle,
            width: 1.0,
            radius: 6.0.into(),
        },
        shadow: Shadow::default(),
        snap: true,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BadgeTone {
    Neutral,
    Accent,
    Success,
    Warning,
    Danger,
}

impl BadgeTone {
    #[must_use]
    pub const fn colors(self, c: &EspansoColors) -> (Color, Color, Color) {
        match self {
            Self::Neutral => (c.chip_bg, c.text_secondary, c.border_subtle),
            Self::Accent => (c.accent_soft, c.accent, c.accent),
            Self::Success => (c.success_soft, c.success, c.success),
            Self::Warning => (c.warning_soft, c.warning, c.warning),
            Self::Danger => (c.danger_soft, c.danger, c.danger),
        }
    }
}

fn tinted_container(bg: Color, fg: Color, border_color: Color, radius: f32) -> container::Style {
    container::Style {
        background: Some(Background::Color(bg)),
        text_color: Some(fg),
        border: Border {
            color: border_color,
            width: 1.0,
            radius: radius.into(),
        },
        shadow: Shadow::default(),
        snap: true,
    }
}

pub fn badge_container(
    bg: Color,
    fg: Color,
    border_color: Color,
) -> impl Fn(&Theme) -> container::Style {
    move |_theme: &Theme| tinted_container(bg, fg, border_color, 999.0)
}

pub fn banner_container(tone: BadgeTone) -> impl Fn(&Theme) -> container::Style {
    move |theme: &Theme| {
        let c = EspansoColors::from_theme(theme);
        let (bg, fg, border_color) = tone.colors(&c);
        tinted_container(bg, fg, border_color, 8.0)
    }
}

pub fn dot_container(color: Color) -> impl Fn(&Theme) -> container::Style {
    move |_theme: &Theme| container::Style {
        background: Some(Background::Color(color)),
        text_color: None,
        border: Border {
            color: Color::TRANSPARENT,
            width: 0.0,
            radius: 999.0.into(),
        },
        shadow: Shadow::default(),
        snap: true,
    }
}

pub fn primary_button(theme: &Theme, status: button::Status) -> button::Style {
    let c = EspansoColors::from_theme(theme);
    let bg = match status {
        button::Status::Hovered | button::Status::Pressed => c.accent_hover,
        button::Status::Disabled => c.border_strong,
        button::Status::Active => c.accent,
    };
    let text_color = if matches!(status, button::Status::Disabled) {
        c.text_muted
    } else {
        c.text_on_accent
    };
    button::Style {
        background: Some(Background::Color(bg)),
        text_color,
        border: Border {
            color: Color::TRANSPARENT,
            width: 0.0,
            radius: 8.0.into(),
        },
        shadow: Shadow::default(),
        snap: true,
    }
}

pub fn secondary_button(theme: &Theme, status: button::Status) -> button::Style {
    let c = EspansoColors::from_theme(theme);
    let bg = match status {
        button::Status::Hovered | button::Status::Pressed => c.chip_bg,
        button::Status::Disabled => c.surface_alt,
        button::Status::Active => c.card_bg,
    };
    let text_color = if matches!(status, button::Status::Disabled) {
        c.text_muted
    } else {
        c.text_primary
    };
    button::Style {
        background: Some(Background::Color(bg)),
        text_color,
        border: Border {
            color: c.border_strong,
            width: 1.0,
            radius: 8.0.into(),
        },
        shadow: Shadow::default(),
        snap: true,
    }
}

pub fn danger_button(theme: &Theme, status: button::Status) -> button::Style {
    let c = EspansoColors::from_theme(theme);
    let (bg, text_color, border_color) = match status {
        button::Status::Hovered | button::Status::Pressed => (c.danger, Color::WHITE, c.danger),
        button::Status::Disabled => (c.surface_alt, c.text_muted, c.border_subtle),
        button::Status::Active => (c.danger_soft, c.danger, c.danger),
    };
    button::Style {
        background: Some(Background::Color(bg)),
        text_color,
        border: Border {
            color: border_color,
            width: 1.0,
            radius: 8.0.into(),
        },
        shadow: Shadow::default(),
        snap: true,
    }
}

pub fn pill_button(active: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |theme: &Theme, status: button::Status| {
        let c = EspansoColors::from_theme(theme);
        let (bg, text_color, border_color) = if active {
            (c.accent_soft, c.accent, c.accent)
        } else {
            match status {
                button::Status::Hovered | button::Status::Pressed => {
                    (c.chip_bg, c.text_primary, c.border_strong)
                }
                _ => (c.card_bg, c.text_secondary, c.border_subtle),
            }
        };
        button::Style {
            background: Some(Background::Color(bg)),
            text_color,
            border: Border {
                color: border_color,
                width: 1.0,
                radius: 8.0.into(),
            },
            shadow: Shadow::default(),
            snap: true,
        }
    }
}

pub fn nav_button(active: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |theme: &Theme, status: button::Status| {
        let c = EspansoColors::from_theme(theme);
        let (bg, text_color, border_color) = if active {
            (c.accent_soft, c.accent, c.accent)
        } else {
            match status {
                button::Status::Hovered | button::Status::Pressed => {
                    (c.chip_bg, c.text_primary, Color::TRANSPARENT)
                }
                _ => (Color::TRANSPARENT, c.text_secondary, Color::TRANSPARENT),
            }
        };
        button::Style {
            background: Some(Background::Color(bg)),
            text_color,
            border: Border {
                color: border_color,
                width: if active { 1.0 } else { 0.0 },
                radius: 8.0.into(),
            },
            shadow: Shadow::default(),
            snap: true,
        }
    }
}

pub fn selectable_card_button(selected: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |theme: &Theme, status: button::Status| {
        let c = EspansoColors::from_theme(theme);
        let (bg, border_color) = if selected {
            (c.card_selected_bg, c.accent)
        } else {
            match status {
                button::Status::Hovered | button::Status::Pressed => {
                    (c.surface_alt, c.border_strong)
                }
                _ => (c.card_bg, c.border_subtle),
            }
        };
        button::Style {
            background: Some(Background::Color(bg)),
            text_color: c.text_primary,
            border: Border {
                color: border_color,
                width: if selected { 1.5 } else { 1.0 },
                radius: 10.0.into(),
            },
            shadow: Shadow::default(),
            snap: true,
        }
    }
}

pub fn transparent_badge_button(
    bg: Color,
    fg: Color,
    border_color: Color,
) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_theme: &Theme, status: button::Status| {
        let a = match status {
            button::Status::Hovered if bg.a < 0.9 => (bg.a + 0.10).min(0.36),
            button::Status::Hovered => 0.85,
            button::Status::Pressed if bg.a < 0.9 => (bg.a + 0.16).min(0.45),
            button::Status::Pressed => 0.72,
            button::Status::Disabled => bg.a * 0.5,
            button::Status::Active => bg.a,
        };
        button::Style {
            background: Some(Background::Color(Color { a, ..bg })),
            text_color: fg,
            border: Border {
                color: border_color,
                width: 1.0,
                radius: 999.0.into(),
            },
            shadow: Shadow::default(),
            snap: true,
        }
    }
}

pub fn input_style(theme: &Theme, status: text_input::Status) -> text_input::Style {
    let c = EspansoColors::from_theme(theme);
    let border_color = match status {
        text_input::Status::Focused { .. } => c.accent,
        text_input::Status::Hovered => c.border_strong,
        text_input::Status::Active | text_input::Status::Disabled => c.border_subtle,
    };
    text_input::Style {
        background: Background::Color(c.input_bg),
        border: Border {
            color: border_color,
            width: if matches!(status, text_input::Status::Focused { .. }) {
                1.5
            } else {
                1.0
            },
            radius: 8.0.into(),
        },
        icon: c.text_muted,
        placeholder: c.text_muted,
        value: c.text_primary,
        selection: c.accent_soft,
    }
}

pub fn editor_style(theme: &Theme, status: text_editor::Status) -> text_editor::Style {
    let c = EspansoColors::from_theme(theme);
    let border_color = match status {
        text_editor::Status::Focused { .. } => c.accent,
        text_editor::Status::Hovered => c.border_strong,
        text_editor::Status::Active | text_editor::Status::Disabled => c.border_subtle,
    };
    text_editor::Style {
        background: Background::Color(c.input_bg),
        border: Border {
            color: border_color,
            width: if matches!(status, text_editor::Status::Focused { .. }) {
                1.5
            } else {
                1.0
            },
            radius: 8.0.into(),
        },
        placeholder: c.text_muted,
        value: c.text_primary,
        selection: c.accent_soft,
    }
}

pub fn picker_style(theme: &Theme, status: pick_list::Status) -> pick_list::Style {
    let c = EspansoColors::from_theme(theme);
    let border_color = match status {
        pick_list::Status::Opened { .. } => c.accent,
        pick_list::Status::Hovered => c.border_strong,
        pick_list::Status::Active => c.border_subtle,
    };
    pick_list::Style {
        text_color: c.text_primary,
        placeholder_color: c.text_muted,
        handle_color: c.text_secondary,
        background: Background::Color(c.input_bg),
        border: Border {
            color: border_color,
            width: 1.0,
            radius: 8.0.into(),
        },
    }
}

pub fn divider_style(theme: &Theme) -> rule::Style {
    let c = EspansoColors::from_theme(theme);
    rule::Style {
        color: c.border_subtle,
        radius: border::Radius::default(),
        fill_mode: rule::FillMode::Full,
        snap: true,
    }
}
