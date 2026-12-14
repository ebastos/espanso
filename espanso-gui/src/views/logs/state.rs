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

use espanso_config::error::{ErrorLevel, NonFatalErrorSet};

use crate::{DaemonState, WorkerStatusSnapshot};

use super::stats::load_stats_readonly;
pub use super::stats::{StatsPeriod, StatsSnapshot, TopTriggerStat};
use super::tail::{read_tail_log_entries, stamp_from_metadata, MAX_LOG_LINES, MAX_LOG_TAIL_BYTES};
pub use super::tail::{LogEntry, LogFileStamp, LogLevel, LogLevelFilter};

const LOG_FILE_NAME: &str = "espanso.log";
const DIAGNOSTIC_LOG_TAIL_LINES: usize = 40;
pub const LOG_PAGE_SIZE: usize = 150;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LogsTab {
    #[default]
    Diagnostics,
    Logs,
    Stats,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiagnosticItem {
    pub file: PathBuf,
    pub display_name: String,
    pub is_config_file: bool,
    pub errors: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LogsEffect {
    None,
    CopyToClipboard(String),
    OpenRawFile { path: PathBuf, is_config_file: bool },
}

#[derive(Debug, Clone)]
pub enum LogsMessage {
    SelectTab(LogsTab),
    RefreshDiagnostics,
    RefreshLogs,
    SetLevelFilter(LogLevelFilter),
    SearchChanged(String),
    ShowMoreLogs,
    CopyDiagnosticSummary,
    OpenRawFile { path: PathBuf, is_config_file: bool },
    SelectStatsPeriod(StatsPeriod),
    RefreshStats,
}

pub struct LogsState {
    pub config_dir: PathBuf,
    pub runtime_dir: PathBuf,
    pub active_tab: LogsTab,
    pub diagnostics: Vec<DiagnosticItem>,
    pub fatal_error: Option<String>,
    pub log_entries: Vec<LogEntry>,
    pub log_file_exists: bool,
    pub log_truncated: bool,
    pub log_read_error: Option<String>,
    pub last_log_stamp: Option<LogFileStamp>,
    pub level_filter: LogLevelFilter,
    pub log_search_query: String,
    pub visible_log_limit: usize,
    pub stats_period: StatsPeriod,
    pub stats: StatsSnapshot,
}

impl Default for LogsState {
    fn default() -> Self {
        Self {
            config_dir: PathBuf::new(),
            runtime_dir: PathBuf::new(),
            active_tab: LogsTab::default(),
            diagnostics: Vec::new(),
            fatal_error: None,
            log_entries: Vec::new(),
            log_file_exists: false,
            log_truncated: false,
            log_read_error: None,
            last_log_stamp: None,
            level_filter: LogLevelFilter::default(),
            log_search_query: String::new(),
            visible_log_limit: LOG_PAGE_SIZE,
            stats_period: StatsPeriod::default(),
            stats: StatsSnapshot::default(),
        }
    }
}

impl LogsState {
    #[must_use]
    pub fn new(config_dir: PathBuf, runtime_dir: PathBuf) -> Self {
        let mut state = Self {
            config_dir,
            runtime_dir,
            ..Self::default()
        };
        state.reload_all();
        state
    }

    pub fn reload_all(&mut self) {
        self.reload_diagnostics();
        self.last_log_stamp = None;
        self.reload_logs();
        self.reload_stats();
    }

    pub fn reload_diagnostics(&mut self) {
        match espanso_config::load(&self.config_dir) {
            Ok((_, _, non_fatal_errors)) => {
                self.fatal_error = None;
                self.diagnostics = non_fatal_errors
                    .into_iter()
                    .map(|set| map_non_fatal_set(&self.config_dir, set))
                    .collect();
            }
            Err(fatal) => {
                let message = format!("{fatal:#}");
                self.fatal_error = Some(message.clone());
                let (file, name) = resolve_default_config_path(&self.config_dir);
                self.diagnostics = vec![DiagnosticItem {
                    file,
                    display_name: name.to_string(),
                    is_config_file: true,
                    errors: vec![format!("Fatal error: {message}")],
                }];
            }
        }
    }

    pub fn reload_logs(&mut self) {
        self.reload_logs_if_changed();
    }

    pub fn reload_logs_if_changed(&mut self) {
        let log_path = self.runtime_dir.join(LOG_FILE_NAME);
        if let Some(stamp) = self
            .last_log_stamp
            .filter(|_| self.log_file_exists && self.log_read_error.is_none())
        {
            if let Ok(meta) = std::fs::metadata(&log_path) {
                if stamp == stamp_from_metadata(&meta) {
                    return;
                }
            }
        }
        match read_tail_log_entries(&log_path, MAX_LOG_LINES, MAX_LOG_TAIL_BYTES) {
            Ok(Some(read)) => {
                self.log_file_exists = true;
                self.log_entries = read.entries;
                self.log_truncated = read.truncated;
                self.log_read_error = None;
                self.last_log_stamp = Some(read.stamp);
            }
            Ok(None) => self.reset_logs(false, None),
            Err(err) => self.reset_logs(true, Some(err)),
        }
    }

    fn reset_logs(&mut self, file_exists: bool, error: Option<String>) {
        self.log_file_exists = file_exists;
        self.log_entries.clear();
        self.log_truncated = false;
        self.log_read_error = error;
        self.last_log_stamp = None;
    }

    pub fn reload_stats(&mut self) {
        self.stats = load_stats_readonly(&self.config_dir, self.stats_period);
    }

    #[must_use]
    pub fn total_diagnostic_errors(&self) -> usize {
        self.diagnostics.iter().map(|item| item.errors.len()).sum()
    }

    #[must_use]
    pub fn filtered_log_entries(&self) -> Vec<&LogEntry> {
        let query_lower = self.log_search_query.trim().to_lowercase();
        self.log_entries
            .iter()
            .filter(|e| self.level_filter.matches(e.level))
            .filter(|e| query_lower.is_empty() || e.raw.to_lowercase().contains(&query_lower))
            .collect()
    }

    #[must_use]
    pub fn visible_log_entries(&self) -> (Vec<&LogEntry>, usize) {
        let filtered = self.filtered_log_entries();
        let total = filtered.len();
        let start = total.saturating_sub(self.visible_log_limit);
        (filtered[start..].to_vec(), total)
    }

    #[must_use]
    pub fn build_diagnostic_summary(&self, version: &str, status: &WorkerStatusSnapshot) -> String {
        self.build_diagnostic_summary_with_home(version, status, dirs::home_dir().as_deref())
    }

    pub(super) fn build_diagnostic_summary_with_home(
        &self,
        version: &str,
        status: &WorkerStatusSnapshot,
        home_dir: Option<&Path>,
    ) -> String {
        let daemon_state = match &status.daemon_state {
            DaemonState::Running => "Running".to_string(),
            DaemonState::Disabled => "Paused (Disabled)".to_string(),
            DaemonState::SecureInput(Some(app)) => format!("SecureInput ({app})"),
            DaemonState::SecureInput(None) => "SecureInput".to_string(),
            DaemonState::Stopped => "Stopped".to_string(),
        };
        let recent = &self.log_entries[self
            .log_entries
            .len()
            .saturating_sub(DIAGNOSTIC_LOG_TAIL_LINES)..];
        let mut out = format!(
            "# Espanso Diagnostic Summary\n- Espanso Version: {version}\n- OS / Arch: {} / {}\n\
             - Daemon State: {daemon_state}\n- Daemon Process Running: {}\n- Loaded Matches: {}\n\
             - Worker Non-Fatal Errors: {}\n- Config Directory: {}\n- Runtime Directory: {}\n\
             - Active Validation Errors: {}\n",
            std::env::consts::OS,
            std::env::consts::ARCH,
            status.is_daemon_running,
            status.loaded_match_count,
            status.non_fatal_error_count,
            sanitize_path_home(&self.config_dir, home_dir),
            sanitize_path_home(&self.runtime_dir, home_dir),
            self.total_diagnostic_errors()
        );
        if let Some(fatal) = &self.fatal_error {
            let s = sanitize_text_home(fatal, home_dir);
            let _ = writeln!(out, "- Fatal Config Error: {s}");
        }
        if !self.diagnostics.is_empty() {
            out.push_str("\n## Validation Diagnostics\n");
            for item in &self.diagnostics {
                let name = sanitize_text_home(&item.display_name, home_dir);
                let _ = writeln!(out, "- {name}");
                for err in &item.errors {
                    let _ = writeln!(out, "  - {}", sanitize_text_home(err, home_dir));
                }
            }
        }
        let _ = writeln!(out, "\n## Recent Logs (last {} lines)", recent.len());
        if recent.is_empty() {
            out.push_str("(no log lines available)\n");
        } else {
            out.push_str("```text\n");
            for entry in recent {
                let _ = writeln!(out, "{}", sanitize_text_home(&entry.raw, home_dir));
            }
            out.push_str("```\n");
        }
        out
    }
}

pub fn update(
    state: &mut LogsState,
    message: LogsMessage,
    version: &str,
    status: &WorkerStatusSnapshot,
) -> LogsEffect {
    match message {
        LogsMessage::SelectTab(tab) => {
            state.active_tab = tab;
            match tab {
                LogsTab::Diagnostics => state.reload_diagnostics(),
                LogsTab::Logs => state.reload_logs(),
                LogsTab::Stats => state.reload_stats(),
            }
        }
        LogsMessage::RefreshDiagnostics => state.reload_diagnostics(),
        LogsMessage::RefreshLogs => {
            state.last_log_stamp = None;
            state.reload_logs();
        }
        LogsMessage::SetLevelFilter(filter) => {
            state.level_filter = filter;
            state.visible_log_limit = LOG_PAGE_SIZE;
        }
        LogsMessage::SearchChanged(query) => {
            state.log_search_query = query;
            state.visible_log_limit = LOG_PAGE_SIZE;
        }
        LogsMessage::ShowMoreLogs => {
            state.visible_log_limit = state.visible_log_limit.saturating_add(LOG_PAGE_SIZE);
        }
        LogsMessage::CopyDiagnosticSummary => {
            return LogsEffect::CopyToClipboard(state.build_diagnostic_summary(version, status));
        }
        LogsMessage::OpenRawFile {
            path,
            is_config_file,
        } => {
            return LogsEffect::OpenRawFile {
                path,
                is_config_file,
            };
        }
        LogsMessage::SelectStatsPeriod(period) => {
            state.stats_period = period;
            state.reload_stats();
        }
        LogsMessage::RefreshStats => state.reload_stats(),
    }
    LogsEffect::None
}

fn resolve_default_config_path(config_dir: &Path) -> (PathBuf, &'static str) {
    let cfg_dir = config_dir.join("config");
    let (yml, yaml) = (cfg_dir.join("default.yml"), cfg_dir.join("default.yaml"));
    if !yml.is_file() && yaml.is_file() {
        (yaml, "config/default.yaml")
    } else {
        (yml, "config/default.yml")
    }
}

fn map_non_fatal_set(config_dir: &Path, set: NonFatalErrorSet) -> DiagnosticItem {
    let rel_path = set
        .file
        .strip_prefix(config_dir)
        .ok()
        .map(Path::to_path_buf)
        .or_else(|| {
            let file_canon = std::fs::canonicalize(&set.file).ok()?;
            let root_canon = std::fs::canonicalize(config_dir).ok()?;
            file_canon
                .strip_prefix(root_canon)
                .ok()
                .map(Path::to_path_buf)
        });
    let is_config_file = rel_path
        .as_deref()
        .and_then(|r| r.components().next())
        .is_some_and(|c| c.as_os_str() == "config");
    let display_name = rel_path
        .as_deref()
        .unwrap_or(&set.file)
        .to_string_lossy()
        .replace('\\', "/");
    let errors = set
        .errors
        .into_iter()
        .map(|r| {
            let lvl = if matches!(r.level, ErrorLevel::Error) {
                "Error"
            } else {
                "Warning"
            };
            format!("{lvl}: {:#}", r.error)
        })
        .collect();
    DiagnosticItem {
        file: set.file,
        display_name,
        is_config_file,
        errors,
    }
}

fn sanitize_path_home(path: &Path, home_dir: Option<&Path>) -> String {
    if let Some(rel) = home_dir.and_then(|h| path.strip_prefix(h).ok()) {
        let rel_str = rel.to_string_lossy();
        return if rel_str.is_empty() {
            "~".to_string()
        } else {
            format!("~/{}", rel_str.replace('\\', "/"))
        };
    }
    sanitize_text_home(&path.to_string_lossy(), home_dir)
}

#[must_use]
pub fn sanitize_text_home(text: &str, home_dir: Option<&Path>) -> String {
    sanitize_text_home_with_case(text, home_dir, cfg!(windows))
}

pub(super) fn sanitize_text_home_with_case(
    text: &str,
    home_dir: Option<&Path>,
    case_insensitive: bool,
) -> String {
    let Some(trimmed) = home_dir
        .map(|h| h.to_string_lossy().trim_end_matches(['/', '\\']).to_owned())
        .filter(|s| !s.is_empty())
    else {
        return text.to_string();
    };
    let mut out = String::with_capacity(text.len());
    let mut cursor = 0;
    while cursor < text.len() {
        let rest = &text[cursor..];
        let matched = if case_insensitive {
            rest.get(..trimmed.len())
                .is_some_and(|p| p.eq_ignore_ascii_case(&trimmed))
        } else {
            rest.starts_with(&trimmed)
        };
        if matched {
            let after_idx = cursor + trimmed.len();
            let next_ch = text[after_idx..].chars().next();
            if !matches!(next_ch, Some(c) if c.is_ascii_alphanumeric() || c == '_' || c == '-') {
                out.push('~');
                cursor = after_idx;
                continue;
            }
        }
        let ch = rest.chars().next().expect("cursor < text.len()");
        out.push(ch);
        cursor += ch.len_utf8();
    }
    out
}
