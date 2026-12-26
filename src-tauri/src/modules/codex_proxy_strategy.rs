//! Pure logic of custom strategies: builds a new catalog from copies of the ticked nodes and one group.
//! No disk, network or account access; the caller looks up sources, saves and unbinds.
//! It stores copies of the outbounds, and accounts refer to the source and resource ids, not to names.
use crate::modules::codex_proxy_subscription_parser::{
    self as parser, ParsedCatalog, ParsedGroup, ParsedNode,
};
use serde::Deserialize;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::HashSet;

/// Kind of a strategy source, the third catalog kind next to `subscription` and `manual`.
pub const KIND: &str = "strategy";
/// Most members a strategy may have, matching what a group and each connection can handle.
pub const MAX_MEMBERS: usize = 64;
/// Default health check address, the same one the encoder uses when none is given.
const DEFAULT_TEST_URL: &str = "https://www.gstatic.com/generate_204";
const DEFAULT_INTERVAL: u64 = 30;
const DEFAULT_TOLERANCE: u16 = 50;
const INTERVAL_RANGE: (u64, u64) = (30, 3600);
/// Stored in seconds, converted to milliseconds for the core; 30 seconds are enough for slow nodes.
const TIMEOUT_RANGE: (u64, u64) = (1, 30);
const TOLERANCE_RANGE: (u64, u64) = (0, 1000);
/// Fixed error codes, so a failed check reveals no internals over IPC.
const INVALID: &str = "CATALOG_INVALID";
const KINDS: [&str; 4] = ["select", "fallback", "url-test", "load-balance"];

/// Strategy member: a supported node of some source whose outbound is copied on save.
#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StrategyMember {
    pub source_id: String,
    pub item_id: String,
}

/// Optional settings; missing ones use the defaults of the core and the encoder.
#[derive(Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StrategyOptions {
    #[serde(default)]
    pub url: Option<String>,
    #[serde(default)]
    pub interval: Option<i64>,
    #[serde(default)]
    pub timeout: Option<i64>,
    #[serde(default)]
    pub tolerance: Option<i64>,
    #[serde(default)]
    pub lazy: Option<bool>,
}

/// Node definition to copy, resolved by the caller; this module only assembles it.
pub struct StrategyNode {
    pub name: String,
    pub protocol: String,
    pub outbound: Value,
    pub dependencies: Option<ParsedCatalog>,
}

pub fn copy_node(node: &ParsedNode, catalog: &ParsedCatalog, rescope: bool) -> Result<StrategyNode, String> {
    if let Some(profile) = &catalog.native {
        let (target, selections) = parser::native::binding_target(catalog, &node.id, &Default::default())?;
        return Ok(StrategyNode { name:node.name.clone(),protocol:node.protocol.clone(),
            outbound:parser::native::envelope(profile,target,selections),dependencies:None });
    }
    let mut copy = StrategyNode {
        name: node.name.clone(), protocol: node.protocol.clone(),
        outbound: node.outbound.clone().ok_or(INVALID)?, dependencies: None,
    };
    if parser::dialer(node).is_some_and(|d| d != "DIRECT") {
        let (outbound, nodes, groups) = copy_dependencies(&copy, catalog, rescope)?;
        copy.outbound = outbound;
        copy.dependencies = Some(ParsedCatalog { native: None, nodes, groups });
    }
    Ok(copy)
}

/// Checked settings, within the range the encoder and the core accept.
struct Resolved {
    url: Option<String>,
    interval: Option<u64>,
    timeout_ms: Option<u64>,
    tolerance: Option<u16>,
}

/// All sources execute the same native Mihomo group strategies.
pub fn group_supported(_source_kind: &str, group_kind: &str) -> bool {
    KINDS.contains(&group_kind)
}

/// Same id scheme as the subscription parser: a name always gives the same id.
fn stable_id(kind: &str, value: &str) -> String {
    format!("{:x}", Sha256::digest(format!("{kind}:{value}")))[..24].into()
}

/// The group id comes from the source id, so a new name or member breaks no binding or default.
pub fn group_id(source_id: &str) -> String {
    stable_id("strategy", source_id)
}

