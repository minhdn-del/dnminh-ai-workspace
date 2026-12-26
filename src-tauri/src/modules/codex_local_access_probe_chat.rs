// Codex Local Access：Gateway probes, chat dialogs and streaming test adapters。
// 通过 include! 保持原 modules::codex_local_access 作用域和私有调用关系。
#[derive(Debug, Clone)]
struct LocalAccessGatewayProbeFailure {
    status: Option<u16>,
    message: String,
    detail: Option<String>,
    gateway_output: Option<String>,
}

fn truncate_diagnostic_text(value: &str, max_chars: usize) -> String {
    let count = value.chars().count();
    if count <= max_chars {
        return value.to_string();
    }
    let mut result = value.chars().take(max_chars).collect::<String>();
    result.push_str("...");
    result
}

fn clean_diagnostic_text(value: impl Into<String>) -> Option<String> {
    let text = value.into().trim().to_string();
    if text.is_empty() {
        None
    } else {
        Some(truncate_diagnostic_text(&text, 4000))
    }
}

fn extract_gateway_error_message(body: &str) -> String {
    let trimmed = body.trim();
    if trimmed.is_empty() {
        return "Gateway không trả về nội dung lỗi".to_string();
    }

    if let Ok(value) = serde_json::from_str::<Value>(trimmed) {
        if let Some(message) = value.get("error").and_then(Value::as_str) {
            return message.to_string();
        }
        if let Some(message) = value
            .get("error")
            .and_then(|item| item.get("message"))
            .and_then(Value::as_str)
        {
            return message.to_string();
        }
        if let Some(message) = value.get("message").and_then(Value::as_str) {
            return message.to_string();
        }
    }

    truncate_diagnostic_text(trimmed, 800)
}

fn build_failure_result(failure: CodexLocalAccessTestFailure) -> CodexLocalAccessTestResult {
    CodexLocalAccessTestResult {
        model_id: failure.model_id.clone(),
        latency_ms: None,
        output: None,
        failure: Some(failure),
    }
}

fn local_access_test_failure(
    title: impl Into<String>,
    stage: impl Into<String>,
    cause: impl Into<String>,
    suggestion: impl Into<String>,
    model_id: Option<String>,
) -> CodexLocalAccessTestFailure {
    CodexLocalAccessTestFailure {
        title: title.into(),
        stage: stage.into(),
        cause: cause.into(),
        suggestion: suggestion.into(),
        status: None,
        model_id,
        detail: None,
        gateway_output: None,
    }
}

fn emit_chat_test_stream_event(app: &AppHandle, session_id: &str, payload: Value) {
    let mut event = Map::new();
    event.insert(
        "sessionId".to_string(),
        Value::String(session_id.to_string()),
    );
    if let Value::Object(payload) = payload {
        for (key, value) in payload {
            event.insert(key, value);
        }
    }
    let _ = app.emit(
        CODEX_LOCAL_ACCESS_CHAT_TEST_STREAM_EVENT,
        Value::Object(event),
    );
}

async fn run_local_access_test_dialog(
    base_url: &str,
    api_key: &str,
    model_id: &str,
) -> Result<(u64, String), LocalAccessGatewayProbeFailure> {
    run_local_access_chat_dialog(
        base_url,
        api_key,
        model_id,
        vec![CodexLocalAccessChatMessage {
            role: "user".to_string(),
            content: "Reply with exactly: pong".to_string(),
        }],
    )
    .await
}

