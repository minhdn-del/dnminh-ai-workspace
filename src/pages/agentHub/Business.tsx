import { useEffect, useState } from 'react';
import { CircleCheck, Plug, Search, Store } from 'lucide-react';
import { writeText } from '@tauri-apps/plugin-clipboard-manager';
import { tableText } from './chatMarkdown';
import { available, connections, hub, useBoard, type Identity } from './hub';
import { signature } from './workspace';
import { formsFor, initialFields, object, overview, reports, values, type Form, type Overview, type Query, type Receipt } from './businessData';
import { searchKey } from './control';

const raw=(data:unknown)=>JSON.stringify(data,null,2);
function Result({data}:{data:unknown}){
  const [message,say]=useState('');
  const view=object(data)&&data.status==='completed'&&'value' in data?data.value:data;
  const rows=Array.isArray(view)?view:object(view)?Object.values(view).find(x=>Array.isArray(x)&&x.some(object)):undefined;
  const records=Array.isArray(rows)?rows.filter(object):[];
  const keys=[...new Set(records.slice(0,100).flatMap(row=>Object.keys(row)))].slice(0,64)
    .filter(k=>records.every(r=>typeof r[k]!=='object'||r[k]===null));
  if(!keys.length||!records.length)return <pre>{raw(data)}</pre>;
  const visible=records.slice(0,100);
  const cell=(r:Record<string,unknown>,key:string)=>Object.prototype.hasOwnProperty.call(r,key)?String(r[key]??''):'';
  async function copy(){
    try{
      await writeText(tableText([keys,...visible.map(r=>keys.map(k=>cell(r,k)))]));
      say('Đã chép '+visible.length+' dòng.');
    }catch{say('Không chép được bảng. Chọn dữ liệu để sao chép.')}
  }
  return <>
    <div className="cr-actions">
      <button className="outlined" onClick={()=>void copy()}>Sao chép bảng đang hiện</button>
      <small role="status">{message||('Hiện '+visible.length+' / '+records.length+' dòng trong trang.')}</small>
    </div>
    <div className="cr-table"><table><thead><tr>{keys.map(k=><th key={k}>{k}</th>)}</tr></thead>
      <tbody>{visible.map((r,i)=><tr key={i}>{keys.map(k=><td key={k} title={cell(r,k)}>{cell(r,k)||'—'}</td>)}</tr>)}</tbody></table></div>
    <details><summary>Phản hồi đầy đủ của trang này · {records.length} dòng</summary><pre>{raw(data)}</pre></details>
  </>;
}
function Reader({account}:{account:Identity}){
  const [servers,setServers]=useState<string[]>([]);
  const [key,choose]=useState(''),[error,warn]=useState(''),[busy,wait]=useState(false);
  const [info,save]=useState<Overview>(),[term,find]=useState(''),[code,select]=useState('');
  const [books,setBooks]=useState<ReturnType<typeof reports>>();
  const [forms,load]=useState<Form[]>([]),[variant,pick]=useState(0),[fields,edit]=useState<Record<string,string>>({});
  const form=forms[variant];
  const [result,show]=useState<Receipt>(),[command,setCommand]=useState('');
  const base={action:'connections',kind:account.kind,slot:account.slot,email:account.email,space:account.space};
  useEffect(()=>{
    let live=true;
    hub<{servers:Record<string,boolean>;missing?:string[]}>({...base,op:'list'}).then(data=>{
      if(!live)return;
      const list=Object.keys(data.servers).filter(k=>data.servers[k]&&!data.missing?.includes(k));
      if(!('codex_apps' in data.servers))list.push('codex_apps');
      setServers(list);choose(list.find(k=>/moc.?sinh|dnminh/i.test(k))||list[0]||'');
    }).catch(()=>{if(live)warn('Chưa đọc được cấu hình MCP.')});
    return ()=>{live=false};
  },[]);
  const reset=(keepReports=false)=>{show(undefined);warn('');load([]);pick(0);select('');edit({});if(!keepReports)setBooks(undefined)};
  async function query(query:Query, target='',offset?:number){
    if(!key||busy)return;
    wait(true);warn('');show(undefined);
    try{
      const params=(query==='lookup'||query==='bookRead')&&form?values(form,fields):undefined;
      const reply=await hub<Receipt>({...base,op:'business',confirm:true,key,query,code:target,params,offset,
        user:info?.nguoiDung.ma,entity:info?.phapNhan,profile:info?.cheDo,revision:form?.revision});
      if(query==='overview'){save(overview(reply.data));reset()}
      else if(query==='books'){
        const page=reports(reply.data);
        reset(true);setBooks(page);
      }else if(query==='schema'||query==='bookForm'){
        const next=formsFor(reply.data,target);
        const initial=next.map(f=>initialFields(f,info?.phapNhan||''));
        edit(initial[0]);pick(0);load(next);
      }else show(reply);
    }catch(e){warn(e instanceof Error?e.message:String(e))}
    finally{wait(false)}
  }
  const kinds=books?.items??info?.traCuu.filter(k=>searchKey(k.loai+' '+k.moTa).includes(searchKey(term)));
  const index=object(result?.data)&&object(result.data.conTiep)?result.data.conTiep.boQua:undefined;
  return <>
    <div className="cr-actions">
      <label>Máy chủ MCP<select disabled={busy} value={key} onChange={e=>{choose(e.target.value);save(undefined);reset()}}>
        {servers.map(s=><option key={s}>{s}</option>)}</select></label>
      <button className="primary" disabled={busy||!key} onClick={()=>{save(undefined);reset();void query('overview')}}><Plug/>Đọc quyền và danh mục</button>
      <button disabled={busy} onClick={()=>connections(account.slot)}>Quản lý kết nối</button>
    </div>
    <small>Chọn kết nối Mộc Sinh đã đăng nhập. Chỉ tra cứu trực tiếp qua CLI. Nội dung trả về không được thêm vào hội thoại hay ghi nhớ.</small>
    {busy&&<p role="status">Đang đọc từ máy chủ…</p>}
    {error&&<p role="alert">{error}</p>}
    {info&&<>
      <p className="cr-principal"><CircleCheck/> {info.nguoiDung.ten} · {info.cheDo} · {info.phapNhan}</p>
      <div className="cr-split">
        <section className="cr-panel">
          <h3><Search/> {books?'Kế toán':'Tra cứu'} · {kinds?.length}</h3>
          <label>Tìm theo tên hoặc nội dung<input maxLength={240} value={term} placeholder="Ví dụ, tồn kho" disabled={busy} onChange={e=>{find(e.target.value);reset()}}/></label>
          <div className="cr-actions">
            <button className="outlined" disabled={busy} onClick={()=>void query('books',term)}>Tìm báo cáo kế toán</button>
            {books&&<button disabled={busy} onClick={()=>{find('');reset()}}>Về tra cứu</button>}
            {books?.next!==undefined&&<button disabled={busy} onClick={()=>void query('books',term,books.next)}>Trang báo cáo tiếp</button>}
          </div>
          {books&&!books.items.length&&<small>Trang này không có báo cáo được phép đọc.</small>}
          <label>Loại tra cứu<select value={code} disabled={busy} onChange={e=>{
            reset(true);const value=e.target.value;select(value);if(value)void query(books?'bookForm':'schema',value);
          }}><option value="">Chọn loại tra cứu</option>
            {kinds?.map(x=><option value={x.loai} key={x.loai}>{books?x.moTa:x.loai+' · '+x.moTa}</option>)}
          </select></label>
          {code&&<p>{kinds?.find(x=>x.loai===code)?.moTa}</p>}
          {forms.length>1&&<label>Mẫu tham số<select value={variant} disabled={busy} onChange={e=>{
            const index=Number(e.target.value);show(undefined);warn('');pick(index);edit(initialFields(forms[index],info.phapNhan));
          }}>{forms.map((f,i)=><option key={i} value={i}>{i+1} · {Object.entries(f.properties)
              .filter(([,v])=>v.const!==undefined).map(([k,v])=>k+' = '+v.const).join(', ')||f.required?.join(', ')||'Tùy chọn'}</option>)}</select></label>}
          {form&&<form onSubmit={e=>{e.preventDefault();void query(books?'bookRead':'lookup',code)}}>
            {Object.entries(form.properties).map(([name,v])=>{
              const options=v.enum||(v.type==='boolean'?[true,false]:undefined);
              const props={value:fields[name]||'',disabled:busy||name==='legalEntityId'||v.const!==undefined,required:form.required?.includes(name),onChange:(e:{target:{value:string}})=>{show(undefined);edit({...fields,[name]:e.target.value})}};
              return <label key={name}>{name}{props.required?' *':''}
                {options?<select {...props}><option value="">Chọn</option>{options.map(o=><option key={String(o)}>{String(o)}</option>)}</select>:
                  <input {...props} type={v.format==='date'?'date':'text'} placeholder={v.type==='array'?'Ngăn cách bằng dấu phẩy':v.description}/>}
              </label>;
            })}
            <button type="submit" disabled={busy} className="primary">Tra cứu</button>
          </form>}
        </section>
        <section className="cr-panel">
          <h3>Phạm vi kết nối</h3>
          <details><summary>Địa điểm và quyền</summary><pre>{raw({noi:info.noi,quyen:info.quyen})}</pre></details>
          {info.nghiepVuGhi&&<p>{Number(info.nghiepVuGhi.moQuaCong?.length)||0} nghiệp vụ mở qua cổng · {Number(info.nghiepVuGhi.canPhienThietBi)||0} cần thiết bị</p>}
          <button className="outlined" disabled={busy} onClick={()=>void query('catalog')}>Xem danh mục nghiệp vụ</button>
          <label>Mã nghiệp vụ<input value={command} maxLength={64} disabled={busy} onChange={e=>{show(undefined);setCommand(e.target.value.toUpperCase())}}/></label>
          <button className="outlined" disabled={busy||!command} onClick={()=>void query('command',command)}>Xem điều kiện ghi</button>
          <small>Quyền thực hiện do máy chủ kiểm tra. Màn này không gửi giao dịch.</small>
        </section>
      </div>
      {result&&<section className="cr-panel"><h3>{result.tool}</h3><Result data={result.data}/>
        {typeof index==='number'&&Number.isSafeInteger(index)&&result.tool.endsWith('tra_cuu')&&
          <button className="outlined" disabled={busy} onClick={()=>void query('lookup',code,index)}>Trang tiếp theo</button>}
        <small>Kết quả có thể còn trang tiếp theo. Kiểm tra thông tin phân trang trước khi tổng hợp.</small></section>}
    </>}
  </>;
}
export function Business(){
  const {accounts}=useBoard();
  const choices=accounts.filter(a=>a.kind==='codex'&&a.slot!=='desktop'&&a.email&&available(a));
  const [selected,pick]=useState('');
  const account=choices.find(a=>signature(a)===selected);
  return <section className="cr-panel cr-business">
    <h3><Store/> Mộc Sinh</h3>
    <label>Hồ sơ Codex CLI<select value={account?selected:''} onChange={e=>pick(e.target.value)}>
      <option value="">Chọn tài khoản</option>
      {choices.map(a=><option value={signature(a)} key={a.slot}>{a.slot.toUpperCase()} · {a.email}</option>)}
    </select></label>
    {!choices.length&&<p>Cần đăng nhập hồ sơ Codex CLI để dùng kết nối Mộc Sinh.</p>}
    {account&&<Reader key={selected} account={account}/>}
  </section>;
}
