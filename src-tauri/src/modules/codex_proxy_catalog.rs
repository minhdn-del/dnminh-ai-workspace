//! User-owned proxy sources. Secrets stay in an encrypted local catalog; IPC only gets summaries.
//! Account bindings are snapshots: refresh cannot reroute them; removing a source unbinds them.
use super::{
    account, atomic_write, codex_proxy_catalog_binding as binding,
    codex_proxy_manual_import as manual,
    codex_proxy_subscription_parser::{self as parser, ParsedCatalog},
    secure_account_storage,
};
/// Pure logic of custom multi-node strategies, separate from storage so it can be tested alone.
#[path = "codex_proxy_strategy.rs"]
pub mod strategy;
use fs2::FileExt;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{
    collections::{BTreeMap, HashMap, HashSet},
    error::Error as _,
    fs::{self, OpenOptions},
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, AtomicU8, Ordering},
        Arc, LazyLock, Mutex,
    },
    time::{Duration, Instant},
};
pub use strategy::{StrategyMember, StrategyOptions};

const MAX_BODY: usize = 2 * 1024 * 1024;
const MAX_STORE: u64 = 32 * 1024 * 1024;
const MAX_SOURCES: usize = 32;
const REFRESH_INTERVAL_MS: i64 = 6 * 60 * 60 * 1000;
const PARSER_VERSION: u8 = 4;
const DEFAULT_LATENCY_URL: &str = "http://www.gstatic.com/generate_204";
static DOWNLOADS: tokio::sync::Semaphore = tokio::sync::Semaphore::const_new(4);
static IO: tokio::sync::Semaphore = tokio::sync::Semaphore::const_new(4);
static JOBS: LazyLock<Mutex<HashMap<String, Job>>> = LazyLock::new(|| Mutex::new(HashMap::new()));
static SOURCES_BUSY: LazyLock<Mutex<HashSet<String>>> =
    LazyLock::new(|| Mutex::new(HashSet::new()));
static AUTO_STARTED: AtomicBool = AtomicBool::new(false);

