// src-tauri/src/core/subscription_delete.rs
//
// Deleting a subscription together with its nodes. Everything that pointed at
// those nodes needs a decision: leave the group, point a rule elsewhere, drop
// a detour, and so on. The user picks one strategy for all of it and can
// override any single item.
//
// `plan_delete` is pure: it takes the profile before the delete and the
// resolutions, and returns the profile after plus a plan describing every
// item and what happens to it. The same function serves the live preview in
// the dialog and the real delete, so what the user sees is what is applied.
//
// Cascade: deleting an owner (a proxy, or a group left empty) removes its tag
// too, so the next round finds what pointed at *that*. Rounds repeat until no
// reference to a removed tag is left.

use std::collections::{HashMap, HashSet};

use crate::core::{
    dto::{
        DeletePlanItem, ReplaceTarget, ResolutionAction, ResolutionActionKind as Act,
        ResolutionStrategy, SubscriptionDeletePlan, SubscriptionDeleteResolutions,
        SubscriptionDependency, SubscriptionDependencyKind as Kind, ZeytunCore,
        DEFAULT_FINAL_OUTBOUND, DEFAULT_SELECTOR_POLICY_TAG,
    },
    link_parser,
    models::proxy::ProxyServer,
    subscription::SubscriptionManager,
    zeytun_core_config::DNS_FOLLOW_MODE,
};

/// Each round removes at least one reference or owner, so real profiles
/// settle in a few rounds; the cap only stops a replace target that keeps
/// getting deleted from looping forever.
const MAX_ROUNDS: usize = 32;

const BUILTINS: [&str; 2] = ["direct", "block"];

/// The choices offered for a kind, recommended first.
pub(crate) fn options(kind: Kind) -> &'static [Act] {
    match kind {
        Kind::PolicyMember => &[Act::Remove, Act::Replace],
        Kind::EmptyPolicy => &[Act::Delete, Act::Replace],
        Kind::ProxyChain => &[Act::Delete, Act::Replace],
        Kind::ProxyDetour => &[Act::Remove, Act::Replace, Act::Delete],
        Kind::Route => &[Act::Replace, Act::Delete, Act::Disable],
        // No Delete: DNS and routing rules may match on the rule set.
        Kind::RulesetAction => &[Act::Replace, Act::Disable],
        Kind::Final => &[Act::Replace],
        Kind::TempRule | Kind::SessionRule => &[Act::Delete, Act::Replace, Act::Disable],
        Kind::DnsDetour | Kind::RulesetDownloadPolicy => &[Act::Remove, Act::Replace],
        // Fixed automatically by normalize_policy_graph; never an item.
        Kind::PolicySelection => &[],
    }
}

fn with_target(act: Act, target: &str) -> ResolutionAction {
    match act {
        Act::Replace => ResolutionAction::Replace {
            target: target.into(),
        },
        Act::Remove => ResolutionAction::Remove,
        Act::Delete => ResolutionAction::Delete,
        Act::Disable => ResolutionAction::Disable,
    }
}

fn from_strategy(kind: Kind, strategy: &ResolutionStrategy) -> ResolutionAction {
    let offered = options(kind);
    let recommended = with_target(offered[0], DEFAULT_SELECTOR_POLICY_TAG);
    match strategy {
        ResolutionStrategy::Recommended => recommended,
        ResolutionStrategy::ReplaceWith { target } if offered.contains(&Act::Replace) => {
            ResolutionAction::Replace {
                target: target.clone(),
            }
        }
        ResolutionStrategy::RemoveAll => [Act::Delete, Act::Remove]
            .into_iter()
            .find(|act| offered.contains(act))
            .map(|act| with_target(act, DEFAULT_SELECTOR_POLICY_TAG))
            .unwrap_or(recommended),
        ResolutionStrategy::ReplaceWith { .. } => recommended,
    }
}

struct Labels {
    names: HashMap<String, String>,
}

