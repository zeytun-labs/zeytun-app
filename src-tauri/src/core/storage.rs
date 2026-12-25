use std::{
    collections::HashMap,
    fs,
    path::{Path, PathBuf},
    sync::Mutex,
};

use rusqlite::{params, Connection, OptionalExtension, Transaction};
use serde::{de::DeserializeOwned, Serialize};
use serde_json::Value;

use crate::core::dto::{
    AppUsage, DnsConfig, DnsHostEntry, DnsRule, DnsServer, LocalProxyConfig, ProfileCounts,
    ProfileMeta, Proxy, ProxyPolicy, Rule, RuleSet, SubUserinfo, SubscriptionDeletePreview,
    SubscriptionSettings, SubscriptionSource, SyncSummary, TempRule, TrafficAnalytics,
    TrafficDelta, TrafficPoint, TrafficSummary, TrafficTopEntry, UsageBucket, UsageReport,
    ZeytunCore, DEFAULT_PROFILE_ID,
};

#[derive(Debug, thiserror::Error)]
pub enum StorageError {
    #[error(transparent)]
    Sqlite(#[from] rusqlite::Error),
    #[error("serialization error: {0}")]
    Serde(#[from] serde_json::Error),
    #[error(transparent)]
    Io(#[from] std::io::Error),
    #[error("storage data error: {0}")]
    Data(String),
    #[error("subscription request is stale or paused")]
    StaleSubscription,
}

/// Compare emitted intent, not upstream/display metadata or provenance.
pub(crate) fn runtime_intent(profile: &ZeytunCore) -> Value {
    use crate::core::compiler::{
        profile_converter::ProfileConverter, runtime_profile_compiler::RuntimeProfileCompiler,
    };
    let mut profile = profile.clone();
    profile.session_rules.clear();
    // Dynamic runtime controls that do not require restarting the core:
    // 1. Selector policy active selection is dynamically hot-swapped via Clash API
    for policy in &mut profile.policies {
        policy.selected_member_tag = None;
    }
    // 2. Outbound mode is dynamically patched via Clash API
    profile.outbound_mode = crate::core::dto::OutboundMode::Rule;

    if let Ok(runtime) = RuntimeProfileCompiler::new().compile(&ProfileConverter::convert(&profile))
    {
        if let Ok(config) =
            crate::core::zeytun_core_config::ZeytunCoreConfigBuilder::new(false, false)
                .build(&runtime, &profile.outbound_mode)
        {
            return config;
        }
    }
    // Preserve invalid authored intent for validation/rollback; it still needs
    // a revision if edited, rather than treating every invalid graph as equal.
    for node in &mut profile.proxies {
        node.title.clear();
        node.link.clear();
        node.origin = crate::core::dto::ProxyOrigin::Manual;
        node.source_id = None;
        if let Some(config) = node.config.as_mut().and_then(Value::as_object_mut) {
            config.remove("name");
        }
    }
    serde_json::to_value(profile).expect("routing DTO serialization")
}

struct Migration {
    version: i64,
    name: &'static str,
    sql: &'static str,
}

const MIGRATIONS: &[Migration] = &[
    Migration {
        version: 1,
        name: "init",
        sql: include_str!("../../migrations/0001_init.sql"),
    },
    Migration {
        version: 2,
        name: "traffic_route",
        sql: include_str!("../../migrations/0002_traffic_route.sql"),
    },
    Migration {
        version: 3,
        name: "night_report",
        sql: include_str!("../../migrations/0003_night_report.sql"),
    },
];

pub trait Storage {
    fn path(&self) -> &Path;
    /// All profiles in the registry, ordered by `position`.
    fn list_profiles(&self) -> Result<Vec<ProfileMeta>, StorageError>;
    /// The active profile's id. Guaranteed non-empty after migration (the
    /// Default profile is always seeded active).
    fn active_profile_id(&self) -> Result<String, StorageError>;
    /// Load a profile's routing bundle (proxies/policies/rules/dns/rule_sets)
    /// plus the global local_proxy config and the profile's version/mode.
    fn load_profile(&self, id: &str) -> Result<ZeytunCore, StorageError>;
    /// Persist a profile's routing bundle (keyed on `profile.id`) and its
    /// version + outbound_mode. Leaves global inbounds and profile metadata untouched.
    fn save_profile(&self, profile: &ZeytunCore) -> Result<(), StorageError>;
    /// Persist the device-owned inbound settings independently of any profile.
    fn save_local_proxy(&self, config: &LocalProxyConfig) -> Result<(), StorageError>;
    fn create_profile(&self, meta: &ProfileMeta) -> Result<(), StorageError>;
    fn update_profile_meta(&self, meta: &ProfileMeta) -> Result<(), StorageError>;
    fn delete_profile(&self, id: &str) -> Result<(), StorageError>;
    /// Set `id` active and clear the flag on every other profile.
    fn set_active(&self, id: &str) -> Result<(), StorageError>;
    fn save_sync_summary(
        &self,
        id: &str,
        summary: &SyncSummary,
        unread: bool,
    ) -> Result<(), StorageError>;
    fn mark_summary_read(&self, id: &str) -> Result<(), StorageError>;
    /// Persist subscription metadata parsed from response headers after a sync:
    /// usage counters, expiry, and the server-advertised update interval. `None`
    /// fields are left unchanged.
    fn save_subscription_info(
        &self,
        id: &str,
        userinfo: Option<SubUserinfo>,
        update_interval_hours: Option<u32>,
    ) -> Result<(), StorageError>;
    /// Route chosen for each app-originated traffic class. Missing keys mean
    /// [`NetworkPolicy::Direct`] — callers must not assume every key is present.
    fn load_network_policies(
        &self,
    ) -> Result<HashMap<String, crate::core::network_policy::NetworkPolicy>, StorageError>;
    /// Upsert one traffic class's route.
    fn save_network_policy(
        &self,
        traffic: &str,
        policy: &crate::core::network_policy::NetworkPolicy,
    ) -> Result<(), StorageError>;
}

pub struct Db {
    path: PathBuf,
    /// Cached connection, opened and migrated on first use. Reused for every
    /// subsequent read/write instead of reopening (which re-ran migrations and
    /// pragmas on each `save_profile`).
    conn: Mutex<Option<Connection>>,
    delete_previews: Mutex<HashMap<String, PendingSourceDelete>>,
    delete_undos: Mutex<HashMap<String, PendingDeleteUndo>>,
}

const DELETE_PREVIEW_TTL: std::time::Duration = std::time::Duration::from_secs(300);
/// Long enough for the toast's Undo; the graph-revision check guards the rest.
const DELETE_UNDO_TTL: std::time::Duration = std::time::Duration::from_secs(60);

struct PendingDeleteUndo {
    before: ZeytunCore,
    source_row: Vec<(String, rusqlite::types::Value)>,
    graph_revision: i64,
    created: std::time::Instant,
}

struct PendingSourceDelete {
    profile_id: String,
    source_id: String,
    graph_revision: i64,
    snapshot: String,
    created: std::time::Instant,
}

impl Db {
    /// Delete a subscription source. `KeepAsManual` keeps its nodes as manual
    /// ones; `DeleteNodes` removes them and resolves everything that used them
    /// as the plan says (see `subscription_delete`). Returns the profile after
    /// and a short-lived undo token.
    pub fn delete_subscription(
        &self,
        input: &crate::core::dto::DeleteSubscriptionInput,
        session_rules: &[TempRule],
    ) -> Result<(ZeytunCore, String), StorageError> {
        use crate::core::{dto::SubscriptionDeleteMode, subscription::SubscriptionManager};
        if !input.confirmed {
            return Err(StorageError::Data(
                "source deletion requires explicit confirmation".into(),
            ));
        }
        self.with_conn(|conn| {
            // A persisted authored-graph revision catches all SQLite writers,
            // including edit/undo, without invalidation by unrelated telemetry.
            // The exact snapshot also binds volatile sessions/source settings.
            let tx = conn.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
            let (before, _) = self.check_delete_preview(&tx, input, session_rules)?;
            let source_row = Self::read_source_row(&tx, &input.profile_id, &input.source_id)?;
            let mut after = match input.mode {
                SubscriptionDeleteMode::KeepAsManual => {
                    tx.execute(
                        "UPDATE proxy SET origin='manual',source_id=NULL,enabled=CASE WHEN available=0 THEN 0 ELSE enabled END WHERE profile_id=?1 AND source_id=?2",
                        params![input.profile_id, input.source_id],
                    )?;
                    tx.execute(
                        "DELETE FROM subscription_source WHERE profile_id=?1 AND id=?2",
                        params![input.profile_id, input.source_id],
                    )?;
                    self.read_profile_raw(&tx, &input.profile_id)?
                        .ok_or_else(|| StorageError::Data("profile not found".into()))?
                }
                SubscriptionDeleteMode::DeleteNodes => {
                    let (after, plan) = crate::core::subscription_delete::plan_delete(
                        &before,
                        &input.source_id,
                        &input.resolutions,
                    );
                    if let Some(error) = plan.error {
                        return Err(StorageError::Data(error));
                    }
                    // Proxies reference their source row, so they go first.
                    self.write_profile(&tx, &after)?;
                    tx.execute(
                        "DELETE FROM subscription_source WHERE profile_id=?1 AND id=?2",
                        params![input.profile_id, input.source_id],
                    )?;
                    let mut written = self
                        .read_profile_raw(&tx, &input.profile_id)?
                        .ok_or_else(|| StorageError::Data("profile not found".into()))?;
                    // Session rules live in memory only; keep the plan's copy.
                    written.session_rules = after.session_rules;
                    written
                }
            };
            if input.mode == SubscriptionDeleteMode::KeepAsManual {
                after.session_rules = session_rules.to_vec();
            }
            SubscriptionManager::validate_candidate(&after).map_err(StorageError::Data)?;
            if SubscriptionManager::runtime_changed(&before, &after) {
                tx.execute(
                    "UPDATE profile SET config_revision=config_revision+1 WHERE id=?1",
                    [&input.profile_id],
                )?;
            }
            let graph_revision: i64 = tx.query_row(
                "SELECT graph_revision FROM profile WHERE id=?1",
                [&input.profile_id],
                |r| r.get(0),
            )?;
            tx.commit()?;
            // Only a delete that actually happened uses up its preview; a
            // refused plan leaves it valid so the user can change a choice.
            self.lock_previews()?.remove(&input.preview_token);
            let undo_token = self.remember_undo(before, source_row, graph_revision)?;
            Ok((after, undo_token))
        })
    }

    /// Keep what a delete removed for as long as its Undo is offered.
    fn remember_undo(
        &self,
        before: ZeytunCore,
        source_row: Vec<(String, rusqlite::types::Value)>,
        graph_revision: i64,
    ) -> Result<String, StorageError> {
        let token = uuid::Uuid::new_v4().to_string();
        let mut undos = self
            .delete_undos
            .lock()
            .map_err(|_| StorageError::Data("undo lock poisoned".into()))?;
        undos.retain(|_, u| u.created.elapsed() < DELETE_UNDO_TTL);
        undos.insert(
            token.clone(),
            PendingDeleteUndo {
                before,
                source_row,
                graph_revision,
                created: std::time::Instant::now(),
            },
        );
        Ok(token)
    }

    /// Save `after` and return a short-lived token that puts `before` back.
    pub fn save_with_undo(
        &self,
        before: &ZeytunCore,
        after: &ZeytunCore,
    ) -> Result<String, StorageError> {
        self.with_conn(|conn| {
            let tx = conn.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
            self.write_profile(&tx, after)?;
            let graph_revision: i64 = tx.query_row(
                "SELECT graph_revision FROM profile WHERE id=?1",
                [&after.id],
                |r| r.get(0),
            )?;
            tx.commit()?;
            self.remember_undo(before.clone(), Vec::new(), graph_revision)
        })
    }

    /// The dry run behind the dialog: what `resolutions` would do, without
    /// writing or using up the preview.
    pub fn subscription_delete_plan(
        &self,
        input: &crate::core::dto::DeleteSubscriptionInput,
        session_rules: &[TempRule],
    ) -> Result<crate::core::dto::SubscriptionDeletePlan, StorageError> {
        self.with_conn(|conn| {
            let tx = conn.transaction()?;
            let (before, _) = self.check_delete_preview(&tx, input, session_rules)?;
            let (_, plan) = crate::core::subscription_delete::plan_delete(
                &before,
                &input.source_id,
                &input.resolutions,
            );
            Ok(plan)
        })
    }

    /// Put back what a delete removed (and its subscription source, if it had
    /// one), if nothing in the profile changed since. Returns the restored profile (with its session
    /// rules as they were).
    pub fn undo_delete(&self, undo_token: &str) -> Result<ZeytunCore, StorageError> {
        let undo = self
            .delete_undos
            .lock()
            .map_err(|_| StorageError::Data("undo lock poisoned".into()))?
            .remove(undo_token)
            .filter(|u| u.created.elapsed() < DELETE_UNDO_TTL)
            .ok_or_else(|| StorageError::Data("undo expired".into()))?;
        self.with_conn(|conn| {
            let tx = conn.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
            let profile_id = undo.before.id.clone();
            let graph_revision: i64 = tx.query_row(
                "SELECT graph_revision FROM profile WHERE id=?1",
                [&profile_id],
                |r| r.get(0),
            )?;
            if graph_revision != undo.graph_revision {
                return Err(StorageError::Data(
                    "the profile changed after the delete; undo is no longer safe".into(),
                ));
            }
            // Only a subscription delete also removed a source row.
            if !undo.source_row.is_empty() {
                let columns: Vec<&str> = undo.source_row.iter().map(|(c, _)| c.as_str()).collect();
                let placeholders = (1..=columns.len())
                    .map(|i| format!("?{i}"))
                    .collect::<Vec<_>>();
                tx.execute(
                    &format!(
                        "INSERT INTO subscription_source ({}) VALUES ({})",
                        columns.join(","),
                        placeholders.join(",")
                    ),
                    rusqlite::params_from_iter(undo.source_row.iter().map(|(_, v)| v)),
                )?;
            }
            self.write_profile(&tx, &undo.before)?;
            tx.execute(
                "UPDATE profile SET config_revision=config_revision+1 WHERE id=?1",
                [&profile_id],
            )?;
            tx.commit()?;
            Ok(undo.before)
        })
    }

    fn lock_previews(
        &self,
    ) -> Result<std::sync::MutexGuard<'_, HashMap<String, PendingSourceDelete>>, StorageError> {
        self.delete_previews
            .lock()
            .map_err(|_| StorageError::Data("preview lock poisoned".into()))
    }

    /// The profile as the preview saw it, or an error if the preview is
    /// unknown, expired, or the profile changed since.
    fn check_delete_preview(
        &self,
        conn: &Connection,
        input: &crate::core::dto::DeleteSubscriptionInput,
        session_rules: &[TempRule],
    ) -> Result<(ZeytunCore, String), StorageError> {
        let previews = self.lock_previews()?;
        let pending = previews.get(&input.preview_token).ok_or_else(|| {
            StorageError::Data("delete preview expired or unknown; preview again".into())
        })?;
        let graph_revision: i64 = conn.query_row(
            "SELECT graph_revision FROM profile WHERE id=?1",
            [&input.profile_id],
            |r| r.get(0),
        )?;
        let (before, snapshot) =
            self.source_delete_snapshot(conn, &input.profile_id, &input.source_id, session_rules)?;
        if pending.profile_id != input.profile_id
            || pending.source_id != input.source_id
            || pending.graph_revision != graph_revision
            || pending.snapshot != snapshot
            || pending.created.elapsed() >= DELETE_PREVIEW_TTL
        {
            return Err(StorageError::Data(
                "stale delete preview; preview again".into(),
            ));
        }
        Ok((before, snapshot))
    }

    /// The raw row, column by column, so undo can restore it exactly.
    fn read_source_row(
        conn: &Connection,
        profile_id: &str,
        source_id: &str,
    ) -> Result<Vec<(String, rusqlite::types::Value)>, StorageError> {
        let mut stmt =
            conn.prepare("SELECT * FROM subscription_source WHERE profile_id=?1 AND id=?2")?;
        let columns: Vec<String> = stmt.column_names().into_iter().map(String::from).collect();
        let row = stmt.query_row(params![profile_id, source_id], |r| {
            (0..columns.len())
                .map(|i| r.get::<_, rusqlite::types::Value>(i))
                .collect::<Result<Vec<_>, _>>()
        })?;
        Ok(columns.into_iter().zip(row).collect())
    }

    pub fn subscription_delete_preview(
        &self,
        profile_id: &str,
        source_id: &str,
        session_rules: &[TempRule],
    ) -> Result<SubscriptionDeletePreview, StorageError> {
        self.with_conn(|conn| {
            let tx = conn.transaction()?;
            let (profile, snapshot) =
                self.source_delete_snapshot(&tx, profile_id, source_id, session_rules)?;
            let graph_revision = tx.query_row(
                "SELECT graph_revision FROM profile WHERE id=?1",
                [profile_id],
                |r| r.get(0),
            )?;
            let token = uuid::Uuid::new_v4().to_string();
            let (_, plan) = crate::core::subscription_delete::plan_delete(
                &profile,
                source_id,
                &Default::default(),
            );
            let preview = SubscriptionDeletePreview {
                profile_id: profile_id.into(),
                source_id: source_id.into(),
                preview_token: token.clone(),
                proxy_tags: profile
                    .proxies
                    .iter()
                    .filter(|p| p.source_id.as_deref() == Some(source_id))
                    .map(|p| p.tag.clone())
                    .collect(),
                dependencies: crate::core::subscription::SubscriptionManager::deletion_dependencies(
                    &profile, source_id,
                ),
                plan,
            };
            tx.commit()?;
            let mut previews = self.lock_previews()?;
            previews.retain(|_, p| p.created.elapsed() < DELETE_PREVIEW_TTL);
            previews.insert(
                token,
                PendingSourceDelete {
                    profile_id: profile_id.into(),
                    source_id: source_id.into(),
                    graph_revision,
                    snapshot,
                    created: std::time::Instant::now(),
                },
            );
            Ok(preview)
        })
    }

    fn source_delete_snapshot(
        &self,
        conn: &Connection,
        profile_id: &str,
        source_id: &str,
        session_rules: &[TempRule],
    ) -> Result<(ZeytunCore, String), StorageError> {
        let source = Self::read_subscriptions(conn, profile_id)?
            .into_iter()
            .find(|s| s.id == source_id)
            .ok_or_else(|| StorageError::Data("subscription source not found".into()))?;
        let mut profile = self
            .read_profile_raw(conn, profile_id)?
            .ok_or_else(|| StorageError::Data("profile not found".into()))?;
        profile.session_rules = session_rules.to_vec();
        let snapshot =
            serde_json::to_string(&(&profile, source.id, source.generation, source.settings))?;
        Ok((profile, snapshot))
    }

    /// Stage outside the transaction; read/diff/validate/write against the current
    /// profile inside it. Source cache and metadata can never commit separately.
    pub fn apply_subscription(
        &self,
        profile_id: &str,
        expected: &SubscriptionSource,
        staged: crate::core::subscription::StagedSubscription,
        unread: bool,
        session_rules: &[TempRule],
    ) -> Result<(ZeytunCore, crate::core::dto::SyncResult), StorageError> {
        self.with_conn(|conn| {
            let tx=conn.transaction()?;
            let source=Self::current_subscription(&tx,profile_id,expected)?;
            let mut candidate=self.read_profile_raw(&tx,profile_id)?.ok_or_else(||StorageError::Data("profile not found".into()))?;
            candidate.session_rules=session_rules.to_vec();
            let result=crate::core::subscription::SubscriptionManager::reconcile(&mut candidate,&source,staged).map_err(StorageError::Data)?;
            let sources=Self::read_subscriptions(&tx,profile_id)?;
            for node in &candidate.proxies {
                node.validate_provenance(&sources).map_err(StorageError::Data)?;
            }
            self.write_profile(&tx,&candidate)?;
            tx.execute("UPDATE subscription_source SET last_attempt_at=?3,last_success_at=?3,last_error=NULL,
                last_sync_summary_json=?4,unread_summary=?5,
                userinfo_json=coalesce(?6,userinfo_json),suggested_interval_hours=coalesce(?7,suggested_interval_hours),
                provider_title=coalesce(?8,provider_title) WHERE profile_id=?1 AND id=?2",
                params![profile_id,source.id,result.summary.at_unix_ms,serde_json::to_string(&result.summary)?,unread,
                    result.userinfo.as_ref().map(serde_json::to_string).transpose()?,result.update_interval_hours,result.profile_title])?;
            tx.commit()?;
            Ok((candidate,result))
        })
    }

    fn current_subscription(
        conn: &Connection,
        profile_id: &str,
        expected: &SubscriptionSource,
    ) -> Result<SubscriptionSource, StorageError> {
        let source = Self::read_subscriptions(conn, profile_id)?
            .into_iter()
            .find(|s| s.id == expected.id)
            .ok_or(StorageError::StaleSubscription)?;
        if source.generation != expected.generation {
            return Err(StorageError::StaleSubscription);
        }
        if !source.settings.enabled {
            return Err(StorageError::StaleSubscription);
        }
        Ok(source)
    }

    pub fn record_subscription_failure(
        &self,
        profile_id: &str,
        expected: &SubscriptionSource,
        summary: &SyncSummary,
    ) -> Result<(), StorageError> {
        if summary.errors.is_empty() {
            return Err(StorageError::Data("failure must contain an error".into()));
        }
        self.with_conn(|conn| {
            let tx=conn.transaction()?;
            let source=Self::current_subscription(&tx,profile_id,expected)?;
            tx.execute("UPDATE subscription_source SET last_attempt_at=?3,last_error=?4 WHERE profile_id=?1 AND id=?2",
                params![profile_id,source.id,summary.at_unix_ms,summary.errors.first()])?;
            tx.commit()?;
            Ok(())
        })
    }

    /// Transitional single-source adapter. Never guess a target in a multi-source profile.
    pub fn legacy_subscription(
        &self,
        profile_id: &str,
    ) -> Result<SubscriptionSource, StorageError> {
        self.with_conn(|conn| Self::single_subscription(conn, profile_id))
    }

    fn single_subscription(
        conn: &Connection,
        profile_id: &str,
    ) -> Result<SubscriptionSource, StorageError> {
        let mut sources = Self::read_subscriptions(conn, profile_id)?;
        if sources.len() != 1 {
            return Err(StorageError::Data(
                "legacy subscription adapter requires exactly one source".into(),
            ));
        }
        Ok(sources.remove(0))
    }

    fn adapt_subscription_settings(
        tx: &Transaction<'_>,
        meta: &ProfileMeta,
    ) -> Result<(), StorageError> {
        let sources = Self::read_subscriptions(tx, &meta.id)?;
        if sources.len() > 1 {
            return Err(StorageError::Data(
                "legacy subscription adapter cannot update multiple sources".into(),
            ));
        }
        let Some(url) = meta
            .subscription_url
            .as_ref()
            .filter(|s| !s.trim().is_empty())
        else {
            if !sources.is_empty() {
                return Err(StorageError::Data(
                    "clear subscription through explicit source deletion".into(),
                ));
            }
            return Ok(());
        };
        let auto_update = sources
            .first()
            .filter(|s| meta.skip_auto_update == (!s.settings.auto_update || !s.settings.enabled))
            .map(|s| s.settings.auto_update)
            .unwrap_or(!meta.skip_auto_update);
        let settings = SubscriptionSettings {
            name: sources
                .first()
                .map(|s| s.settings.name.clone())
                .unwrap_or_else(|| meta.name.clone()),
            url: url.clone(),
            enabled: sources.first().is_none_or(|s| s.settings.enabled),
            auto_update,
            update_interval_hours: meta.update_interval_hours,
        };
        settings.validate().map_err(StorageError::Data)?;
        if let Some(old) = sources.first() {
            if old.settings != settings {
                tx.execute("UPDATE subscription_source SET name=?3,url=?4,enabled=?5,auto_update=?6,update_interval_hours=?7,generation=generation+1 WHERE profile_id=?1 AND id=?2",
                    params![meta.id,old.id,settings.name,settings.url,settings.enabled,settings.auto_update,settings.update_interval_hours])?;
            }
        } else {
            Self::insert_subscription(
                tx,
                &meta.id,
                &SubscriptionSource {
                    id: uuid::Uuid::new_v4().to_string(),
                    settings,
                    generation: 0,
                    position: 0,
                    provider_title: None,
                    suggested_interval_hours: None,
                    userinfo: None,
                    last_attempt_at: None,
                    last_success_at: None,
                    last_error: None,
                    last_sync_summary: None,
                    unread_summary: false,
                },
            )?;
        }
        Ok(())
    }

    pub fn list_subscriptions(
        &self,
        profile_id: &str,
    ) -> Result<Vec<SubscriptionSource>, StorageError> {
        self.with_conn(|conn| Self::read_subscriptions(conn, profile_id))
    }

    /// Counts for every profile, without loading any of them.
    pub fn profile_counts(&self) -> Result<Vec<ProfileCounts>, StorageError> {
        self.with_conn(|conn| {
            let mut stmt = conn.prepare(
                "SELECT id,
                        (SELECT COUNT(*) FROM proxy x WHERE x.profile_id = profile.id AND x.protocol <> 'chain'),
                        (SELECT COUNT(*) FROM subscription_source s WHERE s.profile_id = profile.id),
                        (SELECT COUNT(*) FROM route_rule r WHERE r.profile_id = profile.id AND r.kind <> 'FINAL')
                 FROM profile",
            )?;
            let rows = stmt
                .query_map(params![], |row| {
                    Ok(ProfileCounts {
                        id: row.get(0)?,
                        servers: row.get(1)?,
                        subscriptions: row.get(2)?,
                        rules: row.get(3)?,
                    })
                })?
                .collect::<Result<Vec<_>, _>>()?;
            Ok(rows)
        })
    }

    pub fn config_revision(&self, profile_id: &str) -> Result<u64, StorageError> {
        self.with_conn(|conn| {
            Ok(conn.query_row(
                "SELECT config_revision FROM profile WHERE id=?1",
                [profile_id],
                |r| r.get(0),
            )?)
        })
    }

    pub fn profile_snapshot(&self, profile_id: &str) -> Result<(ZeytunCore, u64), StorageError> {
        self.with_conn(|conn| {
            let tx = conn.transaction()?;
            let mut profile = self
                .read_profile_raw(&tx, profile_id)?
                .ok_or_else(|| StorageError::Data("profile not found".into()))?;
            let revision = tx.query_row(
                "SELECT config_revision FROM profile WHERE id=?1",
                [profile_id],
                |r| r.get(0),
            )?;
            profile.normalize_policy_graph();
            tx.commit()?;
            Ok((profile, revision))
        })
    }

    fn read_subscriptions(
        conn: &Connection,
        profile_id: &str,
    ) -> Result<Vec<SubscriptionSource>, StorageError> {
        let mut stmt = conn.prepare("SELECT id,name,url,enabled,auto_update,update_interval_hours,generation,position,
            provider_title,suggested_interval_hours,userinfo_json,last_attempt_at,last_success_at,last_error,last_sync_summary_json,unread_summary
            FROM subscription_source WHERE profile_id=?1 ORDER BY position,id")?;
        let rows = stmt.query_map([profile_id], |r| {
            Ok((
                SubscriptionSource {
                    id: r.get(0)?,
                    settings: SubscriptionSettings {
                        name: r.get(1)?,
                        url: r.get(2)?,
                        enabled: r.get(3)?,
                        auto_update: r.get(4)?,
                        update_interval_hours: r.get(5)?,
                    },
                    generation: r.get(6)?,
                    position: r.get(7)?,
                    provider_title: r.get(8)?,
                    suggested_interval_hours: r.get(9)?,
                    userinfo: None,
                    last_attempt_at: r.get(11)?,
                    last_success_at: r.get(12)?,
                    last_error: r.get(13)?,
                    last_sync_summary: None,
                    unread_summary: r.get(15)?,
                },
                r.get::<_, Option<String>>(10)?,
                r.get::<_, Option<String>>(14)?,
            ))
        })?;
        rows.map(|row| {
            let (mut source, info, summary) = row?;
            source.userinfo = info.as_deref().map(serde_json::from_str).transpose()?;
            source.last_sync_summary = summary.as_deref().map(serde_json::from_str).transpose()?;
            Ok(source)
        })
        .collect()
    }

    pub fn create_subscription(
        &self,
        profile_id: &str,
        source: &SubscriptionSource,
    ) -> Result<(), StorageError> {
        source.settings.validate().map_err(StorageError::Data)?;
        if source.id.trim().is_empty() {
            return Err(StorageError::Data("source id must not be empty".into()));
        }
        self.with_conn(|conn| {
            let tx = conn.transaction()?;
            Self::insert_subscription(&tx, profile_id, source)?;
            tx.commit()?;
            Ok(())
        })
    }

    fn insert_subscription(
        tx: &Transaction<'_>,
        profile_id: &str,
        s: &SubscriptionSource,
    ) -> Result<(), StorageError> {
        tx.execute("INSERT INTO subscription_source(profile_id,id,name,url,enabled,auto_update,update_interval_hours,generation,position,
            provider_title,suggested_interval_hours,userinfo_json,last_attempt_at,last_success_at,last_error,last_sync_summary_json,unread_summary)
            VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15,?16,?17)",
            params![profile_id,s.id,s.settings.name,s.settings.url,s.settings.enabled,s.settings.auto_update,s.settings.update_interval_hours,
                s.generation,s.position,s.provider_title,s.suggested_interval_hours,s.userinfo.as_ref().map(serde_json::to_string).transpose()?,
                s.last_attempt_at,s.last_success_at,s.last_error,s.last_sync_summary.as_ref().map(serde_json::to_string).transpose()?,s.unread_summary])?;
        Ok(())
    }

    pub fn update_subscription(
        &self,
        profile_id: &str,
        source_id: &str,
        settings: &SubscriptionSettings,
    ) -> Result<(), StorageError> {
        settings.validate().map_err(StorageError::Data)?;
        self.with_conn(|conn| {
            let tx=conn.transaction()?;
            let old=Self::read_subscriptions(&tx,profile_id)?.into_iter().find(|s|s.id==source_id)
                .ok_or_else(||StorageError::Data("subscription source not found".into()))?;
            if old.settings != *settings {
                tx.execute("UPDATE subscription_source SET name=?3,url=?4,enabled=?5,auto_update=?6,update_interval_hours=?7,generation=generation+1 WHERE profile_id=?1 AND id=?2",
                    params![profile_id,source_id,settings.name,settings.url,settings.enabled,settings.auto_update,settings.update_interval_hours])?;
            }
            tx.commit()?;
            Ok(())
        })
    }

    pub fn mark_subscription_summary_read(
        &self,
        profile_id: &str,
        source_id: &str,
    ) -> Result<(), StorageError> {
        self.with_conn(|conn| {
            conn.execute(
                "UPDATE subscription_source SET unread_summary = 0 WHERE profile_id = ?1 AND id = ?2",
                rusqlite::params![profile_id, source_id],
            )?;
            Ok(())
        })
    }

    pub fn new(path: PathBuf) -> Self {
        Self {
            path,
            conn: Mutex::new(None),
            delete_previews: Mutex::new(HashMap::new()),
            delete_undos: Mutex::new(HashMap::new()),
        }
    }

    /// Run `f` against the cached connection, opening (and migrating) it on
    /// first call. The connection is kept alive for the process lifetime.
    fn with_conn<T>(
        &self,
        f: impl FnOnce(&mut Connection) -> Result<T, StorageError>,
    ) -> Result<T, StorageError> {
        let mut guard = self
            .conn
            .lock()
            .map_err(|e| StorageError::Data(format!("lock poisoned: {e}")))?;
        if guard.is_none() {
            self.ensure_parent_dir()?;
            *guard = Some(self.open_connection()?);
        }
        let conn = guard.as_mut().expect("connection initialized above");
        f(conn)
    }

    fn read_profile(
        &self,
        conn: &Connection,
        id: &str,
    ) -> Result<Option<ZeytunCore>, StorageError> {
        let mut profile = self.read_profile_raw(conn, id)?;
        if let Some(profile) = profile.as_mut() {
            profile.normalize_policy_graph();
        }
        Ok(profile)
    }

    fn read_profile_raw(
        &self,
        conn: &Connection,
        id: &str,
    ) -> Result<Option<ZeytunCore>, StorageError> {
        let row = conn
            .query_row(
                "SELECT version, outbound_mode
                 FROM profile
                 WHERE id = ?1",
                params![id],
                |row| Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?)),
            )
            .optional()?;

