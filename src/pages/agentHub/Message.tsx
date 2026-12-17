import { Fragment, memo, useState } from 'react';
import { Check, ChevronDown, CodeXml, Copy, WrapText } from 'lucide-react';
import { writeText } from '@tauri-apps/plugin-clipboard-manager';
import { diffType, splitMessage } from './messageParts';
import { tell } from './hub';
import './message.css';

function inline(text: string) {
  if (text.length > 12_000) return text;
  return text.split(/(`[^`\r\n]+`|\*\*[^*\r\n]+\*\*)/g).map((part, i) => {
    if (i % 2 === 0) return part;
    return part[0] === '`' ? <code key={i}>{part.slice(1, -1)}</code> : <strong key={i}>{part.slice(2, -2)}</strong>;
  });
}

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

export const Message = memo(function Message({text}: {text: string}) {
  return <div className="dh-response">
    {splitMessage(text).map((part, i) => part.kind === 'code'
      ? <Snippet text={part.text} language={part.language} key={i}/>
      : <Fragment key={i}>{inline(part.text.replace(/^\r?\n|\r?\n$/g,''))}</Fragment>)}
  </div>;
});
