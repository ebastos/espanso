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

use super::{LoadedTesterStore, ProfileOption, TestDiagnostic, TesterEvaluation};
use std::path::Path;
use tempdir::TempDir;

fn setup_workspace() -> TempDir {
    let dir = TempDir::new("espanso-tester-engine").unwrap();
    std::fs::create_dir_all(dir.path().join("config")).unwrap();
    std::fs::create_dir_all(dir.path().join("match")).unwrap();
    std::fs::write(dir.path().join("config").join("default.yml"), "").unwrap();
    dir
}

fn evaluate_input_with_packages_dir(
    config_dir: &Path,
    packages_dir: &Path,
    profile_id: Option<i32>,
    input: &str,
    run_unsafe_vars: bool,
) -> TesterEvaluation {
    match LoadedTesterStore::load_with_packages_dir(config_dir, packages_dir) {
        Ok(loaded) => loaded.evaluate(config_dir, profile_id, input, run_unsafe_vars),
        Err(err) => TesterEvaluation {
            profile: ProfileOption {
                id: profile_id.unwrap_or(0),
                label: "Default".to_string(),
            },
            hits: Vec::new(),
            diagnostic: TestDiagnostic::default(),
            load_error: Some(err),
            evaluated_with_unsafe_vars: run_unsafe_vars,
        },
    }
}

fn evaluate_input(
    config_dir: &Path,
    profile_id: Option<i32>,
    input: &str,
    run_unsafe_vars: bool,
) -> TesterEvaluation {
    evaluate_input_with_packages_dir(
        config_dir,
        &config_dir.join("match").join("packages"),
        profile_id,
        input,
        run_unsafe_vars,
    )
}

fn eval_yaml(yaml: &str, input: &str) -> TesterEvaluation {
    let dir = setup_workspace();
    std::fs::write(dir.path().join("match").join("base.yml"), yaml).unwrap();
    evaluate_input(dir.path(), None, input, false)
}

#[test]
fn plain_trigger_and_word_boundary_diagnostic() {
    let dir = setup_workspace();
    std::fs::write(
        dir.path().join("match").join("base.yml"),
        "matches:\n  - trigger: \":plain\"\n    replace: \"plain expansion\"\n  - trigger: \":hi\"\n    word: true\n    replace: \"hello there\"\n",
    )
    .unwrap();

    let plain_eval = evaluate_input(dir.path(), None, ":plain", false);
    assert_eq!(plain_eval.hits.len(), 1);
    assert_eq!(plain_eval.hits[0].trigger_matched, ":plain");
    assert_eq!(plain_eval.hits[0].rendered_output, "plain expansion");
    assert_eq!(plain_eval.hits[0].injection_mode, "Keys");

    let incomplete_word = evaluate_input(dir.path(), None, ":hi", false);
    assert_eq!(incomplete_word.hits, []);
    assert!(incomplete_word
        .diagnostic
        .hints
        .iter()
        .any(|h| h.contains(":hi") && h.contains("word separator")));

    let complete_word = evaluate_input(dir.path(), None, ":hi ", false);
    assert_eq!(complete_word.hits.len(), 1);
    assert_eq!(complete_word.hits[0].rendered_output, "hello there ");

    let bad_left = evaluate_input(dir.path(), None, "foo:hi ", false);
    assert_eq!(bad_left.hits, []);
    assert!(bad_left
        .diagnostic
        .hints
        .iter()
        .any(|h| h.contains("word separator before it")));
}

#[test]
fn regex_trigger_with_named_capture_group() {
    let eval = eval_yaml(
        "matches:\n  - regex: \"greet\\\\((?P<person>.*?)\\\\)\"\n    replace: \"Hello, {{person}}!\"\n",
        "please greet(Alice)",
    );
    assert_eq!(eval.hits.len(), 1);
    assert_eq!(eval.hits[0].trigger_matched, "greet(Alice)");
    assert_eq!(eval.hits[0].rendered_output, "Hello, Alice!");
}

#[test]
fn date_and_echo_variables_render_live() {
    let eval = eval_yaml(
        "matches:\n  - trigger: \":vars\"\n    replace: \"{{greeting}} {{year}}\"\n    vars:\n      - name: greeting\n        type: echo\n        params: { echo: \"Year:\" }\n      - name: year\n        type: date\n        params: { format: \"%Y\" }\n",
        ":vars",
    );
    assert_eq!(eval.hits.len(), 1);
    assert!(eval.hits[0].rendered_output.starts_with("Year: 20"));
    assert!(!eval.hits[0].has_unsafe_vars);
}

