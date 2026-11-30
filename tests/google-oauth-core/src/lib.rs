//! Real desktop/core Google OAuth source tests, without the desktop GUI graph.
#![allow(dead_code)]

pub mod models;
pub mod modules;

pub mod utils {
    pub mod http {
        pub fn create_client(seconds: u64) -> reqwest::Client {
            reqwest::Client::builder().no_proxy()
                .timeout(std::time::Duration::from_secs(seconds)).build().unwrap()
        }

        pub fn create_client_with_proxy(seconds: u64, _proxy: Option<&str>) -> Result<reqwest::Client, String> {
            Ok(create_client(seconds))
        }
    }
}
