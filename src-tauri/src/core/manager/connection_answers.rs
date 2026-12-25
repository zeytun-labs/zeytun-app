//! Answers to "this app wants to connect": each one is written as a rule, so
//! it can be seen, changed and undone like any other.

use super::*;
use crate::core::dto::{Rule, RuleType, TempRule};
use crate::error::CommandError;

/// Session rules count down from here, so new ids must stay below it.
const SESSION_IDS: u64 = 7_000_000_000_000_000;
const FIRST_SESSION_ID: u64 = 8_000_000_000_000_000;
const HOUR_MS: i64 = 60 * 60 * 1000;
const COMMENT: &str = "Answered when it connected";

/// How long an answer counts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Keep {
    Always,
    Hour,
    Day,
    /// Until the core restarts.
    Restart,
}

/// Rules an answer added, to take them back.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AddedRules {
    permanent: Vec<u64>,
    temporary: Vec<u64>,
}

impl AddedRules {
    pub fn is_empty(&self) -> bool {
        self.permanent.is_empty() && self.temporary.is_empty()
    }
}

/// A held connection, as the core knows it.
#[derive(Debug, Clone)]
pub struct HeldConnection {
    pub id: String,
    pub group_key: Option<String>,
}

fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

fn next_id<'a>(ids: impl Iterator<Item = &'a u64>) -> u64 {
    ids.filter(|id| **id < SESSION_IDS).max().unwrap_or(&0) + 1
}

impl CoreManager {
    /// Write one rule per match, before anything else so they win.
    pub fn add_answer_rules(
        &mut self,
        matches: Vec<(RuleType, String)>,
        outbound: &str,
        keep: Keep,
    ) -> Result<AddedRules, CommandError> {
        let mut next = self.profile.clone();
        let mut added = AddedRules::default();
        for (kind, value) in matches {
            let rule = Rule {
                id: 0,
                kind,
                value,
                outbound: outbound.to_string(),
                comment: COMMENT.to_string(),
                rule_set: None,
                orphaned: false,
                enabled: true,
            };
            match keep {
                Keep::Always => {
                    if next.rules.iter().any(|r| r.enabled && same(r, &rule)) {
                        continue;
                    }
                    let id = next_id(
                        next.rules
                            .iter()
                            .filter(|r| r.kind != RuleType::Final)
                            .map(|r| &r.id),
                    );
                    next.rules.insert(0, Rule { id, ..rule });
                    added.permanent.push(id);
                }
                Keep::Hour | Keep::Day | Keep::Restart => {
                    let session = keep == Keep::Restart;
                    let list = if session {
                        &mut next.session_rules
                    } else {
                        &mut next.temp_rules
                    };
                    let id = if session {
                        list.iter()
                            .map(|r| r.id)
                            .min()
                            .unwrap_or(FIRST_SESSION_ID)
                            .saturating_sub(1)
                    } else {
                        next_id(list.iter().map(|r| &r.id))
                    };
                    let expires_at = match keep {
                        Keep::Hour => now_ms() + HOUR_MS,
                        Keep::Day => now_ms() + 24 * HOUR_MS,
                        _ => 0,
                    };
                    list.insert(
                        0,
                        TempRule {
                            id,
                            kind: rule.kind,
                            value: rule.value,
                            outbound: rule.outbound,
                            comment: rule.comment,
                            rule_set: None,
                            orphaned: false,
                            expires_at,
                            enabled: true,
                            session,
                        },
                    );
                    added.temporary.push(id);
                }
            }
        }
        self.save_answer_rules(next, keep == Keep::Always, keep != Keep::Always)?;
        Ok(added)
    }

    /// Take back what an answer added. Rules deleted since are skipped.
    pub fn remove_answer_rules(&mut self, added: &AddedRules) -> Result<(), CommandError> {
        let mut next = self.profile.clone();
        next.rules
            .retain(|r| r.kind == RuleType::Final || !added.permanent.contains(&r.id));
        next.temp_rules.retain(|r| !added.temporary.contains(&r.id));
        next.session_rules
            .retain(|r| !added.temporary.contains(&r.id));
        self.save_answer_rules(
            next,
            !added.permanent.is_empty(),
            !added.temporary.is_empty(),
        )?;
        // What already goes there would stay there until it closes.
        self.flush_connections_after_live_rules();
        Ok(())
    }

