import { useState, type ComponentProps, type ReactNode } from 'react';
import { Check, LoaderCircle, PanelRightOpen } from 'lucide-react';
import { useTranslation } from 'react-i18next';
import { ActionMenu, Button, Card, Drawer, Meter, Row, type MenuActions } from '../../ui';
import { cx } from '../../ui/cx';
import { quotaLeft, type AccountMeter } from './accountMeters';
import './AccountCard.css';

/** The one thing to do with an account that is not in use. */
export interface AccountMainAction {
  label: string;
  onSelect: () => void;
  disabled?: boolean;
  /** Why the action is off, or what it does. */
  title?: string;
  busy?: boolean;
  /** For an account that cannot be used until this is done. */
  primary?: boolean;
}

/** Short mark next to a name. Amber only for something the user has to deal with. */
export function AccountPill({ tone = 'plain', icon, title, children }: {
  tone?: 'plain' | 'warn' | 'danger' | 'good';
  icon?: ReactNode;
  title?: string;
  children: ReactNode;
}) {
  return (
    <span className="l-acct-pill" data-tone={tone} title={title || undefined}>
      {icon}
      {children}
    </span>
  );
}

interface AccountActionProps {
  current: boolean;
  /** Takes the place of the "in use" mark when both are given. */
  action?: AccountMainAction | null;
}

function InUse() {
  const { t } = useTranslation();
  return (
    <span className="l-acct__using">
      <Check size={14} aria-hidden="true" />
      {t('accounts.card.using', 'Đang dùng')}
    </span>
  );
}

function AccountMainButton({ current, action }: AccountActionProps) {
  if (!action) return current ? <InUse /> : null;
  return (
    <Button
      variant={action.primary ? 'primary' : 'soft'}
      className="l-acct__use"
      title={action.title}
      disabled={action.disabled || action.busy}
      onClick={(event) => {
        event.stopPropagation();
        action.onSelect();
      }}
    >
      {action.busy && <LoaderCircle size={16} aria-hidden="true" className="l-spin" />}
      {action.label}
    </Button>
  );
}

function MeterCell({ meter }: { meter: AccountMeter }) {
  const { t } = useTranslation();
  if (meter.percent === null) {
    return (
      <div className="l-acct__meter" title={meter.title}>
        <div className="l-acct__value" data-text="">{meter.text || '—'}</div>
        <div className="l-acct__window">{[meter.label, meter.note].filter(Boolean).join(', ')}</div>
      </div>
    );
  }
  const counts = meter.counts === 'used'
    ? t('accounts.card.used', 'đã dùng')
    : t('accounts.card.left', 'còn lại');
  return (
    <div className="l-acct__meter" title={meter.title}>
      <div className="l-acct__value">
        {meter.text || `${meter.percent}%`} {meter.counts === 'used' && <small>{counts}</small>}
      </div>
      <Meter value={meter.percent} label={`${meter.label}, ${counts}`} />
      <div className="l-acct__window">
        {meter.label}
        {meter.refill
          ? `, ${t('accounts.card.refill', { time: meter.refill, defaultValue: 'đầy lại {{time}}' })}`
          : meter.note && `, ${meter.note}`}
      </div>
      {meter.extra && <div className="l-acct__window">{meter.extra}</div>}
    </div>
  );
}

/** "5 giờ còn 81%": one window in a line of text. */
function useMeterLine() {
  const { t } = useTranslation();
  return (meter: AccountMeter) => {
    if (meter.percent === null) return `${meter.label} ${meter.text || '—'}`;
    const values = { label: meter.label, value: meter.text || `${meter.percent}%` };
    return meter.counts === 'used'
      ? t('accounts.card.lineUsed', { ...values, defaultValue: '{{label}} đã dùng {{value}}' })
      : t('accounts.card.lineLeft', { ...values, defaultValue: '{{label}} còn {{value}}' });
  };
}

function CardMeters({ meters }: { meters: readonly AccountMeter[] }) {
  if (meters.length === 0) return null;
  return (
    <div className="l-acct__meters" data-dense={meters.length > 2 || undefined}>
      {meters.map((meter) => <MeterCell key={meter.key} meter={meter} />)}
    </div>
  );
}

function RowMeters({ meters }: { meters: readonly AccountMeter[] }) {
  const { t } = useTranslation();
  const line = useMeterLine();
  if (meters.length === 0) return null;
  return (
    <div className="l-acct-row__meters">
      {meters.map((meter) => {
        const refill = meter.refill
          ? t('accounts.card.refill', { time: meter.refill, defaultValue: 'đầy lại {{time}}' })
          : meter.note;
        return (
          <div key={meter.key} title={[meter.title || refill, meter.extra].filter(Boolean).join('\n') || undefined}>
            {meter.percent !== null && <Meter value={meter.percent} label={line(meter)} />}
            <span className="l-acct__window">{line(meter)}</span>
          </div>
        );
      })}
    </div>
  );
}

export interface AccountFact {
  key: string;
  label: string;
  value?: ReactNode;
  /** Controls that belong to this fact. */
  control?: ReactNode;
}

/** The facts of the details panel; falsy entries are skipped. */
export function AccountFacts({ facts }: { facts: readonly (AccountFact | false | null | undefined)[] }) {
  return (
    <Card>
      {facts.map((fact) => fact && (
        <Row key={fact.key} title={fact.label} subtitle={fact.value} trailing={fact.control} />
      ))}
    </Card>
  );
}

export type AccountCardLayout = 'card' | 'row' | 'compact';

