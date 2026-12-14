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

use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use rusqlite::Connection;
use tempdir::TempDir;

use super::state::{
    sanitize_text_home, sanitize_text_home_with_case, update, LogsMessage, LogsState,
};
use super::stats::{load_stats_readonly, open_stats_connection, StatsPeriod, TopTriggerStat};
use super::tail::{
    parse_log_level, read_tail_log_entries, LogLevel, LogLevelFilter, MAX_LOG_LINES,
    MAX_LOG_TAIL_BYTES,
};
use crate::{DaemonState, WorkerStatusSnapshot};

fn setup_dirs() -> (TempDir, PathBuf, PathBuf) {
    let tmp = TempDir::new("espanso-gui-logs-test").unwrap();
    let (config_dir, runtime_dir) = (tmp.path().join("cfg"), tmp.path().join("runtime"));
    std::fs::create_dir_all(config_dir.join("config")).unwrap();
    std::fs::create_dir_all(config_dir.join("match")).unwrap();
    std::fs::create_dir_all(&runtime_dir).unwrap();
    std::fs::write(
        config_dir.join("config").join("default.yml"),
        "enable: true\n",
    )
    .unwrap();
    (tmp, config_dir, runtime_dir)
}

fn dispatch(state: &mut LogsState, msg: LogsMessage) {
    let _ = update(state, msg, "2.4.1", &WorkerStatusSnapshot::default());
}

fn create_wal_stats_db(db_path: &Path) -> Connection {
    let conn = Connection::open(db_path).unwrap();
    conn.execute_batch(
        "PRAGMA journal_mode=WAL;
         PRAGMA synchronous=NORMAL;
         CREATE TABLE IF NOT EXISTS triggers (id INTEGER PRIMARY KEY, name TEXT NOT NULL UNIQUE);
         CREATE TABLE IF NOT EXISTS expansions (
             id INTEGER PRIMARY KEY AUTOINCREMENT,
             trigger_id INTEGER NOT NULL,
             timestamp TEXT NOT NULL DEFAULT (datetime('now')),
             FOREIGN KEY(trigger_id) REFERENCES triggers(id)
         );
         INSERT INTO triggers(id, name) VALUES (1, ':sig'), (2, ':date');
         INSERT INTO expansions(trigger_id, timestamp) VALUES
             (1, datetime('now')), (1, datetime('now')), (2, datetime('now', '-10 days'));",
    )
    .unwrap();
    conn
}

#[test]
fn loads_diagnostics_for_broken_match_file_and_fatal_default_yml() {
    let (_tmp, config_dir, runtime_dir) = setup_dirs();
    let broken_match = config_dir.join("match").join("broken.yml");
    std::fs::write(
        &broken_match,
        "matches:\n  - trigger: \":ok\"\n    replace: \"fine\"\n  - trigger: \":missing_replace\"\n",
    )
    .unwrap();

    let mut state = LogsState::new(config_dir.clone(), runtime_dir);
    assert!(state.fatal_error.is_none());
    assert_eq!(state.diagnostics.len(), 1);
    assert_eq!(
        std::fs::canonicalize(&state.diagnostics[0].file).unwrap(),
        std::fs::canonicalize(&broken_match).unwrap()
    );
    assert_eq!(state.diagnostics[0].display_name, "match/broken.yml");
    assert!(!state.diagnostics[0].is_config_file);
    assert_ne!(state.diagnostics[0].errors.len(), 0);
    assert!(state.total_diagnostic_errors() >= 1);

    std::fs::write(
        config_dir.join("config").join("default.yml"),
        "enable: [\nunclosed\n",
    )
    .unwrap();
    state.reload_diagnostics();
    assert!(state.fatal_error.is_some());
    assert_eq!(state.diagnostics.len(), 1);
    assert!(state.diagnostics[0].is_config_file);
    assert_eq!(state.diagnostics[0].display_name, "config/default.yml");
    assert_eq!(
        state.diagnostics[0].file,
        config_dir.join("config").join("default.yml")
    );
}

#[test]
fn fatal_error_prefers_existing_default_yaml_path() {
    let (_tmp, config_dir, runtime_dir) = setup_dirs();
    std::fs::remove_file(config_dir.join("config").join("default.yml")).unwrap();
    let default_yaml = config_dir.join("config").join("default.yaml");
    std::fs::write(&default_yaml, "enable: [\nunclosed\n").unwrap();

    let state = LogsState::new(config_dir, runtime_dir);
    assert!(state.fatal_error.is_some());
    assert_eq!(state.diagnostics[0].display_name, "config/default.yaml");
    assert_eq!(state.diagnostics[0].file, default_yaml);
}

