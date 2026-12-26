import { useState } from 'react';
import { ArrowDown, ArrowUp } from 'lucide-react';
import { useTranslation } from 'react-i18next';
import { Button, Dialog, Row, Switch } from '../../ui';

/** Dot colours of the model groups; a saved choice is the position in this list. */
export const GROUP_COLORS = ['#8b5cf6', '#3b82f6', '#14b8a6', '#f59e0b', '#ec4899', '#ef4444', '#22c55e', '#6366f1'];

interface CompactGroupsDialogProps {
  open: boolean;
  onClose: () => void;
  groups: readonly { id: string; name: string; color: number; hidden: boolean }[];
  onToggle: (id: string) => void;
  onColor: (id: string, color: number) => void;
  onMove: (id: string, step: -1 | 1) => void;
}

/** Which model groups the short lines name, in which order and colour. */
export function CompactGroupsDialog({ open, onClose, groups, onToggle, onColor, onMove }: CompactGroupsDialogProps) {
  const { t } = useTranslation();
  const [coloring, setColoring] = useState<string | null>(null);
  return (
    <Dialog open={open} onClose={onClose} title={t('accounts.compact.title', 'Nhóm mô hình ở dáng Gọn')} closeLabel={t('common.close', 'Đóng')}>
      <div className="l-acct-models">
        {groups.map((group, index) => (
          <Row
            key={group.id}
            title={group.name}
            subtitle={coloring === group.id && (
              <span className="l-acct-models__colors">
                {GROUP_COLORS.map((color, choice) => (
                  <button key={color} type="button" className="l-acct-models__dot" style={{ background: color }}
                    aria-label={t('accounts.compact.pickColor', { number: choice + 1, defaultValue: 'Màu {{number}}' })}
                    aria-pressed={choice === group.color}
                    onClick={() => { setColoring(null); onColor(group.id, choice); }} />
                ))}
              </span>
            )}
            trailing={<>
              <button type="button" className="l-acct-models__dot" style={{ background: GROUP_COLORS[group.color] }}
                aria-expanded={coloring === group.id}
                aria-label={t('accounts.compact.color', { name: group.name, defaultValue: 'Đổi màu {{name}}' })}
                onClick={() => setColoring(coloring === group.id ? null : group.id)} />
              <Button variant="quiet" iconOnly disabled={index === 0} onClick={() => onMove(group.id, -1)}
                aria-label={t('accounts.compact.up', { name: group.name, defaultValue: 'Đưa {{name}} lên' })}><ArrowUp size={16} aria-hidden="true" /></Button>
              <Button variant="quiet" iconOnly disabled={index === groups.length - 1} onClick={() => onMove(group.id, 1)}
                aria-label={t('accounts.compact.down', { name: group.name, defaultValue: 'Đưa {{name}} xuống' })}><ArrowDown size={16} aria-hidden="true" /></Button>
              <Switch checked={!group.hidden} onCheckedChange={() => onToggle(group.id)}
                label={t('accounts.compact.showGroup', { name: group.name, defaultValue: 'Hiện {{name}}' })} />
            </>}
          />
        ))}
      </div>
    </Dialog>
  );
}