#[derive(Clone, Serialize, Deserialize)]
struct Source {
    id: String,
    name: String,
    kind: String,
    url: Option<String>,
    catalog: ParsedCatalog,
    updated_at: i64,
    last_attempt_at: Option<i64>,
    #[serde(default)]
    auto_update: bool,
    error: Option<String>,
    revision: String,
    #[serde(default)]
    network: super::codex_proxy_network::NetworkOptions,
    /// The default source only prefills account drafts; old files without it have no default.
    #[serde(default)]
    default: Option<SourceDefault>,
    /// Set after the default was removed because its node disappeared, until the user sets or clears it.
    #[serde(default)]
    default_invalidated: bool,
    /// Strategies only: where each copied member came from; None in old files.
    #[serde(default)]
    strategy_members: Option<Vec<StrategyMemberRecord>>,
    /// Usage and expiry from the subscription header: numbers and times only, not the header itself.
    /// Manual sources and old files have none.
    #[serde(default)]
    usage: Option<SourceUsage>,
    /// Only a successful import/refresh advances this marker. Older subscriptions
    /// are retried in the background without blocking catalog reads.
    #[serde(default)]
    parser_version: u8,
}
/// Subscription usage (`subscription-userinfo` header) in bytes and milliseconds.
#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SourceUsage {
    /// Bytes sent and received, 0 when the subscription does not tell.
    #[serde(default)]
    pub upload: u64,
    #[serde(default)]
    pub download: u64,
    /// Total traffic of the plan; 0 means unknown and must not be shown as 0%.
    #[serde(default)]
    pub total: u64,
    /// Expiry in milliseconds; missing means unlimited or not told.
    #[serde(default)]
    pub expire_at: Option<i64>,
    /// When the usage was last read, in milliseconds, so the UI can tell how fresh it is.
    #[serde(default)]
    pub at: i64,
}
/// Real source of a strategy member, used to find the original node when editing. Never guess it from the name.
/// Holds stable ids and display names only, no address or credentials.
#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StrategyMemberRecord {
    source_id: String,
    item_id: String,
    /// Name of the copy. The core tells members apart by name, so only the one that entered the catalog is kept.
    name: String,
    /// Source name at the time of saving; saving the strategy again updates it.
    source_name: String,
}
/// Saved default of a source: stable resource id and chosen member, never an address or credentials.
#[derive(Clone, Serialize, Deserialize)]
struct SourceDefault {
    item_id: String,
    #[serde(default)]
    group_id: Option<String>,
    #[serde(default)]
    selections: BTreeMap<String, String>,
}
#[derive(Serialize, Deserialize)]
struct Store {
    version: u8,
    sources: Vec<Source>,
}
impl Default for Store {
    fn default() -> Self {
        Self {
            version: 1,
            sources: vec![],
        }
    }
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CatalogView {
    pub sources: Vec<SourceView>,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SourceView {
    native_profile: bool,
    network: super::codex_proxy_network::NetworkOptions,
    ipv6_default: bool,
    id: String,
    name: String,
    kind: String,
    updated_at: i64,
    revision: String,
    last_attempt_at: Option<i64>,
    auto_update: bool,
    error: Option<String>,
    needs_refresh: bool,
    default: Option<SourceDefaultView>,
    default_invalidated: bool,
    /// Strategies only: health check settings restored by the edit dialog.
    strategy_options: Option<Value>,
    /// Strategies only: the original node of each member, restored by the edit dialog.
    strategy_members: Option<Vec<StrategyMemberRecord>>,
    /// Usage and expiry from the subscription header, left out when unknown.
    usage: Option<SourceUsage>,
    nodes: Vec<NodeView>,
    groups: Vec<GroupView>,
}
/// Public view of the default: resource id and member name only, no credentials.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SourceDefaultView {
    item_id: String,
    group_id: Option<String>,
    selections: BTreeMap<String, String>,
}
#[derive(Serialize)]
pub struct NodeView {
    #[serde(rename = "dialerProxy")]
    dialer_proxy: Option<String>,
    server: Option<String>,
    port: Option<u16>,
    insecure: bool,
    udp: Option<bool>,
    id: String,
    name: String,
    protocol: String,
    supported: bool,
    error: Option<String>,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GroupView {
    native_selection: Option<String>,
    id: String,
    name: String,
    kind: String,
    members: Vec<String>,
    supported: bool,
    error: Option<String>,
    issues: Vec<parser::GroupIssue>,
    insecure_node_ids: Vec<String>,
    test_url: Option<String>,
}
fn node_udp(node: &parser::ParsedNode) -> Option<bool> {
    let outbound = node.outbound.as_ref()?;
    let native = if outbound["type"] == "mihomo" {
        &outbound["proxy"]
    } else {
        outbound
    };
    match native["type"].as_str()? {
        "hysteria" | "hysteria2" | "tuic" => Some(true),
        "http" | "ssh" => Some(false),
        "ss" | "ssr" | "shadowsocks" | "socks" | "socks5" | "vmess" | "vless" | "trojan"
        | "wireguard" | "snell" | "anytls" | "mieru" => {
            Some(native.get("udp").and_then(Value::as_bool).unwrap_or(false))
        }
        _ => None,
    }
}

fn latency_url(group: Option<&parser::ParsedGroup>) -> Result<String, String> {
    let raw = group
        .and_then(|group| group.url.as_deref())
        .unwrap_or(DEFAULT_LATENCY_URL);
    let url = url::Url::parse(raw).map_err(|_| "CATALOG_INVALID")?;
    if raw.len() > 2048
        || raw.chars().any(char::is_control)
        || !matches!(url.scheme(), "http" | "https")
        || url.host_str().is_none()
        || !url.username().is_empty()
        || url.password().is_some()
        || url.fragment().is_some()
    {
        return Err("CATALOG_INVALID".into());
    }
    Ok(url.into())
}

fn public_latency_url(group: &parser::ParsedGroup) -> Option<String> {
    let raw = latency_url(Some(group)).ok()?;
    let url = url::Url::parse(&raw).ok()?;
    // A custom health-check URL can contain a secret query even without URL
    // userinfo; it may be used locally but must not enter display metadata.
    if url.query().is_some() {
        return None;
    }
    Some(raw)
}

fn latency_target_url(
    catalog: &ParsedCatalog,
    node_id: &str,
    group_id: Option<&str>,
) -> Result<String, String> {
    let node = catalog
        .nodes
        .iter()
        .find(|node| node.id == node_id && node.error.is_none() && node.outbound.is_some())
        .ok_or("CATALOG_INVALID")?;
    let group = group_id
        .filter(|id| !id.is_empty())
        .map(|id| {
            catalog
                .groups
                .iter()
                .find(|group| group.id == id)
                .ok_or("CATALOG_NOT_FOUND")
        })
        .transpose()?;
    if let Some(group) = group {
        // A probe runs this one authorized node, not the whole group policy.
        // Unrelated missing/cyclic branches must not hide a reachable healthy
        // candidate. Group permission transactions keep their strict traversal.
        let groups: HashMap<_, _> = catalog
            .groups
            .iter()
            .map(|group| (group.name.as_str(), group))
            .collect();
        let mut visited = HashSet::new();
        let mut pending = vec![group];
        let mut reachable = false;
        while let Some(group) = pending.pop() {
            if !visited.insert(group.name.as_str()) {
                continue;
            }
            if group.members.contains(&node.name) {
                reachable = true;
                break;
            }
            pending.extend(
                group
                    .members
                    .iter()
                    .filter_map(|name| groups.get(name.as_str()).copied()),
            );
        }
        if !reachable {
            return Err("CATALOG_INVALID".into());
        }
    }
    latency_url(group)
}

fn view(store: &Store) -> CatalogView {
    CatalogView {
        sources: store
            .sources
            .iter()
            .map(|s| {
                let issues = parser::group_issues(&s.catalog);
                SourceView {
                    native_profile: s.catalog.native.is_some(),
                    network: s.network.clone(),
                    ipv6_default: s.catalog.native.as_ref().is_none_or(|profile| {
                        super::codex_proxy_network::ipv6_default(&profile.config)
                    }),
                    id: s.id.clone(),
                    name: s.name.clone(),
                    kind: s.kind.clone(),
                    updated_at: s.updated_at,
                    revision: s.revision.clone(),
                    last_attempt_at: s.last_attempt_at,
                    auto_update: has_subscription_url(s),
                    error: s.error.clone(),
                    needs_refresh: s.parser_version < PARSER_VERSION
                        && s.kind == "subscription"
                        && s.catalog
                            .nodes
                            .iter()
                            .any(|node| node.outbound.is_none() && node.error.is_some()),
                    default: s.default.as_ref().map(|d| SourceDefaultView {
                        item_id: d.item_id.clone(),
                        group_id: d.group_id.clone(),
                        selections: d.selections.clone(),
                    }),
                    default_invalidated: s.default_invalidated,
                    strategy_options: (s.kind == strategy::KIND)
                        .then(|| strategy::options_view(&s.catalog))
                        .flatten(),
                    usage: (s.kind == "subscription")
                        .then(|| s.usage.clone())
                        .flatten(),
                    strategy_members: (s.kind == strategy::KIND)
                        .then(|| s.strategy_members.clone())
                        .flatten(),
                    nodes: s
                        .catalog
                        .nodes
                        .iter()
                        .map(|n| NodeView {
                            dialer_proxy: parser::dialer(n).map(str::to_owned),
                            server: n.outbound.as_ref().and_then(|v| {
                                let endpoint = if v["type"] == "mihomo" {
                                    &v["proxy"]
                                } else {
                                    v
                                };
                                endpoint["server"].as_str().map(str::to_owned)
                            }),
                            port: n.outbound.as_ref().and_then(|v| {
                                let endpoint = if v["type"] == "mihomo" {
                                    &v["proxy"]
                                } else {
                                    v
                                };
                                endpoint
                                    .get("port")
                                    .or_else(|| endpoint.get("server_port"))
                                    .and_then(serde_json::Value::as_u64)
                                    .and_then(|port| u16::try_from(port).ok())
                            }),
                            insecure: n.outbound.as_ref().is_some_and(|v| binding::is_insecure(v)),
                            udp: node_udp(n),
                            id: n.id.clone(),
                            name: n.name.clone(),
                            protocol: n.protocol.clone(),
                            supported: n.error.is_none() && n.outbound.is_some(),
                            error: n.error.clone(),
                        })
                        .collect(),
                    groups: s
                        .catalog
                        .groups
                        .iter()
                        .zip(issues)
                        .map(|(g, issues)| GroupView {
                            native_selection: s
                                .catalog
                                .native
                                .as_ref()
                                .and_then(|_| g.native.as_ref())
                                .and_then(|v| v["default-selected"].as_str())
                                .map(str::to_owned),
                            id: g.id.clone(),
                            name: g.name.clone(),
                            kind: g.kind.clone(),
                            members: g.members.clone(),
                            supported: g.error.is_none()
                                && (s.catalog.native.is_some()
                                    || strategy::group_supported(&s.kind, &g.kind)),
                            error: g.error.clone(),
                            issues,
                            insecure_node_ids: parser::reachable_nodes(&s.catalog, &g.id)
                                .unwrap_or_default()
                                .into_iter()
                                .filter(|node| node.error.as_deref() == Some("PROXY_TLS_INSECURE"))
                                .map(|node| node.id.clone())
                                .collect(),
                            test_url: public_latency_url(g),
                        })
                        .collect(),
                }
            })
            .collect(),
    }
}
/// One account in the preview of a deletion: id, name and email, no credentials or address.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SourceDependencyAccount {
    id: String,
    name: String,
    email: String,
}
/// Read-only preview of a deletion: accounts bound to the source, a unified proxy that uses it, and strategies
/// that copied its members.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SourceDependenciesView {
    client_targets: Vec<super::codex_client_proxy::Dependency>,
    client_target_count: usize,
    source_id: String,
    revision: String,
    accounts: Vec<SourceDependencyAccount>,
    account_count: usize,
    strategies: Vec<String>,
    strategy_count: usize,
    unified_proxy: bool,
}
/// Names of strategies with members of this source, without any address or credentials.
fn strategy_dependency_names(sources: &[Source], source_id: &str) -> Vec<String> {
    sources
        .iter()
        .filter(|source| source.kind == strategy::KIND)
        .filter(|source| {
            source
                .strategy_members
                .as_deref()
                .is_some_and(|members| members.iter().any(|member| member.source_id == source_id))
        })
        .map(|source| source.name.clone())
        .collect()
}
/// Only accounts bound to this source. The label is the account name, else the email or id.
fn dependency_accounts(
    accounts: Vec<crate::models::codex::CodexAccount>,
    source_id: &str,
) -> Vec<SourceDependencyAccount> {
    accounts
        .into_iter()
        .filter(|account| {
            account
                .egress_proxy_url
                .as_deref()
                .is_some_and(|raw| binding::belongs_to_source(raw, source_id))
        })
        .map(|account| {
            let name = account
                .account_name
                .as_deref()
                .map(str::trim)
                .filter(|name| !name.is_empty())
                .map(str::to_owned)
                .or_else(|| {
                    let email = account.email.trim();
                    (!email.is_empty()).then(|| email.to_owned())
                })
                .unwrap_or_else(|| account.id.clone());
            SourceDependencyAccount {
                id: account.id,
                name,
                email: account.email,
            }
        })
        .collect()
}
fn path() -> Result<PathBuf, String> {
    Ok(account::resolve_data_dir()
        .map_err(|_| "CATALOG_STORAGE")?
        .join("codex-proxy-sources.json"))
}
fn read(path: &Path) -> Result<Store, String> {
    let metadata = match fs::symlink_metadata(path) {
        Ok(m) => m,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Store::default()),
        Err(_) => return Err("CATALOG_STORAGE".into()),
    };
    if !metadata.is_file() || metadata.len() > MAX_STORE {
        return Err("CATALOG_STORAGE".into());
    }
    // Read-only decrypt: never restore backups, rotate data or generate a key on a read path.
    let mut store: Store = secure_account_storage::read_account_file_readonly(
        path,
        &path
            .parent()
            .ok_or("CATALOG_STORAGE")?
            .join("secure-account-storage.key"),
    )
    .map_err(|_| "CATALOG_STORAGE")?;
    if store.version != 1 || store.sources.len() > MAX_SOURCES {
        return Err("CATALOG_STORAGE".into());
    }
    for source in &mut store.sources {
        // Old opt-out values are compatibility data, no longer runtime controls.
        source.auto_update = has_subscription_url(source);
        parser::revalidate_retained_nodes(&mut source.catalog);
        revalidate_groups(&mut source.catalog).map_err(|_| "CATALOG_STORAGE")?;
    }
    Ok(store)
}
fn mutate<T>(
    path: &Path,
    change: impl FnOnce(&mut Store) -> Result<T, String>,
) -> Result<T, String> {
    let parent = path.parent().ok_or("CATALOG_STORAGE")?;
    fs::create_dir_all(parent).map_err(|_| "CATALOG_STORAGE")?;
    let lock_path = parent.join("codex-proxy-sources.lock");
    if lock_path.is_symlink() {
        return Err("CATALOG_STORAGE".into());
    }
    let lock = OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(lock_path)
        .map_err(|_| "CATALOG_STORAGE")?;
    lock.try_lock_exclusive().map_err(|_| "CATALOG_BUSY")?;
    let mut store = read(path)?;
    let result = change(&mut store)?;
    let plain = serde_json::to_vec(&store).map_err(|_| "CATALOG_STORAGE")?;
    if plain.len() as u64 > MAX_STORE / 2 {
        return Err("CATALOG_LIMIT".into());
    }
    let encrypted = secure_account_storage::serialize_account_file("codex-proxy-sources", &store)
        .map_err(|_| "CATALOG_STORAGE")?;
    atomic_write::write_secret_string_atomic(path, &encrypted).map_err(|_| "CATALOG_STORAGE")?;
    Ok(result)
}
async fn blocking<T: Send + 'static>(
    work: impl FnOnce() -> Result<T, String> + Send + 'static,
) -> Result<T, String> {
    blocking_with_timeout(Duration::from_secs(10), work).await
}
async fn blocking_with_timeout<T: Send + 'static>(
    timeout: Duration,
    work: impl FnOnce() -> Result<T, String> + Send + 'static,
) -> Result<T, String> {
    let permit = IO.try_acquire().map_err(|_| "CATALOG_BUSY")?;
    tokio::time::timeout(
        timeout,
        tokio::task::spawn_blocking(move || {
            let _permit = permit;
            work()
        }),
    )
    .await
    .map_err(|_| "CATALOG_TIMEOUT")?
    .map_err(|_| "CATALOG_STORAGE")?
}
pub async fn list() -> Result<CatalogView, String> {
    blocking(|| Ok(view(&read(&path()?)?))).await
}
/// Reorder only source cards. A full ID permutation prevents a stale UI from
/// dropping newly imported sources or resurrecting concurrently removed ones.
pub async fn reorder(source_ids: Vec<String>) -> Result<CatalogView, String> {
    if source_ids.len() > MAX_SOURCES
        || source_ids
            .iter()
            .any(|id| id.trim().is_empty() || id.len() > 256 || id.chars().any(char::is_control))
    {
        return Err("CATALOG_INVALID".into());
    }
    let source_count = source_ids.len();
    let positions: HashMap<_, _> = source_ids
        .into_iter()
        .enumerate()
        .map(|(index, id)| (id, index))
        .collect();
    // Detect duplicates before touching the catalog or acquiring its write lock.
    if positions.len() != source_count {
        return Err("CATALOG_INVALID".into());
    }
    let operation = Operation::begin(uuid::Uuid::new_v4().to_string())?;
    let state = operation.state.clone();
    blocking(move || {
        mutate(&path()?, |store| {
            if store.sources.len() != positions.len()
                || store
                    .sources
                    .iter()
                    .any(|source| !positions.contains_key(&source.id))
            {
                return Err("CATALOG_CHANGED".into());
            }
            commit(&state)?;
            // Read and reorder under the same lock, retaining the latest source
            // metadata and all binding revisions rather than a frontend snapshot.
            store.sources.sort_by_key(|source| positions[&source.id]);
            Ok(view(store))
        })
    })
    .await
}
async fn source(id: &str) -> Result<Source, String> {
    let id = id.to_owned();
    blocking(move || {
        read(&path()?)?
            .sources
            .into_iter()
            .find(|s| s.id == id)
            .ok_or_else(|| "CATALOG_NOT_FOUND".into())
    })
    .await
}
/// Identity-only validation for snapshot consumers: refreshing parameters does not rebind an account.
pub(crate) async fn reference_exists(source_id: &str, item_id: &str) -> Result<bool, String> {
    let source = match source(source_id).await {
        Ok(source) => source,
        Err(error) if error == "CATALOG_NOT_FOUND" => return Ok(false),
        Err(error) => return Err(error),
    };
    Ok(source.catalog.nodes.iter().any(|node| node.id == item_id)
        || source.catalog.groups.iter().any(|group| group.id == item_id))
}
fn valid_name(name: &str) -> Result<String, String> {
    let name = name.trim();
    if name.is_empty()
        || name.chars().count() > 80
        || name.len() > 256
        || name.chars().any(char::is_control)
        || name.contains("://")
    {
        return Err("CATALOG_NAME".into());
    }
    Ok(name.to_owned())
}