    fn save_answer_rules(
        &mut self,
        mut next: ZeytunCore,
        permanent: bool,
        temporary: bool,
    ) -> Result<(), CommandError> {
        next.normalize_policy_graph();
        ensure_no_new_missing_targets(&self.profile, &next)?;
        self.db.save_profile(&next)?;
        self.profile = next;
        self.write_config_file_only()?;
        if temporary {
            self.push_temp_rules_overlay()?;
        }
        if permanent {
            self.push_permanent_rules_overlay()?;
        }
        Ok(())
    }

    /// Let held connections go where the answer says.
    pub fn release_held(
        &self,
        held: &[HeldConnection],
        outbound: &str,
    ) -> Result<(), CommandError> {
        let Some(clash) = self.lifecycle.clash_api() else {
            // No core, so nothing is held.
            return Ok(());
        };
        let (tag, action, reject) = match outbound {
            "block" => ("", "reject", true),
            "direct" => ("direct", "direct", false),
            tag => (tag, "route", false),
        };
        for connection in held {
            if let Err(error) = clash.decide_connection_ask(&connection.id, tag, action, reject) {
                let message = format!("{error:?}");
                // Its time ran out, or the core restarted: the rule still counts.
                if message.contains("status code 404") {
                    continue;
                }
                return Err(CommandError::Internal(message));
            }
        }
        // The core also remembers each answer by itself. The rule replaces
        // that; keeping both would make deleting the rule do nothing.
        let keys: Vec<String> = held.iter().filter_map(|c| c.group_key.clone()).collect();
        if !keys.is_empty() {
            if let Err(error) = clash.forget_ask_session_keys(&keys) {
                crate::clog!("Failed to forget answered connections: {error:?}");
            }
        }
        Ok(())
    }
}

fn same(a: &Rule, b: &Rule) -> bool {
    a.kind == b.kind && a.value == b.value && a.outbound == b.outbound
}

/// The rule for everything one app does.
pub fn app_match(path: &str, bundle: Option<&str>) -> (RuleType, String) {
    // macOS apps run several programs from inside their folder.
    let folder = bundle
        .filter(|b| b.contains(".app"))
        .map(|b| b.trim_end_matches('/'))
        .or_else(|| path.find(".app/").map(|i| &path[..i + 4]));
    match folder {
        Some(folder) => (
            RuleType::ProcessPathRegex,
            format!("^{}/", regex_escape(folder)),
        ),
        None => (RuleType::ProcessPath, path.to_string()),
    }
}

/// The rule for one website or address, whatever app asks for it.
pub fn site_match(host: &str) -> (RuleType, String) {
    match host.parse::<std::net::IpAddr>() {
        Ok(_) => (RuleType::IpCidr, host.to_string()),
        Err(_) => (RuleType::Domain, host.to_string()),
    }
}

fn regex_escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        if ".+*?()[]{}|\\^$".contains(c) {
            out.push('\\');
        }
        out.push(c);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_app_is_matched_by_its_whole_folder() {
        let inside = "/Applications/My App (1).app/Contents/Helpers/net";
        let expected = (
            RuleType::ProcessPathRegex,
            r"^/Applications/My App \(1\)\.app/".to_string(),
        );
        assert_eq!(app_match(inside, None), expected);
        assert_eq!(
            app_match(inside, Some("/Applications/My App (1).app")),
            expected
        );
        assert_eq!(
            app_match(r"C:\Steam\steam.exe", None),
            (RuleType::ProcessPath, r"C:\Steam\steam.exe".into())
        );
    }

    #[test]
    fn a_site_is_a_name_or_an_address() {
        assert_eq!(site_match("a.com").0, RuleType::Domain);
        assert_eq!(site_match("192.0.2.1").0, RuleType::IpCidr);
        assert_eq!(site_match("2001:db8::1").0, RuleType::IpCidr);
    }
}