async fn run_local_access_chat_stream_dialog(
    app: &AppHandle,
    session_id: &str,
    base_url: &str,
    api_key: &str,
    model_id: &str,
    messages: Vec<CodexLocalAccessChatMessage>,
) -> Result<(), LocalAccessGatewayProbeFailure> {
    let url = local_access_chat_completions_url(base_url);
    let client = match build_localhost_http_client(Duration::from_secs(90), "thử trò chuyện trực tiếp qua API trên máy")
    {
        Ok(client) => client,
        Err(error) => {
            return Err(LocalAccessGatewayProbeFailure {
                status: None,
                message: format!("Không tạo được kết nối thử trò chuyện trực tiếp qua API trên máy: {}", error),
                detail: Some(error.to_string()),
                gateway_output: None,
            });
        }
    };

    let body = json!({
        "model": model_id,
        "stream": true,
        "messages": messages
            .into_iter()
            .map(|message| {
                json!({
                    "role": message.role,
                    "content": message.content,
                })
            })
            .collect::<Vec<_>>(),
        "max_tokens": 1024
    });
    let started_at = Instant::now();
    let response = match client
        .post(&url)
        .header(AUTHORIZATION, format!("Bearer {}", api_key.trim()))
        .header(CONTENT_TYPE, "application/json")
        .header(ACCEPT, "text/event-stream")
        // The dialog sends an ordinary text probe. Keep hosted image generation
        // available on the API Service, but do not advertise it to an upstream
        // provider group that may not have image capability enabled.
        .header(
            CODEX_LOCAL_ACCESS_DISABLE_HOSTED_IMAGE_GENERATION_HEADER,
            CODEX_LOCAL_ACCESS_DISABLE_HOSTED_IMAGE_GENERATION_HEADER_VALUE,
        )
        .json(&body)
        .send()
        .await
    {
        Ok(response) => response,
        Err(error) => {
            return Err(LocalAccessGatewayProbeFailure {
                status: error.status().map(|status| status.as_u16()),
                message: format!("Không kết nối được Dịch vụ API trên máy {}: {}", url, error),
                detail: Some(error.to_string()),
                gateway_output: None,
            });
        }
    };

    let status = response.status();
    if !status.is_success() {
        let body_text = match response.text().await {
            Ok(text) => text,
            Err(error) => {
                return Err(LocalAccessGatewayProbeFailure {
                    status: Some(status.as_u16()),
                    message: format!("Không đọc được phản hồi trò chuyện của API trên máy: {}", error),
                    detail: Some(error.to_string()),
                    gateway_output: None,
                });
            }
        };
        return Err(LocalAccessGatewayProbeFailure {
            status: Some(status.as_u16()),
            message: extract_gateway_error_message(&body_text),
            detail: clean_diagnostic_text(body_text.clone()),
            gateway_output: clean_diagnostic_text(format!(
                "HTTP {}\n{}",
                status.as_u16(),
                body_text
            )),
        });
    }

    let mut stream = response.bytes_stream();
    let mut buffer = String::new();
    while let Some(chunk_result) = stream.next().await {
        let chunk = match chunk_result {
            Ok(chunk) => chunk,
            Err(error) => {
                return Err(LocalAccessGatewayProbeFailure {
                    status: Some(status.as_u16()),
                    message: format!("Không đọc được phản hồi trực tiếp của API trên máy: {}", error),
                    detail: Some(error.to_string()),
                    gateway_output: None,
                });
            }
        };
        buffer.push_str(&String::from_utf8_lossy(&chunk).replace("\r\n", "\n"));

        while let Some(index) = buffer.find("\n\n") {
            let frame = buffer[..index].to_string();
            buffer = buffer[index + 2..].to_string();
            if handle_local_access_chat_stream_frame(app, session_id, &frame) {
                emit_chat_test_stream_event(
                    app,
                    session_id,
                    json!({
                        "type": "done",
                        "modelId": model_id,
                        "latencyMs": started_at.elapsed().as_millis().min(u128::from(u64::MAX)) as u64,
                    }),
                );
                return Ok(());
            }
        }
    }

    if !buffer.trim().is_empty() && handle_local_access_chat_stream_frame(app, session_id, &buffer)
    {
        emit_chat_test_stream_event(
            app,
            session_id,
            json!({
                "type": "done",
                "modelId": model_id,
                "latencyMs": started_at.elapsed().as_millis().min(u128::from(u64::MAX)) as u64,
            }),
        );
        return Ok(());
    }

    emit_chat_test_stream_event(
        app,
        session_id,
        json!({
            "type": "done",
            "modelId": model_id,
            "latencyMs": started_at.elapsed().as_millis().min(u128::from(u64::MAX)) as u64,
        }),
    );
    Ok(())
}

fn handle_local_access_chat_stream_frame(app: &AppHandle, session_id: &str, frame: &str) -> bool {
    let data = frame
        .lines()
        .filter_map(|line| line.strip_prefix("data:"))
        .map(str::trim_start)
        .collect::<Vec<_>>()
        .join("\n");
    let data = data.trim();
    if data.is_empty() {
        return false;
    }
    if data == "[DONE]" {
        return true;
    }

    if let Ok(value) = serde_json::from_str::<Value>(data) {
        let delta = value
            .get("choices")
            .and_then(Value::as_array)
            .and_then(|choices| choices.first())
            .and_then(|choice| choice.get("delta"));
        if let Some(content) = delta
            .and_then(|delta| delta.get("content"))
            .and_then(Value::as_str)
            .filter(|value| !value.is_empty())
        {
            emit_chat_test_stream_event(
                app,
                session_id,
                json!({
                    "type": "delta",
                    "content": content,
                }),
            );
        }
        if let Some(reasoning) = delta
            .and_then(|delta| delta.get("reasoning_content"))
            .and_then(Value::as_str)
            .filter(|value| !value.is_empty())
        {
            emit_chat_test_stream_event(
                app,
                session_id,
                json!({
                    "type": "delta",
                    "reasoning": reasoning,
                }),
            );
        }
    }
    false
}

