//! Fixed read operations via the signed-in CLI. Never accept an arbitrary
//! RPC, command, URL, credential or remote tool name from the webview.
use super::*;

fn operation(req: &Value) -> Result<(&'static str, Value), String> {
    let code = field(req, "code");
    let valid = !code.is_empty() && code.len() <= 100 &&
        code.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_');
    let params = &req["params"];
    match field(req, "query") {
        "overview" => Ok(("gioi_thieu", json!({}))),
        "schema" if valid => Ok(("xem_tra_cuu", json!({"loai":code}))),
        "command" if valid => Ok(("xem_nghiep_vu", json!({"ma":code}))),
        "catalog" => Ok(("xem_nghiep_vu", json!({}))),
        "books" if code.chars().count()<=240 => Ok(("code_mode_search",json!({
            "kind":"accounting","query":code,"includeUnavailable":false,"limit":40,
            "offset":req["offset"].as_u64().unwrap_or(0)
        }))),
        "bookForm"|"bookRead" if code.starts_with("accounting:GET:") && code.len()<=200 =>
            Ok(("code_mode_describe",json!({"ids":[code]}))),
        "lookup" if valid && params.as_object().is_some_and(|args|
            args.len() <= 80 && args.values().all(|v| v.is_boolean() || v.is_number() || v.is_string() ||
                v.as_array().is_some_and(|items| items.iter().all(|i| i.is_string() || i.is_number() || i.is_boolean()))))
            && params.to_string().len() <= 16000 => {
            let mut input = json!({"loai":code,"tham_so":params});
            if !req["offset"].is_null() {
                let offset = req["offset"].as_u64().ok_or("Vị trí trang không hợp lệ.")?;
                input["boQua"] = json!(offset);
            }
            Ok(("tra_cuu", input))
        }
        _ => Err("Chỉ hỗ trợ danh mục, điều kiện nghiệp vụ và tra cứu hợp lệ.".into()),
    }
}

// A Codex Apps namespace can expose more than one connector. Bind every
// lookup to a unique tool family; never guess between two registrations.
fn resolve(row: &Value, name: &str) -> Result<String,String> {
    let tools = row["tools"].as_object().ok_or("Máy chủ chưa công bố công cụ.")?;
    let mut candidates = tools.keys().filter_map(|key| {
        let prefix = key.strip_suffix("gioi_thieu")?;
        if !prefix.is_empty() && (!prefix.ends_with('_') || !connections::valid_name(prefix)) {
            return None;
        }
        if !tools.contains_key(&format!("{prefix}tra_cuu")) ||
           !tools.contains_key(&format!("{prefix}xem_nghiep_vu")) { return None; }
        Some(format!("{prefix}{name}"))
    });
    let tool = candidates.next().ok_or("Chưa thấy bộ công cụ tra cứu Mộc Sinh trên kết nối này.")?;
    if candidates.next().is_some() { return Err("Có nhiều kết nối cùng tên. Hãy chọn máy chủ riêng.".into()); }
    let spec = tools.get(&tool).ok_or("Thiếu công cụ đọc được yêu cầu.")?;
    if spec["annotations"]["readOnlyHint"] != true || spec["annotations"]["destructiveHint"] == true {
        return Err("Máy chủ không xác nhận công cụ đọc.".into());
    }
    Ok(tool)
}

fn same_principal(req:&Value, intro:&Value)->bool{
    !field(req,"user").is_empty() && req["user"]==intro["nguoiDung"]["ma"] &&
        !field(req,"entity").is_empty() && req["entity"]==intro["phapNhan"] &&
        !field(req,"profile").is_empty() && req["profile"]==intro["cheDo"]
}

fn accounting_read(req:&Value, details:&Value)->Answer{
    let item=&details["operations"][0];
    let op=&item["operation"];
    let name=field(op,"name");
    let id=field(req,"code");
    if !id.starts_with("accounting:GET:") || field(op,"id")!=id || op["available"]!=true ||
        op["readOnly"]!=true || op["namespace"]!="accounting" ||
        item["guidance"]["method"]!="GET" || !item["inputSchema"].is_object() ||
        !name.starts_with("get_") || name.len()>160 ||
        !name.bytes().all(|c| c.is_ascii_alphanumeric() || c==b'_'){
        return Err("Chưa xác nhận được thao tác đọc Kế toán.".into());
    }
    if req["query"]=="bookForm"{
        return Ok(json!({"loai":id,"schemaThamSo":item["inputSchema"],"revision":details["revision"]}));
    }
    let params=&req["params"];
    if req["query"]!="bookRead" || field(req,"revision").is_empty() || req["revision"]!=details["revision"] ||
        !params.as_object().is_some_and(|fields|fields.len()<=80 && fields.values().all(|v|
            v.is_boolean() || v.is_string() || v.is_i64() || v.is_u64())) ||
        params.to_string().len()>16_000 || field(req,"entity").is_empty() || params["legalEntityId"]!=req["entity"] {
        return Err("Danh mục hoặc phạm vi Kế toán đã đổi. Chọn lại báo cáo.".into());
    }
    // Only the validated server identifier enters this fixed expression. All
    // user data is a separate JSON argument and the capability list has one GET.
    Ok(json!({"executionId":uuid::Uuid::now_v7().to_string(),"operations":[id],
        "code":format!("return await mocsinh.accounting.{name}(input.data);"),"input":params}))
}

