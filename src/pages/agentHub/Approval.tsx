import {useEffect,useRef,useState} from 'react';
import {ChevronRight,MessageCircleQuestion,ShieldQuestion} from 'lucide-react';
import {Button} from '../../ui';
import {answer, kindOfKey, stop, type Session} from './hub';

const typing=(el:EventTarget|null)=>el instanceof Element&&!!el.closest('input,textarea,select,[contenteditable="true"]');

/**
 * What the AI is waiting on: a permission to grant, or a question to answer.
 * Give it `key={s.ticket}` so a typed answer never carries over to the next question.
 */
export function Approval({s, who}: {s: Session; who?: string}) {
  const [text, setText] = useState('');
  const box = useRef<HTMLDivElement>(null);
  const q = s.question;
  // A number picks an answer, as in the CLIs, unless the person is writing or something else is open.
  useEffect(() => {
    if (!q?.options.length) return;
    const press = (e: KeyboardEvent) => {
      if (e.ctrlKey || e.altKey || e.metaKey || e.defaultPrevented || typing(e.target)) return;
      const option = q.options[Number(e.key) - 1];
      if (!option || document.querySelector('dialog[open],[aria-modal="true"]')) return;
      // With several questions on screen only the one the person is in takes the number.
      if (document.querySelectorAll('.dh-options').length > 1 && !box.current?.closest('article')?.contains(document.activeElement)) return;
      e.preventDefault();
      void answer(s, option.label);
    };
    window.addEventListener('keydown', press);
    return () => window.removeEventListener('keydown', press);
  }, [q, s]);
  if (q) return <div className="dn-dock dn-ask-dock dh-approval dh-question" ref={box} role="group" aria-label="AI hỏi bạn">
    <div className="dn-dock-head"><i aria-hidden="true"><MessageCircleQuestion/></i>
      <div><strong>{s.request || 'AI cần bạn trả lời'}</strong><small>{who || 'AI'} dừng lại chờ bạn{q.options.length ? ' chọn' : ' trả lời'}.</small></div></div>
    {q.options.length > 0 && <div className="dh-options">
      {q.options.map((o, i) => <button type="button" key={o.label} onClick={() => void answer(s, o.label)}>
        {i < 9 && <kbd>{i + 1}</kbd>}<span>{o.label}{o.detail && <small>{o.detail}</small>}</span><ChevronRight aria-hidden="true"/>
      </button>)}
    </div>}
    <form className="dn-dock-acts" onSubmit={e => { e.preventDefault(); if (text.trim()) void answer(s, text); }}>
      {q.free && <input type={q.secret ? 'password' : 'text'} value={text} autoComplete="off" aria-label="Câu trả lời của bạn"
        placeholder={q.options.length ? 'Hoặc gõ ý khác' : 'Nhập câu trả lời'} onChange={e => setText(e.target.value)}/>}
      <Button variant="quiet" title="AI tiếp tục theo phán đoán của nó" onClick={() => void answer(s, '')}>Bỏ qua</Button>
      {q.free && <Button type="submit" variant="primary" disabled={!text.trim()}>Trả lời</Button>}
    </form>
  </div>;
  const named = kindOfKey(s.key) === 'claude' && s.tool;
  return <div className="dn-dock dn-ask-dock dh-approval" role="group" aria-label="AI xin phép">
    <div className="dn-dock-head"><i aria-hidden="true"><ShieldQuestion/></i>
      <div><strong>{(who || 'AI') + (s.tool ? ' xin dùng ' + s.tool : ' xin phép thực hiện')}</strong><small>AI dừng lại chờ bạn cho phép.</small></div></div>
    <pre>{s.request || 'Công cụ không gửi kèm mô tả.'}</pre>
    <div className="dn-dock-acts">
      <Button variant="quiet" onClick={() => void stop(s, 'deny')}>Từ chối</Button>
      <Button onClick={() => void stop(s, 'always')} title={named ? 'Không hỏi lại công cụ này trong phiên' : 'Không hỏi lại tới khi xong lượt này'}>{named ? 'Luôn cho phép ' + s.tool : 'Cho phép cả lượt này'}</Button>
      <Button variant="primary" onClick={() => void stop(s, 'once')}>Cho phép một lần</Button>
    </div>
  </div>;
}
