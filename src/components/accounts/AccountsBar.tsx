import { useRef, useState, type ReactNode } from 'react';
import { ArrowDownUp, Check, ListFilter, Plus, RefreshCw, Search, X } from 'lucide-react';
import { useTranslation } from 'react-i18next';
import { ActionMenu, Button, Popover, Segmented, ToggleRow, type MenuActions } from '../../ui';
import './AccountsBar.css';

export type AccountsView = 'grid' | 'list' | 'compact';

export interface AccountsFilter {
  plans?: { options: readonly { value: string; label: string }[]; selected: readonly string[]; onToggle: (value: string) => void };
  tags: readonly string[];
  selectedTags: readonly string[];
  onToggleTag: (tag: string) => void;
  onDeleteTag?: (tag: string) => void;
  groupByTag: boolean;
  onGroupByTag: (on: boolean) => void;
  onClear: () => void;
}

export interface AccountsSort {
  value: string;
  options: readonly { value: string; label: string }[];
  onChange: (value: string) => void;
  /** Left out when the order is the person's own. */
  descending?: { on: boolean; onChange: (on: boolean) => void };
  /** Opens the list where the person arranges the accounts. */
  onArrange?: () => void;
}

interface AccountsBarProps<V extends AccountsView> {
  search: string;
  onSearch: (text: string) => void;
  searchLabel: string;
  views: readonly V[];
  view: V;
  onView: (view: V) => void;
  filter?: AccountsFilter;
  sort?: AccountsSort;
  onRefresh: () => void;
  refreshing: boolean;
  refreshDisabled?: boolean;
  /** Everything that is not needed at every visit. */
  menu: MenuActions;
  onAdd: () => void;
}

function CheckLine({ label, checked, onToggle, end }: { label: string; checked: boolean; onToggle: () => void; end?: ReactNode }) {
  return (
    <div className="l-acct-check">
      <label><input type="checkbox" checked={checked} onChange={onToggle} /><span>{label}</span></label>
      {end}
    </div>
  );
}

function FilterButton({ filter }: { filter: AccountsFilter }) {
  const { t } = useTranslation();
  const [open, setOpen] = useState(false);
  const anchor = useRef<HTMLButtonElement>(null);
  const { plans, tags, selectedTags } = filter;
  const active = selectedTags.length + (plans?.selected.length ?? 0);
  const title = t('accounts.bar.filterTitle', 'Lọc tài khoản');
  return (
    <>
      <Button ref={anchor} variant={active ? 'soft' : 'quiet'} aria-haspopup="dialog" aria-expanded={open} onClick={() => setOpen(!open)}>
        <ListFilter size={16} aria-hidden="true" />
        {active ? t('accounts.bar.filtering', { count: active, defaultValue: 'Đang lọc ({{count}})' }) : t('accounts.bar.filter', 'Lọc')}
      </Button>
      <Popover open={open} onClose={() => setOpen(false)} anchorRef={anchor} label={title} className="l-acct-filter">
        {plans && plans.options.length > 0 && <>
          <h3>{t('common.shared.columns.plan', 'Gói')}</h3>
          {plans.options.map(({ value, label }) => (
            <CheckLine key={value} label={label} checked={plans.selected.includes(value)} onToggle={() => plans.onToggle(value)} />
          ))}
        </>}
        <h3>{t('accounts.card.tags', 'Nhãn')}</h3>
        {tags.length === 0 && <p>{t('accounts.bar.noTags', 'Chưa có nhãn nào.')}</p>}
        {tags.map((tag) => (
          <CheckLine key={tag} label={tag} checked={selectedTags.includes(tag)} onToggle={() => filter.onToggleTag(tag)}
            end={filter.onDeleteTag && (
              <Button variant="quiet" iconOnly title={t('accounts.bar.deleteTag', { tag, defaultValue: 'Xóa nhãn {{tag}}' })}
                aria-label={t('accounts.bar.deleteTag', { tag, defaultValue: 'Xóa nhãn {{tag}}' })}
                onClick={() => { setOpen(false); filter.onDeleteTag?.(tag); }}>
                <X size={14} aria-hidden="true" />
              </Button>
            )} />
        ))}
        <hr />
        <ToggleRow title={t('accounts.bar.byTag', 'Xếp theo nhãn')} checked={filter.groupByTag} onCheckedChange={filter.onGroupByTag} />
        {active > 0 && (
          <Button variant="quiet" onClick={() => { setOpen(false); filter.onClear(); }}>{t('accounts.bar.clear', 'Bỏ lọc')}</Button>
        )}
      </Popover>
    </>
  );
}

