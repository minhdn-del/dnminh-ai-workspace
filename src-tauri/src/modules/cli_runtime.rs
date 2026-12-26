//! Locates a runnable Codex CLI and reads the CLI paths chosen by the user.
use crate::modules::{account, logger, process};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

// Written by earlier versions; renaming it would lose the saved CLI paths.
const RUNTIME_CONFIG_FILE: &str = "codex_wakeup_runtime_config.json";
const MAX_LOGGED_SEARCH_DIRS: usize = 8;
const REQUIRED_RUNTIME_PATH_CODEX_CLI: &str = "codex_cli_path";
const REQUIRED_RUNTIME_PATH_NODE: &str = "node_path";
const CLI_VERSION_PROBE_TIMEOUT: Duration = Duration::from_secs(3);
pub const DEFAULT_TEST_PROMPT: &str = "hi";
/// Model for provider connection tests that do not name one.
pub const DEFAULT_TEST_MODEL: &str = "gpt-5.6-luna";

fn quarantine_corrupted_file(path: &Path, label: &str, error: &impl std::fmt::Display) {
    match crate::modules::atomic_write::quarantine_file(path, "invalid-json") {
        Ok(Some(backup_path)) => logger::log_warn(&format!(
            "[Codex CLI] {} 解析失败，已隔离并使用空状态: path={}, backup={}, error={}",
            label,
            path.display(),
            backup_path.display(),
            error
        )),
        Ok(None) => logger::log_warn(&format!(
            "[Codex CLI] {} 解析失败，文件已不存在，使用空状态: path={}, error={}",
            label,
            path.display(),
            error
        )),
        Err(backup_error) => logger::log_warn(&format!(
            "[Codex CLI] {} 解析失败，隔离失败，使用空状态: path={}, parse_error={}, backup_error={}",
            label,
            path.display(),
            error,
            backup_error
        )),
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CodexCliResolvedRuntime {
    pub binary_path: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub node_path: Option<String>,
    pub source: String,
    #[serde(skip_serializing)]
    pub(crate) version: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct CodexCliRuntimeConfig {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub codex_cli_path: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub node_path: Option<String>,
}

#[derive(Debug, Clone)]
struct ResolvedBinary {
    path: PathBuf,
    source: String,
    node_path: Option<PathBuf>,
    version: String,
}

#[derive(Debug, Clone)]
struct CliResolveError {
    message: String,
    required_runtime_paths: Vec<String>,
}

impl CliResolveError {
    fn new(message: impl Into<String>, required_runtime_paths: &[&str]) -> Self {
        let mut paths: Vec<String> = required_runtime_paths
            .iter()
            .map(|item| item.to_string())
            .collect();
        paths.sort_unstable();
        paths.dedup();
        Self {
            message: message.into(),
            required_runtime_paths: paths,
        }
    }
}

/// 解析 `gpt-<major>.<minor>` 形式的主次版本号，用于判断模型是否早于 5.5。
fn gpt_model_version(model: &str) -> Option<(u32, u32)> {
    let normalized = model.trim().to_ascii_lowercase();
    let rest = normalized.strip_prefix("gpt-")?;
    let head = rest
        .split(|c: char| !c.is_ascii_digit() && c != '.')
        .next()?;
    let mut parts = head.split('.');
    let major = parts.next()?.parse::<u32>().ok()?;
    let minor = parts
        .next()
        .and_then(|item| item.parse::<u32>().ok())
        .unwrap_or(0);
    Some((major, minor))
}

/// 通用判定：`gpt-<major>.<minor>` 早于 5.5 的模型（含 `gpt-5-codex` 这类不带次版本号的写法）。
pub(crate) fn is_codex_model_before_5_5(model: &str) -> bool {
    gpt_model_version(model).is_some_and(|version| version < (5, 5))
}

fn data_dir() -> Result<PathBuf, String> {
    account::get_data_dir()
}

fn runtime_config_path() -> Result<PathBuf, String> {
    Ok(data_dir()?.join(RUNTIME_CONFIG_FILE))
}

fn summarize_path_dirs_for_log(dirs: &[PathBuf]) -> String {
    if dirs.is_empty() {
        return "<empty>".to_string();
    }

    let mut preview: Vec<String> = dirs
        .iter()
        .take(MAX_LOGGED_SEARCH_DIRS)
        .map(|item| item.display().to_string())
        .collect();

    if dirs.len() > MAX_LOGGED_SEARCH_DIRS {
        preview.push(format!(
            "...(+{} more)",
            dirs.len() - MAX_LOGGED_SEARCH_DIRS
        ));
    }

    preview.join(" | ")
}

fn truncate_log_text(value: &str, max_chars: usize) -> String {
    let count = value.chars().count();
    if count <= max_chars {
        return value.to_string();
    }
    let mut result = value.chars().take(max_chars).collect::<String>();
    result.push_str("...");
    result
}

fn normalize_text(value: Option<&str>) -> Option<String> {
    value.and_then(|raw| {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            None
        } else {
            Some(trimmed.to_string())
        }
    })
}

fn normalize_runtime_config(raw: &CodexCliRuntimeConfig) -> CodexCliRuntimeConfig {
    CodexCliRuntimeConfig {
        codex_cli_path: normalize_text(raw.codex_cli_path.as_deref()),
        node_path: normalize_text(raw.node_path.as_deref()),
    }
}

pub(crate) fn is_team_like_plan(plan_type: Option<&str>) -> bool {
    let Some(raw) = plan_type else {
        return false;
    };
    let upper = raw.trim().to_ascii_uppercase();
    upper.contains("TEAM")
        || upper.contains("BUSINESS")
        || upper.contains("ENTERPRISE")
        || upper.contains("EDU")
}

#[cfg(target_os = "windows")]
fn binary_candidates() -> &'static [&'static str] {
    &["codex.exe", "codex.cmd", "codex.bat", "codex"]
}

#[cfg(not(target_os = "windows"))]
fn binary_candidates() -> &'static [&'static str] {
    &["codex"]
}

