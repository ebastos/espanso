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

mod diagnostics;
mod hit;
mod provenance;
mod render;
#[cfg(test)]
mod tests;

use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use espanso_config::config::Config;
use espanso_config::matches::store::{MatchSet, MatchStore};
use espanso_config::matches::{Match, MatchCause};
use espanso_match::event::{Event, Key};
use espanso_match::regex::{RegexMatch, RegexMatcher, RegexMatcherOptions};
use espanso_match::rolling::matcher::{RollingMatcher, RollingMatcherOptions};
use espanso_match::rolling::{RollingMatch, StringMatchOptions};
use espanso_match::{MatchResult, Matcher};
use espanso_render::{Context, Template, Variable};

use self::diagnostics::compute_no_match_hints;
use self::hit::evaluate_match_hit;
use self::provenance::{
    build_file_index, build_ordered_configs, format_match_file_label, select_profile,
};
use self::render::{convert_to_template, convert_var};

/// Selectable configuration profile (`default.yml` or an app-specific override).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProfileOption {
    pub id: i32,
    pub label: String,
}

impl std::fmt::Display for ProfileOption {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.label)
    }
}

/// Evaluated expansion result for a single matched trigger or regex.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TestMatchHit {
    pub trigger_matched: String,
    pub match_label: Option<String>,
    pub source_hint: String,
    pub raw_replace: String,
    pub rendered_output: String,
    pub cursor_offset: Option<usize>,
    pub injection_mode: String,
    pub has_unsafe_vars: bool,
    pub has_form_vars: bool,
    pub render_warnings: Vec<String>,
    pub image_path: Option<String>,
}

impl TestMatchHit {
    /// Splits `rendered_output` into `(before_cursor, Some(after_cursor))` if a `$|$` cursor hint was present.
    #[must_use]
    pub fn cursor_parts(&self) -> (&str, Option<&str>) {
        let Some(char_offset) = self.cursor_offset else {
            return (&self.rendered_output, None);
        };

        let byte_idx = self
            .rendered_output
            .char_indices()
            .nth(char_offset)
            .map_or(self.rendered_output.len(), |(idx, _)| idx);

        (
            &self.rendered_output[..byte_idx],
            Some(&self.rendered_output[byte_idx..]),
        )
    }
}

/// Diagnostics reported when no match fires (or alongside non-fatal config errors).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct TestDiagnostic {
    pub active_match_count: usize,
    pub profile_disabled: bool,
    pub hints: Vec<String>,
    pub non_fatal_errors: Vec<String>,
}

/// Complete result of evaluating sandbox input against a configuration profile.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TesterEvaluation {
    pub profile: ProfileOption,
    pub hits: Vec<TestMatchHit>,
    pub diagnostic: TestDiagnostic,
    pub load_error: Option<String>,
    pub evaluated_with_unsafe_vars: bool,
}

impl TesterEvaluation {
    /// Builds an evaluation payload representing a configuration load or worker failure.
    #[must_use]
    pub fn error(profile_id: Option<i32>, err: String, evaluated_with_unsafe_vars: bool) -> Self {
        Self {
            profile: ProfileOption {
                id: profile_id.unwrap_or(0),
                label: "Default".to_string(),
            },
            hits: Vec::new(),
            diagnostic: TestDiagnostic::default(),
            load_error: Some(err),
            evaluated_with_unsafe_vars,
        }
    }
}

/// Precompiled matchers and render data for a single profile, avoiding per-keystroke recompilation.
struct CompiledProfile {
    rolling: RollingMatcher<i32>,
    regex: RegexMatcher<i32>,
    templates: Vec<Template>,
    global_vars: Vec<Variable>,
    matches: Vec<Match>,
    matches_by_id: HashMap<i32, usize>,
}

/// Cached loaded config/match stores so live keystrokes avoid disk I/O and regex recompilation.
pub struct LoadedTesterStore {
    match_store: Box<dyn MatchStore>,
    packages_dir: PathBuf,
    non_fatal_errors: Vec<String>,
    file_index: BTreeMap<String, String>,
    ordered_configs: Vec<(ProfileOption, Arc<dyn Config>)>,
    compiled_profiles: RefCell<HashMap<i32, CompiledProfile>>,
}