/// Renaming the source renames the group; the id stays, so bindings and defaults go on working.
pub fn rename_group(catalog: &mut ParsedCatalog, name: &str) -> Result<(), String> {
    if catalog.nodes.iter().any(|node| node.name == name) {
        // If the group has the name of a member, the encoder finds the node and silently skips the strategy.
        return Err(INVALID.into());
    }
    let group = catalog.groups.first_mut().ok_or_else(|| INVALID.to_string())?;
    group.name = name.to_owned();
    Ok(())
}

fn node_id(name: &str) -> String {
    stable_id("node", name)
}

fn bounded(value: i64, (min, max): (u64, u64)) -> Result<u64, String> {
    let value = u64::try_from(value).map_err(|_| INVALID.to_string())?;
    (min..=max)
        .contains(&value)
        .then_some(value)
        .ok_or_else(|| INVALID.to_string())
}

/// The health check address may not have credentials, a fragment or a scheme other than http(s).
fn test_url(raw: &str) -> Result<String, String> {
    let url = url::Url::parse(raw).map_err(|_| INVALID.to_string())?;
    if !matches!(url.scheme(), "http" | "https")
        || url.host_str().is_none()
        || !url.username().is_empty()
        || url.password().is_some()
        || url.fragment().is_some()
        || raw.len() > 2048
    {
        return Err(INVALID.into());
    }
    Ok(raw.to_owned())
}

fn resolved(options: &StrategyOptions) -> Result<Resolved, String> {
    Ok(Resolved {
        url: options
            .url
            .as_deref()
            .map(str::trim)
            .filter(|url| !url.is_empty())
            .map(test_url)
            .transpose()?,
        interval: options
            .interval
            .map(|value| bounded(value, INTERVAL_RANGE))
            .transpose()?,
        timeout_ms: options
            .timeout
            .map(|value| bounded(value, TIMEOUT_RANGE))
            .transpose()?
            .map(|seconds| seconds * 1000),
        tolerance: options
            .tolerance
            .map(|value| {
                let value = bounded(value, TOLERANCE_RANGE)?;
                u16::try_from(value).map_err(|_| INVALID.to_string())
            })
            .transpose()?,
    })
}

/// Kind, members and settings must be valid before saving; a failure returns only a fixed code.
pub fn validate(
    kind: &str,
    members: &[StrategyMember],
    options: &StrategyOptions,
) -> Result<(), String> {
    if !KINDS.contains(&kind) || members.is_empty() || members.len() > MAX_MEMBERS {
        return Err(INVALID.into());
    }
    let mut seen = HashSet::with_capacity(members.len());
    let invalid = members.iter().any(|member| {
        member.source_id.is_empty()
            || member.source_id.len() > 64
            || member.item_id.is_empty()
            || member.item_id.len() > 64
            || !seen.insert((member.source_id.as_str(), member.item_id.as_str()))
    });
    if invalid {
        return Err(INVALID.into());
    }
    resolved(options).map(|_| ())
}

/// Reads the settings back for the edit dialog, so an edit does not reset them.
/// No node address or credentials are returned.
pub fn options_view(catalog: &ParsedCatalog) -> Option<Value> {
    let group = catalog.groups.first()?;
    let native = group.native.as_ref();
    let mut value = json!({ "kind": group.kind });
    let object = value.as_object_mut()?;
    if let Some(url) = group
        .url
        .as_deref()
        .or_else(|| native.and_then(|value| value.get("url")).and_then(Value::as_str))
    {
        object.insert("url".into(), json!(url));
    }
    if let Some(interval) = group
        .interval
        .or_else(|| native.and_then(|value| value.get("interval")).and_then(Value::as_u64))
    {
        object.insert("interval".into(), json!(interval));
    }
    let tolerance = group
        .tolerance
        .map(u64::from)
        .or_else(|| native.and_then(|value| value.get("tolerance")).and_then(Value::as_u64));
    if let Some(tolerance) = tolerance {
        object.insert("tolerance".into(), json!(tolerance));
    }
    // Stored in milliseconds; the form and validation use seconds.
    if let Some(timeout_ms) = native
        .and_then(|value| value.get("timeout"))
        .and_then(Value::as_u64)
    {
        object.insert("timeout".into(), json!(timeout_ms / 1000));
    }
    if group.kind != "select" {
        object.insert("lazy".into(), json!(true));
    }
    Some(value)
}

