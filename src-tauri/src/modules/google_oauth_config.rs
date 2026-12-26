//! DNMINH owns its Google OAuth registration. Credentials are supplied by the
//! product owner at runtime and are never inherited from an upstream app.
use sha2::{Digest, Sha256};

pub const CLIENT_ID_ENV: &str = "DNMINH_GOOGLE_OAUTH_CLIENT_ID";
pub const CLIENT_SECRET_ENV: &str = "DNMINH_GOOGLE_OAUTH_CLIENT_SECRET";

pub struct GoogleOAuthClient {
    pub client_id: String,
    pub client_secret: Option<String>,
}

impl std::fmt::Debug for GoogleOAuthClient {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("GoogleOAuthClient")
            .field("client_id", &"<configured>")
            .field(
                "client_secret",
                &self.client_secret.as_ref().map(|_| "<configured>"),
            )
            .finish()
    }
}

impl GoogleOAuthClient {
    pub fn from_environment() -> Result<Self, String> {
        Self::from_lookup(|name| std::env::var(name).ok())
    }

    fn from_lookup(mut lookup: impl FnMut(&str) -> Option<String>) -> Result<Self, String> {
        Self::from_values(
            lookup(CLIENT_ID_ENV).as_deref(),
            lookup(CLIENT_SECRET_ENV).as_deref(),
        )
    }

    pub fn from_values(
        client_id: Option<&str>,
        client_secret: Option<&str>,
    ) -> Result<Self, String> {
        let client_id = client_id.map(str::trim).filter(|value| !value.is_empty())
            .ok_or_else(|| format!("DNMINH_GOOGLE_OAUTH_NOT_CONFIGURED: Configure {CLIENT_ID_ENV} with your own Google Desktop-app OAuth client before using this Google integration."))?;
        if client_id.len() > 512
            || !client_id
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.'))
        {
            return Err(format!(
                "DNMINH_GOOGLE_OAUTH_INVALID_CONFIG: {CLIENT_ID_ENV} has an invalid format."
            ));
        }
        let client_secret = client_secret
            .map(str::trim)
            .filter(|value| !value.is_empty());
        if client_secret.is_some_and(|value| {
            value.len() > 4096
                || value
                    .chars()
                    .any(|character| character.is_control() || character.is_whitespace())
        }) {
            return Err(format!(
                "DNMINH_GOOGLE_OAUTH_INVALID_CONFIG: {CLIENT_SECRET_ENV} has an invalid format."
            ));
        }
        Ok(Self {
            client_id: client_id.into(),
            client_secret: client_secret.map(str::to_owned),
        })
    }

    pub fn client_key(&self) -> String {
        // Public client identity only; changing its secret does not change the OAuth audience.
        format!(
            "dnminh_google:{:x}",
            Sha256::digest(self.client_id.as_bytes())
        )
    }

    pub fn into_config(self, preferred: Option<&str>) -> Result<(String, String, String), String> {
        let key = self.client_key();
        if preferred
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .is_some_and(|value| value != key)
        {
            return Err("DNMINH_GOOGLE_OAUTH_REAUTHORIZE: This Google account was authorized for another OAuth client. Sign in again with the configured DNMINH Google client; existing refresh tokens cannot be moved between clients.".into());
        }
        Ok((self.client_id, self.client_secret.unwrap_or_default(), key))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_configuration_is_an_explicit_error_without_echoing_values() {
        let error = GoogleOAuthClient::from_lookup(|_| None).unwrap_err();
        assert!(error.contains("DNMINH_GOOGLE_OAUTH_NOT_CONFIGURED"));
        assert!(error.contains(CLIENT_ID_ENV));
        let error =
            GoogleOAuthClient::from_values(None, Some("synthetic-only-secret")).unwrap_err();
        assert!(!error.contains("synthetic-only-secret"));
    }

    #[test]
    fn runtime_lookup_accepts_custom_id_and_optional_installed_app_secret() {
        let client = GoogleOAuthClient::from_lookup(|name| match name {
            CLIENT_ID_ENV => Some("  dnminh-test-client.apps.invalid  ".into()),
            CLIENT_SECRET_ENV => Some("synthetic-only-secret".into()),
            _ => None,
        })
        .unwrap();
        assert_eq!(client.client_id, "dnminh-test-client.apps.invalid");
        assert_eq!(
            client.client_secret.as_deref(),
            Some("synthetic-only-secret")
        );
        let debug = format!("{client:?}");
        assert!(!debug.contains("synthetic-only-secret"));
        assert!(!debug.contains("dnminh-test-client.apps.invalid"));
        assert!(
            GoogleOAuthClient::from_values(Some("test-public-client"), None)
                .unwrap()
                .client_secret
                .is_none()
        );
        assert!(
            GoogleOAuthClient::from_values(Some("test-public-client"), Some("  "))
                .unwrap()
                .client_secret
                .is_none()
        );
    }

    #[test]
    fn client_changes_require_reauthorization_and_never_echo_credentials() {
        let old_key = GoogleOAuthClient::from_values(Some("test-client-one"), None)
            .unwrap()
            .client_key();
        let client =
            GoogleOAuthClient::from_values(Some("test-client-two"), Some("synthetic-only-secret"))
                .unwrap();
        let error = client.into_config(Some(&old_key)).unwrap_err();
        assert!(error.contains("DNMINH_GOOGLE_OAUTH_REAUTHORIZE"));
        assert!(!error.contains("synthetic-only-secret"));
        assert!(GoogleOAuthClient::from_values(Some("test-client"), None)
            .unwrap()
            .into_config(Some("antigravity_enterprise"))
            .is_err());
        let client = GoogleOAuthClient::from_values(
            Some("test-client-one"),
            Some("rotated-synthetic-secret"),
        )
        .unwrap();
        assert_eq!(client.into_config(Some(&old_key)).unwrap().2, old_key);
    }

    #[test]
    fn malformed_values_are_rejected_without_exposing_them() {
        let invalid_id = "invalid id with a token";
        assert!(!GoogleOAuthClient::from_values(Some(invalid_id), None)
            .unwrap_err()
            .contains(invalid_id));
        let invalid_secret = "synthetic\nsecret";
        assert!(
            !GoogleOAuthClient::from_values(Some("test-client"), Some(invalid_secret))
                .unwrap_err()
                .contains(invalid_secret)
        );
    }
}
