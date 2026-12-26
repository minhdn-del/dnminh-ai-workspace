import { useState } from 'react';
import { Button, confirmAction, Row, Segmented, Select, ToggleRow } from '../../ui';
import { useBoard } from './hub';
import { Budget } from './Budget';
import { controls, type Controls } from './control';
import { persist, useOps } from './operations';
import { Pop } from './Pop';
import { useBackup } from './useBackup';
import { useMachine } from './useMachine';
import { gigabytes } from './wording';

const rounds = [['0', 'Không giới hạn'], ['16', '16 vòng'], ['40', '40 vòng'], ['100', '100 vòng']] as const;

/** How the AI may spread work over sessions, and the locks only the user can turn. */
export function Dispatch({ close }: { close: () => void }) {
  const { parallel } = useBoard(), op = useOps(), p = controls(op.controls);
  const machine = useMachine(), backup = useBackup();
  const [budget, limit] = useState(false);
  const change = (next: Partial<Controls>) => persist({ controls: { ...p, ...next } });
  const full = async (on: boolean) => {
    if (on && !await confirmAction({ title: 'Cho phiên mới toàn quyền?', text: 'Mọi phiên mở từ nay sẽ chạy lệnh, sửa tệp ở mọi nơi trên máy và dùng mạng mà không hỏi lại.', action: 'Cho toàn quyền', danger: true })) return;
    change({ defaultAccess: on ? 'full' : 'agent' });
  };
  return (
    <Pop title="Điều phối" description="Áp dụng khi AI tự chia việc cho nhiều phiên." drawer close={close} footer={<Button variant="primary" onClick={close}>Xong</Button>}>
      <div className="dn-form wk-dispatch">
        {op.error && <p role="alert" className="dn-warn">{op.error}</p>}
        <div className="l-card">
          <Row title="Máy này" subtitle={machine ? 'CPU đang dùng ' + (machine.cpu === null ? '…' : Math.round(machine.cpu) + '%') + ', bộ nhớ còn trống ' + gigabytes(machine.available) + ' trên ' + gigabytes(machine.total) + ' GB' : 'Đang đo'} />
          <Row title="Số phiên con cùng lúc" subtitle={'Máy này chạy tốt nhất với ' + parallel} trailing={<Select label="Số phiên con cùng lúc" placement="bottom-end" value={String(p.workers)} onValueChange={(value) => change({ workers: Number(value) })}
            options={[{ value: '0', label: 'Tự chọn' }, ...[1, 2, 3, 4, 5, 6, 7, 8].map((n) => ({ value: String(n), label: String(n) }))]} />} />
          <Row title="Số vòng tối đa" subtitle="AI được giao việc bao nhiêu vòng cho một tin nhắn rồi phải hỏi lại" trailing={<Select label="Số vòng tối đa" placement="bottom-end" value={String(p.rounds)} onValueChange={(value) => change({ rounds: Number(value) })}
            options={rounds.map(([value, label]) => ({ value: value as string, label }))} />} />
          <Row title="Tự thử lại khi lỗi" subtitle="Khi CLI chưa kịp mở phiên" trailing={<Segmented compact label="Tự thử lại khi lỗi" value={String(p.retries)} onValueChange={(value) => change({ retries: Number(value) })}
            options={[{ value: '0', label: 'Tắt' }, { value: '1', label: '1 lần' }, { value: '2', label: '2 lần' }]} />} />
        </div>
        <h3>Khi chọn tài khoản, ưu tiên</h3>
        <Segmented label="Khi chọn tài khoản, ưu tiên" value={p.strategy} onValueChange={(strategy) => change({ strategy })}
          options={[{ value: 'balanced', label: 'AI tự chọn' }, { value: 'economy', label: 'Tiết kiệm' }, { value: 'thorough', label: 'Chất lượng' }]} />
        <p className="dn-hint">Là một câu gợi ý gửi kèm, AI vẫn tự chọn cách làm. Riêng Tiết kiệm còn giữ nhiều nhất hai phiên con cùng lúc.</p>
        <h3>Quyền</h3>
        <div className="l-card">
          <ToggleRow title="Phiên mới có toàn quyền" subtitle="AI sửa tệp và chạy lệnh mà không hỏi" checked={p.defaultAccess === 'full'} onCheckedChange={(on) => void full(on)} />
          <ToggleRow title="Không cho dùng toàn quyền" subtitle="Khóa mọi phiên, kể cả phiên bạn đã cho toàn quyền" checked={p.blockFull} onCheckedChange={(blockFull) => change({ blockFull })} />
          <ToggleRow title="Không cho đổi máy chủ MCP và tiện ích" checked={p.blockConnections} onCheckedChange={(blockConnections) => change({ blockConnections })} />
        </div>
        <h3>Báo và giới hạn</h3>
        <div className="l-card">
          <ToggleRow title="Báo ra ngoài cửa sổ" subtitle="Khi xong việc hoặc cần bạn" checked={p.notify} onCheckedChange={(notify) => change({ notify })} />
          <ToggleRow title="Giữ máy thức khi AI làm việc" subtitle="Máy không tự ngủ giữa chừng, màn hình vẫn tắt như thường" checked={p.awake} onCheckedChange={(awake) => change({ awake })} />
          <Row title="Giới hạn lượt theo tài khoản" subtitle={op.limit ? 'Đang đặt ' + op.limit + ' lượt mỗi ngày' : 'Chưa giới hạn'} trailing={<Button variant="quiet" onClick={() => limit(true)}>Đặt</Button>} />
          <Row title="Bản sao bảng việc" subtitle={backup.blocked ? backup.about + '. ' + backup.blocked + '.' : backup.about + '. Lưu mã hóa trên máy này.'} trailing={<>
            <Button variant="quiet" disabled={!backup.canSave} onClick={() => void backup.save()}>Sao lưu</Button>
            <Button variant="quiet" disabled={!backup.canRestore} onClick={() => void backup.restore()}>Khôi phục</Button>
          </>} />
        </div>
      </div>
      {budget && <Budget close={() => limit(false)} />}
    </Pop>
  );
}
