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

use std::collections::HashSet;

use espanso_config::matches::{Match, MatchCause};

/// Computes actionable hints when `input` did not trigger any match.
pub(crate) fn compute_no_match_hints(
    matches: &[Match],
    word_separators: &[String],
    input: &str,
) -> Vec<String> {
    if input.is_empty() {
        return Vec::new();
    }

    let is_sep = |ch: char| -> bool {
        let mut buf = [0u8; 4];
        let s = ch.encode_utf8(&mut buf);
        word_separators.iter().any(|sep| sep == s)
    };
    let without_sep = input
        .chars()
        .next_back()
        .and_then(|last_ch| is_sep(last_ch).then(|| &input[..input.len() - last_ch.len_utf8()]));

    let mut hints = Vec::new();
    let mut seen = HashSet::new();

    for m in matches {
        let MatchCause::Trigger(cause) = &m.cause else {
            continue;
        };

        for trigger in &cause.triggers {
            if trigger.is_empty() {
                continue;
            }

            // 1. Input ends with trigger, and trigger requires a trailing word separator.
            if cause.right_word {
                if let Some(prefix) = strip_suffix_matching(input, trigger, cause.propagate_case) {
                    let left_violation = cause.left_word
                        && check_left_separator_hint(
                            prefix, trigger, is_sep, &mut hints, &mut seen,
                        );
                    if !left_violation {
                        push_hint(
                            &mut hints,
                            &mut seen,
                            format!(
                                "Tip: '{trigger}' requires a trailing word separator (try pressing Space)."
                            ),
                        );
                    }
                    continue;
                }
            }

            // 2. Left word separator violation (either without right_word or with trailing separator).
            if cause.left_word {
                let left_prefix = strip_suffix_matching(input, trigger, cause.propagate_case)
                    .or_else(|| {
                        cause
                            .right_word
                            .then_some(without_sep)
                            .flatten()
                            .and_then(|stripped| {
                                strip_suffix_matching(stripped, trigger, cause.propagate_case)
                            })
                    });
                if let Some(prefix) = left_prefix {
                    if check_left_separator_hint(prefix, trigger, is_sep, &mut hints, &mut seen) {
                        continue;
                    }
                }
            }

            // 3. Case-sensitive trigger mismatch (check both raw input and input without trailing separator).
            let case_mismatch = |candidate: &str| {
                strip_suffix_matching(candidate, trigger, false).is_none()
                    && strip_suffix_matching(candidate, trigger, true).is_some()
            };
            if !cause.propagate_case
                && (case_mismatch(input) || without_sep.is_some_and(case_mismatch))
            {
                push_hint(
                    &mut hints,
                    &mut seen,
                    format!(
                        "Tip: '{trigger}' is case-sensitive (check capitalization or enable propagate_case)."
                    ),
                );
                continue;
            }

            // 4. Non-right_word trigger preceded by a trailing separator in the sandbox.
            if !cause.right_word {
                if let Some(stripped) = without_sep {
                    if let Some(prefix) =
                        strip_suffix_matching(stripped, trigger, cause.propagate_case)
                    {
                        let left_ok =
                            !cause.left_word || prefix.chars().next_back().is_none_or(is_sep);
                        if left_ok {
                            push_hint(
                                &mut hints,
                                &mut seen,
                                format!(
                                    "Tip: '{trigger}' triggers immediately without a trailing separator."
                                ),
                            );
                        }
                    }
                }
            }
        }
    }

    hints.truncate(5);
    hints
}

fn push_hint(hints: &mut Vec<String>, seen: &mut HashSet<String>, msg: String) {
    if seen.insert(msg.clone()) {
        hints.push(msg);
    }
}

fn check_left_separator_hint(
    prefix: &str,
    trigger: &str,
    is_sep: impl Fn(char) -> bool,
    hints: &mut Vec<String>,
    seen: &mut HashSet<String>,
) -> bool {
    if let Some(prev_ch) = prefix.chars().next_back() {
        if !is_sep(prev_ch) {
            push_hint(
                hints,
                seen,
                format!(
                    "Tip: '{trigger}' requires a word separator before it ('{prev_ch}' is not a word separator)."
                ),
            );
            return true;
        }
    }
    false
}

/// Zero-allocation suffix match returning the prefix before `trigger`.
fn strip_suffix_matching<'a>(
    input: &'a str,
    trigger: &str,
    case_insensitive: bool,
) -> Option<&'a str> {
    if trigger.is_empty() {
        return None;
    }
    if !case_insensitive {
        return input.strip_suffix(trigger);
    }

    let mut input_iter = input.char_indices().rev();
    for trig_ch in trigger.chars().rev() {
        let (_, in_ch) = input_iter.next()?;
        if !in_ch.to_lowercase().eq(trig_ch.to_lowercase()) {
            return None;
        }
    }

    let split_byte = match input_iter.next() {
        Some((idx, ch)) => idx + ch.len_utf8(),
        None => 0,
    };
    Some(&input[..split_byte])
}
