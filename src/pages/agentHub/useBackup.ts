import { useState } from 'react';
import { confirmAction, showToast } from '../../ui';
import { useBoard } from './hub';
import { backupOps, recoverOps, useOps } from './operations';
import { when } from './wording';

/** The one copy of the board kept on this computer: saving it, and putting it back. */
export function useBackup() {
  const { sessions } = useBoard(), op = useOps();
  const [busy, lock] = useState(false);
  const blocked = op.armed ? 'Tạm dừng hàng đợi rồi mới khôi phục được'
    : sessions.some((s) => s.job || s.running || s.loading || s.queuedMessages?.length) ? 'Chờ các phiên làm xong rồi mới khôi phục được'
      : sessions.some((s) => s.draft || s.files?.length || s.addingImages) ? 'Gửi hoặc xóa tin đang soạn rồi mới khôi phục được' : '';

  async function save() {
    if (op.snapshotAt && !await confirmAction({ title: 'Sao lưu bảng việc?', text: 'Bản sao lúc ' + when(op.snapshotAt) + ' sẽ được thay bằng bảng hiện tại.', action: 'Sao lưu' })) return;
    lock(true);
    const saved = await backupOps();
    lock(false);
    showToast(saved ? { message: 'Đã sao lưu bảng việc.' } : { message: 'Chưa sao lưu được bảng việc.', tone: 'danger' });
  }
  async function restore() {
    if (!await confirmAction({
      title: 'Khôi phục bảng việc?', action: 'Khôi phục', danger: true,
      text: 'Bảng việc, ghi nhớ và lịch hiện tại sẽ được thay bằng bản sao lúc ' + when(op.snapshotAt) + '. Lịch và hàng đợi dừng lại, rồi Workspace tải lại.',
    })) return;
    lock(true);
    if (await recoverOps()) { window.location.reload(); return; }
    lock(false);
    showToast({ message: 'Chưa khôi phục được bảng việc.', tone: 'danger' });
  }
  return {
    about: op.snapshotAt ? 'Gần nhất: ' + when(op.snapshotAt) : 'Chưa có bản sao',
    blocked: op.snapshotAt ? blocked : '',
    canSave: !busy && op.ready && !op.error && !op.saving,
    canRestore: !busy && !!op.snapshotAt && !blocked && !op.saving,
    save, restore,
  };
}