impl Labels {
    fn new(profile: &ZeytunCore) -> Self {
        let mut names = HashMap::new();
        for proxy in &profile.proxies {
            names.insert(proxy.tag.clone(), proxy.title.clone());
        }
        for policy in &profile.policies {
            let name = if policy.tag == DEFAULT_SELECTOR_POLICY_TAG {
                "Selected proxy".to_string()
            } else {
                policy.name.clone()
            };
            names.insert(policy.tag.clone(), name);
        }
        names.insert("direct".into(), "Direct".into());
        names.insert("block".into(), "Block".into());
        Self { names }
    }

    fn tag(&self, tag: &str) -> String {
        self.names.get(tag).cloned().unwrap_or_else(|| tag.into())
    }

    fn owner(&self, profile: &ZeytunCore, kind: Kind, owner: &str) -> String {
        let rule = |rules: &[crate::core::dto::TempRule]| {
            rules
                .iter()
                .find(|r| r.id.to_string() == owner)
                .map(|r| r.value.clone())
        };
        let label = match kind {
            Kind::PolicyMember | Kind::PolicySelection | Kind::EmptyPolicy => Some(self.tag(owner)),
            Kind::ProxyChain | Kind::ProxyDetour => Some(self.tag(owner)),
            Kind::Final => Some("Final rule".into()),
            Kind::Route => profile
                .rules
                .iter()
                .find(|r| r.id.to_string() == owner)
                .map(|r| r.value.clone()),
            Kind::TempRule => rule(&profile.temp_rules),
            Kind::SessionRule => rule(&profile.session_rules),
            Kind::DnsDetour => profile
                .dns
                .iter()
                .flat_map(|d| d.servers.iter().flatten())
                .find(|s| s.tag == owner)
                .map(|s| s.name.clone()),
            Kind::RulesetAction | Kind::RulesetDownloadPolicy => profile
                .rule_sets
                .iter()
                .flatten()
                .find(|r| r.tag == owner)
                .map(|r| r.name.clone().unwrap_or_else(|| r.tag.clone())),
        };
        label
            .filter(|l| !l.is_empty())
            .unwrap_or_else(|| owner.into())
    }
}

/// Outbounds a reference may be pointed at: whatever survives the delete.
fn replace_targets(after: &ZeytunCore, labels: &Labels) -> Vec<ReplaceTarget> {
    let mut targets = Vec::new();
    for policy in &after.policies {
        targets.push(ReplaceTarget {
            tag: policy.tag.clone(),
            label: labels.tag(&policy.tag),
            kind: "policy".into(),
        });
    }
    for proxy in &after.proxies {
        targets.push(ReplaceTarget {
            tag: proxy.tag.clone(),
            label: proxy.title.clone(),
            kind: "proxy".into(),
        });
    }
    for builtin in BUILTINS {
        targets.push(ReplaceTarget {
            tag: builtin.into(),
            label: labels.tag(builtin),
            kind: "builtin".into(),
        });
    }
    targets
}

fn target_exists(profile: &ZeytunCore, tag: &str) -> bool {
    BUILTINS.contains(&tag)
        || profile.policies.iter().any(|p| p.tag == tag)
        || profile.proxies.iter().any(|p| p.tag == tag)
}

/// Rewrite the detours and chain hops of one proxy that point at `targets`.
/// `replacement` None drops them; a chain with no hops left is an error the
/// caller turns into "delete it instead".
fn rewrite_proxy_refs(
    proxy: &mut crate::core::dto::Proxy,
    targets: &HashSet<String>,
    replacement: Option<&str>,
) -> Result<(), String> {
    let server = link_parser::proxy_to_proxy_server(proxy)?;
    let mut value = serde_json::to_value(&server).map_err(|e| e.to_string())?;
    fn walk(value: &mut serde_json::Value, targets: &HashSet<String>, replacement: Option<&str>) {
        match value {
            serde_json::Value::Object(map) => {
                let hit = map
                    .get("detour")
                    .and_then(|d| d.as_str())
                    .is_some_and(|d| targets.contains(d));
                if hit {
                    match replacement {
                        Some(tag) => {
                            map.insert("detour".into(), tag.into());
                        }
                        None => {
                            map.remove("detour");
                        }
                    }
                }
                if let Some(serde_json::Value::Array(hops)) = map.get_mut("proxies") {
                    let mut next = Vec::new();
                    for hop in hops.drain(..) {
                        match hop.as_str() {
                            Some(tag) if targets.contains(tag) => {
                                if let Some(tag) = replacement {
                                    next.push(tag.into());
                                }
                            }
                            _ => next.push(hop),
                        }
                    }
                    *hops = next;
                }
                for child in map.values_mut() {
                    walk(child, targets, replacement);
                }
            }
            serde_json::Value::Array(items) => {
                for item in items {
                    walk(item, targets, replacement);
                }
            }
            _ => {}
        }
    }
    walk(&mut value, targets, replacement);
    let server: ProxyServer = serde_json::from_value(value).map_err(|e| e.to_string())?;
    if let crate::core::models::proxy::Protocol::Chain(chain) = &server.protocol {
        if chain.proxies.is_empty() {
            return Err(format!("chain `{}` would have no hops left", proxy.title));
        }
    }
    proxy.config = serde_json::to_value(&server).ok();
    proxy.link = String::new();
    Ok(())
}

