use serde::Serialize;

/// Lifecycle of a single connection as surfaced in the Inspector window.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum ConnStatus {
    Active,
    Completed,
    Error,
}

/// Internal per-connection record held in `InspectorState`. Owns its strings;
/// cloned once on connection open, then mutated/moved (no per-tick allocation).
#[derive(Debug, Clone)]
pub struct ConnRecord {
    pub id: String,
    pub status: ConnStatus,
    pub policy: String, // raw tag of the server it left through; UI resolves the name
    /// Tag the rule sent it to: a group, or the same as `policy`.
    pub route: String,
    pub is_proxy: bool,
    pub process_name: String,
    pub process_path: String,
    pub host: String,    // domain if known, else destination
    pub address: String, // destination address:port
    pub network: String, // tcp / udp
    pub protocol: String,
    pub rule: String,
    pub up_bytes: i64,
    pub down_bytes: i64,
    pub created_at: i64,       // epoch seconds
    pub ended_at: Option<i64>, // epoch seconds, set on close
}

/// Serialized connection row for the frontend (camelCase) with a computed
/// `durationMs`.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConnDto {
    pub id: String,
    pub status: ConnStatus,
    pub policy: String,
    pub route: String,
    pub is_proxy: bool,
    pub process_name: String,
    pub process_path: String,
    pub host: String,
    pub address: String,
    pub network: String,
    pub protocol: String,
    pub rule: String,
    pub up_bytes: i64,
    pub down_bytes: i64,
    pub created_at: i64,
    pub ended_at: Option<i64>,
    pub duration_ms: i64,
}

impl ConnDto {
    /// Build a DTO from a record, computing duration against `now` for active
    /// rows (those without an end timestamp).
    pub fn from_record(r: &ConnRecord, now: i64) -> Self {
        let end = r.ended_at.unwrap_or(now);
        let duration_ms = (end - r.created_at).max(0) * 1000;
        Self {
            id: r.id.clone(),
            status: r.status,
            policy: r.policy.clone(),
            route: r.route.clone(),
            is_proxy: r.is_proxy,
            process_name: r.process_name.clone(),
            process_path: r.process_path.clone(),
            host: r.host.clone(),
            address: r.address.clone(),
            network: r.network.clone(),
            protocol: r.protocol.clone(),
            rule: r.rule.clone(),
            up_bytes: r.up_bytes,
            down_bytes: r.down_bytes,
            created_at: r.created_at,
            ended_at: r.ended_at,
            duration_ms,
        }
    }
}

/// Inspector payload. `full` snapshots carry the whole recent buffer; deltas
/// (pushed every second while the page is open) carry only rows closed since
/// the previous push. `recent_end` counts every row ever pushed and
/// `generation` changes on clear, so the page can tell whether a delta
/// continues what it already holds or whether it missed rows.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InspectorSnapshot {
    pub active: Vec<ConnDto>,
    /// Newest first.
    pub recent: Vec<ConnDto>,
    pub full: bool,
    pub recent_end: u64,
    pub generation: u64,
}

/// Bounded ring buffer of closed connections with a monotonic push counter.
#[derive(Debug, Default)]
pub struct RecentLog {
    rows: std::collections::VecDeque<ConnRecord>,
    end: u64,
    generation: u64,
}

impl RecentLog {
    pub fn push(&mut self, rec: ConnRecord, cap: usize) {
        self.rows.push_back(rec);
        self.end += 1;
        while self.rows.len() > cap {
            self.rows.pop_front();
        }
    }

    pub fn clear(&mut self) {
        self.rows.clear();
        self.generation += 1;
    }

    pub fn len(&self) -> usize {
        self.rows.len()
    }

    pub fn is_empty(&self) -> bool {
        self.rows.is_empty()
    }

    pub fn end(&self) -> u64 {
        self.end
    }

    pub fn generation(&self) -> u64 {
        self.generation
    }

    /// The `n` most recently pushed rows, newest first.
    pub fn newest(&self, n: usize) -> impl Iterator<Item = &ConnRecord> {
        self.rows.iter().rev().take(n)
    }

    /// Rows pushed after `since_end` (newest first), or `None` when the caller
    /// is on another generation and needs the whole buffer.
    pub fn since(
        &self,
        since_end: u64,
        generation: u64,
    ) -> Option<impl Iterator<Item = &ConnRecord>> {
        if generation != self.generation {
            return None;
        }
        let n = self
            .end
            .saturating_sub(since_end)
            .min(self.rows.len() as u64) as usize;
        Some(self.newest(n))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rec(id: &str) -> ConnRecord {
        ConnRecord {
            id: id.into(),
            status: ConnStatus::Completed,
            policy: String::new(),
            route: String::new(),
            is_proxy: false,
            process_name: String::new(),
            process_path: String::new(),
            host: String::new(),
            address: String::new(),
            network: String::new(),
            protocol: String::new(),
            rule: String::new(),
            up_bytes: 0,
            down_bytes: 0,
            created_at: 0,
            ended_at: Some(0),
        }
    }

    fn ids<'a>(it: impl Iterator<Item = &'a ConnRecord>) -> Vec<String> {
        it.map(|r| r.id.clone()).collect()
    }

    #[test]
    fn since_returns_only_new_rows_newest_first() {
        let mut log = RecentLog::default();
        log.push(rec("a"), 10);
        log.push(rec("b"), 10);
        let mark = log.end();
        log.push(rec("c"), 10);
        log.push(rec("d"), 10);
        assert_eq!(ids(log.since(mark, 0).unwrap()), ["d", "c"]);
        assert!(ids(log.since(log.end(), 0).unwrap()).is_empty());
    }

    #[test]
    fn since_is_capped_by_evicted_rows() {
        let mut log = RecentLog::default();
        for i in 0..5 {
            log.push(rec(&i.to_string()), 3);
        }
        assert_eq!(log.len(), 3);
        assert_eq!(ids(log.since(0, 0).unwrap()), ["4", "3", "2"]);
    }

    #[test]
    fn clear_starts_a_new_generation() {
        let mut log = RecentLog::default();
        log.push(rec("a"), 10);
        log.clear();
        assert!(log.since(log.end(), 0).is_none());
        assert!(log.is_empty());
    }
}
