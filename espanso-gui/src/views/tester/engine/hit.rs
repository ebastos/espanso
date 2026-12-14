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

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};

use espanso_config::config::Config;
use espanso_config::matches::{Match, MatchEffect};
use espanso_match::MatchResult;
use espanso_render::{Context, RenderResult};

use super::provenance::format_source_hint;
use super::render::{
    compute_injection_mode, extract_cursor_hint, render_text_effect, resolve_image_path,
};
use super::TestMatchHit;

#[allow(clippy::too_many_arguments)]
pub(crate) fn evaluate_match_hit(
    config_dir: &Path,
    packages_dir: &Path,
    config: &dyn Config,
    render_context: &Context<'_>,
    matched: &Match,
    result: &MatchResult<i32>,
    file_index: &BTreeMap<String, String>,
    run_unsafe_vars: bool,
) -> TestMatchHit {
    let source_hint = format_source_hint(matched, file_index);

    match &matched.effect {
        MatchEffect::Image(img) => {
            let resolved_path = resolve_image_path(config_dir, &img.path);
            let mut render_warnings = Vec::new();
            if !Path::new(&resolved_path).exists() {
                render_warnings.push(format!("Image file not found at: {resolved_path}"));
            }

            TestMatchHit {
                trigger_matched: result.trigger.clone(),
                match_label: matched.label.clone(),
                source_hint,
                raw_replace: img.path.clone(),
                rendered_output: format!("[Image: {resolved_path}]"),
                cursor_offset: None,
                injection_mode: "Clipboard (Image)".to_string(),
                has_unsafe_vars: false,
                has_form_vars: false,
                render_warnings,
                image_path: Some(resolved_path),
            }
        }
        MatchEffect::Text(text_effect) => {
            let runtime_unsafe = AtomicBool::new(false);
            let runtime_form = AtomicBool::new(false);
            let mut render_warnings = Vec::new();

            let rendered_res = render_text_effect(
                config_dir,
                packages_dir,
                matched,
                text_effect,
                result,
                render_context,
                run_unsafe_vars,
                &runtime_unsafe,
                &runtime_form,
            );

            let (rendered_with_sep, cursor_offset) = match rendered_res {
                RenderResult::Success(mut body) => {
                    if let Some(right_sep) = &result.right_separator {
                        body.push_str(right_sep);
                    }
                    extract_cursor_hint(&body)
                }
                RenderResult::Aborted => {
                    render_warnings.push("Rendering was aborted by an extension.".to_string());
                    (text_effect.replace.clone(), None)
                }
                RenderResult::Error(err) => {
                    render_warnings.push(format!("Render error: {err}"));
                    (text_effect.replace.clone(), None)
                }
            };

            let injection_mode = compute_injection_mode(
                &text_effect.format,
                text_effect.force_mode.as_ref(),
                config.backend(),
                config.clipboard_threshold(),
                &rendered_with_sep,
            );

            TestMatchHit {
                trigger_matched: result.trigger.clone(),
                match_label: matched.label.clone(),
                source_hint,
                raw_replace: text_effect.replace.clone(),
                rendered_output: rendered_with_sep,
                cursor_offset,
                injection_mode,
                has_unsafe_vars: runtime_unsafe.load(Ordering::Relaxed),
                has_form_vars: runtime_form.load(Ordering::Relaxed),
                render_warnings,
                image_path: None,
            }
        }
        MatchEffect::None => TestMatchHit {
            trigger_matched: result.trigger.clone(),
            match_label: matched.label.clone(),
            source_hint,
            raw_replace: String::new(),
            rendered_output: String::new(),
            cursor_offset: None,
            injection_mode: "None".to_string(),
            has_unsafe_vars: false,
            has_form_vars: false,
            render_warnings: vec!["Match has no configured replacement effect.".to_string()],
            image_path: None,
        },
    }
}