export interface AccountCardProps extends Omit<ComponentProps<'div'>, 'title' | 'role'>, AccountActionProps {
  /** The same account as a card, as a row, or as one short line. */
  layout?: AccountCardLayout;
  /** Name as shown, already masked when emails are hidden. */
  name: string;
  /** Takes the place of the name, such as a field to rename it. */
  heading?: ReactNode;
  onRename?: () => void;
  subtitle?: ReactNode;
  icon: ReactNode;
  selected: boolean;
  /** Some card is selected, so every card shows its checkbox. */
  selecting: boolean;
  onToggleSelected: () => void;
  /** Warnings and marks that need to be seen without opening anything. */
  badges?: ReactNode;
  meters?: readonly AccountMeter[];
  /** Takes the place of the meters in the short line. */
  summary?: ReactNode;
  plan?: ReactNode;
  tags?: readonly string[];
  menu: MenuActions;
  busy?: boolean;
  /** Everything else about the account. `close` is for controls that open another dialog. */
  details?: (close: () => void) => ReactNode;
}

export function AccountCard({
  layout = 'card',
  name,
  heading,
  onRename,
  subtitle,
  icon,
  current,
  selected,
  selecting,
  onToggleSelected,
  badges,
  meters = [],
  summary,
  plan,
  tags = [],
  action,
  menu,
  busy,
  details,
  className,
  children,
  onPointerDown,
  ...rest
}: AccountCardProps) {
  const { t } = useTranslation();
  const [showDetails, setShowDetails] = useState(false);
  // Built from the first opening on, so a long list of cards stays cheap.
  const [detailsUsed, setDetailsUsed] = useState(false);
  const closeDetails = () => setShowDetails(false);
  const left = meters.map(quotaLeft).filter((value): value is number => value !== null);
  const lowest = left.length > 0 ? Math.min(...left) : null;
  const shownTags = tags.slice(0, 2);
  const planLine = [plan, ...shownTags, tags.length > 2 && `+${tags.length - 2}`].filter(Boolean);
  const line = useMeterLine();

  const lead = (
    <label className="l-acct__lead">
      <span aria-hidden="true" className="l-row__leading">{icon}</span>
      <input
        type="checkbox"
        className="l-acct__check"
        checked={selected}
        aria-label={t('accounts.card.select', { name, defaultValue: 'Chọn {{name}}' })}
        onChange={onToggleSelected}
      />
    </label>
  );
  const title = heading ?? (
    <span className="l-acct__name" title={name} data-no-card-drag="" onDoubleClick={onRename}>{name}</span>
  );
  const more = (
    <ActionMenu
      label={t('accounts.card.more', { name, defaultValue: 'Việc khác với {{name}}' })}
      busy={busy}
      items={[
        details && {
          key: 'details',
          label: t('accounts.card.details', 'Xem chi tiết'),
          icon: <PanelRightOpen size={16} />,
          onSelect: () => {
            setDetailsUsed(true);
            setShowDetails(true);
          },
        },
        ...menu,
      ]}
    />
  );
  const marks = (badges || (current && action)) && (
    <div className="l-acct__badges">
      {current && action && <InUse />}
      {badges}
    </div>
  );
  const facts = (
    <span className="l-acct__plan" title={tags.length > 0 ? tags.join(', ') : undefined}>
      {planLine.map((part, index) => <span key={index}>{index > 0 && ', '}{part}</span>)}
      {lowest !== null && lowest < 15 && (
        <span className="l-acct__low">
          {' '}{lowest <= 0 ? t('accounts.card.empty', 'Hết hạn mức') : t('accounts.card.low', 'Sắp hết')}
        </span>
      )}
    </span>
  );
  const main = <AccountMainButton current={current} action={action} />;
  const frame = {
    ...rest,
    role: 'group',
    'aria-label': name,
    'data-current': current || undefined,
    'data-selected': selected || undefined,
    'data-selecting': selecting || undefined,
  };

  return (
    <>
      {layout === 'card' ? (
        <div {...frame} className={cx('l-card', 'l-acct', className)}
          onPointerDown={(event) => {
            // The menu is a portal: a press in it is not a press on the card.
            if (event.currentTarget.contains(event.target as Node)) onPointerDown?.(event);
          }}
        >
          <div className="l-acct__head">
            {lead}
            <div className="l-acct__who">
              {title}
              {subtitle && <span className="l-acct__sub">{subtitle}</span>}
            </div>
            {more}
          </div>
          {marks}
          <CardMeters meters={meters} />
          {children}
          <div className="l-acct__foot">
            {facts}
            {main}
          </div>
        </div>
      ) : (
        <div {...frame} data-layout={layout} className={cx('l-row', 'l-row--plain', 'l-acct-row', className)}>
          {lead}
          <div className="l-row__main">
            <div className="l-acct-row__title">{title}{marks}</div>
            {layout === 'row' && (
              <div className="l-acct-row__facts">
                {subtitle && <span className="l-acct__sub">{subtitle}</span>}
                {facts}
              </div>
            )}
          </div>
          {layout === 'row'
            ? <RowMeters meters={meters} />
            : <span className="l-acct-row__line">{summary ?? (meters.length > 0 ? meters.slice(0, 2).map(line).join(', ') : plan)}</span>}
          <div className="l-acct-row__end">
            {main}
            {more}
          </div>
          {layout === 'row' && children && <div className="l-acct-row__more">{children}</div>}
        </div>
      )}

      {details && detailsUsed && (
        <Drawer
          open={showDetails}
          onClose={closeDetails}
          title={name}
          closeLabel={t('common.close', 'Đóng')}
          className="l-acct-details"
        >
          {details(closeDetails)}
        </Drawer>
      )}
    </>
  );
}
