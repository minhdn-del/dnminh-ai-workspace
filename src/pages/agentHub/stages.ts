import {changed,type ActivityRow} from './activity';
import {baseName} from './fileRef';

/** The work done between two things the AI said, or one entry that stands on its own. */
export type Stage={kind:'work';n:number;source:string;rows:ActivityRow[]}|{kind:'row';n:number;row:ActivityRow};

/**
 * Cuts a turn where the AI speaks: its sentence first, then everything it did until the next one.
 * Reasoning belongs to the work around it. Sessions working side by side keep a group each.
 */
export function stages(rows:ActivityRow[]):Stage[]{
  const out:Stage[]=[];
  let open=new Map<string,ActivityRow[]>();
  for(const row of rows){
    if(row.tool||row.kind==='think'){
      const group=open.get(row.source);
      if(group){group.push(row);continue}
      const fresh=[row];
      open.set(row.source,fresh);
      out.push({kind:'work',n:row.n,source:row.source,rows:fresh});
      continue;
    }
    // The checklist moves along with the work and does not interrupt it.
    if(row.kind!=='plan')open=new Map();
    out.push({kind:'row',n:row.n,row});
  }
  return out;
}

/** The files a step names: "Sửa a.rs, b.rs và 2 tệp khác" is two names and two more. */
function filesOf(row:ActivityRow){
  const more=/ và (\d+) tệp khác$/.exec(row.text);
  const names=row.text.slice(0,more?.index).replace(/^(?:↳ )?(?:Đọc|Sửa|Ghi|Xem ảnh) /,'').split(', ').filter(Boolean);
  return {names,more:more?Number(more[1]):0};
}
/** One line for a stretch of work: "Đã đọc 2 tệp, sửa phi-giao.ts, thêm 4 dòng, bỏ 1 dòng, chạy 1 lệnh". */
export function summary(rows:ActivityRow[]){
  const work=rows.filter(row=>row.tool);
  if(!work.length)return 'Đã suy nghĩ';
  const of=(...tools:string[])=>work.filter(row=>tools.includes(row.tool!));
  const files=(list:ActivityRow[])=>{
    const names=new Set<string>();let more=0;
    for(const row of list){const found=filesOf(row);found.names.forEach(name=>names.add(name));more=Math.max(more,found.more)}
    return {names:[...names],count:names.size+more};
  };
  const parts:string[]=[];
  const add=(n:number,text:string)=>{if(n)parts.push(text)};
  const read=of('read'),edits=of('edit').filter(row=>row.kind!=='error');
  add(read.length,'đọc '+files(read).count+' tệp');
  add(of('search').length,'tìm '+of('search').length+' lần');
  if(edits.length){
    const {names,count}=files(edits);
    const total=edits.reduce((sum,row)=>{const {added,removed}=changed(row.detail);return {added:sum.added+added,removed:sum.removed+removed}},{added:0,removed:0});
    const fresh=count===1&&edits.every(row=>/^(?:↳ )?Ghi /.test(row.text));
    parts.push((fresh?'viết ':'sửa ')+(count===1?baseName(names[0]):count+' tệp')
      +(total.added?', thêm '+total.added+' dòng':'')+(total.removed?', bỏ '+total.removed+' dòng':''));
  }
  add(of('command').length,'chạy '+of('command').length+' lệnh');
  add(of('web').length,'tra web '+of('web').length+' lần');
  add(of('image').length,'xem '+of('image').length+' ảnh');
  const opened=of('agent').filter(row=>row.helper||/^(?:↳ )?(?:Mở phiên|Phiên) con/.test(row.text)).length;
  add(opened,'mở '+opened+' phiên con');
  const other=work.filter(row=>!['read','search','edit','command','web','image','agent'].includes(row.tool!)).length+of('agent').length-opened;
  add(other,'dùng công cụ '+other+' lần');
  const failed=work.filter(row=>row.kind==='error').length;
  // A failed edit changed nothing, so it is only counted as a failure.
  return (parts.length?'Đã '+parts.join(', '):'Đã thử '+failed+' việc')+(failed?', '+failed+' lỗi':'');
}

/** The checklist of the session itself, not of the sessions it opened. */
export const ownPlan=(rows:ActivityRow[])=>{
  for(let i=rows.length-1;i>=0;i--)if(rows[i].kind==='plan'&&!rows[i].source)return rows[i];
};