async fn call(input:&mut ChildStdin,out:&mut Pipe,row:&Value,thread:&str,seq:u32,name:&str,args:Value)->Answer{
    let tool=resolve(row,name)?;
    let result=codex::rpc(input,out,seq,"mcpServer/tool/call", json!({
        "threadId":thread,"server":row["name"],"tool":tool,"arguments":args
    })).await.map_err(|_|"Không gọi được công cụ đọc. Kiểm tra quyền, đăng nhập và phiên bản CLI.")?;
    if result["isError"]==true {return Err("Cổng từ chối tra cứu. Kiểm tra quyền và các tham số theo mẫu.".into())}
    if result.to_string().len()>1_000_000 {return Err("Kết quả quá dài. Hãy thu hẹp phạm vi tra cứu.".into())}
    if !result["structuredContent"].is_null(){return Ok(result["structuredContent"].clone())}
    let content=result["content"].as_array().ok_or("Thiếu nội dung phản hồi.")?;
    if content.len()!=1 || content[0]["type"]!="text" {return Err("Không nhận được một kết quả dạng văn bản.".into())}
    let text=field(&content[0],"text");
    if text.trim().is_empty(){return Err("Không có dữ liệu trả về.".into())}
    Ok(serde_json::from_str(text).unwrap_or_else(|_|json!(text)))
}