/// Apply one decision. Deleting an owner adds its tag to `removed`, which
/// starts the next round of the cascade.
fn apply(
    profile: &mut ZeytunCore,
    kind: Kind,
    owner: &str,
    targets: &HashSet<String>,
    action: &ResolutionAction,
    removed: &mut HashSet<String>,
) -> Result<(), String> {
    use ResolutionAction as A;
    let replacement = match action {
        A::Replace { target } => Some(target.as_str()),
        _ => None,
    };
    let retarget = |outbound: &mut String, orphaned: Option<&mut bool>, enabled: &mut bool| {
        match action {
            A::Replace { target } => {
                *outbound = target.clone();
                if let Some(o) = orphaned {
                    *o = false;
                }
            }
            // A disabled rule still compiles, so it must not point at a
            // missing outbound; mark it the way delete_proxy does.
            A::Disable => {
                *outbound = DEFAULT_FINAL_OUTBOUND.into();
                if let Some(o) = orphaned {
                    *o = true;
                }
                *enabled = false;
            }
            _ => {}
        }
    };
    match kind {
        Kind::PolicyMember | Kind::EmptyPolicy => {
            if kind == Kind::EmptyPolicy && *action == A::Delete {
                profile.policies.retain(|p| p.tag != owner);
                removed.insert(owner.into());
                return Ok(());
            }
            let policy = profile
                .policies
                .iter_mut()
                .find(|p| p.tag == owner)
                .ok_or("group not found")?;
            if let Some(tag) = replacement {
                if tag == owner {
                    return Err(format!("`{}` can't contain itself", policy.name));
                }
            }
            let members = policy.members.take().unwrap_or_default();
            // Balancer weights are positional: keep them paired with members.
            let weights = policy.weights.take();
            let mut next: Vec<(String, Option<u32>)> = Vec::new();
            if kind == Kind::EmptyPolicy {
                if let Some(tag) = replacement {
                    next.push((tag.into(), weights.as_ref().map(|_| 1)));
                }
            } else {
                for (i, member) in members.into_iter().enumerate() {
                    let weight = weights.as_ref().and_then(|w| w.get(i).copied());
                    if !targets.contains(&member) {
                        next.push((member, weight));
                    } else if let Some(tag) = replacement {
                        next.push((tag.into(), weight));
                    }
                }
                let mut seen = HashSet::new();
                next.retain(|(m, _)| seen.insert(m.clone()));
            }
            policy.weights = weights.map(|_| next.iter().map(|(_, w)| w.unwrap_or(1)).collect());
            policy.members = Some(next.into_iter().map(|(m, _)| m).collect());
        }
        Kind::ProxyChain | Kind::ProxyDetour => {
            if *action == A::Delete {
                profile.proxies.retain(|p| p.tag != owner);
                removed.insert(owner.into());
                return Ok(());
            }
            let proxy = profile
                .proxies
                .iter_mut()
                .find(|p| p.tag == owner)
                .ok_or("proxy not found")?;
            rewrite_proxy_refs(proxy, targets, replacement)?;
        }
        Kind::Route | Kind::Final => {
            if kind == Kind::Route && *action == A::Delete {
                profile.rules.retain(|r| r.id.to_string() != owner);
                return Ok(());
            }
            let rule = profile
                .rules
                .iter_mut()
                .find(|r| r.id.to_string() == owner)
                .ok_or("rule not found")?;
            retarget(
                &mut rule.outbound,
                Some(&mut rule.orphaned),
                &mut rule.enabled,
            );
        }
        Kind::TempRule | Kind::SessionRule => {
            let rules = if kind == Kind::TempRule {
                &mut profile.temp_rules
            } else {
                &mut profile.session_rules
            };
            if *action == A::Delete {
                rules.retain(|r| r.id.to_string() != owner);
                return Ok(());
            }
            let rule = rules
                .iter_mut()
                .find(|r| r.id.to_string() == owner)
                .ok_or("rule not found")?;
            retarget(
                &mut rule.outbound,
                Some(&mut rule.orphaned),
                &mut rule.enabled,
            );
        }
        Kind::DnsDetour => {
            let server = profile
                .dns
                .iter_mut()
                .flat_map(|d| d.servers.iter_mut().flatten())
                .find(|s| s.tag == owner)
                .ok_or("DNS server not found")?;
            server.detour = Some(replacement.unwrap_or(DNS_FOLLOW_MODE).to_string());
        }
        Kind::RulesetAction | Kind::RulesetDownloadPolicy => {
            let rule_set = profile
                .rule_sets
                .iter_mut()
                .flatten()
                .find(|r| r.tag == owner)
                .ok_or("rule set not found")?;
            if kind == Kind::RulesetDownloadPolicy {
                rule_set.download_policy = replacement.map(String::from);
            } else {
                retarget(&mut rule_set.action, None, &mut rule_set.enabled);
            }
        }
        Kind::PolicySelection => {}
    }
    Ok(())
}

