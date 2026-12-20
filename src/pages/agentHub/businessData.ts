export type Lookup={loai:string;moTa:string};
export type Overview={
  nguoiDung:{ten:string};phapNhan:string;cheDo:string;noi:unknown;
  traCuu:Lookup[];quyen:unknown;
  nghiepVuGhi?:{moQuaCong?:unknown[];soLenh?:number;khongQuaCong?:number;canPhienThietBi?:number};
};
export type Param={type?:string;description?:string;enum?:Array<string|number|boolean>;format?:string};
export type Form={properties:Record<string,Param>;required?:string[]};
export type Query='overview'|'schema'|'lookup'|'catalog'|'command';
export type Receipt={tool:string;data:unknown};
export function object(value:unknown):value is Record<string,unknown>{
  return !!value&&typeof value==='object'&&!Array.isArray(value);
}
export function overview(value:unknown):Overview{
  if(!object(value)||!object(value.nguoiDung)||typeof value.nguoiDung.ten!=='string'||
    typeof value.phapNhan!=='string'||typeof value.cheDo!=='string'||!Array.isArray(value.traCuu)||
    !value.traCuu.every(x=>object(x)&&typeof x.loai==='string'&&typeof x.moTa==='string'))
    throw Error('Kết nối chưa trả đủ thông tin Mộc Sinh. Kiểm tra hồ sơ và cổng tra cứu.');
  return value as Overview;
}
export function formFor(data:unknown,code:string):Form{
  if(!object(data)||data.loai!==code||!object(data.schemaThamSo)||!object(data.schemaThamSo.properties)||
      !Object.values(data.schemaThamSo.properties).every(v=>object(v)&&(!v.enum||Array.isArray(v.enum))&&
        (!v.description||typeof v.description==='string'))||
      data.schemaThamSo.required!==undefined&&!Array.isArray(data.schemaThamSo.required))
    throw Error('Mẫu tham số không khớp. Hãy tải lại danh mục.');
  return data.schemaThamSo as Form;
}
export function values(form:Form, fields:Record<string,string>){
  const result:Record<string,string|number|boolean|Array<string|number|boolean>>=Object.create(null);
  for(const [name,spec] of Object.entries(form.properties)){
    const text=typeof fields[name]==='string'?fields[name].trim():'';
    if(!text){
      if(form.required?.includes(name))throw Error('Cần nhập '+name+'.');
      continue;
    }
    if(spec.type==='number'||spec.type==='integer'){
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
