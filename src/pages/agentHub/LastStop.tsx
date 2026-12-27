import { useEffect, useMemo, useState } from 'react';
import { History } from 'lucide-react';
import { Button } from '../../ui';
import { FileHost, useFileHost } from './files';
import { hub } from './hub';
import { lastStop, resumeMessage } from './resume';
import { since } from './wording';

type Note = { path: string; at: number; text: string };

/** Where the work on this project stopped, as its own `CHECKPOINT.md` tells it. Read only: the app never writes that file. */
export function useLastStop(folder: string) {
  const [note, show] = useState<Note | null>(null);
  useEffect(() => {
    let left = false;
    show(null);
    if (!folder) return;
    hub<Note | null>({ action: 'checkpoint', folder }).then((found) => { if (!left && found?.text) show(found); }).catch(() => { /* a project without a note starts as before */ });
    return () => { left = true; };
  }, [folder]);
  const stop = useMemo(() => note && lastStop(note.text), [note]);
  return note && stop && (stop.summary || stop.lines.length) ? { ...note, stop } : null;
}
export function LastStop({ folder, disabled, send }: { folder: string; disabled: boolean; send: (text: string) => void }) {
  const note = useLastStop(folder);
  if (!note) return null;
  const { stop } = note;
  return <FileHost folder={folder}><section className="dn-dock dn-stop" aria-label="Lần trước dừng ở đâu">
    <div className="dn-dock-head"><i aria-hidden="true"><History /></i>
      <div><strong>Lần trước dừng ở đâu</strong><small>{[stop.name, 'ghi ' + since(note.at)].filter(Boolean).join(' · ')}</small></div></div>
    {stop.summary && <p>{stop.summary}</p>}
    {stop.lines.length > 0 && <div className="dn-stop-now">{stop.where && <small>{stop.where}</small>}<ul>{stop.lines.map((line) => <li key={line}>{line}</li>)}</ul></div>}
    <div className="dn-dock-acts"><ReadNote path={note.path} />
      <Button variant="primary" disabled={disabled} title="AI đọc ghi chép, nói lại chỗ đang dở rồi mới làm tiếp" onClick={() => send(resumeMessage(note.path))}>Làm tiếp</Button></div>
  </section></FileHost>;
}
export function ReadNote({ path }: { path: string }) {
  const host = useFileHost();
  return <Button variant="quiet" onClick={() => host?.open({ path })}>Đọc ghi chép</Button>;
}