async fn run_local_access_chat_dialog(
    base_url: &str,
    api_key: &str,
    model_id: &str,
    messages: Vec<CodexLocalAccessChatMessage>,
) -> Result<(u64, String), LocalAccessGatewayProbeFailure> {
    let url = local_access_chat_completions_url(base_url);
    let client = match build_localhost_http_client(Duration::from_secs(90), "thử trò chuyện qua API trên máy")
    {
        Ok(client) => client,
        Err(error) => {
            return Err(LocalAccessGatewayProbeFailure {
                status: None,
                message: format!("Không tạo được kết nối thử trò chuyện qua API trên máy: {}", error),
                detail: Some(error.to_string()),
                gateway_output: None,
            });
        }
    };

    let body = json!({
        "model": model_id,
        "stream": false,
        "messages": messages
            .into_iter()
            .map(|message| {
                json!({
                    "role": message.role,
                    "content": message.content,
                })
            })
            .collect::<Vec<_>>(),
        "max_tokens": 1024
    });
    let started_at = Instant::now();
    let response = match client
        .post(&url)
        .header(AUTHORIZATION, format!("Bearer {}", api_key.trim()))
        .header(CONTENT_TYPE, "application/json")
        .header(ACCEPT, "application/json")
        // The dialog sends an ordinary text probe. Keep hosted image generation
        // available on the API Service, but do not advertise it to an upstream
        // provider group that may not have image capability enabled.
        .header(
            CODEX_LOCAL_ACCESS_DISABLE_HOSTED_IMAGE_GENERATION_HEADER,
            CODEX_LOCAL_ACCESS_DISABLE_HOSTED_IMAGE_GENERATION_HEADER_VALUE,
        )
        .json(&body)
        .send()
        .await
    {
        Ok(response) => response,
        Err(error) => {
            return Err(LocalAccessGatewayProbeFailure {
                status: error.status().map(|status| status.as_u16()),
                message: format!("Không kết nối được Dịch vụ API trên máy {}: {}", url, error),
                detail: Some(error.to_string()),
                gateway_output: None,
            });
        }
    };
    let latency_ms = started_at.elapsed().as_millis().min(u128::from(u64::MAX)) as u64;

    let status = response.status();
    let body_text = match response.text().await {
        Ok(text) => text,
        Err(error) => {
            return Err(LocalAccessGatewayProbeFailure {
                status: Some(status.as_u16()),
                message: format!("Không đọc được phản hồi trò chuyện của API trên máy: {}", error),
                detail: Some(error.to_string()),
                gateway_output: None,
            });
        }
    };

    if status.is_success() {
        return Ok((
            latency_ms,
            extract_chat_completion_output(&body_text)
                .unwrap_or_else(|| truncate_diagnostic_text(body_text.trim(), 4000)),
        ));
    }

    Err(LocalAccessGatewayProbeFailure {
        status: Some(status.as_u16()),
        message: extract_gateway_error_message(&body_text),
        detail: clean_diagnostic_text(body_text.clone()),
        gateway_output: clean_diagnostic_text(format!("HTTP {}\n{}", status.as_u16(), body_text)),
    })
}

fn local_access_chat_completions_url(base_url: &str) -> String {
    let trimmed = base_url.trim_end_matches('/');
    if trimmed.ends_with("/v1") {
        format!("{}/chat/completions", trimmed)
    } else {
        format!("{}{}", trimmed, CHAT_COMPLETIONS_PATH)
    }
}

fn is_local_access_image_test_model(collection: &CodexLocalAccessCollection, model: &str) -> bool {
    let model = collection.model_aliases.iter()
        .find(|alias| alias.alias.eq_ignore_ascii_case(model))
        .map_or(model, |alias| alias.source_model.as_str());
    is_gpt_image_generation_model(model)
        || std::iter::once(&collection.image_generation_model)
            .chain(&collection.image_generation_models)
            .chain(collection.image_generation_account_models.values())
            .any(|id| id.eq_ignore_ascii_case(model))
}

#[cfg(test)]
mod image_test_dialog_tests {
    use super::*;
    use axum::{extract::Json, http::HeaderMap, response::IntoResponse, routing::post, Router};

    #[test]
    fn image_test_dialog_recognizes_configured_sources_and_aliases() {
        let collection: CodexLocalAccessCollection = serde_json::from_value(json!({
            "enabled":true,"port":1455,"apiKey":"fixture","accountIds":[],
            "createdAt":0,"updatedAt":0,
            "imageGenerationModel":"custom-image",
            "imageGenerationAccountModels":{"source":"custom-image-high"},
            "modelAliases":[{"alias":"preview-image","sourceModel":"custom-image"}]
        })).unwrap();
        for model in ["gpt-image-2", "custom-image", "custom-image-high", "preview-image"] {
            assert!(is_local_access_image_test_model(&collection, model), "{model}");
        }
        assert!(!is_local_access_image_test_model(&collection, "gpt-5.6-luna"));
    }