/// Native group settings: select has no health check, load-balance has no timeout.
fn native(kind: &str, resolved: &Resolved) -> Value {
    if kind == "select" {
        return json!({"type": "select"});
    }
    let mut native = json!({
        "type": kind,
        "url": resolved.url.clone().unwrap_or_else(|| DEFAULT_TEST_URL.into()),
        "interval": resolved.interval.unwrap_or(DEFAULT_INTERVAL),
    });
    if kind == "url-test" {
        native["tolerance"] = json!(resolved.tolerance.unwrap_or(DEFAULT_TOLERANCE));
    }
    if kind != "load-balance" {
        if let Some(timeout) = resolved.timeout_ms {
            native["timeout"] = json!(timeout);
        }
    }
    native["lazy"] = json!(true);
    native
}

/// Builds the catalog: nodes without duplicate names in the order ticked, which is also the failover order.
pub fn build(
    name: &str,
    kind: &str,
    options: &StrategyOptions,
    group_id: String,
    copies: Vec<StrategyNode>,
) -> Result<ParsedCatalog, String> {
    if !KINDS.contains(&kind) {
        return Err(INVALID.into());
    }
    let resolved = resolved(options)?;
    let mut seen = HashSet::with_capacity(copies.len());
    let mut nodes = Vec::with_capacity(copies.len());
    let mut members = Vec::with_capacity(copies.len());
    let mut dependencies = Vec::new();
    let mut dependency_groups = Vec::new();
    for mut copy in copies {
        // Of equal names only the first is kept, so the core never sees a proxy name twice.
        if !seen.insert(copy.name.clone()) {
            continue;
        }
        members.push(copy.name.clone());
        if let Some(mut catalog) = copy.dependencies.take() {
            dependencies.append(&mut catalog.nodes);
            dependency_groups.append(&mut catalog.groups);
        }
        nodes.push(ParsedNode {
            id: node_id(&copy.name),
            name: copy.name,
            protocol: copy.protocol,
            outbound: Some(copy.outbound),
            error: None,
        });
    }
    // If the group has the name of a member, the encoder finds the node and silently skips the group.
    if members.is_empty()
        || members.len() > MAX_MEMBERS
        || members.iter().any(|member| member == name)
    {
        return Err(INVALID.into());
    }
    let auto = kind != "select";
    let group = ParsedGroup {
        id: group_id,
        name: name.to_owned(),
        kind: kind.to_owned(),
        members,
        url: auto.then(|| {
            resolved
                .url
                .clone()
                .unwrap_or_else(|| DEFAULT_TEST_URL.into())
        }),
        interval: auto.then(|| resolved.interval.unwrap_or(DEFAULT_INTERVAL)),
        tolerance: (kind == "url-test")
            .then(|| resolved.tolerance.unwrap_or(DEFAULT_TOLERANCE)),
        error: None,
        native: Some(native(kind, &resolved)),
    };
    nodes.extend(dependencies);
    let mut groups = vec![group];
    groups.extend(dependency_groups);
    if nodes.len() + groups.len() > 512 { return Err(INVALID.into()); }
    let mut catalog = ParsedCatalog { native: None, nodes, groups };
    // Check the members with the parser's own rules, so no group is saved that cannot run.
    parser::validate(&mut catalog).map_err(|_| INVALID.to_string())?;
    if catalog
        .groups
        .first()
        .is_some_and(|group| group.error.is_some())
    {
        return Err(INVALID.into());
    }
    Ok(catalog)
}