#[test]
fn shell_variable_is_blocked_in_live_preview_and_runs_only_on_explicit_eval() {
    let dir = setup_workspace();
    let sentinel = dir.path().join("sentinel.txt");
    let sentinel_str = sentinel.to_string_lossy().replace('\\', "/");
    let cmd = if cfg!(target_os = "windows") {
        format!("echo RAN > \"{sentinel_str}\"")
    } else {
        format!("printf RAN > '{sentinel_str}' && printf ok")
    };

    std::fs::write(
        dir.path().join("match").join("base.yml"),
        format!(
            "matches:\n  - trigger: \":danger\"\n    replace: \"out={{{{res}}}}\"\n    vars:\n      - name: res\n        type: shell\n        params:\n          cmd: {cmd:?}\n"
        ),
    )
    .unwrap();

    let safe_eval = evaluate_input(dir.path(), None, ":danger", false);
    assert_eq!(safe_eval.hits.len(), 1);
    assert!(safe_eval.hits[0].has_unsafe_vars);
    assert!(!sentinel.exists());
    assert!(safe_eval.hits[0].rendered_output.contains("shell blocked"));

    let unsafe_eval = evaluate_input(dir.path(), None, ":danger", true);
    assert_eq!(unsafe_eval.hits.len(), 1);
    assert!(unsafe_eval.hits[0].has_unsafe_vars);
    assert!(unsafe_eval.evaluated_with_unsafe_vars);
    assert!(sentinel.exists());
}

#[test]
fn disabled_app_specific_profile_diagnostic() {
    let dir = setup_workspace();
    std::fs::write(
        dir.path().join("match").join("base.yml"),
        "matches:\n  - trigger: \":hi\"\n    replace: \"hello\"\n",
    )
    .unwrap();
    std::fs::write(
        dir.path().join("config").join("vscode.yml"),
        "filter_exec: \"code\"\nenable: false\n",
    )
    .unwrap();

    let profiles = LoadedTesterStore::load(dir.path()).unwrap().profiles();
    let vscode = profiles
        .iter()
        .find(|p| p.label.contains("vscode.yml"))
        .expect("vscode profile should be listed");

    let eval = evaluate_input(dir.path(), Some(vscode.id), ":hi", false);
    assert_eq!(eval.hits, []);
    assert!(eval.diagnostic.profile_disabled);
    assert!(eval
        .diagnostic
        .hints
        .iter()
        .any(|h| h.contains("disabled") && h.contains("vscode.yml")));
}

#[test]
fn cursor_hint_and_form_stub_and_injection_mode() {
    let dir = setup_workspace();
    std::fs::write(
        dir.path().join("config").join("default.yml"),
        "clipboard_threshold: 10\n",
    )
    .unwrap();
    std::fs::write(
        dir.path().join("match").join("base.yml"),
        "matches:\n  - trigger: \":tag\"\n    replace: \"<div>$|$</div>\"\n  - trigger: \":long\"\n    replace: \"this expansion exceeds ten characters\"\n  - trigger: \":form\"\n    form: \"Hi [[name]]!\"\n",
    )
    .unwrap();

    let tag_eval = evaluate_input(dir.path(), None, ":tag", false);
    assert_eq!(tag_eval.hits[0].rendered_output, "<div></div>");
    assert_eq!(tag_eval.hits[0].cursor_offset, Some(5));
    assert_eq!(tag_eval.hits[0].cursor_parts(), ("<div>", Some("</div>")));

    let long_eval = evaluate_input(dir.path(), None, ":long", false);
    assert_eq!(long_eval.hits[0].injection_mode, "Clipboard");

    let form_eval = evaluate_input(dir.path(), None, ":form", false);
    assert!(form_eval.hits[0].has_form_vars);
    assert_eq!(form_eval.hits[0].rendered_output, "Hi [form: name]!");
}

#[test]
fn global_shell_and_script_variables_are_blocked() {
    let dir = setup_workspace();
    let sentinel = dir.path().join("global_sentinel.txt");
    let sentinel_str = sentinel.to_string_lossy().replace('\\', "/");

    std::fs::write(
        dir.path().join("match").join("base.yml"),
        format!(
            r#"
global_vars:
  - name: g_shell
    type: shell
    params:
      cmd: "printf G > '{sentinel_str}'"
  - name: g_script
    type: script
    params:
      args: ["sh", "-c", "printf S > '{sentinel_str}'"]
matches:
  - trigger: ":gshell"
    replace: "{{{{g_shell}}}}"
  - trigger: ":gscript"
    replace: "{{{{g_script}}}}"
"#
        ),
    )
    .unwrap();

    let eval_shell = evaluate_input(dir.path(), None, ":gshell", false);
    assert!(eval_shell.hits[0].has_unsafe_vars);
    assert!(eval_shell.hits[0].rendered_output.contains("shell blocked"));
    assert!(!sentinel.exists());

    let eval_script = evaluate_input(dir.path(), None, ":gscript", false);
    assert!(eval_script.hits[0].has_unsafe_vars);
    assert!(eval_script.hits[0]
        .rendered_output
        .contains("script blocked"));
    assert!(!sentinel.exists());
}