        let Some((version, outbound_mode)) = row else {
            return Ok(None);
        };

        let profile = ZeytunCore {
            id: id.to_string(),
            version,
            outbound_mode: enum_from_string(outbound_mode)?,
            local_proxy: self.read_local_proxy(conn)?,
            dns: Some(Self::read_dns(conn, id)?.unwrap_or_else(DnsConfig::with_default_server)),
            rule_sets: self.read_rule_sets(conn, id)?,
            policies: self.read_policies(conn, id)?,
            proxies: self.read_proxies(conn, id)?,
            rules: self.read_rules(conn, id)?,
            temp_rules: self.read_temp_rules(conn, id)?,
            // Volatile session rules never survive a DB reload.
            session_rules: Vec::new(),
        };

        Ok(Some(profile))
    }

    fn read_local_proxy(&self, conn: &Connection) -> Result<LocalProxyConfig, StorageError> {
        let row = conn
            .query_row(
                "SELECT mode, listen, socks_port, http_port, mixed_port, tun_name, tun_mtu, tun_auto_route, system_proxy,
                        connection_ask_enabled, connection_ask_timeout_ms, connection_ask_group_by, connection_ask_remember_default, log_level
                 FROM local_proxy_config
                 LIMIT 1",
                params![],
                |row| {
                    Ok((
                        row.get::<_, Option<String>>(0)?,
                        row.get::<_, String>(1)?,
                        row.get::<_, u16>(2)?,
                        row.get::<_, u16>(3)?,
                        row.get::<_, Option<u16>>(4)?,
                        row.get::<_, Option<String>>(5)?,
                        row.get::<_, Option<u32>>(6)?,
                        row.get::<_, Option<bool>>(7)?,
                        row.get::<_, Option<bool>>(8)?,
                        row.get::<_, bool>(9).unwrap_or(false),
                        row.get::<_, u32>(10).unwrap_or(60_000),
                        row.get::<_, String>(11).unwrap_or_else(|_| "process".to_string()),
                        row.get::<_, bool>(12).unwrap_or(true),
                        row.get::<_, Option<String>>(13)?,
                    ))
                },
            )
            .optional()?;

        let Some((
            mode,
            listen,
            socks_port,
            http_port,
            mixed_port,
            tun_name,
            tun_mtu,
            tun_auto_route,
            system_proxy,
            ask_enabled,
            ask_timeout,
            ask_group,
            ask_remember,
            log_level,
        )) = row
        else {
            return Ok(ZeytunCore::default().local_proxy);
        };

        let connection_ask =
            if ask_enabled || ask_timeout != 60_000 || ask_group != "process" || !ask_remember {
                Some(crate::core::dto::ConnectionAskConfig {
                    enabled: ask_enabled,
                    timeout_ms: ask_timeout,
                    group_by: ask_group,
                    remember_default: ask_remember,
                })
            } else {
                None
            };

        Ok(LocalProxyConfig {
            mode: optional_enum_from_string(mode)?,
            listen,
            socks_port,
            http_port,
            mixed_port,
            tun_name,
            tun_mtu,
            tun_auto_route,
            system_proxy,
            log_level,
            connection_ask,
        })
    }

    fn read_dns(conn: &Connection, profile_id: &str) -> Result<Option<DnsConfig>, StorageError> {
        let config = conn
            .query_row(
                "SELECT final_server, fake_ip FROM dns_config WHERE profile_id = ?1 LIMIT 1",
                params![profile_id],
                |row| {
                    Ok((
                        row.get::<_, Option<String>>(0)?,
                        row.get::<_, Option<bool>>(1)?,
                    ))
                },
            )
            .optional()?;

        let Some((final_server, fake_ip)) = config else {
            return Ok(None);
        };

        let mut stmt = conn.prepare(
            "SELECT tag, address, detour, name
                 FROM dns_server
                 WHERE profile_id = ?1
                 ORDER BY position ASC",
        )?;
        let servers = stmt
            .query_map(params![profile_id], |row| {
                Ok(DnsServer {
                    tag: row.get(0)?,
                    address: row.get(1)?,
                    detour: row.get(2)?,
                    name: row.get(3)?,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;

        let mut dns_rules_stmt = conn.prepare(
            "SELECT id, kind, value, target, comment, enabled
                 FROM dns_rule
                 WHERE profile_id = ?1
                 ORDER BY position ASC",
        )?;
        let dns_rules = dns_rules_stmt
            .query_map(params![profile_id], |row| {
                Ok(DnsRule {
                    id: row.get(0)?,
                    kind: row.get(1)?,
                    value: row.get(2)?,
                    target: row.get(3)?,
                    comment: row.get(4)?,
                    enabled: row.get(5)?,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;

        let mut dns_hosts_stmt = conn.prepare(
            "SELECT id, domain, address, enabled
                 FROM dns_host
                 WHERE profile_id = ?1
                 ORDER BY position ASC",
        )?;
        let dns_hosts = dns_hosts_stmt
            .query_map(params![profile_id], |row| {
                Ok(DnsHostEntry {
                    id: row.get(0)?,
                    domain: row.get(1)?,
                    address: row.get(2)?,
                    enabled: row.get(3)?,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;

        Ok(Some(DnsConfig {
            mode: None,
            servers: (!servers.is_empty()).then_some(servers),
            final_server,
            fake_ip,
            rules: (!dns_rules.is_empty()).then_some(dns_rules),
            hosts: (!dns_hosts.is_empty()).then_some(dns_hosts),
        }))
    }

    fn read_rule_sets(
        &self,
        conn: &Connection,
        profile_id: &str,
    ) -> Result<Option<Vec<RuleSet>>, StorageError> {
        let mut stmt = conn.prepare(
            "SELECT id, tag, type, source, action, comment, download_policy, enabled, name
                 FROM rule_set
                 WHERE profile_id = ?1
                 ORDER BY position ASC",
        )?;
        let rule_sets = stmt
            .query_map(params![profile_id], |row| {
                Ok(RuleSet {
                    id: row.get(0)?,
                    tag: row.get(1)?,
                    kind: row.get(2)?,
                    source: row.get(3)?,
                    action: row.get(4)?,
                    comment: row.get(5)?,
                    download_policy: row.get(6)?,
                    enabled: row.get(7)?,
                    name: row.get(8)?,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;
        Ok((!rule_sets.is_empty()).then_some(rule_sets))
    }

    fn read_policies(
        &self,
        conn: &Connection,
        profile_id: &str,
    ) -> Result<Vec<ProxyPolicy>, StorageError> {
        let mut stmt = conn.prepare(
            "SELECT tag, name, kind, selected_member_tag, test_url, interval_seconds, tolerance_ms,
                    strategy, weights_json
                 FROM policy
                 WHERE profile_id = ?1
                 ORDER BY position ASC",
        )?;
        let mut policies = stmt
            .query_map(params![profile_id], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, Option<String>>(2)?,
                    row.get::<_, Option<String>>(3)?,
                    row.get::<_, Option<String>>(4)?,
                    row.get::<_, Option<u32>>(5)?,
                    row.get::<_, Option<u32>>(6)?,
                    row.get::<_, Option<String>>(7)?,
                    row.get::<_, Option<String>>(8)?,
                ))
            })?
            .map(|result| {
                let (
                    tag,
                    name,
                    kind,
                    selected_member_tag,
                    test_url,
                    interval_seconds,
                    tolerance_ms,
                    strategy,
                    weights_json,
                ) = result?;
                // Corrupt weights_json is a DB problem, not a JSON-API problem.
                let weights = weights_json
                    .as_deref()
                    .map(serde_json::from_str::<Vec<u32>>)
                    .transpose()
                    .map_err(|e| StorageError::Data(e.to_string()))?;
                Ok(ProxyPolicy {
                    tag,
                    name,
                    kind: optional_enum_from_string(kind)?,
                    members: None,
                    selected_member_tag,
                    test_url,
                    interval_seconds,
                    tolerance_ms,
                    strategy,
                    weights,
                })
            })
            .collect::<Result<Vec<_>, StorageError>>()?;

        let members = self.read_policy_members(conn, profile_id)?;
        for policy in &mut policies {
            policy.members = members
                .get(&policy.tag)
                .cloned()
                .filter(|items| !items.is_empty());
        }

        Ok(policies)
    }

    fn read_policy_members(
        &self,
        conn: &Connection,
        profile_id: &str,
    ) -> Result<HashMap<String, Vec<String>>, StorageError> {
        let mut stmt = conn.prepare(
            "SELECT policy_tag, member_tag
                 FROM policy_member
                 WHERE profile_id = ?1
                 ORDER BY position ASC",
        )?;
        let rows = stmt.query_map(params![profile_id], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
        })?;

        let mut members: HashMap<String, Vec<String>> = HashMap::new();
        for row in rows {
            let (policy_tag, member_tag) = row?;
            members.entry(policy_tag).or_default().push(member_tag);
        }
        Ok(members)
    }

    fn read_proxies(
        &self,
        conn: &Connection,
        profile_id: &str,
    ) -> Result<Vec<Proxy>, StorageError> {
        let mut stmt = conn.prepare(
            "SELECT tag, origin, title, protocol, link, enabled, transport, config_json, source_id, available
                 FROM proxy
                 WHERE profile_id = ?1
                 ORDER BY position ASC",
        )?;
        let proxies = stmt
            .query_map(params![profile_id], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, String>(3)?,
                    row.get::<_, String>(4)?,
                    row.get::<_, bool>(5)?,
                    row.get::<_, Option<String>>(6)?,
                    row.get::<_, Option<String>>(7)?,
                    row.get::<_, Option<String>>(8)?,
                    row.get::<_, bool>(9)?,
                ))
            })?
            .map(|result| {
                let (
                    tag,
                    origin,
                    title,
                    protocol,
                    link,
                    enabled,
                    transport,
                    config_json,
                    source_id,
                    available,
                ) = result?;
                Ok(Proxy {
                    tag,
                    origin: enum_from_string(origin)?,
                    source_id,
                    available,
                    title,
                    protocol,
                    link,
                    enabled,
                    transport,
                    config: optional_json_from_string(config_json)?,
                })
            })
            .collect::<Result<Vec<_>, StorageError>>()?;
        Ok(proxies)
    }

    fn read_rules(&self, conn: &Connection, profile_id: &str) -> Result<Vec<Rule>, StorageError> {
        let mut stmt = conn.prepare(
            "SELECT id, kind, value, outbound, comment, rule_set, orphaned, enabled
                 FROM route_rule
                 WHERE profile_id = ?1
                 ORDER BY position ASC",
        )?;
        let rules = stmt
            .query_map(params![profile_id], |row| {
                Ok((
                    row.get::<_, u64>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, String>(3)?,
                    row.get::<_, String>(4)?,
                    row.get::<_, Option<String>>(5)?,
                    row.get::<_, bool>(6)?,
                    row.get::<_, bool>(7)?,
                ))
            })?
            .map(|result| {
                let (id, kind, value, outbound, comment, rule_set, orphaned, enabled) = result?;
                Ok(Rule {
                    id,
                    kind: enum_from_string(kind)?,
                    value,
                    outbound,
                    comment,
                    rule_set,
                    orphaned,
                    enabled,
                })
            })
            .collect::<Result<Vec<_>, StorageError>>()?;
        Ok(rules)
    }

    fn read_temp_rules(
        &self,
        conn: &Connection,
        profile_id: &str,
    ) -> Result<Vec<TempRule>, StorageError> {
        let mut stmt = conn.prepare(
            "SELECT id, kind, value, outbound, comment, rule_set, orphaned, expires_at, enabled
                 FROM temp_route_rule
                 WHERE profile_id = ?1
                 ORDER BY position ASC",
        )?;
        let rules = stmt
            .query_map(params![profile_id], |row| {
                Ok((
                    row.get::<_, u64>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, String>(3)?,
                    row.get::<_, String>(4)?,
                    row.get::<_, Option<String>>(5)?,
                    row.get::<_, bool>(6)?,
                    row.get::<_, i64>(7)?,
                    row.get::<_, bool>(8)?,
                ))
            })?
            .map(|result| {
                let (id, kind, value, outbound, comment, rule_set, orphaned, expires_at, enabled) =
                    result?;
                Ok(TempRule {
                    id,
                    kind: enum_from_string(kind)?,
                    value,
                    outbound,
                    comment,
                    rule_set,
                    orphaned,
                    expires_at,
                    enabled,
                    // Session rules are volatile app state — never persisted.
                    session: false,
                })
            })
            .collect::<Result<Vec<_>, StorageError>>()?;
        Ok(rules)
    }

    fn write_profile(
        &self,
        tx: &Transaction<'_>,
        profile: &ZeytunCore,
    ) -> Result<(), StorageError> {
        let id = if profile.id.is_empty() {
            DEFAULT_PROFILE_ID
        } else {
            profile.id.as_str()
        };
        let before = self.read_profile_raw(tx, id)?.map(|p| runtime_intent(&p));
        self.clear_profile(tx, id)?;

        // Ensure the registry row exists, then update the routing-owned fields
        // (version + outbound_mode). name / subscription_url / summary are owned
        // by the profile-meta methods and left untouched here.
        tx.execute(
            "INSERT OR IGNORE INTO profile (id, name, is_active, outbound_mode, version)
             VALUES (?1, ?1, 0, ?2, ?3)",
            params![id, enum_to_string(&profile.outbound_mode)?, profile.version],
        )?;
        tx.execute(
            "UPDATE profile SET outbound_mode = ?2, version = ?3 WHERE id = ?1",
            params![id, enum_to_string(&profile.outbound_mode)?, profile.version],
        )?;

        Self::write_dns(tx, id, profile.dns.as_ref())?;
        self.write_rule_sets(tx, id, profile.rule_sets.as_deref().unwrap_or(&[]))?;
        self.write_policies(tx, id, &profile.policies)?;
        self.write_proxies(tx, id, &profile.proxies)?;
        self.write_rules(tx, id, &profile.rules)?;
        self.write_temp_rules(tx, id, &profile.temp_rules)?;

        let after = self.read_profile_raw(tx, id)?.map(|p| runtime_intent(&p));
        if before != after {
            tx.execute(
                "UPDATE profile SET config_revision=config_revision+1 WHERE id=?1",
                [id],
            )?;
        }

        Ok(())
    }

    /// Delete only `profile_id`'s routing rows. Global tables (setting,
    /// local_proxy_config) and the profile registry row are left intact.
    fn clear_profile(&self, tx: &Transaction<'_>, profile_id: &str) -> Result<(), StorageError> {
        for table in [
            "policy_member",
            "policy",
            "proxy",
            "route_rule",
            "temp_route_rule",
            "rule_set",
            "dns_rule",
            "dns_host",
            "dns_server",
            "dns_config",
        ] {
            tx.execute(
                &format!("DELETE FROM {table} WHERE profile_id = ?1"),
                params![profile_id],
            )?;
        }
        Ok(())
    }

    fn write_local_proxy(
        &self,
        tx: &Transaction<'_>,
        local_proxy: &LocalProxyConfig,
    ) -> Result<(), StorageError> {
        // Global singleton: replace the single row rather than accumulate.
        tx.execute("DELETE FROM local_proxy_config", [])?;
        let ask = local_proxy.connection_ask.as_ref();
        let ask_enabled = ask.map(|a| a.enabled).unwrap_or(false);
        let ask_timeout = ask.map(|a| a.timeout_ms).unwrap_or(60_000);
        let ask_group = ask
            .map(|a| a.group_by.as_str())
            .unwrap_or("process")
            .to_string();
        let ask_remember = ask.map(|a| a.remember_default).unwrap_or(true);
        tx.execute(
            "INSERT INTO local_proxy_config (
               mode, listen, socks_port, http_port, mixed_port, tun_name, tun_mtu, tun_auto_route, system_proxy,
               connection_ask_enabled, connection_ask_timeout_ms, connection_ask_group_by, connection_ask_remember_default, log_level
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14)",
            params![
                optional_enum_to_string(local_proxy.mode.as_ref())?,
                local_proxy.listen,
                local_proxy.socks_port,
                local_proxy.http_port,
                local_proxy.mixed_port,
                local_proxy.tun_name,
                local_proxy.tun_mtu,
                local_proxy.tun_auto_route,
                local_proxy.system_proxy,
                ask_enabled,
                ask_timeout,
                ask_group,
                ask_remember,
                local_proxy.log_level,
            ],
        )?;
        Ok(())
    }

    fn write_dns(
        tx: &Transaction<'_>,
        profile_id: &str,
        dns: Option<&DnsConfig>,
    ) -> Result<(), StorageError> {
        let Some(dns) = dns else {
            return Ok(());
        };

        tx.execute(
            "INSERT INTO dns_config (profile_id, final_server, fake_ip)
             VALUES (?1, ?2, ?3)",
            params![profile_id, dns.final_server, dns.fake_ip],
        )?;

        for (position, server) in dns.servers.as_deref().unwrap_or(&[]).iter().enumerate() {
            tx.execute(
                "INSERT INTO dns_server (profile_id, tag, address, detour, name, position)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![
                    profile_id,
                    server.tag,
                    server.address,
                    server.detour,
                    server.name,
                    position as i64
                ],
            )?;
        }

        for (position, rule) in dns.rules.as_deref().unwrap_or(&[]).iter().enumerate() {
            tx.execute(
                "INSERT INTO dns_rule (profile_id, id, kind, value, target, comment, enabled, position)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
                params![
                    profile_id,
                    rule.id,
                    rule.kind,
                    rule.value,
                    rule.target,
                    rule.comment,
                    rule.enabled,
                    position as i64
                ],
            )?;
        }

        for (position, host) in dns.hosts.as_deref().unwrap_or(&[]).iter().enumerate() {
            tx.execute(
                "INSERT INTO dns_host (profile_id, id, domain, address, enabled, position)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![
                    profile_id,
                    host.id,
                    host.domain,
                    host.address,
                    host.enabled,
                    position as i64
                ],
            )?;
        }
        Ok(())
    }

    fn write_rule_sets(
        &self,
        tx: &Transaction<'_>,
        profile_id: &str,
        rule_sets: &[RuleSet],
    ) -> Result<(), StorageError> {
        for (position, rule_set) in rule_sets.iter().enumerate() {
            tx.execute(
                "INSERT INTO rule_set (profile_id, id, tag, type, source, action, comment, download_policy, enabled, position, name)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
                params![
                    profile_id,
                    rule_set.id,
                    rule_set.tag,
                    rule_set.kind,
                    rule_set.source,
                    rule_set.action,
                    rule_set.comment,
                    rule_set.download_policy,
                    rule_set.enabled,
                    position as i64,
                    rule_set.name
                ],
            )?;
        }
        Ok(())
    }

    fn write_policies(
        &self,
        tx: &Transaction<'_>,
        profile_id: &str,
        policies: &[ProxyPolicy],
    ) -> Result<(), StorageError> {
        for (position, policy) in policies.iter().enumerate() {
            tx.execute(
                "INSERT INTO policy (
                   profile_id, tag, name, kind, selected_member_tag, test_url,
                   interval_seconds, tolerance_ms, position, strategy, weights_json
                 ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
                params![
                    profile_id,
                    policy.tag,
                    policy.name,
                    optional_enum_to_string(policy.kind.as_ref())?,
                    policy.selected_member_tag,
                    policy.test_url,
                    policy.interval_seconds,
                    policy.tolerance_ms,
                    position as i64,
                    policy.strategy,
                    policy
                        .weights
                        .as_ref()
                        .map(serde_json::to_string)
                        .transpose()
                        .map_err(|e| rusqlite::Error::ToSqlConversionFailure(e.into()))?,
                ],
            )?;

            for (member_position, member) in
                policy.members.as_deref().unwrap_or(&[]).iter().enumerate()
            {
                tx.execute(
                    "INSERT INTO policy_member (profile_id, policy_tag, member_tag, position)
                     VALUES (?1, ?2, ?3, ?4)",
                    params![profile_id, policy.tag, member, member_position as i64],
                )?;
            }
        }
        Ok(())
    }

    fn write_proxies(
        &self,
        tx: &Transaction<'_>,
        profile_id: &str,
        proxies: &[Proxy],
    ) -> Result<(), StorageError> {
        for (position, proxy) in proxies.iter().enumerate() {
            tx.execute(
                "INSERT INTO proxy (
                   profile_id, tag, origin, title, protocol, link, enabled, transport, config_json, position, source_id, available
                 ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
                params![
                    profile_id,
                    proxy.tag,
                    enum_to_string(&proxy.origin)?,
                    proxy.title,
                    proxy.protocol,
                    proxy.link,
                    proxy.enabled,
                    proxy.transport,
                    optional_json_to_string(proxy.config.as_ref())?,
                    position as i64,
                    proxy.source_id,
                    proxy.available,
                ],
            )
            ?;
        }
        Ok(())
    }

    fn write_rules(
        &self,
        tx: &Transaction<'_>,
        profile_id: &str,
        rules: &[Rule],
    ) -> Result<(), StorageError> {
        for (position, rule) in rules.iter().enumerate() {
            tx.execute(
                "INSERT INTO route_rule (
                   profile_id, id, kind, value, outbound, enabled, comment, rule_set, orphaned, position
                 ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
                params![
                    profile_id,
                    rule.id,
                    enum_to_string(&rule.kind)?,
                    rule.value,
                    rule.outbound,
                    rule.enabled,
                    rule.comment,
                    rule.rule_set,
                    rule.orphaned,
                    position as i64,
                ],
            )?;
        }
        Ok(())
    }

    fn write_temp_rules(
        &self,
        tx: &Transaction<'_>,
        profile_id: &str,
        rules: &[TempRule],
    ) -> Result<(), StorageError> {
        for (position, rule) in rules.iter().enumerate() {
            tx.execute(
                "INSERT INTO temp_route_rule (
                   profile_id, id, kind, value, outbound, comment, rule_set, orphaned, expires_at, enabled, position
                 ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
                params![
                    profile_id,
                    rule.id,
                    enum_to_string(&rule.kind)?,
                    rule.value,
                    rule.outbound,
                    rule.comment,
                    rule.rule_set,
                    rule.orphaned,
                    rule.expires_at,
                    rule.enabled,
                    position as i64,
                ],
            )?;
        }
        Ok(())
    }

    fn open_connection(&self) -> Result<Connection, StorageError> {
        let mut conn = Connection::open(&self.path)?;
        conn.pragma_update(None, "journal_mode", "WAL")?;
        conn.pragma_update(None, "synchronous", "NORMAL")?;
        conn.pragma_update(None, "foreign_keys", "ON")?;
        conn.busy_timeout(std::time::Duration::from_millis(5000))?;
        Self::run_migrations(&mut conn)?;
        Ok(conn)
    }

    fn run_migrations(conn: &mut Connection) -> Result<(), StorageError> {
        conn.execute_batch(
            "
            CREATE TABLE IF NOT EXISTS schema_migration (
              version INTEGER PRIMARY KEY NOT NULL,
              name TEXT NOT NULL,
              applied_unix_ms INTEGER NOT NULL
            );
            ",
        )?;

        for migration in MIGRATIONS {
            let applied = conn
                .query_row(
                    "SELECT 1 FROM schema_migration WHERE version = ?1",
                    params![migration.version],
                    |_| Ok(()),
                )
                .optional()?
                .is_some();

            if applied {
                continue;
            }

            let tx = conn.transaction()?;
            tx.execute_batch(migration.sql)?;
            tx.execute(
                "INSERT INTO schema_migration (version, name, applied_unix_ms)
                 VALUES (?1, ?2, ?3)",
                params![migration.version, migration.name, unix_millis()],
            )?;
            tx.commit()?;
        }

        Ok(())
    }

    fn ensure_parent_dir(&self) -> Result<(), StorageError> {
        if let Some(parent) = self.path.parent() {
            fs::create_dir_all(parent)?;
        }
        Ok(())
    }

    /// Batch-upsert buffered traffic deltas in a single transaction. Existing
    /// (minute, domain, policy, process, is_proxy) rows accumulate; new ones insert.
    pub fn record_traffic_batch(&self, deltas: &[TrafficDelta]) -> Result<(), StorageError> {
        if deltas.is_empty() {
            return Ok(());
        }
        self.with_conn(|conn| {
            let tx = conn.transaction()?;
            {
                let mut stmt = tx.prepare(
                    "INSERT INTO traffic_analytics
                       (ts_minute, domain, policy, process, is_proxy, up_bytes, down_bytes, route)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
                     ON CONFLICT(ts_minute, domain, policy, process, is_proxy)
                     DO UPDATE SET up_bytes = up_bytes + excluded.up_bytes,
                                   down_bytes = down_bytes + excluded.down_bytes",
                )?;
                for d in deltas {
                    stmt.execute(params![
                        d.ts_minute,
                        d.domain,
                        d.policy,
                        d.process,
                        d.is_proxy as i64,
                        d.up_bytes,
                        d.down_bytes,
                        d.route,
                    ])?;
                }
            }
            tx.commit()?;
            Ok(())
        })
    }

    /// Read the 24h (or arbitrary `since_ts`) analytics: per-minute series plus
    /// Top-10 consumers by domain / policy / process. `proxy_only` filters out
    /// direct traffic.
    pub fn query_traffic_analytics(
        &self,
        since_ts: i64,
        proxy_only: bool,
    ) -> Result<TrafficAnalytics, StorageError> {
        let filter = if proxy_only { " AND is_proxy = 1" } else { "" };
        self.with_conn(|conn| {
            let series = {
                let sql = format!(
                    "SELECT ts_minute, SUM(up_bytes), SUM(down_bytes)
                     FROM traffic_analytics
                     WHERE ts_minute >= ?1{filter}
                     GROUP BY ts_minute
                     ORDER BY ts_minute ASC"
                );
                let mut stmt = conn.prepare(&sql)?;
                let rows = stmt
                    .query_map(params![since_ts], |row| {
                        Ok(TrafficPoint {
                            ts: row.get(0)?,
                            up: row.get(1)?,
                            down: row.get(2)?,
                        })
                    })?
                    .collect::<Result<Vec<_>, _>>()?;
                rows
            };

            let top_domains = query_top(conn, "domain", since_ts, filter)?;
            let top_policies = query_top(conn, "policy", since_ts, filter)?;
            let top_processes = query_top(conn, "process", since_ts, filter)?;

            Ok(TrafficAnalytics {
                series,
                top_domains,
                top_policies,
                top_processes,
            })
        })
    }

    /// Usage since `since_ts`, grouped into `bucket_secs` buckets counted from
    /// it. The caller picks the start, so "today" follows the user's clock and
    /// not UTC. Empty buckets are left out.
    pub fn query_usage(
        &self,
        since_ts: i64,
        bucket_secs: i64,
    ) -> Result<UsageReport, StorageError> {
        let bucket_secs = bucket_secs.max(60);
        self.with_conn(|conn| {
            let mut stmt = conn.prepare(
                "SELECT (ts_minute - ?1) / ?2 AS bucket,
                        SUM(CASE WHEN is_proxy = 1 THEN up_bytes + down_bytes ELSE 0 END),
                        SUM(CASE WHEN is_proxy = 1 THEN 0 ELSE up_bytes + down_bytes END)
                 FROM traffic_analytics
                 WHERE ts_minute >= ?1
                 GROUP BY bucket
                 ORDER BY bucket ASC",
            )?;
            let buckets = stmt
                .query_map(params![since_ts, bucket_secs], |row| {
                    Ok(UsageBucket {
                        index: row.get(0)?,
                        proxy_bytes: row.get(1)?,
                        direct_bytes: row.get(2)?,
                    })
                })?
                .collect::<Result<Vec<_>, _>>()?;
            Ok(UsageReport {
                buckets,
                top_processes: query_top(conn, "process", since_ts, "")?,
            })
        })
    }

    /// Every app that used the network since `since_ts`, the biggest first.
    pub fn query_app_usage(&self, since_ts: i64) -> Result<Vec<AppUsage>, StorageError> {
        self.with_conn(|conn| {
            let mut stmt = conn.prepare(
                "SELECT process,
                        SUM(CASE WHEN is_proxy = 1 THEN up_bytes + down_bytes ELSE 0 END),
                        SUM(CASE WHEN is_proxy = 1 THEN 0 ELSE up_bytes + down_bytes END)
                 FROM traffic_analytics
                 WHERE ts_minute >= ?1
                 GROUP BY process
                 ORDER BY SUM(up_bytes + down_bytes) DESC, process ASC
                 LIMIT 500",
            )?;
            let apps = stmt
                .query_map(params![since_ts], |row| {
                    Ok(AppUsage {
                        name: row.get(0)?,
                        proxy_bytes: row.get(1)?,
                        direct_bytes: row.get(2)?,
                    })
                })?
                .collect::<Result<Vec<_>, _>>()?;
            Ok(apps)
        })
    }

    /// The addresses one app used most. A few more than shown, because the same
    /// address can be stored once per port.
    pub fn query_app_sites(
        &self,
        app: &str,
        since_ts: i64,
    ) -> Result<Vec<TrafficTopEntry>, StorageError> {
        self.with_conn(|conn| {
            let mut stmt = conn.prepare(
                "SELECT domain, SUM(up_bytes), SUM(down_bytes)
                 FROM traffic_analytics
                 WHERE ts_minute >= ?1 AND process = ?2
                 GROUP BY domain
                 ORDER BY SUM(up_bytes + down_bytes) DESC, domain ASC
                 LIMIT 30",
            )?;
            let sites = stmt
                .query_map(params![since_ts, app], |row| {
                    Ok(TrafficTopEntry {
                        name: row.get(0)?,
                        up: row.get(1)?,
                        down: row.get(2)?,
                    })
                })?
                .collect::<Result<Vec<_>, _>>()?;
            Ok(sites)
        })
    }

    /// Direct vs proxy byte totals for `today` / `month`. `ts_minute` is stored
    /// as a UTC epoch, so the boundary uses `strftime('%s', …)` (also UTC) — they
    /// align. `period` only selects between two hardcoded boundary fragments.
    pub fn query_traffic_summary(&self, period: &str) -> Result<TrafficSummary, StorageError> {
        let boundary = match period {
            "month" => "strftime('%s', 'now', 'start of month')",
            _ => "strftime('%s', 'now', 'start of day')",
        };
        let sql = format!(
            "SELECT is_proxy, COALESCE(SUM(up_bytes + down_bytes), 0)
             FROM traffic_analytics
             WHERE ts_minute >= CAST({boundary} AS INTEGER)
             GROUP BY is_proxy"
        );
        self.with_conn(|conn| {
            let mut stmt = conn.prepare(&sql)?;
            let mut summary = TrafficSummary {
                direct_bytes: 0,
                proxy_bytes: 0,
            };
            let rows =
                stmt.query_map([], |row| Ok((row.get::<_, i64>(0)?, row.get::<_, i64>(1)?)))?;
            for row in rows {
                let (is_proxy, bytes) = row?;
                if is_proxy == 1 {
                    summary.proxy_bytes = bytes;
                } else {
                    summary.direct_bytes = bytes;
                }
            }
            Ok(summary)
        })
    }
}

/// Top-10 consumers grouped by a fixed column name (`column` is a hardcoded
/// identifier, never user input — no injection surface).
fn query_top(
    conn: &Connection,
    column: &str,
    since_ts: i64,
    filter: &str,
) -> Result<Vec<TrafficTopEntry>, StorageError> {
    let sql = format!(
        "SELECT {column} AS name, SUM(up_bytes) AS up, SUM(down_bytes) AS down
         FROM traffic_analytics
         WHERE ts_minute >= ?1{filter}
         GROUP BY {column}
         ORDER BY (up + down) DESC
         LIMIT 5"
    );
    let mut stmt = conn.prepare(&sql)?;
    let rows = stmt
        .query_map(params![since_ts], |row| {
            Ok(TrafficTopEntry {
                name: row.get(0)?,
                up: row.get(1)?,
                down: row.get(2)?,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(rows)
}

impl Storage for Db {
    fn path(&self) -> &Path {
        &self.path
    }

    fn list_profiles(&self) -> Result<Vec<ProfileMeta>, StorageError> {
        self.with_conn(|conn| {
            let mut stmt = conn.prepare(
                "SELECT id, name, is_active, icon
                 FROM profile
                 ORDER BY position ASC, name ASC",
            )?;
            let rows = stmt
                .query_map(params![], |row| {
                    Ok((ProfileMeta {
                        id: row.get(0)?,
                        name: row.get(1)?,
                        subscription_url: None,
                        last_updated_unix_ms: None,
                        is_active: row.get(2)?,
                        last_sync_summary: None,
                        unread_summary: false,
                        skip_auto_update: true,
                        update_interval_hours: 12,
                        sub_upload: None,
                        sub_download: None,
                        sub_total: None,
                        sub_expire: None,
                        icon: row.get(3)?,
                    },))
                })?
                .collect::<Result<Vec<_>, _>>()?;

            rows.into_iter()
                .map(|(mut meta,)| {
                    let sources = Self::read_subscriptions(conn, &meta.id)?;
                    if sources.len() == 1 {
                        let s = &sources[0];
                        meta.subscription_url = Some(s.settings.url.clone());
                        meta.last_updated_unix_ms = s.last_success_at;
                        meta.last_sync_summary = s.last_sync_summary.clone();
                        meta.unread_summary = s.unread_summary;
                        meta.skip_auto_update = !s.settings.auto_update || !s.settings.enabled;
                        meta.update_interval_hours = s.settings.update_interval_hours;
                        if let Some(info) = s.userinfo {
                            meta.sub_upload = Some(info.upload);
                            meta.sub_download = Some(info.download);
                            meta.sub_total = Some(info.total);
                            meta.sub_expire = Some(info.expire);
                        }
                    }
                    Ok(meta)
                })
                .collect::<Result<Vec<_>, StorageError>>()
        })
    }

    fn active_profile_id(&self) -> Result<String, StorageError> {
        self.with_conn(|conn| {
            let id = conn
                .query_row(
                    "SELECT id FROM profile WHERE is_active = 1 ORDER BY position ASC LIMIT 1",
                    params![],
                    |row| row.get::<_, String>(0),
                )
                .optional()?;
            Ok(id.unwrap_or_else(|| DEFAULT_PROFILE_ID.to_string()))
        })
    }

    fn load_profile(&self, id: &str) -> Result<ZeytunCore, StorageError> {
        let existing = self.with_conn(|conn| self.read_profile(conn, id))?;
        if let Some(profile) = existing {
            return Ok(profile);
        }

        // No such profile row yet — seed a default bundle under this id.
        let profile = ZeytunCore {
            id: id.to_string(),
            local_proxy: self.with_conn(|conn| self.read_local_proxy(conn))?,
            ..ZeytunCore::default()
        };
        self.save_profile(&profile)?;
        Ok(profile)
    }

    fn save_profile(&self, profile: &ZeytunCore) -> Result<(), StorageError> {
        self.with_conn(|conn| {
            let tx = conn.transaction()?;
            self.write_profile(&tx, profile)?;
            tx.commit()?;
            Ok(())
        })
    }

    fn save_local_proxy(&self, config: &LocalProxyConfig) -> Result<(), StorageError> {
        self.with_conn(|conn| {
            let tx = conn.transaction()?;
            let ids = tx
                .prepare("SELECT id FROM profile")?
                .query_map([], |r| r.get::<_, String>(0))?
                .collect::<Result<Vec<_>, _>>()?;
            let before = ids
                .iter()
                .map(|id| {
                    self.read_profile_raw(&tx, id)
                        .map(|p| p.map(|p| runtime_intent(&p)))
                })
                .collect::<Result<Vec<_>, _>>()?;
            self.write_local_proxy(&tx, config)?;
            for (id, before) in ids.iter().zip(before) {
                let after = self.read_profile_raw(&tx, id)?.map(|p| runtime_intent(&p));
                if before != after {
                    tx.execute(
                        "UPDATE profile SET config_revision=config_revision+1 WHERE id=?1",
                        [id],
                    )?;
                }
            }
            tx.commit()?;
            Ok(())
        })
    }

    fn create_profile(&self, meta: &ProfileMeta) -> Result<(), StorageError> {
        self.with_conn(|conn| {
            let tx = conn.transaction()?;
            let next_pos: i64 = tx
                .query_row(
                    "SELECT COALESCE(MAX(position), -1) + 1 FROM profile",
                    [],
                    |r| r.get(0),
                )
                .unwrap_or(0);
            tx.execute(
                "INSERT INTO profile (id, name, is_active, outbound_mode, version, position, icon)
                 VALUES (?1, ?2, ?3, 'rule', '0.0.1', ?4, ?5)",
                params![meta.id, meta.name, meta.is_active, next_pos, meta.icon,],
            )?;
            Self::write_dns(&tx, &meta.id, Some(&DnsConfig::with_default_server()))?;
            Self::adapt_subscription_settings(&tx, meta)?;
            tx.commit()?;
            Ok(())
        })
    }

    fn update_profile_meta(&self, meta: &ProfileMeta) -> Result<(), StorageError> {
        self.with_conn(|conn| {
            let tx = conn.transaction()?;
            tx.execute(
                "UPDATE profile
                 SET name = ?2, icon = ?3
                 WHERE id = ?1",
                params![meta.id, meta.name, meta.icon,],
            )?;
            Self::adapt_subscription_settings(&tx, meta)?;
            tx.commit()?;
            Ok(())
        })
    }

    fn delete_profile(&self, id: &str) -> Result<(), StorageError> {
        self.with_conn(|conn| {
            let tx = conn.transaction()?;
            // Explicitly drop routing rows (FK ON DELETE CASCADE isn't declared
            // on the ALTER-added columns, so remove them by hand). Keep this
            // list identical to clear_profile's — both must cover every
            // profile-scoped table.
            for table in [
                "policy_member",
                "policy",
                "proxy",
                "route_rule",
                "temp_route_rule",
                "rule_set",
                "dns_rule",
                "dns_host",
                "dns_server",
                "dns_config",
            ] {
                tx.execute(
                    &format!("DELETE FROM {table} WHERE profile_id = ?1"),
                    params![id],
                )?;
            }
            tx.execute("DELETE FROM profile WHERE id = ?1", params![id])?;
            tx.commit()?;
            Ok(())
        })
    }

    fn set_active(&self, id: &str) -> Result<(), StorageError> {
        self.with_conn(|conn| {
            let tx = conn.transaction()?;
            tx.execute("UPDATE profile SET is_active = 0", [])?;
            tx.execute(
                "UPDATE profile SET is_active = 1 WHERE id = ?1",
                params![id],
            )?;
            tx.commit()?;
            Ok(())
        })
    }

    fn save_sync_summary(
        &self,
        id: &str,
        summary: &SyncSummary,
        unread: bool,
    ) -> Result<(), StorageError> {
        if !summary.errors.is_empty() {
            return self.record_subscription_failure(id, &self.legacy_subscription(id)?, summary);
        }
        let json = serde_json::to_string(summary)?;
        self.with_conn(|conn| {
            let source=Self::single_subscription(conn,id)?;
            conn.execute(
                "UPDATE subscription_source SET last_sync_summary_json=?3,unread_summary=?4,last_attempt_at=?5,
                    last_success_at=CASE WHEN ?6 THEN ?5 ELSE last_success_at END,last_error=?7
                 WHERE profile_id=?1 AND id=?2",
                params![id,source.id,json,unread,summary.at_unix_ms,summary.errors.is_empty(),summary.errors.first()],
            )?;
            Ok(())
        })
    }

    fn mark_summary_read(&self, id: &str) -> Result<(), StorageError> {
        self.with_conn(|conn| {
            let source = Self::single_subscription(conn, id)?;
            conn.execute(
                "UPDATE subscription_source SET unread_summary = 0 WHERE profile_id = ?1 AND id=?2",
                params![id, source.id],
            )?;
            Ok(())
        })
    }

    fn save_subscription_info(
        &self,
        id: &str,
        userinfo: Option<SubUserinfo>,
        update_interval_hours: Option<u32>,
    ) -> Result<(), StorageError> {
        self.with_conn(|conn| {
            let tx=conn.transaction()?;
            let source=Self::single_subscription(&tx,id)?;
            if let Some(u) = userinfo {
                tx.execute(
                    "UPDATE subscription_source SET userinfo_json=?3 WHERE profile_id=?1 AND id=?2",
                    params![id,source.id,serde_json::to_string(&u)?],
                )?;
            }
            if let Some(hours) = update_interval_hours {
                tx.execute(
                    "UPDATE subscription_source SET suggested_interval_hours=?3 WHERE profile_id=?1 AND id=?2",
                    params![id,source.id,hours],
                )?;
            }
            tx.commit()?;
            Ok(())
        })
    }

    fn load_network_policies(
        &self,
    ) -> Result<HashMap<String, crate::core::network_policy::NetworkPolicy>, StorageError> {
        self.with_conn(|conn| {
            let mut stmt = conn.prepare("SELECT traffic, policy FROM network_policy")?;
            let rows = stmt
                .query_map([], |row| {
                    Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
                })?
                .collect::<Result<Vec<_>, _>>()?;

            let mut out = HashMap::new();
            for (traffic, raw) in rows {
                // A row we can't parse is a row written by a future build. Skip
                // it rather than failing the whole read — the caller falls back
                // to Direct, which is the documented default.
                match serde_json::from_str(&raw) {
                    Ok(policy) => {
                        out.insert(traffic, policy);
                    }
                    Err(e) => {
                        println!("[Storage] unreadable network_policy for `{traffic}`: {e}");
                    }
                }
            }
            Ok(out)
        })
    }

    fn save_network_policy(
        &self,
        traffic: &str,
        policy: &crate::core::network_policy::NetworkPolicy,
    ) -> Result<(), StorageError> {
        let encoded = serde_json::to_string(policy)?;
        self.with_conn(|conn| {
            conn.execute(
                "INSERT INTO network_policy (traffic, policy) VALUES (?1, ?2)
                 ON CONFLICT(traffic) DO UPDATE SET policy = excluded.policy",
                params![traffic, encoded],
            )?;
            Ok(())
        })
    }
}

fn enum_to_string<T: Serialize>(value: &T) -> Result<String, StorageError> {
    serde_json::to_value(value)?
        .as_str()
        .map(|s| s.trim_matches('"').to_owned())
        .ok_or_else(|| StorageError::Data("enum did not serialize to a string".to_string()))
}

fn optional_enum_to_string<T: Serialize>(
    value: Option<&T>,
) -> Result<Option<String>, StorageError> {
    value.map(enum_to_string).transpose()
}

fn enum_from_string<T: DeserializeOwned>(value: String) -> Result<T, StorageError> {
    Ok(serde_json::from_value(Value::String(value))?)
}

fn optional_enum_from_string<T: DeserializeOwned>(
    value: Option<String>,
) -> Result<Option<T>, StorageError> {
    value.map(enum_from_string).transpose()
}

fn json_to_string(value: &Value) -> Result<String, StorageError> {
    Ok(serde_json::to_string(value)?)
}

fn optional_json_to_string(value: Option<&Value>) -> Result<Option<String>, StorageError> {
    value.map(json_to_string).transpose()
}

fn json_from_string(value: String) -> Result<Value, StorageError> {
    Ok(serde_json::from_str(&value)?)
}

fn optional_json_from_string(value: Option<String>) -> Result<Option<Value>, StorageError> {
    value.map(json_from_string).transpose()
}

fn unix_millis() -> i64 {
    crate::core::constants::unix_millis()
}

#[cfg(test)]
use crate::core::dto::{ProxyOrigin, ProxyPolicyType};

#[cfg(test)]
mod tests {
    use super::*;

    fn dns_rule(id: &str, value: &str, target: &str, enabled: bool) -> DnsRule {
        DnsRule {
            id: id.to_string(),
            kind: "domain".to_string(),
            value: value.to_string(),
            target: target.to_string(),
            comment: None,
            enabled,
        }
    }

    #[test]
    fn usage_groups_by_bucket_and_ignores_earlier_traffic() {
        let test_dir =
            std::env::temp_dir().join(format!("zeytun-usage-storage-{}", uuid::Uuid::new_v4()));
        let db = Db::new(test_dir.join("zeytun.db"));
        let since = 1_800_000_000;
        let delta = |ts_minute, process: &str, is_proxy, bytes| TrafficDelta {
            ts_minute,
            domain: "example.test".into(),
            policy: "Main".into(),
            route: "Main".into(),
            process: process.into(),
            is_proxy,
            up_bytes: bytes,
            down_bytes: bytes,
        };
        db.record_traffic_batch(&[
            delta(since - 60, "Old", true, 1000),
            delta(since, "Browser", true, 10),
            delta(since + 3540, "Browser", false, 5),
            delta(since + 3600, "Chat", true, 7),
        ])
        .expect("record traffic");

        let usage = db.query_usage(since, 3600).expect("query usage");
        let buckets: Vec<_> = usage
            .buckets
            .iter()
            .map(|b| (b.index, b.proxy_bytes, b.direct_bytes))
            .collect();
        assert_eq!(buckets, vec![(0, 20, 10), (1, 14, 0)]);
        let apps: Vec<_> = usage
            .top_processes
            .iter()
            .map(|p| p.name.as_str())
            .collect();
        assert_eq!(apps, vec!["Browser", "Chat"]);

        let all: Vec<_> = db
            .query_app_usage(since)
            .expect("query apps")
            .into_iter()
            .map(|a| (a.name, a.proxy_bytes, a.direct_bytes))
            .collect();
        assert_eq!(
            all,
            vec![("Browser".into(), 20, 10), ("Chat".to_string(), 14, 0)]
        );
        let sites = db.query_app_sites("Browser", since).expect("query sites");
        assert_eq!(sites.len(), 1);
        assert_eq!((sites[0].up, sites[0].down), (15, 15));
        assert!(db
            .query_app_sites("Old", since)
            .expect("query sites")
            .is_empty());
        drop(db);
        std::fs::remove_dir_all(test_dir).expect("clean up");
    }

    #[test]
    fn replacing_dns_rules_persists_order_edits_and_enabled_state() {
        let test_dir =
            std::env::temp_dir().join(format!("zeytun-dns-rule-storage-{}", uuid::Uuid::new_v4()));
        let db = Db::new(test_dir.join("zeytun.db"));
        let mut profile = ZeytunCore {
            dns: Some(DnsConfig {
                mode: None,
                servers: Some(vec![DnsServer {
                    tag: "primary".to_string(),
                    address: "1.1.1.1".to_string(),
                    detour: None,
                    name: "Primary DNS".to_string(),
                }]),
                final_server: Some("primary".to_string()),
                fake_ip: None,
                rules: Some(vec![
                    dns_rule("first", "old.example", "primary", true),
                    dns_rule("second", "second.example", "primary", true),
                ]),
                hosts: None,
            }),
            ..ZeytunCore::default()
        };
        db.save_profile(&profile).expect("save initial DNS rules");

        profile.dns.as_mut().expect("DNS config").rules = Some(vec![
            dns_rule("second", "edited.example", "primary", false),
            dns_rule("third", "new.example", "block", true),
        ]);
        db.save_profile(&profile)
            .expect("replace persisted DNS rules without primary-key conflicts");

        let loaded = db.load_profile(&profile.id).expect("reload profile");
        let rules = loaded
            .dns
            .and_then(|dns| dns.rules)
            .expect("persisted DNS rules");
        assert_eq!(
            rules
                .iter()
                .map(|rule| rule.id.as_str())
                .collect::<Vec<_>>(),
            vec!["second", "third"]
        );
        assert_eq!(rules[0].value, "edited.example");
        assert!(!rules[0].enabled);
        assert_eq!(rules[1].target, "block");

        drop(db);
        let _ = std::fs::remove_dir_all(test_dir);
    }

    #[test]
    fn replacing_dns_hosts_roundtrips_add_edit_toggle_delete_and_order() {
        let test_dir =
            std::env::temp_dir().join(format!("zeytun-dns-host-storage-{}", uuid::Uuid::new_v4()));
        let db = Db::new(test_dir.join("zeytun.db"));
        let mut profile = ZeytunCore {
            dns: Some(DnsConfig {
                mode: None,
                hosts: Some(vec![
                    DnsHostEntry {
                        id: "first".to_string(),
                        domain: "one.example".to_string(),
                        address: "192.0.2.1".to_string(),
                        enabled: true,
                    },
                    DnsHostEntry {
                        id: "second".to_string(),
                        domain: "two.example".to_string(),
                        address: "2001:db8::2".to_string(),
                        enabled: true,
                    },
                ]),
                ..Default::default()
            }),
            ..ZeytunCore::default()
        };
        db.save_profile(&profile).expect("save initial DNS hosts");

        profile.dns.as_mut().expect("DNS config").hosts = Some(vec![
            DnsHostEntry {
                id: "second".to_string(),
                domain: "edited.example".to_string(),
                address: "2001:db8::20".to_string(),
                enabled: false,
            },
            DnsHostEntry {
                id: "third".to_string(),
                domain: "three.example".to_string(),
                address: "192.0.2.3".to_string(),
                enabled: true,
            },
        ]);
        db.save_profile(&profile)
            .expect("replace persisted DNS hosts without primary-key conflicts");

        let loaded = db.load_profile(&profile.id).expect("reload profile");
        let hosts = loaded
            .dns
            .and_then(|dns| dns.hosts)
            .expect("persisted DNS hosts");
        assert_eq!(
            hosts
                .iter()
                .map(|host| host.id.as_str())
                .collect::<Vec<_>>(),
            vec!["second", "third"]
        );
        assert_eq!(hosts[0].domain, "edited.example");
        assert_eq!(hosts[0].address, "2001:db8::20");
        assert!(!hosts[0].enabled);
        assert_eq!(hosts[1].address, "192.0.2.3");

        drop(db);
        let _ = std::fs::remove_dir_all(test_dir);
    }
}

#[test]
fn proxies_roundtrip_through_fresh_connection() {
    // The config blob is what link_parser produces and the compiler
    // consumes; losing it means a saved proxy has no server config.
    let test_dir = std::env::temp_dir().join(format!("zeytun-proxy-rt-{}", uuid::Uuid::new_v4()));
    let db = Db::new(test_dir.join("zeytun.db"));
    db.load_profile(DEFAULT_PROFILE_ID)
        .expect("seed owner profile");
    let source:SubscriptionSource=serde_json::from_value(serde_json::json!({"id":"a","settings":{"name":"A","url":"https://example.test/private","enabled":true,"auto_update":true,"update_interval_hours":12},"generation":0,"position":0})).unwrap();
    db.create_subscription(DEFAULT_PROFILE_ID, &source)
        .expect("create subscription owner");

    let profile = ZeytunCore {
        proxies: vec![
            Proxy {
                tag: "p1".into(),
                origin: ProxyOrigin::Manual,
                source_id: None,
                available: true,
                title: "My VLESS".into(),
                protocol: "vless".into(),
                link: "vless://uuid@host:443".into(),
                enabled: true,
                transport: Some("ws".into()),
                config: Some(serde_json::json!({
                    "type": "vless", "uuid": "5e3daa0d-9c9a-4f0f-9a1d-6ce35eeb3fc3",
                    "tag": "p1", "address": "host", "port": 443,
                    "tls": { "enabled": true, "sni": "host" },
                })),
            },
            Proxy {
                tag: "p2".into(),
                origin: ProxyOrigin::Subscription,
                source_id: Some("a".into()),
                available: true,
                title: "Sub SS".into(),
                protocol: "shadowsocks".into(),
                link: "ss://...".into(),
                enabled: false,
                transport: None,
                config: None,
            },
        ],
        ..ZeytunCore::default()
    };
    db.save_profile(&profile).expect("save proxies");

    // A fresh Db on the same path is the real test — nothing cached.
    let db2 = Db::new(test_dir.join("zeytun.db"));
    let loaded = db2.load_profile(&profile.id).expect("reload");

    assert_eq!(loaded.proxies.len(), 2);
    let p1 = &loaded.proxies[0];
    assert_eq!(p1.tag, "p1");
    assert_eq!(p1.title, "My VLESS");
    assert_eq!(p1.protocol, "vless");
    assert_eq!(p1.transport.as_deref(), Some("ws"));
    assert!(p1.enabled);
    assert_eq!(p1.origin, ProxyOrigin::Manual);
    let cfg = p1.config.as_ref().expect("config blob survived");
    assert_eq!(cfg["uuid"], "5e3daa0d-9c9a-4f0f-9a1d-6ce35eeb3fc3");
    assert_eq!(cfg["tls"]["sni"], "host");

    let p2 = &loaded.proxies[1];
    assert!(!p2.enabled);
    assert!(p2.config.is_none(), "config: None stays absent");

    drop(db);
    let _ = std::fs::remove_dir_all(test_dir);
}

#[test]
fn policies_roundtrip_members_weights_and_strategy() {
    let test_dir = std::env::temp_dir().join(format!("zeytun-policy-rt-{}", uuid::Uuid::new_v4()));
    let db = Db::new(test_dir.join("zeytun.db"));

    // normalize_policy_graph drops members that point at nothing real, so the
    // group's members must reference actual proxies to survive the round-trip.
    let mk_proxy = |tag: &str| Proxy {
        tag: tag.to_string(),
        origin: ProxyOrigin::Manual,
        source_id: None,
        available: true,
        title: format!("{tag} node"),
        protocol: "socks".to_string(),
        link: format!("socks5://{tag}.example:1080"),
        enabled: true,
        transport: None,
        config: None,
    };
    let profile = ZeytunCore {
        proxies: vec![mk_proxy("p1"), mk_proxy("p2"), mk_proxy("p3")],
        policies: vec![ProxyPolicy {
            tag: "grp".into(),
            name: "My Group".into(),
            kind: Some(ProxyPolicyType::Balancer),
            members: Some(vec!["p1".into(), "p2".into(), "p3".into()]),
            selected_member_tag: Some("p2".into()),
            test_url: Some("https://cp.cloudflare.com/generate_204".into()),
            interval_seconds: Some(300),
            tolerance_ms: Some(50),
            strategy: Some("ping".into()),
            weights: Some(vec![10, 20, 30]),
        }],
        ..ZeytunCore::default()
    };
    db.save_profile(&profile).expect("save policy");

    let db2 = Db::new(test_dir.join("zeytun.db"));
    let loaded = db2.load_profile(&profile.id).expect("reload");

    // ZeytunCore::default() injects a root policy; find ours by tag.
    let pol = loaded
        .policies
        .iter()
        .find(|p| p.tag == "grp")
        .expect("our policy survived");
    assert_eq!(pol.tag, "grp");
    assert_eq!(pol.strategy.as_deref(), Some("ping"));
    assert_eq!(
        pol.members.as_deref().unwrap_or(&[]),
        &["p1", "p2", "p3"],
        "member order must survive"
    );
    assert_eq!(pol.weights.as_deref(), Some(&[10u32, 20, 30][..]));
    assert_eq!(pol.selected_member_tag.as_deref(), Some("p2"));
    assert_eq!(pol.interval_seconds, Some(300));
    assert_eq!(pol.tolerance_ms, Some(50));

    drop(db);
    let _ = std::fs::remove_dir_all(test_dir);
}

#[test]
fn sync_summary_roundtrips_and_mark_read_clears_only_the_flag() {
    let test_dir = std::env::temp_dir().join(format!("zeytun-sync-rt-{}", uuid::Uuid::new_v4()));
    let db = Db::new(test_dir.join("zeytun.db"));

    let meta = ProfileMeta {
        id: "summary-prof".to_string(),
        name: "Summary Test".to_string(),
        subscription_url: Some("https://example.test/private".into()),
        last_updated_unix_ms: None,
        is_active: false,
        last_sync_summary: None,
        unread_summary: false,
        skip_auto_update: false,
        update_interval_hours: 12,
        sub_upload: None,
        sub_download: None,
        sub_total: None,
        sub_expire: None,
        icon: None,
    };
    db.create_profile(&meta).expect("create profile row");

    // save_sync_summary is what a real subscription sync writes.
    let summary = SyncSummary {
        proxies_added: 3,
        proxies_removed: 1,
        proxies_kept: 5,
        proxies_updated: 0,
        rules_orphaned: 2,
        at_unix_ms: 1_700_000_000_000,
        errors: vec![],
        effective_fallbacks: vec![],
    };
    db.save_sync_summary("summary-prof", &summary, true)
        .expect("save summary");

    // A fresh Db on the same path: nothing is cached in memory.
    let db2 = Db::new(test_dir.join("zeytun.db"));
    let loaded = db2
        .list_profiles()
        .expect("list profiles")
        .into_iter()
        .find(|m| m.id == "summary-prof")
        .expect("profile found");

    let s = loaded.last_sync_summary.as_ref().expect("summary survived");
    assert_eq!(s.proxies_added, 3);
    assert_eq!(s.proxies_kept, 5);
    assert_eq!(s.rules_orphaned, 2);
    assert_eq!(s.at_unix_ms, 1_700_000_000_000);
    assert!(s.errors.is_empty());
    assert!(loaded.unread_summary, "the unread flag is its own column");

    // mark_summary_read clears the flag but keeps the body, so the user can
    // still review what the last sync changed.
    db2.mark_summary_read("summary-prof").expect("mark read");
    let after = db2
        .list_profiles()
        .expect("list profiles")
        .into_iter()
        .find(|m| m.id == "summary-prof")
        .expect("profile found");
    assert!(!after.unread_summary, "flag cleared");
    assert!(after.last_sync_summary.is_some(), "summary body preserved");

    drop(db);
    let _ = std::fs::remove_dir_all(test_dir);
}