fn safe_generated_name(raw: &str) -> Option<String> {
    let raw = raw.trim();
    if raw.contains('@')
        || raw.contains('/')
        || raw.contains('\\')
        || raw.contains('?')
        || raw.contains("token=")
        || raw.contains("password=")
    {
        return None;
    }
    let name: String = raw.chars().take(80).collect();
    if name.len() > 256 {
        return None;
    }
    valid_name(&name).ok()
}
/// Parses the `subscription-userinfo` header, such as:
/// `upload=0; download=1024; total=104857600; expire=1759999999`.
/// Only known keys with decimal numbers count. A bad field is skipped; if none is valid the result is None.
fn subscription_usage(headers: &reqwest::header::HeaderMap) -> Option<SourceUsage> {
    /// 1 PiB: anything larger is treated as a parse error.
    const MAX_BYTES: u64 = 1 << 50;
    let raw = headers.get("subscription-userinfo")?.to_str().ok()?;
    if raw.len() > 1024 {
        return None;
    }
    let (mut upload, mut download, mut total, mut expire) = (None, None, None, None);
    for field in raw.split(';') {
        let Some((key, value)) = field.trim().split_once('=') else {
            continue;
        };
        let value = value.trim();
        match key.trim().to_ascii_lowercase().as_str() {
            "upload" => upload = value.parse::<u64>().ok().filter(|v| *v <= MAX_BYTES),
            "download" => download = value.parse::<u64>().ok().filter(|v| *v <= MAX_BYTES),
            "total" => total = value.parse::<u64>().ok().filter(|v| *v <= MAX_BYTES),
            // `expire=0` and negative numbers mean "no expiry".
            "expire" => expire = value.parse::<i64>().ok().filter(|v| *v > 0),
            _ => {}
        }
    }
    if upload.is_none() && download.is_none() && total.is_none() && expire.is_none() {
        return None;
    }
    Some(SourceUsage {
        upload: upload.unwrap_or(0),
        download: download.unwrap_or(0),
        total: total.unwrap_or(0),
        expire_at: expire.map(|seconds| seconds.saturating_mul(1000)),
        at: chrono::Utc::now().timestamp_millis(),
    })
}
fn subscription_title(headers: &reqwest::header::HeaderMap) -> Option<String> {
    use base64::Engine as _;
    if let Some(title) = headers
        .get("profile-title")
        .and_then(|v| v.to_str().ok())
        .filter(|s| s.len() <= 2048)
    {
        let decoded = if let Some(encoded) = title.strip_prefix("base64:") {
            base64::engine::general_purpose::STANDARD
                .decode(encoded)
                .ok()
                .and_then(|b| String::from_utf8(b).ok())
        } else {
            Some(title.to_owned())
        };
        if let Some(name) = decoded.and_then(|s| safe_generated_name(&s)) {
            return Some(name);
        }
    }
    let disposition = headers
        .get(reqwest::header::CONTENT_DISPOSITION)?
        .to_str()
        .ok()?;
    if disposition.len() > 2048 {
        return None;
    }
    for key in ["filename*", "filename"] {
        for field in disposition.split(';') {
            let Some((k, v)) = field.trim().split_once('=') else {
                continue;
            };
            if !k.eq_ignore_ascii_case(key) {
                continue;
            }
            let value = v.trim().trim_matches('"');
            let value = if key == "filename*" {
                value
                    .strip_prefix("UTF-8''")
                    .or_else(|| value.strip_prefix("utf-8''"))?
            } else {
                value
            };
            let value = urlencoding::decode(value).ok()?;
            let name = value
                .strip_suffix(".yaml")
                .or_else(|| value.strip_suffix(".yml"))
                .unwrap_or(&value);
            if let Some(name) = safe_generated_name(name) {
                return Some(name);
            }
        }
    }
    None
}
fn fingerprints(store: &Store) -> HashSet<String> {
    store
        .sources
        .iter()
        .flat_map(|s| s.catalog.nodes.iter())
        .filter_map(manual::fingerprint)
        .collect()
}
pub async fn preview(
    input: String,
    options: manual::ImportOptions,
) -> Result<manual::ImportPreview, String> {
    blocking(move || {
        if parser::native::document(&input)?.is_some() {
            return Ok(manual::ImportPreview {
                native_profile: true,
                pending_providers: 0,
                structured: true,
                rows: vec![],
                valid: 0,
                invalid: 0,
                duplicates: 0,
            });
        }
        Ok(manual::prepare(&input, &options, &fingerprints(&read(&path()?)?))?.preview)
    })
    .await
}
pub async fn rename(source_id: String, name: String) -> Result<CatalogView, String> {
    let name = valid_name(&name)?;
    let operation = Operation::begin(uuid::Uuid::new_v4().to_string())?;
    let state = operation.state.clone();
    blocking(move || {
        mutate(&path()?, |store| {
            let source = store
                .sources
                .iter_mut()
                .find(|s| s.id == source_id)
                .ok_or("CATALOG_NOT_FOUND")?;
            // The group name of a strategy follows the source name. Its id comes from the source id, so a rename breaks no binding.
            if source.kind == strategy::KIND {
                strategy::rename_group(&mut source.catalog, &name)?;
            }
            commit(&state)?;
            source.name = name;
            source.revision = uuid::Uuid::new_v4().to_string();
            Ok(view(store))
        })
    })
    .await
}