#[test]
fn reads_and_filters_espanso_log_by_level_and_query_and_caps_lines() {
    let (_tmp, config_dir, runtime_dir) = setup_dirs();
    let mut state = LogsState::new(config_dir, runtime_dir.clone());
    assert!(
        !state.log_file_exists && state.log_entries.is_empty() && state.log_read_error.is_none()
    );

    let mut content = String::new();
    for idx in 0..850 {
        let _ = writeln!(content, "10:00:00 [worker(1)] [INFO] warmup line {idx}");
    }
    content.push_str(
        "10:01:00 [daemon(1)] [ERROR] failed to bind socket\n\
         10:01:01 [worker(1)] [WARN] slow clipboard backend\n\
         10:01:02 [worker(1)] [INFO] reloaded 12 matches\n\
         10:01:03 [worker(1)] [DEBUG] trace key event\n\
         10:01:04 warning: custom unbracketed warn message\n",
    );
    std::fs::write(runtime_dir.join("espanso.log"), content).unwrap();
    state.reload_logs();

    assert!(state.log_file_exists && state.log_truncated);
    assert_eq!(state.log_entries.len(), MAX_LOG_LINES);
    assert_eq!(state.filtered_log_entries().len(), MAX_LOG_LINES);

    dispatch(
        &mut state,
        LogsMessage::SetLevelFilter(LogLevelFilter::Error),
    );
    let errs = state.filtered_log_entries();
    assert_eq!(errs.len(), 1);
    assert!(errs[0].raw.contains("failed to bind socket"));

    dispatch(
        &mut state,
        LogsMessage::SetLevelFilter(LogLevelFilter::Warn),
    );
    assert_eq!(state.filtered_log_entries().len(), 2);

    dispatch(
        &mut state,
        LogsMessage::SearchChanged("clipboard".to_string()),
    );
    let filtered_warn = state.filtered_log_entries();
    assert_eq!(filtered_warn.len(), 1);
    assert!(filtered_warn[0].raw.contains("slow clipboard backend"));

    dispatch(
        &mut state,
        LogsMessage::SetLevelFilter(LogLevelFilter::Info),
    );
    dispatch(
        &mut state,
        LogsMessage::SearchChanged("reloaded 12".to_string()),
    );
    assert_eq!(state.filtered_log_entries().len(), 1);
}

#[test]
fn parse_log_level_uses_header_and_ignores_payload_tokens() {
    assert_eq!(
        parse_log_level("10:01:02 [worker(1)] [INFO] trigger [error] expanded"),
        LogLevel::Info
    );
    assert_eq!(parse_log_level("espanso_info error_count"), LogLevel::Other);
    assert_eq!(parse_log_level("espanso_info: something"), LogLevel::Other);
    assert_eq!(
        parse_log_level("10:01:02 [worker(1)] [TRACE] detail"),
        LogLevel::Debug
    );
    assert_eq!(parse_log_level("ERROR: failed to start"), LogLevel::Error);
    assert_eq!(parse_log_level("WARN: deprecated option"), LogLevel::Warn);
}

#[test]
fn read_tail_log_entries_preserves_single_line_over_512k_without_newlines() {
    let tmp = TempDir::new("espanso-gui-tail-longline").unwrap();
    let log_path = tmp.path().join("espanso.log");
    std::fs::write(&log_path, "x".repeat(600 * 1024)).unwrap();

    let read = read_tail_log_entries(&log_path, MAX_LOG_LINES, MAX_LOG_TAIL_BYTES)
        .unwrap()
        .expect("log file should exist");
    assert!(read.truncated);
    assert_eq!(read.entries.len(), 1);
    assert_eq!(read.entries[0].raw.len(), MAX_LOG_TAIL_BYTES as usize);
}

#[test]
fn reload_logs_skips_unchanged_stamp_and_refresh_forces_read() {
    let (_tmp, config_dir, runtime_dir) = setup_dirs();
    std::fs::write(
        runtime_dir.join("espanso.log"),
        "10:00:00 [worker(1)] [INFO] alpha\n",
    )
    .unwrap();

    let mut state = LogsState::new(config_dir, runtime_dir);
    assert!(state.last_log_stamp.is_some());
    assert_eq!(state.log_entries.len(), 1);

    state.log_entries.clear();
    state.reload_logs();
    assert_eq!(
        state.log_entries.len(),
        0,
        "unchanged stamp must skip disk read"
    );

    dispatch(&mut state, LogsMessage::RefreshLogs);
    assert_eq!(state.log_entries.len(), 1);
}

#[test]
fn sanitize_text_home_respects_boundaries_and_punctuation() {
    let home = Path::new("/Users/alice");
    for (input, expected) in [
        ("'/Users/alice'", "'~'"),
        ("\"/Users/alice\"", "\"~\""),
        ("(/Users/alice/foo)", "(~/foo)"),
        ("/Users/alice2/foo", "/Users/alice2/foo"),
        ("/Users/alice_work/foo", "/Users/alice_work/foo"),
    ] {
        assert_eq!(sanitize_text_home(input, Some(home)), expected);
    }
    let win_home = Path::new(r"C:\Users\Alice");
    let win_out =
        sanitize_text_home_with_case(r"c:\users\alice\AppData\espanso", Some(win_home), true);
    assert_eq!(win_out, r"~\AppData\espanso");
}

