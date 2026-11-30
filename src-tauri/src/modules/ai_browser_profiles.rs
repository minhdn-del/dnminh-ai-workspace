//! Profile metadata has its own registry; it never enters the Codex credential store.
use crate::models::ai_browser::{BrowserBookmark, BrowserKind, BrowserProfile};
use fs2::FileExt;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::fs::{self, File, OpenOptions};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::{LazyLock, Mutex};

const MAX_PROFILES: usize = 200;
const MAX_BOOKMARKS: usize = 200;
const MAX_REGISTRY_BYTES: u64 = 8 * 1024 * 1024;
static REGISTRY_LOCK: LazyLock<Mutex<()>> = LazyLock::new(|| Mutex::new(()));

#[derive(Debug, Serialize, Deserialize)]
struct Registry {
    version: u32,
    profiles: Vec<BrowserProfile>,
}

impl Default for Registry {
    fn default() -> Self {
        Self {
            version: 1,
            profiles: Vec::new(),
        }
    }
}

pub struct ProfileStore {
    root: PathBuf,
}

fn storage_error(error: impl std::fmt::Display) -> String {
    format!("AI_BROWSER_STORAGE: {error}")
}

pub fn validate_id(value: &str) -> Result<(), String> {
    let id = uuid::Uuid::parse_str(value)
        .map_err(|_| "AI_BROWSER_INVALID_ID: Invalid profile or bookmark ID.".to_string())?;
    if id.to_string() != value {
        return Err("AI_BROWSER_INVALID_ID: IDs must use canonical UUID format.".into());
    }
    Ok(())
}

fn bounded_text(value: &str, limit: usize, code: &str) -> Result<String, String> {
    let value = value.trim();
    if value.is_empty() || value.chars().count() > limit || value.chars().any(char::is_control) {
        return Err(format!(
            "{code}: Enter between 1 and {limit} characters without control characters."
        ));
    }
    Ok(value.to_string())
}

pub fn validate_name(value: &str) -> Result<String, String> {
    bounded_text(value, 80, "AI_BROWSER_INVALID_NAME")
}

pub fn validate_color(value: &str) -> Result<String, String> {
    if value.len() != 7
        || !value.starts_with('#')
        || !value.as_bytes()[1..].iter().all(u8::is_ascii_hexdigit)
    {
        return Err("AI_BROWSER_INVALID_COLOR: Choose a color in #RRGGBB format.".into());
    }
    Ok(value.to_ascii_lowercase())
}

pub fn validate_url(value: &str) -> Result<String, String> {
    let value = value.trim();
    let invalid = || {
        "AI_BROWSER_INVALID_URL: Use an HTTPS link on chatgpt.com without credentials or a port."
            .to_string()
    };
    if value.len() > 4096
        || value
            .chars()
            .any(|c| c.is_control() || c.is_whitespace() || c == '\\')
    {
        return Err(invalid());
    }
    let url = url::Url::parse(value).map_err(|_| invalid())?;
    // Url normalizes :443 away. Inspect the original authority to reject all explicit ports.
    let authority = value
        .split_once("://")
        .map(|(_, rest)| rest.split(['/', '?', '#']).next().unwrap_or(""))
        .ok_or_else(invalid)?;
    if url.scheme() != "https"
        || url.host_str() != Some("chatgpt.com")
        || !url.username().is_empty()
        || url.password().is_some()
        || url.port().is_some()
        || authority.contains([':', '@'])
    {
        return Err(invalid());
    }
    Ok(url.to_string())
}

fn linked(metadata: &fs::Metadata) -> bool {
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::fs::MetadataExt;
        metadata.file_attributes() & 0x400 != 0
    }
    #[cfg(not(target_os = "windows"))]
    {
        metadata.file_type().is_symlink()
    }
}

