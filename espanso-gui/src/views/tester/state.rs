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

use std::path::PathBuf;

use super::engine::{LoadedTesterStore, ProfileOption, TesterEvaluation};
use super::TesterAction;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TesterMessage {
    InputChanged(String),
    SelectProfile(i32),
    RunUnsafeVars,
    UnsafeEvalFinished(TesterEvaluation),
    ClearInput,
    Reload,
}

/// Snapshot parameters for running an off-thread unsafe (`shell`/`script`) evaluation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnsafeEvalRequest {
    pub config_dir: PathBuf,
    pub packages_dir: PathBuf,
    pub profile_id: Option<i32>,
    pub input: String,
}

pub struct TesterState {
    pub config_dir: PathBuf,
    pub packages_dir: PathBuf,
    pub profiles: Vec<ProfileOption>,
    pub selected_profile_id: Option<i32>,
    pub input: String,
    pub last_eval: Option<TesterEvaluation>,
    pub is_running_unsafe: bool,
    store: Option<LoadedTesterStore>,
    load_error: Option<String>,
    eval_generation: u64,
    unsafe_eval_generation: Option<u64>,
    pending_unsafe_request: Option<UnsafeEvalRequest>,
}

impl TesterState {
    #[cfg(test)]
    #[must_use]
    pub fn new(config_dir: PathBuf) -> Self {
        let packages_dir = config_dir.join("match").join("packages");
        Self::with_packages_dir(config_dir, packages_dir)
    }

    #[must_use]
    pub fn with_packages_dir(config_dir: PathBuf, packages_dir: PathBuf) -> Self {
        let mut state = Self {
            config_dir,
            packages_dir,
            profiles: Vec::new(),
            selected_profile_id: None,
            input: String::new(),
            last_eval: None,
            is_running_unsafe: false,
            store: None,
            load_error: None,
            eval_generation: 0,
            unsafe_eval_generation: None,
            pending_unsafe_request: None,
        };
        state.reload();
        state
    }

    pub fn reload(&mut self) {
        self.invalidate_pending_unsafe();
        match LoadedTesterStore::load_with_packages_dir(&self.config_dir, &self.packages_dir) {
            Ok(loaded) => {
                self.profiles = loaded.profiles();
                let still_exists = self
                    .selected_profile_id
                    .is_some_and(|id| self.profiles.iter().any(|p| p.id == id));
                if !still_exists {
                    self.selected_profile_id = self.profiles.first().map(|p| p.id);
                }
                self.store = Some(loaded);
                self.load_error = None;
            }
            Err(err) => {
                self.profiles.clear();
                self.selected_profile_id = None;
                self.store = None;
                self.load_error = Some(err);
            }
        }
        self.evaluate_safe();
    }

    #[must_use]
    pub fn selected_profile(&self) -> Option<&ProfileOption> {
        self.selected_profile_id
            .and_then(|id| self.profiles.iter().find(|p| p.id == id))
            .or_else(|| self.profiles.first())
    }

    /// Takes any queued off-thread unsafe evaluation request triggered by `RunUnsafeVars`.
    pub fn take_pending_unsafe_request(&mut self) -> Option<UnsafeEvalRequest> {
        self.pending_unsafe_request.take()
    }

    fn invalidate_pending_unsafe(&mut self) {
        self.eval_generation += 1;
        self.is_running_unsafe = false;
        self.pending_unsafe_request = None;
    }

    fn evaluate_safe(&mut self) {
        let eval = if let Some(store) = &self.store {
            store.evaluate(
                &self.config_dir,
                self.selected_profile_id,
                &self.input,
                false,
            )
        } else {
            TesterEvaluation::error(
                self.selected_profile_id,
                self.load_error.clone().unwrap_or_default(),
                false,
            )
        };

        self.last_eval = Some(eval);
    }
}

/// Evaluates an explicit one-shot unsafe snapshot (`shell`/`script` enabled) off the UI thread.
#[must_use]
pub fn evaluate_unsafe_snapshot(
    config_dir: PathBuf,
    packages_dir: PathBuf,
    profile_id: Option<i32>,
    input: String,
) -> TesterEvaluation {
    match LoadedTesterStore::load_with_packages_dir(&config_dir, &packages_dir) {
        Ok(loaded) => loaded.evaluate(&config_dir, profile_id, &input, true),
        Err(err) => TesterEvaluation::error(profile_id, err, true),
    }
}

