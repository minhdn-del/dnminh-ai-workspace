import { createContext, Fragment, memo, useContext, useDeferredValue, useLayoutEffect, useMemo, useRef, useState, type ReactNode } from 'react';
import type {MarkedToken,Token,Tokens} from 'marked';
import {openUrl} from '@tauri-apps/plugin-opener';
import {tableText,tokenize,webLink} from './chatMarkdown';
import { Check, ChevronDown, CodeXml, Copy, Eye, WrapText } from 'lucide-react';
import { writeText } from '@tauri-apps/plugin-clipboard-manager';
import { diffType } from './messageParts';
import { tell } from './hub';
import {AnswerImage,FileName,useFileHost} from './files';
import {fileRef,isPicture} from './fileRef';
import {paint,paintable} from './paint';
import {CodePreview,previewKind} from './preview';
import './message.css';

/** Set around the block that is still being written: it is shown as code, not drawn again at every word. */
export const Writing = createContext(false);
const CodeLine = memo(function CodeLine({line, n, last, diff, color}: {line: string; n: number; last: boolean; diff: boolean; color: boolean}) {
  return <span className={'dh-code-row ' + (diff ? diffType(line) : '')} data-n={n}>
    <span>{color ? paint(line) : line}{last ? '' : '\n'}</span>
  </span>;
});
const Source = memo(function Source({text, language}: {text: string; language: string}) {
  if (text.length > 24_000) return <code>{text}</code>;
  const lines = text.replace(/\r?\n$/, '').split(/\r?\n/);
  if (lines.length > 400) return <code>{text}</code>;
  const diff = /^(diff|patch)$/i.test(language);
  const color = paintable(language);
  return <code>{lines.map((line, i) => <CodeLine key={i} line={line} n={i+1} last={i === lines.length - 1} diff={diff} color={color}/>)}</code>;
});

function Snippet({language, text}: {language: string; text: string}) {
  const [folded, fold] = useState(false);
  const [wrap, setWrap] = useState(false);
  const [copied, setCopied] = useState(false);
  const kind = previewKind(language);
  const [picked, see] = useState(kind === 'mermaid');
  const writing = useContext(Writing);
  const seen = picked && !writing;
  const name = /^(diff|patch)$/i.test(language) ? 'Thay đổi' : new Map([
    ['ts', 'TypeScript'], ['js', 'JavaScript'], ['tsx', 'TSX'], ['jsx', 'JSX'], ['py', 'Python'], ['rs', 'Rust'], ['json','JSON'], ['html','HTML'], ['svg','SVG'], ['mermaid','Sơ đồ'],
  ]).get(language.toLowerCase()) || language || 'Mã';
  async function copy() {
    try {
      await writeText(text);
      setCopied(true);
      window.setTimeout(() => setCopied(false), 1400);
    } catch {
      tell('Không sao chép được đoạn mã. Hãy chọn văn bản để sao chép.');
    }
  }
  return <section className="dh-snippet">
    <header>
      <button aria-expanded={!folded} onClick={() => fold(!folded)} title={folded ? 'Mở đoạn mã' : 'Thu gọn đoạn mã'}>
        <CodeXml/><span>{name}</span><ChevronDown/>
      </button>
      {kind && !folded && <button onClick={() => see(!seen)} title={seen ? 'Xem mã' : 'Xem trước'}>{seen ? <CodeXml/> : <Eye/>}<span>{seen ? 'Mã' : 'Xem trước'}</span></button>}
      <button onClick={() => setWrap(!wrap)} title="Ngắt dòng" aria-label="Ngắt dòng" aria-pressed={wrap}><WrapText/></button>
      <button onClick={copy} aria-label="Sao chép mã" title="Sao chép mã">
        {copied ? <Check/> : <Copy/>}<span aria-live="polite">{copied ? 'Đã chép' : 'Chép'}</span>
      </button>
    </header>
    {!folded && kind && seen ? <CodePreview kind={kind} text={text}/> : !folded && <pre tabIndex={0} aria-label={name} className={wrap ? 'wrap' : ''}>
      <Source text={text} language={language}/>
    </pre>}
  </section>;
}

