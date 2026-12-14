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

use std::collections::HashMap;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};

use espanso_config::config::Backend;
use espanso_config::matches::{
    Match, MatchCause, MatchEffect, TextEffect, TextFormat, TextInjectMode, UpperCasingStyle,
};
use espanso_match::MatchResult;
use espanso_render::extension::choice::{
    Choice, ChoiceExtension, ChoiceSelector, ChoiceSelectorResult,
};
use espanso_render::extension::clipboard::{ClipboardExtension, ClipboardProvider};
use espanso_render::extension::date::{DateExtension, DefaultLocaleProvider};
use espanso_render::extension::echo::EchoExtension;
use espanso_render::extension::form::{FormExtension, FormProvider, FormProviderResult};
use espanso_render::extension::random::RandomExtension;
use espanso_render::extension::script::ScriptExtension;
use espanso_render::extension::shell::ShellExtension;
use espanso_render::{
    CasingStyle, Context, Extension, ExtensionOutput, ExtensionResult, Number, Params,
    RenderOptions, RenderResult, Renderer, Scope, Template, Value, Variable,
};

/// Renders a matched `TextEffect`, tracking whether unsafe or form variables were invoked.
#[allow(clippy::too_many_arguments)]
pub(crate) fn render_text_effect(
    config_dir: &Path,
    packages_dir: &Path,
    matched: &Match,
    text_effect: &TextEffect,
    result: &MatchResult<i32>,
    render_context: &Context<'_>,
    run_unsafe_vars: bool,
    runtime_unsafe: &AtomicBool,
    runtime_form: &AtomicBool,
) -> RenderResult {
    let mut template = Template {
        ids: match &matched.cause {
            MatchCause::Trigger(cause) => cause.triggers.clone(),
            MatchCause::Regex(_) | MatchCause::None => Vec::new(),
        },
        body: text_effect.replace.clone(),
        vars: text_effect.vars.iter().cloned().map(convert_var).collect(),
    };

    // Augment with regex capture group variables (or any trigger vars), matching RendererAdapter.
    for (name, value) in &result.vars {
        let mut params = Params::new();
        params.insert("echo".to_string(), Value::String(value.clone()));
        template.vars.insert(
            0,
            Variable {
                name: name.clone(),
                var_type: "echo".to_string(),
                params,
                inject_vars: false,
                ..Default::default()
            },
        );
    }

    let options = RenderOptions {
        casing_style: calculate_match_casing(matched, &result.trigger),
    };

    let clipboard_provider = StubClipboardProvider;
    let clipboard_extension = ClipboardExtension::new(&clipboard_provider);
    let locale_provider = DefaultLocaleProvider::new();
    let date_extension = DateExtension::new(&locale_provider);
    let echo_extension = EchoExtension::new();
    let random_extension = RandomExtension::new();
    let form_provider = StubFormProvider { used: runtime_form };
    let form_extension = FormExtension::new(&form_provider);
    let choice_selector = StubChoiceSelector;
    let choice_extension = ChoiceExtension::new(&choice_selector);

    if run_unsafe_vars {
        let home_dir = dirs::home_dir().unwrap_or_else(|| config_dir.to_path_buf());
        let shell_extension = ObservingExtension {
            inner: ShellExtension::new(config_dir),
            triggered: runtime_unsafe,
        };
        let script_extension = ObservingExtension {
            inner: ScriptExtension::new(config_dir, &home_dir, packages_dir),
            triggered: runtime_unsafe,
        };

        let renderer = espanso_render::create(vec![
            &clipboard_extension,
            &date_extension,
            &echo_extension,
            &random_extension,
            &form_extension,
            &choice_extension,
            &shell_extension,
            &script_extension,
        ]);
        renderer.render(&template, render_context, &options)
    } else {
        let shell_guard = UnsafeVarGuardExtension {
            var_type: "shell",
            triggered: runtime_unsafe,
        };
        let script_guard = UnsafeVarGuardExtension {
            var_type: "script",
            triggered: runtime_unsafe,
        };

        let renderer = espanso_render::create(vec![
            &clipboard_extension,
            &date_extension,
            &echo_extension,
            &random_extension,
            &form_extension,
            &choice_extension,
            &shell_guard,
            &script_guard,
        ]);
        renderer.render(&template, render_context, &options)
    }
}