pub fn update(state: &mut TesterState, message: TesterMessage) -> TesterAction {
    match message {
        TesterMessage::InputChanged(value) => {
            state.input = value;
            state.invalidate_pending_unsafe();
            // Always evaluate safely on keystrokes; never persist unsafe mode.
            state.evaluate_safe();
            TesterAction::None
        }
        TesterMessage::SelectProfile(profile_id) => {
            state.selected_profile_id = Some(profile_id);
            state.invalidate_pending_unsafe();
            state.evaluate_safe();
            TesterAction::None
        }
        TesterMessage::RunUnsafeVars => {
            if !state.is_running_unsafe {
                state.is_running_unsafe = true;
                state.unsafe_eval_generation = Some(state.eval_generation);
                state.pending_unsafe_request = Some(UnsafeEvalRequest {
                    config_dir: state.config_dir.clone(),
                    packages_dir: state.packages_dir.clone(),
                    profile_id: state.selected_profile_id,
                    input: state.input.clone(),
                });
            }
            TesterAction::None
        }
        TesterMessage::UnsafeEvalFinished(eval) => {
            state.is_running_unsafe = false;
            let stale = state
                .unsafe_eval_generation
                .take()
                .is_some_and(|req_gen| req_gen != state.eval_generation);
            if !stale {
                state.last_eval = Some(eval);
            }
            TesterAction::None
        }
        TesterMessage::ClearInput => {
            state.input.clear();
            state.invalidate_pending_unsafe();
            state.evaluate_safe();
            TesterAction::None
        }
        TesterMessage::Reload => {
            state.reload();
            if let Some(err) = &state.load_error {
                TesterAction::NotifyError(err.clone())
            } else {
                TesterAction::NotifySuccess("Reloaded matches and profiles for tester.".to_string())
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempdir::TempDir;

    fn setup_workspace() -> TempDir {
        let dir = TempDir::new("espanso-tester-state").unwrap();
        std::fs::create_dir_all(dir.path().join("config")).unwrap();
        std::fs::create_dir_all(dir.path().join("match")).unwrap();
        std::fs::write(dir.path().join("config").join("default.yml"), "").unwrap();
        dir
    }

    #[test]
    fn input_changed_never_executes_shell_and_one_shot_does_not_persist() {
        let dir = setup_workspace();
        let sentinel1 = dir.path().join("sentinel1.txt");
        let sentinel2 = dir.path().join("sentinel2.txt");
        let s1 = sentinel1.to_string_lossy().replace('\\', "/");
        let s2 = sentinel2.to_string_lossy().replace('\\', "/");

        let (cmd1, cmd2) = if cfg!(target_os = "windows") {
            (
                format!("echo RAN1 > \"{s1}\""),
                format!("echo RAN2 > \"{s2}\""),
            )
        } else {
            (
                format!("printf RAN1 > '{s1}' && printf done1"),
                format!("printf RAN2 > '{s2}' && printf done2"),
            )
        };

        std::fs::write(
            dir.path().join("match").join("base.yml"),
            format!(
                r#"
matches:
  - trigger: ":sh1"
    replace: "{{{{out}}}}"
    vars:
      - name: out
        type: shell
        params:
          cmd: {cmd1:?}
  - trigger: ":sh2"
    replace: "{{{{out}}}}"
    vars:
      - name: out
        type: shell
        params:
          cmd: {cmd2:?}
"#
            ),
        )
        .unwrap();

        let mut state = TesterState::new(dir.path().to_path_buf());

        // Live keystroke MUST NOT spawn shell.
        let _ = update(&mut state, TesterMessage::InputChanged(":sh1".to_string()));
        assert!(
            !sentinel1.exists(),
            "InputChanged must never run shell commands"
        );
        let eval1 = state.last_eval.as_ref().unwrap();
        assert_eq!(eval1.hits.len(), 1);
        assert!(eval1.hits[0].has_unsafe_vars);
        assert!(!eval1.evaluated_with_unsafe_vars);
        assert!(eval1.hits[0].rendered_output.contains("shell blocked"));

        // RunUnsafeVars queues an off-thread request without blocking update().
        let _ = update(&mut state, TesterMessage::RunUnsafeVars);
        assert!(state.is_running_unsafe);
        assert!(
            !sentinel1.exists(),
            "RunUnsafeVars must not execute on UI thread"
        );
        let req = state
            .take_pending_unsafe_request()
            .expect("pending unsafe request should be queued");
        let eval_unsafe =
            evaluate_unsafe_snapshot(req.config_dir, req.packages_dir, req.profile_id, req.input);
        assert!(sentinel1.exists(), "off-thread snapshot runs shell once");

        let _ = update(&mut state, TesterMessage::UnsafeEvalFinished(eval_unsafe));
        assert!(!state.is_running_unsafe);
        let eval_after = state.last_eval.as_ref().unwrap();
        assert!(eval_after.evaluated_with_unsafe_vars);
        assert_eq!(eval_after.hits[0].rendered_output, "done1");

        // Subsequent InputChanged MUST return to safe mode (never persist unsafe mode!).
        let _ = update(&mut state, TesterMessage::InputChanged(":sh2".to_string()));
        assert!(
            !sentinel2.exists(),
            "Subsequent InputChanged must NOT persist allow_unsafe_vars"
        );
        let eval2 = state.last_eval.as_ref().unwrap();
        assert_eq!(eval2.hits.len(), 1);
        assert!(eval2.hits[0].has_unsafe_vars);
        assert!(!eval2.evaluated_with_unsafe_vars);
    }

    #[test]
    fn stale_unsafe_eval_result_is_dropped_after_input_change() {
        let dir = setup_workspace();
        std::fs::write(
            dir.path().join("match").join("base.yml"),
            r#"
matches:
  - trigger: ":sh"
    replace: "{{out}}"
    vars:
      - name: out
        type: shell
        params:
          cmd: "printf hi"
  - trigger: ":ok"
    replace: "safe"
"#,
        )
        .unwrap();

        let mut state = TesterState::new(dir.path().to_path_buf());
        let _ = update(&mut state, TesterMessage::InputChanged(":sh".to_string()));
        let _ = update(&mut state, TesterMessage::RunUnsafeVars);
        let req = state.take_pending_unsafe_request().unwrap();
        let stale_eval =
            evaluate_unsafe_snapshot(req.config_dir, req.packages_dir, req.profile_id, req.input);

        // User types a new trigger before the background task finishes.
        let _ = update(&mut state, TesterMessage::InputChanged(":ok".to_string()));
        assert!(!state.is_running_unsafe);

        let _ = update(&mut state, TesterMessage::UnsafeEvalFinished(stale_eval));
        let eval = state.last_eval.as_ref().unwrap();
        assert_eq!(eval.hits[0].trigger_matched, ":ok");
        assert_eq!(eval.hits[0].rendered_output, "safe");
    }

    #[test]
    fn select_profile_clear_and_reload_work() {
        let dir = setup_workspace();
        std::fs::write(
            dir.path().join("match").join("base.yml"),
            r#"
matches:
  - trigger: ":hello"
    replace: "world"
"#,
        )
        .unwrap();
        std::fs::write(
            dir.path().join("config").join("notes.yml"),
            r#"
filter_title: "Notes"
enable: false
"#,
        )
        .unwrap();

        let mut state = TesterState::new(dir.path().to_path_buf());
        assert_eq!(state.profiles.len(), 2);

        let _ = update(
            &mut state,
            TesterMessage::InputChanged(":hello".to_string()),
        );
        assert_eq!(state.last_eval.as_ref().unwrap().hits.len(), 1);

        let notes_id = state
            .profiles
            .iter()
            .find(|p| p.label.contains("notes.yml"))
            .unwrap()
            .id;
        let _ = update(&mut state, TesterMessage::SelectProfile(notes_id));
        assert!(
            state
                .last_eval
                .as_ref()
                .unwrap()
                .diagnostic
                .profile_disabled
        );

        let _ = update(&mut state, TesterMessage::ClearInput);
        assert_eq!(state.input, "");

        let _ = update(&mut state, TesterMessage::SelectProfile(0));
        std::fs::write(
            dir.path().join("match").join("base.yml"),
            r#"
matches:
  - trigger: ":hello"
    replace: "updated"
"#,
        )
        .unwrap();
        let _ = update(&mut state, TesterMessage::Reload);
        let _ = update(
            &mut state,
            TesterMessage::InputChanged(":hello".to_string()),
        );
        assert_eq!(
            state.last_eval.as_ref().unwrap().hits[0].rendered_output,
            "updated"
        );
    }
}