#[test]
fn diagnostic_summary_sanitizes_home_directory_and_includes_recent_logs() {
    let tmp = TempDir::new("espanso-gui-diag-summary").unwrap();
    let fake_home = tmp.path().join("home_alice");
    let (config_dir, runtime_dir) = (
        fake_home.join(".config/espanso"),
        fake_home.join(".cache/espanso"),
    );
    std::fs::create_dir_all(config_dir.join("config")).unwrap();
    std::fs::create_dir_all(config_dir.join("match")).unwrap();
    std::fs::create_dir_all(&runtime_dir).unwrap();
    std::fs::write(config_dir.join("config/default.yml"), "enable: true\n").unwrap();
    let line = format!(
        "12:00:00 [worker(9)] [INFO] watching '{}'\n",
        config_dir.display()
    );
    std::fs::write(runtime_dir.join("espanso.log"), line).unwrap();

    let state = LogsState::new(config_dir, runtime_dir);
    let status = WorkerStatusSnapshot {
        daemon_state: DaemonState::Running,
        loaded_match_count: 42,
        non_fatal_error_count: 0,
        is_daemon_running: true,
    };

    let summary = state.build_diagnostic_summary_with_home("2.4.1", &status, Some(&fake_home));
    assert!(
        !summary.contains(fake_home.to_string_lossy().as_ref()),
        "home leaked:\n{summary}"
    );
    assert!(summary.contains("~/.config/espanso"));
    assert!(summary.contains("~/.cache/espanso"));
    assert!(summary.contains("Espanso Version: 2.4.1"));
    assert!(summary.contains("Loaded Matches: 42"));
    assert!(summary.contains("watching '~/.config/espanso'"));
}

#[test]
fn reads_stats_readonly_from_wal_sqlite_and_rejects_writes() {
    let (_tmp, config_dir, runtime_dir) = setup_dirs();
    let mut state = LogsState::new(config_dir.clone(), runtime_dir);
    let db_path = config_dir.join("stats.db");
    assert!(!db_path.exists() && !state.stats.db_exists && state.stats.error.is_none());

    // Keep an active WAL writer open with uncheckpointed rows to simulate crash/live WAL.
    let writer_conn = create_wal_stats_db(&db_path);
    let ro_conn = open_stats_connection(&db_path).unwrap();
    let write_err = ro_conn
        .execute("INSERT INTO triggers(name) VALUES (':blocked')", [])
        .unwrap_err();
    assert!(write_err
        .to_string()
        .to_ascii_lowercase()
        .contains("readonly"));
    drop(ro_conn);

    dispatch(&mut state, LogsMessage::RefreshStats);
    assert!(state.stats.db_exists && state.stats.error.is_none());
    assert_eq!(
        (state.stats.total_expansions, state.stats.unique_triggers),
        (3, 2)
    );
    assert_eq!(
        state.stats.top_triggers,
        vec![
            TopTriggerStat {
                trigger: ":sig".to_string(),
                count: 2
            },
            TopTriggerStat {
                trigger: ":date".to_string(),
                count: 1
            },
        ]
    );

    dispatch(
        &mut state,
        LogsMessage::SelectStatsPeriod(StatsPeriod::Today),
    );
    assert_eq!(
        (state.stats.total_expansions, state.stats.unique_triggers),
        (2, 1)
    );

    let snap = load_stats_readonly(&config_dir, StatsPeriod::Month);
    assert_eq!((snap.total_expansions, snap.unique_triggers), (3, 2));
    drop(writer_conn);
}

#[test]
fn visible_log_limit_caps_newest_lines_and_show_more_expands() {
    use super::tail::LogEntry;
    let (_tmp, config_dir, runtime_dir) = setup_dirs();
    let mut state = LogsState::new(config_dir, runtime_dir);
    state.log_file_exists = true;
    state.log_entries = (0..320)
        .map(|i| LogEntry {
            level: LogLevel::Info,
            raw: format!("line-{i:03}"),
        })
        .collect();

    assert_eq!(state.visible_log_limit, 150);
    let (visible, total) = state.visible_log_entries();
    assert_eq!(total, 320);
    assert_eq!(visible.len(), 150);
    assert_eq!(visible[0].raw, "line-170");
    assert_eq!(visible[149].raw, "line-319");

    dispatch(&mut state, LogsMessage::ShowMoreLogs);
    assert_eq!(state.visible_log_limit, 300);
    let (visible, _) = state.visible_log_entries();
    assert_eq!(visible.len(), 300);
    assert_eq!(visible[0].raw, "line-020");

    dispatch(&mut state, LogsMessage::SetLevelFilter(LogLevelFilter::All));
    assert_eq!(state.visible_log_limit, 150);
}
