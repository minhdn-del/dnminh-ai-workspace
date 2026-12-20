use super::*;

async fn send(stdin: &mut ChildStdin, value: Value) -> Result<(), String> {
    let mut bytes = serde_json::to_vec(&value).map_err(err)?;
    bytes.push(b'\n');
    stdin.write_all(&bytes).await.map_err(err)
}
async fn next(lines: &mut Pipe) -> Answer {
    let l = lines
        .next_line()
        .await
        .map_err(err)?
        .ok_or("Codex đã đóng kết nối. Kiểm tra đăng nhập hoặc cập nhật CLI.")?;
    serde_json::from_str(&l).map_err(err)
}
pub(super) async fn rpc(input: &mut ChildStdin, out: &mut Pipe, id: u32, name: &str, params: Value) -> Answer {
    send(input, json!({"id":id,"method":name,"params":params})).await?;
    timeout(Duration::from_secs(45), async {
        loop {
            let v = next(out).await?;
            if v["id"] == id && v["method"].is_null() {
                if !v["error"].is_null() {
                    return Err(format!("{name} · {}", field(&v["error"], "message")));
                }
                return Ok(v["result"].clone());
            }
            if !v["id"].is_null() {
                reject(input, &v).await?;
            }
        }
    })
    .await
    .map_err(|_| if matches!(name,"initialize"|"account/read"|"thread/start") {
        format!("Chưa gửi tin · Codex chưa trả lời {name}.")
    } else {format!("Codex chưa trả lời {name}.")})?
}
async fn reject(input: &mut ChildStdin, v: &Value) -> Result<(), String> {
    send(
        input,
        json!({"id":v["id"],"error":{"code":-32601,"message":"Unsupported client request"}}),
    )
    .await
}
fn quota(q: &Value) -> Value {
    if q["usedPercent"].is_number() {
        json!({"used":q["usedPercent"],"minutes":q["windowDurationMins"],"reset":q["resetsAt"]})
    } else {
        Value::Null
    }
}
// Count only a completed call on the requested server in this exact turn.
// A tool receipt never proves that the underlying business result is correct.
fn tool_receipt(p:&Value,thread:&str,turn:&str,server:&str,tool:&str)->Option<bool>{
    let item=&p["item"];
    if server.is_empty()||thread.is_empty()||turn.is_empty()||field(p,"threadId")!=thread||
        field(p,"turnId")!=turn||field(item,"type")!="mcpToolCall"||
        field(item,"server")!=server || (!tool.is_empty() && field(item,"tool")!=tool){return None}
    Some(item["status"]=="completed"&&item["error"].is_null()&&
        item["result"].is_object()&&item["result"]["isError"]!=true&&
        !field(item,"tool").is_empty()&&!field(item,"id").is_empty())
}
// Never send descriptions, URLs or authentication details to the webview.
fn probe_report(row: &Value, tool: &str) -> Value {
    let tools = row["tools"].as_object();
    let count = tools.map_or(0, |entries| entries.len());
    let status = field(row, "runtimeStatus");
    if status == "authenticationRequired" || row["authStatus"] == "notLoggedIn" {
        return json!({"connected":false,"reason":"login"});
    }
    if !row["toolsError"].is_null() ||
        matches!(status, "failed" | "cancelled" | "disabled" | "starting" | "disconnected") ||
        (count == 0 && row["serverInfo"].is_null() && status != "connected") {
        return json!({"connected":false,"reason":"unavailable"});
    }
    let found = tools.is_some_and(|entries| entries.contains_key(tool));
    json!({"connected":true,"tools":count,"hasTool":found})
}