/// Non-root groups that have no members left and were not empty before.
fn newly_empty_groups(before: &ZeytunCore, after: &ZeytunCore) -> Vec<String> {
    let had_members = |profile: &ZeytunCore, tag: &str| {
        profile
            .policies
            .iter()
            .find(|p| p.tag == tag)
            .is_some_and(|p| p.members.as_ref().is_some_and(|m| !m.is_empty()))
    };
    after
        .policies
        .iter()
        .filter(|p| p.tag != DEFAULT_SELECTOR_POLICY_TAG)
        .filter(|p| p.members.as_ref().is_none_or(|m| m.is_empty()))
        .filter(|p| had_members(before, &p.tag))
        .map(|p| p.tag.clone())
        .collect()
}

/// Point whatever refers to a missing outbound at something that exists, so
/// the profile compiles again. Older builds left such references behind when a
/// policy or proxy was deleted, and the core then refused to start for good.
/// Returns how many references were repaired.
///
/// Nothing is deleted here. A proxy chain with a missing hop is left alone:
/// dropping the hop would silently change where its traffic exits.
pub(crate) fn repair_missing_targets(profile: &mut ZeytunCore) -> usize {
    let unknown = SubscriptionManager::unknown_targets(profile);
    if unknown.is_empty() {
        return 0;
    }
    let mut repaired = 0;
    for dep in SubscriptionManager::references_to(profile, &unknown) {
        let act = match dep.kind {
            Kind::Route
            | Kind::Final
            | Kind::TempRule
            | Kind::SessionRule
            | Kind::RulesetAction => Act::Replace,
            Kind::DnsDetour | Kind::RulesetDownloadPolicy | Kind::ProxyDetour => Act::Remove,
            Kind::PolicyMember | Kind::PolicySelection | Kind::EmptyPolicy | Kind::ProxyChain => {
                continue
            }
        };
        let action = with_target(act, DEFAULT_SELECTOR_POLICY_TAG);
        if apply(
            profile,
            dep.kind,
            &dep.owner,
            &unknown,
            &action,
            &mut HashSet::new(),
        )
        .is_ok()
        {
            repaired += 1;
        }
    }
    repaired
}

