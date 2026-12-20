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
    let tool=resolve(&rows[0],name)?;
    let result=codex::rpc(input,out,12,"mcpServer/tool/call", json!({
        "threadId":id,"server":server,"tool":tool,"arguments":args
    })).await.map_err(|_|"Không gọi được công cụ đọc. Kiểm tra quyền, đăng nhập và phiên bản CLI.")?;
    if result["isError"]==true {return Err("Cổng từ chối tra cứu. Kiểm tra quyền và các tham số theo mẫu.".into())}
    if result.to_string().len()>1_000_000 {return Err("Kết quả quá dài. Hãy thu hẹp phạm vi tra cứu.".into())}
    let data=if !result["structuredContent"].is_null(){result["structuredContent"].clone()}else{
        let content=result["content"].as_array().ok_or("Thiếu nội dung phản hồi.")?;
        if content.len()!=1 || content[0]["type"]!="text" {return Err("Không nhận được một kết quả dạng văn bản.".into())}
        let text=field(&content[0],"text");
        if text.trim().is_empty(){return Err("Không có dữ liệu trả về.".into())}
        serde_json::from_str(text).unwrap_or_else(|_|json!(text))
    };
    Ok(json!({"tool":tool,"data":data}))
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
