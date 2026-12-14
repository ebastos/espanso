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

use espanso_config::edit::YAMLVariable;
use espanso_config::util::parse_lenient;
use serde_norway::{Mapping, Number, Value};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CauseMode {
    #[default]
    Triggers,
    Regex,
}

impl CauseMode {
    pub const ALL: [Self; 2] = [Self::Triggers, Self::Regex];

    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Triggers => "Trigger(s)",
            Self::Regex => "Regex",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum EffectMode {
    #[default]
    PlainText,
    Markdown,
    Html,
    Image,
    Form,
}

impl EffectMode {
    pub const ALL: [Self; 5] = [
        Self::PlainText,
        Self::Markdown,
        Self::Html,
        Self::Image,
        Self::Form,
    ];

    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::PlainText => "Plain Text",
            Self::Markdown => "Markdown",
            Self::Html => "HTML",
            Self::Image => "Image",
            Self::Form => "Form",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum UppercaseStyleChoice {
    #[default]
    Default,
    Uppercase,
    Capitalize,
    CapitalizeWords,
}

impl UppercaseStyleChoice {
    pub const ALL: [Self; 4] = [
        Self::Default,
        Self::Uppercase,
        Self::Capitalize,
        Self::CapitalizeWords,
    ];

    #[must_use]
    pub fn from_yaml(value: Option<&str>) -> Self {
        match value.map(str::to_lowercase).as_deref() {
            Some("uppercase") => Self::Uppercase,
            Some("capitalize") => Self::Capitalize,
            Some("capitalize_words") => Self::CapitalizeWords,
            _ => Self::Default,
        }
    }

    #[must_use]
    pub fn to_yaml(self) -> Option<String> {
        match self {
            Self::Default => None,
            Self::Uppercase => Some("uppercase".to_string()),
            Self::Capitalize => Some("capitalize".to_string()),
            Self::CapitalizeWords => Some("capitalize_words".to_string()),
        }
    }
}

impl fmt::Display for UppercaseStyleChoice {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Default => "Default",
            Self::Uppercase => "Uppercase",
            Self::Capitalize => "Capitalize",
            Self::CapitalizeWords => "CapitalizeWords",
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ForceModeChoice {
    #[default]
    Auto,
    Keys,
    Clipboard,
}

impl ForceModeChoice {
    pub const ALL: [Self; 3] = [Self::Auto, Self::Keys, Self::Clipboard];

    #[must_use]
    pub fn from_yaml(force_mode: Option<&str>, force_clipboard: Option<bool>) -> Self {
        if force_clipboard == Some(true) {
            return Self::Clipboard;
        }
        match force_mode.map(str::to_lowercase).as_deref() {
            Some("keys") => Self::Keys,
            Some("clipboard") => Self::Clipboard,
            _ => Self::Auto,
        }
    }

    #[must_use]
    pub fn to_yaml(self) -> Option<String> {
        match self {
            Self::Auto => None,
            Self::Keys => Some("keys".to_string()),
            Self::Clipboard => Some("clipboard".to_string()),
        }
    }
}

impl fmt::Display for ForceModeChoice {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Auto => "Auto",
            Self::Keys => "Keys",
            Self::Clipboard => "Clipboard",
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VariableTypeChoice {
    Date,
    Echo,
    Shell,
    Script,
    Clipboard,
    Random,
    Form,
    Choice,
    Custom(String),
}

impl VariableTypeChoice {
    pub const STANDARD: [Self; 8] = [
        Self::Date,
        Self::Echo,
        Self::Shell,
        Self::Script,
        Self::Clipboard,
        Self::Random,
        Self::Form,
        Self::Choice,
    ];

    #[must_use]
    pub fn from_str(raw: &str) -> Self {
        match raw.trim().to_lowercase().as_str() {
            "date" => Self::Date,
            "echo" => Self::Echo,
            "shell" => Self::Shell,
            "script" => Self::Script,
            "clipboard" => Self::Clipboard,
            "random" => Self::Random,
            "form" => Self::Form,
            "choice" => Self::Choice,
            _ => Self::Custom(raw.trim().to_string()),
        }
    }

    #[must_use]
    pub fn as_yaml_type(&self) -> &str {
        match self {
            Self::Date => "date",
            Self::Echo => "echo",
            Self::Shell => "shell",
            Self::Script => "script",
            Self::Clipboard => "clipboard",
            Self::Random => "random",
            Self::Form => "form",
            Self::Choice => "choice",
            Self::Custom(s) => s.as_str(),
        }
    }

