use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TokenData {
    pub access_token: String,
    pub refresh_token: String,
    pub expires_in: i64,
    pub expiry_timestamp: i64,
    pub token_type: String,
    pub email: Option<String>,
    /// Google Cloud project id that identifies API requests
    #[serde(skip_serializing_if = "Option::is_none")]
    pub project_id: Option<String>,
    /// Same CloudCode host choice as the Antigravity IDE: GCP ToS accounts use prod
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub is_gcp_tos: Option<bool>,
    /// OAuth client that obtained or refreshed the current token.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub oauth_client_key: Option<String>,
    /// ID token returned by OAuth, written to the local sign-in of the Antigravity IDE.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id_token: Option<String>,
    /// Scopes really granted by the last token exchange or refresh, separated by spaces.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub granted_scopes: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub session_id: Option<String>,
}

impl TokenData {
    pub fn new(
        access_token: String,
        refresh_token: String,
        expires_in: i64,
        email: Option<String>,
        project_id: Option<String>,
        session_id: Option<String>,
    ) -> Self {
        let expiry_timestamp = chrono::Utc::now().timestamp() + expires_in;
        Self {
            access_token,
            refresh_token,
            expires_in,
            expiry_timestamp,
            token_type: "Bearer".to_string(),
            email,
            project_id,
            is_gcp_tos: None,
            oauth_client_key: None,
            id_token: None,
            granted_scopes: None,
            session_id,
        }
    }

    pub fn with_oauth_metadata(
        mut self,
        oauth_client_key: Option<String>,
        id_token: Option<String>,
    ) -> Self {
        self.oauth_client_key = oauth_client_key;
        self.id_token = id_token;
        self
    }

    pub fn with_granted_scopes(mut self, granted_scopes: Option<String>) -> Self {
        self.granted_scopes = granted_scopes
            .map(|value| value.trim().to_string())
            .filter(|value| !value.is_empty());
        self
    }

    pub fn lacks_aicode_scope(&self) -> bool {
        crate::modules::oauth::scope_lacks_aicode(self.granted_scopes.as_deref())
    }
}