    #[tokio::test]
    async fn image_test_dialog_uses_images_endpoint_and_preserves_key_denial() {
        const IMAGE: &str = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR4nGP4z8DwHwAFAAH/iZk9HQAAAABJRU5ErkJggg==";
        let app = Router::new().route("/v1/images/generations", post(
            |headers: HeaderMap, Json(body): Json<Value>| async move {
                assert_eq!(body, json!({"model":"gpt-image-2.6","prompt":"draw","response_format":"b64_json"}));
                if headers.get(AUTHORIZATION).is_some_and(|key| key == "Bearer allowed") {
                    return Json(json!({"data":[{"b64_json":IMAGE}]})).into_response();
                }
                (StatusCode::FORBIDDEN, Json(json!({"error":{"message":"Model is not allowed for this API key"}}))).into_response()
            }
        ));
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let server = tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
        let (_, image) = run_local_access_image_test(
            &format!("http://{addr}/v1/"), "allowed", "gpt-image-2.6", "draw",
            Duration::from_secs(2),
        ).await.unwrap();
        assert_eq!(image, format!("data:image/png;base64,{IMAGE}"));
        let denied = run_local_access_image_test(
            &format!("http://{addr}"), "denied", "gpt-image-2.6", "draw",
            Duration::from_secs(2),
        ).await.unwrap_err();
        assert_eq!(denied.status, Some(403));
        assert_eq!(denied.message, "Model is not allowed for this API key");
        server.abort();
    }
}

async fn run_local_access_image_test(
    base_url: &str,
    api_key: &str,
    model: &str,
    prompt: &str,
    timeout: Duration,
) -> Result<(u64, String), LocalAccessGatewayProbeFailure> {
    let network_failure = |error: reqwest::Error| LocalAccessGatewayProbeFailure {
        status: error.status().map(|status| status.as_u16()),
        message: error.to_string(),
        detail: None,
        gateway_output: None,
    };
    let base = base_url.trim_end_matches('/');
    let prefix = if base.ends_with("/v1") { "" } else { "/v1" };
    let client = build_localhost_http_client(timeout, "Images API")
        .map_err(|message| LocalAccessGatewayProbeFailure {
            status: None,
            message,
            detail: None,
            gateway_output: None,
        })?;
    let started = Instant::now();
    let response = client
        .post(format!("{base}{prefix}/images/generations"))
        .bearer_auth(api_key.trim())
        .json(&json!({"model":model,"prompt":prompt,"response_format":"b64_json"}))
        .send()
        .await
        .map_err(network_failure)?;
    let status = response.status();
    if !status.is_success() {
        let body = response.text().await.map_err(network_failure)?;
        return Err(LocalAccessGatewayProbeFailure {
            status: Some(status.as_u16()),
            message: extract_gateway_error_message(&body),
            detail: None,
            gateway_output: clean_diagnostic_text(body),
        });
    }
    let body: Value = response.json().await.map_err(network_failure)?;
    let image = body["data"].as_array().and_then(|items| {
        items.iter().find_map(|item| {
            let encoded = item["b64_json"].as_str()?;
            let prefix = encoded.get(..16)?;
            let bytes = general_purpose::STANDARD.decode(prefix).ok()?;
            let mime = detect_image_mime_type(&bytes, "");
            (mime != "application/octet-stream").then(|| format!("data:{mime};base64,{encoded}"))
        })
    });
    image.map(|url| (started.elapsed().as_millis() as u64, url))
        .ok_or_else(|| LocalAccessGatewayProbeFailure {
            status: Some(502),
            message: crate::modules::i18n::translate(
                &crate::modules::config::get_user_config().language,
                "codex.localAccess.testChatEmptyResponse",
                &[],
            ),
            detail: None,
            gateway_output: None,
        })
}

