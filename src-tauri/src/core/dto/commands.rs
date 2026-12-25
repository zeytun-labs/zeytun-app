use serde::{Deserialize, Serialize};

use super::profile::ProxyPolicyType;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SubscriptionDependencyKind {
    /// A group that lost every member because of this delete.
    EmptyPolicy,
    PolicyMember,
    PolicySelection,
    ProxyChain,
    ProxyDetour,
    Route,
    Final,
    TempRule,
    SessionRule,
    DnsDetour,
    RulesetAction,
    RulesetDownloadPolicy,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SubscriptionDependency {
    pub kind: SubscriptionDependencyKind,
    pub owner: String,
    pub proxy_tag: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SubscriptionDeletePreview {
    pub profile_id: String,
    pub source_id: String,
    /// Opaque, short-lived token bound to the observed DB and session revision.
    pub preview_token: String,
    pub proxy_tags: Vec<String>,
    /// Every direct reference to one of the source's nodes.
    pub dependencies: Vec<SubscriptionDependency>,
    /// What deleting the nodes would do under the recommended resolutions.
    pub plan: SubscriptionDeletePlan,
}

/// The four things a resolution can do; which ones apply depends on the kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ResolutionActionKind {
    /// Point at another outbound instead.
    Replace,
    /// Drop the reference and keep the owner (leave a group, clear a detour,
    /// DNS back to follow mode, default download policy).
    Remove,
    /// Delete the owner itself (rule, proxy, group).
    Delete,
    /// Keep the owner but turn it off.
    Disable,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum ResolutionAction {
    Replace { target: String },
    Remove,
    Delete,
    Disable,
}

impl ResolutionAction {
    pub fn kind(&self) -> ResolutionActionKind {
        match self {
            Self::Replace { .. } => ResolutionActionKind::Replace,
            Self::Remove => ResolutionActionKind::Remove,
            Self::Delete => ResolutionActionKind::Delete,
            Self::Disable => ResolutionActionKind::Disable,
        }
    }
}

/// The one-click decision for every item the user did not override.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum ResolutionStrategy {
    #[default]
    Recommended,
    ReplaceWith {
        target: String,
    },
    RemoveAll,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ResolutionOverride {
    pub kind: SubscriptionDependencyKind,
    pub owner: String,
    pub action: ResolutionAction,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SubscriptionDeleteResolutions {
    #[serde(default)]
    pub strategy: ResolutionStrategy,
    #[serde(default)]
    pub overrides: Vec<ResolutionOverride>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeletePlanItem {
    pub kind: SubscriptionDependencyKind,
    pub owner: String,
    pub owner_label: String,
    /// Display names of the removed nodes/groups this item points at.
    pub targets: Vec<String>,
    pub options: Vec<ResolutionActionKind>,
    pub action: ResolutionAction,
    /// True when an override, not the strategy, chose `action`.
    pub overridden: bool,
    /// Set for follow-on items: the label of the deleted owner that caused it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub caused_by: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReplaceTarget {
    pub tag: String,
    pub label: String,
    /// "policy", "proxy" or "builtin".
    pub kind: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct DeletePlanSummary {
    pub replaced: usize,
    pub removed: usize,
    pub deleted: usize,
    pub disabled: usize,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SubscriptionDeletePlan {
    pub items: Vec<DeletePlanItem>,
    pub replace_targets: Vec<ReplaceTarget>,
    pub summary: DeletePlanSummary,
    /// Why this plan cannot be applied; the UI shows it and blocks Delete.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

/// Result of deleting one proxy or policy.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OutboundDeleteOutcome {
    /// Restores the profile if nothing changed since; short-lived.
    pub undo_token: String,
    /// What happened to everything that used the deleted outbound.
    pub changes: Vec<DeletePlanItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SubscriptionDeleteOutcome {
    /// Restores the profile and the source if nothing changed since; short-lived.
    pub undo_token: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SubscriptionDeleteMode {
    DeleteNodes,
    KeepAsManual,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DeleteSubscriptionInput {
    pub profile_id: String,
    pub source_id: String,
    pub preview_token: String,
    pub confirmed: bool,
    pub mode: SubscriptionDeleteMode,
    /// Only used with `DeleteNodes`; defaults to the recommended resolutions.
    #[serde(default)]
    pub resolutions: SubscriptionDeleteResolutions,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UpdateSubscriptionInput {
    pub profile_id: String,
    pub source_id: String,
    pub settings: super::SubscriptionSettings,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateProfileInput {
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub subscription_url: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub skip_auto_update: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub update_interval_hours: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icon: Option<String>,
    /// Start with everything another profile has instead of an empty one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub copy_from: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdateProfileInput {
    pub id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// Present = set the subscription URL (Some(url)) or clear it (None) — the
    /// outer Option distinguishes "not provided" from "clear". Use
    /// `Some(None)` to clear.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub subscription_url: Option<Option<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub skip_auto_update: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub update_interval_hours: Option<u32>,
    /// Present = set the icon (Some(name)) or clear it (None) — same
    /// double-Option convention as `subscription_url`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icon: Option<Option<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dns: Option<crate::core::dto::profile::DnsConfig>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateProxyInput {
    pub title: String,
    pub config: serde_json::Value,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdateProxyInput {
    pub tag: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub config: Option<serde_json::Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub enabled: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreatePolicyInput {
    pub name: String,
    pub kind: ProxyPolicyType,
    pub members: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub selected_member_tag: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub test_url: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub interval_seconds: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tolerance_ms: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub strategy: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub weights: Option<Vec<u32>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdatePolicyInput {
    pub tag: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<ProxyPolicyType>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub members: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub selected_member_tag: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub test_url: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub interval_seconds: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tolerance_ms: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub strategy: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub weights: Option<Vec<u32>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SelectPolicyMemberInput {
    pub policy_tag: String,
    pub member_tag: String,
}
