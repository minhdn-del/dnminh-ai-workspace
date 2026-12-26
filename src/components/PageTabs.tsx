import { useRef, useState, type ReactNode } from 'react';
import { MoreHorizontal } from 'lucide-react';
import { useTranslation } from 'react-i18next';
import { Popover } from '../ui';
import './page-tabs.css';

export interface PageTab<T extends string = string> {
  id: T;
  label: string;
  /** Shown in the "More" menu only; the row itself is plain words. */
  icon?: ReactNode;
}

interface PageTabsProps<T extends string> {
  tabs: PageTab<T>[];
  active: T;
  onSelect?: (id: T) => void;
  label: string;
  /** Tabs kept behind the "More" button. */
  more?: PageTab<T>[];
  trailing?: ReactNode;
}

/** The parts of one screen. The heading above already names the screen, so this row does not repeat it. */
export function PageTabs<T extends string>({ tabs, active, onSelect, label, more = [], trailing }: PageTabsProps<T>) {
  const { t } = useTranslation();
  const [open, setOpen] = useState(false);
  const anchor = useRef<HTMLButtonElement>(null);
  const item = ({ id, label: name, icon }: PageTab<T>, pick: () => void) => (
    <button key={id} type="button" className="page-tab" aria-current={active === id ? 'page' : undefined} onClick={pick}>
      {icon}<span>{name}</span>
    </button>
  );
  return (
    <div className="page-tabs">
      <nav className="page-tabs__list" aria-label={label}>{tabs.map(({ id, label: name }) => item({ id, label: name }, () => onSelect?.(id)))}</nav>
      {(more.length > 0 || trailing) && <div className="page-tabs__end">
        {trailing}
        {more.length > 0 && <>
          <button ref={anchor} type="button" className="page-tab" aria-haspopup="dialog" aria-expanded={open}
            aria-current={more.some((tab) => tab.id === active) ? 'page' : undefined} onClick={() => setOpen(!open)}>
            <MoreHorizontal size={17} aria-hidden="true" /><span>{t('codex.more.title', 'Thêm')}</span>
          </button>
          <Popover open={open} onClose={() => setOpen(false)} anchorRef={anchor} label={t('codex.more.title', 'Thêm')} placement="bottom-end" className="page-tabs__menu">
            {more.map((tab) => item(tab, () => { setOpen(false); onSelect?.(tab.id); }))}
          </Popover>
        </>}
      </div>}
    </div>
  );
}
