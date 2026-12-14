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

pub mod editor;
mod editor_sections;
pub mod editor_view;
mod items;
mod ops;
pub mod state;
#[cfg(test)]
mod tests;
mod types;
pub mod view;

use iced::{Element, Theme};

use crate::views::common::ViewAction;

pub type MatchesAction = ViewAction;

pub use state::{update, MatchesMessage, MatchesState};

#[must_use]
pub fn view<'a>(state: &'a MatchesState, theme: &Theme) -> Element<'a, MatchesMessage> {
    view::view(state, theme)
}
