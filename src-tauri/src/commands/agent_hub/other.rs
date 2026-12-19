use super::*;

pub(super) async fn status(kind: &str) -> Answer {
    let mut cmd = command(kind, "")?;
    if kind == "claude" {
        cmd.args(["auth", "status", "--json"]);
    } else {
        cmd.args(["usage", "--json"]);
    }
    cmd.current_dir(local()?)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .kill_on_drop(true);
    let (child, _job) = hosted::spawn(&mut cmd).map_err(err)?;
    let result = timeout(Duration::from_secs(18), child.wait_with_output())
        .await
        .map_err(|_| "CLI không phản hồi.")?
        .map_err(err)?;
    let data: Value = serde_json::from_slice(&result.stdout)
        .map_err(|_| "Không đọc được trạng thái. Kiểm tra đăng nhập CLI.")?;
    if kind == "claude" {
        return Ok(
            json!({"logged":data["loggedIn"]==true,"email":data["email"],"plan":data["subscriptionType"]}),
        );
    }
    Ok(
        json!({"logged":result.status.success() && data["status"]=="SUCCESS","usage":field(&data,"response").lines().take(10).collect::<Vec<_>>().join("\n")}),
    )
}
fn plan_payload(v:&Value)->Result<String,String>{
    // Claude Code streams tool events before it delivers the final structured result.
    // Never accept intermediate assistant text as an instruction to dispatch.
    let plan=if v["structured_output"].is_object(){
        v["structured_output"].clone()
    }else{
        let raw=field(v,"result").trim();
        let raw=raw.strip_prefix("```json").and_then(|s|s.strip_suffix("```")).unwrap_or(raw);
        serde_json::from_str(raw.trim()).map_err(|_|"Claude chưa gửi được kế hoạch hợp lệ. Chưa mở phiên con.")?
    };
    if !matches!(field(&plan,"action"),"research"|"reply"|"implement"|"rename")||
        !plan["tasks"].is_array()||!plan["renames"].is_array()||!plan["answer"].is_string()||!plan["title"].is_string(){
        return Err("Claude trả kế hoạch thiếu thông tin. Chưa mở phiên con.".into())
    }
    Ok(plan.to_string())
}
pub(super) async fn run(req: &Value, emit: &Stream) -> Answer {
    let kind = field(req, "kind");
    let planning=kind=="claude" && req["purpose"]=="director";
    let coordinating=planning||(kind=="claude" && req["purpose"]=="summary");
    let mut thread = field(req, "thread").to_string();
    let mut cmd = command(kind, "")?;
    let write = req["mode"] == "write";
    let isolated = if kind == "agy" && field(req,"purpose") == "advisor" {
        if write || !thread.is_empty() {
            return Err("Phiên tư vấn phải bắt đầu riêng, không có quyền sửa.".into());
        }
        Some(tempfile::Builder::new().prefix("dnminh-advisor-").tempdir().map_err(err)?)
    } else { None };
    let body = match kind {
        "claude" => {
            cmd.args([
                "-p",
                "--input-format",
                "stream-json",
                "--verbose",
                "--output-format",
                "stream-json",
            ]);
            let tools=write&&req["connectors"]==true&&req["interactive"]==true;
            if !tools{cmd.arg("--strict-mcp-config");}
            if coordinating{
                cmd.args(["--restricted","--disable-slash-commands","--tools","","--disallowedTools","mcp__*"]);
            }
            if planning{
                cmd.arg("--json-schema").arg(director_schema().to_string());
            }
            if !field(req,"model").is_empty(){
                let model=field(req,"model");
                if model.len()>100||model.starts_with('-')||!model.bytes().all(|b|b.is_ascii_alphanumeric()||b"/._:-[]".contains(&b)){return Err("Tên mô hình không hợp lệ.".into())}
                cmd.args(["--model",model]);
            }
            let effort=field(req,"effort");
            if matches!(effort,"low"|"medium"|"high"|"xhigh"|"max"){cmd.args(["--effort",effort]);}
            if req["speed"]=="fast"{cmd.args(["--settings",r#"{"fastMode":true}"#]);}
            if req["speed"]=="default"{cmd.args(["--settings",r#"{"fastMode":false}"#]);}
            cmd.arg("--permission-mode");
            if write&&req["full"]==true&&req["interactive"]==true{
                cmd.arg("bypassPermissions");
            }else if write&&req["auto"]==true{
                cmd.arg("auto");
            }else if write {
                cmd.arg("acceptEdits");
            } else if coordinating {
                cmd.arg("dontAsk");
            } else {
                cmd.args([
                    "dontAsk",
                    "--tools",
                    "Read,Grep,Glob",
                    "--allowedTools",
                    "Read,Grep,Glob",
                ]);
            }
            if !thread.is_empty() {
                cmd.args(["--resume", &thread]);
            }
            if tools&&req["full"]!=true{
                let server=field(req,"server");
                if !connections::valid_name(server){return Err("Chọn đúng một kết nối MCP đã tin cậy.".into())}
                cmd.args(["--allowedTools",&format!("mcp__{server}__*")]);
            }
            // An explicit frame avoids the CLI's 3-second piped-text detection window.
            let mut images = attachments::pasted(req, true)?;
            let content = if images.is_empty() { req["text"].clone() } else {
                images.push(json!({"type":"text","text":req["text"]}));
                Value::Array(images)
            };
            format!("{}\n",json!({"type":"user","message":{"role":"user","content":content}}))
        }
        "agy" => {
            cmd.args([
                "--input-format",
                "stream-json",
                "--output-format",
                "stream-json",
                "--disable-slash-commands",
                "--mode",
                if write { "accept-edits" } else { "plan" },
            ]);
            if !thread.is_empty() {
                cmd.args(["--conversation", &thread]);
            }
            format!(
                "{}\n",
                json!({"event":"user","message":{"content":req["text"]}})
            )
        }
        _ => return Err("Nền tảng không hợp lệ.".into()),
    };
    cmd.current_dir(isolated.as_ref().map(|d|d.path()).unwrap_or_else(||Path::new(field(req,"folder"))))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);
    let (mut child, _job) = hosted::spawn(&mut cmd).map_err(err)?;
    let mut out = BufReader::new(child.stdout.take().ok_or("Thiếu stdout")?).lines();
    let mut errors = BufReader::new(child.stderr.take().ok_or("Thiếu stderr")?).lines();
    let mut input = child.stdin.take().ok_or("Thiếu stdin")?;
    input.write_all(body.as_bytes()).await.map_err(err)?;
    input.flush().await.map_err(err)?;
    input.shutdown().await.map_err(err)?;
    drop(input);
    let mut error = String::new();
    let mut stderr_open = true;
    let mut answer = None;
    loop {
        tokio::select! {
        l=errors.next_line(),if stderr_open=>match l{
        Ok(Some(s))=>{if error.len()<800{error.push_str(&s);error.push('\n')}},
        _=>stderr_open=false
        },
        l=out.next_line()=>{
        let Some(line)=l.map_err(err)? else{break};
        let Ok(v)=serde_json::from_str::<Value>(&line)else{continue};
        let id=if kind=="claude"{field(&v,"session_id")}else{field(&v,"conversation_id")};
        if kind=="claude"&&!id.is_empty()&&(uuid::Uuid::parse_str(id).is_err()||(!thread.is_empty()&&id!=thread)){
            return Err("Mã phiên Claude thay đổi. Đã dừng trước khi chuyển kết quả.".into());
        }
        if !id.is_empty()&&id!=thread {thread=id.to_string();emit(json!({"type":"thread","text":thread}))?;}
        if v["type"]=="assistant"{
        if kind=="claude" {
            if let Some(usage)=claude_usage(&v["message"]["usage"]){emit(usage)?}
        }
        if let Some(content)=v["message"]["content"].as_array(){
        for item in content{
        if !planning&&item["type"]=="text"{emit(json!({"type":"delta","text":item["text"]}))?;}
        if item["type"]=="tool_use"{
            let name = field(item, "name");
            let label = if connections::valid_name(name) { name } else { "Dùng công cụ" };
            emit(json!({"type":"step","text":label}))?;
        }
        }
        }
        }
        if v["event"]=="step_update" && v["step_update"]["step_type"]=="agent_response"{
        emit(json!({"type":"delta","text":v["step_update"]["text_delta"]}))?;
        }
        if v["type"]=="result"{
        if v["is_error"]==true{return Err(field(&v,"result").into())}
        answer=Some(if planning {plan_payload(&v)?}else{field(&v,"result").to_string()});
        }
        if v["event"]=="result"{
        let r=&v["result"];
        if r["status"]!="SUCCESS"{return Err(format!("Antigravity · {}",field(r,"error")))}
        answer=Some(field(r,"response").to_string());
        if !field(r,"conversation_id").is_empty(){thread=field(r,"conversation_id").into();}
        }
        }
        }
    }
    let status = timeout(Duration::from_secs(10), child.wait())
        .await
        .map_err(|_| "CLI chưa kết thúc.")?
        .map_err(err)?;
    if !status.success() || answer.as_deref().unwrap_or_default().trim().is_empty() {
        return Err(format!(
            "{kind} chưa trả về kết quả. Kiểm tra quyền và đăng nhập. {}",
            error.chars().take(380).collect::<String>()
        ));
    }
    if coordinating&&thread.is_empty(){return Err("Chưa nhận được mã phiên điều phối Claude.".into())}
    if isolated.is_some(){thread.clear();}
    Ok(json!({"thread":thread,"text":answer}))
}

fn claude_usage(usage:&Value)->Option<Value>{
    let fresh=usage["input_tokens"].as_u64()?;
    let cached=usage["cache_read_input_tokens"].as_u64().unwrap_or(0);
    let created=usage["cache_creation_input_tokens"].as_u64().unwrap_or(0);
    let output=usage["output_tokens"].as_u64()?;
    let input=fresh.checked_add(cached)?.checked_add(created)?;
    Some(json!({"type":"context","used":input.checked_add(output)?,"input":input,"cached":cached,"output":output}))
}

#[cfg(test)]
mod usage_tests{
    use super::*;
    #[test]
    fn reports_claude_cache_as_part_of_input_once(){
        let x=claude_usage(&json!({"input_tokens":20,"output_tokens":3,"cache_creation_input_tokens":12,"cache_read_input_tokens":90})).unwrap();
        assert_eq!(x["input"],122);assert_eq!(x["cached"],90);assert_eq!(x["used"],125);
        assert!(claude_usage(&json!({})).is_none());
    }
    #[test]
    fn only_a_final_plan_can_dispatch(){
        let p=json!({"title":"Rà soát","action":"research","tasks":[],"renames":[],"answer":""});
        assert_eq!(plan_payload(&json!({"structured_output":p,"result":"ignored"})).unwrap(),p.to_string());
        assert!(plan_payload(&json!({"result":p.to_string()})).is_ok());
        assert!(plan_payload(&json!({"result":"Mở một phiên nhé"})).is_err());
        assert!(plan_payload(&json!({"structured_output":{"action":"run"}})).is_err());
    }
}