fn check_regular_file_if_present(path: &Path) -> Result<(), String> {
    match fs::symlink_metadata(path) {
        Ok(metadata) if linked(&metadata) || !metadata.is_file() => {
            Err(storage_error("A registry path is not a regular file."))
        }
        Ok(_) => Ok(()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(storage_error(error)),
    }
}

fn ensure_directory(path: &Path) -> Result<(), String> {
    match fs::symlink_metadata(path) {
        Ok(metadata) if linked(&metadata) || !metadata.is_dir() => {
            return Err(storage_error(
                "A managed profile directory is linked or is not a directory.",
            ))
        }
        Ok(_) => return Ok(()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        Err(error) => return Err(storage_error(error)),
    }
    fs::create_dir_all(path).map_err(storage_error)?;
    let metadata = fs::symlink_metadata(path).map_err(storage_error)?;
    if linked(&metadata) || !metadata.is_dir() {
        return Err(storage_error(
            "The managed directory could not be verified.",
        ));
    }
    Ok(())
}

impl ProfileStore {
    /// The caller supplies the application's local data root, never a frontend path.
    pub fn new(root: PathBuf) -> Self {
        Self { root }
    }

    fn lock_file(&self) -> Result<File, String> {
        ensure_directory(&self.root)?;
        let path = self.root.join("profiles.lock");
        check_regular_file_if_present(&path)?;
        let file = OpenOptions::new()
            .create(true)
            .truncate(false)
            .read(true)
            .write(true)
            .open(path)
            .map_err(storage_error)?;
        file.lock_exclusive().map_err(storage_error)?;
        Ok(file)
    }

    fn read(&self) -> Result<Registry, String> {
        let path = self.root.join("profiles.json");
        check_regular_file_if_present(&path)?;
        let file = match File::open(&path) {
            Ok(file) => file,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                return Ok(Registry::default())
            }
            Err(error) => return Err(storage_error(error)),
        };
        if file.metadata().map_err(storage_error)?.len() > MAX_REGISTRY_BYTES {
            return Err(storage_error("The profile registry is too large."));
        }
        let mut contents = Vec::new();
        file.take(MAX_REGISTRY_BYTES + 1)
            .read_to_end(&mut contents)
            .map_err(storage_error)?;
        if contents.len() as u64 > MAX_REGISTRY_BYTES {
            return Err(storage_error("The profile registry is too large."));
        }
        let registry: Registry = serde_json::from_slice(&contents).map_err(storage_error)?;
        if registry.version != 1 || registry.profiles.len() > MAX_PROFILES {
            return Err(storage_error(
                "Unsupported profile registry version or size.",
            ));
        }
        let mut ids = HashSet::new();
        for profile in &registry.profiles {
            validate_id(&profile.id)?;
            validate_name(&profile.name)?;
            validate_color(&profile.color)?;
            if !ids.insert(&profile.id) || profile.bookmarks.len() > MAX_BOOKMARKS {
                return Err(storage_error("Duplicate profiles or too many bookmarks."));
            }
            let mut bookmark_ids = HashSet::new();
            for bookmark in &profile.bookmarks {
                validate_id(&bookmark.id)?;
                bounded_text(&bookmark.title, 160, "AI_BROWSER_INVALID_TITLE")?;
                validate_url(&bookmark.url)?;
                if !bookmark_ids.insert(&bookmark.id) {
                    return Err(storage_error("Duplicate bookmark IDs."));
                }
            }
        }
        Ok(registry)
    }

    fn write(&self, registry: &Registry) -> Result<(), String> {
        let path = self.root.join("profiles.json");
        check_regular_file_if_present(&path)?;
        check_regular_file_if_present(&self.root.join("profiles.json.bak"))?;
        let contents = serde_json::to_string_pretty(registry).map_err(storage_error)?;
        if contents.len() as u64 > MAX_REGISTRY_BYTES {
            return Err(storage_error("The profile registry is too large."));
        }
        super::atomic_write::write_string_atomic(&path, &contents).map_err(storage_error)
    }

    fn mutate<T>(
        &self,
        change: impl FnOnce(&mut Registry) -> Result<T, String>,
    ) -> Result<T, String> {
        let _guard = REGISTRY_LOCK
            .lock()
            .map_err(|_| storage_error("The profile registry is busy."))?;
        let _file_lock = self.lock_file()?;
        let mut registry = self.read()?;
        let result = change(&mut registry)?;
        self.write(&registry)?;
        Ok(result)
    }

    pub fn list(&self) -> Result<Vec<BrowserProfile>, String> {
        let _guard = REGISTRY_LOCK
            .lock()
            .map_err(|_| storage_error("The profile registry is busy."))?;
        let _file_lock = self.lock_file()?;
        Ok(self.read()?.profiles)
    }

    pub fn get(&self, id: &str) -> Result<BrowserProfile, String> {
        validate_id(id)?;
        self.list()?
            .into_iter()
            .find(|profile| profile.id == id)
            .ok_or_else(not_found)
    }

    pub fn create(
        &self,
        name: &str,
        browser: BrowserKind,
        color: &str,
    ) -> Result<BrowserProfile, String> {
        let name = validate_name(name)?;
        let color = validate_color(color)?;
        self.mutate(|registry| {
            if registry.profiles.len() >= MAX_PROFILES {
                return Err("AI_BROWSER_LIMIT: The limit of 200 profiles has been reached.".into());
            }
            let profile = BrowserProfile {
                id: uuid::Uuid::new_v4().to_string(),
                name,
                browser,
                color,
                created_at: chrono::Utc::now().timestamp(),
                last_opened_at: None,
                archived: false,
                light_session_enabled: false,
                bookmarks: Vec::new(),
            };
            registry.profiles.push(profile.clone());
            Ok(profile)
        })
    }

    pub fn update(
        &self,
        id: &str,
        name: &str,
        color: &str,
        archived: bool,
    ) -> Result<BrowserProfile, String> {
        validate_id(id)?;
        let name = validate_name(name)?;
        let color = validate_color(color)?;
        self.mutate(|registry| {
            let profile = registry
                .profiles
                .iter_mut()
                .find(|profile| profile.id == id)
                .ok_or_else(not_found)?;
            profile.name = name;
            profile.color = color;
            profile.archived = archived;
            Ok(profile.clone())
        })
    }

    pub fn mark_opened(&self, id: &str) -> Result<(), String> {
        self.mutate(|registry| {
            let profile = registry
                .profiles
                .iter_mut()
                .find(|profile| profile.id == id)
                .ok_or_else(not_found)?;
            profile.last_opened_at = Some(chrono::Utc::now().timestamp());
            Ok(())
        })
    }

    pub fn set_light_session(&self, id: &str, enabled: bool) -> Result<(), String> {
        validate_id(id)?;
        self.mutate(|registry| {
            let profile = registry
                .profiles
                .iter_mut()
                .find(|profile| profile.id == id)
                .ok_or_else(not_found)?;
            profile.light_session_enabled = enabled;
            Ok(())
        })
    }

    /// WebView2 owns this separate persistent store. Do not copy cookies from the
    /// external Chrome/Edge directories or infer their authentication state.
    pub fn embedded_directory(&self, id: &str) -> Result<PathBuf, String> {
        validate_id(id)?;
        ensure_directory(&self.root)?;
        let parent = self.root.join("profiles");
        ensure_directory(&parent)?;
        let profile_root = parent.join(id);
        ensure_directory(&profile_root)?;
        let directory = profile_root.join("webview2");
        ensure_directory(&directory)?;
        Ok(directory)
    }

    pub fn save_bookmark(
        &self,
        id: &str,
        title: &str,
        url: &str,
    ) -> Result<BrowserProfile, String> {
        validate_id(id)?;
        let title = bounded_text(title, 160, "AI_BROWSER_INVALID_TITLE")?;
        let url = validate_url(url)?;
        self.mutate(|registry| {
            let profile = registry
                .profiles
                .iter_mut()
                .find(|profile| profile.id == id)
                .ok_or_else(not_found)?;
            if let Some(bookmark) = profile
                .bookmarks
                .iter_mut()
                .find(|bookmark| bookmark.url == url)
            {
                bookmark.title = title;
            } else {
                if profile.bookmarks.len() >= MAX_BOOKMARKS {
                    return Err("AI_BROWSER_LIMIT: The limit of 200 bookmarks per profile has been reached.".into());
                }
                profile.bookmarks.push(BrowserBookmark {
                    id: uuid::Uuid::new_v4().to_string(),
                    title,
                    url,
                });
            }
            Ok(profile.clone())
        })
    }

    pub fn remove_bookmark(&self, id: &str, bookmark_id: &str) -> Result<BrowserProfile, String> {
        validate_id(id)?;
        validate_id(bookmark_id)?;
        self.mutate(|registry| {
            let profile = registry
                .profiles
                .iter_mut()
                .find(|profile| profile.id == id)
                .ok_or_else(not_found)?;
            profile
                .bookmarks
                .retain(|bookmark| bookmark.id != bookmark_id);
            Ok(profile.clone())
        })
    }

    /// Browser kind is immutable; none of these path components comes from a display name.
    pub fn profile_directory(&self, profile: &BrowserProfile) -> Result<PathBuf, String> {
        validate_id(&profile.id)?;
        ensure_directory(&self.root)?;
        let parent = self.root.join("profiles");
        ensure_directory(&parent)?;
        let profile_root = parent.join(&profile.id);
        ensure_directory(&profile_root)?;
        let directory = profile_root.join(profile.browser.directory_name());
        ensure_directory(&directory)?;
        Ok(directory)
    }
}

fn not_found() -> String {
    "AI_BROWSER_PROFILE_NOT_FOUND: This browser profile no longer exists.".into()
}

#[cfg(test)]
#[path = "ai_browser_profiles_tests.rs"]
mod tests;