fn extract_chat_completion_output(body: &str) -> Option<String> {
    let value = serde_json::from_str::<Value>(body).ok()?;
    let message = value
        .get("choices")
        .and_then(Value::as_array)
        .and_then(|choices| choices.first())
        .and_then(|choice| choice.get("message"));
    if let Some(content) = message.and_then(|message| message.get("content")) {
        if let Some(text) = content
            .as_str()
            .map(str::trim)
            .filter(|text| !text.is_empty())
        {
            return Some(text.to_string());
        }
        if let Some(parts) = content.as_array() {
            let text = parts
                .iter()
                .filter_map(|part| {
                    part.get("text")
                        .or_else(|| part.get("content"))
                        .and_then(Value::as_str)
                })
                .collect::<Vec<_>>()
                .join("");
            let text = text.trim();
            if !text.is_empty() {
                return Some(text.to_string());
            }
        }
    }
    value
        .get("choices")
        .and_then(Value::as_array)
        .and_then(|choices| choices.first())
        .and_then(|choice| choice.get("text"))
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|text| !text.is_empty())
        .map(ToOwned::to_owned)
        .or_else(|| {
            value
                .get("output_text")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|text| !text.is_empty())
                .map(ToOwned::to_owned)
        })
}

fn is_quota_or_rate_limit_message(status: Option<u16>, message: &str) -> bool {
    let lower = message.to_ascii_lowercase();
    matches!(status, Some(429))
        || lower.contains("usage_limit_reached")
        || lower.contains("limit reached")
        || lower.contains("rate limit")
        || lower.contains("quota")
        || lower.contains("cooldown")
        || lower.contains("hạn mức")
        || lower.contains("giới hạn lượt gọi")
}

fn is_image_generation_capability_message(status: Option<u16>, message: &str) -> bool {
    if !matches!(status, Some(400 | 403 | 422)) {
        return false;
    }
    let lower = message.to_ascii_lowercase();
    lower.contains("image_generation_not_enabled")
        || lower.contains("image generation is not enabled")
        || lower.contains("image_generation is not enabled")
        || (lower.contains("image_generation") && lower.contains("not enabled"))
}

fn classify_gateway_probe_failure(
    model_id: &str,
    probe_failure: LocalAccessGatewayProbeFailure,
) -> CodexLocalAccessTestFailure {
    let status = probe_failure.status;
    let message = probe_failure.message.trim();
    let lower = message.to_ascii_lowercase();
    let (title, stage, suggestion) = if status.is_none() {
        (
            "Không kết nối được gateway trên máy",
            "Kết nối gateway trên máy",
            "Kiểm tra Dịch vụ API còn chạy không, cổng có bị hệ thống dùng hay phần mềm bảo mật chặn không; nếu cổng lỗi, hãy giải phóng hoặc đổi cổng rồi thử lại.",
        )
    } else if matches!(status, Some(401)) {
        if lower.contains("authorization") || message.contains("khoá") || lower.contains("api-key")
        {
            (
                "Khoá Dịch vụ API trên máy không hợp lệ",
                "Xác thực gateway trên máy",
                "Đặt lại khoá Dịch vụ API, chép lại Base URL/API key và kiểm tra lần thử dùng đúng cấu hình mới nhất.",
            )
        } else {
            (
                "Tài khoản Codex bị từ chối đăng nhập",
                "Đăng nhập tài khoản ở nhà cung cấp",
                "Làm mới hạn mức hoặc nhập lại tài khoản Codex này; nếu tài khoản đã đăng xuất hoặc token hết hạn thì đăng nhập lại rồi thử.",
            )
        }
    } else if is_image_generation_capability_message(status, message) {
        (
            "Không dùng được tính năng tạo ảnh",
            "Tạo ảnh ở nhà cung cấp",
            "Nếu chỉ trò chuyện chữ mà báo lỗi, hãy đổi image_generation trong Dịch vụ API sang “Chỉ bật cho API ảnh” hoặc “Tắt”; nếu cần tạo ảnh, hãy dùng tài khoản Codex có tính năng này.",
        )
    } else if is_quota_or_rate_limit_message(status, message) {
        (
            "Nhà cung cấp giới hạn lượt gọi hoặc hết hạn mức",
            "Hạn mức ở nhà cung cấp",
            "Xem hạn mức nhóm tài khoản, chuyển sang tài khoản còn hạn mức hoặc đợi hết thời gian nghỉ rồi thử lại.",
        )
    } else if matches!(status, Some(502) | Some(503) | Some(504)) {
        if message.contains("không có tài khoản nào dùng được")
            || message.contains("tài khoản Free")
            || message.contains("Tài khoản API Key")
        {
            (
                "Nhóm không có tài khoản nào dùng được",
                "Định tuyến nhóm tài khoản",
                "Thêm tài khoản Codex OAuth hoặc API Key dùng được vào nhóm của Dịch vụ API và kiểm tra không bị chặn do giới hạn tài khoản Free.",
            )
        } else {
            (
                "Không dùng được nhà cung cấp hoặc proxy",
                "Yêu cầu tới nhà cung cấp",
                "Kiểm tra địa chỉ proxy của Dịch vụ API, kết nối mạng và tình trạng dịch vụ Codex; nếu Dịch vụ API không ghi nhận yêu cầu nào, xem công cụ proxy có chặn localhost / 127.0.0.1 không.",
            )
        }
    } else {
        (
            "Yêu cầu qua gateway trên máy thất bại",
            "Phản hồi của gateway trên máy",
            "Xử lý theo mã HTTP và nội dung gateway trả về; nếu lỗi do tài khoản, hãy làm mới hoặc nhập lại tài khoản đó trước.",
        )
    };

    CodexLocalAccessTestFailure {
        title: title.to_string(),
        stage: stage.to_string(),
        cause: if let Some(status) = status {
            format!("Gateway trên máy trả về HTTP {}: {}", status, message)
        } else {
            message.to_string()
        },
        suggestion: suggestion.to_string(),
        status,
        model_id: Some(model_id.to_string()),
        detail: probe_failure.detail,
        gateway_output: probe_failure.gateway_output,
    }
}

