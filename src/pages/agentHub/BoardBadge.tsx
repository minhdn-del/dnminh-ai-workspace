import { stages, useOps } from './operations';

/** How many cards wait for the user, or that the queue is running by itself. */
export function BoardBadge() {
  const op = useOps();
  const waiting = op.items.filter((card) => stages(card) === 2).length;
  return waiting || op.armed ? <small>{op.armed ? '● ' : ''}{waiting || 'Đang chạy'}</small> : null;
}
