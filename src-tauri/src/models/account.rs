use super::{quota::QuotaData, token::TokenData};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Account {
    pub id: String,
    pub email: String,
    pub name: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tags: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub notes: Option<String>,
    /// Base32 2FA secret, stored only in the local account file
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub two_factor_secret: Option<String>,
    /// Sign-in password, stored only in the local account file
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub account_password: Option<String>,
    /// Phone number, stored only in the local account file
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub phone_number: Option<String>,
    /// Mail lookup address, stored only in the local account file
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mail_url: Option<String>,
    /// Recovery email, stored only in the local account file
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub aux_email: Option<String>,
    /// Card that only holds an email and notes and still waits for OAuth.
    #[serde(default)]
    pub pending_oauth: bool,
    pub token: TokenData,
    pub quota: Option<QuotaData>,
    /// Disabled accounts are ignored by the proxy token pool (e.g. revoked refresh_token -> invalid_grant).
    #[serde(default)]
    pub disabled: bool,
    /// Optional human-readable reason for disabling.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub disabled_reason: Option<String>,
    /// Unix timestamp when the account was disabled.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub disabled_at: Option<i64>,
    /// Models disabled by quota protection
    #[serde(default, skip_serializing_if = "HashSet::is_empty")]
    pub protected_models: HashSet<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub quota_error: Option<QuotaErrorInfo>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub usage_updated_at: Option<i64>,
    pub created_at: i64,
    pub last_used: i64,
    /// Last successful credential switch; absent for historical/imported accounts.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_switched_at: Option<i64>,
    /// Changes when a removed account is imported again or restored.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) storage_generation: Option<String>,
    /// Own proxy of the Antigravity account; empty follows the global proxy.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub egress_proxy_url: Option<String>,
}

impl Account {
    pub fn new(id: String, email: String, token: TokenData) -> Self {
        let now = chrono::Utc::now().timestamp();
        Self {
        last_switched_at: None,
            egress_proxy_url: None,
            id,
            email,
            name: None,
            tags: Vec::new(),
            notes: None,
            two_factor_secret: None,
            account_password: None,
            phone_number: None,
            mail_url: None,
            aux_email: None,
            pending_oauth: false,
            token,
            quota: None,
            disabled: false,
            disabled_reason: None,
            disabled_at: None,
            protected_models: HashSet::new(),
            quota_error: None,
            usage_updated_at: None,
            created_at: now,
            last_used: now,
            storage_generation: Some(uuid::Uuid::new_v4().to_string()),
        }
    }

    pub fn update_last_used(&mut self) {
        self.last_used = chrono::Utc::now().timestamp();
    }

    pub fn update_quota(&mut self, mut quota: QuotaData) {
        let is_known_tier = |tier: &String| {
            let tier = tier.trim();
            !tier.is_empty() && !tier.eq_ignore_ascii_case("unknown")
        };
        quota.subscription_tier = quota.subscription_tier.filter(is_known_tier).or_else(|| {
            self.quota
                .as_ref()?
                .subscription_tier
                .clone()
                .filter(is_known_tier)
        });
        self.quota = Some(quota);
    }

    /// Disabled because the token is invalid (invalid_grant); a successful refresh lifts it
    pub fn is_invalid_grant_disabled(&self) -> bool {
        self.disabled
            && self
                .disabled_reason
                .as_deref()
                .is_some_and(|r| r.starts_with("invalid_grant"))
    }

    /// Resets all three disabled fields together
    pub fn clear_disabled(&mut self) {
        self.disabled = false;
        self.disabled_reason = None;
        self.disabled_at = None;
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QuotaErrorInfo {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub code: Option<u16>,
    pub message: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub validation_url: Option<String>,
    pub timestamp: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AccountIndex {
    pub version: String,
    pub accounts: Vec<AccountSummary>,
    pub current_account_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AccountSummary {
    pub id: String,
    pub email: String,
    pub name: Option<String>,
    pub created_at: i64,
    pub last_used: i64,
}

impl AccountIndex {
    pub fn new() -> Self {
        Self {
            version: "2.0".to_string(),
            accounts: Vec::new(),
            current_account_id: None,
        }
    }
}

impl Default for AccountIndex {
    fn default() -> Self {
        Self::new()
    }
}
