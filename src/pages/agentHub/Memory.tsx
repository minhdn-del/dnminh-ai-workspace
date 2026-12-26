import { useState } from 'react';
import { Pencil, Trash2 } from 'lucide-react';
import { Button, Card, Field, Row, Select, showToast } from '../../ui';
import { short, useBoard } from './hub';
import { everyProject, type SharedNote } from './control';
import { clean, ops, persist, useOps } from './operations';

const blank: SharedNote = { id: '', title: '', text: '', folders: [everyProject], updated: 0 };
const scope = (folders: string[]) => (folders.includes(everyProject) ? 'Mọi dự án' : folders.map(short).join(', '));

/** The folders the hub knows, with names that tell two of the same name apart. */
export function useProjects() {
  const b = useBoard(), op = useOps();
  const all = [...new Set([b.focusProject, b.folder, ...b.sessions.map((s) => s.folder), ...op.items.map((t) => t.folder), ...Object.keys(op.notes)].filter((f): f is string => !!f))];
  const name = (folder: string) => (all.some((f) => f !== folder && short(f) === short(folder)) ? folder : short(folder));
  return { all, name };
}

/** What the AI is told every time: short facts that can be shared, and one longer note per project. */
export function Memory() {
  const op = useOps(), { all, name } = useProjects();
  const notes = op.shared || [], ready = op.ready && !op.error;
  const [draft, set] = useState(blank);
  const [chosen, choose] = useState(''), [own, write] = useState<Record<string, string>>({});
  const project = chosen || all[0] || '';
  const text = own[project] ?? op.notes[project] ?? '';
  const many = draft.folders.length > 1 && !draft.folders.includes(everyProject);

  const save = () => {
    const note = { ...draft, id: draft.id || crypto.randomUUID(), title: clean(draft.title.trim()), text: clean(draft.text.trim()), updated: Date.now() };
    if (!persist({ shared: [note, ...notes.filter((n) => n.id !== note.id)] })) return;
    set(blank);
    showToast({ message: 'Đã lưu ghi nhớ.' });
  };
  const keep = () => {
    if (!persist({ notes: { ...op.notes, [project]: text.trim() } })) return;
    const { [project]: _saved, ...rest } = own;
    write(rest);
    showToast({ message: 'Đã lưu ghi nhớ của ' + name(project) + '.' });
  };
  const drop = (note: SharedNote) => {
    if (!persist({ shared: notes.filter((n) => n.id !== note.id) })) return;
    if (draft.id === note.id) set(blank);
    showToast({ message: 'Đã xóa ghi nhớ.', action: { label: 'Hoàn tác', onAction: () => persist({ shared: [...ops().shared || [], note] }) } });
  };
  return (
    <section className="ws-page" aria-label="Ghi nhớ">
      <div className="wk">
        <div className="wk-two">
          <Card title="Điều đã ghi nhớ" subtitle="AI nhận 5 điều mới nhất của dự án mỗi khi làm việc ở đó">
            {notes.map((n) => <Row key={n.id} title={n.title} subtitle={n.text + ' (' + scope(n.folders) + ')'} trailing={<>
              <Button variant="quiet" iconOnly aria-label={'Sửa ' + n.title} title="Sửa" onClick={() => set(n)}><Pencil size={16} /></Button>
              <Button variant="quiet" iconOnly aria-label={'Xóa ' + n.title} title="Xóa" onClick={() => drop(n)}><Trash2 size={16} /></Button>
            </>} />)}
            {!notes.length && <div className="wk-blank"><strong>Chưa ghi nhớ điều gì</strong></div>}
          </Card>
          <Card title={draft.id ? 'Sửa ghi nhớ' : 'Thêm ghi nhớ'}>
            <div className="wk-body">
              <Field label="Tên"><input className="l-input" maxLength={80} value={draft.title} placeholder="Ví dụ: Giờ mở cửa" onChange={(e) => set({ ...draft, title: e.target.value })} /></Field>
              <Field label="Nội dung" hint="Đừng ghi mật khẩu, khóa hay dữ liệu khách hàng."><textarea className="l-input" rows={4} maxLength={1000} value={draft.text} placeholder="Viết ngắn, một ý" onChange={(e) => set({ ...draft, text: e.target.value })} /></Field>
              <Field label="Dùng cho"><Select label="Dùng cho" value={many ? '' : draft.folders[0]} placeholder={scope(draft.folders)} onValueChange={(folder) => set({ ...draft, folders: [folder] })}
                options={[{ value: everyProject, label: 'Mọi dự án' }, ...[...new Set([...all, ...draft.folders])].filter((f) => f !== everyProject).map((f) => ({ value: f, label: name(f), hint: f }))]} /></Field>
              <div className="wk-line">
                <Button variant="primary" disabled={!ready || !draft.title.trim() || !draft.text.trim()} onClick={save}>Lưu</Button>
                {draft.id && <Button variant="quiet" onClick={() => set(blank)}>Thôi sửa</Button>}
              </div>
            </div>
          </Card>
        </div>
        {project && <Card title="Ghi nhớ riêng của dự án" subtitle="Mục tiêu, quy ước và quyết định cần giữ. AI nhận mỗi khi làm việc trong dự án này."
          action={<Select label="Dự án" value={project} onValueChange={choose} options={all.map((f) => ({ value: f, label: name(f), hint: f }))} placement="bottom-end" />}>
          <div className="wk-body">
            <textarea className="l-input" rows={5} maxLength={3000} aria-label={'Ghi nhớ riêng của ' + name(project)} value={text} placeholder="Ví dụ: giá luôn ghi bằng đồng, chưa đưa gì lên trang thật khi chưa hỏi" onChange={(e) => write({ ...own, [project]: e.target.value })} />
            <div className="wk-line"><Button variant="primary" disabled={!ready || text.trim() === (op.notes[project] || '')} onClick={keep}>Lưu</Button><span className="wk-muted">{text.length} / 3000</span></div>
          </div>
        </Card>}
      </div>
    </section>
  );
}