pub async fn latency(
    request_id: String,
    source_id: String,
    node_id: String,
    revision: String,
    group_id: Option<String>,
) -> Result<super::codex_proxy_probe::LatencyResult, String> {
    latency_with_preflight(
        request_id,
        Duration::from_secs(10),
        super::codex_proxy_engine_preflight::require(),
        async {
            let s = source(&source_id).await?;
            if s.revision != revision {
                return Err("CATALOG_CHANGED".into());
            }
            let (input, test_url) = blocking(move || {
                let test_url = latency_target_url(&s.catalog, &node_id, group_id.as_deref())?;
                let input = binding::with_network(
                    &binding::encode(&s.id, &s.name, &node_id, &s.catalog, &BTreeMap::new())?,
                    s.network,
                )?;
                Ok((input, test_url))
            })
            .await?;
            super::codex_proxy_probe::latency_resource(input, test_url).await
        },
    )
    .await
}

/// Preparation belongs to the same cancellable deadline as the node request.
/// The shared engine check may finish for other callers after cancellation, but
/// this operation can no longer start its catalog read or temporary engine.
async fn latency_with_preflight<T>(
    request_id: String,
    timeout: Duration,
    preflight: impl std::future::Future<Output = Result<(), String>>,
    work: impl std::future::Future<Output = Result<T, String>>,
) -> Result<T, String> {
    let op = Operation::begin(request_id)?;
    cancellable(&op, async {
        let deadline = tokio::time::Instant::now() + timeout;
        tokio::time::timeout_at(deadline, async {
            preflight.await?;
            // Cancellation and a completed preflight can become ready together.
            // Recheck before work so select ordering cannot start a stale probe.
            if op.state.load(Ordering::Acquire) == 1 {
                return Err("CATALOG_CANCELLED".into());
            }
            if tokio::time::Instant::now() >= deadline {
                return Err("PROXY_PROBE_TIMEOUT".into());
            }
            work.await
        })
        .await
        .map_err(|_| "PROXY_PROBE_TIMEOUT".to_string())?
    })
    .await
}
#[derive(Clone)]
struct Job {
    state: Arc<AtomicU8>,
    created: Instant,
    active: bool,
}
struct Operation {
    id: String,
    state: Arc<AtomicU8>,
}
impl Operation {
    fn begin(id: String) -> Result<Self, String> {
        if uuid::Uuid::parse_str(&id).is_err() {
            return Err("CATALOG_INVALID".into());
        }
        let mut jobs = JOBS.lock().map_err(|_| "CATALOG_BUSY")?;
        jobs.retain(|_, j| j.active || j.created.elapsed() < Duration::from_secs(60));
        if let Some(j) = jobs.get(&id) {
            if j.active {
                return Err("CATALOG_BUSY".into());
            }
            jobs.remove(&id);
            return Err("CATALOG_CANCELLED".into());
        }
        if jobs.len() >= 64 {
            return Err("CATALOG_BUSY".into());
        }
        let state = Arc::new(AtomicU8::new(0));
        jobs.insert(
            id.clone(),
            Job {
                state: state.clone(),
                created: Instant::now(),
                active: true,
            },
        );
        Ok(Self { id, state })
    }
    async fn cancelled(&self) {
        while self.state.load(Ordering::Acquire) != 1 {
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    }
}
impl Drop for Operation {
    fn drop(&mut self) {
        // A timed-out spawn_blocking worker may still be waiting on disk. Revoke
        // its right to publish before removing the cancellation registration.
        let _ = self
            .state
            .compare_exchange(0, 1, Ordering::AcqRel, Ordering::Acquire);
        if let Ok(mut jobs) = JOBS.lock() {
            jobs.remove(&self.id);
        }
    }
}
pub fn cancel(id: String) -> Result<(), String> {
    if uuid::Uuid::parse_str(&id).is_err() {
        return Err("CATALOG_INVALID".into());
    }
    let mut jobs = JOBS.lock().map_err(|_| "CATALOG_BUSY")?;
    jobs.retain(|_, j| j.active || j.created.elapsed() < Duration::from_secs(60));
    if let Some(j) = jobs.get(&id) {
        if j.state
            .compare_exchange(0, 1, Ordering::AcqRel, Ordering::Acquire)
            == Err(2)
        {
            return Err("CATALOG_FINISHING".into());
        }
    } else if jobs.len() < 64 {
        jobs.insert(
            id,
            Job {
                state: Arc::new(AtomicU8::new(1)),
                created: Instant::now(),
                active: false,
            },
        );
    }
    Ok(())
}
pub(crate) struct SourceGuard(String);
impl SourceGuard {
    pub(crate) fn new(id: String) -> Result<Self, String> {
        if !SOURCES_BUSY
            .lock()
            .map_err(|_| "CATALOG_BUSY")?
            .insert(id.clone())
        {
            return Err("CATALOG_BUSY".into());
        }
        Ok(Self(id))
    }
}
impl Drop for SourceGuard {
    fn drop(&mut self) {
        if let Ok(mut busy) = SOURCES_BUSY.lock() {
            busy.remove(&self.0);
        }
    }
}
fn commit(state: &AtomicU8) -> Result<(), String> {
    state
        .compare_exchange(0, 2, Ordering::AcqRel, Ordering::Acquire)
        .map(|_| ())
        .map_err(|_| "CATALOG_CANCELLED".into())
}
fn subscription_url(input: &str) -> Result<url::Url, String> {
    if input.len() > 8192 || input.chars().any(char::is_control) {
        return Err("CATALOG_URL".into());
    }
    let u = url::Url::parse(input.trim()).map_err(|_| "CATALOG_URL")?;
    if !matches!(u.scheme(), "http" | "https") || u.host_str().is_none() {
        return Err("CATALOG_URL".into());
    }
    Ok(u)
}
struct Download {
    body: String,
    title: Option<String>,
    usage: Option<SourceUsage>,
}
async fn fetch(input: &str) -> Result<Download, String> {
    let _permit = DOWNLOADS.try_acquire().map_err(|_| "CATALOG_BUSY")?;
    let url = subscription_url(input)?;
    let origin = url.origin();
    let client = subscription_client_builder()
        .build()
        .map_err(|error| download_request_error(&error))?;
    fetch_with_client(client, url, origin).await
}

fn subscription_client_builder() -> reqwest::ClientBuilder {
    // Providers negotiate their output using this compatibility token. Plain
    // "Clash" can silently strip VLESS/Hysteria2 and their groups from responses.
    // Keep our application identity; this does not claim we run a Mihomo engine.
    reqwest::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .https_only(false)
        .user_agent("clash.meta/CockpitTools")
        .connect_timeout(Duration::from_secs(8))
        .timeout(Duration::from_secs(30))
}

async fn fetch_with_client(
    client: reqwest::Client,
    mut url: url::Url,
    _origin: url::Origin,
) -> Result<Download, String> {
    // No account auth headers, cookies or remote converter. Declared providers
    // load separately inside the same cancellable import transaction.
    for hop in 0..=10 {
        let response = client
            .get(url.clone())
            .send()
            .await
            .map_err(|error| download_request_error(&error))?;
        if response.status().is_redirection() {
            if hop == 10 {
                return Err(download_failure("CATALOG_REDIRECT", None));
            }
            let location = response
                .headers()
                .get(reqwest::header::LOCATION)
                .and_then(|h| h.to_str().ok())
                .ok_or_else(|| download_failure("CATALOG_REDIRECT", None))?;
            let next = url
                .join(location)
                .map_err(|_| download_failure("CATALOG_REDIRECT", None))?;
            subscription_url(next.as_str())
                .map_err(|_| download_failure("CATALOG_REDIRECT", None))?;
            url = next;
            continue;
        }
        let title = subscription_title(response.headers()).filter(|name| {
            !url.path_segments()
                .is_some_and(|parts| parts.filter(|p| p.len() >= 8).any(|p| name.contains(p)))
                && !url
                    .query_pairs()
                    .any(|(_, v)| v.len() >= 6 && name.contains(v.as_ref()))
        });
        let usage = subscription_usage(response.headers());
        return Ok(Download {
            body: read_response(response).await?,
            title,
            usage,
        });
    }
    Err("CATALOG_DOWNLOAD".into())
}
async fn read_response(mut response: reqwest::Response) -> Result<String, String> {
    if !response.status().is_success() {
        let status = response.status().as_u16();
        let code = if matches!(status, 401 | 403) {
            "CATALOG_DOWNLOAD_DENIED"
        } else {
            "CATALOG_DOWNLOAD"
        };
        return Err(download_failure(code, Some(status)));
    }
    if response
        .content_length()
        .is_some_and(|l| l > MAX_BODY as u64)
    {
        return Err("CATALOG_LIMIT".into());
    }
    let mut body = Vec::new();
    while let Some(chunk) = response
        .chunk()
        .await
        .map_err(|error| download_request_error(&error))?
    {
        if body.len() + chunk.len() > MAX_BODY {
            return Err("CATALOG_LIMIT".into());
        }
        body.extend_from_slice(&chunk);
    }
    String::from_utf8(body).map_err(|_| "CATALOG_FORMAT".into())
}

fn download_failure(code: &'static str, status: Option<u16>) -> String {
    // Neither the URL (which is a credential), response body nor raw error chain
    // may reach logs or IPC. Only fixed categories and HTTP status are observable.
    super::logger::log_warn(&format!(
        "[ProxyCatalog] subscription_download_failed: code={code}, http_status={status:?}"
    ));
    code.into()
}

fn download_request_error(error: &reqwest::Error) -> String {
    let code = if error.is_timeout() {
        "CATALOG_TIMEOUT"
    } else {
        // Skip reqwest's outer Display because it embeds the private URL. Inspect
        // only bounded source causes; their text is never displayed or logged.
        download_cause_code(error.source())
    };
    download_failure(code, None)
}

fn download_cause_code(mut cause: Option<&(dyn std::error::Error + 'static)>) -> &'static str {
    for _ in 0..8 {
        let Some(error) = cause else { break };
        if error.is::<native_tls::Error>() || error.is::<rustls::Error>() {
            return "CATALOG_DOWNLOAD_TLS";
        }
        let text = error.to_string().to_ascii_lowercase();
        if text.contains("tls") || text.contains("ssl") || text.contains("certificate") {
            return "CATALOG_DOWNLOAD_TLS";
        }
        if text.contains("dns error")
            || text.contains("failed to lookup address")
            || text.contains("name or service not known")
            || text.contains("nodename nor servname provided")
        {
            return "CATALOG_DOWNLOAD_DNS";
        }
        cause = error.source();
    }
    "CATALOG_DOWNLOAD"
}

async fn parsed(input: String) -> Result<ParsedCatalog, String> {
    parsed_with_options(input, String::new(), "PROFILE".into()).await
}
async fn parsed_with_options(
    input: String,
    directory: String,
    rules_name: String,
) -> Result<ParsedCatalog, String> {
    parsed_with_mode(input, directory, rules_name, false).await
}
async fn parsed_with_mode(
    input: String,
    directory: String,
    rules_name: String,
    refreshing: bool,
) -> Result<ParsedCatalog, String> {
    if input.len() > MAX_BODY {
        return Err("CATALOG_LIMIT".into());
    }
    let candidate = input.clone();
    if let Some(config) = blocking(move || parser::native::document(&candidate)).await? {
        return parser::native::inspect_mode(config, directory, rules_name, refreshing).await;
    }
    blocking(move || parser::parse(&input)).await
}
async fn cancellable<T>(
    op: &Operation,
    work: impl std::future::Future<Output = Result<T, String>>,
) -> Result<T, String> {
    let result = tokio::select! {
        _ = op.cancelled() => Err("CATALOG_CANCELLED".into()),
        result = tokio::time::timeout(Duration::from_secs(45), work) =>
            result.unwrap_or_else(|_| Err("CATALOG_TIMEOUT".into())),
    };
    if result.is_err() {
        // Includes nested disk timeouts, not only the outer network deadline.
        let _ = op
            .state
            .compare_exchange(0, 1, Ordering::AcqRel, Ordering::Acquire);
    }
    result
}

pub async fn import(
    request_id: String,
    name: String,
    input: String,
    kind: String,
    options: manual::ImportOptions,
) -> Result<CatalogView, String> {
    let explicit_name = if name.trim().is_empty() {
        None
    } else {
        Some(valid_name(&name)?)
    };
    if !matches!(kind.as_str(), "subscription" | "manual") {
        return Err("CATALOG_INVALID".into());
    }
    let op = Operation::begin(request_id)?;
    cancellable(&op, async {
        let url = if kind == "subscription" {
            Some(subscription_url(&input)?.to_string())
        } else {
            None
        };
        let _source_guard = url
            .as_ref()
            .map(|url| {
                use sha2::{Digest, Sha256};
                SourceGuard::new(format!("import:{:x}", Sha256::digest(url.as_bytes())))
            })
            .transpose()?;
        let (mut catalog, suggested_name, usage) = if let Some(url) = url.as_ref() {
            let download = fetch(url).await?;
            let fallback = subscription_url(url)?
                .host_str()
                .unwrap_or("Subscription")
                .to_owned();
            let usage = download.usage;
            (
                parsed_with_options(
                    download.body,
                    options.resource_directory.clone(),
                    options.rules_name.clone(),
                )
                .await?,
                download.title.unwrap_or(fallback),
                usage,
            )
        } else {
            let candidate = input.clone();
            let native_config = blocking(move || parser::native::document(&candidate)).await?;
            let opts = options.clone();
            let prepared = if let Some(config) = native_config {
                let catalog = parser::native::inspect(
                    config,
                    options.resource_directory.clone(),
                    options.rules_name.clone(),
                )
                .await?;
                manual::Prepared {
                    preview: manual::ImportPreview {
                        native_profile: true,
                        pending_providers: 0,
                        structured: true,
                        rows: vec![],
                        valid: catalog.nodes.len(),
                        invalid: 0,
                        duplicates: 0,
                    },
                    catalog,
                }
            } else {
                blocking(move || {
                    let store = read(&path()?)?;
                    manual::prepare(&input, &opts, &fingerprints(&store))
                })
                .await?
            };
            if prepared.preview.invalid > 0 && !options.skip_invalid {
                return Err("IMPORT_INVALID".into());
            }
            let mut catalog = prepared.catalog;
            if options.skip_invalid {
                catalog.nodes.retain(|n| n.error.is_none());
                parser::validate(&mut catalog)?;
            }
            if catalog.nodes.is_empty() {
                return Err("IMPORT_EMPTY".into());
            }
            let fallback =
                valid_name(&options.fallback_name).unwrap_or_else(|_| "Proxy list".into());
            let title = if catalog.nodes.len() == 1 {
                catalog.nodes[0].name.clone()
            } else {
                fallback
            };
            (catalog, title, None)
        };
        let name = explicit_name.unwrap_or_else(|| {
            safe_generated_name(&suggested_name).unwrap_or_else(|| "Proxy".into())
        });
        let state = op.state.clone();
        blocking(move || {
            mutate(&path()?, |store| {
                if store.sources.len() >= MAX_SOURCES {
                    return Err("CATALOG_LIMIT".into());
                }
                if url.is_some() && store.sources.iter().any(|s| s.url == url) {
                    return Err("CATALOG_EXISTS".into());
                }
                if kind == "manual"
                    && options.skip_duplicates
                    && catalog.groups.is_empty()
                    && catalog.native.is_none()
                    && !catalog.nodes.iter().any(|n| parser::dialer(n).is_some())
                {
                    let existing = fingerprints(store);
                    catalog
                        .nodes
                        .retain(|n| manual::fingerprint(n).is_some_and(|f| !existing.contains(&f)));
                    if catalog.nodes.is_empty() {
                        return Err("IMPORT_EMPTY".into());
                    }
                }
                commit(&state)?;
                store.sources.push(Source {
                    id: uuid::Uuid::new_v4().to_string(),
                    name,
                    auto_update: kind == "subscription" && url.is_some(),
                    kind,
                    url,
                    catalog,
                    network: Default::default(),
                    updated_at: chrono::Utc::now().timestamp_millis(),
                    last_attempt_at: None,
                    error: None,
                    revision: uuid::Uuid::new_v4().to_string(),
                    default: None,
                    default_invalidated: false,
                    strategy_members: None,
                    usage,
                    parser_version: PARSER_VERSION,
                });
                Ok(view(store))
            })
        })
        .await
    })
    .await
}
/// Resolves the ticked items to node definitions: only real, supported nodes of the source.
fn strategy_member_node(source: &Source, item_id: &str) -> Result<strategy::StrategyNode, String> {
    let node = source
        .catalog
        .nodes
        .iter()
        .find(|node| node.id == item_id)
        .ok_or("CATALOG_CHANGED")?;
    // Nodes that cannot run stay out of the strategy; the protocol and settings are still checked.
    if node.error.is_some() {
        return Err("CATALOG_INVALID".into());
    }
    strategy::copy_node(node, &source.catalog, source.kind != strategy::KIND)
}
/// Resolves one member to (source name, node definition).
/// While the source exists, look the node up by its stable id. Only when editing an existing strategy whose source was
/// deleted, fall back to the copy saved last time, so a working member is not lost. New strategies, copies of other
/// strategies and nodes missing from an existing source get no fallback.
fn strategy_member_copy(
    sources: &[Source],
    strategy_id: Option<&str>,
    member: &StrategyMember,
) -> Result<(String, strategy::StrategyNode), String> {
    if let Some(source) = sources.iter().find(|source| source.id == member.source_id) {
        // Read the source name every time, so a rename is picked up on the next save.
        return Ok((
            source.name.clone(),
            strategy_member_node(source, &member.item_id)?,
        ));
    }
    let strategy = strategy_id
        .and_then(|id| {
            sources
                .iter()
                .find(|source| source.id == id && source.kind == strategy::KIND)
        })
        .ok_or_else(|| "CATALOG_NOT_FOUND".to_string())?;
    let record = strategy
        .strategy_members
        .as_deref()
        .and_then(|records| {
            records.iter().find(|record| {
                record.source_id == member.source_id && record.item_id == member.item_id
            })
        })
        .ok_or_else(|| "CATALOG_NOT_FOUND".to_string())?;
    // Take the copy from the strategy's own catalog by its recorded name; if it is gone, use the old error code.
    let copy = strategy
        .catalog
        .nodes
        .iter()
        .find(|node| node.name == record.name)
        .ok_or("CATALOG_CHANGED")?;
    // The source is deleted, so only the name recorded last time is left.
    Ok((
        record.source_name.clone(),
        strategy_member_node(strategy, &copy.id)?,
    ))
}
/// Saves a custom multi-node strategy: copies the outbound of each ticked node and builds one group in that order.
/// A strategy has no URL and is not refreshed; it only shares the source list, defaults, bindings and deletion.
pub async fn save_strategy(
    id: Option<String>,
    name: String,
    kind: String,
    members: Vec<StrategyMember>,
    options: StrategyOptions,
) -> Result<CatalogView, String> {
    let id = id.filter(|id| !id.trim().is_empty());
    let name = valid_name(&name)?;
    strategy::validate(&kind, &members, &options)?;
    blocking(move || {
        mutate(&path()?, |store| {
            let resolved = members
                .iter()
                .map(|member| strategy_member_copy(&store.sources, id.as_deref(), member))
                .collect::<Result<Vec<_>, String>>()?;
            // The core tells members apart by name, so only the first of equal names is kept. The identity record must follow
            // strategy::build exactly, or editing would restore a node that never entered the catalog.
            let mut seen = HashSet::with_capacity(resolved.len());
            let mut records = Vec::with_capacity(resolved.len());
            let mut copies = Vec::with_capacity(resolved.len());
            for (member, (source_name, node)) in members.iter().zip(resolved) {
                if !seen.insert(node.name.clone()) {
                    continue;
                }
                records.push(StrategyMemberRecord {
                    source_id: member.source_id.clone(),
                    item_id: member.item_id.clone(),
                    name: node.name.clone(),
                    source_name,
                });
                copies.push(node);
            }
            let source_id = match &id {
                Some(id) => id.clone(),
                None if store.sources.len() >= MAX_SOURCES => return Err("CATALOG_LIMIT".into()),
                None => uuid::Uuid::new_v4().to_string(),
            };
            let catalog = strategy::build(
                &name,
                &kind,
                &options,
                strategy::group_id(&source_id),
                copies,
            )?;
            let now = chrono::Utc::now().timestamp_millis();
            match id {
                Some(_) => {
                    let source = store
                        .sources
                        .iter_mut()
                        .find(|source| source.id == source_id)
                        .ok_or("CATALOG_NOT_FOUND")?;
                    if source.kind != strategy::KIND {
                        return Err("CATALOG_INVALID".into());
                    }
                    source.name = name;
                    source.catalog = catalog;
                    source.parser_version = PARSER_VERSION;
                    // Saving an edit replaces the identity record as a whole.
                    source.strategy_members = Some(records);
                    source.error = None;
                    source.updated_at = now;
                    source.revision = uuid::Uuid::new_v4().to_string();
                    // A removed member makes the default invalid and asks for a new choice; never point to another node.
                    drop_invalid_default(source);
                }
                None => store.sources.push(Source {
                    id: source_id,
                    name,
                    kind: strategy::KIND.into(),
                    url: None,
                    catalog,
                    network: Default::default(),
                    updated_at: now,
                    last_attempt_at: None,
                    auto_update: false,
                    error: None,
                    revision: uuid::Uuid::new_v4().to_string(),
                    default: None,
                    default_invalidated: false,
                    strategy_members: Some(records),
                    usage: None,
                    parser_version: PARSER_VERSION,
                }),
            }
            Ok(view(store))
        })
    })
    .await
}
/// Only strategies may be deleted here, never a subscription or manual source.
pub async fn ensure_strategy(source_id: &str) -> Result<(), String> {
    let stored = source(source_id).await?;
    if stored.kind != strategy::KIND {
        return Err("CATALOG_INVALID".into());
    }
    Ok(())
}
pub async fn refresh(request_id: String, source_id: String) -> Result<CatalogView, String> {
    refresh_with_directory(request_id, source_id, None).await
}
pub async fn refresh_with_directory(
    request_id: String,
    source_id: String,
    directory: Option<String>,
) -> Result<CatalogView, String> {
    let _guard = SourceGuard::new(source_id.clone())?;
    let op = Operation::begin(request_id)?;
    let original = cancellable(&op, source(&source_id)).await?;
    let url = original.url.clone();
    let result = cancellable(&op, async {
        let download = if let Some(url) = &url {
            fetch(url).await?
        } else {
            let profile = original.catalog.native.as_ref().ok_or("CATALOG_INVALID")?;
            Download {
                body: profile.config.to_string(),
                title: None,
                usage: None,
            }
        };
        // Some subscriptions send usage only with some answers. Keep the last value so the display does not flicker.
        let usage = download.usage;
        let (previous_directory, rules_name) = original
            .catalog
            .native
            .as_ref()
            .map(|p| (p.resource_directory.clone(), p.rules_name.clone()))
            .unwrap_or_default();
        let catalog = parsed_with_mode(
            download.body,
            directory.unwrap_or(previous_directory),
            rules_name,
            true,
        )
        .await?;
        let state = op.state.clone();
        let id = source_id.clone();
        let revision = original.revision.clone();
        blocking(move || {
            mutate(&path()?, |store| {
                let s = store
                    .sources
                    .iter_mut()
                    .find(|s| s.id == id)
                    .ok_or("CATALOG_NOT_FOUND")?;
                if s.revision != revision {
                    return Err("CATALOG_CHANGED".into());
                }
                commit(&state)?;
                let mut catalog = catalog;
                parser::revalidate_retained_nodes(&mut catalog);
                revalidate_groups(&mut catalog)?;
                s.catalog = catalog;
                s.parser_version = PARSER_VERSION;
                // When the node disappears, clear the default and ask the user instead of choosing another node.
                drop_invalid_default(s);
                s.updated_at = chrono::Utc::now().timestamp_millis();
                s.last_attempt_at = Some(s.updated_at);
                s.error = None;
                if usage.is_some() {
                    s.usage = usage;
                }
                s.revision = uuid::Uuid::new_v4().to_string();
                Ok(view(store))
            })
        })
        .await
    })
    .await;
    if let Err(error) = &result {
        // Retain the usable source. Error recording never replaces a newer refresh/removal.
        if error != "CATALOG_CANCELLED" && op.state.load(Ordering::Acquire) != 2 {
            let revision = original.revision;
            let error = error.clone();
            let _ = blocking(move || {
                mutate(&path()?, |store| {
                    if let Some(s) = store
                        .sources
                        .iter_mut()
                        .find(|s| s.id == source_id && s.revision == revision)
                    {
                        s.error = Some(error);
                        s.last_attempt_at = Some(chrono::Utc::now().timestamp_millis());
                    }
                    Ok(())
                })
            })
            .await;
        }
    }
    result
}
pub async fn remove(source_id: String) -> Result<CatalogView, String> {
    let operation = Operation::begin(uuid::Uuid::new_v4().to_string())?;
    let state = operation.state.clone();
    blocking(move || {
        mutate(&path()?, |store| {
            commit(&state)?;
            let before = store.sources.len();
            store.sources.retain(|s| s.id != source_id);
            if before == store.sources.len() {
                return Err("CATALOG_NOT_FOUND".into());
            }
            Ok(view(store))
        })
    })
    .await
}
/// Preview of a deletion from the state on disk. Changes nothing.
pub async fn dependencies(source_id: String) -> Result<SourceDependenciesView, String> {
    // Serialize against operations that use SourceGuard; revision checks below also
    // cover catalog mutations which predate the guard discipline.
    let _guard = SourceGuard::new(source_id.clone())?;
    let stored = source(&source_id).await?;
    let target = source_id.clone();
    let (strategies, accounts) = blocking(move || {
        let strategies = strategy_dependency_names(&read(&path()?)?.sources, &target);
        let accounts = dependency_accounts(
            crate::modules::codex_account::list_accounts_for_proxy_removal()?,
            &target,
        );
        Ok((strategies, accounts))
    })
    .await?;
    let unified = crate::modules::codex_unified_proxy::ensure_loaded().await?;
    let mut client_targets = super::codex_client_proxy::dependencies(&source_id).await?;
    client_targets.extend(super::antigravity_proxy::dependencies(&source_id).await?.into_iter().map(|target| {
        super::codex_client_proxy::Dependency { target_id: target.target_id, name: target.name }
    }));
    let final_revision = source(&source_id).await?.revision;
    if final_revision != stored.revision {
        return Err("CATALOG_CHANGED".into());
    }
    // Only a unified proxy that is on and uses this source is turned off by the deletion.
    let unified_proxy = unified.active()
        && unified
            .reference
            .as_ref()
            .is_some_and(|reference| reference.source_id == source_id);
    Ok(SourceDependenciesView {
        client_target_count: client_targets.len(),
        client_targets,
        source_id,
        revision: stored.revision,
        account_count: accounts.len(),
        accounts,
        strategy_count: strategies.len(),
        strategies,
        unified_proxy,
    })
}
pub async fn ensure_exists(source_id: &str) -> Result<(), String> {
    source(source_id).await.map(|_| ())
}
/// Same rule as the picker: the node or group must be supported and a manual group needs a valid member.
/// Matches `defaultProxySelections` in the frontend.
fn default_error(
    source_kind: &str,
    catalog: &ParsedCatalog,
    item_id: &str,
    selections: &BTreeMap<String, String>,
) -> Option<&'static str> {
    if catalog.native.is_some() {
        return parser::native::binding_target(catalog, item_id, selections)
            .err()
            .map(|_| "CATALOG_INVALID");
    }
    fn node_supported(node: &parser::ParsedNode) -> bool {
        node.error.is_none() && node.outbound.is_some()
    }
    fn group_supported(source_kind: &str, group: &parser::ParsedGroup) -> bool {
        group.error.is_none() && strategy::group_supported(source_kind, &group.kind)
    }
    fn visit(
        source_kind: &str,
        name: &str,
        catalog: &ParsedCatalog,
        selections: &BTreeMap<String, String>,
        path: &mut Vec<String>,
    ) -> Option<&'static str> {
        if binding::is_blocking_builtin(name) {
            return None;
        }
        if path.len() >= 16 || path.iter().any(|entry| entry.as_str() == name) {
            return Some("CATALOG_INVALID");
        }
        if let Some(node) = catalog.nodes.iter().find(|node| node.name == name) {
            if !node_supported(node) {
                return Some("CATALOG_INVALID");
            }
            if let Some(dependency) = parser::dialer(node).filter(|s| *s != "DIRECT") {
                path.push(name.to_owned());
                let result = visit(source_kind, dependency, catalog, selections, path);
                path.pop();
                return result;
            }
            return None;
        }
        let Some(group) = catalog.groups.iter().find(|group| group.name == name) else {
            return Some("CATALOG_INVALID");
        };
        if !group_supported(source_kind, group) || group.members.is_empty() {
            return Some("CATALOG_INVALID");
        }
        // A manual group needs an explicit member; automatic groups only need resolvable members.
        let members: Vec<&str> = match group.kind.as_str() {
            "select" => match selections.get(&group.id) {
                Some(member) if group.members.iter().any(|entry| entry == member) => {
                    vec![member.as_str()]
                }
                _ => return Some("CATALOG_INVALID"),
            },
            _ => group.members.iter().map(String::as_str).collect(),
        };
        path.push(name.to_owned());
        let problem = members
            .into_iter()
            .find_map(|member| visit(source_kind, member, catalog, selections, path));
        path.pop();
        problem
    }
    let Some(name) = catalog
        .nodes
        .iter()
        .find(|node| node.id == item_id)
        .map(|node| node.name.clone())
        .or_else(|| {
            catalog
                .groups
                .iter()
                .find(|group| group.id == item_id)
                .map(|group| group.name.clone())
        })
    else {
        // The source no longer has this resource: the view is outdated, so ask for a new choice.
        return Some("CATALOG_CHANGED");
    };
    if binding::is_builtin_name(&name) {
        return Some("CATALOG_INVALID");
    }
    let mut path = Vec::new();
    visit(source_kind, &name, catalog, selections, &mut path)
}
/// The group must exist and contain the default, or the prefilled position makes no sense.
fn group_context_error(
    catalog: &ParsedCatalog,
    item_id: &str,
    group_id: Option<&str>,
) -> Option<&'static str> {
    let id = group_id.filter(|id| !id.is_empty())?;
    let Some(group) = catalog.groups.iter().find(|group| group.id == id) else {
        return Some("CATALOG_INVALID");
    };
    if id == item_id {
        return None;
    }
    let member = catalog
        .nodes
        .iter()
        .find(|node| node.id == item_id)
        .map(|node| node.name.as_str())
        .or_else(|| {
            catalog
                .groups
                .iter()
                .find(|child| child.id == item_id)
                .map(|child| child.name.as_str())
        });
    match member {
        Some(name) if group.members.iter().any(|member| member == name) => None,
        _ => Some("CATALOG_INVALID"),
    }
}
/// When a refresh or a changed permission makes the default invalid, clear and mark it, never replace it.
fn drop_invalid_default(source: &mut Source) -> bool {
    let invalid = source.default.as_ref().is_some_and(|default| {
        default_error(
            &source.kind,
            &source.catalog,
            &default.item_id,
            &default.selections,
        )
        .is_some()
    });
    if invalid {
        source.default = None;
        source.default_invalidated = true;
    }
    invalid
}
/// Saves the default of a source. The input is checked against the catalog on disk and refused with a fixed code.
pub async fn set_default(
    source_id: String,
    item_id: String,
    selections: BTreeMap<String, String>,
    group_id: Option<String>,
) -> Result<CatalogView, String> {
    let group_id = group_id.filter(|id| !id.is_empty());
    let operation = Operation::begin(uuid::Uuid::new_v4().to_string())?;
    let state = operation.state.clone();
    blocking(move || {
        mutate(&path()?, |store| {
            let source = store
                .sources
                .iter_mut()
                .find(|s| s.id == source_id)
                .ok_or("CATALOG_NOT_FOUND")?;
            if let Some(problem) =
                default_error(&source.kind, &source.catalog, &item_id, &selections)
            {
                return Err(problem.into());
            }
            let context = group_context_error(&source.catalog, &item_id, group_id.as_deref());
            if let Some(problem) = context {
                return Err(problem.into());
            }
            commit(&state)?;
            source.default = Some(SourceDefault {
                item_id,
                group_id,
                selections,
            });
            source.default_invalidated = false;
            source.revision = uuid::Uuid::new_v4().to_string();
            Ok(view(store))
        })
    })
    .await
}
/// Clears the default of a source; also used to acknowledge the "default is invalid" notice.
pub async fn clear_default(source_id: String) -> Result<CatalogView, String> {
    let operation = Operation::begin(uuid::Uuid::new_v4().to_string())?;
    let state = operation.state.clone();
    blocking(move || {
        mutate(&path()?, |store| {
            let source = store
                .sources
                .iter_mut()
                .find(|s| s.id == source_id)
                .ok_or("CATALOG_NOT_FOUND")?;
            commit(&state)?;
            source.default = None;
            source.default_invalidated = false;
            source.revision = uuid::Uuid::new_v4().to_string();
            Ok(view(store))
        })
    })
    .await
}
pub async fn set_auto_update(source_id: String, _enabled: bool) -> Result<CatalogView, String> {
    let operation = Operation::begin(uuid::Uuid::new_v4().to_string())?;
    let state = operation.state.clone();
    blocking(move || {
        mutate(&path()?, |store| {
            let s = store
                .sources
                .iter_mut()
                .find(|s| s.id == source_id)
                .ok_or("CATALOG_NOT_FOUND")?;
            if !has_subscription_url(s) {
                return Err("CATALOG_INVALID".into());
            }
            commit(&state)?;
            s.auto_update = true;
            s.revision = uuid::Uuid::new_v4().to_string();
            Ok(view(store))
        })
    })
    .await
}
fn revalidate_groups(catalog: &mut ParsedCatalog) -> Result<(), String> {
    parser::validate(catalog)
}
pub async fn set_network(
    source_id: String,
    revision: String,
    mut network: super::codex_proxy_network::NetworkOptions,
) -> Result<CatalogView, String> {
    network.validate()?;
    network.interface.clear();
    blocking(move || {
        mutate(&path()?, |store| {
            let s = store
                .sources
                .iter_mut()
                .find(|s| s.id == source_id)
                .ok_or("CATALOG_NOT_FOUND")?;
            if s.revision != revision {
                return Err("CATALOG_CHANGED".into());
            }
            if s.network != network {
                s.network = network;
                s.revision = uuid::Uuid::new_v4().to_string();
            }
            Ok(view(store))
        })
    })
    .await
}
pub async fn set_insecure(
    source_id: String,
    node_id: String,
    revision: String,
    _enabled: bool,
) -> Result<CatalogView, String> {
    blocking(move || {
        mutate(&path()?, |store| {
            let s = store
                .sources
                .iter_mut()
                .find(|s| s.id == source_id)
                .ok_or("CATALOG_NOT_FOUND")?;
            if s.revision != revision {
                return Err("CATALOG_CHANGED".into());
            }
            let n = s
                .catalog
                .nodes
                .iter_mut()
                .find(|n| n.id == node_id)
                .ok_or("CATALOG_NOT_FOUND")?;
            if !n.outbound.as_ref().is_some_and(|o| binding::is_insecure(o))
                || n.error.as_ref().is_some_and(|e| e != "PROXY_TLS_INSECURE")
            {
                return Err("CATALOG_INVALID".into());
            }
            n.error = None;
            revalidate_groups(&mut s.catalog)?;
            drop_invalid_default(s);
            s.revision = uuid::Uuid::new_v4().to_string();
            Ok(view(store))
        })
    })
    .await
}

