export type Pasted = Record<string, string>;
export type DraftFiles = {files?:string[]; pasted?:Pasted};
export const imagePath = (name:string)=>/\.(png|jpe?g|webp|gif)$/i.test(name);
export const isClip = (name:string)=>name.startsWith('clipboard:');
export const fileLabel = (path:string)=>isClip(path)?'Ảnh đã dán':path.split(/[\\/]/).pop()||path;
export const maxImageBytes = 8 * 1024 * 1024;
const mime = /^image\/(png|jpeg|webp|gif)$/i;

export function splitFiles({files=[],pasted={}}:DraftFiles){
  const paths=files.filter(f=>!isClip(f));
  const clips=files.filter(isClip).map(f=>pasted[f]);
  if(clips.some(c=>!c))throw Error('Ảnh dán không còn trong bản nháp. Hãy dán lại.');
  return {paths,images:paths.filter(imagePath),pasted:clips};
}

/** What the person wrote and the files that go with it. */
export type Message = {text:string} & DraftFiles;
/** What the AI reads: the message, then where its files are. A pasted picture has no place to name. */
export const wordsOf=({text,files=[]}:Message)=>{
  const paths=files.filter(f=>!isClip(f));
  return text+(paths.length?'\n\nTệp đính kèm:\n'+paths.map(f=>JSON.stringify(f)).join('\n'):'');
};
/** The same message as it stands in the conversation. */
export const shownAs=({text,files=[]}:Message)=>files.length?text+'\n'+files.map(fileLabel).join(' · '):text;
/** The first of these messages as one, up to where their files are too many for one message. */
export function together(messages:Message[],start:Message={text:''}){
  let all=start,taken=0;
  for(const m of messages){
    try{all={text:[all.text,m.text].filter(Boolean).join('\n\n'),...(m.files?.length?appendFiles(all,m.files,m.pasted):{files:all.files,pasted:all.pasted})}}
    catch{break}
    taken++;
  }
  return {all,taken};
}

export function withoutFile({files=[],pasted={}}:DraftFiles,path:string){
  const keep={...pasted};
  delete keep[path];
  return {files:files.filter(f=>f!==path),pasted:keep};
}

export function appendFiles(draft:DraftFiles,paths:string[],clips:Pasted={}){
  const files=[...new Set([...(draft.files||[]),...paths,...Object.keys(clips)])];
  if(files.length>6)throw Error('Mỗi lượt tối đa 6 tệp.');
  const pasted={...draft.pasted,...clips};
  let total=0;
  for(const value of Object.values(pasted)){
    const data=value.split(',',2)[1]||'';
    total+=data.length*3/4-(data.endsWith('==')?2:data.endsWith('=')?1:0);
  }
  if(total>2*maxImageBytes)throw Error('Tổng ảnh dán tối đa 16 MB. Hãy chọn tệp bằng kẹp giấy.');
  return {files,pasted};
}

// Read only the files that came with the user's paste event.
export async function readPastedImages(files:File[]):Promise<Pasted>{
  if(files.length>6)throw Error('Mỗi lượt tối đa 6 tệp.');
  if(files.some(file=>!mime.test(file.type)))throw Error('Có thể dán PNG, JPEG, GIF hoặc WebP. Với tài liệu, hãy kéo thả hoặc dùng kẹp giấy.');
  if(files.some(file=>!file.size||file.size>maxImageBytes)||files.reduce((n,f)=>n+f.size,0)>2*maxImageBytes)
    throw Error('Mỗi ảnh dán tối đa 8 MB, tổng 16 MB. Hãy dùng kẹp giấy cho ảnh lớn hơn.');
  const result:Pasted={};
  for(const file of files){
    const url=await new Promise<string>((resolve,reject)=>{
      const reader=new FileReader();
      reader.onload=()=>resolve(String(reader.result));
      reader.onabort=reader.onerror=()=>reject(Error('Không đọc được ảnh đã dán.'));
      reader.readAsDataURL(file);
    });
    const image=new Image();
    image.src=url;
    try{await image.decode()}catch{throw Error('Ảnh trong bộ nhớ tạm không hợp lệ.')}
    result['clipboard:'+crypto.randomUUID()]=url;
  }
  return result;
}