/// A strategy copies the complete chain, keeping dependencies scoped to that
/// member so identically named relays in two subscriptions cannot be mixed.
fn copy_dependencies(copy: &StrategyNode, catalog: &ParsedCatalog, rescope: bool) -> Result<(Value, Vec<ParsedNode>, Vec<ParsedGroup>), String> {
    use crate::modules::codex_proxy_catalog_binding as binding;
    let node_index: std::collections::HashMap<_, _> = catalog.nodes.iter().map(|n| (n.name.as_str(), n)).collect();
    let group_index: std::collections::HashMap<_, _> = catalog.groups.iter().map(|g| (g.name.as_str(), g)).collect();
    let scoped = |name: &str| if !rescope || name == copy.name || binding::is_builtin_name(name) {
        name.to_owned()
    } else { format!("{} · {}", name.chars().take(40).collect::<String>(), &stable_id(&copy.name, name)[..12]) };
    let mut pending = vec![copy.name.clone()];
    let mut seen = HashSet::new();
    let mut nodes = Vec::new();
    let mut groups = Vec::new();
    let mut root = copy.outbound.clone();
    while let Some(name) = pending.pop() {
        if !seen.insert(name.clone()) || binding::is_builtin_name(&name) { continue; }
        if seen.len() > 512 { return Err(INVALID.into()); }
        if let Some(node) = node_index.get(name.as_str()) {
            let mut node = (*node).clone();
            if let Some(dialer) = parser::dialer(&node).map(str::to_owned) {
                pending.push(dialer.clone());
                node.outbound.as_mut().ok_or(INVALID)?["proxy"]["dialer-proxy"] = json!(scoped(&dialer));
            }
            if name == copy.name { root = node.outbound.ok_or(INVALID)?; } else {
                node.name = scoped(&name); node.id = node_id(&node.name); nodes.push(node);
            }
        } else if let Some(group) = group_index.get(name.as_str()) {
            let mut group = (*group).clone();
            pending.extend(group.members.clone());
            group.name = scoped(&name); group.id = stable_id("group", &group.name);
            group.members = group.members.iter().map(|m| scoped(m)).collect();
            if let Some(native) = &mut group.native {
                native["name"] = json!(group.name); native["proxies"] = json!(group.members);
                if let Some(selected) = native.get("default-selected").and_then(Value::as_str).map(str::to_owned) {
                    native["default-selected"] = json!(scoped(&selected));
                }
            }
            groups.push(group);
        } else { return Err(INVALID.into()); }
    }
    Ok((root, nodes, groups))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modules::codex_proxy_catalog_binding as binding;

    fn copies(raw: &str) -> Vec<StrategyNode> {
        parser::parse(raw)
            .unwrap()
            .nodes
            .into_iter()
            .map(|node| StrategyNode {
                dependencies: None,
                name: node.name,
                protocol: node.protocol,
                outbound: node.outbound.unwrap(),
            })
            .collect()
    }

    fn nodes() -> Vec<StrategyNode> {
        copies(
            "proxies:\n  - {name: Alpha, type: trojan, server: alpha.example, port: 443, password: private-alpha}\n  - {name: Beta, type: trojan, server: beta.example, port: 443, password: private-beta}\n  - {name: Gamma, type: trojan, server: gamma.example, port: 443, password: private-gamma}\n",
        )
    }

    fn member(source: &str, item: &str) -> StrategyMember {
        StrategyMember {
            source_id: source.into(),
            item_id: item.into(),
        }
    }

    /// Saving serializes the catalog first, so reading back must work on the same path.
    fn roundtrip_options(catalog: &ParsedCatalog) -> Value {
        let stored = serde_json::to_string(catalog).unwrap();
        options_view(&serde_json::from_str::<ParsedCatalog>(&stored).unwrap()).unwrap()
    }

    /// The encoded group must resolve its members in the order ticked, for all four kinds.
    fn encoded_group(
        catalog: &ParsedCatalog,
        selections: &std::collections::BTreeMap<String, String>,
    ) -> Value {
        let group = catalog.groups[0].id.clone();
        let raw = binding::encode("strategy-source", "Strategy", &group, catalog, selections)
            .unwrap();
        assert!(binding::decode(&raw).is_ok());
        let names = binding::names(&raw).unwrap();
        let outbounds = binding::outbounds(&raw).unwrap();
        let encoded = outbounds
            .iter()
            .find(|outbound| outbound["type"] == "mihomo-group")
            .unwrap()
            .clone();
        let members = encoded["group"]["proxies"]
            .as_array()
            .unwrap()
            .iter()
            .map(|tag| names[tag.as_str().unwrap()].clone())
            .collect::<Vec<_>>();
        assert_eq!(
            members,
            match catalog.groups[0].kind.as_str() {
                // A manual group keeps only the chosen member, the others are encoded in the order ticked.
                "select" => vec![selections[&group].clone()],
                _ => catalog.groups[0].members.clone(),
            },
            "encoded members must match the selection or failover order"
        );
        encoded
    }

    #[test]
    fn every_strategy_kind_encodes_into_a_mihomo_group_with_options() {
        let options = StrategyOptions {
            url: Some("https://health.example/generate_204".into()),
            interval: Some(60),
            timeout: Some(5),
            tolerance: Some(80),
            lazy: Some(true),
        };
        let mut select = std::collections::BTreeMap::new();
        for kind in KINDS {
            let catalog = build(
                "Strategy",
                kind,
                &options,
                "group-id".into(),
                nodes(),
            )
            .unwrap();
            assert_eq!(catalog.groups[0].members, ["Alpha", "Beta", "Gamma"]);
            assert_eq!(catalog.groups[0].kind, kind);
            if kind == "select" {
                select.insert(catalog.groups[0].id.clone(), "Gamma".to_owned());
            }
            let encoded = encoded_group(&catalog, &select);
            let group = &encoded["group"];
            assert_eq!(group["type"], kind);
            if kind == "select" {
                assert_eq!(
                    group["proxies"].as_array().unwrap().len(),
                    1,
                    "a select group encodes only the chosen member"
                );
                assert!(group.get("url").is_none());
                continue;
            }
            assert_eq!(group["url"], "https://health.example/generate_204");
            assert_eq!(group["interval"], 60);
            assert_eq!(group["lazy"], true);
            // Stored in seconds, converted to milliseconds for the core.
            assert_eq!(group.get("timeout").map(Value::as_u64).flatten(), (kind != "load-balance").then_some(5000));
            assert_eq!(
                group.get("tolerance").map(Value::as_u64).flatten(),
                (kind == "url-test").then_some(80)
            );
        }
    }

    /// Missing settings use the defaults and no unknown option reaches the core.
    #[test]
    fn missing_options_fall_back_to_presets() {
        let catalog = build(
            "Strategy",
            "url-test",
            &StrategyOptions::default(),
            "group-id".into(),
            nodes(),
        )
        .unwrap();
        let group = encoded_group(&catalog, &std::collections::BTreeMap::new())["group"].clone();
        assert_eq!(group["url"], DEFAULT_TEST_URL);
        assert_eq!(group["interval"], 30);
        assert_eq!(group["tolerance"], DEFAULT_TOLERANCE);
        assert!(group.get("timeout").is_none());
        assert_eq!(group["lazy"], true);
        assert_eq!(catalog.groups[0].tolerance, Some(DEFAULT_TOLERANCE));
    }

    /// Reading back must return what was saved: seconds, and unset values stay unset.
    #[test]
    fn options_view_roundtrips_saved_and_missing_options() {
        let options = StrategyOptions {
            url: Some("https://health.example/generate_204".into()),
            interval: Some(90),
            timeout: Some(7),
            tolerance: Some(120),
            lazy: Some(false),
        };
        let catalog = build("Strategy", "url-test", &options, "group-id".into(), nodes()).unwrap();
        // Stored in milliseconds; the form and validation use seconds.
        assert_eq!(catalog.groups[0].native.as_ref().unwrap()["timeout"], 7000);
        let view = roundtrip_options(&catalog);
        assert_eq!(view["kind"], "url-test");
        assert_eq!(view["url"], "https://health.example/generate_204");
        assert_eq!(view["interval"], 90);
        assert_eq!(view["timeout"], 7);
        assert_eq!(view["tolerance"], 120);
        assert_eq!(view["lazy"], true, "an old lazy=false must still enable lazy probing");
        // Reading back returns only the type and the saved options.
        assert_eq!(view.as_object().unwrap().len(), 6);

        let defaults = build(
            "Strategy",
            "url-test",
            &StrategyOptions::default(),
            "group-id".into(),
            nodes(),
        )
        .unwrap();
        let view = roundtrip_options(&defaults);
        assert_eq!(view["url"], DEFAULT_TEST_URL);
        assert_eq!(view["interval"], 30);
        assert_eq!(view["tolerance"], DEFAULT_TOLERANCE);
        assert!(view.get("timeout").is_none(), "an unset timeout reads back as empty");
        assert_eq!(view["lazy"], true, "stays enabled when the old field is missing");
    }

    #[test]
    fn duplicated_node_names_keep_the_first_copy_and_the_selection_order() {
        let mut list = nodes();
        list.swap(0, 2);
        list.push(StrategyNode {
            dependencies: None,
            name: "Alpha".into(),
            protocol: "trojan".into(),
            outbound: json!({"type": "mihomo", "proxy": {"name": "other", "type": "trojan"}}),
        });
        let catalog = build(
            "Strategy",
            "fallback",
            &StrategyOptions::default(),
            "group-id".into(),
            list,
        )
        .unwrap();
        assert_eq!(catalog.groups[0].members, ["Gamma", "Beta", "Alpha"]);
        assert_eq!(catalog.nodes.len(), 3);
        assert_eq!(
            catalog.nodes[2].outbound.as_ref().unwrap()["proxy"]["server"],
            "alpha.example"
        );
    }

    #[test]
    fn build_rejects_unknown_kinds_and_group_names_that_shadow_a_member() {
        for kind in ["relay", "auto", "", "SELECT"] {
            assert_eq!(
                build("Strategy", kind, &StrategyOptions::default(), "group-id".into(), nodes())
                    .err()
                    .unwrap(),
                INVALID
            );
        }
        assert_eq!(
            build("Alpha", "fallback", &StrategyOptions::default(), "group-id".into(), nodes())
                .err()
                .unwrap(),
            INVALID,
            "a group named like its member would resolve to the node, so saving must be refused"
        );
        assert_eq!(
            build("Strategy", "fallback", &StrategyOptions::default(), "group-id".into(), vec![])
                .err()
                .unwrap(),
            INVALID
        );
    }

    /// Duplicates, too many members and values out of range must be refused before saving.
    #[test]
    fn input_validation_rejects_duplicates_limits_and_out_of_range_options() {
        let list = [member("source-a", "node-a"), member("source-b", "node-b")];
        assert!(validate("fallback", &list, &StrategyOptions::default()).is_ok());
        assert_eq!(
            validate("fallback", &[], &StrategyOptions::default()).unwrap_err(),
            INVALID
        );
        assert_eq!(
            validate("relay", &list, &StrategyOptions::default()).unwrap_err(),
            INVALID
        );
        assert_eq!(
            validate(
                "fallback",
                &[member("source-a", "node-a"), member("source-a", "node-a")],
                &StrategyOptions::default()
            )
            .unwrap_err(),
            INVALID,
            "the same node of one source must not repeat"
        );
        let mut overflow = Vec::new();
        for index in 0..=MAX_MEMBERS {
            overflow.push(member("source-a", &format!("node-{index}")));
        }
        assert_eq!(
            validate("fallback", &overflow, &StrategyOptions::default()).unwrap_err(),
            INVALID
        );
        assert_eq!(
            validate("fallback", &[member("", "node-a")], &StrategyOptions::default()).unwrap_err(),
            INVALID
        );
        let options = |interval, timeout, tolerance| StrategyOptions {
            url: None,
            interval,
            timeout,
            tolerance,
            lazy: None,
        };
        assert!(validate("fallback", &list, &options(Some(30), Some(1), Some(0))).is_ok());
        assert!(validate("fallback", &list, &options(Some(3600), Some(30), Some(1000))).is_ok());
        for invalid in [
            options(Some(29), None, None),
            options(Some(3601), None, None),
            options(Some(-1), None, None),
            options(None, Some(0), None),
            options(None, Some(31), None),
            options(None, None, Some(1001)),
            options(None, None, Some(-1)),
        ] {
            assert_eq!(validate("fallback", &list, &invalid).unwrap_err(), INVALID);
        }
        for url in [
            Some(""),
            Some("  "),
            Some("https://health.example/204"),
            Some("http://health.example"),
        ] {
            assert!(
                validate(
                    "fallback",
                    &list,
                    &StrategyOptions {
                        url: url.map(str::to_owned),
                        ..Default::default()
                    }
                )
                .is_ok(),
                "{url:?}"
            );
        }
        for url in [
            "ftp://health.example/204",
            "https://user:secret@health.example/204",
            "https://health.example/204#fragment",
            "not a url",
        ] {
            assert_eq!(
                validate(
                    "fallback",
                    &list,
                    &StrategyOptions {
                        url: Some(url.into()),
                        ..Default::default()
                    }
                )
                .unwrap_err(),
                INVALID,
                "{url}"
            );
        }
    }

    /// A strategy may use all four group kinds; subscriptions stay limited to select/url-test.
    #[test]
    fn all_sources_support_the_same_native_group_kinds() {
        for kind in KINDS {
            assert!(group_supported(KIND, kind), "{kind}");
        }
        assert!(!group_supported(KIND, "relay"));
        for kind in KINDS {
            assert!(group_supported("subscription", kind), "{kind}");
            assert!(group_supported("manual", kind), "{kind}");
        }
        for kind in ["relay"] {
            assert!(!group_supported("subscription", kind), "{kind}");
            assert!(!group_supported("manual", kind), "{kind}");
        }
    }
}
