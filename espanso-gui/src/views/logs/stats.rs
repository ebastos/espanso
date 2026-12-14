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

use std::path::Path;
use std::time::Duration;

use rusqlite::{Connection, OpenFlags};

const STATS_DB_FILE_NAME: &str = "stats.db";
const TOP_TRIGGERS_LIMIT: i64 = 20;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum StatsPeriod {
    Today,
    Week,
    Month,
    Year,
    #[default]
    All,
}

impl StatsPeriod {
    pub const ALL: [Self; 5] = [Self::Today, Self::Week, Self::Month, Self::Year, Self::All];

    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Today => "Today",
            Self::Week => "Week",
            Self::Month => "Month",
            Self::Year => "Year",
            Self::All => "All",
        }
    }

    #[must_use]
    pub const fn sql_time_filter(self) -> &'static str {
        match self {
            Self::Today => "AND timestamp >= datetime('now', 'start of day')",
            Self::Week => "AND timestamp >= datetime('now', '-7 days')",
            Self::Month => "AND timestamp >= datetime('now', '-30 days')",
            Self::Year => "AND timestamp >= datetime('now', '-365 days')",
            Self::All => "",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TopTriggerStat {
    pub trigger: String,
    pub count: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct StatsSnapshot {
    pub db_exists: bool,
    pub total_expansions: i64,
    pub unique_triggers: i64,
    pub top_triggers: Vec<TopTriggerStat>,
    pub error: Option<String>,
}

#[must_use]
pub fn load_stats_readonly(config_dir: &Path, period: StatsPeriod) -> StatsSnapshot {
    let db_path = config_dir.join(STATS_DB_FILE_NAME);
    if !db_path.exists() {
        return StatsSnapshot {
            db_exists: false,
            total_expansions: 0,
            unique_triggers: 0,
            top_triggers: Vec::new(),
            error: None,
        };
    }

    match query_stats_readonly(&db_path, period) {
        Ok(snapshot) => snapshot,
        Err(err) => StatsSnapshot {
            db_exists: true,
            total_expansions: 0,
            unique_triggers: 0,
            top_triggers: Vec::new(),
            error: Some(err),
        },
    }
}

pub(super) fn open_stats_connection(db_path: &Path) -> Result<Connection, String> {
    // `stats.db` uses WAL mode; opening with `SQLITE_OPEN_READ_ONLY` fails
    // with `SQLITE_READONLY` when an uncheckpointed `-wal` exists after a crash.
    // Open RW so SQLite can recover WAL, then immediately enforce `query_only`.
    let rw_flags = OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NO_MUTEX;
    let conn = match Connection::open_with_flags(db_path, rw_flags) {
        Ok(conn) => conn,
        Err(rw_err) => {
            let ro_flags = OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX;
            Connection::open_with_flags(db_path, ro_flags).map_err(|ro_err| {
                format!("Failed to open stats.db (rw: {rw_err}; ro fallback: {ro_err})")
            })?
        }
    };
    let _ = conn.busy_timeout(Duration::from_millis(250));
    conn.execute_batch("PRAGMA query_only = ON;")
        .map_err(|err| format!("Failed to enable SQLite query_only mode: {err}"))?;
    Ok(conn)
}

fn query_stats_readonly(db_path: &Path, period: StatsPeriod) -> Result<StatsSnapshot, String> {
    let conn = open_stats_connection(db_path)?;
    let time_filter = period.sql_time_filter();

    let summary_sql = format!(
        "SELECT COUNT(*), COUNT(DISTINCT trigger_id) FROM expansions WHERE 1=1 {time_filter}"
    );
    let (total_expansions, unique_triggers): (i64, i64) = conn
        .query_row(&summary_sql, [], |row| Ok((row.get(0)?, row.get(1)?)))
        .map_err(|err| format!("Failed to query expansion summary: {err}"))?;

    let top_sql = format!(
        "SELECT t.name, COUNT(*) AS cnt FROM expansions e JOIN triggers t ON e.trigger_id = t.id WHERE 1=1 {time_filter} GROUP BY t.id ORDER BY cnt DESC, t.name ASC LIMIT ?1"
    );
    let mut stmt = conn
        .prepare(&top_sql)
        .map_err(|err| format!("Failed to prepare top triggers query: {err}"))?;
    let mut rows = stmt
        .query([TOP_TRIGGERS_LIMIT])
        .map_err(|err| format!("Failed to query top triggers: {err}"))?;

    let mut top_triggers = Vec::new();
    while let Some(row) = rows
        .next()
        .map_err(|err| format!("Failed to read stats row: {err}"))?
    {
        let trigger: String = row
            .get(0)
            .map_err(|err| format!("Failed to decode trigger column: {err}"))?;
        let count: i64 = row
            .get(1)
            .map_err(|err| format!("Failed to decode count column: {err}"))?;
        top_triggers.push(TopTriggerStat { trigger, count });
    }

    Ok(StatsSnapshot {
        db_exists: true,
        total_expansions,
        unique_triggers,
        top_triggers,
        error: None,
    })
}