    #[must_use]
    pub fn default_params(&self) -> Vec<ParamEntry> {
        match self {
            Self::Date => vec![ParamEntry::new("format", "%Y-%m-%d")],
            Self::Echo => vec![ParamEntry::new("echo", "")],
            Self::Shell => vec![ParamEntry::new("cmd", "")],
            Self::Script => vec![ParamEntry::new("args", "[]")],
            Self::Random => vec![ParamEntry::new("choices", "[]")],
            Self::Choice => vec![ParamEntry::new("values", "[]")],
            Self::Form => vec![ParamEntry::new("layout", "")],
            Self::Clipboard | Self::Custom(_) => Vec::new(),
        }
    }
}

impl fmt::Display for VariableTypeChoice {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_yaml_type())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ParamEntry {
    pub key: String,
    pub value: String,
    pub original: Option<(String, Value)>,
}

impl ParamEntry {
    #[must_use]
    pub fn new(key: impl Into<String>, value: impl Into<String>) -> Self {
        Self {
            key: key.into(),
            value: value.into(),
            original: None,
        }
    }

    #[must_use]
    pub fn from_yaml(key: &Value, val: &Value) -> Self {
        let val_str = yaml_value_to_editable_string(val);
        Self {
            key: yaml_scalar_to_string(key),
            value: val_str.clone(),
            original: Some((val_str, val.clone())),
        }
    }

    #[must_use]
    pub fn to_yaml_value(&self) -> Value {
        if let Some((orig_str, orig_val)) = &self.original {
            if orig_str == &self.value {
                return orig_val.clone();
            }
        }
        editable_string_to_yaml_value(&self.value, self.original.as_ref().map(|(_, v)| v))
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct VariableDraft {
    pub name: String,
    pub var_type: VariableTypeChoice,
    pub params: Vec<ParamEntry>,
    pub inject_vars: Option<bool>,
    pub depends_on: Vec<String>,
}

impl VariableDraft {
    #[must_use]
    pub fn new(index: usize) -> Self {
        let var_type = VariableTypeChoice::Echo;
        Self {
            name: format!("var{}", index + 1),
            params: var_type.default_params(),
            var_type,
            inject_vars: None,
            depends_on: Vec::new(),
        }
    }

    #[must_use]
    pub fn from_yaml(var: &YAMLVariable) -> Self {
        Self {
            name: var.name.clone(),
            var_type: VariableTypeChoice::from_str(&var.var_type),
            params: var
                .params
                .iter()
                .map(|(k, v)| ParamEntry::from_yaml(k, v))
                .collect(),
            inject_vars: var.inject_vars,
            depends_on: var.depends_on.clone(),
        }
    }

    pub fn to_yaml(&self) -> Result<YAMLVariable, String> {
        let name = self.name.trim();
        if name.is_empty() {
            return Err("Variable name cannot be empty.".to_string());
        }
        let var_type = self.var_type.as_yaml_type().trim();
        if var_type.is_empty() {
            return Err(format!("Variable '{name}' must have a type."));
        }

        let mut mapping = Mapping::new();
        for param in &self.params {
            let key = param.key.trim();
            if !key.is_empty() {
                mapping.insert(Value::String(key.to_string()), param.to_yaml_value());
            }
        }

        Ok(YAMLVariable {
            name: name.to_string(),
            var_type: var_type.to_string(),
            params: mapping,
            inject_vars: self.inject_vars,
            depends_on: self.depends_on.clone(),
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum EditorMode {
    #[default]
    Structured,
    RawYaml,
}

fn yaml_scalar_to_string(val: &Value) -> String {
    match val {
        Value::String(s) => s.clone(),
        Value::Bool(b) => b.to_string(),
        Value::Number(n) => n.to_string(),
        Value::Null => "null".to_string(),
        _ => serde_norway::to_string(val)
            .unwrap_or_default()
            .trim()
            .to_string(),
    }
}

fn yaml_value_to_editable_string(val: &Value) -> String {
    match val {
        Value::String(s) => s.clone(),
        Value::Bool(b) => b.to_string(),
        Value::Number(n) => n.to_string(),
        Value::Null => String::new(),
        Value::Sequence(_) | Value::Mapping(_) => serde_json::to_string(val).unwrap_or_else(|_| {
            serde_norway::to_string(val)
                .unwrap_or_default()
                .trim()
                .to_string()
        }),
        Value::Tagged(_) => serde_norway::to_string(val)
            .unwrap_or_default()
            .trim()
            .to_string(),
    }
}

fn editable_string_to_yaml_value(raw: &str, original: Option<&Value>) -> Value {
    let trimmed = raw.trim();
    match original {
        Some(Value::Bool(_)) => match trimmed {
            "true" => return Value::Bool(true),
            "false" => return Value::Bool(false),
            _ => {}
        },
        Some(Value::Number(_)) => {
            if let Ok(num) = trimmed.parse::<i64>() {
                return Value::Number(num.into());
            }
            if let Ok(num) = trimmed.parse::<f64>() {
                if num.is_finite() {
                    return Value::Number(Number::from(num));
                }
            }
        }
        _ => {}
    }
    if (trimmed.starts_with('[') && trimmed.ends_with(']'))
        || (trimmed.starts_with('{') && trimmed.ends_with('}'))
    {
        if let Ok(parsed) = parse_lenient::<Value>(trimmed) {
            return parsed;
        }
    }
    Value::String(raw.to_string())
}
