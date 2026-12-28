/** A file an answer names, and the line it points at. */
export type FileRef={path:string;line?:number};

// A name with no folder in front needs an ending people really use, so `Math.max` and `console.log` stay code.
const endings=new RegExp('\\.(?:[cm]?[jt]sx?|json[5cl]?|mdx?|txt|csv|tsv|html?|css|s[ac]ss|less|vue|svelte|py|ipynb|rb|php|java|kts?|swift|go|rs|cc?|cpp|hh?|hpp|cs|sql|sh|ps1|bat|cmd|toml|ya?ml|xml|ini|conf|lock|gradle'
  +'|svg|png|jpe?g|gif|webp|pdf|docx?|xlsx?|pptx?|zip|7z|rar|gz|apk|aab|ipa|exe|msix?|dmg|iso|mp[34]|mov|wav)$','i');
const products=/^(?:node|next|nuxt|vue|react|express|three|alpine|chart|d3|discord|ember|backbone|deno|bun)\.js$/i;

export const baseName=(path:string)=>path.split(/[\\/]/).filter(Boolean).pop()||path;
export const isPicture=(path:string)=>/\.(?:png|jpe?g|gif|webp)$/i.test(path);

/** Reads `src/a.ts`, `src/a.ts:12`, `a.ts#L12`, `D:\app\a.ts` or a file:// address. Anything else is not a file. */
export function fileRef(raw:string):FileRef|undefined{
  let text=raw.trim();
  if(/^file:\/\/\//i.test(text)){
    try{text=decodeURIComponent(text.slice(8))}catch{return}
  }
  let line:number|undefined;
  const at=/(?::(\d{1,7})(?:[:-]\d{1,7})?|#L(\d{1,7})(?:-L?\d{1,7})?|\((\d{1,7})(?:,\s?\d{1,7})?\))$/.exec(text);
  if(at){line=Number(at[1]||at[2]||at[3])||undefined;text=text.slice(0,at.index)}
  // Git Bash writes D:\app as /d/app.
  text=text.replace(/^\/([a-z])\//i,(_,drive:string)=>drive.toUpperCase()+':/');
  const drive=/^[a-z]:[\\/]/i.test(text);
  if(!text||text.length>400||/[\u0000-\u001f"'`<>|*?{}$=;,]/.test(text)||(drive?text.slice(2):text).includes(':'))return;
  // A share on another computer, a web route, or a command with its arguments.
  if(/^(?:\\\\|\/)/.test(text)||(!drive&&/\s/.test(text))||/\s-/.test(text))return;
  const name=text.split(/[\\/]/).pop()||'';
  if(products.test(text))return;
  const inFolder=name.length<text.length;
  if(!(inFolder?/^.*[^.]\.(?=\w*[a-z])\w{1,10}$/i.test(name)&&!/\.(?:git|com|org|net|io|vn)$/i.test(name):endings.test(name)&&!/^\./.test(name)))return;
  return {path:text,...(line?{line}:{})};
}

/** The file a step worked on, when its label names exactly one: "Đọc src/a.ts" gives the verb and the file. */
export function stepFile(label:string):{verb:string;file:FileRef}|undefined{
  const said=/^((?:↳ )?(?:Đọc|Sửa|Ghi|Xem ảnh)) (.+)$/.exec(label);
  const file=said&&fileRef(said[2]);
  return said&&file?{verb:said[1],file}:undefined;
}
