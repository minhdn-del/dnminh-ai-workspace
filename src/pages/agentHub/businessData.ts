export type Lookup={loai:string;moTa:string};
export type Overview={
  nguoiDung:{ten:string;ma:string};phapNhan:string;cheDo:string;noi:unknown;
  traCuu:Lookup[];quyen:unknown;
  nghiepVuGhi?:{moQuaCong?:unknown[];soLenh?:number;khongQuaCong?:number;canPhienThietBi?:number};
};
type Scalar=string|number|boolean;
export type Param={type?:string;description?:string;enum?:Scalar[];const?:Scalar;format?:string};
export type Form={properties:Record<string,Param>;required?:string[];revision?:string};
export type Query='overview'|'schema'|'lookup'|'catalog'|'command'|'books'|'bookForm'|'bookRead';
export type Receipt={tool:string;data:unknown};
export function object(value:unknown):value is Record<string,unknown>{
  return !!value&&typeof value==='object'&&!Array.isArray(value);
}
export function overview(value:unknown):Overview{
  if(!object(value)||!object(value.nguoiDung)||typeof value.nguoiDung.ten!=='string'||
    typeof value.nguoiDung.ma!=='string'||!value.nguoiDung.ma||
    typeof value.phapNhan!=='string'||typeof value.cheDo!=='string'||!Array.isArray(value.traCuu)||
    !value.traCuu.every(x=>object(x)&&typeof x.loai==='string'&&typeof x.moTa==='string'))
    throw Error('Kết nối chưa trả đủ thông tin Mộc Sinh. Kiểm tra hồ sơ và cổng tra cứu.');
  return value as Overview;
}
export function reports(value:unknown){
  if(!object(value)||!Array.isArray(value.operations)||object(value.accounting)&&value.accounting.unavailable)
    throw Error('Chưa đọc được danh mục Kế toán. Kiểm tra kết nối và quyền của hồ sơ.');
  const items:Lookup[]=[];
  for(const op of value.operations){
    if(object(op)&&op.kind==='accounting'&&op.namespace==='accounting'&&op.available===true&&op.readOnly===true&&
      typeof op.id==='string'&&op.id.startsWith('accounting:GET:')&&typeof op.title==='string')
      items.push({loai:op.id,moTa:op.title});
  }
  const next=typeof value.nextOffset==='number'&&Number.isSafeInteger(value.nextOffset)&&
    value.nextOffset>Number(value.offset??0)?value.nextOffset:undefined;
  return {items,next};
}
const scalar=(value:unknown):value is Scalar=>typeof value==='string'||typeof value==='number'||typeof value==='boolean';
const mismatch=()=>Error('Mẫu tham số không khớp. Hãy tải lại danh mục.');
// Keep alternatives separate so a query never includes stale fields from a
// previous selection. Only simple input fields are supported by the gateway.
function branches(node:unknown,depth=0):Form[]{
  if(!object(node)||depth>5)throw mismatch();
  const fields=node.properties??{};
  if(!object(fields)||Object.keys(fields).length>80||
    !Object.values(fields).every(v=>object(v)&&(v.enum===undefined||Array.isArray(v.enum)&&v.enum.every(scalar))&&
      (v.const===undefined||scalar(v.const))&&(v.description===undefined||typeof v.description==='string'))||
    node.required!==undefined&&(!Array.isArray(node.required)||!node.required.every(k=>typeof k==='string')))throw mismatch();
  let result:Form[]=[{properties:fields as Form['properties'],required:node.required as string[]|undefined}];
  function combine(other:Form[]){
    if(!other.length||result.length*other.length>24)throw mismatch();
    result=result.flatMap(x=>other.map(y=>{
      const properties={...x.properties};
      for(const [key,v] of Object.entries(y.properties)){
        if(Object.prototype.hasOwnProperty.call(properties,key)&&properties[key].const!==undefined&&v.const!==undefined&&properties[key].const!==v.const)
          throw mismatch();
        Object.defineProperty(properties,key,{value:{...properties[key],...v},enumerable:true,configurable:true});
      }
      if(Object.keys(properties).length>80)throw mismatch();
      return {properties,required:[...new Set([...x.required||[],...y.required||[]])]};
    }));
  }
  for(const key of ['allOf','oneOf','anyOf']){
    const parts=node[key];
    if(parts===undefined)continue;
    if(!Array.isArray(parts)||!parts.length||parts.length>24)throw mismatch();
    if(key==='allOf')for(const part of parts)combine(branches(part,depth+1));
    else combine(parts.flatMap(part=>branches(part,depth+1)));
  }
  if(node.properties===undefined&&!node.allOf&&!node.oneOf&&!node.anyOf)throw mismatch();
  return result;
}
export function formsFor(data:unknown,code:string):Form[]{
  if(!object(data)||data.loai!==code)throw mismatch();
  const forms=branches(data.schemaThamSo);
  if(!code.startsWith('accounting:'))return forms;
  const revision=data.revision;
  if(typeof revision!=='string'||!revision)throw Error('Thiếu phiên bản danh mục Kế toán.');
  return forms.map(form=>({...form,revision}));
}
export function initialFields(form:Form,entity:string){
  const next:Record<string,string>=Object.create(null);
  for(const [name,spec] of Object.entries(form.properties)){
    if(name==='legalEntityId'){
      if(spec.const!==undefined&&spec.const!==entity)throw mismatch();
      next[name]=entity;
    }else if(spec.const!==undefined)next[name]=String(spec.const);
  }
  return next;
}
export function values(form:Form, fields:Record<string,string>){
  const result:Record<string,string|number|boolean|Array<string|number|boolean>>=Object.create(null);
  for(const [name,spec] of Object.entries(form.properties)){
    if(spec.const!==undefined){result[name]=spec.const;continue}
    const text=typeof fields[name]==='string'?fields[name].trim():'';
    if(!text){
      if(form.required?.includes(name))throw Error('Cần nhập '+name+'.');
      continue;
    }
    if(spec.enum){
      const selected=spec.enum.find(option=>String(option)===text);
      if(selected===undefined)throw Error('Cần chọn giá trị hợp lệ cho '+name+'.');
      result[name]=selected;
    }else if(spec.type==='number'||spec.type==='integer'){
      if(!/^-?\d+$/.test(text)||!Number.isSafeInteger(Number(text)))throw Error(name+' phải là số nguyên.');
      result[name]=Number(text);
    }else if(spec.type==='boolean'){
      if(text!=='true'&&text!=='false')throw Error('Chọn giá trị cho '+name+'.');
      result[name]=text==='true';
    }else if(spec.type==='array'){
      const items=text.split(',').map(t=>t.trim()).filter(Boolean);
      if(!items.length)throw Error('Nhập danh sách cho '+name+'.');
      result[name]=items;
    }else result[name]=text;
  }
  return result;
}
