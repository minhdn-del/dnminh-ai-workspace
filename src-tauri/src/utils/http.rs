use reqwest::Client;

pub fn create_client(timeout_secs: u64) -> Client {
    Client::builder()
        .timeout(std::time::Duration::from_secs(timeout_secs))
        .build()
        .unwrap_or_else(|_| Client::new())
}

/// HTTP client with an account proxy; with one configured, never fall back to a direct connection.
pub fn create_client_with_proxy(
    timeout_secs: u64,
    proxy_url: Option<&str>,
) -> Result<Client, String> {
    let Some(proxy_url) = proxy_url.map(str::trim).filter(|value| !value.is_empty()) else {
        return Ok(create_client(timeout_secs));
    };
    let proxy = reqwest::Proxy::all(proxy_url)
        .map_err(|error| format!("Địa chỉ proxy riêng của tài khoản không hợp lệ: {}", error))?;
    Client::builder()
        .timeout(std::time::Duration::from_secs(timeout_secs))
        .no_proxy()
        .proxy(proxy)
        .build()
        .map_err(|error| format!("Không tạo được kết nối HTTP qua proxy: {}", error))
}