/// Converts a config `Match` into an `espanso_render::Template`.
pub(crate) fn convert_to_template(m: &Match) -> Option<Template> {
    let MatchEffect::Text(text_effect) = &m.effect else {
        return None;
    };

    let ids = if let MatchCause::Trigger(cause) = &m.cause {
        cause.triggers.clone()
    } else {
        Vec::new()
    };

    Some(Template {
        ids,
        body: text_effect.replace.clone(),
        vars: text_effect.vars.iter().cloned().map(convert_var).collect(),
    })
}

/// Converts a config `Variable` into an `espanso_render::Variable`.
pub(crate) fn convert_var(var: espanso_config::matches::Variable) -> Variable {
    Variable {
        name: var.name,
        var_type: var.var_type,
        params: convert_params(var.params),
        inject_vars: var.inject_vars,
        depends_on: var.depends_on,
    }
}

fn convert_params(params: espanso_config::matches::Params) -> Params {
    params
        .into_iter()
        .map(|(k, v)| (k, convert_value(v)))
        .collect()
}

fn convert_value(value: espanso_config::matches::Value) -> Value {
    match value {
        espanso_config::matches::Value::Null => Value::Null,
        espanso_config::matches::Value::Bool(v) => Value::Bool(v),
        espanso_config::matches::Value::Number(n) => match n {
            espanso_config::matches::Number::Integer(i) => Value::Number(Number::Integer(i)),
            espanso_config::matches::Number::Float(f) => {
                Value::Number(Number::Float(f.into_inner()))
            }
        },
        espanso_config::matches::Value::String(s) => Value::String(s),
        espanso_config::matches::Value::Array(items) => {
            Value::Array(items.into_iter().map(convert_value).collect())
        }
        espanso_config::matches::Value::Object(map) => Value::Object(convert_params(map)),
    }
}

/// Mirrors `RendererAdapter`'s casing propagation logic for matched triggers.
pub(crate) fn calculate_match_casing(matched: &Match, trigger: &str) -> CasingStyle {
    let MatchCause::Trigger(cause) = &matched.cause else {
        return CasingStyle::None;
    };
    if !cause.propagate_case {
        return CasingStyle::None;
    }

    let mut first_alpha = None;
    let mut second_alpha = None;
    for ch in trigger.chars() {
        if ch.is_alphabetic() {
            if first_alpha.is_none() {
                first_alpha = Some(ch);
            } else if second_alpha.is_none() {
                second_alpha = Some(ch);
            } else {
                break;
            }
        }
    }

    match (first_alpha, second_alpha) {
        (Some(first), Some(second)) if first.is_uppercase() => {
            if second.is_uppercase() {
                CasingStyle::Uppercase
            } else {
                match cause.uppercase_style {
                    UpperCasingStyle::CapitalizeWords => CasingStyle::CapitalizeWords,
                    UpperCasingStyle::Uppercase | UpperCasingStyle::Capitalize => {
                        CasingStyle::Capitalize
                    }
                }
            }
        }
        (Some(first), None) if first.is_uppercase() => match cause.uppercase_style {
            UpperCasingStyle::Capitalize => CasingStyle::Capitalize,
            UpperCasingStyle::CapitalizeWords => CasingStyle::CapitalizeWords,
            UpperCasingStyle::Uppercase => CasingStyle::Uppercase,
        },
        _ => CasingStyle::None,
    }
}

/// Determines the effective injection mode label for a rendered text match.
pub(crate) fn compute_injection_mode(
    format: &TextFormat,
    force_mode: Option<&TextInjectMode>,
    backend: Backend,
    clipboard_threshold: usize,
    rendered_output: &str,
) -> String {
    match format {
        TextFormat::Markdown => return "Clipboard (Markdown/HTML)".to_string(),
        TextFormat::Html => return "Clipboard (HTML)".to_string(),
        TextFormat::Plain => {}
    }

    if let Some(mode) = force_mode {
        return match mode {
            TextInjectMode::Keys => "Keys".to_string(),
            TextInjectMode::Clipboard => "Clipboard".to_string(),
        };
    }

    match backend {
        Backend::Inject => "Keys".to_string(),
        Backend::Clipboard => "Clipboard".to_string(),
        Backend::Auto => {
            if rendered_output.chars().count() > clipboard_threshold
                || (cfg!(target_os = "linux") && !rendered_output.is_ascii())
            {
                "Clipboard".to_string()
            } else {
                "Keys".to_string()
            }
        }
    }
}

