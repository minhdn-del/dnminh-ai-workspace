import {useState} from 'react';
import {answer, kindOfKey, stop, type Session} from './hub';

/**
 * What the AI is waiting on: a permission to grant, or a question to answer.
 * Give it `key={s.ticket}` so a typed answer never carries over to the next question.
 */
export function Approval({s, who}: {s: Session; who?: string}) {
  const [text, setText] = useState('');
  const q = s.question;
  if (q) return <div className="dh-approval dh-question">
    <b>{who ? who + ' hỏi bạn' : 'AI hỏi bạn'}</b>
    <pre>{s.request}</pre>
    {q.options.length > 0 && <div className="dh-options">
      {q.options.map(o => <button key={o.label} onClick={() => void answer(s, o.label)}>
        <span>{o.label}</span>{o.detail && <small>{o.detail}</small>}
      </button>)}
    </div>}
    <form onSubmit={e => { e.preventDefault(); if (text.trim()) void answer(s, text); }}>
      {q.free && <input type={q.secret ? 'password' : 'text'} value={text} autoComplete="off" aria-label="Câu trả lời của bạn"
        placeholder={q.options.length ? 'Hoặc nhập câu trả lời khác…' : 'Nhập câu trả lời…'} onChange={e => setText(e.target.value)}/>}
      {q.free && <button className="primary" disabled={!text.trim()}>Trả lời</button>}
      <button type="button" title="AI tiếp tục theo phán đoán của nó" onClick={() => void answer(s, '')}>Bỏ qua</button>
    </form>
  </div>;
  return <div className="dh-approval">
    <b>{(who || 'AI') + (s.tool ? ' xin dùng ' + s.tool : ' xin phép thực hiện')}</b>
    <pre>{s.request || 'Công cụ không gửi kèm mô tả.'}</pre>
    <button onClick={() => void stop(s, 'deny')}>Từ chối</button>
    <button onClick={() => void stop(s, 'once')}>Cho phép một lần</button>
    <button onClick={() => void stop(s, 'always')}>{kindOfKey(s.key) === 'claude' && s.tool ? 'Luôn cho phép ' + s.tool : 'Không hỏi lại trong lượt này'}</button>
  </div>;
}
