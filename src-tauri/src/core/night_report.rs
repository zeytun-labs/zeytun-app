//! Night Report: notices that nobody used the computer for hours at night,
//! and sums up what was online meanwhile.

use std::{
    collections::{HashMap, HashSet},
    path::Path,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

use rusqlite::{params, Connection, OptionalExtension};
use serde::Serialize;

use super::{
    dto::UsageBucket,
    storage::StorageError,
    usage_detail::{open, scan, UsageFilter, UsageSpan},
};

const HOUR: i64 = 3600;
/// The night on the user's clock, and how much of it has to be in the time away.
const NIGHT_END: i64 = 8 * HOUR;
const NIGHT_LEAST: i64 = 2 * HOUR;
/// Getting up for a moment doesn't start a new night.
const SAME_NIGHT_GAP: i64 = HOUR;
/// Without some history every app would be "new".
const HISTORY_LEAST: i64 = 7 * 24 * HOUR;
/// Bytes under which nothing worth a message happened.
pub const QUIET_BYTES: i64 = 20 * 1024 * 1024;
/// Length of one point of the chart.
const SLOT: i64 = 300;

pub fn now_secs() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

/// Finds the times nobody was there, from readings of the idle time.
///
/// The idle time stops while a Mac sleeps, so "now minus idle" alone would say
/// someone was there when it wakes by itself at night. Only a reading that is
/// lower than the last one plus the time since then means a real touch.
#[derive(Debug, Default)]
pub struct AwayTracker {
    last: Option<Reading>,
}

#[derive(Debug)]
struct Reading {
    at: Instant,
    idle: u64,
    /// When someone was there last, in seconds since 1970.
    active_at: i64,
}

impl AwayTracker {
    /// Returns the time away when someone just came back after `least` seconds.
    pub fn observe(&mut self, idle: u64, at: Instant, now: i64, least: i64) -> Option<(i64, i64)> {
        const SLACK: u64 = 2;
        let seen = now - idle as i64;
        let Some(last) = &mut self.last else {
            self.last = Some(Reading {
                at,
                idle,
                active_at: seen,
            });
            return None;
        };
        let expected = last.idle + at.saturating_duration_since(last.at).as_secs();
        let touched = idle + SLACK < expected;
        last.at = at;
        last.idle = idle;
        if !touched {
            return None;
        }
        let left = last.active_at;
        last.active_at = seen.max(left);
        (seen - left >= least).then_some((left, seen))
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct NightRow {
    pub id: i64,
    pub started_at: i64,
    pub ended_at: i64,
    pub apps: i64,
    pub sites: i64,
    pub bytes: i64,
    pub new_apps: Vec<String>,
}

impl NightRow {
    pub fn is_quiet(&self) -> bool {
        self.bytes < QUIET_BYTES && self.new_apps.is_empty()
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct NightApp {
    pub name: String,
    pub proxy_bytes: i64,
    pub direct_bytes: i64,
    pub sites: usize,
    /// The site and the group that got the most.
    pub top_site: String,
    pub tag: String,
    /// Slots counted from the start of the night.
    pub first: i64,
    pub last: i64,
    pub peak: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct NightDetail {
    #[serde(flatten)]
    pub row: NightRow,
    pub slot_secs: i64,
    /// Bytes of each slot; empty ones are left out.
    pub slots: Vec<UsageBucket>,
    pub list: Vec<NightApp>,
}

fn span_of(started_at: i64, ended_at: i64) -> UsageSpan {
    UsageSpan {
        // Traffic is stored by the minute.
        since: started_at.div_euclid(60) * 60,
        until: ended_at,
    }
}

#[derive(Default)]
struct AppSum {
    proxy: i64,
    direct: i64,
    sites: HashMap<String, i64>,
    tags: HashMap<String, i64>,
    slots: HashMap<i64, i64>,
}

fn biggest(sums: &HashMap<String, i64>) -> String {
    sums.iter()
        .max_by(|a, b| a.1.cmp(b.1).then_with(|| b.0.cmp(a.0)))
        .map(|(name, _)| name.clone())
        .unwrap_or_default()
}

fn read(
    conn: &Connection,
    span: UsageSpan,
) -> Result<(Vec<UsageBucket>, Vec<NightApp>, usize), StorageError> {
    let mut slots: HashMap<i64, UsageBucket> = HashMap::new();
    let mut apps: HashMap<String, AppSum> = HashMap::new();
    let mut sites: HashSet<String> = HashSet::new();
    scan(
        conn,
        span,
        &UsageFilter::default(),
        &mut HashMap::new(),
        |found| {
            let index = found.row.at / SLOT;
            let bytes = found.row.bytes;
            let slot = slots.entry(index).or_insert(UsageBucket {
                index,
                proxy_bytes: 0,
                direct_bytes: 0,
            });
            if !apps.contains_key(found.app) {
                apps.insert(found.app.to_string(), AppSum::default());
            }
            let app = apps.get_mut(found.app).expect("inserted above");
            if found.row.is_proxy {
                slot.proxy_bytes += bytes;
                app.proxy += bytes;
            } else {
                slot.direct_bytes += bytes;
                app.direct += bytes;
            }
            *app.sites.entry(found.site.to_string()).or_default() += bytes;
            *app.tags.entry(found.tag.to_string()).or_default() += bytes;
            *app.slots.entry(index).or_default() += bytes;
            sites.insert(found.site.to_string());
        },
    )?;
    let mut slots: Vec<_> = slots.into_values().collect();
    slots.sort_by_key(|slot| slot.index);
    let mut apps: Vec<_> = apps
        .into_iter()
        .map(|(name, sum)| NightApp {
            name,
            proxy_bytes: sum.proxy,
            direct_bytes: sum.direct,
            sites: sum.sites.len(),
            top_site: biggest(&sum.sites),
            tag: biggest(&sum.tags),
            first: sum.slots.keys().min().copied().unwrap_or(0),
            last: sum.slots.keys().max().copied().unwrap_or(0),
            peak: sum
                .slots
                .iter()
                .max_by(|a, b| a.1.cmp(b.1).then_with(|| b.0.cmp(a.0)))
                .map_or(0, |(index, _)| *index),
        })
        .collect();
    apps.sort_by(|a, b| {
        (b.proxy_bytes + b.direct_bytes)
            .cmp(&(a.proxy_bytes + a.direct_bytes))
            .then_with(|| a.name.cmp(&b.name))
    });
    Ok((slots, apps, sites.len()))
}

/// Midnight on the user's clock, on the day of `ts`.
fn midnight(conn: &Connection, ts: i64) -> Result<i64, StorageError> {
    Ok(conn.query_row(
        "SELECT CAST(strftime('%s', ?1, 'unixepoch', 'localtime', 'start of day', 'utc') AS INTEGER)",
        params![ts],
        |row| row.get(0),
    )?)
}

fn first_time(conn: &Connection, app: &str, since: i64) -> Result<bool, StorageError> {
    let known: bool = conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM traffic_analytics WHERE ts_minute < ?1 AND process = ?2)",
        params![since, app],
        |row| row.get(0),
    )?;
    Ok(!known)
}

const COLUMNS: &str = "id, started_at, ended_at, apps, sites, bytes, new_apps";

fn to_row(row: &rusqlite::Row) -> rusqlite::Result<NightRow> {
    Ok(NightRow {
        id: row.get(0)?,
        started_at: row.get(1)?,
        ended_at: row.get(2)?,
        apps: row.get(3)?,
        sites: row.get(4)?,
        bytes: row.get(5)?,
        new_apps: serde_json::from_str(&row.get::<_, String>(6)?).unwrap_or_default(),
    })
}

/// Stores a report for the time away. `None` when it wasn't a night, or when
/// nothing was online.
pub fn record(
    path: &Path,
    started_at: i64,
    ended_at: i64,
) -> Result<Option<NightRow>, StorageError> {
    let conn = open(path)?;
    let start_of_day = midnight(&conn, ended_at)?;
    let end_of_night = start_of_day + NIGHT_END;
    if started_at >= end_of_night {
        return Ok(None);
    }
    let before = conn
        .query_row(
            &format!("SELECT {COLUMNS} FROM night_report ORDER BY ended_at DESC LIMIT 1"),
            [],
            to_row,
        )
        .optional()?
        .filter(|row| row.ended_at >= start_of_day && started_at - row.ended_at <= SAME_NIGHT_GAP);
    let started_at = before
        .as_ref()
        .map_or(started_at, |row| row.started_at.min(started_at));
    if ended_at.min(end_of_night) - started_at.max(start_of_day) < NIGHT_LEAST {
        return Ok(None);
    }

    let span = span_of(started_at, ended_at);
    let (_, apps, sites) = read(&conn, span)?;
    let bytes: i64 = apps
        .iter()
        .map(|app| app.proxy_bytes + app.direct_bytes)
        .sum();
    if bytes == 0 {
        return Ok(None);
    }
    let first: i64 = conn.query_row("SELECT MIN(ts_minute) FROM traffic_analytics", [], |row| {
        row.get(0)
    })?;
    let mut new_apps = Vec::new();
    if first <= span.since - HISTORY_LEAST {
        for app in &apps {
            // "System" and "" are not one app.
            if !matches!(app.name.as_str(), "" | "System")
                && first_time(&conn, &app.name, span.since)?
            {
                new_apps.push(app.name.clone());
            }
        }
    }

    let id = before.map(|row| row.id);
    conn.execute(
        "INSERT OR REPLACE INTO night_report (id, started_at, ended_at, apps, sites, bytes, new_apps)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        params![
            id,
            started_at,
            ended_at,
            apps.len() as i64,
            sites as i64,
            bytes,
            serde_json::to_string(&new_apps).unwrap_or_else(|_| "[]".into())
        ],
    )?;
    Ok(Some(NightRow {
        id: id.unwrap_or_else(|| conn.last_insert_rowid()),
        started_at,
        ended_at,
        apps: apps.len() as i64,
        sites: sites as i64,
        bytes,
        new_apps,
    }))
}

/// The newest nights first.
pub fn list(path: &Path) -> Result<Vec<NightRow>, StorageError> {
    let conn = open(path)?;
    let mut stmt = conn.prepare(&format!(
        "SELECT {COLUMNS} FROM night_report ORDER BY ended_at DESC LIMIT 60"
    ))?;
    let rows = stmt.query_map([], to_row)?.collect::<Result<Vec<_>, _>>()?;
    Ok(rows)
}

pub fn detail(path: &Path, id: i64) -> Result<Option<NightDetail>, StorageError> {
    let conn = open(path)?;
    let Some(row) = conn
        .query_row(
            &format!("SELECT {COLUMNS} FROM night_report WHERE id = ?1"),
            params![id],
            to_row,
        )
        .optional()?
    else {
        return Ok(None);
    };
    let (slots, list, _) = read(&conn, span_of(row.started_at, row.ended_at))?;
    Ok(Some(NightDetail {
        row,
        slot_secs: SLOT,
        slots,
        list,
    }))
}

/// What the user chose under Usage > Reports. Off until the page tells us.
#[derive(Debug, Clone, Copy, Default)]
pub struct NightSettings {
    pub enabled: bool,
    pub away_secs: i64,
    pub skip_quiet: bool,
}

#[derive(Default)]
pub struct NightState {
    pub settings: std::sync::Mutex<NightSettings>,
    /// The report the message is about.
    pub shown: std::sync::Mutex<Option<i64>>,
}

impl NightState {
    pub fn settings(&self) -> NightSettings {
        *self
            .settings
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }
}

const POLL: Duration = Duration::from_secs(30);

/// Watches until the app ends; it only reads, so nothing has to be stopped.
pub fn start(app: tauri::AppHandle, path: std::path::PathBuf) {
    use tauri::Manager;
    tauri::async_runtime::spawn(async move {
        let mut tracker = AwayTracker::default();
        loop {
            tokio::time::sleep(POLL).await;
            let settings = app.state::<NightState>().settings();
            if !settings.enabled {
                tracker = AwayTracker::default();
                continue;
            }
            // On Linux this runs a program, so not on the async threads.
            let idle = tauri::async_runtime::spawn_blocking(crate::adapters::idle::idle_seconds)
                .await
                .ok()
                .flatten();
            let Some(idle) = idle else { continue };
            let Some((left, back)) =
                tracker.observe(idle, Instant::now(), now_secs(), settings.away_secs)
            else {
                continue;
            };
            // Traffic is written every 30 seconds; the last of it may be on its way.
            tokio::time::sleep(POLL).await;
            let path = path.clone();
            match tauri::async_runtime::spawn_blocking(move || record(&path, left, back)).await {
                Ok(Ok(Some(row))) => {
                    crate::night_window::changed(&app);
                    if !(settings.skip_quiet && row.is_quiet()) {
                        crate::night_window::show(&app, row.id);
                    }
                }
                Ok(Ok(None)) => {}
                Ok(Err(error)) => crate::clog!("[night-report] {error}"),
                Err(error) => crate::clog!("[night-report] {error}"),
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::{
        dto::TrafficDelta,
        storage::{Db, Storage},
    };

    #[test]
    fn notices_when_someone_comes_back() {
        let mut tracker = AwayTracker::default();
        let start = Instant::now();
        let at = |secs: u64| start + Duration::from_secs(secs);
        let least = 3 * HOUR;
        assert_eq!(tracker.observe(5, at(0), 1_000, least), None);
        // Still working, then gone.
        assert_eq!(tracker.observe(3, at(30), 1_030, least), None);
        assert_eq!(tracker.observe(33, at(60), 1_060, least), None);
        assert_eq!(tracker.observe(7_233, at(7_260), 8_260, least), None);
        assert_eq!(tracker.observe(14_433, at(14_460), 15_460, least), None);
        assert_eq!(
            tracker.observe(10, at(14_490), 15_490, least),
            Some((1_027, 15_480))
        );
        // A short break is not one.
        assert_eq!(tracker.observe(600, at(15_090), 16_090, least), None);
        assert_eq!(tracker.observe(1, at(15_120), 16_120, least), None);
    }

    #[test]
    fn waking_up_by_itself_is_not_coming_back() {
        let mut tracker = AwayTracker::default();
        let start = Instant::now();
        let at = |secs: u64| start + Duration::from_secs(secs);
        let least = 3 * HOUR;
        tracker.observe(0, at(0), 0, least);
        assert_eq!(tracker.observe(600, at(600), 600, least), None);
        // Asleep for 5 hours: the clock went on, the idle time did not.
        assert_eq!(tracker.observe(630, at(630), 18_630, least), None);
        assert_eq!(
            tracker.observe(4, at(660), 25_000, least),
            Some((0, 24_996))
        );
    }

    #[test]
    fn sums_up_a_night_once() {
        let dir = std::env::temp_dir().join(format!("zeytun-night-{}", uuid::Uuid::new_v4()));
        let path = dir.join("zeytun.db");
        let db = Db::new(path.clone());
        db.list_profiles().expect("migrate");
        let day = midnight(&open(&path).expect("open"), 1_800_000_000).expect("midnight");
        let delta = |ts: i64, domain: &str, process: &str, is_proxy, bytes| TrafficDelta {
            ts_minute: ts / 60 * 60,
            domain: domain.into(),
            policy: "n1".into(),
            route: if is_proxy { "main" } else { "direct" }.into(),
            process: process.into(),
            is_proxy,
            up_bytes: 0,
            down_bytes: bytes,
        };
        // Nothing was online yet.
        assert_eq!(
            record(&path, day + HOUR, day + 6 * HOUR).expect("record"),
            None
        );
        db.record_traffic_batch(&[
            delta(day - 10 * 24 * HOUR, "a.com", "Mail", true, 5),
            delta(day + HOUR, "x.a.com:443", "Mail", true, 100),
            delta(day + 2 * HOUR, "b.com", "Steam", false, 30_000_000),
            delta(day + 2 * HOUR + 600, "c.com", "Steam", true, 10),
            delta(day + 7 * HOUR, "d.com", "Later", true, 1),
        ])
        .expect("traffic");

        // An afternoon is not a night.
        let noon = day + 12 * HOUR;
        assert_eq!(record(&path, noon, noon + 4 * HOUR).expect("record"), None);

        let row = record(&path, day + HOUR, day + 6 * HOUR)
            .expect("record")
            .expect("a report");
        assert_eq!((row.apps, row.sites), (2, 3));
        assert_eq!(row.new_apps, ["Steam"]);
        assert!(!row.is_quiet());

        // Back to bed: the same night goes on.
        let more = record(&path, day + 6 * HOUR + 300, day + 9 * HOUR)
            .expect("record")
            .expect("a report");
        assert_eq!((more.id, more.started_at), (row.id, row.started_at));
        assert_eq!(more.apps, 3);
        assert_eq!(list(&path).expect("list"), std::slice::from_ref(&more));

        let detail = detail(&path, row.id).expect("detail").expect("found");
        assert_eq!(detail.list[0].name, "Steam");
        assert_eq!(detail.list[0].tag, "direct");
        assert_eq!((detail.list[0].peak, detail.list[0].last), (12, 14));
        assert_eq!(
            detail
                .slots
                .iter()
                .map(|slot| slot.index)
                .collect::<Vec<_>>(),
            [0, 12, 14, 72]
        );

        drop(db);
        std::fs::remove_dir_all(dir).expect("clean up");
    }
}