pub async fn test_local_access_with_dialog() -> Result<CodexLocalAccessTestResult, String> {
    ensure_runtime_loaded().await?;
    let state = snapshot_state().await?;
    let Some(collection) = state.collection.clone() else {
        return Ok(build_failure_result(local_access_test_failure(
            "Chưa tạo nhóm tài khoản cho Dịch vụ API",
            "Kiểm tra điều kiện",
            "Chưa có nhóm tài khoản nào cho Dịch vụ API trên máy.",
            "Chọn tài khoản trong cửa sổ Dịch vụ API và lưu, bật dịch vụ rồi thử lại.",
            None,
        )));
    };
    if !collection.enabled {
        return Ok(build_failure_result(local_access_test_failure(
            "Chưa bật Dịch vụ API",
            "Kiểm tra điều kiện",
            "Dịch vụ API đang tắt nên không thử trò chuyện qua gateway trên máy được.",
            "Bật Dịch vụ API rồi kiểm tra lại.",
            None,
        )));
    }
    if !state.running {
        return Ok(build_failure_result(local_access_test_failure(
            "Dịch vụ API chưa chạy",
            "Tiến trình gateway trên máy",
            "Đã bật Dịch vụ API nhưng gateway trên máy chưa mở cổng nào.",
            "Khởi động Dịch vụ API trước; nếu cổng đang bị dùng, hãy giải phóng hoặc đổi cổng rồi thử lại.",
            None,
        )));
    }
    if collection.account_ids.is_empty() {
        return Ok(build_failure_result(local_access_test_failure(
            "Nhóm tài khoản đang trống",
            "Cấu hình nhóm tài khoản",
            "Nhóm của Dịch vụ API không có tài khoản nào nên gateway không có nơi để chuyển yêu cầu.",
            "Thêm tài khoản Codex OAuth hoặc API Key dùng được vào nhóm của Dịch vụ API rồi thử lại.",
            None,
        )));
    }

    let base_url = state
        .base_url
        .clone()
        .unwrap_or_else(|| build_collection_base_url(&collection));
    let Some(model_id) = state.model_ids.first().cloned() else {
        return Ok(build_failure_result(local_access_test_failure(
            "Dịch vụ API không có mô hình nào dùng được",
            "Cấu hình mô hình",
            "Dịch vụ API không có mã mô hình nào để kiểm tra.",
            "Kiểm tra nhóm có ít nhất một tài khoản dùng được, làm mới mô hình/tài khoản rồi thử lại.",
            None,
        )));
    };
    if model_id.trim().is_empty() {
        return Ok(build_failure_result(local_access_test_failure(
            "Dịch vụ API không có mô hình nào dùng được",
            "Cấu hình mô hình",
            "Dịch vụ API không có mã mô hình nào để kiểm tra.",
            "Kiểm tra nhóm có ít nhất một tài khoản dùng được, làm mới mô hình/tài khoản rồi thử lại.",
            None,
        )));
    }
    let bound_oauth_account_id =
        normalize_optional_account_ref(collection.bound_oauth_account_id.as_deref());
    if let Some(bound_id) = bound_oauth_account_id.as_deref() {
        let _ = validate_local_access_bound_oauth_account(bound_id)?;
        let _ = codex_account::ensure_managed_account_fresh(bound_id).await?;
    }

    match run_local_access_test_dialog(&base_url, &collection.api_key, &model_id).await {
        Ok((latency_ms, output)) => Ok(CodexLocalAccessTestResult {
            model_id: Some(model_id),
            latency_ms: Some(latency_ms),
            output: Some(output),
            failure: None,
        }),
        Err(probe_failure) => Ok(build_failure_result(classify_gateway_probe_failure(
            &model_id,
            probe_failure,
        ))),
    }
}

