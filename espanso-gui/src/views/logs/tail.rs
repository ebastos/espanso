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

use std::collections::VecDeque;
use std::fs::{File, Metadata};
use std::io::{self, BufRead, BufReader, Seek, SeekFrom};
use std::path::Path;
use std::time::SystemTime;

pub const MAX_LOG_LINES: usize = 800;
pub const MAX_LOG_TAIL_BYTES: u64 = 512 * 1024;
pub type LogFileStamp = (u64, Option<SystemTime>);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LogLevelFilter {
    #[default]
    All,
    Error,
    Warn,
    Info,
}

impl LogLevelFilter {
    pub const ALL: [Self; 4] = [Self::All, Self::Error, Self::Warn, Self::Info];

    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::All => "All",
            Self::Error => "Error",
            Self::Warn => "Warn",
            Self::Info => "Info",
        }
    }

    #[must_use]
    pub const fn matches(self, level: LogLevel) -> bool {
        match self {
            Self::All => true,
            Self::Error => matches!(level, LogLevel::Error),
            Self::Warn => matches!(level, LogLevel::Warn),
            Self::Info => matches!(level, LogLevel::Info),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LogLevel {
    Error,
    Warn,
    Info,
    Debug,
    Other,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LogEntry {
    pub level: LogLevel,
    pub raw: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TailLogRead {
    pub entries: Vec<LogEntry>,
    pub truncated: bool,
    pub stamp: LogFileStamp,
}

#[must_use]
pub fn stamp_from_metadata(meta: &Metadata) -> LogFileStamp {
    (meta.len(), meta.modified().ok())
}

#[must_use]
pub fn parse_log_level(line: &str) -> LogLevel {
    let mut rest = strip_timestamp_prefix(line);
    // `simplelog` emits `HH:MM:SS [subcommand(pid)] [LEVEL] payload...`.
    // Inspect up to two leading bracketed header tokens without scanning payload.
    for _ in 0..2 {
        let Some((token, after)) = rest.strip_prefix('[').and_then(|s| s.split_once(']')) else {
            break;
        };
        if let Some(level) = parse_level_keyword(token.trim()) {
            return level;
        }
        rest = after.trim_start();
    }
    if let Some(colon_idx) = rest.find(':').filter(|&idx| idx <= 7) {
        if let Some(level) = parse_level_keyword(rest[..colon_idx].trim()) {
            return level;
        }
    }
    LogLevel::Other
}

fn strip_timestamp_prefix(line: &str) -> &str {
    let mut s = line.trim_start();
    for _ in 0..2 {
        let Some(idx) = s.find(char::is_whitespace) else {
            break;
        };
        let tok = &s[..idx];
        let is_ts = tok.starts_with(|c: char| c.is_ascii_digit())
            && (tok.contains(':') || tok.contains('-'))
            && tok.bytes().all(|b| {
                b.is_ascii_digit() || matches!(b, b':' | b'-' | b'.' | b'T' | b'Z' | b'+')
            });
        if !is_ts {
            break;
        }
        s = s[idx..].trim_start();
    }
    s
}

fn parse_level_keyword(token: &str) -> Option<LogLevel> {
    if token.eq_ignore_ascii_case("error") {
        Some(LogLevel::Error)
    } else if token.eq_ignore_ascii_case("warn") || token.eq_ignore_ascii_case("warning") {
        Some(LogLevel::Warn)
    } else if token.eq_ignore_ascii_case("info") {
        Some(LogLevel::Info)
    } else if token.eq_ignore_ascii_case("debug") || token.eq_ignore_ascii_case("trace") {
        Some(LogLevel::Debug)
    } else {
        None
    }
}

pub fn read_tail_log_entries(
    path: &Path,
    max_lines: usize,
    max_tail_bytes: u64,
) -> Result<Option<TailLogRead>, String> {
    let err_ctx = |op: &str, err: io::Error| format!("Failed to {op} {}: {err}", path.display());
    let mut file = match File::open(path) {
        Ok(file) => file,
        Err(err) if err.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(err) => return Err(err_ctx("open", err)),
    };
    let meta = file.metadata().map_err(|err| err_ctx("stat", err))?;
    let (file_len, stamp) = (meta.len(), stamp_from_metadata(&meta));

    let mut truncated = file_len > max_tail_bytes;
    if truncated {
        file.seek(SeekFrom::Start(file_len - max_tail_bytes))
            .map_err(|err| err_ctx("seek", err))?;
    }

    let mut reader = BufReader::new(file);
    let mut queue = VecDeque::with_capacity(max_lines.min(1024));
    let mut buf = Vec::new();
    if truncated && read_next(&mut reader, &mut buf, path)? > 0 {
        let rem = reader.fill_buf().map_err(|e| err_ctx("read", e))?;
        if !buf.ends_with(b"\n") || rem.is_empty() {
            push_raw_line(&mut queue, &mut buf, max_lines, &mut truncated);
        }
    }
    while read_next(&mut reader, &mut buf, path)? > 0 {
        push_raw_line(&mut queue, &mut buf, max_lines, &mut truncated);
    }
    Ok(Some(TailLogRead {
        entries: queue.into_iter().collect(),
        truncated,
        stamp,
    }))
}

fn read_next(
    reader: &mut BufReader<File>,
    buf: &mut Vec<u8>,
    path: &Path,
) -> Result<usize, String> {
    buf.clear();
    reader
        .read_until(b'\n', buf)
        .map_err(|e| format!("Failed to read {}: {e}", path.display()))
}

fn push_raw_line(
    queue: &mut VecDeque<LogEntry>,
    buf: &mut Vec<u8>,
    max_lines: usize,
    truncated: &mut bool,
) {
    if max_lines == 0 {
        *truncated = true;
        return;
    }
    while matches!(buf.last(), Some(b'\n' | b'\r')) {
        buf.pop();
    }
    let line = String::from_utf8_lossy(buf).into_owned();
    if queue.len() >= max_lines {
        queue.pop_front();
        *truncated = true;
    }
    queue.push_back(LogEntry {
        level: parse_log_level(&line),
        raw: line,
    });
}