#[test]
fn markdown_and_html_matches_report_clipboard_injection_mode() {
    let yaml = "matches:\n  - trigger: \":md\"\n    markdown: \"**hi**\"\n    force_mode: keys\n  - trigger: \":htm\"\n    html: \"<b>hi</b>\"\n";
    let md_eval = eval_yaml(yaml, ":md");
    assert_eq!(md_eval.hits[0].injection_mode, "Clipboard (Markdown/HTML)");

    let html_eval = eval_yaml(yaml, ":htm");
    assert_eq!(html_eval.hits[0].injection_mode, "Clipboard (HTML)");
}

#[test]
fn left_word_trigger_fires_immediately_after_prior_match_via_virtual_separator() {
    let yaml = "matches:\n  - trigger: \":a\"\n    replace: \"alpha\"\n  - trigger: \":b\"\n    left_word: true\n    replace: \"beta\"\n";
    let eval = eval_yaml(yaml, ":a:b");
    assert_eq!(eval.hits.len(), 1);
    assert_eq!(eval.hits[0].trigger_matched, ":b");
    assert_eq!(eval.hits[0].rendered_output, "beta");

    assert_eq!(eval_yaml(yaml, "x:b").hits, []);
}

#[test]
fn multiple_cursor_hints_are_all_stripped() {
    let eval = eval_yaml(
        "matches:\n  - trigger: \":multi\"\n    replace: \"<a>$|$middle$|$</a>\"\n",
        ":multi",
    );
    assert_eq!(eval.hits[0].rendered_output, "<a>middle</a>");
    assert!(!eval.hits[0].rendered_output.contains("$|$"));
    assert_eq!(eval.hits[0].cursor_offset, Some(3));
    assert_eq!(eval.hits[0].cursor_parts(), ("<a>", Some("middle</a>")));
}

#[test]
fn empty_replacement_with_propagate_case_does_not_panic() {
    let eval = eval_yaml(
        "matches:\n  - trigger: \"hi\"\n    propagate_case: true\n    replace: \"\"\n",
        "HI",
    );
    assert_eq!(eval.hits.len(), 1);
    assert_eq!(eval.hits[0].rendered_output, "");
}

#[test]
fn cyclic_match_variable_does_not_stack_overflow() {
    let eval = eval_yaml(
        "matches:\n  - trigger: \":cyc_a\"\n    replace: \"A {{sub}}\"\n    vars:\n      - name: sub\n        type: match\n        params: { trigger: \":cyc_b\" }\n  - trigger: \":cyc_b\"\n    replace: \"B {{sub}}\"\n    vars:\n      - name: sub\n        type: match\n        params: { trigger: \":cyc_a\" }\n",
        ":cyc_a",
    );
    assert_eq!(eval.hits.len(), 1);
    assert!(eval.hits[0].render_warnings.iter().any(|w| !w.is_empty()));
}

#[test]
fn case_sensitive_word_trigger_with_trailing_space_gives_case_hint() {
    let eval = eval_yaml(
        "matches:\n  - trigger: \":hi\"\n    word: true\n    replace: \"hello\"\n",
        ":HI ",
    );
    assert_eq!(eval.hits, []);
    assert!(eval
        .diagnostic
        .hints
        .iter()
        .any(|h| h.contains("case-sensitive") && h.contains(":hi")));
}

#[test]
fn unused_unsafe_var_and_inject_vars_false_do_not_flag_and_provenance_is_relative() {
    let dir = setup_workspace();
    let pkg_dir = dir.path().join("match").join("packages").join("emoji");
    std::fs::create_dir_all(&pkg_dir).unwrap();
    let sentinel = dir.path().join("unused_sentinel.txt");
    let sentinel_str = sentinel.to_string_lossy().replace('\\', "/");

    std::fs::write(
        pkg_dir.join("package.yml"),
        format!(
            "global_vars:\n  - name: unused_shell\n    type: shell\n    params: {{ cmd: \"printf U > '{sentinel_str}'\" }}\n  - name: inner_shell\n    type: shell\n    params: {{ cmd: \"printf N > '{sentinel_str}'\" }}\nmatches:\n  - trigger: \":safe_unicode\"\n    replace: \"just {{{{café}}}}\"\n    vars:\n      - name: café\n        type: echo\n        params: {{ echo: \"latte\" }}\n  - trigger: \":no_inject\"\n    replace: \"ok {{{{outer}}}}\"\n    vars:\n      - name: outer\n        type: echo\n        inject_vars: false\n        params: {{ echo: \"{{{{inner_shell}}}}\" }}\n"
        ),
    )
    .unwrap();

    let eval1 = evaluate_input_with_packages_dir(
        dir.path(),
        &dir.path().join("match").join("packages"),
        None,
        ":safe_unicode",
        false,
    );
    assert_eq!(eval1.hits[0].rendered_output, "just latte");
    assert!(!eval1.hits[0].has_unsafe_vars);
    assert!(eval1.hits[0]
        .source_hint
        .contains("packages/emoji/package.yml"));
    assert!(!sentinel.exists());

    let eval2 = evaluate_input(dir.path(), None, ":no_inject", false);
    assert!(!eval2.hits[0].has_unsafe_vars);
    assert!(!sentinel.exists());
}