#[cfg(target_os = "windows")]
fn node_binary_candidates() -> &'static [&'static str] {
    &["node.exe", "node.cmd", "node.bat", "node"]
}

#[cfg(not(target_os = "windows"))]
fn node_binary_candidates() -> &'static [&'static str] {
    &["node"]
}

fn collect_path_dirs() -> Vec<PathBuf> {
    std::env::var_os("PATH")
        .map(|paths| std::env::split_paths(&paths).collect())
        .unwrap_or_default()
}

fn append_home_cli_dirs(dirs: &mut Vec<PathBuf>) {
    let Some(home) = std::env::var_os("HOME") else {
        return;
    };

    let home = PathBuf::from(home);
    for dir in [
        home.join(".npm-global/bin"),
        home.join(".local/bin"),
        home.join(".cargo/bin"),
        home.join(".volta/bin"),
        home.join(".yarn/bin"),
        home.join("bin"),
    ] {
        push_unique_dir(dirs, dir);
    }
    append_version_manager_cli_dirs(dirs, &home);
}

/// Discover CLI bins managed by nvm / fnm / asdf, which GUI apps often miss
/// because they inherit a minimal PATH without login-shell hooks.
fn append_version_manager_cli_dirs(dirs: &mut Vec<PathBuf>, home: &Path) {
    if let Some(nvm_bin) = std::env::var_os("NVM_BIN") {
        push_unique_dir(dirs, PathBuf::from(nvm_bin));
    }
    if let Some(nvm_dir) = std::env::var_os("NVM_DIR") {
        append_node_version_bin_dirs(dirs, PathBuf::from(nvm_dir).join("versions/node"));
    } else {
        append_node_version_bin_dirs(dirs, home.join(".nvm/versions/node"));
    }

    if let Some(fnm_multishell) = std::env::var_os("FNM_MULTISHELL_PATH") {
        push_unique_dir(dirs, PathBuf::from(fnm_multishell));
    }
    if let Some(fnm_dir) = std::env::var_os("FNM_DIR") {
        append_node_version_bin_dirs(dirs, PathBuf::from(fnm_dir).join("node-versions"));
    } else {
        append_node_version_bin_dirs(dirs, home.join(".local/share/fnm/node-versions"));
        append_node_version_bin_dirs(dirs, home.join(".fnm/node-versions"));
    }

    let asdf_data = std::env::var_os("ASDF_DATA_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| home.join(".asdf"));
    append_node_version_bin_dirs(dirs, asdf_data.join("installs/nodejs"));
    push_unique_dir(dirs, asdf_data.join("shims"));
}

fn append_node_version_bin_dirs(dirs: &mut Vec<PathBuf>, versions_root: PathBuf) {
    let Ok(entries) = std::fs::read_dir(&versions_root) else {
        return;
    };
    let mut version_dirs: Vec<PathBuf> = entries
        .filter_map(|entry| entry.ok())
        .map(|entry| entry.path())
        .filter(|path| path.is_dir())
        .collect();
    // Prefer newer versions when multiple nvm installs exist.
    version_dirs.sort();
    version_dirs.reverse();
    for version_dir in version_dirs {
        // nvm: ~/.nvm/versions/node/v20.x.y/bin
        push_unique_dir(dirs, version_dir.join("bin"));
        // fnm: ~/.fnm/node-versions/v20.x.y/installation/bin
        push_unique_dir(dirs, version_dir.join("installation/bin"));
    }
}

#[cfg(target_os = "macos")]
fn append_platform_cli_dirs(dirs: &mut Vec<PathBuf>) {
    for dir in [
        "/opt/homebrew/bin",
        "/opt/homebrew/sbin",
        "/usr/local/bin",
        "/usr/local/sbin",
    ] {
        push_unique_dir(dirs, PathBuf::from(dir));
    }
    append_home_cli_dirs(dirs);
}

#[cfg(target_os = "windows")]
fn append_platform_cli_dirs(dirs: &mut Vec<PathBuf>) {
    if let Some(app_data) = std::env::var_os("APPDATA") {
        push_unique_dir(dirs, PathBuf::from(app_data).join("npm"));
    }
}

#[cfg(all(not(target_os = "macos"), not(target_os = "windows")))]
fn append_platform_cli_dirs(dirs: &mut Vec<PathBuf>) {
    append_home_cli_dirs(dirs);
}

pub(crate) fn collect_runtime_search_dirs() -> Vec<PathBuf> {
    let mut dirs = collect_path_dirs();
    append_platform_cli_dirs(&mut dirs);
    dirs
}

fn resolve_binary_in_dirs(dirs: &[PathBuf], candidates: &[&str]) -> Option<PathBuf> {
    for dir in dirs {
        for candidate in candidates {
            let path = dir.join(candidate);
            if path.is_file() {
                return Some(path);
            }
        }
    }

    None
}

fn resolve_configured_binary_path(
    configured_path: &Path,
    candidates: &[&str],
    display_name: &str,
) -> Result<PathBuf, String> {
    if configured_path.is_file() {
        return Ok(configured_path.to_path_buf());
    }
    if configured_path.is_dir() {
        if let Some(path) = resolve_binary_in_dirs(&[configured_path.to_path_buf()], candidates) {
            return Ok(path);
        }
        return Err(format!(
            "自定义 {} 目录下未找到可执行文件: {}",
            display_name,
            configured_path.display()
        ));
    }
    Err(format!(
        "自定义 {} 路径不存在: {}",
        display_name,
        configured_path.display()
    ))
}

fn push_unique_dir(dirs: &mut Vec<PathBuf>, dir: PathBuf) {
    if dir.as_os_str().is_empty() {
        return;
    }
    if !dirs.iter().any(|existing| existing == &dir) {
        dirs.push(dir);
    }
}

fn is_node_binary_name(value: &str) -> bool {
    matches!(
        value.trim().to_ascii_lowercase().as_str(),
        "node" | "node.exe" | "node.cmd" | "node.bat"
    )
}

fn read_script_header_line(path: &Path) -> Option<String> {
    let bytes = fs::read(path).ok()?;
    let first_line = bytes.split(|byte| *byte == b'\n').next()?;
    Some(
        String::from_utf8_lossy(first_line)
            .trim_end_matches('\r')
            .to_string(),
    )
}

#[derive(Debug, Clone)]
enum NodeLaunchRequirement {
    NotNeeded,
    Search,
    Direct(PathBuf),
}

fn parse_node_launch_requirement(path: &Path) -> NodeLaunchRequirement {
    let extension = path
        .extension()
        .and_then(|item| item.to_str())
        .map(|item| item.trim().to_ascii_lowercase());
    if matches!(extension.as_deref(), Some("js" | "mjs" | "cjs")) {
        return NodeLaunchRequirement::Search;
    }

    let Some(line) = read_script_header_line(path) else {
        return NodeLaunchRequirement::NotNeeded;
    };
    let Some(shebang) = line.strip_prefix("#!") else {
        return NodeLaunchRequirement::NotNeeded;
    };
    let shebang = shebang.trim();
    if shebang.is_empty() {
        return NodeLaunchRequirement::NotNeeded;
    }

    let mut parts = shebang.split_whitespace();
    let Some(program) = parts.next() else {
        return NodeLaunchRequirement::NotNeeded;
    };

    let program_path = PathBuf::from(program);
    if program_path
        .file_name()
        .and_then(|item| item.to_str())
        .map(is_node_binary_name)
        .unwrap_or(false)
    {
        return NodeLaunchRequirement::Direct(program_path);
    }

    if program_path
        .file_name()
        .and_then(|item| item.to_str())
        .map(|item| item.eq_ignore_ascii_case("env"))
        .unwrap_or(false)
    {
        for token in parts {
            if token == "-S" {
                continue;
            }
            if token.contains('=') {
                continue;
            }
            if is_node_binary_name(token) {
                return NodeLaunchRequirement::Search;
            }
            break;
        }
    }

    NodeLaunchRequirement::NotNeeded
}

fn resolve_binary_paths_from_path() -> Vec<PathBuf> {
    let dirs = collect_runtime_search_dirs();

    logger::log_info(&format!(
        "[Codex CLI] 扫描 CLI 搜索目录查找 codex: 目录数={}, 预览={}",
        dirs.len(),
        summarize_path_dirs_for_log(&dirs)
    ));

    let mut paths = Vec::new();
    for dir in dirs {
        for candidate in binary_candidates() {
            let path = dir.join(candidate);
            if path.is_file() && !paths.iter().any(|existing| existing == &path) {
                paths.push(path);
            }
        }
    }
    paths
}

fn resolve_node_from_binary_path(binary_path: &Path) -> Option<PathBuf> {
    let mut dirs = collect_runtime_search_dirs();

    if let Some(parent) = binary_path.parent() {
        push_unique_dir(&mut dirs, parent.to_path_buf());
    }

    for ancestor in binary_path.ancestors().skip(1) {
        push_unique_dir(&mut dirs, ancestor.join("bin"));
    }

    logger::log_info(&format!(
        "[Codex CLI] 扫描 node 解释器目录: codex_path={}, 目录数={}, 预览={}",
        binary_path.display(),
        dirs.len(),
        summarize_path_dirs_for_log(&dirs)
    ));

    resolve_binary_in_dirs(&dirs, node_binary_candidates())
}

fn resolve_node_for_binary(
    binary_path: &Path,
    configured_node_path: Option<&Path>,
) -> Result<Option<PathBuf>, CliResolveError> {
    let launch_requirement = parse_node_launch_requirement(binary_path);

    if matches!(launch_requirement, NodeLaunchRequirement::NotNeeded) {
        if let Some(path) = configured_node_path {
            logger::log_info(&format!(
                "[Codex CLI] CLI 无需 Node，忽略自定义 node 路径: codex_path={}, node_path={}",
                binary_path.display(),
                path.display()
            ));
        } else {
            logger::log_info(&format!(
                "[Codex CLI] CLI 无需额外 Node 解释器: {}",
                binary_path.display()
            ));
        }
        return Ok(None);
    }

    if let Some(path) = configured_node_path {
        let resolved = resolve_configured_binary_path(path, node_binary_candidates(), "Node.js")
            .map_err(|err| {
                logger::log_warn(&format!(
                    "[Codex CLI] {} | codex_path={}",
                    err,
                    binary_path.display()
                ));
                CliResolveError::new(err, &[REQUIRED_RUNTIME_PATH_NODE])
            })?;
        logger::log_info(&format!(
            "[Codex CLI] 使用自定义 node 解释器: codex_path={}, node_path={}",
            binary_path.display(),
            resolved.display()
        ));
        return Ok(Some(resolved));
    }

    match launch_requirement {
        NodeLaunchRequirement::NotNeeded => Ok(None),
        NodeLaunchRequirement::Direct(path) => {
            if path.is_file() {
                logger::log_info(&format!(
                    "[Codex CLI] CLI 使用 shebang 指定的 Node 解释器: codex_path={}, node_path={}",
                    binary_path.display(),
                    path.display()
                ));
                Ok(Some(path))
            } else {
                let err = format!("Codex CLI 指定的 Node.js 不存在: {}", path.display());
                logger::log_warn(&format!(
                    "[Codex CLI] {} | codex_path={}",
                    err,
                    binary_path.display()
                ));
                Err(CliResolveError::new(err, &[REQUIRED_RUNTIME_PATH_NODE]))
            }
        }
        NodeLaunchRequirement::Search => {
            logger::log_info(&format!(
                "[Codex CLI] CLI 需要通过 PATH 解析 Node 解释器: {}",
                binary_path.display()
            ));
            resolve_node_from_binary_path(binary_path)
                .map(|path| {
                    logger::log_info(&format!(
                        "[Codex CLI] 已解析 Node 解释器: codex_path={}, node_path={}",
                        binary_path.display(),
                        path.display()
                    ));
                    Some(path)
                })
                .ok_or_else(|| {
                    let err = format!(
                        "Codex CLI 依赖 Node.js，但未找到可用的 node 解释器: {}",
                        binary_path.display()
                    );
                    logger::log_warn(&format!("[Codex CLI] {}", err));
                    CliResolveError::new(err, &[REQUIRED_RUNTIME_PATH_NODE])
                })
        }
    }
}

fn build_resolved_binary(
    path: PathBuf,
    source: String,
    configured_node_path: Option<&Path>,
) -> Result<ResolvedBinary, CliResolveError> {
    let node_path = resolve_node_for_binary(&path, configured_node_path)?;
    Ok(ResolvedBinary {
        path,
        source,
        node_path,
        version: String::new(),
    })
}

fn probe_binary_version(binary: &ResolvedBinary) -> Result<String, String> {
    let mut command = build_binary_command(binary);
    command.arg("--version");
    let output = crate::modules::process_timeout::output_with_timeout(
        &mut command,
        CLI_VERSION_PROBE_TIMEOUT,
    )
    .map_err(|error| {
        format!(
            "Codex CLI 无法启动: path={}, error={}",
            binary.path.display(),
            error
        )
    })?;
    let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
    let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
    if !output.status.success() {
        let detail = if !stderr.is_empty() { &stderr } else { &stdout };
        return Err(format!(
            "Codex CLI 版本探测失败: path={}, status={}, detail={}",
            binary.path.display(),
            output.status,
            truncate_log_text(detail, 240)
        ));
    }
    let version = if !stdout.is_empty() { stdout } else { stderr };
    if version.is_empty() {
        return Err(format!(
            "Codex CLI 版本探测未返回内容: {}",
            binary.path.display()
        ));
    }
    Ok(version)
}

fn build_usable_resolved_binary(
    path: PathBuf,
    source: String,
    configured_node_path: Option<&Path>,
) -> Result<ResolvedBinary, CliResolveError> {
    let mut binary = build_resolved_binary(path, source, configured_node_path)?;
    binary.version = probe_binary_version(&binary)
        .map_err(|error| CliResolveError::new(error, &[REQUIRED_RUNTIME_PATH_CODEX_CLI]))?;
    Ok(binary)
}

fn push_runtime_candidate_error(errors: &mut Vec<String>, source: &str, error: &str) {
    let message = format!("{}: {}", source, truncate_log_text(error, 280));
    logger::log_warn(&format!("[Codex CLI] 跳过不可用候选: {}", message));
    errors.push(message);
}

fn resolve_binary_with_runtime_config(
    runtime_config: &CodexCliRuntimeConfig,
) -> Result<ResolvedBinary, CliResolveError> {
    let configured_cli_path = normalize_text(runtime_config.codex_cli_path.as_deref());
    let configured_node_path = runtime_config.node_path.as_deref().map(PathBuf::from);
    let code_cli_path = std::env::var("CODEX_CLI_PATH")
        .ok()
        .map(|item| item.trim().to_string())
        .filter(|item| !item.is_empty());
    logger::log_info(&format!(
        "[Codex CLI] 开始检测 CLI: custom_codex_cli_path={}, custom_node_path={}, CODEX_CLI_PATH={}, PATH目录数={}, 搜索目录数={}",
        configured_cli_path.as_deref().unwrap_or("<unset>"),
        configured_node_path
            .as_deref()
            .map(|item| item.display().to_string())
            .unwrap_or_else(|| "<unset>".to_string()),
        code_cli_path.as_deref().unwrap_or("<unset>"),
        collect_path_dirs().len(),
        collect_runtime_search_dirs().len()
    ));

    let mut candidate_errors = Vec::new();
    let mut checked_paths = HashSet::new();

    if let Some(configured_cli_path) = configured_cli_path {
        let configured_path = PathBuf::from(&configured_cli_path);
        match resolve_configured_binary_path(&configured_path, binary_candidates(), "Codex CLI") {
            Ok(resolved) => {
                checked_paths.insert(resolved.clone());
                logger::log_info(&format!(
                    "[Codex CLI] 命中自定义 Codex CLI 路径: input={}, resolved={}",
                    configured_path.display(),
                    resolved.display()
                ));
                match build_usable_resolved_binary(
                    resolved,
                    "runtime_config".to_string(),
                    configured_node_path.as_deref(),
                ) {
                    Ok(binary) => return Ok(binary),
                    Err(error) => push_runtime_candidate_error(
                        &mut candidate_errors,
                        "runtime_config",
                        &error.message,
                    ),
                }
            }
            Err(error) => {
                push_runtime_candidate_error(&mut candidate_errors, "runtime_config", &error)
            }
        }
    }

    if let Ok(raw) = std::env::var("CODEX_CLI_PATH") {
        let trimmed = raw.trim();
        if !trimmed.is_empty() {
            let path = PathBuf::from(trimmed);
            if path.is_file() {
                checked_paths.insert(path.clone());
                logger::log_info(&format!(
                    "[Codex CLI] 命中 CODEX_CLI_PATH: {}",
                    path.display()
                ));
                match build_usable_resolved_binary(
                    path,
                    "CODEX_CLI_PATH".to_string(),
                    configured_node_path.as_deref(),
                ) {
                    Ok(binary) => return Ok(binary),
                    Err(error) => push_runtime_candidate_error(
                        &mut candidate_errors,
                        "CODEX_CLI_PATH",
                        &error.message,
                    ),
                }
            } else {
                push_runtime_candidate_error(
                    &mut candidate_errors,
                    "CODEX_CLI_PATH",
                    &format!("指向的文件不存在: {}", trimmed),
                );
            }
        }
    }

    for path in resolve_binary_paths_from_path() {
        if !checked_paths.insert(path.clone()) {
            continue;
        }
        logger::log_info(&format!(
            "[Codex CLI] 从 PATH 检查 codex 候选: {}",
            path.display()
        ));
        match build_usable_resolved_binary(
            path,
            "PATH".to_string(),
            configured_node_path.as_deref(),
        ) {
            Ok(binary) => return Ok(binary),
            Err(error) => {
                push_runtime_candidate_error(&mut candidate_errors, "PATH", &error.message)
            }
        }
    }

    if let Ok(path) = crate::modules::codex_official_app_server::official_app_server_executable() {
        if checked_paths.insert(path.clone()) {
            logger::log_info(&format!(
                "[Codex CLI] 检查官方客户端内置 Codex: {}",
                path.display()
            ));
            match build_usable_resolved_binary(
                path,
                "official_app".to_string(),
                configured_node_path.as_deref(),
            ) {
                Ok(binary) => return Ok(binary),
                Err(error) => push_runtime_candidate_error(
                    &mut candidate_errors,
                    "official_app",
                    &error.message,
                ),
            }
        }
    }

    let err = if candidate_errors.is_empty() {
        "未检测到 Codex CLI，请先安装 `codex` 命令。".to_string()
    } else {
        format!(
            "未检测到可运行的 Codex CLI，已跳过不可用候选：{}",
            candidate_errors.join(" | ")
        )
    };
    logger::log_warn(&format!("[Codex CLI] {}", err));
    Err(CliResolveError::new(
        err,
        &[REQUIRED_RUNTIME_PATH_CODEX_CLI],
    ))
}

fn resolve_binary() -> Result<ResolvedBinary, CliResolveError> {
    let runtime_config = load_runtime_config().map_err(|err| {
        CliResolveError::new(
            err,
            &[REQUIRED_RUNTIME_PATH_CODEX_CLI, REQUIRED_RUNTIME_PATH_NODE],
        )
    })?;
    resolve_binary_with_runtime_config(&runtime_config)
}

fn build_binary_command(binary: &ResolvedBinary) -> Command {
    let mut command = if let Some(node_path) = &binary.node_path {
        let mut command = Command::new(node_path);
        command.arg(&binary.path);
        command
    } else {
        Command::new(&binary.path)
    };
    process::apply_managed_proxy_env_to_command(&mut command);
    apply_hidden_window_flags(&mut command);
    command
}

pub fn resolve_cli_runtime() -> Result<CodexCliResolvedRuntime, String> {
    let binary = resolve_binary().map_err(|err| {
        if err.required_runtime_paths.iter().any(|path| path == REQUIRED_RUNTIME_PATH_CODEX_CLI) {
            "CLI_PATH_NOT_FOUND:codex_cli".to_string()
        } else {
            err.message
        }
    })?;
    Ok(CodexCliResolvedRuntime {
        binary_path: binary.path.display().to_string(),
        node_path: binary.node_path.map(|path| path.display().to_string()),
        source: binary.source,
        version: binary.version,
    })
}

#[cfg(any(unix, windows))]
pub(crate) fn build_resolved_cli_command() -> Result<Command, String> {
    let binary = resolve_binary().map_err(|error| error.message)?;
    Ok(build_binary_command(&binary))
}

fn save_json_atomic<T: Serialize>(path: &Path, value: &T) -> Result<(), String> {
    let parent = path.parent().ok_or("无法定位目标目录")?;
    fs::create_dir_all(parent).map_err(|e| format!("创建目录失败: {}", e))?;
    let content =
        serde_json::to_string_pretty(value).map_err(|e| format!("序列化 JSON 失败: {}", e))?;
    crate::modules::atomic_write::write_string_atomic(path, &content)
}

pub fn load_runtime_config() -> Result<CodexCliRuntimeConfig, String> {
    let path = runtime_config_path()?;
    if !path.exists() {
        return Ok(CodexCliRuntimeConfig::default());
    }
    let content =
        fs::read_to_string(&path).map_err(|e| format!("读取 Codex CLI 运行时配置失败: {}", e))?;
    if content.trim().is_empty() {
        return Ok(CodexCliRuntimeConfig::default());
    }
    let raw: CodexCliRuntimeConfig = match serde_json::from_str(&content) {
        Ok(raw) => raw,
        Err(error) => {
            quarantine_corrupted_file(&path, "运行时配置", &error);
            return Ok(CodexCliRuntimeConfig::default());
        }
    };
    Ok(normalize_runtime_config(&raw))
}

pub fn save_runtime_config(
    next_config: &CodexCliRuntimeConfig,
) -> Result<CodexCliRuntimeConfig, String> {
    let normalized = normalize_runtime_config(next_config);
    save_json_atomic(&runtime_config_path()?, &normalized)?;
    Ok(normalized)
}

#[cfg(target_os = "windows")]
fn apply_hidden_window_flags(command: &mut Command) {
    use std::os::windows::process::CommandExt;
    command.creation_flags(0x0800_0000);
}

#[cfg(not(target_os = "windows"))]
fn apply_hidden_window_flags(_command: &mut Command) {}

#[cfg(test)]
mod tests {
    use super::{
        append_version_manager_cli_dirs, build_usable_resolved_binary, is_codex_model_before_5_5,
    };
    use std::fs;
    use std::path::PathBuf;

    #[test]
    fn only_gpt_models_older_than_5_5_are_legacy() {
        for model in ["gpt-5.4", "gpt-5.4-mini", "gpt-5-codex"] {
            assert!(is_codex_model_before_5_5(model), "{model}");
        }
        for model in ["gpt-5.5", "gpt-5.6-luna", "gpt-6-astra", "gpt-6-sol", "custom-model"] {
            assert!(!is_codex_model_before_5_5(model), "{model}");
        }
    }

    #[test]
    fn version_manager_cli_dirs_include_nvm_node_bins() {
        let root = std::env::temp_dir().join(format!(
            "codex-cli-nvm-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0)
        ));
        let _ = fs::remove_dir_all(&root);
        let nvm_bin = root.join(".nvm/versions/node/v20.19.2/bin");
        fs::create_dir_all(&nvm_bin).expect("create nvm bin");
        fs::write(nvm_bin.join("codex"), "#!/bin/sh\n").expect("write codex");
        fs::write(nvm_bin.join("node"), "#!/bin/sh\n").expect("write node");

        let mut dirs: Vec<PathBuf> = Vec::new();
        append_version_manager_cli_dirs(&mut dirs, &root);

        assert!(
            dirs.iter().any(|dir| dir == &nvm_bin),
            "expected nvm bin dir in search paths: {:?}",
            dirs
        );
        let _ = fs::remove_dir_all(&root);
    }

    #[cfg(unix)]
    #[test]
    fn runtime_candidate_probe_rejects_existing_but_unusable_launcher() {
        use std::os::unix::fs::PermissionsExt;

        let root = std::env::temp_dir().join(format!(
            "codex-cli-probe-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|duration| duration.as_nanos())
                .unwrap_or(0)
        ));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).expect("create probe root");

        let broken = root.join("broken-codex");
        fs::write(
            &broken,
            "#!/bin/sh\necho missing-native-binary >&2\nexit 1\n",
        )
        .expect("write broken launcher");
        fs::set_permissions(&broken, fs::Permissions::from_mode(0o755))
            .expect("make broken launcher executable");

        let error = build_usable_resolved_binary(broken, "test".to_string(), None)
            .expect_err("an existing launcher that cannot run must be rejected");
        assert!(
            error.message.contains("missing-native-binary"),
            "unexpected launcher probe failure: {}",
            error.message
        );

        let working = root.join("working-codex");
        fs::write(&working, "#!/bin/sh\necho codex-cli-test 1.0\n")
            .expect("write working launcher");
        fs::set_permissions(&working, fs::Permissions::from_mode(0o755))
            .expect("make working launcher executable");

        let resolved = build_usable_resolved_binary(working, "test".to_string(), None)
            .expect("a runnable launcher should be accepted");
        assert_eq!(resolved.version, "codex-cli-test 1.0");

        let _ = fs::remove_dir_all(&root);
    }
}