impl LoadedTesterStore {
    /// Loads configuration profiles, matches, and file provenance using default `match/packages`.
    #[cfg(test)]
    pub fn load(config_dir: &Path) -> Result<Self, String> {
        Self::load_with_packages_dir(config_dir, &config_dir.join("match").join("packages"))
    }

    /// Loads configuration profiles, matches, and deterministic file provenance from `config_dir`.
    pub fn load_with_packages_dir(config_dir: &Path, packages_dir: &Path) -> Result<Self, String> {
        let (config_store, match_store, non_fatal_sets) =
            espanso_config::load(config_dir).map_err(|err| err.to_string())?;

        let non_fatal_errors = non_fatal_sets
            .into_iter()
            .flat_map(|set| {
                let file_label =
                    format_match_file_label(config_dir, packages_dir, &set.file, "unknown");
                set.errors
                    .into_iter()
                    .map(move |record| format!("{file_label}: {}", record.error))
            })
            .collect();

        let ordered_configs = build_ordered_configs(&*config_store);
        let file_index = build_file_index(config_dir, packages_dir, &*config_store);

        Ok(Self {
            match_store,
            packages_dir: packages_dir.to_path_buf(),
            non_fatal_errors,
            file_index,
            ordered_configs,
            compiled_profiles: RefCell::new(HashMap::new()),
        })
    }

    #[must_use]
    pub fn profiles(&self) -> Vec<ProfileOption> {
        self.ordered_configs
            .iter()
            .map(|(opt, _)| opt.clone())
            .collect()
    }

    /// Evaluates `input` against the cached stores and precompiled profile matchers.
    ///
    /// Security: when `run_unsafe_vars` is `false`, `shell` and `script` extensions are replaced
    /// with a non-spawning guard extension.
    #[must_use]
    pub fn evaluate(
        &self,
        config_dir: &Path,
        profile_id: Option<i32>,
        input: &str,
        run_unsafe_vars: bool,
    ) -> TesterEvaluation {
        let (profile_opt, config) = select_profile(&self.ordered_configs, profile_id);
        self.ensure_compiled(profile_opt.id, &*config);
        let cache = self.compiled_profiles.borrow();
        let compiled = &cache[&profile_opt.id];

        evaluate_loaded(
            config_dir,
            &self.packages_dir,
            &profile_opt,
            &*config,
            compiled,
            &self.non_fatal_errors,
            &self.file_index,
            input,
            run_unsafe_vars,
        )
    }

    fn ensure_compiled(&self, profile_id: i32, config: &dyn Config) {
        let mut cache = self.compiled_profiles.borrow_mut();
        cache.entry(profile_id).or_insert_with(|| {
            let match_set = self.match_store.query(config.match_paths());
            build_compiled_profile(&match_set, config)
        });
    }
}

fn build_compiled_profile(match_set: &MatchSet<'_>, config: &dyn Config) -> CompiledProfile {
    let mut rolling_matches = Vec::new();
    let mut regex_matches = Vec::new();
    let mut matches = Vec::with_capacity(match_set.matches.len());
    let mut matches_by_id = HashMap::with_capacity(match_set.matches.len());
    let mut templates = Vec::new();

    for (idx, &m) in match_set.matches.iter().enumerate() {
        match &m.cause {
            MatchCause::Trigger(cause) => {
                for trigger in &cause.triggers {
                    rolling_matches.push(RollingMatch::from_string(
                        m.id,
                        trigger,
                        &StringMatchOptions {
                            case_insensitive: cause.propagate_case,
                            left_word: cause.left_word,
                            right_word: cause.right_word,
                        },
                    ));
                }
            }
            MatchCause::Regex(cause) => {
                regex_matches.push(RegexMatch::new(m.id, &cause.regex));
            }
            MatchCause::None => {}
        }
        if let Some(template) = convert_to_template(m) {
            templates.push(template);
        }
        matches_by_id.insert(m.id, idx);
        matches.push(m.clone());
    }

    let rolling = RollingMatcher::new(
        &rolling_matches,
        RollingMatcherOptions {
            char_word_separators: config.word_separators(),
            key_word_separators: Vec::new(),
        },
    );
    let regex = RegexMatcher::new(
        &regex_matches,
        RegexMatcherOptions {
            max_buffer_size: config.max_regex_buffer_size(),
        },
    );
    let global_vars = match_set
        .global_vars
        .iter()
        .map(|v| convert_var((*v).clone()))
        .collect();

    CompiledProfile {
        rolling,
        regex,
        templates,
        global_vars,
        matches,
        matches_by_id,
    }
}