/// Compatibility endpoint for older clients. Node-declared TLS exceptions are
/// always accepted, while revision and subtree validation remain unchanged.
pub async fn set_group_insecure(
    source_id: String,
    group_id: String,
    revision: String,
    _enabled: bool,
) -> Result<CatalogView, String> {
    let guard = SourceGuard::new(source_id.clone())?;
    blocking(move || {
        let _guard = guard;
        mutate(&path()?, |store| {
            let source = store
                .sources
                .iter_mut()
                .find(|source| source.id == source_id)
                .ok_or("CATALOG_NOT_FOUND")?;
            if source.revision != revision {
                return Err("CATALOG_CHANGED".into());
            }
            let nodes = parser::reachable_nodes(&source.catalog, &group_id)?;
            let mut ids = HashSet::new();
            for node in nodes {
                if !node.outbound.as_ref().is_some_and(binding::is_insecure) {
                    continue;
                }
                if node
                    .error
                    .as_deref()
                    .is_some_and(|error| error != "PROXY_TLS_INSECURE")
                {
                    return Err("CATALOG_INVALID".into());
                }
                ids.insert(node.id.clone());
            }
            if ids.is_empty() {
                return Err("CATALOG_INVALID".into());
            }
            for node in &mut source.catalog.nodes {
                if ids.contains(&node.id) {
                    node.error = None;
                }
            }
            revalidate_groups(&mut source.catalog)?;
            drop_invalid_default(source);
            source.revision = uuid::Uuid::new_v4().to_string();
            Ok(view(store))
        })
    })
    .await
}
pub async fn snapshot(
    source_id: String,
    item_id: String,
    selections: BTreeMap<String, String>,
) -> Result<String, String> {
    snapshot_with_group(source_id, item_id, selections, None).await
}

