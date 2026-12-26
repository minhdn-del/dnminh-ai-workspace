import { useState, type ReactNode } from 'react';
import { Switch } from '../../ui';

/** A small heading and one card of rows. */
export function SettingsGroup({ title, children }: { title?: string; children: ReactNode }) {
  return (
    <section className="settings-section" aria-label={title}>
      {title && <h2 className="group-title">{title}</h2>}
      <div className="settings-group">{children}</div>
    </section>
  );
}

interface SettingsRowProps {
  title: string;
  hint?: ReactNode;
  /** The control takes the room it needs and may wrap under the title. */
  wide?: boolean;
  children?: ReactNode;
}

export function SettingsRow({ title, hint, wide = false, children }: SettingsRowProps) {
  return (
    <div className={wide ? 'settings-row settings-row--wide' : 'settings-row'}>
      <div className="row-label">
        <div className="row-title">{title}</div>
        {hint && <div className="row-desc">{hint}</div>}
      </div>
      {children && <div className="row-control">{children}</div>}
    </div>
  );
}

export function SettingsSwitchRow({ title, hint, checked, onChange }: {
  title: string;
  hint?: ReactNode;
  checked: boolean;
  onChange: (checked: boolean) => void;
}) {
  return (
    <SettingsRow title={title} hint={hint}>
      <Switch label={title} checked={checked} onCheckedChange={onChange} />
    </SettingsRow>
  );
}

interface SettingsNumberProps {
  label: string;
  value: string;
  min: number;
  max?: number;
  unit?: string;
  placeholder?: string;
  onCommit: (value: string) => void;
}

/** A number that is saved when leaving the box or pressing Enter, never half typed. */
export function SettingsNumber({ label, value, min, max, unit, placeholder, onCommit }: SettingsNumberProps) {
  const [draft, setDraft] = useState<string | null>(null);
  const commit = () => {
    const entered = Number.parseInt(draft ?? value, 10);
    const kept = Number.parseInt(value, 10);
    const number = Number.isNaN(entered) ? (Number.isNaN(kept) ? min : kept) : entered;
    setDraft(null);
    onCommit(String(Math.max(min, max === undefined ? number : Math.min(number, max))));
  };
  return (
    <span className="settings-number">
      <input
        type="number"
        min={min}
        max={max}
        aria-label={label}
        placeholder={placeholder}
        value={draft ?? value}
        onChange={(event) => setDraft(event.target.value.replace(/[^\d]/g, ''))}
        onBlur={commit}
        onKeyDown={(event) => {
          if (event.key === 'Enter') {
            event.preventDefault();
            event.currentTarget.blur();
          }
        }}
      />
      {unit && <span aria-hidden="true">{unit}</span>}
    </span>
  );
}
