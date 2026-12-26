import {useEffect,useMemo,useState} from 'react';

export type PreviewKind='mermaid'|'html'|'svg';
/** What a code block or a file can be shown as, from its language or its ending. */
export function previewKind(name:string):PreviewKind|undefined{
  const word=name.toLowerCase();
  return word==='mermaid'||word==='mmd'?'mermaid':word==='html'||word==='htm'?'html':word==='svg'?'svg':undefined;
}

const LIMIT=2_000_000;
/** Nothing from outside the text itself is loaded, so a page cannot report that it was opened. */
const policy="default-src 'none'; style-src 'unsafe-inline'; img-src data: blob:; font-src data:; media-src data:";
export const sealed=(html:string)=>`<!doctype html><meta charset="utf-8"><meta http-equiv="Content-Security-Policy" content="${policy}"><base target="_blank">${html}`;
/** A picture is drawn by the browser as an image: scripts and links inside it are dead. */
export const svgImage=(svg:string)=>'data:image/svg+xml;charset=utf-8,'+encodeURIComponent(
  /<svg[^>]*\sxmlns=/i.test(svg)?svg:svg.replace(/<svg/i,'<svg xmlns="http://www.w3.org/2000/svg"'));

function Page({html}:{html:string}){
  // The frame has no script, no form, no popup and an origin of its own. A second load means a link was followed: back to the page.
  const [turn,again]=useState({loads:0,key:0});
  useEffect(()=>again(last=>({loads:0,key:last.key+1})),[html]);
  return <iframe key={turn.key} className="dn-page" title="Xem trước trang" sandbox="" referrerPolicy="no-referrer" srcDoc={sealed(html)}
    onLoad={()=>again(last=>last.loads?{loads:0,key:last.key+1}:{...last,loads:1})}/>;
}

let turn=0;
function useDiagram(text:string){
  const [state,set]=useState<{svg?:string;failed?:boolean}>({});
  useEffect(()=>{
    let ignore=false;
    // An answer still being written changes many times a second; the drawing waits for a pause.
    const timer=window.setTimeout(()=>void (async()=>{
      const id='dn-diagram-'+ ++turn;
      try{
        const {default:mermaid}=await import('mermaid');
        const light=document.documentElement.dataset.theme==='light';
        mermaid.initialize({startOnLoad:false,securityLevel:'strict',theme:light?'neutral':'dark',fontFamily:'Segoe UI, sans-serif',htmlLabels:false,flowchart:{htmlLabels:false}});
        await mermaid.parse(text);
        const {svg}=await mermaid.render(id,text);
        if(!ignore)set({svg});
      }catch{
        document.getElementById('d'+id)?.remove();
        if(!ignore)set({failed:true});
      }
    })(),250);
    return ()=>{ignore=true;window.clearTimeout(timer)};
  },[text]);
  return state;
}
function Diagram({text}:{text:string}){
  const {svg,failed}=useDiagram(text);
  const src=useMemo(()=>svg&&svgImage(svg),[svg]);
  if(src)return <div className="dn-drawn"><img src={src} alt="Sơ đồ"/></div>;
  return <p className="dn-view-note dn-drawn">{failed?'Chưa vẽ được sơ đồ này. Bấm Mã để xem nội dung.':'Đang vẽ sơ đồ…'}</p>;
}
function Drawing({svg}:{svg:string}){
  const [bad,fail]=useState(false);
  useEffect(()=>fail(false),[svg]);
  if(bad)return <p className="dn-view-note dn-drawn">Hình này chưa đủ hoặc bị lỗi. Bấm Mã để xem nội dung.</p>;
  return <div className="dn-drawn"><img src={svgImage(svg)} alt="Hình SVG" onError={()=>fail(true)}/></div>;
}

/** Shows what the code looks like. It never runs any of it. */
export function CodePreview({kind,text}:{kind:PreviewKind;text:string}){
  if(text.length>LIMIT)return <p className="dn-view-note dn-drawn">Nội dung quá dài để xem trước.</p>;
  return kind==='html'?<Page html={text}/>:kind==='svg'?<Drawing svg={text}/>:<Diagram text={text}/>;
}