function SortButton({ sort }: { sort: AccountsSort }) {
  const { t } = useTranslation();
  const [open, setOpen] = useState(false);
  const anchor = useRef<HTMLButtonElement>(null);
  const title = t('accounts.bar.sortTitle', 'Sắp xếp theo');
  const current = sort.options.find((option) => option.value === sort.value)?.label;
  return (
    <>
      <Button ref={anchor} variant="quiet" aria-haspopup="dialog" aria-expanded={open} title={current} onClick={() => setOpen(!open)}>
        <ArrowDownUp size={16} aria-hidden="true" />{t('accounts.bar.sort', 'Sắp xếp')}
      </Button>
      <Popover open={open} onClose={() => setOpen(false)} anchorRef={anchor} label={title} className="l-menu l-acct-sort">
        <h3>{title}</h3>
        {sort.options.map(({ value, label }) => (
          <button key={value} type="button" className="l-menu__item" aria-pressed={value === sort.value}
            onClick={() => { setOpen(false); sort.onChange(value); }}>
            <span aria-hidden="true" className="l-menu__icon">{value === sort.value && <Check size={16} />}</span>
            <span className="l-menu__text">{label}</span>
          </button>
        ))}
        {sort.descending && <><hr /><ToggleRow title={t('accounts.bar.descending', 'Nhiều, mới lên trước')}
          checked={sort.descending.on} onCheckedChange={sort.descending.onChange} /></>}
        {sort.onArrange && <><hr /><button type="button" className="l-menu__item" onClick={() => { setOpen(false); sort.onArrange?.(); }}>
          <span aria-hidden="true" className="l-menu__icon" /><span className="l-menu__text">{t('accounts.bar.arrange', 'Xếp lại thứ tự')}</span>
        </button></>}
      </Popover>
    </>
  );
}

/** Search, filter, order and view of an account list; the same on every platform. */
export function AccountsBar<V extends AccountsView>({
  search, onSearch, searchLabel, views, view, onView, filter, sort, onRefresh, refreshing, refreshDisabled, menu, onAdd,
}: AccountsBarProps<V>) {
  const { t } = useTranslation();
  const names: Record<AccountsView, string> = {
    grid: t('accounts.card.viewCard', 'Thẻ'),
    list: t('accounts.card.viewRow', 'Hàng'),
    compact: t('accounts.card.viewCompact', 'Gọn'),
  };
  return (
    <div className="l-acct-bar">
      <label className="l-acct-bar__find">
        <Search size={16} aria-hidden="true" />
        <input type="search" className="l-input" aria-label={searchLabel} placeholder={searchLabel} value={search}
          onChange={(event) => onSearch(event.target.value)} />
      </label>
      {filter && <FilterButton filter={filter} />}
      {sort && <SortButton sort={sort} />}
      <span className="l-acct-bar__gap" />
      <Segmented compact label={t('accounts.card.views', 'Cách xem')} value={view} onValueChange={onView}
        options={views.map((value) => ({ value, label: names[value] }))} />
      <Button variant="quiet" onClick={onRefresh} disabled={refreshing || refreshDisabled}>
        <RefreshCw size={16} aria-hidden="true" className={refreshing ? 'l-spin' : undefined} />{t('common.refresh', 'Làm mới')}
      </Button>
      <ActionMenu label={t('accounts.bar.more', 'Việc khác')} items={menu} />
      <Button variant="primary" onClick={onAdd}>
        <Plus size={17} aria-hidden="true" />{t('accounts.bar.add', 'Thêm')}
      </Button>
    </div>
  );
}

interface AccountsPickBarProps {
  count: number;
  allPicked: boolean;
  disabled?: boolean;
  onPickAll: () => void;
  onDone: () => void;
  /** What can be done with the picked accounts. */
  children: ReactNode;
}

/** Stands above the list while accounts are being picked. */
export function AccountsPickBar({ count, allPicked, disabled, onPickAll, onDone, children }: AccountsPickBarProps) {
  const { t } = useTranslation();
  return (
    <div className="l-acct-pick" role="toolbar" aria-label={t('accounts.bar.pick', 'Chọn nhiều')}>
      <span role="status">{t('accounts.bar.picked', { count, defaultValue: 'Đã chọn {{count}}' })}</span>
      <Button variant="quiet" disabled={disabled || allPicked} onClick={onPickAll}>{t('accounts.bar.pickAll', 'Chọn hết')}</Button>
      {children}
      <Button variant="primary" onClick={onDone}>{t('accounts.bar.done', 'Xong')}</Button>
    </div>
  );
}