#[cfg(test)]
mod proof_tests{
    use super::*;
    #[test]
    fn probe_only_reports_the_requested_capability() {
        let mut row = json!({"tools":{"read":{"description":"private"}},"serverInfo":{"name":"private"}});
        assert_eq!(probe_report(&row, "read"), json!({"connected":true,"tools":1,"hasTool":true}));
        assert_eq!(probe_report(&row, "Read")["hasTool"], false);
        row["runtimeStatus"] = json!("failed");
        assert_eq!(probe_report(&row, "read")["connected"], false);
        row["authStatus"] = json!("notLoggedIn");
        assert_eq!(probe_report(&row, "read")["reason"], "login");
    }
    #[test]
    fn requires_matching_turn_and_successful_tool(){
        let mut p=json!({"threadId":"th","turnId":"t","item":{"id":"m","type":"mcpToolCall","tool":"lookup","server":"demo","status":"completed","result":{"content":[]}}});
        assert_eq!(tool_receipt(&p,"th","t","demo",""),Some(true));
        assert_eq!(tool_receipt(&p,"th","old","demo",""),None);
        assert_eq!(tool_receipt(&p,"another","t","demo",""),None);
        assert_eq!(tool_receipt(&p,"th","t","elsewhere",""),None);
        assert_eq!(tool_receipt(&p,"th","t","demo","lookup"),Some(true));
        assert_eq!(tool_receipt(&p,"th","t","demo","other"),None);
        assert_eq!(tool_receipt(&p,"th","t","Demo","lookup"),None);
        p["item"]["status"]=json!("failed");
        assert_eq!(tool_receipt(&p,"th","t","demo",""),Some(false));
        p["item"]["status"]=json!("completed");
        p["item"]["result"]=Value::Null;
        assert_eq!(tool_receipt(&p,"th","t","demo",""),Some(false));
    }
}
pub(super) async fn run(req: &Value, emit: &Stream, decisions: Option<Inbox>) -> Answer {
    let slot = field(req, "slot");
    let route_probe = req["action"] == "connections" && req["op"] == "probe" && req["forDispatch"] == true;
    let server = field(req, "requiredMcp");
    let tool = field(req, "requiredTool");
    if route_probe {
        if connections::check_route(req, field(req, "key")).is_err() {
            return Ok(json!({"connected":false,"reason":"profileOrProject"}));
        }
    } else if !server.is_empty() {
        connections::check_route(req, server)?;
    }
    let mut cmd = command("codex", slot)?;
    let cwd = if decisions.is_some() {
        PathBuf::from(field(req, "folder"))
    } else {
        local()?
    };
    cmd.current_dir(&cwd).args([
        "app-server",
        "--listen",
        "stdio://",
        "-c",
        "windows.sandbox=\"mxc\"",
    ]);
    let scheduled=req["purpose"]=="schedule";
    if scheduled {connections::isolate(&mut cmd,slot)?;}
    if req["mode"] == "write" && req["network"] == true {
        cmd.args(["-c", "sandbox_workspace_write.network_access=true"]);
    }
    cmd.stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .kill_on_drop(true);
    let (mut child, _lifetime) = hosted::spawn(&mut cmd).map_err(err)?;
    let mut input = child.stdin.take().ok_or("Thiếu stdin")?;
    let mut out = BufReader::new(child.stdout.take().ok_or("Thiếu stdout")?).lines();
    rpc(&mut input,&mut out,1,"initialize",json!({"clientInfo":{"name":"dnminh_agent_hub","title":"DNMINH AI Workspace","version":env!("CARGO_PKG_VERSION")}})).await?;
    send(&mut input, json!({"method":"initialized"})).await?;
    if req["action"] == "connections" && req["op"] == "probe" {
        if route_probe {
            let profile = rpc(&mut input, &mut out, 3, "account/read", json!({"refreshToken":false})).await?;
            let account = &profile["account"];
            if field(account, "email") != field(req, "email") ||
                field(account, "workspaceName") != field(req, "space") {
                return Ok(json!({"connected":false,"reason":"identity"}));
            }
        }
        let server = field(req, "key");
        let v = rpc(&mut input,&mut out,2,"mcpServerStatus/list",
            json!({"serverName":server,"detail":"toolsAndAuthOnly"})).await
            .map_err(|_| "Không đọc được trạng thái MCP từ Codex.")?;
        let row = v["data"].as_array().and_then(|rows| rows.iter().find(|s| s["name"] == server))
            .ok_or("Chưa tìm thấy máy chủ trong hồ sơ này.")?;
        let report = probe_report(row, tool);
        if !route_probe && report["connected"] != true {
            return Err("Chưa xác nhận được kết nối. Kiểm tra máy chủ và đăng nhập.".into());
        }
        return Ok(report);
    }
    let profile = rpc(
        &mut input,
        &mut out,
        2,
        "account/read",
        json!({"refreshToken":false}),
    )
    .await?;
    let account = &profile["account"];
    let email = field(account, "email");
    if req["action"]=="connections" && req["op"]=="business" {
        if email.is_empty() || email!=field(req,"email") || field(account,"workspaceName")!=field(req,"space") {
            return Err("Hồ sơ đã thay đổi. Hãy làm mới tài khoản.".into());
        }
        return business::read(req,&mut input,&mut out,&cwd).await;
    }
    if req["action"] == "history" {
        if email.is_empty()
            || email != field(req, "email")
            || field(account, "workspaceName") != field(req, "space")
        {
            return Err("Không khớp tài khoản đã mở hội thoại.".into());
        }
        let meta = rpc(
            &mut input,
            &mut out,
            3,
            "thread/read",
            json!({"threadId":req["thread"],"includeTurns":false}),
        )
        .await?;
        let saved = std::fs::canonicalize(field(&meta["thread"], "cwd")).map_err(err)?;
        if meta["thread"]["id"] != req["thread"]
            || saved != std::fs::canonicalize(field(req, "folder")).map_err(err)?
        {
            return Err("Hội thoại thuộc thư mục khác.".into());
        }
        let turns = rpc(
            &mut input,
            &mut out,
            4,
            "thread/turns/list",
            json!({"threadId":req["thread"],"limit":8,"itemsView":"full"}),
        )
        .await?;
        let mut rows = vec![];
        if let Some(items) = turns["data"].as_array() {
            for turn in items.iter().rev() {
                for item in turn["items"].as_array().into_iter().flatten() {
                    let (kind, text) = match field(item, "type") {
                        "userMessage" => (
                            "you",
                            item["content"]
                                .as_array()
                                .into_iter()
                                .flatten()
                                .filter(|i| i["type"] == "text")
                                .map(|i| field(i, "text"))
                                .collect::<Vec<_>>()
                                .join("\n"),
                        ),
                        "agentMessage" if item["phase"] != "commentary" => {
                            ("reply", field(item, "text").to_string())
                        }
                        _ => continue,
                    };
                    if !text.is_empty() {
                        rows.push(json!({"type":kind,"text":text}));
                    }
                }
            }
        }
        return Ok(json!(rows));
    }
    let Some(mut decisions) = decisions else {
        if email.is_empty() {
            return Ok(json!({"logged":false}));
        }
        let models = rpc(&mut input, &mut out, 3, "model/list", json!({"limit":100}))
            .await
            .unwrap_or_default();
        let list:Vec<Value>=models["data"].as_array().into_iter().flatten().filter(|m|m["hidden"]!=true)
 .map(|m|json!({"id":m["model"],"label":m["displayName"],"base":m["isDefault"],"defaultEffort":m["defaultReasoningEffort"],
 "tiers":if let Some(ts)=m["serviceTiers"].as_array().filter(|v|!v.is_empty()){
     ts.iter().filter_map(|v|v["id"].as_str()).collect::<Vec<_>>()
 }else{m["additionalSpeedTiers"].as_array().into_iter().flatten().filter_map(Value::as_str).collect::<Vec<_>>()},
 "efforts":m["supportedReasoningEfforts"].as_array().into_iter().flatten().map(|e|e["reasoningEffort"].clone()).collect::<Vec<_>>()})).collect();
        let limits = rpc(
            &mut input,
            &mut out,
            4,
            "account/rateLimits/read",
            Value::Null,
        )
        .await
        .unwrap_or_default();
        let q = &limits["rateLimits"];
        return Ok(
            json!({"logged":true,"email":email,"plan":account["planType"],"space":account["workspaceName"],"models":list,"quota":[quota(&q["primary"]),quota(&q["secondary"])]}),
        );
    };
    if email.is_empty()
        || email != field(req, "email")
        || field(account, "workspaceName") != field(req, "space")
    {
        return Err("Hồ sơ đã thay đổi. Hãy làm mới tài khoản và mở phiên mới.".into());
    }
    // Recheck before a turn, including a queued team member whose snapshot may be old.
    if let Ok(Ok(data)) = timeout(
        Duration::from_secs(6),
        rpc(&mut input, &mut out, 4, "account/rateLimits/read", Value::Null),
    )
    .await
    {
        let q = &data["rateLimits"];
        let windows = [quota(&q["primary"]), quota(&q["secondary"])];
        if windows.iter().any(|w| w["used"].as_f64().unwrap_or(0.0) >= 95.0) {
            emit(json!({"type":"quota","quota":windows}))?;
            return Err("Hạn mức còn tối đa 5%. Chưa bắt đầu lượt mới.".into());
        }
    }
    let write = req["mode"] == "write";
    let review = if write && req["auto"] == true {
        "auto_review"
    } else {
        "user"
    };
    let full=write&&req["full"]==true&&req["interactive"]==true;
    let mut params = json!({"cwd":cwd,"sandbox":if full{"danger-full-access"}else if write{"workspace-write"}else{"read-only"},"approvalPolicy":if write&&!full{"on-request"}else{"never"},"approvalsReviewer":review});
    if !field(req, "model").is_empty() {
        params["model"] = req["model"].clone();
    }
    if scheduled {params["ephemeral"]=json!(true);}
    let name = if !field(req, "thread").is_empty() {
        params["threadId"] = req["thread"].clone();
        "thread/resume"
    } else {
        "thread/start"
    };
    let started = rpc(&mut input, &mut out, 5, name, params).await?;
    let thread = field(&started["thread"], "id");
    if thread.is_empty() {
        return Err("Codex không trả về mã hội thoại.".into());
    }
    if scheduled {
        let status=rpc(&mut input,&mut out,7,"mcpServerStatus/list",
            json!({"threadId":thread,"detail":"toolsAndAuthOnly"})).await
            .map_err(|_|"Không xác nhận được lịch đã tách khỏi MCP.")?;
        if !status["data"].as_array().is_some_and(|rows| rows.is_empty()) || !status["nextCursor"].is_null(){
            return Err("Phiên lịch vẫn có kết nối MCP. Chưa gửi yêu cầu.".into());
        }
    }
    emit(json!({"type":"thread","text":thread}))?;
    let policy = if full {
        json!({"type":"dangerFullAccess"})
    } else if write {
        json!({"type":"workspaceWrite","networkAccess":req["network"]==true})
    } else {
        json!({"type":"readOnly","networkAccess":false})
    };
    let mut payload = json!({"threadId":thread,"input":[{"type":"text","text":req["text"],"text_elements":[]}],"sandboxPolicy":policy,"approvalPolicy":if write&&!full{"on-request"}else{"never"}});
    if !field(req,"model").is_empty(){payload["model"]=req["model"].clone();}
    if let Some(speed)=req["speed"].as_str().filter(|v|!v.is_empty()){
        if speed.len()>40||!speed.bytes().all(|b|b.is_ascii_alphanumeric()||b"_-".contains(&b)){return Err("Tốc độ không hợp lệ.".into())}
        payload["serviceTierForTurn"]=json!(speed);
    }
    payload["input"].as_array_mut().unwrap().extend(attachments::pasted(req, false)?);
    if let Some(paths)=req["images"].as_array(){
        for image in paths.iter().take(6){
            let path=image.as_str().ok_or("Thiếu đường dẫn ảnh.")?;
            let p=Path::new(path);
            if !p.is_absolute()||!p.is_file()||!matches!(p.extension().unwrap_or_default().to_ascii_lowercase().to_str(),Some("png"|"jpg"|"jpeg"|"webp"|"gif")){
                return Err("Không mở được ảnh đã chọn.".into())
            }
            payload["input"].as_array_mut().unwrap().push(json!({"type":"localImage","path":path}));
        }
    }
    if req["purpose"] == "director" && !write {
        payload["outputSchema"] = director_schema();
    } else if req["purpose"] == "plan" && !write {
        payload["outputSchema"] = json!({"type":"object","additionalProperties":false,"required":["title","tasks"],
          "properties":{"title":{"type":"string"},"tasks":{"type":"array","items":{"type":"object","additionalProperties":false,
          "required":["title","task"],"properties":{"title":{"type":"string"},"task":{"type":"string"}}}}}});
    }
    if !field(req, "effort").is_empty() {
        payload["effort"] = req["effort"].clone();
    }
    let turn = rpc(&mut input, &mut out, 6, "turn/start", payload).await?;
    let turn_id = field(&turn["turn"], "id");
    let mut verified=false;
    let mut deltas = String::new();
    let mut latest = String::new();
    loop {
        let v = next(&mut out).await?;
        let p = &v["params"];
        let method = field(&v, "method");
        if !v["id"].is_null() {
            if matches!(
                method,
                "item/commandExecution/requestApproval" | "item/fileChange/requestApproval"
            ) {
                let mut approved = false;
                if write {
                    let ticket = uuid::Uuid::new_v4().to_string();
                    emit(
                        json!({"type":"approval","ticket":ticket,"text":format!("{}\n{}\n{}",field(p,"reason"),field(p,"command"),field(p,"grantRoot"))}),
                    )?;
                    approved = timeout(Duration::from_secs(300), async {
                        while let Some((key, yes)) = decisions.recv().await {
                            if key == ticket {
                                return yes;
                            }
                        }
                        false
                    })
                    .await
                    .unwrap_or(false);
                    emit(
                        json!({"type":"decision","text":if approved{"Đã cho phép một lần"}else{"Đã từ chối"}}),
                    )?;
                }
                send(&mut input,json!({"id":v["id"],"result":{"decision":if approved{"accept"}else{"decline"}}})).await?;
            } else if method == "item/permissions/requestApproval" {
                send(
                    &mut input,
                    json!({"id":v["id"],"result":{"permissions":{},"scope":"turn"}}),
                )
                .await?;
            } else {
                reject(&mut input, &v).await?;
            }
            continue;
        }
        if p["threadId"].is_string() && p["threadId"] != thread {
            continue;
        }
        if p["turnId"].is_string() && p["turnId"] != turn_id {
            continue;
        }
        match method {
            "thread/tokenUsage/updated" => {
                let usage = &p["tokenUsage"];
                if let Some(used) = usage["last"]["totalTokens"].as_u64() {
                    emit(
                        json!({"type":"context","used":used,"limit":usage["modelContextWindow"],
                               "total":usage["total"]["totalTokens"],"input":usage["last"]["inputTokens"],
                               "cached":usage["last"]["cachedInputTokens"],"output":usage["last"]["outputTokens"]}),
                    )?;
                }
            }
            "account/rateLimits/updated" => {
                let q = &p["rateLimits"];
                if q["primary"]["usedPercent"].is_number()
                    && matches!(field(q, "limitId"), "" | "codex")
                {
                    emit(
                        json!({"type":"quota","quota":[quota(&q["primary"]),quota(&q["secondary"])]}),
                    )?;
                }
            }
            "item/agentMessage/delta" => {
                let delta = field(p, "delta");
                deltas.push_str(delta);
                emit(json!({"type":"delta","text":delta}))?;
            }
            "item/started" | "item/completed" if p["item"]["type"] != "agentMessage" => {
                let completed = method == "item/completed";
                if completed {
                    if let Some(ok) = tool_receipt(p, &thread, turn_id, server, tool) { verified = ok; }
                }
                if let Some(event) = activity::item(&p["item"], completed) { emit(event)?; }
            }
            "turn/plan/updated" => {
                if let Some(event) = activity::plan(p) { emit(event)?; }
            }
            "item/completed" if p["item"]["type"] == "agentMessage" => {
                latest = field(&p["item"], "text").to_string();
                if p["item"]["phase"] == "commentary" {
                    emit(json!({"type":"clear","text":""}))?;
                    emit(json!({"type":"commentary","text":latest}))?;
                    deltas.clear();
                    latest.clear();
                }
            }
            "turn/completed" if p["turn"]["id"] == turn_id => {
                let t = &p["turn"];
                if t["status"] != "completed" {
                    return Err(format!(
                        "Codex · {} {}",
                        field(t, "status"),
                        field(&t["error"], "message")
                    ));
                }
                let msg = if latest.is_empty() { deltas } else { latest };
                if msg.trim().is_empty() {
                    return Err("Codex chưa trả về nội dung.".into());
                }
                if !server.is_empty(){
                    if !verified{return Ok(json!({"thread":thread,"text":"","verifiedMcp":null}))}
                    return Ok(json!({"thread":thread,"text":msg,"verifiedMcp":server,"verifiedTool":tool}));
                }
                return Ok(json!({"thread":thread,"text":msg}));
            }
            _ => {}
        }
    }
}