#[allow(clippy::too_many_arguments)]
fn evaluate_loaded(
    config_dir: &Path,
    packages_dir: &Path,
    profile_opt: &ProfileOption,
    config: &dyn Config,
    compiled: &CompiledProfile,
    non_fatal_errors: &[String],
    file_index: &BTreeMap<String, String>,
    input: &str,
    run_unsafe_vars: bool,
) -> TesterEvaluation {
    let active_match_count = compiled.matches.len();

    if !config.enable() {
        return TesterEvaluation {
            profile: profile_opt.clone(),
            hits: Vec::new(),
            diagnostic: TestDiagnostic {
                active_match_count,
                profile_disabled: true,
                hints: vec![format!(
                    "Espanso is disabled in profile '{}' (enable: false).",
                    profile_opt.label
                )],
                non_fatal_errors: non_fatal_errors.to_vec(),
            },
            load_error: None,
            evaluated_with_unsafe_vars: run_unsafe_vars,
        };
    }

    let raw_results = run_matchers(compiled, input);
    if raw_results.is_empty() {
        let hints = compute_no_match_hints(&compiled.matches, &config.word_separators(), input);
        return TesterEvaluation {
            profile: profile_opt.clone(),
            hits: Vec::new(),
            diagnostic: TestDiagnostic {
                active_match_count,
                profile_disabled: false,
                hints,
                non_fatal_errors: non_fatal_errors.to_vec(),
            },
            load_error: None,
            evaluated_with_unsafe_vars: run_unsafe_vars,
        };
    }

    let render_context = Context {
        global_vars: compiled.global_vars.iter().collect(),
        templates: compiled.templates.iter().collect(),
    };

    let mut hits = Vec::new();
    let mut seen_ids = HashSet::new();

    for result in raw_results {
        if !seen_ids.insert(result.id) {
            continue;
        }
        let Some(&idx) = compiled.matches_by_id.get(&result.id) else {
            continue;
        };
        let hit = evaluate_match_hit(
            config_dir,
            packages_dir,
            config,
            &render_context,
            &compiled.matches[idx],
            &result,
            file_index,
            run_unsafe_vars,
        );
        hits.push(hit);
    }

    TesterEvaluation {
        profile: profile_opt.clone(),
        hits,
        diagnostic: TestDiagnostic {
            active_match_count,
            profile_disabled: false,
            hints: Vec::new(),
            non_fatal_errors: non_fatal_errors.to_vec(),
        },
        load_error: None,
        evaluated_with_unsafe_vars: run_unsafe_vars,
    }
}

fn run_matchers(compiled: &CompiledProfile, input: &str) -> Vec<MatchResult<i32>> {
    if input.is_empty() {
        return Vec::new();
    }

    let mut rolling_state = None;
    let mut regex_state = None;
    let mut last_results = Vec::new();

    for ch in input.chars() {
        let key = match ch {
            ' ' => Key::Space,
            '\n' => Key::Enter,
            '\t' => Key::Tab,
            _ => Key::Other,
        };
        let event = Event::Key {
            key,
            chars: Some(ch.to_string()),
        };

        let (next_rolling, rolling_hits) = compiled
            .rolling
            .process(rolling_state.as_ref(), event.clone());
        let (next_regex, regex_hits) = compiled.regex.process(regex_state.as_ref(), event);

        rolling_state = Some(next_rolling);
        regex_state = Some(next_regex);

        last_results.clear();
        last_results.extend(rolling_hits);
        last_results.extend(regex_hits);

        // Mirror ActionMiddleware -> MatchInjected -> MatcherMiddleware(VirtualSeparator).
        if !last_results.is_empty() {
            let (after_sep, _) = compiled
                .rolling
                .process(rolling_state.as_ref(), Event::VirtualSeparator);
            rolling_state = Some(after_sep);
        }
    }

    last_results
}