pub async fn chat_local_access_with_dialog(
    model_id: String,
    messages: Vec<CodexLocalAccessChatMessage>,
) -> Result<CodexLocalAccessChatResult, String> {
    ensure_runtime_loaded().await?;
    let state = snapshot_state().await?;
    let model_id = model_id.trim().to_string();
    if model_id.is_empty() {
        return Err("Hãy chọn mã mô hình để thử.".to_string());
    }

    let normalized_messages = messages
        .into_iter()
        .filter_map(|message| {
            let role = message.role.trim().to_ascii_lowercase();
            let content = message.content.trim().to_string();
            if content.is_empty() {
                return None;
            }
            if !matches!(role.as_str(), "system" | "user" | "assistant") {
                return None;
            }
            Some(CodexLocalAccessChatMessage { role, content })
        })
        .collect::<Vec<_>>();
    if normalized_messages.is_empty()
        || !normalized_messages
            .iter()
            .any(|message| message.role.as_str() == "user")
    {
        return Err("Hãy nhập ít nhất một tin nhắn trước khi gửi.".to_string());
    }

    let Some(collection) = state.collection.clone() else {
        return Ok(CodexLocalAccessChatResult {
            model_id,
            latency_ms: None,
            output: None,
            failure: Some(local_access_test_failure(
                "Chưa tạo nhóm tài khoản cho Dịch vụ API",
                "Kiểm tra điều kiện",
                "Chưa có nhóm tài khoản nào cho Dịch vụ API trên máy.",
                "Chọn tài khoản trong cửa sổ Dịch vụ API và lưu, bật dịch vụ rồi trò chuyện.",
                None,
            )),
        });
    };
    if !collection.enabled {
        return Ok(CodexLocalAccessChatResult {
            model_id,
            latency_ms: None,
            output: None,
            failure: Some(local_access_test_failure(
                "Chưa bật Dịch vụ API",
                "Kiểm tra điều kiện",
                "Dịch vụ API đang tắt nên không thử trò chuyện qua gateway trên máy được.",
                "Bật Dịch vụ API rồi gửi lại tin nhắn.",
                None,
            )),
        });
    }
    if !state.running {
        return Ok(CodexLocalAccessChatResult {
            model_id,
            latency_ms: None,
            output: None,
            failure: Some(local_access_test_failure(
                "Dịch vụ API chưa chạy",
                "Tiến trình gateway trên máy",
                "Đã bật Dịch vụ API nhưng gateway trên máy chưa mở cổng nào.",
                "Khởi động Dịch vụ API trước; nếu cổng đang bị dùng, hãy giải phóng hoặc đổi cổng rồi thử lại.",
                None,
            )),
        });
    }
    if collection.account_ids.is_empty() {
        return Ok(CodexLocalAccessChatResult {
            model_id,
            latency_ms: None,
            output: None,
            failure: Some(local_access_test_failure(
                "Nhóm tài khoản đang trống",
                "Cấu hình nhóm tài khoản",
                "Nhóm của Dịch vụ API không có tài khoản nào nên gateway không có nơi để chuyển yêu cầu.",
                "Thêm tài khoản Codex OAuth hoặc API Key dùng được vào nhóm của Dịch vụ API rồi trò chuyện.",
                None,
            )),
        });
    }

    let base_url = state
        .base_url
        .clone()
        .unwrap_or_else(|| build_collection_base_url(&collection));
    let bound_oauth_account_id =
        normalize_optional_account_ref(collection.bound_oauth_account_id.as_deref());
    if let Some(bound_id) = bound_oauth_account_id.as_deref() {
        let _ = validate_local_access_bound_oauth_account(bound_id)?;
        let _ = codex_account::ensure_managed_account_fresh(bound_id).await?;
    }

    match run_local_access_chat_dialog(
        &base_url,
        &collection.api_key,
        &model_id,
        normalized_messages,
    )
    .await
    {
        Ok((latency_ms, output)) => Ok(CodexLocalAccessChatResult {
            model_id,
            latency_ms: Some(latency_ms),
            output: Some(output),
            failure: None,
        }),
        Err(probe_failure) => Ok(CodexLocalAccessChatResult {
            model_id: model_id.clone(),
            latency_ms: None,
            output: None,
            failure: Some(classify_gateway_probe_failure(&model_id, probe_failure)),
        }),
    }
}

