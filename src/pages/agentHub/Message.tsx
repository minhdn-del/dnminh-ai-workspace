import { Fragment, memo, useDeferredValue, useLayoutEffect, useRef, useState, type ReactNode } from 'react';
import type {MarkedToken,Token,Tokens} from 'marked';
import {openUrl} from '@tauri-apps/plugin-opener';
import {tableText,tokenize,webLink} from './chatMarkdown';
import { Check, ChevronDown, CodeXml, Copy, WrapText } from 'lucide-react';
import { writeText } from '@tauri-apps/plugin-clipboard-manager';
import { diffType } from './messageParts';
import { tell } from './hub';
import './message.css';

// Only style short, complete lines. All output remains React text, including HTML.
const tokens = /(\/\/.*|"(?:[^"\\]|\\.)*"|'(?:[^'\\]|\\.)*'|`[^`]*`|\b(?:function|export|type|class|const|let|var|import|from|default|async|await|return|if|else|throw|new|for|of|in|true|false|null|undefined|interface|def|fn|pub|use|mut|match|struct|try|catch|void|number|string|boolean)\b|\b\d+(?:\.\d+)?\b|\b[A-Za-z_$][\w$]*(?=\())/g;
function paint(text: string) {
  if (text.length > 600) return text;
  return text.split(tokens).map((piece, index) => {
    if (index % 2 === 0) return piece;
    const kind = piece.startsWith('//') ? 'comment' : /^["'`]/.test(piece) ? 'string'
      : /^\d/.test(piece) ? 'number' : /^(?!if$|for$|catch$)\w/.test(piece) && text.includes(piece + '(') ? 'fn' : 'keyword';
    return <span className={'dh-token-' + kind} key={index}>{piece}</span>;
  });
}
const Source = memo(function Source({text, language}: {text: string; language: string}) {
  if (text.length > 24_000) return <code>{text}</code>;
  const lines = text.replace(/\r?\n$/, '').split(/\r?\n/);
  if (lines.length > 400) return <code>{text}</code>;
  const diff = /^(diff|patch)$/i.test(language);
  const color = /^(tsx?|jsx?|javascript|typescript|json|rs|rust|py|python|java|css)$/i.test(language);
  return <code>{lines.map((line, i) =>
    <span className={'dh-code-row ' + (diff ? diffType(line) : '')} key={i} data-n={i+1}>
      <span>{color ? paint(line) : line}{i < lines.length - 1 ? '\n' : ''}</span>
    </span>)}</code>;
});

function Snippet({language, text}: {language: string; text: string}) {
  const [folded, fold] = useState(false);
  const [wrap, setWrap] = useState(false);
  const [copied, setCopied] = useState(false);
  const name = /^(diff|patch)$/i.test(language) ? 'Thay đổi' : new Map([
    ['ts', 'TypeScript'], ['js', 'JavaScript'], ['tsx', 'TSX'], ['jsx', 'JSX'], ['py', 'Python'], ['rs', 'Rust'], ['json','JSON'],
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
      <button onClick={() => setWrap(!wrap)} title="Ngắt dòng" aria-label="Ngắt dòng" aria-pressed={wrap}><WrapText/></button>
      <button onClick={copy} aria-label="Sao chép mã" title="Sao chép mã">
        {copied ? <Check/> : <Copy/>}<span aria-live="polite">{copied ? 'Đã chép' : 'Sao chép'}</span>
      </button>
    </header>
    {!folded && <pre tabIndex={0} aria-label={name} className={wrap ? 'wrap' : ''}>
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

function renderTokens(tokens:Token[],depth=0):ReactNode{
  if(depth>24)return tokens.map(t=>t.raw).join('');
  return tokens.map((token,i)=><Fragment key={i}>{renderToken(token as MarkedToken,depth)}</Fragment>);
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
    case 'codespan':return <code>{t.text}</code>;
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
      if(!url)return <span title={t.href}>{label}</span>;
      return <a href={url} title={url} onAuxClick={e=>e.preventDefault()}
        onClick={e=>{e.preventDefault();void openUrl(url).catch(()=>tell('Không mở được liên kết.'))}}>{label}</a>;
    }
    case 'html':return /^<br\s*\/?>$/i.test(t.raw)?<br/>:t.raw;
  }
}

const RichAnswer=memo(function RichAnswer({text}:{text:string}){
  const tokens=tokenize(text);
  if(!tokens)return <div className="dh-response">{text}</div>;
  return <div className="dh-response dn-rich">{renderTokens(tokens)}</div>;
});
export const Message=memo(function Message({text,follow}:{text:string;follow?:()=>void}){
  const deferred=useDeferredValue(text);
  useLayoutEffect(()=>{follow?.()},[deferred,follow]);
  return <RichAnswer text={deferred}/>;
});
