use serde::{Deserialize, Serialize};

#[path = "antigravity_quota_summary.rs"]
mod antigravity_quota_summary;
pub use antigravity_quota_summary::{QuotaSummaryGroup, QuotaSummaryWindow};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModelQuota {
    pub name: String,
    #[serde(default)]
    pub display_name: Option<String>,
    pub percentage: i32, // percent left, 0-100
    pub reset_time: String,
    /// Exact exhaustion from the quota summary, before integer rounding.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub summary_exhausted: Option<bool>,
}

/// AI credits from loadCodeAssist paidTier.availableCredits
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreditInfo {
    pub credit_type: String,
    #[serde(default)]
    pub credit_amount: Option<String>,
    #[serde(default)]
    pub minimum_credit_amount_for_usage: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QuotaData {
    pub models: Vec<ModelQuota>,
    pub last_updated: i64,
    /// Window summary failed; model-level data may still be current.
    #[serde(default)]
    pub quota_summary_stale: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub quota_summary_updated_at: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub quota_summary_groups: Option<Vec<QuotaSummaryGroup>>,
    #[serde(default)]
    pub is_forbidden: bool,
    #[serde(default)]
    pub subscription_tier: Option<String>,
    /// AI credits, usually only on paid accounts
    #[serde(default)]
    pub credits: Vec<CreditInfo>,
    /// Tier id such as free-tier or g1-pro-tier
    #[serde(default)]
    pub tier_id: Option<String>,
    /// Whether the account uses the GCP terms of service
    #[serde(default)]
    pub is_gcp_tos: Option<bool>,
    #[serde(default)]
    pub project_id: Option<String>,
}

impl QuotaData {
    pub fn new() -> Self {
        Self {
            models: Vec::new(),
            last_updated: chrono::Utc::now().timestamp(),
            quota_summary_stale: false,
            quota_summary_updated_at: None,
            quota_summary_groups: None,
            is_forbidden: false,
            subscription_tier: None,
            credits: Vec::new(),
            tier_id: None,
            is_gcp_tos: None,
            project_id: None,
        }
    }

    pub fn add_model(
        &mut self,
        name: String,
        display_name: Option<String>,
        percentage: i32,
        reset_time: String,
    ) {
        self.models.push(ModelQuota {
            name,
            display_name,
            percentage,
            reset_time,
            summary_exhausted: None,
        });
    }
}

impl Default for QuotaData {
    fn default() -> Self {
        Self::new()
    }
}