function AnswerTable({token,depth}:{token:Tokens.Table;depth:number}){
  const ref=useRef<HTMLTableElement>(null);
  const [copied,show]=useState(false);
  async function copy(){
    const table=ref.current;
    if(!table)return;
    const rows=Array.from(table.rows,row=>Array.from(row.cells,cell=>cell.innerText));
    try{
      await writeText(tableText(rows));
      show(true);window.setTimeout(()=>show(false),1500);
    }catch{tell('Không chép được bảng. Hãy chọn nội dung để sao chép.')}
  }
  function cells(values:Tokens.TableCell[],head=false){
    const Tag=head?'th':'td';
    return values.map((cell,i)=><Tag key={i} scope={head?'col':undefined} style={{textAlign:cell.align||'left'}}>
      {renderTokens(cell.tokens,depth+1)}
    </Tag>);
  }
  return <section className="dn-table">
    <button type="button" title="Sao chép để dán vào Excel hoặc Google Sheets" onClick={copy}>
      {copied?<Check/>:<Copy/>}<span aria-live="polite">{copied?'Đã chép':'Sao chép bảng'}</span>
    </button>
    <div tabIndex={0} role="region" aria-label="Bảng dữ liệu">
      <table ref={ref}><thead><tr>{cells(token.header,true)}</tr></thead>
        <tbody>{token.rows.map((row,i)=><tr key={i}>{cells(row)}</tr>)}</tbody>
      </table>
    </div>
  </section>;
}

export function renderTokens(tokens:Token[],depth=0):ReactNode{
  if(depth>24)return tokens.map(t=>t.raw).join('');
  return tokens.map((token,i)=><Fragment key={i}>{renderToken(token as MarkedToken,depth)}</Fragment>);
}
/** Links write a space in a path as %20. */
const unescaped=(href:string)=>{try{return decodeURIComponent(href)}catch{return href}};
/** A picture on this computer is shown only where there is a session folder to read it from. */
function LocalImage({path,label,children}:{path:string;label:string;children:ReactNode}){
  return useFileHost()?<AnswerImage path={path} label={label}/>:<>{children}</>;
}
function renderToken(t:MarkedToken,depth:number):ReactNode{
  const children=(tokens:Token[])=>renderTokens(tokens,depth+1);
  switch(t.type){
    case 'space':case 'def':return null;
    case 'text':return t.tokens?children(t.tokens):t.text;
    case 'escape':return t.text;
    case 'strong':return <strong>{children(t.tokens)}</strong>;
    case 'em':return <em>{children(t.tokens)}</em>;
    case 'del':return <del>{children(t.tokens)}</del>;
    case 'codespan':{
      const file=fileRef(t.text);
      return file?<FileName file={file}><code>{t.text}</code></FileName>:<code>{t.text}</code>;
    }
    case 'code':return <Snippet text={t.text} language={(t.lang||'').split(/\s/,1)[0].slice(0,36)}/>;
    case 'br':return <br/>;
    case 'hr':return <hr/>;
    case 'heading':{
      const Heading=(['h1','h2','h3','h4','h5','h6'] as const)[t.depth-1]||'h3';
      return <Heading>{children(t.tokens)}</Heading>;
    }
    case 'paragraph':return <p>{children(t.tokens)}</p>;
    case 'blockquote':return <blockquote>{children(t.tokens)}</blockquote>;
    case 'list':return t.ordered?<ol start={t.start||1}>{children(t.items)}</ol>:<ul>{children(t.items)}</ul>;
    case 'list_item':return <li className={t.task?'dn-task':undefined}>{children(t.tokens)}</li>;
    case 'checkbox':return <input type="checkbox" disabled checked={t.checked}/>;
    case 'table':return <AnswerTable token={t} depth={depth}/>;
    case 'link':case 'image':{
      const url=webLink(t.href);
      const label=t.type==='image'?(t.text||'Hình ảnh'):children(t.tokens);
      if(!url){
        const file=fileRef(unescaped(t.href));
        const text=<span title={t.href}>{label}</span>;
        if(!file)return text;
        return t.type==='image'&&isPicture(file.path)?<LocalImage path={file.path} label={t.text}>{text}</LocalImage>:<FileName file={file}>{text}</FileName>;
      }
      return <a href={url} title={url} onAuxClick={e=>e.preventDefault()}
        onClick={e=>{e.preventDefault();void openUrl(url).catch(()=>tell('Không mở được liên kết.'))}}>{label}</a>;
    }
    case 'html':return /^<br\s*\/?>$/i.test(t.raw)?<br/>:t.raw;
  }
}

const RichAnswer=memo(function RichAnswer({text}:{text:string}){
  const tokens=useMemo(()=>tokenize(text),[text]);
  if(!tokens)return <div className="dh-response">{text}</div>;
  return <div className="dh-response dn-rich">{renderTokens(tokens)}</div>;
});
export const Message=memo(function Message({text,follow}:{text:string;follow?:()=>void}){
  const deferred=useDeferredValue(text);
  useLayoutEffect(()=>{follow?.()},[deferred,follow]);
  return <RichAnswer text={deferred}/>;
});