pub(super) async fn read(req:&Value, input:&mut ChildStdin, out:&mut Pipe, cwd:&Path) -> Answer {
    let (name,args) = operation(req)?;
    let server = field(req,"key");
    let thread = codex::rpc(input,out,10,"thread/start",json!({
        "cwd":cwd,"ephemeral":true,"sandbox":"read-only","approvalPolicy":"never"
    })).await.map_err(|_|"Không tạo được phiên đọc tạm thời. Kiểm tra phiên bản Codex CLI.")?;
    let id=field(&thread["thread"],"id");
    if id.is_empty(){return Err("Chưa xác minh được phiên đọc.".into())}
    let status=codex::rpc(input,out,11,"mcpServerStatus/list",json!({
        "threadId":id,"serverName":server,"detail":"toolsAndAuthOnly"
    })).await.map_err(|_|"Chưa đọc được danh mục công cụ. Kiểm tra phiên đăng nhập MCP.")?;
    let rows=status["data"].as_array().ok_or("Thiếu danh mục công cụ.")?;
    if rows.len()!=1 || rows[0]["name"]!=server || !rows[0]["toolsError"].is_null() ||
       !status["nextCursor"].is_null() {return Err("Chưa xác minh được máy chủ duy nhất.".into())}
    let row=&rows[0];
    let intro=call(input,out,row,id,12,"gioi_thieu",json!({})).await?;
    if name=="gioi_thieu" {return Ok(json!({"tool":resolve(row,name)?,"data":intro}))}
    if !same_principal(req,&intro) {return Err("Kết nối nghiệp vụ đã đổi. Hãy đọc lại quyền và danh mục.".into())}
    if name=="tra_cuu" && !req["params"]["legalEntityId"].is_null() && req["params"]["legalEntityId"]!=req["entity"]{
        return Err("Pháp nhân không khớp với kết nối.".into());
    }
    let mut data=call(input,out,row,id,13,name,args).await?;
    let mut resolved=name;
    if name=="code_mode_describe"{
        data=accounting_read(req,&data)?;
        if req["query"]=="bookRead" {
            resolved="code_mode_read";
            let execution=data["executionId"].clone();
            data=call(input,out,row,id,14,resolved,data).await?;
            if data["status"]!="completed" || data["executionId"]!=execution ||
               data["catalogRevision"]!=req["revision"] || data.get("value").is_none() {
                return Err("Không xác nhận được kết quả đọc Kế toán. Hãy tải lại danh mục.".into());
            }
        }
    }
    Ok(json!({"tool":resolve(row,resolved)?,"data":data}))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn business_reads_have_no_write_escape() {
        let mut req=json!({"query":"lookup","code":"tong_hop","params":{"limit":5},"tool":"ignored","offset":8});
        let (name,args)=operation(&req).unwrap();
        assert_eq!(name,"tra_cuu");
        assert_eq!(args,json!({"loai":"tong_hop","tham_so":{"limit":5},"boQua":8}));
        req["params"]=json!({"a":{"action":"write"}});
        assert!(operation(&req).is_err());
        for query in ["execute","thuc_hien","ghi","code_mode_execute",""] {
            assert!(operation(&json!({"query":query})).is_err());
        }
    }
    #[test]
    fn bind_business_scope_and_limit_accounting_to_declared_reads(){
        let mut req=json!({"query":"bookRead","code":"accounting:GET:/demo","user":"one",
            "entity":"demo","profile":"STANDARD","params":{"label":"example","legalEntityId":"demo"},"revision":"r1"});
        let intro=json!({"nguoiDung":{"ma":"one"},"phapNhan":"demo","cheDo":"STANDARD"});
        assert!(same_principal(&req,&intro));
        req["user"]=json!("two");
        assert!(!same_principal(&req,&intro));
        let mut detail=json!({"revision":"r1","operations":[{"inputSchema":{},"guidance":{"method":"GET"},
            "operation":{"name":"get_demo","namespace":"accounting","available":true,"readOnly":true,"id":"accounting:GET:/demo"}}]});
        let input=accounting_read(&req,&detail).unwrap();
        assert_eq!(input["input"],req["params"]);
        assert_eq!(input["operations"],json!(["accounting:GET:/demo"]));
        assert_eq!(input["code"],"return await mocsinh.accounting.get_demo(input.data);");
        req["revision"]=json!("old");
        assert!(accounting_read(&req,&detail).is_err());
        req["revision"]=json!("r1");
        detail["operations"][0]["operation"]["readOnly"]=json!(false);
        assert!(accounting_read(&req,&detail).is_err());
        detail["operations"][0]["operation"]["readOnly"]=json!(true);
        detail["operations"][0]["operation"]["name"]=json!("get_x()");
        assert!(accounting_read(&req,&detail).is_err());
    }
    // On Windows, writing to and reading from a CLI each take a worker of the
    // blocking pool. tokio 1.52.0 counted one idle worker twice, so the read
    // took it and the question it was waiting for was never sent.
    #[test]
    fn a_question_is_sent_even_while_its_answer_is_awaited(){
        for _ in 0..40 {
            let runtime=tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
            let answered=runtime.block_on(async {
                tokio::task::spawn_blocking(||()).await.unwrap();
                tokio::time::sleep(Duration::from_millis(5)).await;
                let (ask,asked)=std::sync::mpsc::channel::<()>();
                let answer=tokio::task::spawn_blocking(move||asked.recv_timeout(Duration::from_secs(5)).is_ok());
                let question=tokio::task::spawn_blocking(move||ask.send(()).is_ok());
                let answered=answer.await.unwrap();
                question.await.unwrap();
                answered
            });
            assert!(answered,"the question waited behind its own answer");
        }
    }
    #[tokio::test]
    async fn read_via_private_pipe_checks_identity_catalog_and_scoped_receipt(){
        let fixture=Path::new(env!("CARGO_MANIFEST_DIR")).join("../tests/fixtures/agent-hub-mcp.cjs");
        let req=json!({"key":"demo","query":"bookRead","user":"one","entity":"entity","profile":"OWNER_FULL",
            "code":"accounting:GET:/demo","revision":"v1","params":{"legalEntityId":"entity","bookId":"demo"}});
        for scenario in ["ok","changed","stale"] {
            let mut child=Command::new("node").arg(&fixture).arg(scenario)
                .stdin(Stdio::piped()).stdout(Stdio::piped()).kill_on_drop(true).spawn().unwrap();
            let mut input=child.stdin.take().unwrap();
            let mut lines=BufReader::new(child.stdout.take().unwrap()).lines();
            let answer=timeout(Duration::from_secs(12),read(&req,&mut input,&mut lines,Path::new("."))).await.unwrap();
            drop(input);
            assert!(timeout(Duration::from_secs(5),child.wait()).await.unwrap().unwrap().success());
            match scenario {
                "ok"=>assert_eq!(answer.unwrap()["data"]["value"]["rows"][0]["total"],1000),
                "changed"=>assert!(answer.unwrap_err().contains("Kết nối nghiệp vụ đã đổi")),
                _=>assert!(answer.unwrap_err().contains("Không xác nhận được kết quả")),
            }
        }
    }
    #[test]
    fn tool_family_must_be_unique_and_readable(){
        let mut status=json!({"tools":{"demo_gioi_thieu":{},"demo_tra_cuu":{},"demo_xem_nghiep_vu":{}}});
        assert!(resolve(&status,"tra_cuu").is_err());
        status["tools"]["demo_tra_cuu"]=json!({"annotations":{"readOnlyHint":true}});
        assert_eq!(resolve(&status,"tra_cuu").unwrap(),"demo_tra_cuu");
        assert!(resolve(&status,"xem_tra_cuu").is_err());
        status["tools"]["demo_tra_cuu"]=json!({"annotations":{"readOnlyHint":false}});
        assert!(resolve(&status,"tra_cuu").is_err());
        for name in ["gioi_thieu","tra_cuu","xem_nghiep_vu"] {status["tools"][name]=json!({});}
        assert!(resolve(&status,"gioi_thieu").is_err());
    }
}