/// Plan (and, through the returned profile, perform) deleting `source_id`'s
/// nodes. `plan.error` is set when the result can't be applied.
pub(crate) fn plan_delete(
    before: &ZeytunCore,
    source_id: &str,
    resolutions: &SubscriptionDeleteResolutions,
) -> (ZeytunCore, SubscriptionDeletePlan) {
    let removed = before
        .proxies
        .iter()
        .filter(|p| p.source_id.as_deref() == Some(source_id))
        .map(|p| p.tag.clone())
        .collect();
    plan_removal(before, removed, resolutions)
}

/// The same for any set of proxies and policies, given by tag.
pub(crate) fn plan_removal(
    before: &ZeytunCore,
    mut removed: HashSet<String>,
    resolutions: &SubscriptionDeleteResolutions,
) -> (ZeytunCore, SubscriptionDeletePlan) {
    let labels = Labels::new(before);
    let mut after = before.clone();
    after.proxies.retain(|p| !removed.contains(&p.tag));
    after.policies.retain(|p| !removed.contains(&p.tag));
    // References that were already broken would fail validation below and
    // block the delete, so they are resolved along with it.
    removed.extend(SubscriptionManager::unknown_targets(before));

    let mut plan = SubscriptionDeletePlan::default();
    // Which deleted owner removed a tag, to explain follow-on items.
    let mut cause: HashMap<String, String> = HashMap::new();
    let mut handled_empty: HashSet<String> = HashSet::new();
    let overrides: HashMap<(Kind, &str), &ResolutionAction> = resolutions
        .overrides
        .iter()
        .map(|o| ((o.kind, o.owner.as_str()), &o.action))
        .collect();

    let fail = |plan: &mut SubscriptionDeletePlan, error: String| {
        if plan.error.is_none() {
            plan.error = Some(error);
        }
    };

    for round in 0.. {
        if round == MAX_ROUNDS {
            fail(
                &mut plan,
                "these choices keep removing their own replacement; pick another target".into(),
            );
            break;
        }
        let mut deps: Vec<SubscriptionDependency> =
            SubscriptionManager::references_to(&after, &removed)
                .into_iter()
                .filter(|d| d.kind != Kind::PolicySelection)
                .collect();
        for tag in newly_empty_groups(before, &after) {
            if handled_empty.insert(tag.clone()) {
                deps.push(SubscriptionDependency {
                    kind: Kind::EmptyPolicy,
                    owner: tag,
                    proxy_tag: String::new(),
                });
            }
        }
        if deps.is_empty() {
            break;
        }
        // One item per (kind, owner), keeping first-seen order.
        let mut order: Vec<(Kind, String)> = Vec::new();
        let mut grouped: HashMap<(Kind, String), HashSet<String>> = HashMap::new();
        for dep in deps {
            let key = (dep.kind, dep.owner);
            if !grouped.contains_key(&key) {
                order.push(key.clone());
            }
            let set = grouped.entry(key).or_default();
            if !dep.proxy_tag.is_empty() {
                set.insert(dep.proxy_tag);
            }
        }
        let mut progressed = false;
        for (kind, owner) in order {
            let targets = &grouped[&(kind, owner.clone())];
            let offered = options(kind);
            let (action, overridden) = match overrides.get(&(kind, owner.as_str())) {
                Some(action) if offered.contains(&action.kind()) => ((*action).clone(), true),
                _ => (from_strategy(kind, &resolutions.strategy), false),
            };
            if let ResolutionAction::Replace { target } = &action {
                if removed.contains(target) || !target_exists(&after, target) {
                    fail(
                        &mut plan,
                        format!(
                            "{} is being removed; pick another replacement",
                            labels.tag(target)
                        ),
                    );
                }
            }
            let owner_label = labels.owner(before, kind, &owner);
            let mut target_labels: Vec<String> = targets.iter().map(|t| labels.tag(t)).collect();
            target_labels.sort();
            let caused_by = targets
                .iter()
                .find_map(|t| cause.get(t).cloned())
                .or_else(|| (kind == Kind::EmptyPolicy).then(|| "its members were removed".into()));
            let removed_before = removed.len();
            if let Err(error) = apply(&mut after, kind, &owner, targets, &action, &mut removed) {
                fail(&mut plan, format!("{owner_label}: {error}"));
            }
            if removed.len() > removed_before {
                cause.insert(owner.clone(), owner_label.clone());
            }
            progressed = true;
            // A later round can reach the same owner again (a group that held
            // both a node and a group deleted since). Keep it one item.
            if let Some(seen) = plan
                .items
                .iter_mut()
                .find(|i| i.kind == kind && i.owner == owner)
            {
                for label in target_labels {
                    if !seen.targets.contains(&label) {
                        seen.targets.push(label);
                    }
                }
                continue;
            }
            match action.kind() {
                Act::Replace => plan.summary.replaced += 1,
                Act::Remove => plan.summary.removed += 1,
                Act::Delete => plan.summary.deleted += 1,
                Act::Disable => plan.summary.disabled += 1,
            }
            plan.items.push(DeletePlanItem {
                kind,
                owner,
                owner_label,
                targets: target_labels,
                options: offered.to_vec(),
                action,
                overridden,
                caused_by,
            });
        }
        if !progressed || plan.error.is_some() {
            break;
        }
    }

    after.normalize_policy_graph();
    if plan.error.is_none() {
        if let Err(error) = SubscriptionManager::validate_candidate(&after) {
            plan.error = Some(error);
        }
    }
    plan.replace_targets = replace_targets(&after, &labels);
    (after, plan)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::dto::{
        Proxy, ProxyOrigin, ProxyPolicy, ProxyPolicyType, ResolutionOverride, Rule, RuleType,
        FINAL_RULE_ID,
    };

    fn proxy(tag: &str, source: Option<&str>) -> Proxy {
        Proxy {
            tag: tag.into(),
            origin: if source.is_some() {
                ProxyOrigin::Subscription
            } else {
                ProxyOrigin::Manual
            },
            source_id: source.map(String::from),
            available: true,
            title: tag.to_uppercase(),
            protocol: "vless".into(),
            link: format!(
                "vless://00000000-0000-0000-0000-000000000000@{tag}.example.com:443?security=none#{tag}"
            ),
            enabled: true,
            transport: None,
            config: None,
        }
    }

    fn group(tag: &str, members: &[&str]) -> ProxyPolicy {
        ProxyPolicy {
            tag: tag.into(),
            name: tag.to_uppercase(),
            kind: Some(ProxyPolicyType::Selector),
            members: Some(members.iter().map(|m| m.to_string()).collect()),
            selected_member_tag: members.first().map(|m| m.to_string()),
            test_url: None,
            interval_seconds: None,
            tolerance_ms: None,
            strategy: None,
            weights: None,
        }
    }

    fn rule(id: u64, kind: RuleType, outbound: &str) -> Rule {
        Rule {
            id,
            kind,
            value: format!("rule-{id}"),
            outbound: outbound.into(),
            comment: String::new(),
            rule_set: None,
            orphaned: false,
            enabled: true,
        }
    }

    /// sub1 owns a and b; m is manual. "mixed" keeps m after the delete,
    /// "only-sub" loses everything.
    fn profile() -> ZeytunCore {
        let mut profile = ZeytunCore {
            proxies: vec![
                proxy("a", Some("sub1")),
                proxy("b", Some("sub1")),
                proxy("m", None),
            ],
            policies: vec![group("mixed", &["a", "m"]), group("only-sub", &["a", "b"])],
            rules: vec![
                rule(1, RuleType::Domain, "a"),
                rule(2, RuleType::Domain, "only-sub"),
                rule(99, RuleType::Final, "b"),
            ],
            ..ZeytunCore::default()
        };
        profile.normalize_policy_graph();
        profile
    }

    fn item<'a>(plan: &'a SubscriptionDeletePlan, kind: Kind, owner: &str) -> &'a DeletePlanItem {
        plan.items
            .iter()
            .find(|i| i.kind == kind && i.owner == owner)
            .unwrap_or_else(|| panic!("no {kind:?} item for {owner}: {:#?}", plan.items))
    }

    #[test]
    fn recommended_plan_cascades_through_an_emptied_group() {
        let (after, plan) = plan_delete(&profile(), "sub1", &Default::default());
        assert_eq!(plan.error, None);
        assert_eq!(
            item(&plan, Kind::PolicyMember, "mixed").action,
            ResolutionAction::Remove
        );
        assert_eq!(
            item(&plan, Kind::EmptyPolicy, "only-sub").action,
            ResolutionAction::Delete
        );
        // Rule 2 pointed at the group, not the nodes: found in the next round.
        let follow_on = item(&plan, Kind::Route, "2");
        assert_eq!(follow_on.caused_by.as_deref(), Some("ONLY-SUB"));
        assert!(after.proxies.iter().all(|p| p.tag == "m"));
        assert!(after.policies.iter().all(|p| p.tag != "only-sub"));
        for id in [1, 2, FINAL_RULE_ID] {
            let rule = after.rules.iter().find(|r| r.id == id).unwrap();
            assert_eq!(rule.outbound, DEFAULT_SELECTOR_POLICY_TAG, "rule {id}");
        }
    }

    #[test]
    fn replace_with_strategy_keeps_groups_and_points_everything_at_the_target() {
        let resolutions = SubscriptionDeleteResolutions {
            strategy: ResolutionStrategy::ReplaceWith { target: "m".into() },
            overrides: vec![],
        };
        let (after, plan) = plan_delete(&profile(), "sub1", &resolutions);
        assert_eq!(plan.error, None);
        let only_sub = after.policies.iter().find(|p| p.tag == "only-sub").unwrap();
        assert_eq!(only_sub.members.as_deref(), Some(&["m".to_string()][..]));
        assert!(after
            .rules
            .iter()
            .all(|r| r.outbound == "m" || r.outbound == "only-sub"));
    }

    #[test]
    fn override_beats_strategy_and_disable_parks_the_rule_on_direct() {
        let resolutions = SubscriptionDeleteResolutions {
            strategy: ResolutionStrategy::Recommended,
            overrides: vec![ResolutionOverride {
                kind: Kind::Route,
                owner: "1".into(),
                action: ResolutionAction::Disable,
            }],
        };
        let (after, plan) = plan_delete(&profile(), "sub1", &resolutions);
        assert!(item(&plan, Kind::Route, "1").overridden);
        let rule = after.rules.iter().find(|r| r.id == 1).unwrap();
        assert!(!rule.enabled && rule.orphaned);
        assert_eq!(rule.outbound, DEFAULT_FINAL_OUTBOUND);
    }

    #[test]
    fn replacing_with_a_removed_node_is_an_error() {
        let resolutions = SubscriptionDeleteResolutions {
            strategy: ResolutionStrategy::ReplaceWith { target: "a".into() },
            overrides: vec![],
        };
        let (_, plan) = plan_delete(&profile(), "sub1", &resolutions);
        assert!(plan.error.unwrap().contains("being removed"));
    }

    #[test]
    fn replace_targets_only_list_what_survives() {
        let (_, plan) = plan_delete(&profile(), "sub1", &Default::default());
        let tags: Vec<_> = plan
            .replace_targets
            .iter()
            .map(|t| t.tag.as_str())
            .collect();
        assert!(tags.contains(&"m") && tags.contains(&DEFAULT_SELECTOR_POLICY_TAG));
        assert!(!tags.contains(&"a") && !tags.contains(&"only-sub"));
    }

    #[test]
    fn no_dependencies_means_an_empty_plan() {
        let mut profile = profile();
        profile
            .policies
            .retain(|p| p.tag == DEFAULT_SELECTOR_POLICY_TAG);
        profile.rules.retain(|r| r.id == FINAL_RULE_ID);
        profile.rules[0].outbound = "direct".into();
        let (after, plan) = plan_delete(&profile, "sub1", &Default::default());
        assert!(plan.items.is_empty() && plan.error.is_none());
        assert_eq!(after.proxies.len(), 1);
    }

    #[test]
    fn remove_all_deletes_rules_but_keeps_a_valid_final() {
        let resolutions = SubscriptionDeleteResolutions {
            strategy: ResolutionStrategy::RemoveAll,
            overrides: vec![],
        };
        let (after, plan) = plan_delete(&profile(), "sub1", &resolutions);
        assert_eq!(plan.error, None);
        assert_eq!(
            item(&plan, Kind::Route, "1").action,
            ResolutionAction::Delete
        );
        // Rule 2 used the group that was deleted, so it goes too.
        assert_eq!(after.rules.len(), 1);
        assert_eq!(after.rules[0].id, FINAL_RULE_ID);
        assert_eq!(after.rules[0].outbound, DEFAULT_SELECTOR_POLICY_TAG);
    }

    #[test]
    fn an_owner_reached_in_two_rounds_is_one_item() {
        let mut profile = profile();
        let mixed = profile
            .policies
            .iter_mut()
            .find(|p| p.tag == "mixed")
            .unwrap();
        mixed.members = Some(vec!["a".into(), "only-sub".into(), "m".into()]);
        let (after, plan) = plan_delete(&profile, "sub1", &Default::default());
        assert_eq!(plan.error, None);
        let items: Vec<_> = plan.items.iter().filter(|i| i.owner == "mixed").collect();
        assert_eq!(items.len(), 1, "{items:#?}");
        assert_eq!(items[0].targets, ["A", "ONLY-SUB"]);
        // "mixed" and "only-sub" each lose members once.
        assert_eq!(plan.summary.removed, 2);
        let mixed = after.policies.iter().find(|p| p.tag == "mixed").unwrap();
        assert_eq!(mixed.members.as_deref(), Some(&["m".to_string()][..]));
    }

    #[test]
    fn deleting_a_policy_repoints_its_rules_so_the_profile_still_compiles() {
        let mut before = profile();
        before.rules.insert(0, rule(3, RuleType::Domain, "mixed"));
        before.normalize_policy_graph();
        let (after, plan) = plan_removal(
            &before,
            HashSet::from(["mixed".to_string()]),
            &Default::default(),
        );
        assert_eq!(plan.error, None);
        assert!(after.policies.iter().all(|p| p.tag != "mixed"));
        let moved = after.rules.iter().find(|r| r.id == 3).unwrap();
        assert_eq!(moved.outbound, DEFAULT_SELECTOR_POLICY_TAG);
        assert!(moved.enabled);
        assert_eq!(plan.items.len(), 1, "{:#?}", plan.items);
        assert_eq!(SubscriptionManager::validate_candidate(&after), Ok(()));
    }

    #[test]
    fn a_broken_reference_does_not_block_an_unrelated_delete() {
        let mut before = profile();
        before.rules.insert(0, rule(3, RuleType::Domain, "gone"));
        let (after, plan) = plan_removal(
            &before,
            HashSet::from(["mixed".to_string()]),
            &Default::default(),
        );
        assert_eq!(plan.error, None);
        let repaired = after.rules.iter().find(|r| r.id == 3).unwrap();
        assert_eq!(repaired.outbound, DEFAULT_SELECTOR_POLICY_TAG);
    }

    #[test]
    fn repair_fixes_references_left_by_older_builds() {
        let mut broken = profile();
        broken.rules.insert(0, rule(3, RuleType::Domain, "gone"));
        broken
            .rules
            .iter_mut()
            .find(|r| r.id == FINAL_RULE_ID)
            .unwrap()
            .outbound = "gone".into();
        assert!(SubscriptionManager::validate_candidate(&broken)
            .unwrap_err()
            .contains("gone"));
        assert_eq!(repair_missing_targets(&mut broken), 2);
        assert_eq!(SubscriptionManager::validate_candidate(&broken), Ok(()));
        assert_eq!(broken.rules.iter().filter(|r| r.id == 3).count(), 1);
        assert_eq!(repair_missing_targets(&mut broken), 0);
        // A healthy profile is left exactly as it was.
        let mut healthy = profile();
        assert_eq!(repair_missing_targets(&mut healthy), 0);
        assert_eq!(
            serde_json::to_value(&healthy).unwrap(),
            serde_json::to_value(profile()).unwrap()
        );
    }
}