/// Strips all `$|$` cursor markers and returns the char offset of the first marker.
pub(crate) fn extract_cursor_hint(body: &str) -> (String, Option<usize>) {
    if let Some(byte_idx) = body.find("$|$") {
        let char_offset = body[..byte_idx].chars().count();
        (body.replace("$|$", ""), Some(char_offset))
    } else {
        (body.to_string(), None)
    }
}

/// Resolves `$CONFIG` and platform path separators for image match previews.
pub(crate) fn resolve_image_path(config_dir: &Path, raw_path: &str) -> String {
    let path = if cfg!(target_os = "windows") {
        raw_path.replace('/', "\\")
    } else {
        raw_path.to_string()
    };

    if path.contains("$CONFIG") {
        let canonical = config_dir
            .canonicalize()
            .unwrap_or_else(|_| config_dir.to_path_buf());
        path.replace("$CONFIG", &canonical.to_string_lossy())
    } else {
        path
    }
}

/// Wraps an unsafe extension to record whether `espanso-render` actually evaluated it.
struct ObservingExtension<'a, E> {
    inner: E,
    triggered: &'a AtomicBool,
}

impl<E: Extension> Extension for ObservingExtension<'_, E> {
    fn name(&self) -> &str {
        self.inner.name()
    }

    fn calculate(&self, context: &Context, scope: &Scope, params: &Params) -> ExtensionResult {
        self.triggered.store(true, Ordering::Relaxed);
        self.inner.calculate(context, scope, params)
    }
}

/// Safe non-spawning guard extension replacing `shell` / `script` in live preview.
struct UnsafeVarGuardExtension<'a> {
    var_type: &'static str,
    triggered: &'a AtomicBool,
}

impl Extension for UnsafeVarGuardExtension<'_> {
    fn name(&self) -> &str {
        self.var_type
    }

    fn calculate(&self, _: &Context, _: &Scope, _: &Params) -> ExtensionResult {
        self.triggered.store(true, Ordering::Relaxed);
        ExtensionResult::Success(ExtensionOutput::Single(format!(
            "[{} blocked: click \"Run unsafe vars\" to evaluate]",
            self.var_type
        )))
    }
}

struct StubClipboardProvider;

impl ClipboardProvider for StubClipboardProvider {
    fn get_text(&self) -> Option<String> {
        Some("[clipboard]".to_string())
    }
}

struct StubFormProvider<'a> {
    used: &'a AtomicBool,
}

impl FormProvider for StubFormProvider<'_> {
    fn show(&self, layout: &str, fields: &Params, _options: &Params) -> FormProviderResult {
        self.used.store(true, Ordering::Relaxed);
        let mut values = HashMap::new();

        for key in fields.keys() {
            values.insert(key.clone(), format!("[form: {key}]"));
        }

        let mut rest = layout;
        while let Some(start) = rest.find("[[") {
            let after_open = &rest[start + 2..];
            if let Some(end) = after_open.find("]]") {
                let inner = after_open[..end].trim();
                let field_name = inner.split('.').next().unwrap_or("").trim();
                if !field_name.is_empty()
                    && field_name
                        .chars()
                        .all(|ch| ch.is_ascii_alphanumeric() || ch == '_')
                {
                    values
                        .entry(field_name.to_string())
                        .or_insert_with(|| format!("[form: {field_name}]"));
                }
                rest = &after_open[end + 2..];
            } else {
                break;
            }
        }

        FormProviderResult::Success(values)
    }
}

struct StubChoiceSelector;

impl ChoiceSelector for StubChoiceSelector {
    fn show(&self, choices: &[Choice]) -> ChoiceSelectorResult {
        if let Some(first) = choices.first() {
            ChoiceSelectorResult::Success(format!("[choice: {}]", first.label))
        } else {
            ChoiceSelectorResult::Success("[choice]".to_string())
        }
    }
}