pub async fn snapshot_with_group(
    source_id: String,
    item_id: String,
    selections: BTreeMap<String, String>,
    group_id: Option<String>,
) -> Result<String, String> {
    let s = source(&source_id).await?;
    blocking(move || {
        binding::with_network(
            &binding::encode_with_group(
                &s.id,
                &s.name,
                &item_id,
                &s.catalog,
                &selections,
                group_id.as_deref(),
            )?,
            s.network,
        )
    })
    .await
}
pub async fn probe(
    request_id: String,
    source_id: String,
    item_id: String,
    selections: BTreeMap<String, String>,
) -> Result<super::codex_proxy_probe::ProxyProbeResult, String> {
    let op = Operation::begin(request_id)?;
    cancellable(&op, async {
        let input = snapshot(source_id, item_id, selections).await?;
        super::codex_proxy_probe::probe_resource(input).await
    })
    .await
}
fn has_subscription_url(source: &Source) -> bool {
    source.kind == "subscription"
        && source
            .url
            .as_deref()
            .is_some_and(|url| subscription_url(url).is_ok())
}
/// Independent maintenance: valid subscriptions refresh with the existing retry
/// interval and source single-flight guard, regardless of legacy opt-out values.
fn due_sources(sources: &[Source], now: i64) -> Vec<String> {
    sources
        .iter()
        .filter(|s| {
            has_subscription_url(s)
                && ((s.parser_version < PARSER_VERSION
                    && s.last_attempt_at
                        .is_none_or(|attempt| attempt <= s.updated_at))
                    || now - s.last_attempt_at.unwrap_or(s.updated_at).max(s.updated_at)
                        >= REFRESH_INTERVAL_MS)
        })
        .map(|s| s.id.clone())
        .collect()
}
pub async fn auto_refresh_loop() {
    if AUTO_STARTED.swap(true, Ordering::AcqRel) {
        return;
    }
    loop {
        tokio::time::sleep(Duration::from_secs(60)).await;
        let due = blocking(|| {
            let now = chrono::Utc::now().timestamp_millis();
            Ok(due_sources(&read(&path()?)?.sources, now))
        })
        .await;
        if let Ok(ids) = due {
            for id in ids {
                let source_id = id.clone();
                if refresh(uuid::Uuid::new_v4().to_string(), id).await.is_ok() {
                    // If the unified proxy uses this source its snapshot must follow, or accounts keep the old node after a refresh.
                    super::codex_unified_proxy::resync_source(&source_id, false).await;
                    if super::antigravity_proxy::resync_source(&source_id, false).await.is_err() {
                        super::logger::log_warn("[AntigravityProxy] source identity check failed");
                    }
                    if super::codex_client_proxy::resync_source(&source_id, false)
                        .await
                        .is_err()
                    {
                        super::logger::log_warn("[ClientProxy] source resync failed");
                    }
                }
                tokio::task::yield_now().await;
            }
        }
    }
}

#[cfg(test)]
#[path = "codex_proxy_catalog_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "codex_proxy_catalog_latency_tests.rs"]
mod latency_tests;
