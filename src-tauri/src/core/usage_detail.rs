//! Numbers behind the Usage page: one pass over the stored traffic of a period,
//! added up by hour, app, website and group at the same time.

use std::{collections::HashMap, net::IpAddr, path::Path, time::Duration};

use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};

use super::{dto::UsageBucket, storage::StorageError};

const HOUR: i64 = 3600;
const DAY: i64 = 24 * HOUR;
/// Longer lists are cut; the hours always count everything.
const MAX_ENTRIES: usize = 300;

/// Seconds since 1970, `until` not included.
#[derive(Debug, Clone, Copy, Deserialize)]
pub struct UsageSpan {
    pub since: i64,
    pub until: i64,
}

/// Count only this app, website or these groups. Unset means all.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct UsageFilter {
    pub app: Option<String>,
    pub site: Option<String>,
    pub tags: Option<Vec<String>>,
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct UsageEntry {
    pub name: String,
    pub proxy_bytes: i64,
    pub direct_bytes: i64,
    /// Bytes of each day of the period.
    pub days: Vec<i64>,
    /// Bytes in the period this one is compared with.
    pub before: i64,
}

impl UsageEntry {
    fn total(&self) -> i64 {
        self.proxy_bytes + self.direct_bytes
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct UsageFlow {
    pub app: String,
    pub tag: String,
    pub bytes: i64,
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct UsageDetail {
    /// When the oldest stored traffic is from.
    pub first_ts: Option<i64>,
    /// Hours counted from `since`; empty ones are left out.
    pub hours: Vec<UsageBucket>,
    pub before: i64,
    pub apps: Vec<UsageEntry>,
    pub sites: Vec<UsageEntry>,
    /// Groups. Traffic stored by older versions has its server here instead.
    pub tags: Vec<UsageEntry>,
    pub flows: Vec<UsageFlow>,
    /// Full addresses, when only one website is asked for.
    pub hosts: Vec<UsageEntry>,
}

/// Adds things up by name, without a new string for every row.
#[derive(Default)]
struct Tally {
    index: HashMap<String, usize>,
    entries: Vec<UsageEntry>,
}

impl Tally {
    fn at(&mut self, name: &str) -> usize {
        if let Some(&i) = self.index.get(name) {
            return i;
        }
        let i = self.entries.len();
        self.index.insert(name.to_string(), i);
        self.entries.push(UsageEntry {
            name: name.to_string(),
            ..Default::default()
        });
        i
    }

    fn add(&mut self, name: &str, row: &Row, days: usize) -> usize {
        let i = self.at(name);
        let entry = &mut self.entries[i];
        if row.is_proxy {
            entry.proxy_bytes += row.bytes;
        } else {
            entry.direct_bytes += row.bytes;
        }
        if entry.days.is_empty() {
            entry.days = vec![0; days];
        }
        entry.days[row.day.min(days - 1)] += row.bytes;
        i
    }

    /// What was used before. Names that are gone now are not interesting.
    fn add_before(&mut self, name: &str, bytes: i64) {
        if let Some(&i) = self.index.get(name) {
            self.entries[i].before += bytes;
        }
    }

    fn sorted(mut self) -> Vec<UsageEntry> {
        self.entries
            .sort_by(|a, b| b.total().cmp(&a.total()).then_with(|| a.name.cmp(&b.name)));
        self.entries.truncate(MAX_ENTRIES);
        self.entries
    }
}

pub(super) struct Row {
    /// Seconds from the start of the period.
    pub at: i64,
    hour: i64,
    day: usize,
    pub is_proxy: bool,
    pub bytes: i64,
}

/// "rr3.googlevideo.com:443" → "rr3.googlevideo.com"
fn host_of(domain: &str) -> &str {
    if let Some(rest) = domain.strip_prefix('[') {
        return rest.split(']').next().unwrap_or(rest);
    }
    match domain.split_once(':') {
        // More than one colon is a bare IPv6 address.
        Some((host, port)) if !port.contains(':') => host,
        _ => domain,
    }
}

/// The website a host belongs to: "rr3.googlevideo.com" → "googlevideo.com".
/// Endings like "co.uk" are recognised by shape, which is right for nearly all.
pub fn site_of(domain: &str) -> String {
    let host = host_of(domain).trim_end_matches('.').to_ascii_lowercase();
    if host.parse::<IpAddr>().is_ok() {
        return host;
    }
    let labels: Vec<&str> = host.split('.').collect();
    let n = labels.len();
    if n <= 2 {
        return host;
    }
    const SECOND: [&str; 14] = [
        "co", "com", "net", "org", "gov", "edu", "ac", "go", "or", "ne", "id", "sch", "gob", "mil",
    ];
    let keep = if labels[n - 1].len() == 2 && SECOND.contains(&labels[n - 2]) {
        3
    } else {
        2
    };
    labels[n - keep..].join(".")
}

/// Bytes of each period, for lists of months.
pub fn read_totals(path: &Path, spans: &[UsageSpan]) -> Result<Vec<i64>, StorageError> {
    let conn = open(path)?;
    let mut stmt = conn.prepare(
        "SELECT COALESCE(SUM(up_bytes + down_bytes), 0) FROM traffic_analytics
         WHERE ts_minute >= ?1 AND ts_minute < ?2",
    )?;
    spans
        .iter()
        .map(|span| {
            stmt.query_row(params![span.since, span.until], |row| row.get(0))
                .map_err(Into::into)
        })
        .collect()
}

pub(super) fn open(path: &Path) -> Result<Connection, StorageError> {
    let conn = Connection::open(path)?;
    conn.busy_timeout(Duration::from_secs(5))?;
    Ok(conn)
}

/// Uses its own connection: a month can be a lot of rows, and neither the core
/// nor other database work should wait for them.
pub fn read_usage(
    path: &Path,
    span: UsageSpan,
    before: Option<UsageSpan>,
    filter: &UsageFilter,
) -> Result<UsageDetail, StorageError> {
    let conn = open(path)?;
    let first_ts = conn
        .query_row("SELECT MIN(ts_minute) FROM traffic_analytics", [], |row| {
            row.get::<_, Option<i64>>(0)
        })
        .optional()?
        .flatten();

    // A day more or less an hour when the clocks change still rounds right.
    let days = ((span.until - span.since + DAY / 2) / DAY).clamp(1, 400) as usize;
    let mut hours: HashMap<i64, UsageBucket> = HashMap::new();
    let (mut apps, mut sites, mut tags, mut hosts) = (
        Tally::default(),
        Tally::default(),
        Tally::default(),
        Tally::default(),
    );
    let mut flows: HashMap<(usize, usize), i64> = HashMap::new();
    let mut known_sites: HashMap<String, String> = HashMap::new();

    scan(&conn, span, filter, &mut known_sites, |found| {
        let row = &found.row;
        let bucket = hours.entry(row.hour).or_insert(UsageBucket {
            index: row.hour,
            proxy_bytes: 0,
            direct_bytes: 0,
        });
        if row.is_proxy {
            bucket.proxy_bytes += row.bytes;
        } else {
            bucket.direct_bytes += row.bytes;
        }
        let app = apps.add(found.app, row, days);
        let tag = tags.add(found.tag, row, days);
        sites.add(found.site, row, days);
        if filter.site.is_some() {
            hosts.add(host_of(found.domain), row, days);
        }
        *flows.entry((app, tag)).or_default() += row.bytes;
    })?;

    let mut before_total = 0;
    if let Some(before) = before {
        scan(&conn, before, filter, &mut known_sites, |found| {
            before_total += found.row.bytes;
            apps.add_before(found.app, found.row.bytes);
            tags.add_before(found.tag, found.row.bytes);
            sites.add_before(found.site, found.row.bytes);
        })?;
    }

    let mut hours: Vec<_> = hours.into_values().collect();
    hours.sort_by_key(|hour| hour.index);
    let mut flows: Vec<_> = flows
        .into_iter()
        .map(|((app, tag), bytes)| UsageFlow {
            app: apps.entries[app].name.clone(),
            tag: tags.entries[tag].name.clone(),
            bytes,
        })
        .collect();
    flows.sort_by(|a, b| {
        b.bytes
            .cmp(&a.bytes)
            .then_with(|| (&a.app, &a.tag).cmp(&(&b.app, &b.tag)))
    });

    Ok(UsageDetail {
        first_ts,
        hours,
        before: before_total,
        apps: apps.sorted(),
        sites: sites.sorted(),
        tags: tags.sorted(),
        flows,
        hosts: hosts.sorted(),
    })
}

pub(super) struct Found<'a> {
    pub row: Row,
    pub app: &'a str,
    pub tag: &'a str,
    pub site: &'a str,
    domain: &'a str,
}

pub(super) fn scan(
    conn: &Connection,
    span: UsageSpan,
    filter: &UsageFilter,
    known_sites: &mut HashMap<String, String>,
    mut each: impl FnMut(Found),
) -> Result<(), StorageError> {
    let mut stmt = conn.prepare(
        "SELECT ts_minute, domain, policy, route, process, is_proxy, up_bytes + down_bytes
         FROM traffic_analytics
         WHERE ts_minute >= ?1 AND ts_minute < ?2",
    )?;
    let mut rows = stmt.query(params![span.since, span.until])?;
    let text = |error: rusqlite::types::FromSqlError| StorageError::Data(error.to_string());
    while let Some(row) = rows.next()? {
        let bytes: i64 = row.get(6)?;
        if bytes <= 0 {
            continue;
        }
        let app = row.get_ref(4)?.as_str().map_err(text)?;
        if filter.app.as_deref().is_some_and(|wanted| wanted != app) {
            continue;
        }
        let route = row.get_ref(3)?.as_str().map_err(text)?;
        let tag = if route.is_empty() {
            row.get_ref(2)?.as_str().map_err(text)?
        } else {
            route
        };
        if let Some(wanted) = &filter.tags {
            if !wanted.iter().any(|item| item == tag) {
                continue;
            }
        }
        let domain = row.get_ref(1)?.as_str().map_err(text)?;
        if !known_sites.contains_key(domain) {
            known_sites.insert(domain.to_string(), site_of(domain));
        }
        let site = known_sites[domain].as_str();
        if filter.site.as_deref().is_some_and(|wanted| wanted != site) {
            continue;
        }
        let since_start = row.get::<_, i64>(0)? - span.since;
        each(Found {
            row: Row {
                at: since_start,
                hour: since_start / HOUR,
                day: (since_start / DAY) as usize,
                is_proxy: row.get(5)?,
                bytes,
            },
            app,
            tag,
            site,
            domain,
        });
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::{dto::TrafficDelta, storage::Db};

    #[test]
    fn site_of_joins_the_parts_of_one_website() {
        for (domain, site) in [
            ("rr3---sn.googlevideo.com:443", "googlevideo.com"),
            ("News.BBC.co.uk", "bbc.co.uk"),
            ("example.com", "example.com"),
            ("a.b.t.co", "t.co"),
            ("localhost", "localhost"),
            ("1.2.3.4:443", "1.2.3.4"),
            ("[2001:db8::1]:443", "2001:db8::1"),
            ("2001:db8::1", "2001:db8::1"),
        ] {
            assert_eq!(site_of(domain), site, "{domain}");
        }
    }

    #[test]
    fn adds_up_one_period_and_compares_it() {
        let dir = std::env::temp_dir().join(format!("zeytun-usage-{}", uuid::Uuid::new_v4()));
        let path = dir.join("zeytun.db");
        let db = Db::new(path.clone());
        let since = 1_800_000_000;
        let delta =
            |ts_minute, domain: &str, route: &str, process: &str, is_proxy, bytes| TrafficDelta {
                ts_minute,
                domain: domain.into(),
                policy: if is_proxy { "n1" } else { "direct" }.into(),
                route: route.into(),
                process: process.into(),
                is_proxy,
                up_bytes: 0,
                down_bytes: bytes,
            };
        db.record_traffic_batch(&[
            // Before the period.
            delta(since - DAY, "a.site.com", "main", "Browser", true, 40),
            delta(since - DAY, "gone.com", "main", "Gone", true, 1),
            delta(since, "a.site.com", "main", "Browser", true, 100),
            delta(
                since + DAY + HOUR,
                "b.site.com:443",
                "",
                "Browser",
                true,
                20,
            ),
            delta(since + DAY, "other.com", "direct", "Chat", false, 7),
            // The first moment after it.
            delta(since + 2 * DAY, "a.site.com", "main", "Browser", true, 999),
        ])
        .expect("record");

        let span = UsageSpan {
            since,
            until: since + 2 * DAY,
        };
        let before = UsageSpan {
            since: since - 2 * DAY,
            until: since,
        };
        let all = read_usage(&path, span, Some(before), &UsageFilter::default()).expect("read");
        assert_eq!(all.first_ts, Some(since - DAY));
        assert_eq!(all.before, 41);
        assert_eq!(
            read_totals(&path, &[span, before]).expect("totals"),
            [127, 41]
        );
        let hours: Vec<_> = all
            .hours
            .iter()
            .map(|h| (h.index, h.proxy_bytes, h.direct_bytes))
            .collect();
        assert_eq!(hours, [(0, 100, 0), (24, 0, 7), (25, 20, 0)]);
        let names = |entries: &[UsageEntry]| -> Vec<(String, i64, i64)> {
            entries
                .iter()
                .map(|e| (e.name.clone(), e.total(), e.before))
                .collect()
        };
        assert_eq!(
            names(&all.apps),
            [("Browser".into(), 120, 40), ("Chat".into(), 7, 0)]
        );
        assert_eq!(all.apps[0].days, [100, 20]);
        assert_eq!(names(&all.sites)[0], ("site.com".into(), 120, 40));
        assert_eq!(
            names(&all.tags),
            [
                ("main".into(), 100, 41),
                ("n1".into(), 20, 0),
                ("direct".into(), 7, 0)
            ]
        );
        assert_eq!(all.flows.len(), 3);
        assert!(all.hosts.is_empty());

        let read = |filter| read_usage(&path, span, None, &filter).expect("read");
        let site = read(UsageFilter {
            site: Some("site.com".into()),
            ..Default::default()
        });
        assert_eq!(site.hosts.len(), 2);
        assert_eq!(site.apps.len(), 1);
        let tag = read(UsageFilter {
            tags: Some(vec!["main".into(), "n1".into()]),
            ..Default::default()
        });
        assert_eq!(tag.apps[0].total(), 120);
        let app = read(UsageFilter {
            app: Some("Chat".into()),
            ..Default::default()
        });
        assert_eq!(app.hours.len(), 1);

        drop(db);
        std::fs::remove_dir_all(dir).expect("clean up");
    }
}
