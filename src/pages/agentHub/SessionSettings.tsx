import { useState, useSyncExternalStore } from 'react';
import { Download, FolderOpen, GitBranch, History, RefreshCw } from 'lucide-react';
import { Button, Field, Row, Segmented, Select, ToggleRow } from '../../ui';
import {
  available, exportChat, folder, hasWork, inspect, keyOf, maxSessions, nameOf, patch, selectTree, separate, setControl, short, slotLabel, useBoard,
  type Identity, type Session,
} from './hub';
import { setStepsView, stepsView, watchStepsView } from './activity';
import { AccessRows } from './ChatBar';
import { EffortSlider, modelChoices, SpeedPicker } from './ModelMenu';
import { state } from './identity';
import { Pop } from './Pop';
import { WorktreeDialog } from './Worktrees';

/** Everything that can be set for one session. */
export function SessionSettings({ s, a, close, older }: { s: Session; a: Identity; close: () => void; older: () => void }) {
  const { accounts, control, sessions } = useBoard();
  const view = useSyncExternalStore(watchStepsView, stepsView);
  const [trees, showTrees] = useState(false);
  const locked = !!(s.running || s.job || s.loading), agy = a.kind === 'agy';
  const { models, model } = modelChoices(s, a);
  const usable = accounts.filter((b) => available(b) || keyOf(b) === s.key);
  const repo = s.repo;
  const cannotSplit = locked || sessions.length >= maxSessions || !!repo?.dirty || !repo?.head;
  return (
    <Pop drawer title="Thiết lập phiên" close={close} footer={<Button variant="primary" onClick={close}>Xong</Button>}>
      <div className="dn-form">
        <Field label="Tên phiên"><input className="l-input" maxLength={56} value={s.title} placeholder="Tên phiên" onChange={(e) => patch(s.id, { title: e.target.value }, true)} /></Field>
        <Field label="Mục tiêu"><textarea className="l-input" rows={2} maxLength={300} value={s.goal || ''} placeholder="Xong nghĩa là gì?" onChange={(e) => patch(s.id, { goal: e.target.value || undefined }, true)} /></Field>
        <Field label="Tài khoản" hint={hasWork(s) ? 'Đổi giữa chừng được. Workspace chuyển tiếp nội dung đang làm cho AI ở lượt kế tiếp.' : undefined}>
          <Select label="Tài khoản" value={s.key} disabled={locked} onValueChange={(key) => patch(s.id, { key }, true)}
            options={usable.map((b) => ({ value: keyOf(b), label: [nameOf(b.kind), slotLabel(b)].filter(Boolean).join(' '), hint: state(b) }))} />
        </Field>
        {!agy && <>
          <Field label="Mô hình">
            <Select label="Mô hình" value={s.model} disabled={locked} placeholder={s.model} onValueChange={(id) => patch(s.id, { model: id, effort: '', speed: '' }, true)}
              options={[{ value: '', label: 'Theo tài khoản', hint: models.find((m) => m.base)?.label }, ...models.map((m) => ({ value: m.id, label: m.label || m.id })), ...(s.model && !model ? [{ value: s.model, label: s.model }] : [])]} />
          </Field>
          <EffortSlider s={s} a={a} disabled={locked} />
          <SpeedPicker s={s} a={a} />
        </>}

        <h3>Thư mục</h3>
        <div className="l-card">
          <Row title={short(s.folder) || 'Chưa chọn dự án'} subtitle={s.folder || 'Chưa cần chọn cũng trò chuyện được'}
            trailing={<Button variant="quiet" disabled={locked} onClick={() => void folder(s.id)}><FolderOpen size={16} />Đổi</Button>} />
          {repo && <Row title={'Nhánh ' + (repo.branch || 'cố định')} subtitle={'Bản ' + repo.head.slice(0, 8) + (repo.dirty ? ', có thay đổi chưa lưu vào Git' : ', không có thay đổi')}
            tone={repo.dirty ? 'attention' : 'muted'}
            trailing={<>
              <Button variant="quiet" iconOnly aria-label="Kiểm lại Git" title="Kiểm lại Git" disabled={locked} onClick={() => void inspect(s.folder)}><RefreshCw size={16} /></Button>
              <Button variant="quiet" disabled={locked} onClick={() => showTrees(true)}><GitBranch size={16} />Đổi</Button>
            </>} />}
          {repo && <Row title="Làm trong thư mục riêng" subtitle={repo.dirty ? 'Lưu thay đổi vào Git trước rồi mới tách được' : 'Mở phiên mới trên một bản sao, không đụng bản này'}
            trailing={<Button variant="quiet" disabled={cannotSplit} onClick={() => { void separate(s.id); close(); }}>Tạo</Button>} />}
        </div>

        {!agy && <>
          <h3>Quyền</h3>
          <div className="l-card"><AccessRows s={s} a={a} /></div>
          <p className="dn-hint">Khi chia việc cho tài khoản khác, AI tự chọn quyền cho từng phần việc.</p>
        </>}

        <h3>Hiển thị</h3>
        <div className="l-card">
          <Row title="Các bước AI làm" subtitle={view === 'full' ? 'Lệnh, kết quả, thay đổi tệp, suy luận' : 'Từng chặng một dòng, bấm để mở'}
            trailing={<Segmented compact label="Các bước AI làm" value={view} onValueChange={setStepsView} options={[{ value: 'full', label: 'Đầy đủ' }, { value: 'brief', label: 'Gọn' }]} />} />
          {!agy && <ToggleRow title="Hiện nút cách gửi" subtitle="Khi AI đang làm" checked={!s.hideSend} onCheckedChange={(on) => patch(s.id, { hideSend: !on }, true)} />}
        </div>
        <div className="l-card">
          {s.folder && <ToggleRow title="Tổng hợp nhiều dự án" subtitle="Phiên này nhận kết quả từ các phiên khác" checked={control === s.id} onCheckedChange={(on) => setControl(on ? s.id : '')} />}
          {!agy && <Row title="Hội thoại cũ" subtitle="CLI đã lưu cho thư mục này" trailing={<Button variant="quiet" disabled={locked || !available(a)} onClick={older}><History size={16} />Xem</Button>} />}
          <Row title="Lưu hội thoại ra tệp" subtitle="Tệp .md đọc được ở mọi nơi" trailing={<Button variant="quiet" disabled={!s.log.length} onClick={() => void exportChat(s.id)}><Download size={16} />Lưu</Button>} />
        </div>
      </div>
      {trees && <WorktreeDialog path={s.folder} apply={(repo) => selectTree(repo, s.id)} purpose="Dùng cho phiên này" close={() => showTrees(false)} />}
    </Pop>
  );
}