pub async fn stream_chat_local_access_with_dialog(
    app: AppHandle,
    session_id: String,
    model_id: String,
    messages: Vec<CodexLocalAccessChatMessage>,
) -> Result<(), String> {
    ensure_runtime_loaded().await?;
    let state = snapshot_state().await?;
    let session_id = session_id.trim().to_string();
    if session_id.is_empty() {
        return Err("Mã phiên thử không được để trống.".to_string());
    }
    let model_id = model_id.trim().to_string();
    if model_id.is_empty() {
        return Err("Hãy chọn mã mô hình để thử.".to_string());
    }

    let normalized_messages = messages
        .into_iter()
        .filter_map(|message| {
            let role = message.role.trim().to_ascii_lowercase();
            let content = message.content.trim().to_string();
            if content.is_empty() {
                return None;
            }
            if !matches!(role.as_str(), "system" | "user" | "assistant") {
                return None;
            }
            Some(CodexLocalAccessChatMessage { role, content })
        })
        .collect::<Vec<_>>();
    if normalized_messages.is_empty()
        || !normalized_messages
            .iter()
            .any(|message| message.role.as_str() == "user")
    {
        return Err("Hãy nhập ít nhất một tin nhắn trước khi gửi.".to_string());
    }

    let emit_failure = |failure: CodexLocalAccessTestFailure| {
        emit_chat_test_stream_event(
            &app,
            &session_id,
            json!({
                "type": "error",
                "failure": failure,
            }),
        );
    };

    let Some(collection) = state.collection.clone() else {
        emit_failure(local_access_test_failure(
            "Chưa tạo nhóm tài khoản cho Dịch vụ API",
            "Kiểm tra điều kiện",
            "Chưa có nhóm tài khoản nào cho Dịch vụ API trên máy.",
            "Chọn tài khoản trong cửa sổ Dịch vụ API và lưu, bật dịch vụ rồi trò chuyện.",
            None,
        ));
        return Ok(());
    };
    if !collection.enabled {
        emit_failure(local_access_test_failure(
            "Chưa bật Dịch vụ API",
            "Kiểm tra điều kiện",
            "Dịch vụ API đang tắt nên không thử trò chuyện qua gateway trên máy được.",
            "Bật Dịch vụ API rồi gửi lại tin nhắn.",
            None,
        ));
        return Ok(());
    }
    if !state.running {
        emit_failure(local_access_test_failure(
            "Dịch vụ API chưa chạy",
            "Tiến trình gateway trên máy",
            "Đã bật Dịch vụ API nhưng gateway trên máy chưa mở cổng nào.",
            "Khởi động Dịch vụ API trước; nếu cổng đang bị dùng, hãy giải phóng hoặc đổi cổng rồi thử lại.",
            None,
        ));
        return Ok(());
    }
    let base_url = state
        .base_url
        .clone()
        .unwrap_or_else(|| build_collection_base_url(&collection));
    if is_local_access_image_test_model(&collection, &model_id) {
        let prompt = normalized_messages
            .iter()
            .rev()
            .find(|message| message.role == "user")
            .expect("validated user message");
        let timeouts = &collection.timeouts;
        let timeout = Duration::from_millis(
            timeouts.sidecar_image_stream_open_timeout_ms
                .saturating_add(timeouts.sidecar_image_stream_idle_timeout_ms)
                .max(90_000),
        );
        match run_local_access_image_test(
            &base_url, &collection.api_key, &model_id, &prompt.content, timeout,
        )
        .await
        {
            Ok((latency_ms, image_data_url)) => emit_chat_test_stream_event(
                &app,
                &session_id,
                json!({
                    "type":"done",
                    "modelId":model_id,
                    "latencyMs":latency_ms,
                    "imageDataUrl":image_data_url,
                }),
            ),
            Err(failure) => emit_failure(classify_gateway_probe_failure(&model_id, failure)),
        }
        return Ok(());
    }
    if collection.account_ids.is_empty() {
        emit_failure(local_access_test_failure(
            "Nhóm tài khoản đang trống",
            "Cấu hình nhóm tài khoản",
            "Nhóm của Dịch vụ API không có tài khoản nào nên gateway không có nơi để chuyển yêu cầu.",
            "Thêm tài khoản Codex OAuth hoặc API Key dùng được vào nhóm của Dịch vụ API rồi trò chuyện.",
            None,
        ));
        return Ok(());
    }

    let bound_oauth_account_id =
        normalize_optional_account_ref(collection.bound_oauth_account_id.as_deref());
    if let Some(bound_id) = bound_oauth_account_id.as_deref() {
        let _ = validate_local_access_bound_oauth_account(bound_id)?;
        let _ = codex_account::ensure_managed_account_fresh(bound_id).await?;
    }

    match run_local_access_chat_stream_dialog(
        &app,
        &session_id,
        &base_url,
        &collection.api_key,
        &model_id,
        normalized_messages,
    )
    .await
    {
        Ok(()) => Ok(()),
        Err(probe_failure) => {
            emit_failure(classify_gateway_probe_failure(&model_id, probe_failure));
            Ok(())
        }
    }
}

